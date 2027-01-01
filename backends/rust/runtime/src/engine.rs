// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! [`Engine<P>`]: the execution engine parameterized on a [`StatePolicy`].
//!
//! 1:1 port of C++ `SCE::Static::StaticExecutionEngine<StatePolicy>` from
//! `sce/include/static/StaticExecutionEngine.h`. Method names, behavior, and
//! field layout mirror C++ exactly. When reading alongside the C++ source,
//! every public method here maps to the C++ method of the same name (with
//! `snake_case` conversion).
//!
//! ## Threading model
//!
//! The rule is ARCHITECTURE.md "Engine Threading". `Engine<P>` is `Send` and
//! not `Sync`, and every call that changes it takes `&mut self`, so the type
//! system confines it to the thread that holds it, its owner. Its owner-thread
//! operations are the external-event raises (`raise_external` and its
//! spellings), the ends of a host-run invocation (`complete_host_invoke`,
//! `fail_host_invoke`, `end_host_invoke_in` and theirs), the Mesh deliveries
//! (`apply_mesh_call`, `apply_mesh_calls`), and the calls that drive it
//! (`initialize`, `step`, `tick`, `process_event`, `stop`). Another thread
//! reaches it through its inbox (`crate::inbox`): `inbox()` in the `std`
//! profile, and the `BoundedInbox` a bare-metal deployment declares and hands
//! to `attach_inbox`, with the `bounded-inbox` feature. A session has one of
//! the two, never both.
//!
//! ## The policy and the state
//!
//! An [`Engine<P>`] is two fields: its policy and its [`EngineState<P>`]. A
//! policy method that takes the engine takes `&mut self` (the policy) and
//! `&mut EngineState<Self>` (everything else), and `Engine::with_policy`
//! hands it the two fields borrowed apart, so the compiler checks that no
//! reference reaches the policy twice (docs/adr/0131). Neither the dispatch nor
//! generated code writes `unsafe`: the engine's only `unsafe` blocks are its
//! constructors', which write the fields into an uninitialised slot.
//!
//! ## Public surface
//!
//! - Lifecycle: `new`, `initialize`, `step`, `tick`, `stop`, `is_running`
//! - State queries: `get_current_state`, `get_active_states`, `is_in_final_state`
//! - Event submission: `raise`, `raise_external`, `process_event`
//! - Delayed events (§scxml-6.2): `schedule_event`, `cancel_event`,
//!   `has_ready_events`, backed by the policy's
//!   [`Scheduler`](StatePolicy::Scheduler): a [`PullScheduler`] for a document
//!   that delays or cancels a send, none for one that does not
//!
//! ## The microstep
//!
//! W3C SCXML Appendix D's procedures are [`helpers::microstep`](crate::helpers::microstep),
//! written once for every machine. This engine drives them over its policy
//! through `EngineHost`, and owns what the appendix leaves to the interpreter:
//! the main event loop, the queues, and where the machine is.
//!
//! HTTP send (§scxml-C-2) is the `http-send` feature, which asks for the
//! `std` profile; `<invoke>` plumbing (§scxml-6.4) belongs to `std`.

// SCE Protocol-Synthesis RFC §synth-5-J-2: `Arc`/`Mutex` back the
// parent→child external event queue plumbing in `get_external_queue_handle`,
// which is invoke-coupled. The codegen-time validator rejects `<invoke>` under
// `--no-std` via `codegen/no-std-invoke-not-supported`, so the handle is never
// reachable from emitted code; gate the import + method to `!no_std`.
#[cfg(feature = "std")]
use std::sync::{Arc, Mutex};
// `Duration` is re-exported by `std::time` from `core::time` and is therefore
// available under both build profiles. The scheduler does not read `Instant`
// directly under either profile: monotonic-time reads route through
// `<P::Hal>::now_ticks_us()` so the [`Hal`] trait is the single host-clock
// surface (see the `SchedTimePoint` alias below and `sched_now` /
// `sched_now_plus` helpers).
//
// `Instant` is still used by `run_until_completion` for its outer wall-clock
// timeout budget — that is a CI-level deadline, not scheduler time, and must
// stay on the real host clock so a Hal-mock cannot suppress test timeouts.
use core::time::Duration;
#[cfg(all(
    feature = "std",
    not(all(target_arch = "wasm32", target_os = "unknown"))
))]
use std::time::Instant;

use crate::clock::SceClock;
use crate::donedata_storage::DoneDataStorage;
#[cfg(feature = "std")]
use crate::door::Admission;
use crate::event::{EventMetadata, EventType, EventWithMetadata, PrincipalSlot};
use crate::hal::Hal;
use crate::helpers::configuration::ConfigurationRejection;
use crate::helpers::event_queue::{EventQueueMut, EventQueueStorage, QueuedEvent};
use crate::helpers::microstep::{self, Behaviour, Buffers, Entered};
use crate::helpers::run_store::{RunStorage, RunStoreMut};
use crate::helpers::send::delay_ticks_us;
use crate::helpers::state_policy_concepts as concepts;
use crate::helpers::tables::{DocumentTables, EventId, HistoryId, StateId, TransitionId};
use crate::helpers::unique_id_generator::AUTO_SEND_ID_MAX_LEN;
use crate::sched_send_id::ScheduledSendIdLike;
use crate::scheduler_storage::sealed::SchedulerOps;
// The HTTP module is the `http-send` feature (docs/adr/0053), which asks for
// `std`: it is alloc-coupled (HashMap<String, Vec<String>>). The codegen-time
// validator rejects `BasicHTTPEventProcessor` `<send>` under `--no-std` via
// `codegen/no-std-http-not-supported`, and a `std` build without the feature
// refuses the send where it refuses any type it does not support, so the
// engine's HTTP callback is only ever reached with the feature on.
#[cfg(feature = "http-send")]
use crate::http::{HttpSendOutcome, HttpSendRequest};
use crate::log_seam::log_event;
use crate::policy::{CurrentEventData, StatePolicy};
use crate::{BoundedPush, SceString, MAX_SCHEDULED_EVENTS};

/// Why a child's Mesh router lock is never poisoned: nothing a router does
/// while the engine holds it panics, and a router that did would have left
/// the session's state half-written, which no later call can repair.
#[cfg(feature = "std")]
const CHILD_MESH_ROUTER_HELD: &str =
    "a child's Mesh router is never left mid-call: nothing in it panics while locked";

// ─────────────────────────────────────────────────────────────────────
// Scheduler time point alias (SCE Protocol-Synthesis RFC §synth-5-J-2 HAL)
// ─────────────────────────────────────────────────────────────────────
// `SchedTimePoint` decouples the scheduler's comparable-timestamp type from
// the host clock. Both build profiles use `u64` microsecond ticks read from
// `<P::Hal as Hal>::now_ticks_us()` — the [`Hal`] trait is the single host-
// clock surface, so a custom `H: Hal` impl (e.g. an advance-able TestHal for
// deterministic timer-firing tests) takes effect identically under std and
// no_std. The `PullScheduler` itself holds no clock source: all time-comparing
// methods take `now: SchedTimePoint` as a parameter (DI pattern), and
// `Engine<P>` resolves `now` via the `sched_now` / `sched_now_plus` helpers
// below.

/// How many links an `error.*` chain may have before the engine stops feeding
/// it — see [`EngineState::error_cascade_events`].
///
/// §scxml-3.12.2 says what to do with an error event nothing matches. It does
/// not say what to do when something *does* match it and that handler fails
/// too: the failure raises the same error, the same transition answers it, and
/// the machine has no way out. Nothing in the specification bounds that, so
/// the number is this engine's to choose, and it is chosen beside
/// [`MAX_MACROSTEP_MICROSTEPS`] — the sibling case of a document that cannot
/// finish a macrostep, decided the same way for the same reason.
///
/// A hundred links is far past any repair strategy a document plausibly
/// spells (a handler that tries a fallback, then a second one, is three) and
/// far short of a number a host would wait through: measured 2026-08-19, the
/// Python engine ran 37,000 links a second on a two-line document, so an
/// unattended supervisor did not hang — it burned a core until it was killed.
pub(crate) const MAX_ERROR_CASCADE_DEPTH: u32 = 100;

/// How many microsteps one macrostep may take before this engine stops taking
/// them — see `EngineState::truncated_macrosteps` (the `macrostep-diagnostics`
/// feature).
///
/// The specification defines a macrostep as a chain of microsteps ending in a
/// configuration where nothing is enabled by NULL and the internal queue is
/// empty, and its Principles and Constraints say in as many words that such a
/// chain need not exist: *"A microstep always terminates. A macrostep may not.
/// A macrostep that does not terminate may be said to consist of an infinitely
/// long sequence of microsteps. This is currently allowed."*
///
/// So the ceiling is not conformance — it is this engine declining a document
/// the specification permits, which is exactly why the decline has to be
/// visible.
///
/// One budget for the whole inner loop, not one per branch. Appendix D's loop
/// takes a microstep on an eventless transition *or* on an internal event, and
/// a document alternating the two is one chain, not two: budgeting the
/// branches separately leaves that chain unbounded, which is what a per-call
/// counter on the eventless branch alone did here until 2026-08-20.
///
/// Ten times [`MAX_ERROR_CASCADE_DEPTH`], and deliberately not equal to it.
/// This is the backstop; the cascade ceiling is a diagnostic that names the
/// error a handler keeps failing on, and a backstop that fires first makes
/// that diagnostic unreachable. Measured 2026-08-20: with both at a hundred,
/// a handler that raises one event of its own per link — two microsteps a
/// link, which is what a document that logs before it fails looks like — was
/// cut at fifty links by this ceiling and `error_cascade_events` never moved.
/// The factor of ten is the headroom that keeps the specific report reachable
/// for a handler raising up to eight events a link; a busier one is cut here
/// instead, which is coarser but still reported.
pub(crate) const MAX_MACROSTEP_MICROSTEPS: usize = 1000;

/// How many external events one invocation of the main event loop may take off
/// the queue before this engine hands control back — see
/// `EngineState::truncated_event_chains` and ARCHITECTURE.md "External-Event
/// Budget", the contract every engine here holds.
///
/// A machine that answers an event by sending itself the next one, with no
/// target, never lets the external queue empty. Every macrostep of it ends, so
/// [`MAX_MACROSTEP_MICROSTEPS`] never applies, and the loop takes the next event
/// whenever the queue is not empty: the host call that drove it did not return.
/// §scxml-3.13 lets a macrostep fail to end and says nothing of a chain of
/// macrosteps, so, as with the microstep ceiling, the number is this engine's to
/// choose and the decline has to be visible.
///
/// The default is the one the contract states: three orders of magnitude above
/// the longest invocation measured over the authoring suite (6 external
/// events). It is a margin and not a proof, and a host that hands a machine a
/// backlog it means to work through in one call can choose another
/// ([`EngineState::set_max_external_events_per_call`]).
pub(crate) const MAX_EXTERNAL_EVENTS_PER_CALL: u32 = 10_000;

/// Comparable timestamp used by the scheduler: `u64` microsecond ticks read
/// from `<P::Hal as Hal>::now_ticks_us()` under both std and no_std.
///
/// Under std the default `StdHal::now_ticks_us()` implementation still reads
/// `std::time::Instant`, so the production clock source is unchanged from
/// pre-HAL-routing behaviour. The difference is that the scheduler now routes
/// through the trait, which means a consumer-provided `H: Hal` impl (assigned
/// via `StatePolicy::Hal = H`) is consulted on every scheduler read — making
/// synthetic-clock tests viable on host as well as embedded.
///
/// Resolution is microseconds: a `<send delay>` is read to its microsecond
/// (§scxml-6.2.2 CSS2 duration), and its deadline is the turn's reading plus
/// exactly that many ([`delay_ticks_us`]), with no millisecond between the
/// text and the deadline. A clock coarser than a microsecond reaches a deadline
/// between two of its steps at the step after it, so a delay is never due
/// before it has passed.
pub type SchedTimePoint = u64;

/// §scxml-6.2: pull-style scheduler for `<send delay>` events.
///
/// 1:1 API parity with C++ `SCE::PullScheduler<EventType>`. Stores delayed
/// events with a `SchedTimePoint` ready-time and exposes pull-style queries
/// (`has_ready_events_at` / `pop_ready_event_at`) that take the caller's
/// current time as a parameter — a textbook dependency-injection split that
/// keeps the scheduler clock-source-agnostic and makes it unit-testable with
/// synthetic clocks.
///
/// SCE Protocol-Synthesis RFC §synth-5-J-2: under `--no-default-features`
/// the backing store is a stack-allocated `heapless::Vec` of `N` entries. A
/// generated machine names `N` in its policy: the capacity the generator proves
/// from its document, or the one the document declares when none is proven
/// (docs/adr/0132). [`crate::MAX_SCHEDULED_EVENTS`] is `N` only for a policy
/// written by hand that names none. Capacity overflow under no_std is treated
/// as a fatal configuration error (panic) per the same "no silent transition
/// drop" discipline the W3C SCXML algorithm follows; for a proven capacity it
/// cannot happen.
///
/// Kept as a concrete type to match C++ `SCE::PullScheduler<Event> scheduler_;`.
/// The engine holds it as its policy's [`StatePolicy::Scheduler`], which is
/// this type for a document that delays or cancels a send and the zero-size
/// [`NoDelayedSends`](crate::NoDelayedSends) for one that does neither.
///
/// An entry names its event by number, the [`EventId`] the machine's tables
/// give it (docs/adr/0069), so the scheduler carries no machine's type: one
/// program compiles it once for each kind of send id its machines keep, not
/// once for each machine. The engine turns the number back into the machine's
/// event where it delivers one.
///
/// The `S` parameter is the per-entry cancel-key storage
/// ([`ScheduledSendIdLike`]); it defaults to [`SceString`] so direct
/// constructions (runtime unit tests, the C++-parity API) keep the
/// load-bearing string. Generated code threads in
/// [`StatePolicy::ScheduledSendId`], which is
/// [`ElidedSendId`](crate::ElidedSendId) for cancel-free machines.
#[derive(Debug)]
pub struct PullScheduler<S = SceString, const N: usize = MAX_SCHEDULED_EVENTS> {
    /// Pending entries: `(event, [event_data_json], send_id, ready_at)`.
    /// The `event_data_json` field is elided under no_std (see [`ScheduledEntry`]).
    #[cfg(feature = "std")]
    entries: Vec<ScheduledEntry<S>>,
    #[cfg(not(feature = "std"))]
    entries: ::heapless::Vec<ScheduledEntry<S>, N>,
    next_auto_send_id: u64,
    /// The most entries the queue has held at once since it was built empty,
    /// kept by a build with debug assertions so a test run holds a proven
    /// capacity to what it did (docs/adr/0132); a std queue would grow past
    /// the capacity in silence.
    #[cfg(debug_assertions)]
    high_water: usize,
}

/// What one scheduled entry is to do when its deadline arrives.
///
/// §scxml-6.2.4 puts the wait before the dispatch and says nothing about which
/// Event I/O Processor the send named, and §scxml-6.2.5 leaves that set open —
/// so a delayed send addressed to a processor the host serves is an ordinary
/// delayed send whose delivery happens to be somebody else's. Making that a
/// second *act* on the one queue, rather than a second queue, is what keeps it
/// ordinary: one deadline order across both kinds, one `<cancel sendid>` path,
/// one answer from [`PullScheduler::next_ready_at`]. A parallel list would have
/// every present and future query obliged to remember it existed.
///
/// Only under std. `crate::host_processor` is `!no_std` (its registry is a heap
/// map of boxed closures), so a no_std entry has nothing to be but an event and
/// the private `ScheduledEntry` holds one directly. Named without a link
/// because that type is `pub(crate)`, and an intra-doc link from public
/// documentation to a private item is what `rustdoc-links` refuses.
#[cfg(feature = "std")]
#[derive(Debug)]
pub enum ScheduledAct {
    /// Raise `event` on the external queue, carrying `event_data` as
    /// `_event.data` (§scxml-5.10.1).
    Raise {
        /// The event to raise, by its number in the machine's tables.
        event: EventId,
        /// Delayed-send `_event.data` JSON payload, preserved across the wait.
        event_data: SceString,
        /// §scxml-5.10.1: the `<send>`'s id, which `_event.sendid` carries
        /// when the event arrives — the same one the immediate send stamps.
        send_id: SceString,
        /// §scxml-C-1: the id of the sending session, whose published
        /// location the SCXML processor writes as the event's origin when the
        /// wait ends (docs/adr/0090). A delayed send is the same event as an
        /// immediate one, only later, so waiting must not cost it the address
        /// a reply goes back to.
        sender: SceString,
        /// §scxml-5.10: the name the event was sent under when that is not
        /// `event`'s own — a `<send eventexpr>` computes it, and the member that
        /// takes it is the document's event of that name, the longest token
        /// prefix of it the document writes, or its wildcard. Empty when the
        /// member's own name is the name sent; `_event.name` is the whole name
        /// when the wait ends, so the entry carries it.
        name: SceString,
    },
    /// §scxml-6.2: deliver a delayed send whose target is not this session's
    /// own external queue to the target it resolved when it was made.
    Routed {
        /// This machine's own event, by its number, for the internal queue.
        /// None for a child or a parent, which resolve the route's event name
        /// instead.
        event: Option<EventId>,
        /// Delayed-send `_event.data` JSON payload, preserved across the wait.
        event_data: SceString,
        /// §scxml-5.10.1: the `<send>`'s id.
        send_id: SceString,
        /// §scxml-C-1: the id of the sending session.
        sender: SceString,
        /// §scxml-5.10: the name `event` was sent under when that is not its
        /// own, for the internal queue (see `Raise::name`).
        name: SceString,
        /// Where the event goes.
        route: ScheduledRoute,
    },
    /// §scxml-6.2.5: perform a `<send>` a host-supplied processor serves.
    ///
    /// Boxed because a `HostSendRequest` is several strings and a map, and an
    /// unboxed variant would make every ordinary delayed event pay its size.
    HostSend(Box<crate::host_processor::HostSendRequest>),
    /// The deadline (`_sce_deadline_ms`) of one start of a host-run
    /// invocation. When it comes due the engine ends that start if it is
    /// still running — cancel to the host, `error.invoke.<id>` to the
    /// document. On the same queue as a delayed event for the reason above:
    /// one deadline order, one answer about when the host must next tick.
    HostInvokeDeadline {
        /// The invocation's `type`.
        processor_type: String,
        /// The invocation's id.
        invoke_id: String,
        /// The start this deadline belongs to; a restart under the same id
        /// has its own.
        token: u64,
    },
}

/// §scxml-6.2: where a delayed `<send>`'s event goes when it comes due.
///
/// A delay postpones a send; it does not change where the send goes. The target
/// is resolved when the send is made and recorded here, so the delivery at the
/// end of the delay reaches it. `event_name` is the event as the receiving
/// machine resolves it: a child or a parent is another machine with its own
/// events, so the name is what crosses, as it does on an immediate send.
#[cfg(feature = "std")]
#[derive(Debug, Clone)]
pub enum ScheduledRoute {
    /// `#_internal`: this session's internal queue.
    InternalQueue,
    /// `#_<invokeid>`: an invocation of this session.
    Invocation {
        /// The invocation.
        invoke_id: String,
        /// The event as the child resolves it.
        event_name: String,
    },
    /// `#_parent`: the session that invoked this one.
    Parent {
        /// The event as the parent resolves it.
        event_name: String,
    },
    /// A child session named by its id — its published location (§scxml-C-1).
    Session {
        /// The child's session id.
        session_id: String,
        /// The event as the child resolves it.
        event_name: String,
    },
}

/// Why [`Engine::initialize_as_root`] refused to start a machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootStartRefusal {
    /// §scxml-6.2.4: the document sends to `#_parent`, and a session its
    /// host started has no parent to reach.
    NeedsParent,
    /// docs/adr/0096: the machine's script session could not be established,
    /// so nothing was entered and nothing ran.
    ScriptSession(crate::ScriptSessionFailure),
}

impl RootStartRefusal {
    /// The refusal as a sentence, for a host to report — the same words on
    /// every engine. A [`ScriptSession`](Self::ScriptSession) refusal carries
    /// the step that failed and the engine's words beside it; `Display`
    /// writes both.
    pub fn reason(&self) -> &'static str {
        match self {
            Self::NeedsParent => {
                "the machine sends to #_parent and was started with no parent session"
            }
            Self::ScriptSession(_) => "the machine's script session could not be established",
        }
    }
}

impl core::fmt::Display for RootStartRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NeedsParent => f.write_str(self.reason()),
            Self::ScriptSession(failure) => core::fmt::Display::fmt(failure, f),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for RootStartRefusal {}

/// What became of a `<send>` handed to [`Engine::send_to_target`].
#[cfg(feature = "std")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetSendOutcome {
    /// Delivered, or scheduled to be when its delay elapses.
    Sent,
    /// The value is not a target: the caller raises error.execution (§scxml-6.2.4).
    Unsupported,
    /// Nothing the value names is there: the caller raises error.communication (§scxml-C-1).
    Unreachable,
}

#[derive(Debug)]
struct ScheduledEntry<S> {
    /// What to do when this entry comes due.
    ///
    /// SCE Protocol-Synthesis RFC §synth-5-J-2: under `--no-default-features` there
    /// is only one thing it can be, an event of this machine's own (the queue it
    /// joins is the field `internal`), and the `_event.data` string it would carry
    /// is elided too — the no_std build has no script engine, and the scheduler
    /// drain ([`Engine::tick`] → [`EngineState::raise_external`]) discards the data
    /// string there anyway (`let _ = (event_data, sender)`), so storing it per
    /// entry is pure dead weight (~264 B `heapless::String<256>` ×
    /// `MAX_SCHEDULED_EVENTS`). Mirrors the `EventMetadata.data` profile-level
    /// elision (B-γ2d-1).
    #[cfg(feature = "std")]
    act: ScheduledAct,
    #[cfg(not(feature = "std"))]
    event: EventId,
    /// Under `--no-default-features`, whether the event joins this machine's
    /// internal queue when it comes due, a `<send target="#_internal">` with a
    /// delay, rather than its external one: a delay postpones a send and does
    /// not change where it goes. The one route an entry of that
    /// profile can name; under std it is the route `ScheduledRoute::InternalQueue`.
    #[cfg(not(feature = "std"))]
    internal: bool,
    /// Cancel key for §scxml-6.3 `<cancel sendid>`. Read only by
    /// [`PullScheduler::cancel_event`]; the storage type `S` is
    /// [`ElidedSendId`](crate::ElidedSendId) (zero-size) for documents with no
    /// `<cancel>`, dropping this field's `heapless::String<256>` under no_std.
    send_id: S,
    ready_at: SchedTimePoint,
}

impl<S> ScheduledEntry<S> {
    /// Whether this entry is a host-run invocation's deadline — the engine's,
    /// which no `<cancel>` may reach.
    #[cfg(feature = "std")]
    fn is_host_invoke_deadline(&self) -> bool {
        matches!(self.act, ScheduledAct::HostInvokeDeadline { .. })
    }

    /// Never, under `--no-default-features`: that profile has no host-run
    /// `<invoke>`, so nothing arms a deadline.
    #[cfg(not(feature = "std"))]
    fn is_host_invoke_deadline(&self) -> bool {
        false
    }

    /// The event this entry delivers to this machine's own queues, when it is
    /// one — what a host is told a cut left waiting. A delayed send routed to a
    /// child or a parent, a host-served send and a host invocation's deadline
    /// carry no event of this machine's, and answer `None`.
    #[cfg(feature = "std")]
    fn own_event(&self) -> Option<EventId> {
        match &self.act {
            ScheduledAct::Raise { event, .. } => Some(*event),
            ScheduledAct::Routed { event, .. } => *event,
            ScheduledAct::HostSend(_) | ScheduledAct::HostInvokeDeadline { .. } => None,
        }
    }

    /// The event this entry delivers; under `--no-default-features` every entry is
    /// one.
    #[cfg(not(feature = "std"))]
    fn own_event(&self) -> Option<EventId> {
        Some(self.event)
    }
}

impl<S: ScheduledSendIdLike, const N: usize> PullScheduler<S, N> {
    /// The most entries the queue holds under `--no-default-features`, where
    /// arming one past it stops the program. The std queue grows past it, and
    /// a build with debug assertions holds the policy's proven capacity to
    /// what each run armed ([`StatePolicy::SCHEDULER_BOUND`]).
    pub const CAPACITY: usize = N;

    /// Construct an empty scheduler. A constant expression on both profiles.
    pub const fn new() -> Self {
        Self {
            #[cfg(feature = "std")]
            entries: Vec::new(),
            #[cfg(not(feature = "std"))]
            entries: ::heapless::Vec::new(),
            next_auto_send_id: 0,
            #[cfg(debug_assertions)]
            high_water: 0,
        }
    }

    /// The most entries the queue has held at once since it was built empty
    /// (docs/adr/0132). Kept only by a build with debug assertions.
    #[cfg(debug_assertions)]
    pub fn high_water(&self) -> usize {
        self.high_water
    }

    /// §scxml-6.2: Schedule an event for delayed delivery, given an
    /// already-resolved `ready_at` time-point.
    ///
    /// If `send_id` is empty, an automatic ID is generated. Returns the ID
    /// used (caller can use it to cancel). The caller is responsible for
    /// computing `ready_at` from the current clock + delay — `Engine<P>`'s
    /// `schedule_event` wrapper does this via `sched_now_plus(delay)`.
    ///
    /// SCE Protocol-Synthesis RFC §synth-5-J-2: under `--no-default-features` an attempted
    /// push past [`Self::CAPACITY`] panics rather than silently dropping the
    /// event (W3C SCXML no-silent-drop discipline).
    pub fn schedule_event_at(
        &mut self,
        event: EventId,
        ready_at: SchedTimePoint,
        send_id: &str,
        event_data: &str,
        sender: &str,
    ) -> SceString {
        self.schedule_event_named_at(event, ready_at, send_id, event_data, sender, "")
    }

    /// [`schedule_event_at`](Self::schedule_event_at) for an event sent under
    /// `name` when that is not the member's own (§scxml-5.10): the name is kept
    /// with the entry and is `_event.name` when it comes due.
    pub fn schedule_event_named_at(
        &mut self,
        event: EventId,
        ready_at: SchedTimePoint,
        send_id: &str,
        event_data: &str,
        sender: &str,
        name: &str,
    ) -> SceString {
        let effective_send_id: SceString = if send_id.is_empty() {
            self.next_auto_send_id += 1;
            format_auto_send_id(self.next_auto_send_id)
        } else {
            crate::sce_string_from_str(send_id)
        };
        self.schedule_event_as(
            event,
            ready_at,
            &effective_send_id,
            event_data,
            sender,
            name,
        );
        effective_send_id
    }

    /// [`schedule_event_named_at`](Self::schedule_event_named_at) under the id the
    /// caller names, which it does not get back: no id is made, and none is built
    /// to be thrown away.
    ///
    /// For a caller that already holds its id, as a generated `<send>` does: its
    /// id is a literal, or one drawn for it, and the document reads it from where
    /// it keeps it, not from this call. Returning an owned [`SceString`] made the
    /// call build one — a buffer of the string bound under the bare-metal profile,
    /// 280 bytes of the stack of the deepest call chain — to drop it. An empty id
    /// is a send nobody can `<cancel>`, as the deadline of a host-run invocation
    /// is (see `schedule_host_invoke_deadline_at`): a caller that wants an id made
    /// for it uses `schedule_event_named_at`.
    pub fn schedule_event_as(
        &mut self,
        event: EventId,
        ready_at: SchedTimePoint,
        send_id: &str,
        event_data: &str,
        sender: &str,
        name: &str,
    ) {
        // no_std elides the per-entry strings (see `ScheduledEntry`); the
        // parameters are then unused (mirrors `raise_external`'s `let _ = ...`).
        #[cfg(not(feature = "std"))]
        let _ = (event_data, sender, name);
        let entry = ScheduledEntry {
            #[cfg(feature = "std")]
            act: ScheduledAct::Raise {
                event,
                event_data: crate::sce_string_from_str(event_data),
                send_id: crate::sce_string_from_str(send_id),
                sender: crate::sce_string_from_str(sender),
                name: crate::sce_string_from_str(name),
            },
            #[cfg(not(feature = "std"))]
            event,
            #[cfg(not(feature = "std"))]
            internal: false,
            // `S::store` borrows the id; the load-bearing `SceString` impl
            // clones it, the zero-size `ElidedSendId` impl drops it, so a
            // cancel-free machine pays nothing for it.
            send_id: S::store(send_id),
            ready_at,
        };
        self.push_scheduled(entry);
    }

    /// [`schedule_event_as`](Self::schedule_event_as) for a
    /// `<send target="#_internal">` with a delay. The entry waits in the same
    /// queue under the id the caller names, so a `<cancel>` reaches it, and its
    /// event joins this machine's INTERNAL queue when it
    /// comes due: a delay postpones a send and does not change where it goes.
    /// Under std the entry is the act `ScheduledAct::Routed` to the route
    /// `ScheduledRoute::InternalQueue`, which `Engine::tick` delivers as every
    /// routed send; under `--no-default-features` it is an event marked for the
    /// internal queue, which the bare-metal drain raises there. Named without
    /// links: neither type is in the bare-metal profile.
    pub fn schedule_internal_as(
        &mut self,
        event: EventId,
        ready_at: SchedTimePoint,
        send_id: &str,
        event_data: &str,
        sender: &str,
        name: &str,
    ) {
        // no_std elides the per-entry strings, as `schedule_event_as` does.
        #[cfg(not(feature = "std"))]
        let _ = (event_data, sender, name);
        let entry = ScheduledEntry {
            #[cfg(feature = "std")]
            act: ScheduledAct::Routed {
                event: Some(event),
                event_data: crate::sce_string_from_str(event_data),
                send_id: crate::sce_string_from_str(send_id),
                sender: crate::sce_string_from_str(sender),
                name: crate::sce_string_from_str(name),
                route: ScheduledRoute::InternalQueue,
            },
            #[cfg(not(feature = "std"))]
            event,
            #[cfg(not(feature = "std"))]
            internal: true,
            send_id: S::store(send_id),
            ready_at,
        };
        self.push_scheduled(entry);
    }

    /// §scxml-6.2: schedule a delayed send whose target is not this session's
    /// own external queue, to be delivered there once `ready_at` arrives.
    ///
    /// The same queue as [`schedule_event_at`](Self::schedule_event_at), so one
    /// deadline order, one `<cancel sendid>` path (§scxml-6.3) and one
    /// next-due answer cover it.
    #[cfg(feature = "std")]
    pub fn schedule_routed_at(
        &mut self,
        event: Option<EventId>,
        ready_at: SchedTimePoint,
        send_id: &str,
        event_data: &str,
        sender: &str,
        route: ScheduledRoute,
    ) -> SceString {
        self.schedule_routed_named_at(event, ready_at, send_id, event_data, sender, route, "")
    }

    /// [`schedule_routed_at`](Self::schedule_routed_at) for an event sent under
    /// `name` when that is not the member's own (§scxml-5.10), which the internal
    /// queue's delivery reads as `_event.name`.
    #[cfg(feature = "std")]
    #[allow(clippy::too_many_arguments)]
    pub fn schedule_routed_named_at(
        &mut self,
        event: Option<EventId>,
        ready_at: SchedTimePoint,
        send_id: &str,
        event_data: &str,
        sender: &str,
        route: ScheduledRoute,
        name: &str,
    ) -> SceString {
        let effective_send_id: SceString = if send_id.is_empty() {
            self.next_auto_send_id += 1;
            format_auto_send_id(self.next_auto_send_id)
        } else {
            crate::sce_string_from_str(send_id)
        };
        let entry = ScheduledEntry {
            act: ScheduledAct::Routed {
                event,
                event_data: crate::sce_string_from_str(event_data),
                send_id: effective_send_id.clone(),
                sender: crate::sce_string_from_str(sender),
                name: crate::sce_string_from_str(name),
                route,
            },
            send_id: S::store(&effective_send_id),
            ready_at,
        };
        self.push_scheduled(entry);
        effective_send_id
    }

    /// §scxml-6.2.4 + §scxml-6.2.5: schedule a `<send>` a host-supplied
    /// processor serves, to be performed once `ready_at` arrives.
    ///
    /// The delayed twin of the immediate dispatch the generated send site makes
    /// through [`EngineState::perform_host_send`]. It lands in the same queue as
    /// [`schedule_event_at`](Self::schedule_event_at), which is the contract:
    /// the deferred act is ordered against every other delayed send by
    /// deadline, and [`cancel_event`](Self::cancel_event) drops it by send id
    /// like any of them (§scxml-6.3). An act a document cancelled must not
    /// reach the host at all — the side effect is the whole reason the document
    /// named it, and there is no taking it back afterwards.
    ///
    /// Returns the id used, generated when `send_id` is empty, exactly as the
    /// event form does.
    #[cfg(feature = "std")]
    pub fn schedule_host_send_at(
        &mut self,
        request: crate::host_processor::HostSendRequest,
        ready_at: SchedTimePoint,
        send_id: &str,
    ) -> SceString {
        let effective_send_id: SceString = if send_id.is_empty() {
            self.next_auto_send_id += 1;
            format_auto_send_id(self.next_auto_send_id)
        } else {
            crate::sce_string_from_str(send_id)
        };
        let entry = ScheduledEntry {
            act: ScheduledAct::HostSend(Box::new(request)),
            send_id: S::store(&effective_send_id),
            ready_at,
        };
        self.push_scheduled(entry);
        effective_send_id
    }

    /// Push into [`Self::entries`] uniformly under std and no_std.
    ///
    /// Under std this is `Vec::push` (infallible). Under no_std this is
    /// `heapless::Vec::push`, and a full ring stops the program — W3C SCXML
    /// mandates no silent transition drop, so an over-capacity schedule
    /// attempt is treated as a fatal configuration error rather than
    /// swallowed. A build with debug assertions records the most entries held.
    #[inline]
    fn push_scheduled(&mut self, entry: ScheduledEntry<S>) {
        #[cfg(feature = "std")]
        {
            self.entries.push(entry);
        }
        #[cfg(not(feature = "std"))]
        {
            if self.entries.push(entry).is_err() {
                scheduler_full(N);
            }
        }
        #[cfg(debug_assertions)]
        {
            self.high_water = self.high_water.max(self.entries.len());
        }
    }

    /// Arm the deadline of the host-run invocation start `token`.
    ///
    /// With no send id: a deadline is the engine's, not the document's, so no
    /// `<cancel sendid>` the author writes can name it. It leaves the queue
    /// when it fires or through [`Self::drop_host_invoke_deadline`].
    #[cfg(feature = "std")]
    pub fn schedule_host_invoke_deadline_at(
        &mut self,
        processor_type: &str,
        invoke_id: &str,
        token: u64,
        ready_at: SchedTimePoint,
    ) {
        let entry = ScheduledEntry {
            act: ScheduledAct::HostInvokeDeadline {
                processor_type: processor_type.to_string(),
                invoke_id: invoke_id.to_string(),
                token,
            },
            send_id: S::store(""),
            ready_at,
        };
        self.push_scheduled(entry);
    }

    /// Drop the pending deadline of start `token`, whose invocation ended
    /// another way — completed or cancelled. Leaving it would keep a host
    /// ticking toward a deadline that can no longer do anything.
    #[cfg(feature = "std")]
    pub fn drop_host_invoke_deadline(&mut self, token: u64) {
        self.entries.retain(
            |e| !matches!(e.act, ScheduledAct::HostInvokeDeadline { token: t, .. } if t == token),
        );
    }

    /// §scxml-6.2.5: Cancel a scheduled event by send ID. Returns `true` if found.
    pub fn cancel_event(&mut self, send_id: &str) -> bool {
        let before = self.entries.len();
        // A host-run invocation's deadline carries an empty send id and is the
        // engine's, so a `<cancel sendidexpr>` that evaluates to "" must not
        // reach it.
        self.entries
            .retain(|e| e.is_host_invoke_deadline() || !e.send_id.matches(send_id));
        self.entries.len() < before
    }

    /// Whether any scheduled events are ready to fire (ready_at <= now).
    ///
    /// Caller supplies the current time — see `Engine<P>::has_ready_events` for
    /// the wrapper that reads `<P::Hal>::now_ticks_us()`.
    pub fn has_ready_events_at(&self, now: SchedTimePoint) -> bool {
        self.entries.iter().any(|e| e.ready_at <= now)
    }

    /// The ready entry [`pop_ready_act_at`](Self::pop_ready_act_at) would take
    /// next, left where it is: the instant it came due, and the event it
    /// delivers to this machine's own queues (see `ScheduledEntry::own_event`),
    /// which is `None` for an entry that delivers none. `None` when nothing is
    /// ready.
    ///
    /// The same-instant bound reads it before popping: an entry due AT `now` is
    /// the only kind a handler can arm during the tick that pops it, and a cut
    /// reports the event it was still popping.
    ///
    /// The walk is out of line ([`next_due`]), as the pop's scan is: the policy
    /// reaches it through its `SchedulerStorage` (docs/adr/0075), whose
    /// forwarding is inlined into each machine's `tick`, and inlined further the
    /// walk would be one copy per machine where it is one per send-id type. It
    /// walks the entries as a slice, so it is one copy for every capacity as
    /// well (docs/adr/0132).
    #[inline]
    pub(crate) fn next_ready_at_with_event(
        &self,
        now: SchedTimePoint,
    ) -> Option<(SchedTimePoint, Option<EventId>)> {
        next_due(&self.entries, now)
    }

    /// When the earliest still-queued entry comes due, in microseconds on the
    /// engine's clock, whether or not it is ready yet. `None` when nothing is
    /// scheduled.
    ///
    /// The queue has always known this; nothing could ask. A host driving the
    /// machine has to decide when to call [`Engine::tick`] again, and without
    /// this it can only guess an interval — see
    /// [`Engine::time_until_next_scheduled_ms`] for the wrapper that turns the
    /// answer into a sleep, and for what guessing costs.
    pub fn next_ready_at(&self) -> Option<SchedTimePoint> {
        self.entries.iter().map(|e| e.ready_at).min()
    }

    /// Every queued entry with the instant it comes due, in the order
    /// [`pop_ready_act_at`](Self::pop_ready_act_at) would take them: earliest
    /// deadline first, entries due in the same microsecond in the order they
    /// were scheduled (the sort is stable, as the pop's `min_by_key` is).
    ///
    /// A saved state reads this, and writing it in pop order is what lets a
    /// restore arm the entries in the order it was given and get the order the
    /// saved machine would have delivered them in (§scxml-6.2).
    #[cfg(feature = "std")]
    pub fn pending(&self) -> Vec<(SchedTimePoint, &ScheduledAct)> {
        let mut pending: Vec<_> = self.entries.iter().map(|e| (e.ready_at, &e.act)).collect();
        pending.sort_by_key(|(ready_at, _)| *ready_at);
        pending
    }

    /// Find-and-remove the ready entry that came due first — the single source
    /// of the scan/remove logic both `pop_ready_event_at` profiles project from.
    ///
    /// Deadline order, not insertion order: the caller dispatches these one at
    /// a time and runs a macrostep between them, so whichever comes out first
    /// is the one whose transitions run first. Picking by insertion would let a
    /// later-scheduled event be delivered ahead of an earlier one whenever the
    /// host woke after both came due, which is the difference between a
    /// `<cancel>` landing and being lost. `Iterator::min_by_key` keeps the
    /// first of equal keys, so same-microsecond entries stay in insertion
    /// order.
    ///
    /// `#[inline]` so each profile's projection compiles to the same code as a
    /// hand-inlined scan (no extra `ScheduledEntry` move on the timer-fire
    /// path). `heapless::Vec::remove` is `pub fn remove(&mut self, index:
    /// usize) -> T` — same shape as `Vec::remove`, so this works on both
    /// profiles.
    ///
    /// The scan is over the entries as a slice ([`first_due`]), one copy for
    /// every capacity; only the removal is the capacity's own.
    #[inline]
    fn pop_ready_entry(&mut self, now: SchedTimePoint) -> Option<ScheduledEntry<S>> {
        let idx = first_due(&self.entries, now)?;
        Some(self.entries.remove(idx))
    }

    /// Pop the act that came due first. Returns `None` if nothing is ready.
    ///
    /// Caller supplies the current time. Named for the act rather than for the
    /// event because a std entry may be either (see [`ScheduledAct`]); the
    /// no_std profile has only events, and the engine's drain there pops with
    /// the crate-private `pop_ready_event_at` and its narrower return type.
    /// That one is not public: a public name the bare-metal profile had and
    /// `std` lacked would stop resolving for a bare-metal crate whose build
    /// another crate turns `std` on in (docs/adr/0053).
    ///
    /// Matches C++ `PullScheduler::popReadyAct(...) -> bool` (but returns an
    /// `Option` instead of bool+out-params, which is the idiomatic Rust shape).
    #[cfg(feature = "std")]
    pub fn pop_ready_act_at(&mut self, now: SchedTimePoint) -> Option<ScheduledAct> {
        self.pop_ready_entry(now).map(|entry| entry.act)
    }

    /// no_std counterpart of `pop_ready_act_at` (named without a link: the
    /// sibling does not exist in this profile), private to the crate for the
    /// reason that method's doc gives.
    ///
    /// There is only one act a no_std entry can be — `crate::host_processor` is
    /// `!no_std`, so nothing can defer a host send here — and the delayed-send
    /// data string is elided too (see the private `ScheduledEntry`'s field
    /// docs), so the popped event carries no data. It is answered with whether
    /// it joins the internal queue (a send to `#_internal`,
    /// [`schedule_internal_as`](Self::schedule_internal_as)) rather than the
    /// external one: the no_std drain in [`Engine::tick`] raises it there, or
    /// passes `""` to [`raise_external`](EngineState::raise_external), which
    /// discards it anyway. Returning the event and that flag avoids both the act
    /// discriminant and moving a 264 B empty `heapless::String` out on every
    /// timer fire.
    ///
    /// Out of line, so the machines that keep a queue of one send-id type and
    /// one capacity share one copy of the pop (docs/adr/0075), and the scan in
    /// it is one copy for every capacity ([`first_due`], docs/adr/0132).
    #[cfg(not(feature = "std"))]
    #[inline(never)]
    pub(crate) fn pop_ready_event_at(&mut self, now: SchedTimePoint) -> Option<(EventId, bool)> {
        self.pop_ready_entry(now)
            .map(|entry| (entry.event, entry.internal))
    }
}

/// Build the synthetic `auto_send_{N}` id for [`PullScheduler::schedule_event_at`]
/// when the caller passes an empty `send_id`.
///
/// std uses `format!`; no_std writes into a fresh `SceString` via
/// `core::fmt::Write` — heapless's `push_str` is `Result`-returning but the
/// 256-byte cap is far above any realistic `auto_send_<u64>` rendering
/// (`auto_send_18446744073709551615` is 32 bytes).
#[inline]
fn format_auto_send_id(counter: u64) -> SceString {
    #[cfg(feature = "std")]
    {
        format!("auto_send_{}", counter)
    }
    #[cfg(not(feature = "std"))]
    {
        use core::fmt::Write;
        let mut s = SceString::new();
        let _ = write!(&mut s, "auto_send_{}", counter);
        s
    }
}

/// Take `_sce_deadline_ms` out of a host invoke request.
///
/// `Ok(None)` when the document gave none, `Ok(Some(ms))` for one value
/// [`parse_host_invoke_deadline_ms`](crate::host_processor::parse_host_invoke_deadline_ms)
/// reads. Anything else, including the name given twice, is `Err` with what
/// was written, for the caller to report.
#[cfg(feature = "std")]
fn take_host_invoke_deadline(
    request: &mut crate::host_processor::HostInvokeRequest,
) -> Result<Option<u64>, String> {
    let Some(values) = request
        .params
        .remove(crate::host_processor::HOST_INVOKE_DEADLINE_PARAM)
    else {
        return Ok(None);
    };
    let [written] = values.as_slice() else {
        return Err(values.join(","));
    };
    match crate::host_processor::parse_host_invoke_deadline_ms(written) {
        Some(ms) => Ok(Some(ms)),
        None => Err(written.clone()),
    }
}

impl<S: ScheduledSendIdLike, const N: usize> Default for PullScheduler<S, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// The index of the ready entry that came due first, the earliest-armed of
/// those due at the same instant ([`PullScheduler::pop_ready_entry`]'s order).
///
/// Over a slice and out of line, so the queues of every capacity that keep one
/// send-id type share one copy of the scan (docs/adr/0075, docs/adr/0132).
#[inline(never)]
fn first_due<S>(entries: &[ScheduledEntry<S>], now: SchedTimePoint) -> Option<usize> {
    entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.ready_at <= now)
        .min_by_key(|(_, e)| e.ready_at)
        .map(|(idx, _)| idx)
}

/// The entry [`first_due`] would take, left where it is: the instant it came
/// due and the event it delivers to this machine's own queues
/// ([`PullScheduler::next_ready_at_with_event`]). One copy for every capacity,
/// as [`first_due`] is.
#[inline(never)]
fn next_due<S>(
    entries: &[ScheduledEntry<S>],
    now: SchedTimePoint,
) -> Option<(SchedTimePoint, Option<EventId>)> {
    entries
        .iter()
        .filter(|e| e.ready_at <= now)
        .min_by_key(|e| e.ready_at)
        .map(|e| (e.ready_at, e.own_event()))
}

/// The one way an entry reaches a full bare-metal queue: stop, and say why.
/// Out of line and of no capacity's type, so every queue shares it.
#[cfg(not(feature = "std"))]
#[cold]
#[inline(never)]
fn scheduler_full(capacity: usize) -> ! {
    panic!(
        "PullScheduler: its {capacity} slot(s) are full and a delayed send was armed: the \
         document leaves more delayed events waiting than the capacity its policy names, which \
         is a declared sce:scheduler-capacity (a proven one cannot be exceeded, docs/adr/0132)"
    )
}

/// What the engine did with one event it offered to the active configuration.
///
/// Its own type rather than a `bool`, because the obvious bool — "the
/// configuration changed" — answers `false` for two unrelated outcomes: an
/// event no transition matched at all, and a microstep of targetless
/// transitions that ran their content in place. Only the first is the discard
/// the spec's compound-state clause describes — cited at the dequeue that
/// records it — and a count keyed off that bool would report a handled event
/// as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EventOutcome {
    /// No transition matched the event in any active state, so it is discarded.
    Discarded,
    /// A transition was selected and its microstep taken.
    Taken,
}

/// What one eventless selection of the macrostep's inner loop came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Eventless {
    /// No eventless transition is enabled.
    NoneEnabled,
    /// One was, and its microstep was taken.
    Taken,
    /// One was, past the macrostep's budget, and the microstep was refused.
    Refused,
}

/// What a restored host-run invocation has left of its deadline
/// (SCE Accepted Subset §2.15).
#[cfg(feature = "std")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RestoredDeadline {
    /// The invocation had none.
    None,
    /// It comes due at this moment of the engine's own clock, which the
    /// restore worked out from the wall-clock moment the saved state holds.
    At(SchedTimePoint),
    /// It came due while the machine was away.
    Passed,
}

/// A host-run invocation a saved state listed, waiting for the first macrostep
/// the host drives to start it again ([`Engine::restored_host_invokes`]).
#[cfg(feature = "std")]
#[derive(Debug, Clone)]
pub(crate) struct RestoredHostInvoke {
    /// The request the saved machine started it with, marked
    /// [`restarted`](crate::host_processor::HostInvokeRequest::restarted).
    pub(crate) request: crate::host_processor::HostInvokeRequest,
    /// What is left of its deadline.
    pub(crate) deadline: RestoredDeadline,
}

/// A host-run invocation as a save sees it: the request it was started with and
/// the moment of the engine's clock its deadline comes due, if it has one.
#[cfg(feature = "std")]
#[derive(Debug, Clone)]
pub(crate) struct RunningHostInvoke {
    /// The request the host was handed.
    pub(crate) request: crate::host_processor::HostInvokeRequest,
    /// Whether it was started in a macrostep made for a person (docs/adr/0116,
    /// D7), which a saved state, holding no person, cannot start again for.
    pub(crate) for_a_person: bool,
    /// When its deadline comes due, `None` for an invocation without one.
    /// Already past for one that came due while a restored machine waited to
    /// start it.
    pub(crate) due_at: Option<SchedTimePoint>,
}

// ═══════════════════════════════════════════════════════════════════════════
// Engine<P> and EngineState<P>
// ═══════════════════════════════════════════════════════════════════════════

/// The SCXML execution engine.
///
/// Generic over a [`StatePolicy`] `P` that encodes the state machine structure
/// at compile time. Matches C++ `StaticExecutionEngine<StatePolicy>`.
///
/// ## The policy and the state, owned apart (docs/adr/0131)
///
/// An engine is two fields: its policy, and its [`EngineState`], which is
/// everything else. A policy hook that runs executable content is handed the
/// policy as `&mut self` and the state as `&mut EngineState<P>`, two borrows
/// of two fields, so the compiler holds them apart and nothing reached through
/// the state leads back to the policy. What needs the policy (a turn, the main
/// event loop, the dispatch of a hook, `policy()`) is a method of `Engine`;
/// everything else is a method of `EngineState`, written once. `Engine`
/// dereferences to its state, as a `Vec<T>` does to `[T]`: the owner adds the
/// policy to what the view reads and writes, and a host that holds an engine
/// calls the state's methods on it.
///
/// ## Threading (ARCHITECTURE.md "Engine Threading")
///
/// Confined to its owner by the type system: `Send`, not `Sync`, and changed
/// only through `&mut self`. Its owner-thread operations are the ones the
/// module documentation lists. Its inbox handle is `inbox()` (`EngineInbox`)
/// in the `std` profile; a bare-metal deployment declares a `BoundedInbox` and
/// hands it to `attach_inbox`, with the `bounded-inbox` feature. An engine
/// holds one of the two, never both.
///
/// ## HAL routing (SCE Protocol-Synthesis RFC §synth-5-J-2)
///
/// The std-touching surface (ticks / wake / irq-save) is reachable through
/// the [`crate::hal::Hal`] trait via the policy's [`StatePolicy::Hal`]
/// associated type. Two consumer methods on [`EngineState`]
/// — [`EngineState::hal_now_ticks_ms`] and [`EngineState::hal_wake`] — forward to
/// `<P::Hal>::*`. Generated code emits `type Hal = StdHal;` per policy by
/// default, so existing call sites read the host monotonic clock and a
/// no-op waker. A future codegen `-l rust --no-std` flag (Atomic B-β) can
/// substitute a no_std HAL impl per emitted policy without changing the
/// `Engine<P>` shape on the runtime side.
pub struct Engine<P: StatePolicy> {
    /// Generated per-SM policy struct (datamodel, last-transition flags, etc.).
    pub(crate) policy: P,
    /// Everything else of the engine, which a policy hook is handed apart from
    /// the policy (docs/adr/0131).
    pub(crate) state: EngineState<P>,
}

/// Everything of an [`Engine`] but its policy: the configuration, the queues,
/// the scheduler, the host's registrations and the counts the engine keeps
/// (docs/adr/0131).
///
/// What a [`StatePolicy`] hook is handed as `engine`, beside the policy's own
/// `&mut self`. The two are fields of the engine borrowed apart, so a hook
/// that writes the policy and raises an event through the state holds two
/// references to two places. Nothing here reaches the policy: a method that
/// needs it is [`Engine`]'s.
///
/// A host does not build one. It holds an [`Engine`], which dereferences to
/// its state, so the methods below are called on the engine itself.
pub struct EngineState<P: StatePolicy> {
    /// The configuration and what each `<history>` recorded, as Appendix D's
    /// procedures read and write them (docs/adr/0064).
    pub(crate) run_store: P::RunStore,
    /// W3C SCXML Appendix D: Internal event queue (high priority, `<raise>` + targetless sends).
    ///
    /// The concrete (per-machine, no_std-sized) queue type is supplied by the
    /// policy via [`StatePolicy::InternalQueue`], at the depth the generator
    /// proved from the document where it could (docs/adr/0076); it holds the
    /// events as numbers, and the engine drives them through
    /// [`EventQueueStorage`] (docs/adr/0068). [`raise`](Self::raise) is the
    /// only code that puts an event on it.
    pub(crate) internal_queue: P::InternalQueue,
    /// W3C SCXML Appendix D: External event queue (low priority, external sends),
    /// of the policy's [`StatePolicy::ExternalQueue`] type.
    pub(crate) external_queue: P::ExternalQueue,
    /// What the main event loop reads and writes, as numbers without this
    /// machine's types, so the code that drives the queues and keeps the counts
    /// is one copy for every machine (docs/adr/0064, docs/adr/0068).
    pub(crate) core: EngineCore,
    /// §scxml-D-enterStates, late binding: the states whose `<data>` this run
    /// has already bound — `s.isFirstEntry` is false for exactly these. The
    /// rule lives here, once, and the generated entry code asks it
    /// ([`claim_late_binding_first_entry`](Self::claim_late_binding_first_entry)).
    /// `!no_std` like the script engine it serves: without one there is no
    /// `<data>` to bind late.
    #[cfg(feature = "std")]
    pub(crate) late_bound_states: std::collections::HashSet<P::State>,
    /// §scxml-6.4: Completion callback invoked when reaching a final state.
    ///
    /// SCE Protocol-Synthesis RFC §synth-5-J-2: `Box<dyn FnMut>` is alloc-coupled and gated to
    /// `!no_std`. Embedded consumers poll [`is_in_final_state`](Self::is_in_final_state)
    /// instead; a future no_std-compatible completion ABI (extern "C" fn +
    /// userdata) lands when a consumer demands it. Mirrors the gate applied to
    /// `helpers::entry_exit::execute_*_blocks` in B-γ2d-2.
    ///
    /// The `+ Send` bound keeps `Engine<P>: Send` for any `P: Send`, so a host
    /// may move an engine onto a worker thread (a boxed closure with no
    /// auto-trait bound would otherwise make the whole struct `!Send`). The
    /// regression guard is `engine_is_send` in `tests/hello_world.rs`.
    #[cfg(feature = "std")]
    pub(crate) completion_callback: Option<Box<dyn FnMut() + Send>>,
    /// §scxml-6.2.5: handlers for the Event I/O Processor types this
    /// host serves, keyed by the `type` string a `<send>` names.
    ///
    /// Gated to `!no_std`: the registry is a heap-allocated map of boxed
    /// closures. Codegen never emits a host-processor dispatch under
    /// `--no-std` — a declared type is refused at build time there.
    #[cfg(feature = "std")]
    pub(crate) host_processors: crate::host_processor::HostProcessorRegistry,
    /// See [`EngineState::refused_host_invoke_completions`].
    #[cfg(feature = "std")]
    pub(crate) refused_host_invoke_completions: u64,
    /// Host-run invocations a restore re-armed and the engine has not yet
    /// started again, in the order a saved state listed them.
    ///
    /// Not started by the restore itself: a Rust host registers its invokers on
    /// the engine the restore returns, so at that moment nobody could run one.
    /// They start where an invocation the document entered would, at the top of
    /// the first macrostep the host drives (SCE Accepted Subset §2.15), ahead of
    /// the events the saved machine had queued.
    #[cfg(feature = "std")]
    pub(crate) restored_host_invokes: Vec<RestoredHostInvoke>,
    /// The table of the instances of each link the document imports, the
    /// dialers the host registered for them and the handle events not yet
    /// taken (docs/adr/0111, D1). Empty, and never made, in a machine that
    /// imports no link.
    #[cfg(feature = "std")]
    pub(crate) links: crate::link_table::Links,
    /// The entries of the event journal this machine's macrosteps made and the
    /// host has not taken yet, in the order made (docs/adr/0114, D1): each a
    /// fact a `<send type="sce:journal">` said, kept until the host's write of
    /// the checkpoint that holds the state that made it appends it
    /// ([`EngineState::take_journal`]). Not part of a saved state.
    #[cfg(feature = "std")]
    pub(crate) journal: Vec<crate::journal::JournalEntry<P::Principal>>,
    /// The changes the pulls of this machine's calls took in, and the
    /// observations its document said, that the host has not taken yet, in the
    /// order taken and said, each with its observed stream (docs/adr/0243, D2;
    /// docs/adr/0238, step 8): kept until the host's write of the checkpoint
    /// that holds the state that made them appends them
    /// ([`EngineState::take_observed`]). Not part of a saved state.
    #[cfg(feature = "std")]
    pub(crate) observed: Vec<crate::seam_call::ObservedChange>,
    /// The observed stream the observations this machine's document says are
    /// entries of (docs/adr/0238, step 8), as the host names it
    /// ([`EngineState::observe_into`]); `None` for a machine that is the
    /// `inbound` of none, whose observations are refused. Not part of a saved
    /// state.
    #[cfg(feature = "std")]
    pub(crate) observes: Option<&'static str>,
    /// The cursor of each observed stream this machine's calls pull, by the
    /// stream's name: what a call reads where it starts, moved by each page it
    /// takes in (docs/adr/0243, D2). The host keeps it beside the saved state,
    /// written by the write that appends the page that moved it, and hands it
    /// back to a restored machine ([`EngineState::restore_cursors`]). Empty
    /// for a stream no page moved, whose cursor is empty.
    #[cfg(feature = "std")]
    pub(crate) cursors: std::collections::BTreeMap<String, Vec<u8>>,
    /// What names the calls this machine makes for the entries of the journals
    /// it follows (docs/adr/0243, D6): given by the host
    /// ([`EngineState::follow`]), with the entry of each journal the session took
    /// last, moved as it takes another ([`Engine::took_entry`]). `None` for
    /// a machine that follows none, and for a child session, whose journal its
    /// root follows. Not part of a saved state.
    #[cfg(feature = "std")]
    pub(crate) follower: Option<Box<crate::seam_call::Follower>>,
    /// The person the macrostep now running acts for (docs/adr/0116, D7): the one the external
    /// event that began it was said for, nobody for one said for nobody (a timer, a completion,
    /// an entry of a followed journal) and before the first. A fact the macrostep says
    /// ([`EngineState::record_journal_entry`]) and a host-run invocation it starts
    /// ([`EngineState::register_invoker_for`]) are recorded as done for it: the internal events
    /// the macrostep raises carry no person (`_x.principal` is absent on them), and their work is
    /// still the run's. Not part of a saved state: the next external event sets it again. Of the
    /// policy's [`StatePolicy::Principal`] type, so a machine whose document reads no person
    /// holds a field of no size here.
    #[cfg(feature = "std")]
    pub(crate) acting: P::Principal,
    /// The factory of the routers of this machine's children (SCE_MESH.md,
    /// Child Sessions in Mesh): registered by the host on a machine it starts
    /// ([`Engine::register_child_mesh_routers`]), and on a child by the
    /// router its parent gave it, which answers for the child's children.
    #[cfg(feature = "std")]
    pub(crate) child_mesh_routers: Option<crate::host_processor::ChildMeshRouters>,
    /// The router this machine was given as a child session, shared with the
    /// send and request handlers it serves; `None` for a machine its host
    /// started, and for a child given none.
    #[cfg(feature = "std")]
    pub(crate) installed_mesh: Option<crate::host_processor::SharedChildMeshRouter>,
    /// This machine is a child a restore resumed, and its parent's factory has
    /// not been asked for its router yet (docs/adr/0045; docs/adr/0043): the
    /// restore built it before the host could register that factory, so it is
    /// asked when the factory is there ([`EngineState::start_owed_child_mesh`]).
    #[cfg(feature = "std")]
    pub(crate) child_mesh_owed: bool,
    /// §scxml-C-2: HTTP send dispatch callback — the BasicHTTP processor this
    /// build has with the `http-send` feature and only with it
    /// (docs/adr/0053). Without the feature no callback can be registered,
    /// and a BasicHTTP send is refused (see [`EngineState::perform_http_send`]).
    ///
    /// Carries the same `+ Send` bound as `completion_callback` so the engine
    /// stays host-movable; see that field for the rationale.
    #[cfg(feature = "http-send")]
    pub(crate) on_http_send: Option<crate::http::HttpSendTransport>,
    /// §scxml-6.2: Delayed event scheduler.
    ///
    /// The queue is supplied by the policy via [`StatePolicy::Scheduler`]: a
    /// [`PullScheduler`] for a document that delays or cancels a send, whose
    /// per-entry cancel-key storage is [`StatePolicy::ScheduledSendId`] —
    /// [`ElidedSendId`](crate::ElidedSendId) for cancel-free machines (no_std
    /// ring shrinks by the per-entry `send_id` string), the document's own
    /// send-id string when it uses `<cancel>`; and the zero-size
    /// [`NoDelayedSends`](crate::NoDelayedSends) for a document that does
    /// neither, which keeps no ring at all.
    pub(crate) scheduler: P::Scheduler,
    /// §scxml-5.5 + 6.3.1: Donedata payload evaluated on top-level `<final>`,
    /// lifted onto `done.invoke.<id>._event.data` by the invoking parent.
    ///
    /// Mirrors the C++ AOT `stashDonedataAtFinal` / `donedataAtFinal()` contract
    /// and the Kotlin `StateMachineEngine.donedataAtFinal` field. Populated by
    /// generated `execute_entry_actions` code on a child's top-level final and
    /// read by the parent's [`helpers::invoke_processing::raise_done_invoke`]
    /// before emitting `done.invoke.<id>`. The slot is supplied by the policy
    /// via [`StatePolicy::DoneData`]: [`SceString`], so the no_std build
    /// composes with the capped-string convention used across `EventMetadata`
    /// (B-γ2d-1), for a document with such a `<donedata>`, and the zero-size
    /// [`NoDoneData`](crate::NoDoneData), read as the empty string, for one
    /// without.
    pub(crate) donedata_at_final: P::DoneData,
    /// How many ids this machine has generated for a `<send idlocation>`: the
    /// number the last one carried. Counted per machine, not per process, so a
    /// machine's ids do not depend on what else ran beside it, and carried
    /// through a saved state, so a restored machine never hands the document an
    /// id an earlier run already did — the document may still hold it.
    pub(crate) auto_send_seq: u64,
    /// This session's one inbox (docs/adr/0084, D2; docs/adr/0147, D1): its
    /// own in the `std` profile, made by the first `inbox()` call or when the
    /// engine joins its parent's tree as a child, so an engine nobody posts to
    /// keeps no channel; or the one a deployment declared and handed over with
    /// `attach_inbox`. One, never both: two inboxes drained one after the
    /// other would apply two posts that did not overlap in time out of the
    /// order they linearized in, so the door that would make a second refuses.
    /// Its own is dropped with the engine, which refuses every post made after
    /// it. Only in a build that has an inbox: the `std` profile, or one with
    /// the `bounded-inbox` feature.
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    pub(crate) inbox: core::cell::OnceCell<crate::inbox::SessionInbox<P>>,
    /// The inboxes of the tree this session is in (ARCHITECTURE.md "Engine
    /// Threading", item 3): its own until a parent hands it the tree's
    /// ([`share_tree_inboxes_with`](EngineState::share_tree_inboxes_with)).
    #[cfg(feature = "std")]
    pub(crate) tree_inboxes: crate::inbox::TreeInboxes,
    /// Where the owner stands in draining the inbox (`crate::inbox::drain`,
    /// proved by Verus, docs/adr/0147 D4): whether a drain is under way, and
    /// how many inputs it may still take from the inbox it reached. Applying an
    /// input queues an external event, and a queued external event asks for a
    /// drain first; the drain already running is that drain, so the event
    /// joins the queue in place rather than after a drain inside a drain. Only
    /// in a build that has an inbox: the `std` profile's own, or one attached
    /// with `bounded-inbox`.
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    pub(crate) inbox_drain: crate::inbox::drain::Drain,
    /// The door's tables of the handles a host holds of what this machine
    /// keeps for it (docs/adr/0111, D3), attached with
    /// [`attach_host_handles`](Engine::attach_host_handles); `None` until a
    /// host attaches them. Only in a build that has an inbox, which a table
    /// posts its ends into.
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    pub(crate) host_handles: Option<&'static (dyn crate::host_handle::HostHandleDoor + Sync)>,
    /// What [`set_transition_observer`](EngineState::set_transition_observer) set,
    /// told each transition the engine takes (docs/adr/0089); `None` until a
    /// host sets one. Absent from a build without the feature, so such a build
    /// carries neither the field nor the check.
    #[cfg(feature = "transition-observer")]
    pub(crate) transition_observer: Option<crate::transition_observer::Observer<P::State>>,
    /// What [`set_trace_port`](EngineState::set_trace_port) set, told each
    /// step the engine takes (docs/adr/0115, D4), and the step being told.
    /// Absent from a build without the feature, so such a build carries
    /// neither the field nor the calls.
    #[cfg(feature = "trace-port")]
    pub(crate) trace: crate::trace_port::Recorder,
    /// What [`set_inbox_port`](EngineState::set_inbox_port) set, told each
    /// item that enters the external queue and whether a drain of the inbox
    /// put it there (docs/adr/0147, D3). Absent from a build without the
    /// feature, so such a build carries neither the field nor the calls.
    #[cfg(feature = "inbox-port")]
    pub(crate) inbox_port: crate::inbox_port::Teller,
}

/// The policy of a new [`Engine`] and every field of its [`EngineState`] with
/// the value it starts at, handed to `$consumer!` as `policy: value;` and a list
/// of `field: value,` (attributes kept).
///
/// The one list the two constructors share, [`Engine::new_in_place_with`] (which
/// writes each field to a slot) and `Engine::new_const` (which builds the engine
/// in a constant expression), so a field added to the struct is given its
/// starting value once. Every starting value is a constant but the policy's: the empty
/// queues are their storage type's constant and the state the engine names
/// before it initialises is a number in the tables (docs/adr/0070), so the two
/// differ only in how they place the fields.
macro_rules! engine_initial_fields {
    (
        $consumer:ident;
        policy: $policy:expr,
    ) => {
        $consumer! {
            policy: $policy;
            run_store: <P::RunStore as RunStorage>::EMPTY,
            internal_queue: <P::InternalQueue as EventQueueStorage<P::Payload>>::EMPTY,
            external_queue:
                <P::ExternalQueue as EventQueueStorage<P::Payload, P::Principal>>::EMPTY,
            core: EngineCore::new(P::TABLES.default_state),
            #[cfg(feature = "std")]
            late_bound_states: std::collections::HashSet::new(),
            #[cfg(feature = "std")]
            completion_callback: None,
            #[cfg(feature = "std")]
            host_processors: Default::default(),
            #[cfg(feature = "std")]
            refused_host_invoke_completions: 0,
            #[cfg(feature = "std")]
            restored_host_invokes: Vec::new(),
            #[cfg(feature = "std")]
            links: crate::link_table::Links::new(),
            #[cfg(feature = "std")]
            journal: Vec::new(),
            #[cfg(feature = "std")]
            observed: Vec::new(),
            #[cfg(feature = "std")]
            observes: None,
            #[cfg(feature = "std")]
            cursors: std::collections::BTreeMap::new(),
            #[cfg(feature = "std")]
            follower: None,
            #[cfg(feature = "std")]
            acting: <P::Principal as PrincipalSlot>::NOBODY,
            #[cfg(feature = "std")]
            child_mesh_routers: None,
            #[cfg(feature = "std")]
            installed_mesh: None,
            #[cfg(feature = "std")]
            child_mesh_owed: false,
            #[cfg(feature = "http-send")]
            on_http_send: None,
            scheduler: <P::Scheduler as SchedulerOps>::EMPTY,
            donedata_at_final: <P::DoneData as DoneDataStorage>::EMPTY,
            auto_send_seq: 0,
            #[cfg(any(feature = "std", feature = "bounded-inbox"))]
            inbox: core::cell::OnceCell::new(),
            #[cfg(feature = "std")]
            tree_inboxes: crate::inbox::TreeInboxes::default(),
            #[cfg(any(feature = "std", feature = "bounded-inbox"))]
            inbox_drain: crate::inbox::drain::Drain::idle(),
            #[cfg(any(feature = "std", feature = "bounded-inbox"))]
            host_handles: None,
            #[cfg(feature = "transition-observer")]
            transition_observer: None,
            #[cfg(feature = "trace-port")]
            trace: crate::trace_port::Recorder::new(),
            #[cfg(feature = "inbox-port")]
            inbox_port: crate::inbox_port::Teller::new(),
        }
    };
}

impl<P: StatePolicy> Engine<P> {
    // ════════════════════════════════════════
    // Construction
    // ════════════════════════════════════════

    /// Construct a new engine with the given policy instance.
    ///
    /// The initial state is set to `P::initial_state()`. The engine is not yet
    /// running — call [`initialize`](Self::initialize) to enter the initial
    /// configuration and begin processing events.
    ///
    /// [`new_in_place`](Self::new_in_place) into a slot of its own, handed back
    /// by value: a caller that keeps the engine in a `static`, a pool's slot or
    /// a box builds it there instead (docs/adr/0175).
    pub fn new(policy: P) -> Self {
        crate::place::by_value(|slot| Self::new_in_place(slot, policy))
    }

    /// Construct a new engine with the given policy instance, inside `slot`.
    ///
    /// The same engine [`new`](Self::new) returns, built where it is going to
    /// live. `new` hands the engine back by value, so a caller that keeps it in
    /// a `static` or in a pool slot first holds all of it on its own stack, which
    /// is the stack a bare-metal program has least of: the engine is as large as
    /// its policy's queues and scheduler, and for a machine that carries
    /// delayed sends that is kilobytes. This writes each field to the slot and
    /// keeps no copy of the engine, in a debug build as in an optimized one.
    /// The policy is the caller's value, moved in; one built where it lives is
    /// written by [`new_in_place_with`](Self::new_in_place_with).
    ///
    /// Returns the engine, now initialised, for the caller to use through the
    /// reference. The slot may be uninitialised, and anything it held is
    /// overwritten without being dropped.
    #[inline]
    pub fn new_in_place(slot: &mut core::mem::MaybeUninit<Self>, policy: P) -> &mut Self {
        match Self::new_in_place_with(slot, |place| {
            Ok::<_, core::convert::Infallible>(place.write(policy))
        }) {
            Ok(engine) => engine,
            Err(never) => match never {},
        }
    }

    /// Construct a new engine inside `slot`, its policy written by `init` into
    /// the engine's own policy field (docs/adr/0175, D3).
    ///
    /// The engine [`new_in_place`](Self::new_in_place) builds, with no copy of
    /// the policy either: `init` is handed the field the policy lives in and
    /// writes it there (a generated policy's `<constructor>_in_place`), and
    /// returns a reference to what it wrote. The rest of the engine is written
    /// after it, one field at a time (`place::put`), so no frame holds more of
    /// the engine than its largest field.
    ///
    /// An `init` that refuses has its refusal handed back and leaves the slot
    /// as it found it: nothing of the engine is written, and nothing is dropped,
    /// so what `init` wrote before it refused and did not drop is never dropped.
    ///
    /// Out of line, so a program that builds a machine in more than one place
    /// carries its constructor once: every starting value but the policy is a
    /// constant written where it lives (docs/adr/0070), so the call costs no
    /// temporary on any stack.
    ///
    /// # Panics
    ///
    /// When the reference `init` returns is not to the policy field it was
    /// handed ([`place::try_init`](crate::place::try_init)).
    #[inline(never)]
    pub fn new_in_place_with<E>(
        slot: &mut core::mem::MaybeUninit<Self>,
        init: impl FnOnce(&mut core::mem::MaybeUninit<P>) -> Result<&mut P, E>,
    ) -> Result<&mut Self, E> {
        let engine = slot.as_mut_ptr();
        // One list is both the writes and the compile-time check that no field
        // is missing: the closure destructures the engine naming every field
        // once, so a field added to the struct and not listed below is a
        // compile error and not a slot left uninitialised.
        macro_rules! write_fields {
            (policy: $init:expr; $($(#[$attr:meta])* $field:ident : $value:expr,)*) => {
                // SAFETY: `engine` is the slot's address, which is valid for
                // writes of an `Engine<P>` and aligned for it, so the address of
                // its policy field is valid and aligned for a `P`, the layout of
                // a `MaybeUninit<P>`; the reference is the only one to that
                // field while it lives, and none is formed to the rest.
                let policy = unsafe {
                    &mut *core::ptr::addr_of_mut!((*engine).policy)
                        .cast::<core::mem::MaybeUninit<P>>()
                };
                // The policy first, so an initializer that refuses leaves the
                // slot as it found it.
                crate::place::try_init(policy, $init)?;
                // SAFETY: as above for each field of the state, which is written
                // exactly once, through its own address, so no reference to
                // uninitialised memory is formed.
                unsafe {
                    $(
                        $(#[$attr])*
                        crate::place::put(core::ptr::addr_of_mut!((*engine).state.$field), || $value);
                    )*
                }
                let _every_field_is_listed = |engine: &Self| {
                    let Self {
                        policy: _,
                        state: EngineState { $($(#[$attr])* $field: _,)* },
                    } = engine;
                };
            };
        }
        engine_initial_fields! {
            write_fields;
            policy: init,
        }
        // SAFETY: the policy and every field of the state were written above,
        // and the check beside them makes that a property of the source.
        let engine = unsafe { slot.assume_init_mut() };
        Ok(engine)
    }

    /// Construct a new engine in a heap slot, its policy written by `init` as
    /// [`new_in_place_with`](Self::new_in_place_with) writes it: the engine a
    /// host keeps in a box, of which no copy is made on any stack
    /// (docs/adr/0175, D3). A refusal of `init` frees the slot and is handed
    /// back.
    ///
    /// # Panics
    ///
    /// As [`new_in_place_with`](Self::new_in_place_with).
    #[cfg(feature = "std")]
    pub fn new_boxed_with<E>(
        init: impl FnOnce(&mut core::mem::MaybeUninit<P>) -> Result<&mut P, E>,
    ) -> Result<Box<Self>, E> {
        crate::place::try_boxed(|slot| Self::new_in_place_with(slot, init))
    }

    /// Construct a new engine in a constant expression, for a `static` or a
    /// `const` that a bare-metal program places in a section of its choosing.
    ///
    /// The same engine [`new`](Self::new) returns, with nothing computed at run
    /// time: the empty queues are their storage type's constant
    /// ([`EventQueueStorage::EMPTY`]), the state it names before it initialises
    /// is the tables' number, and the rest of the engine starts at the zeroes
    /// and empties every constructor gives it. The program keeps no copy of it on
    /// any stack and runs no code at start-up, which [`new_in_place`](Self::new_in_place)
    /// still needs a call to do. The policy is the caller's to build in a
    /// constant expression; a generated policy that can be offers `new_const`.
    ///
    /// Only where the engine holds nothing the heap makes: the `std` profile
    /// keeps a hash set of late-bound states and a registry of host processors,
    /// and neither can be built in a constant expression, so a host there builds
    /// its engine with [`new`](Self::new) (and holds it in a `LazyLock` or a
    /// `OnceLock` if it must be a `static`).
    #[cfg(not(feature = "std"))]
    pub const fn new_const(policy: P) -> Self {
        macro_rules! struct_literal {
            (policy: $policy:expr; $($(#[$attr:meta])* $field:ident : $value:expr,)*) => {
                Self {
                    policy: $policy,
                    state: EngineState { $($(#[$attr])* $field: $value,)* },
                }
            };
        }
        engine_initial_fields! {
            struct_literal;
            policy: policy,
        }
    }

    // ════════════════════════════════════════
    // Scheduler clock readers (per-build cfg-branched, HAL-routed under no_std)
    // ════════════════════════════════════════

    /// Open a turn: take the single [`clock`](EngineState::clock) reading that
    /// everything inside it uses.
    ///
    /// Returns whether this call is the one that opened it, which
    /// [`end_turn`](EngineState::end_turn) needs so a nested entry point
    /// ([`process_event`](Self::process_event) delegating to
    /// [`step`](Self::step), [`tick`](Self::tick) doing the same) does not
    /// close the outer turn early.
    ///
    /// §scxml-6.2.2 makes a delay the wait the DOCUMENT asks for — "how long
    /// the processor should wait before dispatching the message". Time the
    /// host spent descheduled between two statements of one microstep is not
    /// part of any delay the document wrote, so it must not reach the
    /// deadline. Reading the clock per statement instead was two defects at
    /// once, both measured on this backend:
    ///
    /// - Two `<send delay>`s executed by one `<onentry>` took a reading each,
    ///   so a host descheduled between them by more than the gap between their
    ///   delays got the later send's deadline first — and the engine then
    ///   dispatched them in that order, so the document's `<cancel>` arrived
    ///   after the event it named. Which of two events the author ordered
    ///   arrives first became a fact about the host's scheduler.
    /// - The dispatch loop in [`tick`](Self::tick) re-read it on every pass, so
    ///   a tick slow enough to cross the next deadline dispatched that entry
    ///   too, then the one after it — the engine chasing deadlines its own
    ///   slowness created, in a loop the host cannot get between.
    ///
    /// Neither is reachable from a clock that is read once per turn.
    ///
    /// The reading and the latch are [`EngineCore::open_turn`], one copy for
    /// every machine. What stays here is what needs the machine: its HAL, and
    /// the sessions it invoked.
    #[inline]
    fn begin_turn(&mut self) -> bool {
        let opened = self.state.core.open_turn(EngineState::<P>::HAL_NOW);
        // docs/adr/0172, D2 and D3: the turn's sample is taken where its clock
        // is read, from the same reading, so an input and `_x.now_ms` are as
        // fixed for the turn as every deadline of it is. Only by the call that
        // opened it: a nested one finds the sample taken.
        if opened {
            let now_us = self.state.core.sched_now(EngineState::<P>::HAL_NOW);
            self.policy.open_turn(now_us / 1_000);
        }
        // §scxml-6.4: a host-owned clock is a value, so the sessions this one
        // invoked hold the reading of the moment they started; they are moved
        // to this turn's before anything in it reaches them. Only by the call
        // that opened the turn: a nested one finds them moved already.
        if opened && matches!(self.state.core.clock, SceClock::Manual(_)) {
            self.policy.follow_clock_in_children(self.state.core.clock);
        }
        opened
    }

    // ════════════════════════════════════════
    // The journals the session follows (docs/adr/0114, D4)
    // ════════════════════════════════════════

    /// The session takes the entry at `position` of `journal` now: called by
    /// the host between two turns, before it raises the entry's event. A call
    /// the entry's macrostep starts is made for that entry (docs/adr/0243, D6),
    /// and from the turn that takes it on `_x.position` reads the greatest
    /// position the session took in (docs/adr/0116, "Amendment of 2026-12-25").
    pub fn took_entry(&mut self, journal: &str, position: u64) {
        #[cfg(feature = "std")]
        {
            if let Some(follower) = self.state.follower.as_mut() {
                follower.taken.insert(journal.to_string(), position);
            }
        }
        #[cfg(not(feature = "std"))]
        let _ = journal;
        self.policy.took_position(position);
    }

    /// Hold `position`, the greatest position of the entries the session took
    /// in before the save this machine was restored from, which the host keeps
    /// beside the saved state: what `_x.position` reads until the session takes
    /// a later entry (docs/adr/0116, "Amendment of 2026-12-25"). Called by the
    /// host that restored the machine, before it drives it.
    pub fn restore_position(&mut self, position: u64) {
        self.policy.took_position(position);
    }

    // ════════════════════════════════════════
    // The inbox (docs/adr/0084, ARCHITECTURE.md "Engine Threading")
    // ════════════════════════════════════════

    /// This engine's inbox: the handle a thread that does not own the engine
    /// posts external events and host-run invocations' endings through.
    ///
    /// Thread-safe, as is every clone of it; everything else of the engine
    /// that changes it is an owner-thread operation. What is posted is applied
    /// by the owner at its next macrostep boundary, before the external queue
    /// is consulted, or sooner, when the owner puts an event of its own on
    /// that queue first: the posts go ahead of that event, as they arrived
    /// ahead of it. Each is applied in the order the inbox took it, by the
    /// owner-thread operation of the same name. Unbounded, so `post` is
    /// refused only once this engine is gone, or when the input names a
    /// session the tree does not hold. A post taken before the first run is
    /// applied at that run's first boundary at the latest.
    ///
    /// An ending that names a child session of the tree is posted straight to
    /// that child's inbox, and the child applies it (ARCHITECTURE.md "Engine
    /// Threading", item 3).
    ///
    /// # Panics
    ///
    /// When a bounded inbox was attached to this engine
    /// ([`attach_inbox`](Self::attach_inbox)): a session has one inbox
    /// (docs/adr/0084, D2), and that one is it. A second, drained after the
    /// first, would take two posts that did not overlap in time out of the
    /// order they linearized in (docs/adr/0147, D1). A panic rather than a
    /// `Result`, because this is wiring a host writes once, as its
    /// registration of an event processor is.
    #[cfg(feature = "std")]
    pub fn inbox(&self) -> crate::inbox::EngineInbox<P> {
        crate::inbox::EngineInbox::of(self.owned_inbox())
    }

    /// This session's own inbox, made in the tree it is in now if it has no
    /// inbox yet. Refused, as [`inbox`](Self::inbox) says, when the session's
    /// one inbox is a bounded one attached to it.
    #[cfg(feature = "std")]
    fn owned_inbox(&self) -> &crate::inbox::OwnedInbox {
        self.state
            .inbox
            .get_or_init(|| {
                crate::inbox::SessionInbox::Owned(crate::inbox::OwnedInbox::new(
                    self.policy.own_session_id(),
                    self.state.tree_inboxes.clone(),
                    self.state.links.book.clone(),
                ))
            })
            .owned()
            .expect(
                "Engine::inbox on an engine a bounded inbox is attached to: a session has one \
                 inbox (docs/adr/0084, D2), and two drained one after the other would take \
                 posts out of the order they linearized in",
            )
    }

    /// Be in `tree`, the tree's inboxes, and hand it on to every child this
    /// session holds now: a child a restore resumed holds children of its own,
    /// resumed with it before its parent could hand it anything.
    #[cfg(feature = "std")]
    pub fn adopt_tree_inboxes(&mut self, tree: &crate::inbox::TreeInboxes) {
        self.state.tree_inboxes = tree.clone();
        self.owned_inbox().join(tree);
        self.policy.adopt_tree_inboxes_in_children(tree);
    }

    /// The child session this machine was to be has had its start refused
    /// (docs/adr/0096), so it never ran: what its parent gave it before the
    /// start is withdrawn. Its Mesh router is told the session ended and its
    /// inbox leaves the tree's directory, with nothing applied, since a session
    /// that never started takes no input.
    #[cfg(feature = "std")]
    pub(crate) fn withdraw_unstarted_child(&mut self) {
        self.state.detach_mesh();
        self.state.tree_inboxes.remove(self.policy.own_session_id());
    }

    /// The child session this machine is has ended, by reaching a top-level
    /// `<final>` or because its parent stopped it: its inbox leaves the tree's
    /// directory, so a post naming it is refused from then on, and what the
    /// inbox still holds is applied now, as at the end of a run. An ending
    /// finds its invocation over and is refused by the token check
    /// (ARCHITECTURE.md "Engine Threading", item 3). The generated parent
    /// calls it where it tells the child's Mesh router the session ended.
    #[cfg(feature = "std")]
    pub fn leave_tree_inboxes(&mut self) {
        self.state.tree_inboxes.remove(self.policy.own_session_id());
        let opened = self.begin_turn();
        self.run_main_event_loop();
        self.state.end_turn(opened);
    }

    /// Make `inbox`, which the deployment declared in a `static`, this
    /// session's one inbox, drained at each macrostep boundary of this engine
    /// and before an event of its own joins its external queue: the
    /// bare-metal profile's inbox, whose capacity the deployment names
    /// (`BoundedInbox`). Replaces one attached before; what that one still
    /// holds stays in it.
    ///
    /// In the `std` profile the inbox records this engine's session id here,
    /// so a post resolves an ending's address against it when it is posted
    /// (ARCHITECTURE.md "Engine Threading", item 3). An engine's id is fixed
    /// from its construction (a restore binds the saved one before it builds
    /// the engine), so attaching is the one moment it can change for the
    /// inbox: attached to another engine, it answers for that one.
    ///
    /// The inbox outlives the engine, and what it took for an engine attached
    /// before is applied by this one, so in the `std` profile this engine's
    /// host-run starts are given tokens no engine attached to it gave
    /// (docs/adr/0084, D2): an ending it holds for an earlier engine's start is
    /// refused by the token check.
    ///
    /// Only with the crate's `bounded-inbox` feature, which `std` asks for.
    ///
    /// # Panics
    ///
    /// In the `std` profile, when this engine's own inbox was made, by
    /// `inbox()` or by joining its parent's tree as a child: a session has one
    /// inbox (docs/adr/0084, D2), and that one is it. A session a bare-metal
    /// crate's code drives is attached its inbox before anything asks for one.
    #[cfg(all(
        feature = "bounded-inbox",
        target_has_atomic = "32",
        target_has_atomic = "ptr"
    ))]
    pub fn attach_inbox<W: Hal + 'static, const N: usize>(
        &mut self,
        inbox: &'static crate::inbox::BoundedInbox<P, N, W>,
    ) where
        crate::inbox::InboxInputOf<P>: Send,
    {
        #[cfg(feature = "std")]
        {
            assert!(
                self.state
                    .inbox
                    .get()
                    .and_then(crate::inbox::SessionInbox::owned)
                    .is_none(),
                "Engine::attach_inbox on an engine whose own inbox was made: a session has one \
                 inbox (docs/adr/0084, D2), and two drained one after the other would take \
                 posts out of the order they linearized in"
            );
            inbox.attached_to(self.policy.own_session_id());
        }
        let source: crate::inbox::AttachedInbox<P> = inbox;
        self.state.inbox = core::cell::OnceCell::from(crate::inbox::SessionInbox::Attached(source));
        // docs/adr/0084, D2: the tokens this engine gave before it was attached
        // count for the engine attached to the inbox next, and the ones engines
        // attached to it before gave count for this one.
        #[cfg(feature = "std")]
        self.state.count_host_invoke_tokens_with_attached_inbox();
    }

    /// Attach `door`, the door's tables of the handles a host holds of what
    /// this machine keeps for it (docs/adr/0111, D3): a generated
    /// `<Machine>HostHandles`, made over the entries the host's door is made
    /// over and posting into this engine's inbox. From then on a
    /// `<sce:handle-end>` ends the handle it names, the engine tells the table
    /// each end of a handle it takes off its external queue, posts the ends a
    /// table held for a full inbox once it has drained the inbox, and ends
    /// every handle still held when the run ends. Attaching again replaces the
    /// door attached.
    ///
    /// A machine whose door is not attached holds no handle: an index its
    /// datamodel holds names no entry, and `<sce:handle-end>` ends nothing.
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    pub fn attach_host_handles(
        &mut self,
        door: &'static (dyn crate::host_handle::HostHandleDoor + Sync),
    ) {
        self.state.host_handles = Some(door);
    }

    // ════════════════════════════════════════
    // The policy's hooks, handed the state apart from the policy
    // ════════════════════════════════════════

    /// Run `f` with the policy and the state borrowed apart: the one route by
    /// which this engine calls a policy method that takes the state.
    ///
    /// The two are fields of the engine, so the borrows are disjoint by
    /// construction and the compiler checks them. A hook holds `&mut P` and
    /// `&mut EngineState<P>`, and nothing it reaches through the state leads
    /// back to the policy, `policy()` included, which is `Engine`'s
    /// (docs/adr/0131).
    fn with_policy<R>(&mut self, f: impl FnOnce(&mut P, &mut EngineState<P>) -> R) -> R {
        f(&mut self.policy, &mut self.state)
    }

    /// docs/adr/0045: resume each of `children`, the running children a saved
    /// tree of sessions holds, in the order given, each restored where it stood
    /// ([`StatePolicy::resume_child`]). Nothing starts and nothing is sent; the
    /// first refusal stops the restore, and names the child by its path.
    #[cfg(feature = "std")]
    pub(crate) fn resume_children(
        &mut self,
        children: &[crate::saved_state::SavedChild],
        wall_now_ms: u64,
    ) -> Result<(), crate::saved_state::StateRefusal> {
        self.with_policy(|policy, engine| {
            children.iter().enumerate().try_for_each(|(i, child)| {
                policy
                    .resume_child(child, engine, wall_now_ms)
                    .map_err(|refusal| refusal.within(&format!("invokes[{i}].session")))
            })
        })
    }

    /// §scxml-6.4: start the child session of each `<invoke>` in `ids` again,
    /// in the order given — what a restore does for the invocations a saved
    /// state lists, since a child is not saved and the process that ran it is
    /// gone.
    ///
    /// Started as entering the invoking state starts them: each is deferred,
    /// then [`execute_pending_invokes`](StatePolicy::execute_pending_invokes)
    /// runs them together, so a child that ends as it starts raises
    /// `done.invoke` the way it would have. `std` only, as the saved state is.
    #[cfg(feature = "std")]
    pub(crate) fn restart_invokes(&mut self, ids: &[&str]) {
        if ids.is_empty() {
            return;
        }
        self.with_policy(|policy, engine| {
            for id in ids {
                policy.restart_invoke(id, engine);
            }
            policy.execute_pending_invokes(engine);
        });
    }

    /// Appendix D's exitInterpreter (§scxml-D-exitInterpreter): exit every
    /// state still in the configuration, innermost first, each as exitStates
    /// exits one — its `<onexit>`, then its invocations cancelled, then it
    /// leaves the configuration — and stop running.
    ///
    /// Reached two ways, the two the procedure names: the main event loop
    /// ends because the run entered a top-level `<final>`, or the host stops
    /// a run that has not ended. Runs once per run.
    pub(crate) fn exit_interpreter(&mut self) {
        // Called outside a turn, where no event is being processed: the exits
        // are handed no data (docs/adr/0124). The same procedure the main loop
        // ends a run with, one body for every machine (docs/adr/0135).
        exit_interpreter(&mut EngineHost::new(self, None));
    }

    /// Execute the policy's `initialize_data_model`, which establishes the
    /// script session and fails when it cannot (docs/adr/0096).
    pub(crate) fn initialize_data_model_dispatch(&mut self) -> Result<(), P::StartFailure> {
        self.with_policy(|policy, engine| policy.initialize_data_model(engine))
    }

    // ════════════════════════════════════════
    // Lifecycle (matches C++ public API)
    // ════════════════════════════════════════

    /// Whether a host that runs this machine as a ROOT — started by the host,
    /// not by an `<invoke>` — should refuse to start it, and why.
    ///
    /// §scxml-6.2.4: `#_parent` names the session that invoked this one, and
    /// a root has none. The document is still valid and
    /// [`initialize`](Self::initialize) still runs it — each such send then
    /// raises `error.communication`, which is the default. This answers for a
    /// host that would rather not start it at all; it reads
    /// [`StatePolicy::NEEDS_PARENT`], the manifest's `needs_parent`.
    pub fn root_start_refusal() -> Option<RootStartRefusal> {
        P::NEEDS_PARENT.then_some(RootStartRefusal::NeedsParent)
    }

    /// [`initialize`](Self::initialize), for a host that refuses to start a
    /// machine needing a parent as a root ([`Self::root_start_refusal`]).
    ///
    /// It refuses for either of two reasons: a machine that needs a parent,
    /// before anything is established, and a machine whose script session
    /// cannot be established ([`RootStartRefusal::ScriptSession`],
    /// docs/adr/0096). A refusal starts nothing: no state is entered and no
    /// executable content runs, so the engine is as [`new`](Self::new) left it.
    pub fn initialize_as_root(&mut self) -> Result<(), RootStartRefusal> {
        if let Some(refusal) = Self::root_start_refusal() {
            return Err(refusal);
        }
        self.initialize()
            .map_err(|failure| RootStartRefusal::ScriptSession(failure.into()))
    }

    /// Enter the initial configuration and run the macrostep loop until stable.
    ///
    /// Matches C++ `StaticExecutionEngine::initialize()`. §scxml-5.3
    /// guarantees datamodel initialization happens before any state entry.
    ///
    /// # Errors
    ///
    /// A machine with a script engine establishes its script session first,
    /// and one whose session cannot be established is not started
    /// (docs/adr/0096): the error names the step that failed, no state is
    /// entered, no executable content runs, no event is taken and the engine is
    /// not running. A machine without a script engine has
    /// [`core::convert::Infallible`] as its
    /// [`StartFailure`](StatePolicy::StartFailure), so its start cannot fail
    /// and a host writes `engine.initialize().unwrap_or_else(|never| match never {})`
    /// (`let Ok(()) = …` says the same from Rust 1.82; this crate claims 1.75).
    ///
    /// One body per machine, out of line: a host starts a machine from more
    /// than one place, and each place is a call rather than a copy of the
    /// turn's opening and closing around the start.
    #[must_use = "a start refused for its script session entered nothing, and the machine is not running"]
    #[inline(never)]
    pub fn initialize(&mut self) -> Result<(), P::StartFailure> {
        // §scxml-3.13: entering the initial configuration is one turn, and the
        // `<onentry>` handlers it runs arm their `<send delay>`s against one
        // instant — see `begin_turn` for what reading the clock per `<send>`
        // did to two of them.
        let opened = self.begin_turn();
        let started = self.initialize_in_turn();
        self.state.end_turn(opened);
        started
    }

    fn initialize_in_turn(&mut self) -> Result<(), P::StartFailure> {
        // docs/adr/0132: a run starts with nothing waiting in the delayed-send
        // queue. What an ended run left is that run's own, which a new run is
        // not delivered, and the capacity the generator proves counts what one
        // run arms. The events its internal queue still held are that run's own
        // for the same reason: a run ends where Appendix D exits the
        // interpreter, and one that ended in a top-level `<final>` with events
        // raised, or was stopped in a macrostep its budget cut short, leaves
        // them there, and a new run is delivered none. The macrostep the start
        // begins has its whole budget, nothing of it stopped, and no error
        // chain under way. The counts of macrosteps stopped at the budget are
        // the engine's over its life and are kept.
        //
        // Emptied before the datamodel is, as Appendix D's interpret makes the
        // queues before it initialises the datamodel: a `<data>` or a top-level
        // `<script>` that fails raises `error.execution` there, and that event
        // is the new run's own, which it takes.
        self.state.scheduler = <P::Scheduler as SchedulerOps>::EMPTY;
        self.state.internal_queue = <P::InternalQueue as EventQueueStorage<P::Payload>>::EMPTY;
        let main_loop = &mut self.state.core.main_loop;
        main_loop.macrostep_microsteps_taken = 0;
        main_loop.macrostep_truncated = false;
        main_loop.error_cascade_depth = 0;

        // §scxml-5.3: Initialize datamodel before any state entry. It
        // establishes the script session first, and a session that cannot be
        // established refuses the start here, before the run is marked
        // running, so nothing below is reached (docs/adr/0096).
        if concepts::has_data_model_init::<P>() {
            self.initialize_data_model_dispatch()?;
        }

        self.state.core.main_loop.is_running = true;
        self.state.core.main_loop.terminal_state = None;
        self.state.core.interpreter_exited = false;
        #[cfg(feature = "std")]
        self.state.late_bound_states.clear();

        // §scxml-D-interpret: enterStates([doc.initialTransition]) — the
        // document's own initial transition, whose source is the `<scxml>`
        // element, entered by the same procedure every microstep enters by.
        // It may name several states and a `<history>`, so it is a target
        // list, not a leaf to walk down to.
        debug_assert_eq!(
            P::TABLES.check(),
            Ok(()),
            "the generated tables break a rule Appendix D's procedures assume"
        );
        // The entry and the main event loop after it are one turn of the loop,
        // over one workspace (`Turn::enter_initial_configuration`).
        log_event!(ENGINE_INITIALIZE_ENTERING);
        self.run_turn(true, None);
        log_event!(ENGINE_INITIALIZE_SETTLED);

        // §scxml-6.4: Fire completion callback if we reached a final state during init.
        // The main event loop has already run exitInterpreter, so the child's
        // `<onexit>` sends are queued ahead of the done.invoke this raises.
        // SCE Protocol-Synthesis RFC §synth-5-J-2: Box<dyn FnMut> callback is alloc-coupled and gated
        // to `!no_std` (see field declaration above).
        #[cfg(feature = "std")]
        if self.state.is_in_final_state() {
            if let Some(cb) = self.state.completion_callback.as_mut() {
                log_event!(ENGINE_INITIALIZE_REACHED_FINAL);
                cb();
            }
        }
        Ok(())
    }

    /// Enter a configuration this machine was already in, WITHOUT running
    /// `<onentry>`.
    ///
    /// [`initialize`](Self::initialize) is the other door and the contrast is
    /// the whole point: it enters the document's initial configuration and runs
    /// the entry actions of every state on the way in. This one enters a
    /// configuration the caller names and runs none of them. A host that has
    /// persisted where a machine was, and is bringing it back in a new process,
    /// wants the second: §scxml-3.8 entry actions are "executed when the state
    /// is entered", and re-executing them is a replay of what the earlier run
    /// already did — an `<onentry><send>` would post its event a second time,
    /// to a peer that already received it.
    ///
    /// # What it takes, and why two arguments
    ///
    /// Exactly what the two readers on this engine publish:
    /// [`get_active_states`](EngineState::get_active_states) and
    /// [`get_current_state`](EngineState::get_current_state). Handing back both is not
    /// redundancy — for a machine with `<parallel>` states the configuration
    /// does not determine the current state. `current_state` is the atomic
    /// state under the first target of the last transition taken, so which
    /// region it sits in is a fact about the transition history rather than
    /// about the configuration, and a chain alone cannot recover it. For a
    /// machine without parallel states `current` is the chain's leaf and the
    /// check below simply confirms the caller agrees.
    ///
    /// # What it refuses
    ///
    /// Every chain that is not a configuration of THIS document — see
    /// [`configuration::validate`](crate::helpers::configuration::validate) for
    /// the rules and [`ConfigurationRejection`] for what each refusal says. Validation runs before any mutation, so a
    /// refused call leaves the engine exactly as it was; entering "near" the
    /// requested configuration is the one outcome this door must never produce,
    /// because a host has no way to detect it afterwards.
    ///
    /// It also refuses a machine whose script session cannot be established,
    /// with [`ConfigurationRejection::ScriptSessionUnavailable`] naming the step
    /// that failed (docs/adr/0096): the session is established before anything
    /// of the engine is touched, so that refusal too leaves the engine as it was.
    ///
    /// # What it does not do
    ///
    /// - No `<onentry>`, and no `<onexit>`: no state is entered or left.
    /// - No macrostep. [`initialize`](Self::initialize) settles the machine
    ///   before returning; this does not, because the configuration handed in
    ///   was already a settled one — running the loop here could take an
    ///   eventless transition the earlier run had no reason to take, and fire
    ///   the `<send>`s on the way. The host drives the machine on from here
    ///   with [`step`](Self::step) or [`tick`](Self::tick) as it otherwise
    ///   would.
    /// - No datamodel restore. §scxml-5.3 declaration still runs, so the
    ///   variables exist with their document defaults and a host can then put
    ///   its saved values back through `IScriptEngine` — the engine does not
    ///   persist datamodel state and does not pretend to. (Plain code span, not
    ///   an intra-doc link: `scripting` is gated out of the no_std docs profile,
    ///   where a link to it cannot resolve.)
    pub fn enter_at(
        &mut self,
        configuration: &[P::State],
        current: P::State,
    ) -> Result<(), ConfigurationRejection<P::State>> {
        // Before anything is touched: a rejection must not half-enter.
        crate::helpers::configuration::validate::<P>(configuration, current)?;

        // §scxml-5.3: the datamodel is declared before anything can read it.
        // This is not a state entry action — `<datamodel>` holds `<data>`, not
        // executable content — so it runs here for the same reason it runs in
        // `initialize`: a `cond` or an `assign` evaluated after this call would
        // otherwise reference variables that were never declared. It
        // establishes the script session first, and a session that cannot be
        // established refuses the entry before anything of the engine is
        // touched, as a configuration of another document is (docs/adr/0096).
        if concepts::has_data_model_init::<P>() {
            self.initialize_data_model_dispatch().map_err(|failure| {
                ConfigurationRejection::ScriptSessionUnavailable(failure.into())
            })?;
        }

        self.state.core.current_state = P::state_id(current);
        self.state.core.interpreter_exited = false;
        // The restored states were entered by the run being resumed, so their
        // late-bound `<data>` is that run's — the host restores it, and a later
        // re-entry must not bind it again (§scxml-D-enterStates isFirstEntry).
        #[cfg(feature = "std")]
        {
            self.state.late_bound_states = configuration.iter().copied().collect();
        }
        // A configuration restored AT a top-level `<final>` is a run that has
        // already ended there; any other is still running.
        self.state.core.main_loop.terminal_state =
            if P::is_final_state(current) && P::get_parent(current).is_none() {
                Some(P::state_id(current))
            } else {
                None
            };

        // §scxml-3.4: the configuration is the engine's, kept as numbers.
        self.state
            .run_store
            .view_mut()
            .set_configuration(configuration.iter().map(|&state| P::state_id(state)));

        self.state.core.main_loop.is_running = true;
        Ok(())
    }

    /// Process one macrostep: drain queues and run eventless transitions.
    ///
    /// Matches C++ `StaticExecutionEngine::step()`. Used by parent SMs to
    /// explicitly drive children after sending them events (§scxml-6.4).
    ///
    /// # Which of `step` and [`tick`](Self::tick) to call
    ///
    /// Do not guess, and do not read it off the document: the generator
    /// decided while compiling and says so in two places, both derived
    /// from the same answer.
    ///
    /// - `StatePolicy::NEEDS_EVENT_SCHEDULER` on the generated policy —
    ///   `false` means this method is enough, `true` means [`tick`](Self::tick).
    /// - `needs_event_scheduler` on the `sce-codegen` stdout manifest,
    ///   for a build system deciding without compiling the machine first.
    ///
    /// Both queues are drained here, delayed sends are not: `step` never
    /// consults the scheduler and never ticks an invoked child. A machine
    /// that needs either and is driven by `step` alone loses those events
    /// — so this method logs an error the first time it is called on one,
    /// rather than letting the loss be silent.
    ///
    /// An *undelayed* `<send>`, whatever its target, is an ordinary
    /// external event and arrives here. Written out because the reverse
    /// was reported in 2026-08 by a consumer whose real problem was an
    /// aborted `<onentry>` block: an error in executable content abandons
    /// the actions after it (§scxml-4.9), so a `<send>` written below a
    /// failing one never runs, and no amount of `tick` recovers it.
    pub fn step(&mut self) {
        // §scxml-3.13: one host call, one reading. The macrostep below can
        // enter a state whose `<onentry>` arms several `<send delay>`s, and
        // they are one instant's worth of executable content however long the
        // host takes to run them — see `begin_turn`.
        let opened = self.begin_turn();
        self.step_in_turn(None);
        self.state.end_turn(opened);
    }

    /// The macrostep `step` runs, lending `lend` when
    /// [`process_event_with`](Self::process_event_with) is the caller
    /// (docs/adr/0124).
    fn step_in_turn(&mut self, lend: Option<Lend<'_, P>>) {
        // A machine with delayed sends hands `step` a queue it cannot reach:
        // `run_main_event_loop` never consults the scheduler, so the event is
        // neither delivered nor refused. Say it once — the host is driving with
        // the wrong call, and every later macrostep would repeat the same word.
        // Whether the machine has delayed sends is the generator's answer, a
        // constant; the count and the word are the core's.
        if concepts::needs_event_scheduler::<P>() {
            self.state.core.note_unattended_step();
        }

        self.run_turn(false, lend);

        #[cfg(feature = "std")]
        if self.state.is_in_final_state() && self.state.completion_callback.is_some() {
            log_event!(ENGINE_STEP_COMPLETION);
            if let Some(cb) = self.state.completion_callback.as_mut() {
                cb();
            }
        }
    }

    /// Poll the scheduler for ready delayed events, then run a macrostep.
    ///
    /// Matches C++ `StaticExecutionEngine::tick()`. Called periodically by
    /// callers that have delayed `<send>` operations.
    ///
    /// A superset of [`step`](Self::step): it drains the delayed-send
    /// scheduler and ticks invoked child sessions, then runs the same
    /// macrostep. Calling it on a machine that needs neither is correct
    /// and merely does two lookups that find nothing — which is why the
    /// generated `NEEDS_EVENT_SCHEDULER` constant is worth reading rather
    /// than defaulting either way. See [`step`](Self::step) for where the
    /// answer is published.
    pub fn tick(&mut self) {
        // §scxml-3.13: one turn, one reading. Everything below judges due
        // against the instant this tick began, and everything the macrosteps
        // below arm is measured from it — so a tick dispatches what was due
        // when the host called it, and cannot be extended by how long it takes
        // to run (see `begin_turn`).
        let opened = self.begin_turn();
        self.tick_in_turn();
        self.state.end_turn(opened);
    }

    fn tick_in_turn(&mut self) {
        // Recorded before the running check: a host that calls `tick` owns a
        // clock whatever the engine's lifecycle says, and the count exists to
        // find hosts that never call it at all.
        self.state.core.tick_has_run = true;
        if !self.state.core.main_loop.is_running {
            return;
        }
        if self.state.is_in_final_state() {
            #[cfg(feature = "std")]
            if let Some(cb) = self.state.completion_callback.as_mut() {
                log_event!(ENGINE_TICK_FINAL);
                cb();
            }
            return;
        }

        // §scxml-6.2: dispatch the ready scheduled events, earliest deadline
        // first and one macrostep apart. "Due" is judged against the instant
        // this tick began, not against a clock re-read on every pass — a tick
        // that chased its own slowness would dispatch entries the host had not
        // yet reached, in a loop the host cannot get between (see
        // `begin_turn`). `PullScheduler` stays clock-source-agnostic either
        // way: it is handed the reading rather than taking one.
        //
        // One at a time, not all at once. `<cancel>` drops an event that has
        // not been dispatched yet, and a host that woke late holds several past
        // their deadlines: promoting them together makes every later one
        // undroppable before the earlier one's transitions have had a chance to
        // run. That is how a settle timer — arm a long `<send delay>`, cancel
        // it when the short signal arrives first — delivers the event it was
        // told to cancel. Measured 2026-08-19 across the Rust, Go and Python
        // backends alike, the Python one on a virtual clock where the host's
        // step size alone decided it.
        //
        // A scheduler that can deliver an entry due at the instant it is popping
        // is a drain that refills itself: an entry a handler re-arms at that
        // same reading (a `delayexpr` that evaluates to zero, which has no
        // static value to be read as undelayed) is due now, so this loop pops it
        // in the same call, and each pass takes ONE event, so the budget on the
        // external drain never trips. The pops of entries due AT one clock
        // reading are bounded by the same budget, reset when the reading
        // advances (ARCHITECTURE.md "External-Event Budget", rule 5).
        //
        // Entries due AT the reading, not every entry popped at it: the reading
        // is latched for the whole tick, so a host that jumps the clock a long
        // way pops every entry that came due on the way at ONE reading, and those
        // are due at earlier instants. A handler arms relative to the latched
        // reading, so what it arms is due at the reading itself or after it, and
        // only the first kind can be popped by this tick. A clock the host moved
        // is bounded by how far it moved and is not cut; a heartbeat across a long
        // jump arms its next beat after the reading and is not popped here at all.
        //
        // The loop stays in each machine's `tick`. The scheduler it drives is
        // machine-free and shared (docs/adr/0069); moving the loop itself into
        // shared code behind the machine's hooks measured larger per machine
        // than the loop it replaced.
        let mut reading: Option<SchedTimePoint> = None;
        let mut popped_due_at_reading: u32 = 0;
        loop {
            let now = self.state.sched_now();
            if reading != Some(now) {
                reading = Some(now);
                popped_due_at_reading = 0;
            }
            if let Some((due, head)) = self.state.scheduler.next_ready_at_with_event(now) {
                if due == now {
                    if popped_due_at_reading
                        >= self.state.core.main_loop.max_external_events_per_call
                    {
                        self.state.core.record_truncated_event_chain(head);
                        break;
                    }
                    popped_due_at_reading += 1;
                }
            }
            #[cfg(feature = "std")]
            {
                let Some(act) = self.state.scheduler.pop_ready_act_at(now) else {
                    break;
                };
                match act {
                    ScheduledAct::Raise {
                        event,
                        event_data,
                        send_id,
                        sender,
                        name,
                    } => {
                        // §scxml-5.10.1 + §scxml-C-1: the metadata the
                        // immediate send stamps, restored when the wait ends,
                        // and §scxml-5.10: the name it was sent under.
                        self.state
                            .raise_external_with_meta(EngineState::<P>::delayed_arrival(
                                event,
                                &event_data,
                                &send_id,
                                &sender,
                                name,
                            ));
                    }
                    // §scxml-6.2: to the target the send named when it was made.
                    ScheduledAct::Routed {
                        event,
                        event_data,
                        send_id,
                        sender,
                        name,
                        route,
                    } => {
                        self.deliver_routed(
                            event.map(P::event_of),
                            &event_data,
                            send_id,
                            sender,
                            name,
                            route,
                        );
                    }
                    // §scxml-6.2.4: the wait is over, so now the act happens.
                    // Everything the immediate send site does happens here
                    // instead — including reporting an act nobody performed,
                    // which that site cannot do for a deferred send because it
                    // returned long before the deadline.
                    ScheduledAct::HostSend(request) => {
                        self.state.perform_deferred_host_send(*request);
                    }
                    ScheduledAct::HostInvokeDeadline {
                        processor_type,
                        invoke_id,
                        token,
                    } => {
                        self.state
                            .expire_host_invoke(&processor_type, &invoke_id, token);
                    }
                }
            }
            // no_std: the data string is elided in the scheduler, and
            // `raise_external` discards it under no_std anyway. §scxml-6.2.4: a
            // delay postpones a send and does not change where it goes, so an
            // entry a `<send target="#_internal">` armed joins the internal
            // queue, as `deliver_routed` puts it there under std.
            #[cfg(not(feature = "std"))]
            {
                let Some((popped, internal)) = self.state.scheduler.pop_ready_event_at(now) else {
                    break;
                };
                if internal {
                    self.state.raise_event(P::event_of(popped));
                } else {
                    self.state.raise_external(P::event_of(popped), "");
                }
            }

            // The macrostep this event drives may `<cancel>` a later one, so
            // the queue is re-consulted after it rather than before.
            self.run_main_event_loop();
            if !self.state.core.main_loop.is_running || self.state.is_in_final_state() {
                break;
            }
        }

        // §scxml-6.4: Tick child state machines
        if concepts::has_child_tick::<P>() {
            self.with_policy(|policy, engine| policy.tick_children(engine));
        }

        // Delegate to step() for the main event loop + completion callback.
        // §scxml-6.4's invokes are part of that loop and run there, ahead of
        // the external dequeue rather than after it.
        self.step();
    }

    /// Stop the engine. Subsequent `tick`/`process_event` calls become no-ops.
    ///
    /// §scxml-D-exitInterpreter: a run the host stops is exited as one that
    /// ended — every active state's `<onexit>` runs, innermost first, and the
    /// configuration ends empty. A run that already ended has been exited.
    pub fn stop(&mut self) {
        if self.state.core.main_loop.is_running {
            self.exit_interpreter();
        }
        self.state.core.main_loop.is_running = false;
    }

    /// Access the inner policy (read-only).
    ///
    /// Used by parent engine to drain child's parent_external_queue.
    pub fn policy(&self) -> &P {
        &self.policy
    }

    /// Change the inner policy between two host calls, with no step run: what
    /// an extension trait of a generated machine changes of what its policy
    /// keeps for a host and nothing of the machine reads, the viewers a host
    /// holds of a view (docs/adr/0151, D9). The configuration and the queues
    /// are the engine's and out of reach.
    pub fn policy_mut(&mut self) -> &mut P {
        &mut self.policy
    }

    // ════════════════════════════════════════
    // Event submission (matches C++ raise / raiseExternal overloads)
    // ════════════════════════════════════════

    /// §scxml-6.2.4 + §scxml-6.4: deliver a `<send>` addressed to this
    /// invoked session by name, and take it now — as the C++ and Kotlin cores
    /// do.
    ///
    /// Enqueued alone, the event waits for the parent's next `tick_children`,
    /// and a tick dispatches its due sends before it ticks children. So a
    /// delayed send coming due in a late tick reached a child that had not yet
    /// taken an earlier immediate one — a `stop` sent at once and a delayed
    /// `lost` found the child still running, `lost` joined its queue behind
    /// `stop` and vanished with the child, neither delivered nor reported
    /// (§scxml-C-1). Measured 2026-09-29 on the Go core under load; this core
    /// shared the shape.
    ///
    /// Not [`step`](Self::step): that is the host's door, and its note about a
    /// host that never ticks would fire for a parent's delivery. What the child
    /// sends its parent here waits on its own buffer only until the delivery
    /// returns: the generated parent drains it, and raises the child's
    /// `done.invoke` if it ended, right after this call (docs/adr/0045), so no
    /// event is between the two sessions when the parent's macrostep ends.
    ///
    /// `sender` is the id of the session that sent the event, the parent: the
    /// SCXML processor writes the location it publishes as the event's origin
    /// and keeps the id beside it (§scxml-C-1, docs/adr/0090), so a reply to
    /// `_event.origin` reaches the parent.
    #[cfg(feature = "std")]
    pub fn deliver_by_name(&mut self, event_name: &str, event_data: &str, sender: &str) {
        let mut metadata = EventMetadata::sent_by_session("", sender);
        metadata.data = crate::sce_string_from_str(event_data);
        self.state
            .raise_external_by_name_with_meta(event_name, &metadata);
        let opened = self.begin_turn();
        self.run_main_event_loop();
        self.state.end_turn(opened);
    }

    /// §scxml-3.12: Process an external event (convenience API, runs one macrostep).
    ///
    /// Matches C++ `processEvent(Event)`.
    ///
    /// One body per machine, out of line: a host tells its machine events from
    /// many places (a refusal, a decided handshake event, a timer that fell
    /// due), and each place is a call rather than a copy of the queue's push and
    /// the turn around the step. No sample's path tells a machine an event, so
    /// the call costs a receive nothing.
    #[inline(never)]
    pub fn process_event(&mut self, event: P::Event) {
        if !self.state.core.main_loop.is_running {
            // Refused rather than queued, so the drain in `Turn::end_run`
            // never sees it — which is why the count is taken here as well as
            // there. See
            // [`unseen_external_events`](EngineState::unseen_external_events).
            self.state.core.note_unseen_event(P::event_id(event));
            return;
        }
        self.state.raise_external(event, "");
        self.step();
    }

    /// Process the external event `event` as
    /// [`process_event`](Self::process_event) does, with `event_data`, its data,
    /// lent rather than queued (docs/adr/0124).
    ///
    /// `event_data` is the event's data as the host holds it, such as a view
    /// over the bytes it received, read through the schema's read interface.
    /// Every guard, `<sce:arg>` and transition content that reads `_event.data`
    /// while `event` is `_event` reads it in place, as it reads the payload of
    /// a queued event: nothing is copied into the engine, and nothing it keeps
    /// can hold the borrow past this call.
    ///
    /// It is lent from the moment the engine takes `event` off the external
    /// queue to the moment it takes the next event, internal or external. An
    /// external event queued ahead of `event` (what other threads posted
    /// joins the queue ahead of it, as [`raise_external`](EngineState::raise_external)
    /// puts it), an internal event raised while `event` is processed and the
    /// entry into a configuration are lent nothing. An `event` refused where
    /// it is taken opens nothing. When the call's budget of external events
    /// ends the turn before `event` is taken, it stays queued, and the turn
    /// that takes it takes it as a delivery that carries no data.
    ///
    /// A generated machine pairs each event with its data in one call
    /// (`process_<event>_with`), so an event cannot be lent another's data.
    pub fn process_event_with(&mut self, event: P::Event, event_data: P::EventData<'_>) {
        self.lend_event(event, event_data, "");
    }

    /// [`process_event_with`](Self::process_event_with) for a machine whose
    /// document also reads `_event.data` from the wire, a script engine or an
    /// autoforwarded child, which keep their own copy: `wire` is that data's
    /// JSON, which the generated `process_<event>_with` writes from the lent
    /// data as the inject seam writes it from a payload (docs/adr/0124).
    #[cfg(feature = "std")]
    pub fn process_event_with_wire(
        &mut self,
        event: P::Event,
        event_data: P::EventData<'_>,
        wire: &str,
    ) {
        self.lend_event(event, event_data, wire);
    }

    /// The one body of [`process_event_with`](Self::process_event_with) and
    /// its wire twin, out of line as [`process_event`](Self::process_event) is.
    #[inline(never)]
    fn lend_event(&mut self, event: P::Event, event_data: P::EventData<'_>, wire: &str) {
        if !self.state.core.main_loop.is_running {
            // Refused as `process_event` refuses it, and counted the same way.
            self.state.core.note_unseen_event(P::event_id(event));
            return;
        }
        // What other threads posted joins the queue ahead of `event`, as
        // `raise_external` puts it there. Applied first, so the events counted
        // here are the external events the turn takes before `event`.
        #[cfg(any(feature = "std", feature = "bounded-inbox"))]
        self.state.drain_before_own();
        let ahead = self.state.external_queue.queued().count();
        // Queued behind them with no drain of its own: a post applied between
        // the count and the push would stand ahead of `event` uncounted.
        EngineState::<P>::enqueue(
            &mut self.state.external_queue,
            EngineState::<P>::external_arrived_as(event, wire, ""),
            <P::Principal as PrincipalSlot>::NOBODY,
        );
        #[cfg(feature = "inbox-port")]
        self.state.inbox_port.entered();
        let opened = self.begin_turn();
        self.step_in_turn(Some(Lend {
            data: event_data,
            ahead,
        }));
        self.state.end_turn(opened);
    }

    /// §scxml-5.10: Process an external event with metadata.
    ///
    /// Matches C++ `processEvent(Event, const EventMetadata&)`. Out of line as
    /// [`process_event`](Self::process_event) is.
    #[inline(never)]
    pub fn process_event_with_meta(&mut self, event: P::Event, metadata: EventMetadata) {
        if !self.state.core.main_loop.is_running {
            // Same refusal as `process_event`, same reason it is counted here.
            self.state.core.note_unseen_event(P::event_id(event));
            return;
        }
        let meta = EventWithMetadata {
            event,
            payload: P::Payload::default(),
            metadata,
            #[cfg(feature = "std")]
            target: SceString::new(),
        };
        self.state.enqueue_external(meta);
        self.step();
    }

    // ════════════════════════════════════════
    // Scheduler passthrough
    // ════════════════════════════════════════

    /// §scxml-6.2.4 + §scxml-C-1: send to a target value read at run time.
    ///
    /// A `targetexpr` is a target: whatever value it yields is routed as the
    /// same value written in `target` is —
    /// [`classify_target`](crate::helpers::send::classify_target) reads it,
    /// the table `SendHelper::classifyTarget` holds for C++ — sent at once or,
    /// with a delay, from the scheduler through the engine's one routed
    /// delivery (`deliver_routed`) when it comes due. An invocation or a session the value names that is
    /// not running now is reported now; one that ends while a delayed send
    /// waits is reported when it comes due.
    ///
    /// An associated function, not a method: the send site is a policy method
    /// holding the policy while the engine lends its state out, so the two are
    /// handed over apart (docs/adr/0131). `event` is this machine's spelling of the event, for
    /// its own queues; a child or a parent resolves `event_name`.
    #[cfg(feature = "std")]
    #[allow(clippy::too_many_arguments)]
    pub fn send_to_target(
        policy: &mut P,
        engine: &mut EngineState<P>,
        event: Option<P::Event>,
        event_name: &str,
        target: &str,
        own_session_id: &str,
        delay: Option<Duration>,
        send_id: &str,
        event_data: &str,
        sender: &str,
    ) -> TargetSendOutcome {
        use crate::helpers::send::{classify_target, SendTarget};
        // §scxml-5.10: `event` is the member the sender's name resolved to in
        // THIS machine's document, so its own queues are told the name it was
        // sent under when the member is not called that; a child or a parent
        // resolves `event_name` itself.
        let arrival = event.map_or("", |event| {
            EngineState::<P>::arrival_name_of(event, event_name)
        });
        let route = match classify_target(target, own_session_id) {
            SendTarget::Unsupported | SendTarget::Mesh => return TargetSendOutcome::Unsupported,
            SendTarget::Unreachable => return TargetSendOutcome::Unreachable,
            SendTarget::SelfExternal => {
                if let Some(event) = event {
                    match delay {
                        Some(delay) => {
                            let ready_at = engine.sched_now_plus(delay);
                            engine.scheduler.schedule_event_named_at(
                                P::event_id(event),
                                ready_at,
                                send_id,
                                event_data,
                                sender,
                                arrival,
                            );
                        }
                        None => {
                            let mut meta = EventWithMetadata::new(event);
                            meta.metadata = EventMetadata::sent_by_session(send_id, sender);
                            meta.metadata.name = crate::sce_string_from_str(arrival);
                            meta.set_event_data(event_data);
                            engine.raise_external_with_meta(meta);
                        }
                    }
                }
                return TargetSendOutcome::Sent;
            }
            SendTarget::Internal => ScheduledRoute::InternalQueue,
            SendTarget::Parent => {
                // §scxml-C-1: a session nothing invoked has no parent to
                // address, delayed or not.
                if !policy.has_parent_session() {
                    return TargetSendOutcome::Unreachable;
                }
                ScheduledRoute::Parent {
                    event_name: event_name.to_string(),
                }
            }
            SendTarget::Invocation(invoke_id) => {
                if !policy.is_invocation_running(&invoke_id) {
                    return TargetSendOutcome::Unreachable;
                }
                ScheduledRoute::Invocation {
                    invoke_id,
                    event_name: event_name.to_string(),
                }
            }
            SendTarget::Session(session_id) => {
                // §scxml-C-1: the location the session that invoked this one
                // publishes is a target, as `#_parent` is — the address a reply
                // to an event the parent sent goes to (docs/adr/0090).
                if policy.is_parent_session(&session_id) {
                    ScheduledRoute::Parent {
                        event_name: event_name.to_string(),
                    }
                } else if policy.is_child_session_running(&session_id) {
                    ScheduledRoute::Session {
                        session_id,
                        event_name: event_name.to_string(),
                    }
                } else {
                    return TargetSendOutcome::Unreachable;
                }
            }
        };
        if let Some(delay) = delay {
            let ready_at = engine.sched_now_plus(delay);
            engine.scheduler.schedule_routed_named_at(
                event.map(P::event_id),
                ready_at,
                send_id,
                event_data,
                sender,
                route,
                arrival,
            );
            return TargetSendOutcome::Sent;
        }
        let delivered = match &route {
            ScheduledRoute::InternalQueue => {
                // An event on the internal queue is an internal event, whose
                // origin the processor leaves blank (docs/adr/0090, section
                // 2): no pair, and no sender.
                if let Some(event) = event {
                    let mut meta = EventWithMetadata::new(event);
                    meta.metadata.send_id = crate::sce_string_from_str(send_id);
                    meta.metadata.name = crate::sce_string_from_str(arrival);
                    meta.set_event_data(event_data);
                    engine.raise(meta);
                }
                true
            }
            ScheduledRoute::Parent { event_name } => {
                policy.deliver_to_parent(event_name, event_data)
            }
            ScheduledRoute::Invocation {
                invoke_id,
                event_name,
            } => policy.deliver_to_invocation(invoke_id, event_name, event_data, sender, engine),
            ScheduledRoute::Session {
                session_id,
                event_name,
            } => {
                policy.deliver_to_child_session(session_id, event_name, event_data, sender, engine)
            }
        };
        if delivered {
            TargetSendOutcome::Sent
        } else {
            TargetSendOutcome::Unreachable
        }
    }

    /// Deliver a delayed send whose wait is over to the target it named.
    ///
    /// §scxml-C-1: "If the SCXML Processor cannot dispatch the event to the
    /// target, it MUST place the error error.communication on the internal
    /// event queue of the session that attempted to send the event." For a
    /// delayed send the dispatch is this delivery, so an invocation that has
    /// ended in the meantime is reported here, not when the send was made.
    #[cfg(feature = "std")]
    fn deliver_routed(
        &mut self,
        event: Option<P::Event>,
        event_data: &str,
        send_id: SceString,
        sender: SceString,
        name: SceString,
        route: ScheduledRoute,
    ) {
        let delivered = match &route {
            ScheduledRoute::InternalQueue => {
                // The send site names this machine's event for this route; an
                // entry without one reaches nobody, which is what it reports.
                // An internal event carries no origin and no sender
                // (docs/adr/0090, section 2).
                let Some(event) = event else {
                    return;
                };
                let mut meta = EventWithMetadata::new(event);
                meta.metadata.send_id = send_id;
                meta.metadata.name = name;
                meta.set_event_data(event_data);
                self.state.raise(meta);
                return;
            }
            ScheduledRoute::Invocation {
                invoke_id,
                event_name,
            } => self.with_policy(|policy, engine| {
                policy.deliver_to_invocation(invoke_id, event_name, event_data, &sender, engine)
            }),
            ScheduledRoute::Parent { event_name } => {
                self.policy.deliver_to_parent(event_name, event_data)
            }
            ScheduledRoute::Session {
                session_id,
                event_name,
            } => self.with_policy(|policy, engine| {
                policy.deliver_to_child_session(session_id, event_name, event_data, &sender, engine)
            }),
        };
        if delivered {
            return;
        }
        if let Some(communication_error) = P::get_event_from_name("error.communication") {
            let mut err_meta = EventWithMetadata::platform_error(
                communication_error,
                crate::ErrorReason::TargetUnreachable,
                "<send> named a target that was no longer there when its delay elapsed",
            );
            err_meta.metadata.send_id = send_id;
            self.state.raise(err_meta);
        }
    }

    /// Bind `error`, the `error.execution` a door put in a refused delivery's
    /// place, as `_event`, carrying `refusal` and no typed payload: it is the
    /// engine's own error, so no `<finalize>` or autoforward runs for it. The
    /// payload answered is the one it carries, which the turn holds as its
    /// data (docs/adr/0124).
    #[cfg(feature = "std")]
    fn bind_in_place(&mut self, error: P::Event, refusal: &str) -> (Bound, P::Payload) {
        let replacement = crate::door::in_place::<P>(error, refusal);
        self.policy.populate_event_metadata(&replacement.metadata);
        (Bound::InPlace(P::event_id(error)), replacement.payload)
    }

    /// How long until this machine next needs [`tick`](Self::tick), in
    /// microseconds. `Some(0)` means something is due now; `None` means the
    /// scheduler is empty and no clock-driven wake-up is owed.
    ///
    /// [`NEEDS_EVENT_SCHEDULER`](StatePolicy::NEEDS_EVENT_SCHEDULER) tells a
    /// host *which* entry point to drive the machine with. This tells it
    /// *when*, and a host that cannot ask has only one move left: pick a
    /// polling interval. That guess is not free in either direction — measured
    /// on a document whose `<send delay="200ms">` is cancelled by a 100 ms
    /// signal, a 1 ms interval spends 180 wasted ticks to be on time, a 500 ms
    /// one fires 300 ms late, and a 250 ms one steps over both deadlines at
    /// once and reaches a state the document forbids. An interval cannot
    /// straddle two deadlines it was never told about.
    ///
    /// The answer feeds a host loop directly: `std::thread::sleep`, a tokio
    /// `sleep`, or an embassy `Timer::after` on the no_std profile, where the
    /// alternative is a poll that never lets the core idle.
    ///
    /// §scxml-6.4: the session's OWN scheduler is not the whole answer. This
    /// machine's tick advances every running child, so a child's deadline is a
    /// deadline of this machine's clock, and the answer is the nearest of the
    /// two. Counting only the parent's own made a host that walked time by it
    /// step over a timer its child had armed — or, for a parent that arms
    /// nothing itself, be told there was nothing to wait for at all.
    ///
    /// A restore that re-armed a host-run invocation owes the machine a tick
    /// before any clock does: the invocation is started at the top of the first
    /// macrostep, and the deadline it keeps is armed there, so until that tick
    /// the scheduler holds nothing to wait for and a host asleep on the answer
    /// would never drive the machine at all. That is "now", `Some(0)`.
    pub fn time_until_next_scheduled_us(&self) -> Option<u64> {
        #[cfg(feature = "std")]
        if !self.state.restored_host_invokes.is_empty() {
            return Some(0);
        }
        let own = self
            .state
            .scheduler
            .next_ready_at()
            .map(|next| next.saturating_sub(self.state.sched_now()));
        let child = if concepts::has_child_tick::<P>() {
            self.policy.next_child_deadline_us()
        } else {
            None
        };
        match (own, child) {
            (Some(own), Some(child)) => Some(own.min(child)),
            (own, None) => own,
            (None, child) => child,
        }
    }

    /// [`time_until_next_scheduled_us`](Self::time_until_next_scheduled_us) in
    /// whole milliseconds, for a host whose timer counts them: a wait that is
    /// no whole number of milliseconds is rounded up, so a host that sleeps
    /// this long wakes with the deadline passed, never before it.
    pub fn time_until_next_scheduled_ms(&self) -> Option<u64> {
        self.time_until_next_scheduled_us()
            .map(|us| us.div_ceil(1_000))
    }

    // ════════════════════════════════════════
    // Clock (§scxml-6.2.2)
    // ════════════════════════════════════════

    /// Move this engine's clock forward by `us` microseconds and run whatever
    /// that made due (§scxml-6.2).
    ///
    /// The host-owned twin of [`tick`](Self::tick): `tick` asks a clock that
    /// moves on its own what time it is, this one *sets* what time it is and
    /// then ticks. A machine driven exclusively through here has no dependency
    /// on the load of the machine it runs on — the same sequence of calls
    /// produces the same configuration every time, which is what a simulation,
    /// a replay and a deterministic test each need.
    ///
    /// # Panics
    ///
    /// If [`clock`](EngineState::clock) is not [`SceClock::Manual`]. That is not a
    /// no-op but a programming error: the caller believes it owns time and it
    /// does not, so the events it is waiting for would arrive on a schedule it
    /// did not choose. Refusing loudly is the same call the Kotlin and Python
    /// channels make on the same contract.
    pub fn advance_time_us(&mut self, us: u64) {
        let SceClock::Manual(now) = self.state.core.clock else {
            panic!(
                "Engine::advance_time_us needs SceClock::Manual; this engine has a \
                 clock whose time the host does not own. Call set_clock(SceClock::Manual(0)) \
                 before initialize(), or drive this machine with tick() and \
                 time_until_next_scheduled_us()"
            );
        };
        self.state.core.clock = SceClock::Manual(now.saturating_add(us));
        self.tick();
    }

    /// [`advance_time_us`](Self::advance_time_us) by `ms` milliseconds, a
    /// thousand microseconds each.
    ///
    /// # Panics
    ///
    /// As [`advance_time_us`](Self::advance_time_us) does.
    pub fn advance_time_ms(&mut self, ms: u64) {
        self.advance_time_us(ms.saturating_mul(1_000));
    }

    // ════════════════════════════════════════
    // Callbacks
    // ════════════════════════════════════════

    /// Register the factory of the routers of this machine's children
    /// (SCE_MESH.md, Child Sessions in Mesh; docs/adr/0043).
    ///
    /// A child session started by `<invoke type="scxml">` is given none of
    /// this machine's registrations: its peer sends would leave under this
    /// machine's name. The generated parent asks `factory` instead, each time
    /// an invocation starts a child (on entry, on a restore, and for the
    /// candidate a hybrid `<invoke>` chose), with the invoke's id and the stem
    /// of the child's document, and installs the answer on the child before
    /// the child initializes ([`EngineState::start_child_mesh`]). A factory that
    /// answers `None`, or none registered, leaves the child with no router:
    /// its peer send raises `error.execution` in the child, and nothing falls
    /// back to this machine's router.
    ///
    /// A restore builds the machine, and resumes the children its saved state
    /// holds, before the host can register anything on it (docs/adr/0045). So
    /// the restore asks no factory, and each resumed child that is still
    /// running is asked for here, as the factory is registered, before the
    /// host drives the machine: a resumed child does nothing until its parent
    /// drives it, which is what "before the child initializes" asks of a
    /// start. Each of the child's own resumed children is asked of the router
    /// the child is given, in turn.
    #[cfg(feature = "std")]
    pub fn register_child_mesh_routers<F>(&mut self, factory: F)
    where
        F: FnMut(&str, &str) -> Option<Box<dyn crate::host_processor::ChildMeshRouter>>
            + Send
            + 'static,
    {
        self.state.child_mesh_routers = Some(Box::new(factory));
        self.start_owed_child_meshes();
    }

    /// Ask for the router of each resumed child this machine holds that is
    /// owed one, now that a factory of them is there.
    #[cfg(feature = "std")]
    fn start_owed_child_meshes(&mut self) {
        self.with_policy(|policy, engine| policy.start_owed_child_meshes(engine));
    }

    /// Install `router` as this machine's Mesh router, its request invoker
    /// and the factory of its children's routers — the three a host installs
    /// on a machine it starts, served here by the one router the parent was
    /// given for this session.
    #[cfg(feature = "std")]
    fn install_child_mesh_router(
        &mut self,
        router: Box<dyn crate::host_processor::ChildMeshRouter>,
    ) {
        let shared: crate::host_processor::SharedChildMeshRouter =
            std::sync::Arc::new(std::sync::Mutex::new(router));
        let sender = std::sync::Arc::clone(&shared);
        self.state.register_mesh_router(move |request| {
            sender.lock().expect(CHILD_MESH_ROUTER_HELD).send(request)
        });
        let invoker = std::sync::Arc::clone(&shared);
        self.state.register_mesh_rpc_invoker(move |event| {
            invoker.lock().expect(CHILD_MESH_ROUTER_HELD).invoke(event)
        });
        let parent = std::sync::Arc::clone(&shared);
        self.state.child_mesh_routers = Some(Box::new(move |invoke_id: &str, document: &str| {
            parent
                .lock()
                .expect(CHILD_MESH_ROUTER_HELD)
                .child_router(invoke_id, document)
        }));
        self.state.installed_mesh = Some(shared);
        // A child resumed by a restore holds children of its own resumed with
        // it, whose routers are asked of the router it is given now.
        self.start_owed_child_meshes();
    }

    /// Be served by `invokers`, the tree's, and hand them on to every child
    /// this machine holds now: a child a restore resumed holds children of its
    /// own, resumed with it before its parent could hand it anything. Its calls
    /// of seams that wait are served by the tree's runner, if the root was
    /// given one ([`serve_seam_calls`](Self::serve_seam_calls)).
    #[cfg(feature = "std")]
    pub fn adopt_host_invokers(&mut self, invokers: &crate::host_processor::TreeInvokers) {
        self.state.host_processors.adopt_tree_invokers(invokers);
        // docs/adr/0243, D1: the calls of seams that wait this session makes are
        // served by the runner the tree's root was given.
        self.serve_own_seam_calls();
        self.policy.adopt_host_invokers_in_children(invokers);
    }

    /// Hold every reference to a blob that leaves a session of this machine's tree,
    /// and every one it takes in, to `door` (docs/adr/0153, D3): called by the host
    /// that runs the machine before its first run and after a restore. The sessions
    /// it starts pass the same door. The first door opened stays.
    ///
    /// What passes the door is an event's data on the wire. Data its host gives an
    /// event typed, or lends it, is the host's own word, and names a blob by the
    /// handle the session holds it by.
    #[cfg(feature = "std")]
    pub fn open_blob_door(&mut self, door: Arc<dyn crate::BlobDoor>) {
        self.state
            .host_processors
            .tree_invokers()
            .open_blob_door(door);
    }

    /// §scxml-6.4: start a host-run invocation, and raise
    /// `done.invoke.<invoke_id>` if the host completed it synchronously.
    ///
    /// Returns `false` when no invoker is registered, which the generated
    /// site turns into `error.execution` — the same event an undeclared
    /// type produces, because the document asked for a process to be run
    /// and none was.
    ///
    /// Called from the generated invoke site, which is why it is public. An
    /// associated function and not a method, for the reason
    /// [`send_to_target`](Self::send_to_target) is one: the site is a policy
    /// method holding the policy while the engine lends its state out, so the
    /// two are handed over apart, and the engine names the session that starts
    /// the invocation by asking `policy` (docs/adr/0045, docs/adr/0131).
    ///
    /// A `_sce_deadline_ms` param is the engine's, not the host's: it is taken
    /// out of the request and armed after the start. A value that is not a
    /// whole number of milliseconds raises `error.execution` and starts
    /// nothing — an argument of the element that cannot be evaluated
    /// (§scxml-6.4.1) — and the call answers `true` because the report has
    /// been made; `false` is kept for "no invoker ran it", which is asked
    /// first because it is the prior fact: with nobody to run the invocation,
    /// what its deadline says is moot.
    #[cfg(feature = "std")]
    pub fn perform_host_invoke(
        policy: &P,
        engine: &mut EngineState<P>,
        mut request: crate::host_processor::HostInvokeRequest,
    ) -> bool {
        let processor_type = request.processor_type.clone();
        let invoke_id = request.invoke_id.clone();
        if !engine.has_invoker(&processor_type) {
            return false;
        }
        let deadline = match take_host_invoke_deadline(&mut request) {
            Ok(deadline) => deadline,
            Err(written) => {
                if let Some(evt) = P::get_event_from_name("error.execution") {
                    engine.raise(EventWithMetadata::platform_error(
                        evt,
                        crate::ErrorReason::ParamUnfit,
                        &format!(
                            "<invoke type='{processor_type}' id='{invoke_id}'>: {}={written:?} is not a whole number of milliseconds",
                            crate::host_processor::HOST_INVOKE_DEADLINE_PARAM
                        ),
                    ));
                }
                return true;
            }
        };
        // docs/adr/0153, D3: what the session asks the host leaves it in transit.
        if let Some(door) = engine.host_processors.tree_invokers().blob_door() {
            let session = policy.own_session_id();
            let passed =
                crate::saved_state::requested(&**door, P::BLOBS.requests, session, &mut request);
            if let Err(why) = passed {
                if let Some(evt) = P::get_event_from_name("error.execution") {
                    engine.raise(EventWithMetadata::platform_error(
                        evt,
                        crate::ErrorReason::ParamUnfit,
                        &format!("<invoke type='{processor_type}' id='{invoke_id}'>: {why}"),
                    ));
                }
                return true;
            }
        }
        // docs/adr/0150, D6: what the host may wait within, which it is told.
        request.deadline_ms = deadline;
        let deadline_at = deadline.map(|ms| engine.sched_now_plus(Duration::from_millis(ms)));
        engine.start_host_invoke(
            request,
            deadline_at,
            policy.own_session_id(),
            policy.own_incarnation(),
        )
    }

    /// Start the call of a seam that waits that `request` makes
    /// (docs/adr/0243, D1): a host-run invocation of
    /// [`crate::host_processor::SEAM_INVOKE_TYPE`], whose deadline is the
    /// operation's `<sce:returns within>` ([`StatePolicy::waiting_seam_call`])
    /// on the engine's clock, handed to the runner the host gave
    /// [`serve_seam_calls`](Self::serve_seam_calls).
    ///
    /// Returns `false` when no runner serves the calls, which the generated
    /// site turns into `error.execution`, as
    /// [`perform_host_invoke`](Self::perform_host_invoke) does for a host type
    /// with no invoker.
    /// Called from the generated start site, which is why it is public, and
    /// an associated function for the reason that one is.
    #[cfg(feature = "std")]
    pub fn perform_seam_call(
        policy: &P,
        engine: &mut EngineState<P>,
        request: crate::host_processor::HostInvokeRequest,
    ) -> bool {
        if !engine.has_invoker(crate::host_processor::SEAM_INVOKE_TYPE) {
            return false;
        }
        let deadline_at = P::waiting_seam_call(&request.invoke_id)
            .and_then(|waiting| waiting.within_us)
            .map(|us| engine.sched_now_plus(Duration::from_micros(us)));
        engine.start_host_invoke(
            request,
            deadline_at,
            policy.own_session_id(),
            policy.own_incarnation(),
        )
    }

    /// Serve the calls of seams that wait of every session of this machine's
    /// tree (docs/adr/0243, D1): called on the root, once, with the runner the
    /// host keeps. Each start is handed to `runner` as a
    /// [`crate::seam_call::SeamCall`], whose body is the one the machine of the
    /// session that made the call gives for its `<invoke>`, run over that
    /// machine's own host ([`StatePolicy::seam_calls`]), and whose answer is
    /// posted to this engine's inbox as the ending of that start in that
    /// session. A cancel is handed to `runner` too.
    ///
    /// A child the root holds now, or starts or resumes later, is served by the
    /// same runner (docs/adr/0045), as a type the host registers is. A restored
    /// engine is served again before it is first driven, and then starts each
    /// call the saved state held again, with `restarted` set and under the
    /// identity it had. A start whose `<invoke>` the machine knows no body of is
    /// refused, and the document receives `error.execution`.
    #[cfg(feature = "std")]
    pub fn serve_seam_calls<R>(&mut self, runner: R)
    where
        R: crate::seam_call::SeamCallRunner + 'static,
        P: 'static,
        P::Payload: Send,
    {
        use crate::host_processor::{HostInvokeEnding, SEAM_INVOKE_TYPE};
        use crate::seam_call::SeamCallOutcome;
        let inbox = self.inbox();
        let deliver = std::sync::Arc::new(
            move |session_id: &str, invoke_id: &str, token: u64, outcome: SeamCallOutcome| {
                let (done, data, pulled) = match outcome {
                    SeamCallOutcome::Done(data) => (true, data, None),
                    SeamCallOutcome::Broke(data) => (false, data, None),
                    SeamCallOutcome::Pulled { data, page } => (true, data, Some(page)),
                };
                let ending = HostInvokeEnding {
                    processor_type: SEAM_INVOKE_TYPE,
                    invoke_id,
                    token,
                    done,
                    data: &data,
                    origin: None,
                };
                // The page travels with the completion, so the session takes it
                // in only when the token check admits the completion
                // (docs/adr/0243, D2).
                let input = match pulled {
                    Some(page) => {
                        crate::inbox::InboxInput::pulled_ending(Some(session_id), ending, page)
                    }
                    None => crate::inbox::InboxInput::host_invoke_ending(Some(session_id), ending),
                };
                inbox.post(input).is_ok()
            },
        );
        let tree = self.state.host_processors.tree_invokers().clone();
        tree.serve_seam_calls(crate::seam_call::SeamServing::new(
            Box::new(runner),
            deliver,
        ));
        self.serve_own_seam_calls();
        self.policy.adopt_host_invokers_in_children(&tree);
    }

    /// Be served by the runner of the tree's calls of seams that wait, if the
    /// host gave the root one, for the calls this machine makes, if it makes
    /// any: an invoker of this session's own, over this machine's host.
    #[cfg(feature = "std")]
    fn serve_own_seam_calls(&mut self) {
        let Some(serving) = self.state.host_processors.tree_invokers().seam_serving() else {
            return;
        };
        let Some(calls) = self.policy.seam_calls() else {
            return;
        };
        let session_id = self.policy.own_session_id().to_string();
        self.state.host_processors.register_invoker(
            crate::host_processor::SEAM_INVOKE_TYPE,
            crate::seam_call::SeamServing::invoker(&serving, session_id, calls),
        );
    }

    /// End the host-run invocation of session `session_id` of this machine's
    /// tree (docs/adr/0045): this machine's own, or a child session's at any
    /// depth, reached by its id as a send to a child session is
    /// ([`StatePolicy::route_host_invoke_end_to_child`]). The session's queue
    /// takes `done.invoke` or `error.invoke` as
    /// [`complete_host_invoke`](EngineState::complete_host_invoke) and
    /// [`fail_host_invoke`](EngineState::fail_host_invoke) raise them; a child takes it
    /// when its parent next drives it.
    ///
    /// # Errors
    ///
    /// No session of that id runs in the tree, or that session is not running
    /// that start of the invocation (cancelled, ended, or started again since).
    /// Nothing is raised, and the refusal says which.
    #[cfg(feature = "std")]
    pub fn end_host_invoke_in(
        &mut self,
        session_id: &str,
        ending: crate::host_processor::HostInvokeEnding<'_>,
    ) -> Result<(), crate::host_processor::HostInvokeEndRefusal> {
        self.route_host_invoke_end(session_id, ending)
            .unwrap_or_else(|| {
                Err(crate::host_processor::HostInvokeEndRefusal::unknown_session(session_id))
            })
    }

    /// [`end_host_invoke_in`](Self::end_host_invoke_in) for a completion:
    /// `done.invoke.<invoke_id>` with `done_data` as `_event.data`, in the
    /// session `session_id` names. What a host that serves the whole tree
    /// calls with the session id and token the request carried.
    ///
    /// # Errors
    ///
    /// As [`end_host_invoke_in`](Self::end_host_invoke_in).
    #[cfg(feature = "std")]
    pub fn complete_host_invoke_in(
        &mut self,
        session_id: &str,
        processor_type: &str,
        invoke_id: &str,
        token: u64,
        done_data: &str,
    ) -> Result<(), crate::host_processor::HostInvokeEndRefusal> {
        self.end_host_invoke_in(
            session_id,
            crate::host_processor::HostInvokeEnding {
                processor_type,
                invoke_id,
                token,
                done: true,
                data: done_data,
                origin: None,
            },
        )
    }

    /// [`end_host_invoke_in`](Self::end_host_invoke_in) for a failure:
    /// `error.invoke.<invoke_id>` with `error_data` as `_event.data`.
    ///
    /// # Errors
    ///
    /// As [`end_host_invoke_in`](Self::end_host_invoke_in).
    #[cfg(feature = "std")]
    pub fn fail_host_invoke_in(
        &mut self,
        session_id: &str,
        processor_type: &str,
        invoke_id: &str,
        token: u64,
        error_data: &str,
    ) -> Result<(), crate::host_processor::HostInvokeEndRefusal> {
        self.end_host_invoke_in(
            session_id,
            crate::host_processor::HostInvokeEnding {
                processor_type,
                invoke_id,
                token,
                done: false,
                data: error_data,
                origin: None,
            },
        )
    }

    /// The ending `ending` for session `session_id`, if that session is this
    /// machine or one in the tree below it: `None` when it is neither, so the
    /// generated parent that asked can try another child. Public because a
    /// generated parent calls it on its children.
    #[cfg(feature = "std")]
    pub fn route_host_invoke_end(
        &mut self,
        session_id: &str,
        ending: crate::host_processor::HostInvokeEnding<'_>,
    ) -> Option<Result<(), crate::host_processor::HostInvokeEndRefusal>> {
        if session_id == self.policy.own_session_id() {
            let ended = self.state.end_host_invoke_by_host(ending);
            return Some(if ended {
                Ok(())
            } else {
                Err(crate::host_processor::HostInvokeEndRefusal::not_running(
                    session_id, &ending,
                ))
            });
        }
        self.policy
            .route_host_invoke_end_to_child(session_id, ending)
    }

    // ════════════════════════════════════════
    // Convenience: runUntilCompletion
    // ════════════════════════════════════════

    /// Run the state machine to completion or timeout (§scxml-6.2).
    ///
    /// Matches C++ `runUntilCompletion(timeout, pollInterval)`. Calls `tick()`
    /// in a loop until either the final state is reached or `timeout` elapses.
    /// Returns `true` on completion, `false` on timeout.
    ///
    /// `poll_interval` is a ceiling on how long this waits between ticks, not
    /// the interval it actually sleeps: when the scheduler knows a nearer
    /// deadline
    /// ([`time_until_next_scheduled_ms`](Self::time_until_next_scheduled_ms)),
    /// the sleep is shortened to land on it. A caller that passes an interval
    /// coarser than the document's delays therefore no longer steps over them.
    ///
    /// SCE Protocol-Synthesis RFC §synth-5-J-2: gated to `!no_std` because the polling loop
    /// uses `std::thread::sleep` for cooperative blocking and `Instant::elapsed`
    /// for the timeout — both host-thread-coupled. no_std consumers drive their
    /// own executor loop, calling [`tick`](Self::tick) under their HAL waker
    /// (e.g. embassy `Timer::after` on the same
    /// [`time_until_next_scheduled_ms`](Self::time_until_next_scheduled_ms)
    /// this uses).
    ///
    /// Absent on `wasm32-unknown-unknown` for the same reason and one more: that
    /// target has neither a clock for the timeout nor a way to block the thread,
    /// and a browser must not be blocked. A host there is already the caller of
    /// [`tick`](Self::tick) — from its own timer, or a worker's message loop —
    /// so it calls that. The function is left out of the build rather than left
    /// in to stop the module the first time it is called.
    // The one place the engine reads the OS clock and blocks on an OS timer, and
    // it is absent from a build for a target that has neither (clippy.toml).
    #[allow(clippy::disallowed_methods)]
    #[cfg(all(
        feature = "std",
        not(all(target_arch = "wasm32", target_os = "unknown"))
    ))]
    pub fn run_until_completion(&mut self, timeout: Duration, poll_interval: Duration) -> bool {
        // W3C SCXML: if already stopped but reached final state during initialize(), return true
        if !self.state.core.main_loop.is_running {
            return self.state.is_in_final_state();
        }

        let start = Instant::now();
        while !self.state.is_in_final_state() {
            if start.elapsed() > timeout {
                return false;
            }
            // The scheduler's own answer wins whenever it is nearer: sleeping
            // past a deadline is what turns a coarse interval into a document
            // that behaves differently, and waking on it costs nothing extra.
            let wait = match self.time_until_next_scheduled_us() {
                Some(us) => poll_interval.min(Duration::from_micros(us)),
                None => poll_interval,
            };
            std::thread::sleep(wait);
            self.tick();
        }
        true
    }

    // ════════════════════════════════════════
    // Internal: microstep + macrostep implementation
    // ════════════════════════════════════════

    /// §scxml-D-mainEventLoop: the outer loop, and the only place the three
    /// public entry points express macrostep semantics.
    ///
    /// Appendix D names the external queue exactly once per iteration and it
    /// is *after* `invoke(inv)`:
    ///
    /// ```text
    /// while running:
    ///     while running and not macrostepDone:      # eventless + internal only
    ///         ... selectEventlessTransitions() / internalQueue.dequeue() ...
    ///     for state in statesToInvoke.sort(entryOrder):
    ///         for inv in state.invoke.sort(documentOrder):
    ///             invoke(inv)
    ///     statesToInvoke.clear()
    ///     if not internalQueue.isEmpty(): continue
    ///     externalEvent = externalQueue.dequeue()
    /// ```
    ///
    /// Folding the external drain into the macrostep-completion loop instead
    /// is a different algorithm, not a shorter one. The invoked children do
    /// not exist yet while that drain runs, so everything `<onentry>` queued
    /// for this session on the way in is consumed with no `autoforward` child
    /// to receive it — and there is no later point at which it is delivered.
    /// One external event per iteration for the same reason: a state entered
    /// by event N's transition must have its invokes started before N+1 comes
    /// off the queue.
    pub(crate) fn run_main_event_loop(&mut self) {
        self.run_turn(false, None);
    }

    /// One turn of the loop over this machine: lend it the workspace, sized by
    /// the document, and run the code that is the same for every machine — the
    /// entry into the initial configuration first when `initial`, then the main
    /// event loop.
    ///
    /// One workspace for the whole turn: every microstep borrows it in turn,
    /// and it is gone when the call returns (docs/adr/0056 §4). The only part of
    /// it that is this machine's own is the workspace's size (docs/adr/0068).
    ///
    /// Every buffer of the workspace is the size the generator read from the
    /// document's tree, in both profiles, and a push past one stops the program
    /// with the generator's name on it: the conformance corpus is the evidence
    /// that each bound is an upper bound and not an estimate.
    ///
    /// The workspace starts as the empty one, a constant ([`Buffers::EMPTY`]):
    /// its buffers other than the sets' zeroed words are uninitialised until a
    /// microstep writes them. So the turn writes only those words, with no loop
    /// that fills a buffer and no filled copy beside the workspace in this
    /// frame (docs/adr/0071).
    ///
    /// Out of line, so the workspace is in this frame and no other: inlined,
    /// it would sit in the frame of whatever calls `initialize` or `step` for
    /// as long as that frame lives, rather than for the turn. A consumer
    /// reported its task setup's frame about 4 KB larger at ADR 0064, where two
    /// workspaces were built in functions that inline (2026-10-30).
    ///
    /// `lend` is the data [`process_event_with`](Self::process_event_with)
    /// lends with its event, `None` from every other caller. The turn holds
    /// the data of the event being processed beside the engine, never in it
    /// (docs/adr/0124).
    ///
    /// What is this machine's own is the workspace of its document's size and
    /// the `EngineHost` that hands the loop its storage: the loop itself is
    /// `Turn::run` over this engine as a trait object, one body in the program
    /// whatever number of machines it holds (docs/adr/0135).
    #[inline(never)]
    fn run_turn(&mut self, initial: bool, lend: Option<Lend<'_, P>>) {
        let mut workspace = <P::Workspace as Buffers>::EMPTY;
        let (enabled, scratch) = workspace.split();
        let host: &mut dyn MainLoop = &mut EngineHost::new(self, lend);
        let mut turn = Turn {
            host,
            tables: P::TABLES,
            enabled,
            scratch,
        };
        // A constant of the policy, handed to the one loop body: a program
        // whose every machine hands it `true` has the loop's general steps
        // folded away, and a program of both kinds carries one loop
        // (docs/adr/0148).
        turn.run(initial, P::REACTIVE_TURN);
    }

    /// Bind the event `queued`, just taken off the internal queue or (when
    /// `external`) the external one, as `_event`: what only this machine's
    /// policy can do with it, the typed payload queued with it among them.
    ///
    /// The door comes first (docs/adr/0086, section 4.2): a delivery whose data
    /// does not fit its type is refused whole, and the `error.execution` that
    /// says why is bound in its place and answered, with no `<finalize>` or
    /// autoforward step, since it is the engine's own error. `Bound::Refused`
    /// is a delivery refused in a document that declares no `error.execution`:
    /// nothing is taken in its place. For an admitted external event, the
    /// preliminary `<finalize>` and autoforward step of §scxml-D-mainEventLoop
    /// runs before it is bound.
    ///
    /// The payload the event carried is answered beside what was bound, and
    /// the turn holds it while the event is `_event`: the policy is handed it
    /// by every hook, and keeps none of it (docs/adr/0124). An event its host
    /// `lent` data with ([`process_event_with`](Self::process_event_with))
    /// carries it in the lend and not on the wire, so its door holds the lent
    /// data, to the same contract and with the same verdict (docs/adr/0124,
    /// D2).
    fn bind_queued(
        &mut self,
        queued: QueuedEvent,
        external: bool,
        lent: Option<P::EventData<'_>>,
    ) -> (Bound, P::Payload) {
        // The two queues are of two types (docs/adr/0076), so each is asked
        // for what its own events carry rather than one chosen by reference.
        // Only an external event is said for anyone (docs/adr/0116, D3): an
        // internal one is the machine's own, and its queue holds no person.
        let (mut payload, person) = if external {
            if core::mem::size_of::<(P::Payload, P::Principal)>() != 0 {
                self.state.external_queue.pop_carried().unwrap_or_default()
            } else {
                Default::default()
            }
        } else {
            let payload = if core::mem::size_of::<P::Payload>() != 0 {
                self.state
                    .internal_queue
                    .pop_carried()
                    .map(|(payload, _)| payload)
                    .unwrap_or_default()
            } else {
                P::Payload::default()
            };
            (payload, <P::Principal as PrincipalSlot>::NOBODY)
        };
        // The data as it arrived, where the references in it were made this session's:
        // what a child is forwarded, which makes them its own.
        #[cfg(feature = "std")]
        let mut arrived: Option<String> = None;
        // The event is a number from here on, and becomes this machine's own
        // value only where a step below reads it as one: the door, `<finalize>`
        // and autoforward. A machine with none of them converts nothing
        // (docs/adr/0123).
        let delivered = queued.event;
        let mut metadata = queued.metadata;
        // docs/adr/0116, D7: the macrostep an external event begins is made for the person it
        // was said for, or for nobody; the internal events it raises inherit the run, not a
        // person of their own.
        #[cfg(feature = "std")]
        if external {
            self.state.acting = person;
        }
        #[cfg(not(feature = "std"))]
        let _ = person;
        // EventSchema native lowering: when no typed payload rode with this
        // event, read it out of the `data` every other producer fills, at the
        // door. Data a host lent is held there to the same contract, and
        // answered by the same verdict (docs/adr/0124, D2). The door is one
        // for both forms of a machine (`crate::door`): a machine printed as
        // its own transition body takes its deliveries through it too.
        #[cfg(feature = "std")]
        {
            // docs/adr/0153, D3: the references it carries become this session's own
            // before anything of the machine reads the data.
            let door = match P::BLOBS.events {
                [] => None,
                _ => self.state.host_processors.tree_invokers().blob_door(),
            };
            if let Some(door) = door {
                let event = P::get_event_name(P::event_of(delivered));
                let session = self.policy.own_session_id();
                match crate::saved_state::taken(
                    &**door,
                    P::BLOBS.events,
                    session,
                    event,
                    &metadata.data,
                ) {
                    Ok(None) => {}
                    Ok(Some(data)) => {
                        arrived = Some(core::mem::replace(&mut metadata.data, data));
                    }
                    Err(why) => {
                        return match P::get_event_from_name("error.execution") {
                            Some(error) => {
                                self.bind_in_place(error, &format!("`{event}` payload: {why}"))
                            }
                            None => (Bound::Refused, payload),
                        };
                    }
                }
            }
            match crate::door::admit::<P>(
                P::event_of(delivered),
                lent,
                &metadata.data,
                &mut payload,
            ) {
                Admission::Admitted => {}
                Admission::Replaced { error, refusal } => {
                    return self.bind_in_place(error, &refusal);
                }
                Admission::Refused => return (Bound::Refused, payload),
            }
            // docs/adr/0116, D3 and D6: the person the event was said for is taken
            // into the record the document reads a person as, and a person a field
            // of it does not hold refuses the delivery by the one verdict a payload
            // that does not fit its type takes: never run as said for nobody.
            let nobody = <P::Principal as PrincipalSlot>::NOBODY;
            let principal = if external {
                &self.state.acting
            } else {
                &nobody
            };
            if let Err(refusal) = self.policy.admit_principal(principal) {
                let refusal = format!(
                    "`{}`, said for a person: {refusal}",
                    P::get_event_name(P::event_of(delivered))
                );
                return match P::get_event_from_name("error.execution") {
                    Some(error) => self.bind_in_place(error, &refusal),
                    None => (Bound::Refused, payload),
                };
            }
            // docs/adr/0111, D2: an event a link's row raised carries the handle
            // of the instance it came from, and an instance its link's table no
            // longer holds raises nothing more. A row of it still queued when it
            // closed is taken off the queue and discarded, as a delivery its door
            // refused is, and nothing is taken in its place.
            if external && !self.row_instance_held(lent, &mut payload) {
                return (Bound::Refused, payload);
            }
        }
        // A `no_std` build has no wire and no refusal: its host side holds lent
        // data (`EngineHost::bind_queued`).
        #[cfg(not(feature = "std"))]
        let _ = lent;
        // docs/adr/0115, D4: the event step that takes this event names it by
        // the name `_event.name` holds, the member's own unless a door resolved
        // a longer one to it. An `error.execution` a door took in a delivery's
        // place returned above and is named by its own. docs/adr/0156, D17: it
        // says the data the delivery carried, of an event whose data the model
        // gives a type.
        #[cfg(feature = "trace-port")]
        self.state.trace.taken_under(
            metadata.name.as_str(),
            P::traces_event_data(P::event_of(delivered)).then_some(metadata.data.as_str()),
        );
        if external {
            // §scxml-6.5: Execute finalize before parent's own transition matching
            if concepts::has_finalize::<P>() {
                let event_with_meta = EventWithMetadata {
                    event: P::event_of(delivered),
                    payload,
                    metadata,
                    #[cfg(feature = "std")]
                    target: queued.target,
                };
                self.with_policy(|policy, engine| {
                    policy.execute_finalize_for_child_event(&event_with_meta, engine)
                });
                metadata = event_with_meta.metadata;
                payload = event_with_meta.payload;
            }
            // §scxml-D-mainEventLoop: autoforward belongs to the same
            // preliminary step as `<finalize>` above — both run against the
            // event this drain has just popped off the external queue, and
            // both run before transition selection. §scxml-6.4.2 fixes the
            // position in prose as well: the parent forwards "at the point at
            // which it removes it from the external event queue".
            //
            // Forwarding where the event is *enqueued* instead is a different
            // algorithm, not an earlier one. `raise_external_with_meta` runs
            // inside whatever executable content produced the event, so a
            // transition body that queues two events hands the child both of
            // them before the parent has processed either — the child runs a
            // whole event ahead and the two sessions stop agreeing on what has
            // happened. Run-to-completion is a property of this loop's shape,
            // so the forward has to live in the loop.
            //
            // §scxml-6.4 requires an exact copy, so the metadata rides along
            // with the name. `get_event_name` already returns `&'static str`;
            // pass it directly without an alloc-coupled `to_string()`
            // round-trip, which keeps this compiling under no_std. `target` is
            // deliberately not forwarded: it is a routing decision owned by
            // the `<send>` that produced the original event, and inheriting it
            // would re-route the child's copy instead of delivering it.
            if concepts::has_autoforward::<P>() {
                // §scxml-5.10: under the name the event arrived under, which is
                // the member's own unless a door cut a longer one back to it.
                #[cfg(feature = "std")]
                let name = if metadata.name.is_empty() {
                    P::get_event_name(P::event_of(delivered))
                } else {
                    metadata.name.as_str()
                };
                #[cfg(not(feature = "std"))]
                let name = P::get_event_name(P::event_of(delivered));
                // docs/adr/0116, D4: nothing passes on by itself. The copy is the
                // event's `_event`, and the person it was said for (`_x.principal`)
                // is no field of it: the person rides beside the event and stays
                // with this machine, so a child is told the event as said for
                // nobody.
                #[cfg(feature = "std")]
                let whole = arrived.map(|data| EventMetadata {
                    data,
                    ..metadata.clone()
                });
                #[cfg(feature = "std")]
                let forwarded = whole.as_ref().unwrap_or(&metadata);
                #[cfg(not(feature = "std"))]
                let forwarded = &metadata;
                self.with_policy(|policy, engine| {
                    policy.forward_to_autoforward_children(name, forwarded, engine)
                });
            }
        }
        // §scxml-5.10: Populate policy metadata from event (ports C++ populatePolicyFromMetadata)
        self.policy.populate_event_metadata(&metadata);
        (Bound::Delivered(delivered), payload)
    }

    /// Whether the link's table still holds the instance the event being taken
    /// came from, when a link's row raised it (docs/adr/0111, D2): its data,
    /// `lent` by its host or the `payload` its queue handed over, names the
    /// instance by its handle. True of any event no row raised.
    #[cfg(feature = "std")]
    fn row_instance_held(
        &mut self,
        lent: Option<P::EventData<'_>>,
        payload: &mut P::Payload,
    ) -> bool {
        let row = match lent {
            Some(data) => P::link_row(data),
            None => {
                // The payload is read as every reader reads it, through the
                // policy, and handed back.
                let held: CurrentEventData<'_, P> =
                    CurrentEventData::Queued(core::mem::take(payload));
                let row = P::link_row(P::event_data(&held));
                if let CurrentEventData::Queued(taken) = held {
                    *payload = taken;
                }
                row
            }
        };
        match row {
            Some((kind, handle)) => self.state.holds_link(kind, handle),
            None => true,
        }
    }
}

impl<P: StatePolicy> EngineState<P> {
    // ════════════════════════════════════════
    // Scheduler clock readers (per-build cfg-branched, HAL-routed under no_std)
    // ════════════════════════════════════════

    /// The one part of reading the [`clock`](Self::clock) that is this
    /// machine's: what its HAL answers for [`SceClock::Hal`]. Handed to the
    /// clock code in [`EngineCore`], which is one copy for every machine.
    const HAL_NOW: fn() -> SchedTimePoint = <P::Hal as Hal>::now_ticks_us;

    /// §scxml-3.13: what time it is, for everything this turn arms or judges.
    ///
    /// The clause executes a microstep's executable content as one unit and a
    /// macrostep as a chain of those, so "now" is a property of the turn the
    /// engine is in rather than of the statement asking for it. Between turns
    /// there is no turn for it to be a property of, and the host's queries
    /// ([`time_until_next_scheduled_us`](Engine::time_until_next_scheduled_us),
    /// [`now_us`](Self::now_us)) read the clock live.
    ///
    /// The latch and the reading are [`EngineCore::sched_now`], one copy for
    /// every machine; this hands it the machine's HAL.
    #[inline]
    fn sched_now(&self) -> SchedTimePoint {
        self.core.sched_now(Self::HAL_NOW)
    }

    /// Close a turn opened by [`begin_turn`](Engine::begin_turn) — see
    /// [`EngineCore::close_turn`].
    ///
    /// docs/adr/0132: a proven capacity of the delayed-send queue is a claim
    /// about every run, so a build with debug assertions holds the most entries
    /// the queue has held to it as each turn closes, on both profiles. A std
    /// queue grows past the capacity in silence, and the turn is where every
    /// send the document arms is armed.
    #[inline]
    fn end_turn(&mut self, opened: bool) {
        #[cfg(debug_assertions)]
        if let Some(bound) = P::SCHEDULER_BOUND {
            let held = self.scheduler.high_water();
            assert!(
                held <= bound,
                "the delayed-send queue held {held} entries at once, more than the capacity the \
                 generator proved for this document ({bound}): the analysis undercounts, or a \
                 host armed a delayed send by hand that no document accounts for \
                 (docs/adr/0132)"
            );
        }
        self.core.close_turn(opened);
    }

    /// Resolve `now + delay` for scheduling.
    ///
    /// Adds the delay's microseconds ([`delay_ticks_us`]) to
    /// [`sched_now`](Self::sched_now) via `saturating_add`, clamping a
    /// pathologically large delay to `u64::MAX` rather than wrapping
    /// (`u64::MAX` microseconds ≈ 584 thousand years, so the clamp is
    /// operationally indistinguishable from "infinity").
    ///
    /// The clock counts microseconds on both profiles, the precision a delay is
    /// read to, so the deadline is the delay exactly: no millisecond is
    /// between the text and the deadline, and §scxml-6.2's "no earlier than
    /// its delay" holds by construction.
    #[inline]
    fn sched_now_plus(&self, delay: Duration) -> SchedTimePoint {
        self.sched_now().saturating_add(delay_ticks_us(delay))
    }

    // ════════════════════════════════════════
    // HAL-routed queries (SCE Protocol-Synthesis RFC §synth-5-J-2)
    // ════════════════════════════════════════

    /// Return the policy's [`Hal`]-routed monotonic millisecond tick count.
    ///
    /// Forwards to `<P::Hal>::now_ticks_ms()`. The [`StatePolicy::Hal`]
    /// associated type determines the dispatch target — generated code
    /// today emits `type Hal = StdHal;` so `Engine<MyPolicy>` reads the
    /// host monotonic clock. A future no_std codegen emission can substitute
    /// a different HAL impl (Atomic B-β).
    pub fn hal_now_ticks_ms(&self) -> u64 {
        <P::Hal as Hal>::now_ticks_ms()
    }

    /// Signal the policy's HAL that the runtime has work to drain.
    ///
    /// Forwards to `<P::Hal>::wake()`. On `StdHal` (current generated-code
    /// default) this is a no-op (single-threaded `!Sync` design — see
    /// crate-level doc). No_std HAL impls typically wire this to the
    /// consumer's executor waker (e.g. embassy `Signal::signal()`).
    pub fn hal_wake(&self) {
        <P::Hal as Hal>::wake();
    }

    // ════════════════════════════════════════
    // The inbox (docs/adr/0084, ARCHITECTURE.md "Engine Threading")
    // ════════════════════════════════════════

    /// Hand the inboxes of this session's tree to `child`, a session it is
    /// starting or resuming, before the child's first macrostep: the child's
    /// inbox enters the tree's directory under its session id, so an input a
    /// host posts naming it reaches it, and a post to it wakes the tree's one
    /// owner (ARCHITECTURE.md "Engine Threading", item 3). The parent drives
    /// the child, so the child applies what it was posted at its own
    /// boundaries, the next of which the parent's next drive reaches.
    ///
    /// The tree holds a second session from here on, so its directory opens
    /// here if it was not open, naming this session's own inbox if it has made
    /// one (docs/adr/0084, "Decided while making a tree of one session cost
    /// nothing for a directory"): a tree no session is handed to keeps none.
    #[cfg(feature = "std")]
    pub fn share_tree_inboxes_with<Q: StatePolicy>(&self, child: &mut Engine<Q>) {
        self.tree_inboxes
            .open_with(self.inbox.get().and_then(crate::inbox::SessionInbox::owned));
        child.adopt_tree_inboxes(&self.tree_inboxes);
    }

    /// Apply, on the owner, what other threads posted to this session's one
    /// inbox, oldest first, each by the owner-thread operation of the same
    /// name ([`apply_inbox_input`](Self::apply_inbox_input)). What the inbox
    /// held when the drain reached it, so posters that never stop cannot hold
    /// the owner here; what they post meanwhile waits for the next.
    ///
    /// Made at each macrostep boundary, before the external queue is
    /// consulted, and where the run ends; before this machine puts an event of
    /// its own on that queue ([`enqueue_external`](Self::enqueue_external)),
    /// [`drain_before_own`](Self::drain_before_own) makes it.
    ///
    /// One drain at a time. Applying an input queues an external event (a
    /// posted event, a host-run invocation's `done.invoke`), and that enqueue
    /// asks for a drain first: the drain already applying is that drain, and
    /// takes what it held in order, so the inner request is nothing and an
    /// applied input is queued as it stands, without a drain inside it.
    /// Whether a drain begins, and how many inputs it takes, is the drain's
    /// core's to say (`crate::inbox::drain`, docs/adr/0147 D4); this moves
    /// the inputs.
    ///
    /// Only in a build that has an inbox to drain: the `std` profile's own, or
    /// one attached with the `bounded-inbox` feature. A bare-metal build with
    /// neither carries no drain, and no call of one.
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    fn drain_inbox(&mut self) {
        if self.inbox_drain.begin() {
            self.apply_held_inputs();
        }
    }

    /// Before an event of this machine's own joins its external queue: what
    /// the inbox holds is applied first, and the event goes behind it, unless
    /// a drain is under way, whose applying of an input queues the event, which
    /// then joins the queue in that input's place (docs/adr/0084, D2 as
    /// amended at step 9).
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    fn drain_before_own(&mut self) {
        if let crate::inbox::drain::Own::AfterDrain = self.inbox_drain.own() {
            self.apply_held_inputs();
        }
    }

    /// The body of a drain that began: this session's one inbox, whichever
    /// kind it is, and then the drain is over. It holds this session's inputs
    /// alone, since an input that names another session was posted to that
    /// session's inbox (ARCHITECTURE.md "Engine Threading", item 3), so
    /// applying one never reaches another engine of the tree.
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    fn apply_held_inputs(&mut self) {
        // What enters the external queue from here until the drain is over is
        // an input the inbox held, or an event that applying one queues.
        #[cfg(feature = "inbox-port")]
        self.inbox_port.draining(true);
        match self.inbox.get() {
            None => {}
            #[cfg(feature = "std")]
            Some(crate::inbox::SessionInbox::Owned(_)) => self.apply_owned_inputs(),
            #[cfg(feature = "bounded-inbox")]
            Some(&crate::inbox::SessionInbox::Attached(attached)) => {
                self.apply_attached_inputs(attached);
            }
        }
        self.inbox_drain.finish();
        #[cfg(feature = "inbox-port")]
        self.inbox_port.draining(false);
    }

    /// [`apply_held_inputs`](Self::apply_held_inputs) of a session whose one
    /// inbox is its own, in the `std` profile.
    #[cfg(feature = "std")]
    fn apply_owned_inputs(&mut self) {
        // The engine's own inbox holds no type of this machine's, so taking
        // from it is the same code for every machine and only applying is
        // this machine's.
        let held = self
            .inbox
            .get()
            .and_then(crate::inbox::SessionInbox::owned)
            .map_or(0, crate::inbox::OwnedInbox::per_boundary);
        self.inbox_drain.reach(held);
        let mut taken = 0;
        while self.inbox_drain.take_another() {
            let Some(input) = self
                .inbox
                .get()
                .and_then(crate::inbox::SessionInbox::owned)
                .and_then(crate::inbox::OwnedInbox::take)
            else {
                self.inbox_drain.ran_dry();
                break;
            };
            taken += 1;
            self.apply_held_input(input);
        }
        if taken > 0 {
            self.tree_inboxes.count_taken(taken);
        }
    }

    /// [`apply_held_inputs`](Self::apply_held_inputs) of a session whose one
    /// inbox is `attached`: only with the `bounded-inbox` feature, which is
    /// what attaches one.
    #[cfg(feature = "bounded-inbox")]
    #[inline]
    fn apply_attached_inputs(&mut self, attached: crate::inbox::AttachedInbox<P>) {
        // Named by path: the calls on the attached inbox are calls on a trait
        // object, which need no import, and the profile without `std` makes no
        // other.
        self.inbox_drain
            .reach(crate::inbox::InboxSource::per_boundary(attached));
        while self.inbox_drain.take_another() {
            let Some(input) = crate::inbox::InboxSource::take(attached) else {
                self.inbox_drain.ran_dry();
                break;
            };
            self.apply_inbox_input(input);
        }
    }

    /// Put `event`, an event this machine queues itself, on its external
    /// queue: every external enqueue of the engine goes through here
    /// (docs/adr/0084, D2).
    ///
    /// The external queue takes events in the order they arrived. What another
    /// thread posted before this event (the post a host-served `<send>` waited
    /// for, W3C test 201) arrived first, so the inbox is drained before the
    /// event joins the queue, and not only at the macrostep boundary. That
    /// covers a `<send>` to this session, a host-run invocation's ending and
    /// report, a delayed send or a deadline released by `tick`, a child's
    /// report to this session, and a host's own `raise_external`.
    ///
    /// The internal queue does not drain ([`raise`](Self::raise)): it is the
    /// running macrostep's own, and arrival order is the external queue's.
    pub(crate) fn enqueue_external(&mut self, event: EventWithMetadata<P::Event, P::Payload>) {
        self.enqueue_external_for(event, <P::Principal as PrincipalSlot>::NOBODY);
    }

    /// [`enqueue_external`](Self::enqueue_external), for an event said for
    /// `person` (docs/adr/0116, D3): the person rides beside it on the queue, as
    /// a typed payload does, and is the run's when the event is taken.
    fn enqueue_external_for(
        &mut self,
        event: EventWithMetadata<P::Event, P::Payload>,
        person: P::Principal,
    ) {
        #[cfg(any(feature = "std", feature = "bounded-inbox"))]
        self.drain_before_own();
        Self::enqueue(&mut self.external_queue, event, person);
        #[cfg(feature = "inbox-port")]
        self.inbox_port.entered();
    }

    /// Apply one posted `input` by the call a direct caller on the owner
    /// makes, so a posted input and a direct one cannot differ. Only with the
    /// `bounded-inbox` feature, whose attached inbox is what holds one.
    #[cfg(feature = "bounded-inbox")]
    fn apply_inbox_input(&mut self, input: crate::inbox::InboxInputOf<P>) {
        use crate::inbox::InboxInput;
        match input {
            // What `raise_external_with_meta` does, without its drain: the drain
            // applying this input is the one that would run, and a call back
            // into `enqueue_external` would be a cycle in the call graph
            // (raise -> drain -> apply -> raise) that the bare-metal stack bound
            // (`nostd-footprint`) cannot be computed over, though the
            // drain's core would queue it in place after one level.
            InboxInput::ExternalEvent(event) => {
                Self::enqueue(
                    &mut self.external_queue,
                    event,
                    <P::Principal as PrincipalSlot>::NOBODY,
                );
                #[cfg(feature = "inbox-port")]
                self.inbox_port.entered();
            }
            #[cfg(feature = "std")]
            InboxInput::ExternalEventByName { name, metadata } => {
                self.raise_external_by_name_with_meta(&name, &metadata);
            }
            #[cfg(feature = "std")]
            // The attached inbox resolved the address when the ending was
            // posted (ARCHITECTURE.md "Engine Threading", item 3), and holds
            // an ending of its own session without it, so none is read here:
            // reading this session's id would read the policy, which a drain
            // made inside the policy's own code must not.
            InboxInput::HostInvokeEnding {
                session_id,
                processor_type,
                invoke_id,
                token,
                done,
                data,
                origin,
                pulled,
            } => {
                debug_assert!(
                    session_id.is_none(),
                    "an inbox holds an ending still addressed to a session"
                );
                self.apply_posted_host_invoke_ending(
                    crate::host_processor::HostInvokeEnding {
                        processor_type: &processor_type,
                        invoke_id: &invoke_id,
                        token,
                        done,
                        data: &data,
                        origin: origin.as_ref(),
                    },
                    pulled,
                );
            }
        }
    }

    /// [`apply_inbox_input`](Self::apply_inbox_input) for an input of the
    /// engine's own inbox, which holds it without this machine's types: the
    /// same operations, and only they are this machine's code.
    #[cfg(feature = "std")]
    fn apply_held_input(&mut self, held: crate::inbox::HeldInput) {
        use crate::inbox::HeldInput;
        match held {
            // Queued without a drain, as a posted event of the attached inbox
            // is: the drain applying it is the one that would run.
            HeldInput::ExternalEvent { queued, payload } => {
                Self::enqueue_queued(&mut self.external_queue, queued, || {
                    (
                        crate::inbox::payload_of(payload),
                        <P::Principal as PrincipalSlot>::NOBODY,
                    )
                });
                #[cfg(feature = "inbox-port")]
                self.inbox_port.entered();
            }
            HeldInput::ExternalEventByName { name, metadata } => {
                self.raise_external_by_name_with_meta(&name, &metadata);
            }
            // Its address was resolved when it was posted, so it is this
            // session's, and the type holds no session to read.
            HeldInput::HostInvokeEnding(mut ending) => {
                let pulled = ending.take_pulled();
                self.apply_posted_host_invoke_ending(ending.as_ending(), pulled);
            }
        }
    }

    /// A posted host-run invocation's `ending`, of this session, applied as
    /// the host's own call on the owner would be:
    /// [`complete_host_invoke`](Self::complete_host_invoke) or
    /// [`fail_host_invoke`](Self::fail_host_invoke), through the body both
    /// share. The token check is theirs, so a stale ending is refused here as
    /// a direct one is (§scxml-6.4); the poster was answered when the inbox
    /// took it, so the refusal is logged. `pulled`, the page a call of an
    /// operation that pulls took beside its completion, is taken in when the
    /// ending is, and dropped with it when it is refused (docs/adr/0243, D2).
    #[cfg(feature = "std")]
    fn apply_posted_host_invoke_ending(
        &mut self,
        ending: crate::host_processor::HostInvokeEnding<'_>,
        pulled: Option<Box<crate::seam_call::PulledPage>>,
    ) {
        if !self.end_host_invoke_by_host(ending) {
            crate::host_processor::note_refused_posted_ending(&ending);
            return;
        }
        if let Some(page) = pulled {
            self.take_in_pulled(*page);
        }
    }

    // ════════════════════════════════════════
    // Lifecycle (matches C++ public API)
    // ════════════════════════════════════════

    /// Whether the engine is running (not stopped or awaiting completion).
    pub fn is_running(&self) -> bool {
        self.core.main_loop.is_running
    }

    /// Whether this machine's external or internal queue holds an event: one a
    /// macrostep would take, apart from what its inbox holds and the delayed
    /// sends its scheduler keeps
    /// ([`time_until_next_scheduled_ms`](Engine::time_until_next_scheduled_ms)).
    /// A host that drives the machine one macrostep at a time reads it to know
    /// whether the machine has a step to take (docs/adr/0178, D2).
    pub fn has_queued_events(&self) -> bool {
        self.external_queue.has_events() || self.internal_queue.has_events()
    }

    /// How many inputs the sessions of this machine's tree have taken from
    /// inboxes of their own ([`Engine::inbox`]), counted round. A host that
    /// drives the machine and keeps its state reads it before a drive and after
    /// it: a drive that changed it took in something posted (an event, the
    /// ending of a host-run invocation, the answer of a call of a seam that
    /// waits), so the state it left is another one, though the host handed the
    /// machine nothing and no delayed send came due.
    #[cfg(feature = "std")]
    pub fn inputs_taken(&self) -> usize {
        self.tree_inboxes.taken()
    }

    /// Whether a call of a seam that waits (docs/adr/0243, D1) that a session of
    /// this machine's tree started is running: the runner answers it to this
    /// engine alone, so a host that lets the engine go before the answer came
    /// has the call start again where it restores the state.
    #[cfg(feature = "std")]
    pub fn runs_seam_calls(&self) -> bool {
        self.host_processors.tree_invokers().running_seam_calls() > 0
    }

    /// How many macrosteps ran on a scheduler-driven machine before any
    /// [`tick`](Engine::tick).
    ///
    /// Non-zero means the host is driving with [`step`](Engine::step) a machine
    /// whose policy sets
    /// [`NEEDS_EVENT_SCHEDULER`](StatePolicy::NEEDS_EVENT_SCHEDULER): the
    /// delayed events sitting in the scheduler have had no opportunity to fire.
    /// It stops counting once `tick` has run, so a host that mixes the two
    /// reads zero-or-more from its start-up and nothing after. Always `0` for a
    /// machine with no delayed send, whatever the host calls.
    ///
    /// A test harness can assert on it; a supervising host can log it. Either
    /// way the wiring mistake becomes something a program can see, which is
    /// what a `step`-only loop otherwise never offers.
    pub fn unattended_scheduler_steps(&self) -> u32 {
        self.core.unattended_scheduler_steps
    }

    /// The most delayed events the delayed-send queue has held at once in this
    /// run (docs/adr/0132), which a test holds to the policy's
    /// [`SCHEDULER_BOUND`](StatePolicy::SCHEDULER_BOUND). Kept only by a build
    /// with debug assertions; `0` for a machine that keeps no queue.
    #[cfg(debug_assertions)]
    pub fn scheduled_high_water(&self) -> usize {
        self.scheduler.high_water()
    }

    /// How many events this engine took off the external queue and discarded
    /// because no transition in any active state matched them.
    ///
    /// Discarding is what the clause requires. This is the part the clause does
    /// not cover: the host that queued the event cannot otherwise tell that
    /// outcome from a handled one, because a self transition, a targetless
    /// internal transition and a discard all leave the configuration alone.
    /// Comparing the count across a drive is what turns "the machine ignored
    /// what I sent" into something the program can see — the event name the
    /// host used may simply not be one this configuration answers.
    ///
    /// The Interpreter has answered this all along
    /// (`StateMachine::processEvent`'s `TransitionResult::success`, and
    /// `getStatistics().failedTransitions`); this is the generated engines'
    /// side of the same question, so a document moving to AOT keeps it.
    ///
    /// Counts external-queue events only. An internal `<raise>` that matches
    /// nothing is discarded too, but both ends of that are inside the document.
    ///
    /// It counts, too, an external delivery its door refused in a document
    /// that declares no `error.execution`: nothing is taken in its place, so
    /// this is where the host sees it (docs/adr/0086, section 4.2).
    pub fn discarded_external_events(&self) -> u32 {
        // §scxml-3.1.2 is the clause: an event no transition matches is
        // discarded. Cited in the body rather than the doc comment because the
        // ledger's Rust resolver binds a citation to the symbol that encloses
        // it, and a `///` line encloses nothing.
        self.core.discarded_external_events
    }

    /// The most recent event [`discarded_external_events`](Self::discarded_external_events)
    /// counted, or `None` while that count is zero.
    ///
    /// A count says something went nowhere; this says which thing did, which is
    /// the question a host debugging a stalled supervisor actually has. Copy,
    /// so reading it costs nothing on the no_std profile.
    pub fn last_discarded_event(&self) -> Option<P::Event> {
        self.core.last_discarded_event.map(Self::event_of)
    }

    /// Record which reading §scxml-B-2-8-1 gave the payload just bound.
    ///
    /// Called by generated code immediately after it binds `_event`, because
    /// that is the only moment the rung is known — see
    /// [`PayloadReading`](crate::PayloadReading). Four of the five readings are
    /// the ladder working and are recorded by being ignored; the fifth is the
    /// one a host is wrong about.
    ///
    /// `event` is the event's number, as
    /// [`bind_current_event`](StatePolicy::bind_current_event) is handed it
    /// (docs/adr/0123).
    pub fn note_payload_reading(&mut self, event: EventId, reading: crate::PayloadReading) {
        self.core.note_payload_reading(event, reading);
    }

    /// How many events arrived carrying a payload that announced itself as
    /// structure and that the datamodel could not read as one.
    ///
    /// The clause requires the fallback: content the processor cannot
    /// interpret becomes a space-normalized string. What it does not require —
    /// and what nothing here used to provide — is any way for the host that
    /// SENT that payload to learn its fields have stopped existing. The
    /// document reads `_event.data.field`, gets nothing, assigns nothing, and
    /// the run continues; measured 2026-08-22 on three independent Lua
    /// implementations, a payload in Lua's own table syntax silently emptied
    /// every variable the receiving transition assigned, including the one
    /// that primes the next session.
    ///
    /// Counts only the reading a host can act on. Prose delivered as text is
    /// the ladder working (W3C test 562) and is not counted, because a
    /// diagnostic that fires when nothing is wrong is one nobody reads.
    ///
    /// Comparing the count across a delivery is what turns "the machine
    /// ignored my payload" into a fact, and
    /// [`last_undecodable_payload`](Self::last_undecodable_payload) says which
    /// delivery it was.
    pub fn undecodable_payloads(&self) -> u32 {
        self.core.undecodable_payloads
    }

    /// The most recent event [`undecodable_payloads`](Self::undecodable_payloads)
    /// counted, or `None` while that count is zero.
    ///
    /// Copy, so reading it costs nothing on the no_std profile — the same
    /// shape as [`last_discarded_event`](Self::last_discarded_event), and for
    /// the same reason: a count says something was lost, this says what.
    pub fn last_undecodable_payload(&self) -> Option<P::Event> {
        self.core.last_undecodable_payload.map(Self::event_of)
    }

    /// How many external events the host handed this machine that it never
    /// looked at, because it had already stopped.
    ///
    /// §scxml-D-mainEventLoop exits when the machine reaches a top-level final
    /// state, and §scxml-3.13 is explicit that the interpreter is then
    /// done. Refusing the event is therefore correct — and, exactly as with
    /// [`discarded_external_events`](Self::discarded_external_events) and
    /// [`undecodable_payloads`](Self::undecodable_payloads), being unable to
    /// SAY it happened is not part of the clause.
    ///
    /// This is the count that separates the third explanation from the other
    /// two. A host that sent an event and saw nothing move has three
    /// candidates:
    ///
    /// | what happened | which count moves |
    /// | --- | --- |
    /// | dequeued, no transition matched | `discarded_external_events` |
    /// | dequeued, a transition matched but its guard was false | neither |
    /// | never dequeued — the machine had stopped | this one |
    ///
    /// Measured 2026-08-22: a consumer reported a guarded transition that
    /// "never fires", and four rewrites of the guard later the guard was still
    /// the suspect. Driving the same document here fired it on the first try,
    /// at that consumer's own pinned revision — so the difference was never
    /// the guard, and nothing in this engine could have said so.
    pub fn unseen_external_events(&self) -> u32 {
        self.core.unseen_external_events
    }

    /// The most recent event [`unseen_external_events`](Self::unseen_external_events)
    /// counted, or `None` while that count is zero.
    ///
    /// A count says an event went unlooked-at; this says which one, which is
    /// what a host debugging a supervisor that stopped answering actually
    /// needs.
    pub fn last_unseen_event(&self) -> Option<P::Event> {
        self.core.last_unseen_event.map(Self::event_of)
    }

    /// How many `error.*` events this engine raised that no transition in any
    /// active state answered.
    ///
    /// The clause requires the processor to signal its own failures as
    /// `error.*` events on the internal queue, and says in the same breath that
    /// "they are ignored if no transition is found that matches them". Being
    /// ignored is the clause. Being unable to say it happened is not, and the
    /// difference matters to exactly one party: the host, which did not write
    /// the document, cannot see the failure anywhere in the configuration, and
    /// is the only one positioned to do something about it. A supervisor
    /// driving a machine whose `<assign>` silently fails every round reads
    /// `is_running() == true` and a plausible state forever.
    ///
    /// This is the sibling of
    /// [`discarded_external_events`](Self::discarded_external_events), and the
    /// two are deliberately separate counts rather than one. That one stops at
    /// the external queue because an author's unmatched `<raise>` has both ends
    /// inside the document; an error event's sender is the engine, so the same
    /// reasoning does not reach it. An author's `<raise>` that matches nothing
    /// is still not counted here.
    ///
    /// An error the document *did* answer is not counted either — the document
    /// dealt with it, and its handling is visible in the configuration the host
    /// can already read. What this counts is only the silent case.
    ///
    /// The C++ Interpreter has answered this all along, through
    /// `getLastStateMachineError()` and the `error.execution` message it raises
    /// with the failure text; this is the generated engines' side of it.
    pub fn unhandled_error_events(&self) -> u32 {
        // §scxml-3.12.2 is the clause: error events go on the internal queue
        // and are ignored when nothing matches them. Cited in the body because
        // the ledger's Rust resolver binds a citation to the symbol enclosing
        // it, and a `///` line encloses nothing.
        self.core.unhandled_error_events
    }

    /// The most recent `error.*` event
    /// [`unhandled_error_events`](Self::unhandled_error_events) counted, or
    /// `None` while that count is zero.
    ///
    /// Which error it was narrows a silent failure from "something in this
    /// machine is broken" to a class: `error.execution` is the document's own
    /// executable content failing, `error.communication` is a `<send>` or
    /// `<invoke>` that could not reach its target — two different repairs, and
    /// a count alone does not separate them. Copy, so reading it costs nothing
    /// on the no_std profile.
    pub fn last_unhandled_error(&self) -> Option<P::Event> {
        self.core.last_unhandled_error.map(Self::event_of)
    }

    /// How many `error.*` events this engine refused to queue because the
    /// error handler that raised them had been failing for a hundred links
    /// running (`MAX_ERROR_CASCADE_DEPTH`, internal — the number is the
    /// engine's to choose and the count is what a host reads).
    ///
    /// The clause says an unmatched error event is ignored, and
    /// [`unhandled_error_events`](Self::unhandled_error_events) is that case.
    /// This is its opposite and its worse half: the document *does* match the
    /// error, and the handler fails the same way every time. The failure
    /// raises `error.execution`, the same transition answers it, and the drain
    /// never empties. Nothing in §scxml-3.12.2 covers it — the clause bounds
    /// what happens to an error nobody wants, not an error everybody wants and
    /// nobody can handle.
    ///
    /// Left to run, that is not a hang: it is a core at 100% forever. Measured
    /// 2026-08-19 on a two-line document, the Python engine turned 37,000
    /// links a second while its configuration never moved and
    /// `is_running()` stayed `true` — the exact reading an unattended
    /// supervisor takes as healthy. So the engine stops feeding the chain and
    /// says how often it had to, which is the one fact that separates "this
    /// machine is idle" from "this machine's error handling is broken".
    ///
    /// A document that fails five hundred times cleanly counts zero here: the
    /// chain is measured from *handler to handler*, not from failure to
    /// failure, and any other internal event resets it. Nothing is discarded
    /// that a working document would have processed.
    pub fn error_cascade_events(&self) -> u32 {
        self.core.error_cascade_events
    }

    /// The most recent `error.*` event
    /// [`error_cascade_events`](Self::error_cascade_events) refused, or `None`
    /// while that count is zero.
    ///
    /// Which error it was names the repair: `error.execution` is a handler
    /// whose own executable content fails, `error.communication` a handler
    /// that answers an unreachable target by talking to it again. Copy, so
    /// reading it costs nothing on the no_std profile.
    pub fn last_error_cascade_event(&self) -> Option<P::Event> {
        self.core.last_error_cascade_event.map(Self::event_of)
    }

    /// How many macrosteps this engine stopped short because their chain was
    /// still going after `MAX_MACROSTEP_MICROSTEPS` microsteps (internal — the
    /// number is the engine's to choose and the count is what a host reads).
    ///
    /// The specification says a macrostep ends in a configuration where
    /// nothing is enabled by NULL and no internal event is left, and its
    /// Principles and Constraints add that a macrostep *may not terminate* and
    /// that this "is currently allowed". A document with a cyclic eventless
    /// transition is therefore not malformed, and neither is one whose
    /// `<raise>` answers itself; both are documents whose macrostep is
    /// infinite, and an engine that runs either to the letter never returns.
    ///
    /// Both are counted here, because they are the same fact to a host: the
    /// macrostep it just drove did not reach a stable configuration. Which
    /// chain it was is what
    /// [`last_truncated_macrostep_state`](Self::last_truncated_macrostep_state)
    /// points at.
    ///
    /// This engine does not run it to the letter. It stops, and this count is
    /// how a host learns that it did — because every other reading says the
    /// opposite: [`get_current_state`](Self::get_current_state) answers,
    /// [`is_running`](Self::is_running) is `true`, and the call returned in
    /// microseconds. The configuration behind those answers is *not* the
    /// stable one §scxml-3.13 promises; it is wherever the hundredth microstep
    /// happened to land, and the document has more to do that this engine will
    /// not do.
    ///
    /// A document whose chain is a hundred microsteps long and then settles
    /// counts zero: the ceiling is on microsteps *taken*, and the macrostep is
    /// only counted here when the loop still had work after them — a
    /// transition enabled by NULL, or an event left on the internal queue.
    /// Long chains are ordinary; endless ones are not.
    ///
    /// Present with the `macrostep-diagnostics` feature only (in `default`),
    /// deliberately. A build without the report that still answered this would
    /// hand back a `0` that means "not counted" while its reader took it as
    /// "did not happen" — a wrong answer where a compile error is available.
    #[cfg(feature = "macrostep-diagnostics")]
    pub fn truncated_macrosteps(&self) -> u32 {
        self.core.truncated_macrosteps
    }

    /// The state this engine was in when it last stopped a macrostep that way,
    /// or `None` while [`truncated_macrosteps`](Self::truncated_macrosteps) is
    /// zero.
    ///
    /// Which state it was is the whole repair: an endless chain is a closed
    /// walk through the state graph, and this names one state on it — the
    /// source of the transition that was refused, or the state the drain was
    /// standing in when it stopped taking internal events. The count alone
    /// says a document somewhere cannot settle; this says where to look. Copy,
    /// so reading it costs nothing on the no_std profile.
    ///
    /// Present with the `macrostep-diagnostics` feature only, for the reason
    /// its sibling is.
    #[cfg(feature = "macrostep-diagnostics")]
    pub fn last_truncated_macrostep_state(&self) -> Option<P::State> {
        self.core.last_truncated_macrostep_state.map(P::state_of)
    }

    /// How many invocations of the main event loop this engine handed back with
    /// an external event still queued, because the invocation had already taken
    /// [`max_external_events_per_call`](Self::max_external_events_per_call) of
    /// them (ARCHITECTURE.md "External-Event Budget").
    ///
    /// [`truncated_macrosteps`](Self::truncated_macrosteps) counts a macrostep
    /// that does not end; this counts the other way a call fails to return:
    /// every macrostep ends, and each one queues the event that starts the next
    /// (`<send event="again"/>`, no target, answered by a transition that sends
    /// it again). The specification bounds neither, and an engine that ran
    /// either to the letter would never return, with `get_current_state`
    /// answering, `is_running` true and no sign that anything went wrong. This is
    /// that sign.
    ///
    /// Counted when the loop still had work after the budget. A call that takes
    /// exactly the budget and empties the queue counts zero: a long backlog is
    /// ordinary, an endless one is not. The events left queued stay queued, so a
    /// host that calls again gets another budget and the machine goes on from
    /// where it was; what the host learns is that this call did not reach quiet.
    ///
    /// A cut of the same-instant bound on the scheduler counts here too (see
    /// [`tick`](Engine::tick)).
    ///
    /// Present with the `macrostep-diagnostics` feature only, for the reason
    /// `truncated_macrosteps` is: the BOUND is in every build, and only this
    /// report waits for the feature.
    #[cfg(feature = "macrostep-diagnostics")]
    pub fn truncated_event_chains(&self) -> u32 {
        self.core.truncated_event_chains
    }

    /// The event at the head of the queue when this engine last handed a call
    /// back that way, or `None` while
    /// [`truncated_event_chains`](Self::truncated_event_chains) is zero. In a
    /// chain that sends itself an event it is that event: the count says a call
    /// did not reach quiet and this says what it was still taking. For a cut of
    /// the scheduler it is the event of the due entry left waiting, and `None`
    /// when that entry delivers no event of this machine's.
    ///
    /// Present with the `macrostep-diagnostics` feature only, for the reason
    /// its sibling is.
    #[cfg(feature = "macrostep-diagnostics")]
    pub fn last_truncated_event(&self) -> Option<P::Event> {
        self.core.last_truncated_event.map(Self::event_of)
    }

    /// The most external events one invocation of the main event loop may take.
    /// Present on every profile: it is the bound, not the report.
    pub fn max_external_events_per_call(&self) -> u32 {
        self.core.main_loop.max_external_events_per_call
    }

    /// Let a host choose the budget of one invocation. A host that hands the
    /// machine a backlog it means the machine to work through in one call knows
    /// its size, and this engine does not. Settable at any time.
    ///
    /// A budget of zero takes no event, so every call would hand control back
    /// with the queue untouched and say it had been cut: a machine that cannot
    /// run, not a stricter one. The contract refuses it, and here the type does:
    /// a [`NonZeroU32`](core::num::NonZeroU32) cannot hold it.
    pub fn set_max_external_events_per_call(&mut self, limit: core::num::NonZeroU32) {
        self.core.main_loop.max_external_events_per_call = limit.get();
    }

    /// The most microsteps one macrostep of this machine takes before it is
    /// stopped (`MAX_MACROSTEP_MICROSTEPS` where never set), which a host that
    /// has proven the length of its document's macrosteps sets to that length
    /// (docs/adr/0242, D6). Settable at any time, and held for every macrostep
    /// from then on.
    pub fn set_max_microsteps_per_macrostep(&mut self, limit: core::num::NonZeroU32) {
        self.core.main_loop.max_microsteps_per_macrostep = limit.get() as usize;
    }

    /// Whether the macrostep the last host call drove was stopped at
    /// the microstep ceiling (`MAX_MACROSTEP_MICROSTEPS`) rather than reaching a stable
    /// configuration — the one macrostep's answer, where `truncated_macrosteps`
    /// (with the `macrostep-diagnostics` feature) counts every one.
    ///
    /// Present on every profile: it reads the flag that enforces the bound,
    /// not the report that waits for that feature. A generated
    /// `sce-static` machine's snapshot carries it, so a host never mistakes
    /// the configuration a stopped macrostep left for a stable one (the
    /// Kotlin snapshot's `truncated`).
    pub fn last_macrostep_truncated(&self) -> bool {
        self.core.main_loop.macrostep_truncated
    }

    /// Current active (leaf) state.
    pub fn get_current_state(&self) -> P::State {
        P::state_of(self.core.current_state)
    }

    /// §scxml-3.11: Full list of active states — the configuration Appendix
    /// D's procedures read, and what history recording and In() see — in
    /// document order, for every machine alike: a configuration is a set, and
    /// the engine keeps it as one.
    ///
    /// SCE Protocol-Synthesis RFC §synth-5-J-2: returns the document's own
    /// [`Configuration`](StatePolicy::Configuration), which is a `Vec<P::State>`
    /// under std and a `heapless::Vec<P::State, N>` under no_std with `N` the
    /// most states one configuration of the document holds. The engine keeps
    /// the configuration as a set of numbers (docs/adr/0064); this is it in
    /// the machine's own states.
    pub fn get_active_states(&self) -> P::Configuration {
        let mut active = P::Configuration::default();
        for state in self.run_store.view().configuration().iter() {
            active.push_bounded(P::state_of(state));
        }
        active
    }

    /// What `history` recorded when its parent was last exited, in document
    /// order; `None` before that ever happened.
    #[cfg(feature = "std")]
    pub fn history_value(&self, history: P::History) -> Option<Vec<P::State>> {
        let recorded = self
            .run_store
            .view()
            .history_value(P::history_id(history))?;
        Some(recorded.iter().map(P::state_of).collect())
    }

    /// Make `states` what `history` recorded, for a restore that has checked
    /// them against the document (`saved_state::restore_history`, a plain code
    /// span: that module does not exist on the no_std docs profile).
    pub fn set_history_value(&mut self, history: P::History, states: &[P::State]) {
        let mut store = self.run_store.view_mut();
        let (_, mut record) = store.record_history(P::history_id(history));
        for &state in states {
            record.insert(P::state_id(state));
        }
    }

    /// Whether `state` is in the configuration: what the generated `In()`
    /// predicate asks.
    pub fn is_active(&self, state: P::State) -> bool {
        self.run_store.view().is_active(P::state_id(state))
    }

    /// Whether the configuration takes an entry of `journal` (docs/adr/0243,
    /// D5): it holds a state whose `sce:takes` names the journal
    /// ([`StatePolicy::TAKES`]), or the document names the journal in no
    /// `sce:takes` and takes its entries in every configuration. What the host
    /// asks before it hands the session an entry of a journal it follows; while
    /// the answer is no, the entry waits unread.
    pub fn takes(&self, journal: &str) -> bool {
        match P::TAKES.iter().find(|(taken, _)| *taken == journal) {
            Some((_, states)) => states.iter().any(|state| self.is_active(*state)),
            None => true,
        }
    }

    /// Name the calls this machine makes for the entries it carries out by
    /// `follower` (docs/adr/0243, D6): called by the host that follows its
    /// journals, once it started or restored the machine and before it drives
    /// it. A call of a machine given none is made for no entry, and raises
    /// `error.execution`.
    #[cfg(feature = "std")]
    pub fn follow(&mut self, follower: crate::seam_call::Follower) {
        self.follower = Some(Box::new(follower));
    }

    /// The entry a start of the call `waiting` is made for: the one the session
    /// took last of the journal `journal`; `None` when it took none.
    #[cfg(feature = "std")]
    fn entry_carried(
        &self,
        journal: &str,
        waiting: &crate::seam_call::WaitingSeamCall,
    ) -> Option<Box<crate::seam_call::CarriedEntry>> {
        let follower = self.follower.as_ref()?;
        Some(Box::new(crate::seam_call::CarriedEntry {
            store: follower.store.clone(),
            position: *follower.taken.get(journal)?,
            machine: follower.machine.clone(),
            seam: waiting.seam.to_string(),
            operation: waiting.operation.to_string(),
        }))
    }

    /// Appendix D's isInFinalState for `state` over the configuration: what a
    /// generated `<final>` asks of the `<parallel>` it may complete.
    pub fn is_state_in_final_state(&self, state: P::State) -> bool {
        microstep::is_in_final_state(
            P::TABLES,
            P::state_id(state),
            self.run_store.view().configuration(),
        )
    }

    /// §scxml-3.7: Whether this session has ended — that is, whether the run
    /// has entered a `<final>` whose parent is the `<scxml>` element.
    ///
    /// §scxml-D-enterStates sets `running = false` for a `<final>` only when
    /// `isSCXMLElement(s.parent)`; a nested one queues `done.state.<parent>`
    /// and the machine carries on. So the structural question — "is this
    /// state a `<final>` element" — is [`StatePolicy::is_final_state`], and
    /// it is not the completion criterion on its own. Everything that means
    /// "the machine is done" keys on this method: `run_until_completion`, the
    /// completion callback, and the `done.invoke.<id>` a parent emits for an
    /// invoked child. The same answer as
    /// [`terminal_state`](Self::terminal_state)`().is_some()`.
    pub fn is_in_final_state(&self) -> bool {
        self.core.main_loop.terminal_state.is_some()
    }

    /// The top-level `<final>` the run ended in (§scxml-D-enterStates), or
    /// `None` while it is still running or when it was never started.
    ///
    /// The one answer to "where did this run end". It is recorded when the
    /// final is entered, so it does not depend on what the configuration
    /// holds afterwards — Appendix D's exitInterpreter leaves the
    /// configuration empty.
    pub fn terminal_state(&self) -> Option<P::State> {
        self.core.main_loop.terminal_state.map(P::state_of)
    }

    /// Appendix D's `s.isFirstEntry`, taken (§scxml-D-enterStates).
    ///
    /// True exactly once per run for `state` — the entry on which a
    /// late-binding document binds that state's `<data>` — and false on every
    /// entry after it. The generated entry code asks this rather than keeping
    /// its own flag, so the rule is written once for every machine.
    #[cfg(feature = "std")]
    pub fn claim_late_binding_first_entry(&mut self, state: P::State) -> bool {
        self.late_bound_states.insert(state)
    }

    /// Whether the event being processed came off the external queue
    /// (§scxml-5.10.1 `_event.type`).
    ///
    /// Decided where the event was dequeued, so an internal event raised
    /// while an external one waits — or the reverse — is typed by the queue it
    /// was taken from, not by whatever was enqueued last.
    pub fn is_current_event_external(&self) -> bool {
        self.core.current_event_from_external_queue
    }

    /// The data `data` of the event `event` the session `session` sends, as it leaves
    /// it: every reference to a blob in it in transit (docs/adr/0153, D3); `None`
    /// where it leaves as it is, holding none or under no door.
    ///
    /// # Errors
    ///
    /// Why, where a reference names a blob the session holds no grant of: the event
    /// is not sent, as one a `<param>` of which cannot be carried.
    #[cfg(feature = "std")]
    pub fn blobs_sent(
        &self,
        session: &str,
        event: &str,
        data: &str,
    ) -> Result<Option<String>, &'static str> {
        match self.host_processors.tree_invokers().blob_door() {
            Some(door) => crate::saved_state::sent(&**door, P::BLOBS.events, session, event, data),
            None => Ok(None),
        }
    }

    /// The blobs `data`, of the event `event` as [`blobs_sent`](Self::blobs_sent)
    /// answered it, names: what an entry of the journal whose data it is names
    /// (docs/adr/0153, D3).
    #[cfg(feature = "std")]
    pub fn blobs_named(&self, event: &str, data: &str) -> Vec<crate::BlobInTransit> {
        crate::saved_state::in_transit(P::BLOBS.events, event, data)
    }

    /// §scxml-5.5 + 6.3.1: Stash the donedata payload evaluated on a
    /// top-level `<final>` so the invoking parent can lift it onto
    /// `done.invoke.<id>._event.data`.
    ///
    /// Called from generated `execute_entry_actions` code on a child engine
    /// (1:1 port of the C++ AOT `stashDonedataAtFinal` / Kotlin
    /// `StateMachineEngine.stashDonedataAtFinal` contract).
    ///
    /// The slot is the policy's [`StatePolicy::DoneData`]: a machine whose
    /// document has no such `<donedata>` keeps none, and the generator writes
    /// no call to this method for it.
    pub fn stash_donedata_at_final(&mut self, data: SceString) {
        self.donedata_at_final.stash(data);
    }

    /// §scxml-5.5 + 6.3.1: Read the donedata payload stashed by a
    /// top-level `<final>` on this engine. Returns an empty string when the
    /// final had no `<donedata>`, matching C++ AOT / Kotlin semantics, and
    /// for a machine whose document has none, which keeps no slot.
    pub fn donedata_at_final(&self) -> &str {
        self.donedata_at_final.read()
    }

    /// §scxml-6.4: Get shared handle to external queue for child→parent event passing.
    ///
    /// Returns an `Arc<Mutex<Vec<(event_name, event_data)>>>` that child state machines
    /// can push events into via `#_parent` send targets. Parent drains this in `tick_children()`.
    ///
    /// SCE Protocol-Synthesis RFC §synth-5-J-2: gated to `!no_std` because `Arc`/`Mutex`/`Vec` are
    /// alloc-coupled and the `<invoke>` author surface that wires this handle into
    /// generated code is rejected at codegen time under `--no-std`.
    #[cfg(feature = "std")]
    pub fn get_external_queue_handle(&self) -> Arc<Mutex<Vec<(String, String)>>> {
        // Each call creates a new shared queue; the generated policy stores it.
        crate::helpers::invoke_processing::new_parent_event_queue()
    }

    /// The external event a delayed send to this session queues when its wait
    /// is over: `event` with the metadata the immediate send stamps, restored
    /// (its id `send_id`, and its sender, whose published location is the
    /// origin), the name it was sent under and its data. One body for
    /// `Engine::tick` and the tick of a compiled machine that takes its delayed
    /// events off an external queue (docs/adr/0168, stage 2, step 5).
    #[cfg(feature = "std")]
    pub(crate) fn delayed_arrival(
        event: EventId,
        event_data: &str,
        send_id: &str,
        sender: &str,
        name: SceString,
    ) -> EventWithMetadata<P::Event, P::Payload> {
        let mut meta = EventWithMetadata::new(P::event_of(event));
        meta.metadata = EventMetadata::sent_by_session(send_id, sender);
        meta.metadata.name = name;
        meta.set_event_data(event_data);
        meta
    }

    // ════════════════════════════════════════
    // Event submission (matches C++ raise / raiseExternal overloads)
    // ════════════════════════════════════════

    /// Keep `entry`, an entry of the event journal a `<send type="sce:journal">`
    /// of this macrostep made, after the ones made before it (docs/adr/0114,
    /// D1). The send raises the fact's event itself; this keeps only the entry,
    /// which has no position until the host's write appends it. The entry is
    /// recorded as said for the person the macrostep acts for (docs/adr/0116,
    /// D7: who did it is recorded by the platform, and a document neither
    /// writes it nor leaves it out).
    ///
    /// The entry comes with no person ([`crate::NoPrincipal`]), so no document can write one,
    /// and is kept with the policy's [`StatePolicy::Principal`]: a machine whose document
    /// reads no person keeps no field of one.
    #[cfg(feature = "std")]
    pub fn record_journal_entry(
        &mut self,
        entry: crate::journal::JournalEntry<crate::event::NoPrincipal>,
    ) {
        let said = entry.said_for(self.acting.clone());
        self.journal.push(said);
    }

    /// The entries of the event journal the machine's macrosteps made since the
    /// last take, in the order made, leaving none (docs/adr/0114, D1): what the
    /// host's write of the checkpoint that holds the machine's state now
    /// appends to the session's stream, so an entry exists exactly when the
    /// state that made it does. Empty for a machine that says no fact.
    /// Each names whom it was said for in the policy's [`StatePolicy::Principal`] type; a host
    /// that keeps it takes the record of it ([`crate::journal::JournalEntry::into_record`]).
    #[cfg(feature = "std")]
    pub fn take_journal(&mut self) -> Vec<crate::journal::JournalEntry<P::Principal>> {
        core::mem::take(&mut self.journal)
    }

    /// Name `stream` the observed stream the observations this machine's
    /// document says are entries of (docs/adr/0238, step 8): called by the host
    /// that runs it as the `inbound` of the stream, before its first run and
    /// after a restore. The document names none.
    #[cfg(feature = "std")]
    pub fn observe_into(&mut self, stream: &'static str) {
        self.observes = Some(stream);
    }

    /// Keep `entry`, the entry an observation of the machine's document made (a
    /// `<send type="sce:journal" sce:origin sce:version>`), of the version
    /// `version` of the thing `origin`, after what the machine observed before
    /// it (docs/adr/0238, step 8). It goes the way a pulled change goes: the
    /// host takes it with the state that said it ([`Self::take_observed`]). The
    /// machine is told nothing, since its state holds the change already.
    ///
    /// # Errors
    ///
    /// [`ObservationRefusal`](crate::journal::ObservationRefusal): the host
    /// named the machine no stream, or `origin` or `version` is empty or past
    /// its bound. Nothing is kept, and the send is the argument error.
    #[cfg(feature = "std")]
    pub fn record_observation(
        &mut self,
        origin: String,
        version: String,
        entry: crate::journal::JournalEntry<crate::event::NoPrincipal>,
    ) -> Result<(), crate::journal::ObservationRefusal> {
        let stream = self
            .observes
            .ok_or(crate::journal::ObservationRefusal::NoStream)?;
        crate::journal::names_an_observation(&origin, &version)?;
        self.observed.push(crate::seam_call::ObservedChange {
            stream,
            change: crate::seam_call::PulledChange {
                origin,
                version: version.into_bytes(),
                entry,
            },
        });
        Ok(())
    }

    /// Take in `page`, the page a call of an operation that pulls took, with
    /// its completion (docs/adr/0243, D2): each change kept until the host's
    /// write appends it, and the stream's cursor moved as the call's outcome
    /// says.
    #[cfg(feature = "std")]
    pub(crate) fn take_in_pulled(&mut self, page: crate::seam_call::PulledPage) {
        let crate::seam_call::PulledPage {
            stream,
            cursor,
            changes,
        } = page;
        self.observed.extend(
            changes
                .into_iter()
                .map(|change| crate::seam_call::ObservedChange { stream, change }),
        );
        if let Some(cursor) = cursor {
            self.cursors.insert(stream.to_string(), cursor);
        }
    }

    /// The changes the pulls of the machine's calls took in and the
    /// observations its document said since the last take, in the order taken
    /// and said, leaving none (docs/adr/0243, D2; docs/adr/0238, step 8): what the
    /// host's write of the checkpoint that holds the machine's state now
    /// appends to the observed streams, with the cursors
    /// ([`cursors`](Self::cursors)) in the same write, so a change is appended
    /// exactly when the state that took it in and the cursor past it are kept.
    #[cfg(feature = "std")]
    pub fn take_observed(&mut self) -> Vec<crate::seam_call::ObservedChange> {
        core::mem::take(&mut self.observed)
    }

    /// The cursor of each observed stream the machine's calls pull, by the
    /// stream's name (docs/adr/0243, D2): what the host keeps beside the saved
    /// state. A stream no page moved is absent.
    #[cfg(feature = "std")]
    pub fn cursors(&self) -> &std::collections::BTreeMap<String, Vec<u8>> {
        &self.cursors
    }

    /// Hold `cursors`, the cursors the host kept beside the saved state this
    /// machine was restored from, as the machine's own (docs/adr/0243, D2), in
    /// place of the ones it held.
    #[cfg(feature = "std")]
    pub fn restore_cursors(&mut self, cursors: std::collections::BTreeMap<String, Vec<u8>>) {
        self.cursors = cursors;
    }

    /// The cursor of the observed stream `stream` as a call that pulls reads
    /// it where it starts (docs/adr/0243, D2): a field of the call's request,
    /// each byte the character of its value, as a request carries a byte
    /// string (`crate::request_bytes_field`). Empty for a stream no page
    /// moved, so the first call reads the whole state.
    #[cfg(feature = "std")]
    pub fn pull_cursor_field(&self, stream: &str) -> String {
        self.cursors
            .get(stream)
            .map(|cursor| cursor.iter().map(|&byte| char::from(byte)).collect())
            .unwrap_or_default()
    }

    /// §scxml-C-1: Raise an internal event (high priority).
    ///
    /// Matches C++ `raise(EventWithMetadata)`.
    ///
    /// An `error.*` event raised while an error handler is running is refused
    /// once the chain reaches `MAX_ERROR_CASCADE_DEPTH` — see
    /// [`error_cascade_events`](Self::error_cascade_events) for why the engine
    /// is the one that has to stop it. Only the engine's own error events are
    /// refused: an author's `<raise>` inside an error handler is the document
    /// doing its job and rides the queue like any other.
    ///
    /// The internal queue's depth is what the generator proves the document
    /// raises for itself (docs/adr/0076), and a test build holds every call to
    /// it. An event a host delivers is not one of those: it belongs on the
    /// external queue, through [`raise_external_with_meta`](Self::raise_external_with_meta)
    /// or its siblings, and on a machine whose depth is proven a host's call
    /// here can overflow a bare-metal queue.
    pub fn raise(&mut self, event: EventWithMetadata<P::Event, P::Payload>) {
        // §scxml-3.12.2 names the error events this refuses; the clause itself
        // is silent on a handler that fails, which is why the ceiling is a
        // choice this engine documents rather than a rule it implements.
        if self.core.handling_error_event && P::TABLES.is_error_event(P::event_id(event.event)) {
            self.core.main_loop.error_cascade_depth =
                self.core.main_loop.error_cascade_depth.saturating_add(1);
            if self.core.main_loop.error_cascade_depth >= MAX_ERROR_CASCADE_DEPTH {
                self.core.error_cascade_events = self.core.error_cascade_events.saturating_add(1);
                self.core.last_error_cascade_event = Some(P::event_id(event.event));
                if self.core.error_cascade_events == 1 {
                    log_event!(ENGINE_ERROR_CASCADE, U32(MAX_ERROR_CASCADE_DEPTH));
                }
                return;
            }
        }
        // No drain of the inbox here, unlike `enqueue_external` (docs/adr/0084,
        // D2): the internal queue is the running macrostep's own, and arrival
        // order is a property of the external queue.
        Self::enqueue_internal(&mut self.internal_queue, event);
    }

    /// Put `event`, which the machine raises for itself, on `queue`, its
    /// internal queue: the one body behind [`raise`](Self::raise) and the
    /// raise of a machine printed as its own transition body
    /// (`CompiledRun::raise`, docs/adr/0168, stage 2), so both forms queue an
    /// internal event alike.
    pub(crate) fn enqueue_internal(
        queue: &mut P::InternalQueue,
        event: EventWithMetadata<P::Event, P::Payload>,
    ) {
        // docs/adr/0076: a proven depth is a claim about every run; a test build
        // checks it on each raise, where a std queue would grow past it silently.
        #[cfg(debug_assertions)]
        if let Some(bound) = P::INTERNAL_QUEUE_BOUND {
            assert!(
                queue.queued().count() < bound,
                "the internal queue would hold more events than the bound the generator proved \
                 for this document ({bound}): the analysis undercounts, or a host raised an \
                 event here that belongs on the external queue (docs/adr/0076)"
            );
        }
        Self::enqueue(queue, event, crate::event::NoPrincipal);
    }

    /// The machine ends `handle`, of the `kind`-th kind of handle its
    /// document declares, from its side: the call a generated
    /// `<sce:handle-end>` makes (docs/adr/0111, D3). The door's table of the
    /// kind lets go of it and of every handle taken in it, and posts nothing;
    /// the host's later release answers that the end had come. An index of an
    /// entry the machine no longer holds ends nothing, as does any index of an
    /// engine no door is attached to.
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    pub fn host_handle_end(&self, kind: usize, handle: sce_portable_bytes::SlotIndex) {
        if let Some(door) = self.host_handles {
            // A stale index is the machine's handle that already ended: there
            // is nothing left of it to end.
            let _ = door.machine_end(kind, handle);
        }
    }

    /// Raise `event` for the machine itself with metadata left as
    /// [`EventWithMetadata::new`] leaves it: the call a generated `<raise>`
    /// makes, and a `done.state` event with no data. [`raise_with`](Self::raise_with)
    /// with nothing to fill.
    pub fn raise_event(&mut self, event: P::Event) {
        self.raise_with(event, |_| {});
    }

    /// Raise `event` for the machine itself with the metadata `fill` writes
    /// into it (its data, say), the event built in this call's frame and put on
    /// the internal queue by [`raise`](Self::raise).
    ///
    /// An [`EventWithMetadata`] holds the policy's whole payload sum, and the
    /// sum of a machine with a collection at its bound is as large as that
    /// bound. Built by the generated content that raises it, each is a
    /// temporary of the content's frame, and a debug build gives every
    /// temporary a slot of its own, so content that raises many times held the
    /// sum of them (docs/adr/0175, D8). Out of line in a build with debug
    /// assertions, as [`crate::place::put`] is, so the caller's frame holds
    /// none; in an optimized build it inlines to the raise it makes.
    #[cfg_attr(debug_assertions, inline(never))]
    pub fn raise_with(
        &mut self,
        event: P::Event,
        fill: impl FnOnce(&mut EventWithMetadata<P::Event, P::Payload>),
    ) {
        let mut raised = EventWithMetadata::new(event);
        fill(&mut raised);
        self.raise(raised);
    }

    /// [`raise_with`](Self::raise_with) for an event this session sends to
    /// its own external queue: the event is built in this call's frame, with
    /// the metadata `fill` writes (the send's id, this session as its origin,
    /// its data), and queued by [`raise_external_with_meta`](Self::raise_external_with_meta).
    #[cfg_attr(debug_assertions, inline(never))]
    pub fn raise_external_with(
        &mut self,
        event: P::Event,
        fill: impl FnOnce(&mut EventWithMetadata<P::Event, P::Payload>),
    ) {
        let mut sent = EventWithMetadata::new(event);
        fill(&mut sent);
        self.raise_external_with_meta(sent);
    }

    /// Raise `event`, an `error.*` event the processor itself raises, with
    /// the `reason` and the `detail` [`EventWithMetadata::platform_error`]
    /// records: the one call generated content raises a platform error by. The
    /// event is built in this call's frame for the reason
    /// [`raise_with`](Self::raise_with) builds it in its own.
    #[cfg_attr(debug_assertions, inline(never))]
    pub fn raise_platform_error(
        &mut self,
        event: P::Event,
        reason: crate::ErrorReason,
        detail: &str,
    ) {
        self.raise(EventWithMetadata::platform_error(event, reason, detail));
    }

    /// [`raise_platform_error`](Self::raise_platform_error) for an error a
    /// `<send>` raises, which carries the id of the send that failed
    /// ([`EventWithMetadata::carry_send_id`]).
    #[cfg_attr(debug_assertions, inline(never))]
    pub fn raise_platform_error_for_send(
        &mut self,
        send_id: &str,
        event: P::Event,
        reason: crate::ErrorReason,
        detail: &str,
    ) {
        let mut raised = EventWithMetadata::platform_error(event, reason, detail);
        raised.carry_send_id(send_id);
        self.raise(raised);
    }

    /// §scxml-C-1 / 6.2: Raise an external event a host posts, with optional
    /// data and naming no party: no processor stamped it, so `_event.origin`
    /// and `_event.origintype` read empty (docs/adr/0090, section 3).
    ///
    /// Matches C++ `raiseExternal(Event, const string&)` with no origin.
    // The method that names an origin is std-only, so the sentence that links
    // to it is written only where the link resolves.
    #[cfg_attr(
        feature = "std",
        doc = "[`raise_external_from`](Self::raise_external_from) names one."
    )]
    pub fn raise_external(&mut self, event: P::Event, event_data: &str) {
        self.raise_external_arrived_as(event, event_data, "");
    }

    /// [`raise_external`](Self::raise_external), with the reply address the
    /// host names for the event in its own terms (docs/adr/0090, section 2):
    /// its processor's type and the address a `<send>` of that type reaches
    /// the party at. `None` names no party, and the engine never fills in the
    /// SCXML processor's type for a host.
    #[cfg(feature = "std")]
    pub fn raise_external_from(
        &mut self,
        event: P::Event,
        event_data: &str,
        origin: Option<crate::EventOrigin>,
    ) {
        let mut posted = EventWithMetadata::new(event);
        posted.metadata = EventMetadata::external("");
        posted.metadata.origin = origin;
        posted.set_event_data(event_data);
        self.enqueue_external(posted);
    }

    /// What `EventMetadata::name` is for an event that arrived as `name` and was
    /// delivered as `event` (§scxml-5.10): empty when `event` is the document's own
    /// name for it, so an event the document raises or sends carries no copy of a
    /// name its member already holds, and `name` when
    /// [`StatePolicy::resolve_event_by_name`] had to cut it back to a shorter one.
    fn arrival_name_of(event: P::Event, name: &str) -> &str {
        if P::get_event_name(event) == name {
            ""
        } else {
            name
        }
    }

    /// The event an event that arrives BY NAME is delivered as, with the name it
    /// arrived under carried beside it (§scxml-3.12.1 + §scxml-5.10).
    ///
    /// The one constructor for every door that turns a name from outside the
    /// machine into an event of it — a child's `<send target="#_parent">`, a
    /// completion `done.invoke.<id>`, a host's reply, an HTTP response — so none of
    /// them resolves a name its own way. `None` when no transition the document
    /// has could match the name: it is dropped. `metadata` is what the caller
    /// knows (`data`, `origin`, `invoke_id`); the arrival name is added to it.
    #[cfg(feature = "std")]
    pub(crate) fn arriving_event(
        name: &str,
        mut metadata: EventMetadata,
    ) -> Option<EventWithMetadata<P::Event, P::Payload>> {
        let event = P::resolve_event_by_name(name)?;
        metadata.name = crate::sce_string_from_str(Self::arrival_name_of(event, name));
        let mut arriving = EventWithMetadata::new(event);
        arriving.metadata = metadata;
        Some(arriving)
    }

    /// [`raise_external`](Self::raise_external) for an event that arrived under
    /// `arrival_name` (§scxml-5.10): empty when the member's own name is the name.
    fn raise_external_arrived_as(&mut self, event: P::Event, event_data: &str, arrival_name: &str) {
        self.enqueue_external(Self::external_arrived_as(event, event_data, arrival_name));
    }

    /// The external event [`raise_external_arrived_as`](Self::raise_external_arrived_as)
    /// queues: `event`, carrying `event_data`, arrived under `arrival_name`.
    /// The queue of a compiled machine whose document invokes takes its host's
    /// deliveries with it too (docs/adr/0168, stage 2, step 5).
    pub(crate) fn external_arrived_as(
        event: P::Event,
        event_data: &str,
        arrival_name: &str,
    ) -> EventWithMetadata<P::Event, P::Payload> {
        EventWithMetadata {
            event,
            payload: P::Payload::default(),
            // no_std elides the `_event` string metadata (no script reader).
            // The event names no party, so it carries no origin on any profile
            // (docs/adr/0090, section 3).
            metadata: {
                #[cfg(feature = "std")]
                {
                    EventMetadata {
                        name: crate::sce_string_from_str(arrival_name),
                        data: crate::sce_string_from_str(event_data),
                        event_type: EventType::External,
                        ..Default::default()
                    }
                }
                #[cfg(not(feature = "std"))]
                {
                    let _ = (event_data, arrival_name);
                    EventMetadata {
                        event_type: EventType::External,
                    }
                }
            },
            #[cfg(feature = "std")]
            target: SceString::new(),
        }
    }

    /// EventSchema native lowering: raise an external event carrying a
    /// typed payload.
    ///
    /// This is the single typed-inject seam: it pairs an event with its
    /// `Self::Payload` value so the name ↔ payload-type invariant is established
    /// in exactly one place (illegal pairings can't be constructed elsewhere).
    /// The payload rides with the event through the external queue, and the
    /// engine holds it while the event is `_event`, where `_event.data.<field>`
    /// guards read it natively through [`StatePolicy::EventData`] — no script
    /// engine, no string serialization, so the value path holds on no_std MCU.
    /// A consumer decodes its wire bytes into the payload struct and calls this;
    /// everything inside is SCE's.
    pub fn raise_external_typed(&mut self, event: P::Event, payload: P::Payload) {
        let meta = EventWithMetadata {
            event,
            payload,
            metadata: {
                #[cfg(feature = "std")]
                {
                    EventMetadata {
                        // A host posts it naming no party: no origin
                        // (docs/adr/0090, section 3).
                        event_type: EventType::External,
                        ..Default::default()
                    }
                }
                #[cfg(not(feature = "std"))]
                {
                    EventMetadata {
                        event_type: EventType::External,
                    }
                }
            },
            #[cfg(feature = "std")]
            target: SceString::new(),
        };
        self.enqueue_external(meta);
    }

    /// Raise a typed event that also carries its payload on the `_event.data`
    /// wire (EventSchema native lowering).
    ///
    /// The generated `raise_<event>` seam calls this so ONE act fills both
    /// carriers: the typed payload a native guard reads, and the wire the
    /// script engine binds `_event.data` from. Filling only the first left an
    /// `<assign expr="_event.data.x">` on the same event reading nothing.
    ///
    /// `data` is ignored under `no_std`, where [`EventMetadata`] carries no
    /// wire and nothing reads one — the generated seam passes the empty string
    /// [`crate::payload_wire`] answers with there.
    pub fn raise_external_typed_with_data(
        &mut self,
        event: P::Event,
        payload: P::Payload,
        data: &str,
    ) {
        #[cfg(not(feature = "std"))]
        let _ = data;
        let meta = EventWithMetadata {
            event,
            payload,
            metadata: {
                #[cfg(feature = "std")]
                {
                    EventMetadata {
                        event_type: EventType::External,
                        data: crate::sce_string_from_str(data),
                        ..Default::default()
                    }
                }
                #[cfg(not(feature = "std"))]
                {
                    EventMetadata {
                        event_type: EventType::External,
                    }
                }
            },
            #[cfg(feature = "std")]
            target: SceString::new(),
        };
        self.enqueue_external(meta);
    }

    /// §scxml-6.4.1: Raise an external event by name (for child autoforward).
    ///
    /// Matches C++ `raiseExternal(const string&, const string&)`. The name is
    /// delivered as the event [`StatePolicy::resolve_event_by_name`] answers —
    /// the document's own name for it, or the longest of the document's names
    /// that is a token prefix of it (§scxml-3.12.1). A name no transition could
    /// match is silently ignored (the child may simply not have that event
    /// declared).
    ///
    /// The event names no party, so `_event.origin` and `_event.origintype`
    /// read empty (docs/adr/0090, section 3).
    // As on `raise_external`: the linked method is std-only.
    #[cfg_attr(
        feature = "std",
        doc = "[`raise_external_by_name_from`](Self::raise_external_by_name_from) names one."
    )]
    pub fn raise_external_by_name(&mut self, event_name: &str, event_data: &str) {
        if let Some(event) = P::resolve_event_by_name(event_name) {
            self.raise_external_arrived_as(
                event,
                event_data,
                Self::arrival_name_of(event, event_name),
            );
        } else {
            log_event!(ENGINE_UNKNOWN_EXTERNAL_NAME, Str(event_name));
        }
    }

    /// [`raise_external_by_name`](Self::raise_external_by_name), with the reply
    /// address the host names for the event in its own terms (docs/adr/0090,
    /// section 2); `None` names no party.
    #[cfg(feature = "std")]
    pub fn raise_external_by_name_from(
        &mut self,
        event_name: &str,
        event_data: &str,
        origin: Option<crate::EventOrigin>,
    ) {
        let mut metadata = EventMetadata::external("");
        metadata.data = crate::sce_string_from_str(event_data);
        metadata.origin = origin;
        self.raise_external_by_name_with_meta(event_name, &metadata);
    }

    /// §scxml-6.4: Raise an autoforwarded external event, name-addressed but
    /// carrying the source event's `_event` fields.
    ///
    /// The autoforward path is the one place an event must leave the machine
    /// that owns its enum, so it crosses by name while the metadata travels
    /// with it — §6.4 mandates an exact copy. Unknown names degrade silently:
    /// a child is not required to declare every event its parent forwards.
    pub fn raise_external_by_name_with_meta(&mut self, event_name: &str, metadata: &EventMetadata) {
        // §scxml-5.10: the copy is exact, but what this machine is told the event
        // is called is a fact about THIS machine's names, which the door below
        // gives it; an event that crosses by name is said for nobody here.
        self.raise_external_by_name_for(
            event_name,
            metadata,
            <P::Principal as PrincipalSlot>::NOBODY,
        );
    }

    /// [`raise_external_by_name_with_meta`](Self::raise_external_by_name_with_meta), for an
    /// event said for `person` (docs/adr/0116, D3): the door an edge that took an event in
    /// tells its machine whom an instance acted for, the person of the delegation its server
    /// holds and no field of an envelope (invariant 12 of SCE_MESH.md section 10.9). The person
    /// is no field of `_event`: it rides beside the event on the external queue and is the
    /// run's when the event is taken, and a document that declares `sce:principal` reads it as
    /// `_x.principal`. A machine whose document reads no person is handed its slot of no size
    /// (`PrincipalSlot::told` gives it).
    pub fn raise_external_by_name_for(
        &mut self,
        event_name: &str,
        metadata: &EventMetadata,
        person: P::Principal,
    ) {
        let Some(event) = P::resolve_event_by_name(event_name) else {
            log_event!(ENGINE_UNKNOWN_EXTERNAL_NAME_WITH_META, Str(event_name));
            return;
        };
        // The copy is exact, but what this machine is told the event is called is
        // a fact about THIS machine's names — the source's arrival name was
        // matched against the source's, and says nothing here.
        #[cfg(feature = "std")]
        let metadata = EventMetadata {
            name: crate::sce_string_from_str(Self::arrival_name_of(event, event_name)),
            ..metadata.clone()
        };
        #[cfg(not(feature = "std"))]
        let metadata = metadata.clone();
        // `target` stays default: the copy is delivered to this machine, never
        // re-routed to the original event's target.
        log_event!(ENGINE_EXTERNAL_WITH_META);
        self.enqueue_external_for(
            EventWithMetadata {
                event,
                payload: P::Payload::default(),
                metadata,
                #[cfg(feature = "std")]
                target: SceString::new(),
            },
            person,
        );
    }

    /// §scxml-6.4.1: Raise an external event with full metadata (for child-to-parent).
    ///
    /// Matches C++ `raiseExternal(const EventWithMetadata&)`. Preserves `invokeid`
    /// for parent finalize handlers.
    pub fn raise_external_with_meta(&mut self, event: EventWithMetadata<P::Event, P::Payload>) {
        log_event!(ENGINE_EXTERNAL_WITH_META);

        self.enqueue_external(event);
    }

    // ════════════════════════════════════════
    // Scheduler passthrough
    // ════════════════════════════════════════

    /// Schedule an event for delayed delivery. Returns the send ID.
    ///
    /// Resolves the current clock via `sched_now_plus`
    /// — the turn's reading plus the delay's microseconds under both
    /// profiles — and
    /// forwards to the clock-source-agnostic
    /// [`PullScheduler::schedule_event_at`].
    pub fn schedule_event(
        &mut self,
        event: P::Event,
        delay: Duration,
        send_id: &str,
        event_data: &str,
        sender: &str,
    ) -> SceString {
        let ready_at = self.sched_now_plus(delay);
        self.scheduler
            .schedule_event_at(P::event_id(event), ready_at, send_id, event_data, sender)
    }

    /// [`schedule_event`](Self::schedule_event) under the id the caller names,
    /// which it does not get back — what a generated `<send>` calls, since its id
    /// is known where it is written
    /// ([`PullScheduler::schedule_event_as`]).
    pub fn schedule_event_as(
        &mut self,
        event: P::Event,
        delay: Duration,
        send_id: &str,
        event_data: &str,
        sender: &str,
    ) {
        let ready_at = self.sched_now_plus(delay);
        self.scheduler.schedule_event_as(
            P::event_id(event),
            ready_at,
            send_id,
            event_data,
            sender,
            "",
        );
    }

    /// [`schedule_event_as`](Self::schedule_event_as) for a
    /// `<send target="#_internal">` with a delay, what a generated `<send>` to
    /// `#_internal` calls on both profiles: the entry waits under the id the
    /// caller names, so a `<cancel>` reaches it, and when it comes due its event
    /// joins this machine's internal queue, at a tick, which then runs the main
    /// event loop: a delay postpones a send and does not change where it goes
    /// ([`PullScheduler::schedule_internal_as`]).
    pub fn schedule_internal_as(
        &mut self,
        event: P::Event,
        delay: Duration,
        send_id: &str,
        event_data: &str,
        sender: &str,
    ) {
        let ready_at = self.sched_now_plus(delay);
        self.scheduler.schedule_internal_as(
            P::event_id(event),
            ready_at,
            send_id,
            event_data,
            sender,
            "",
        );
    }

    /// §scxml-6.2: schedule a delayed send whose target is not this session's
    /// own external queue. Returns the send ID.
    ///
    /// A delay postpones a send; it does not change where the send goes. The
    /// generated send site resolves the target when the send is made and hands
    /// it over here, so the delivery at the end of the delay reaches it — in
    /// the same queue as every other delayed send, which is what lets one
    /// `<cancel sendid>` (§scxml-6.3) reach it. `event` is this machine's own
    /// spelling, needed for the internal queue and None otherwise; a child or a
    /// parent resolves the route's event name.
    #[cfg(feature = "std")]
    pub fn schedule_routed_event(
        &mut self,
        event: Option<P::Event>,
        delay: Duration,
        send_id: &str,
        event_data: &str,
        sender: &str,
        route: ScheduledRoute,
    ) -> SceString {
        let ready_at = self.sched_now_plus(delay);
        self.scheduler.schedule_routed_at(
            event.map(P::event_id),
            ready_at,
            send_id,
            event_data,
            sender,
            route,
        )
    }

    /// §scxml-6.2 + §scxml-3.12.1 + §scxml-5.10: a `<send eventexpr>` this
    /// session addresses to its own EXTERNAL queue, now or after `delay`.
    ///
    /// The name is computed at run time, so the document cannot have written it:
    /// it is delivered as the event [`StatePolicy::resolve_event_by_name`] gives
    /// it — the document's own event of that name, the longest token prefix of it
    /// the document writes, or its wildcard — and a name no descriptor of the
    /// document could match is dropped, as one that arrives from outside is.
    /// `_event.name` is the whole name whenever the member is not called that, a
    /// delayed send's included.
    #[cfg(feature = "std")]
    pub fn send_named_external(
        &mut self,
        name: &str,
        delay: Option<Duration>,
        send_id: &str,
        event_data: &str,
        sender: &str,
    ) {
        let Some(event) = P::resolve_event_by_name(name) else {
            return;
        };
        let arrival = Self::arrival_name_of(event, name);
        match delay {
            Some(delay) => {
                let ready_at = self.sched_now_plus(delay);
                self.scheduler.schedule_event_named_at(
                    P::event_id(event),
                    ready_at,
                    send_id,
                    event_data,
                    sender,
                    arrival,
                );
            }
            None => {
                let mut meta = EventWithMetadata::new(event);
                meta.metadata = EventMetadata::sent_by_session(send_id, sender);
                meta.metadata.name = crate::sce_string_from_str(arrival);
                meta.set_event_data(event_data);
                self.raise_external_with_meta(meta);
            }
        }
    }

    /// The internal-queue twin of [`send_named_external`](Self::send_named_external):
    /// a `<send target="#_internal" eventexpr>`, now or after `delay`. A delay
    /// postpones it and does not change the queue (§scxml-6.2).
    #[cfg(feature = "std")]
    pub fn send_named_internal(
        &mut self,
        name: &str,
        delay: Option<Duration>,
        send_id: &str,
        event_data: &str,
        sender: &str,
    ) {
        let Some(event) = P::resolve_event_by_name(name) else {
            return;
        };
        let arrival = Self::arrival_name_of(event, name);
        match delay {
            Some(delay) => {
                let ready_at = self.sched_now_plus(delay);
                self.scheduler.schedule_routed_named_at(
                    Some(P::event_id(event)),
                    ready_at,
                    send_id,
                    event_data,
                    sender,
                    ScheduledRoute::InternalQueue,
                    arrival,
                );
            }
            None => {
                let mut meta = EventWithMetadata::new(event);
                meta.metadata.name = crate::sce_string_from_str(arrival);
                meta.set_event_data(event_data);
                self.raise(meta);
            }
        }
    }

    /// §scxml-6.2.4 + §scxml-6.2.5: arm a `<send delay>` addressed to a
    /// host-served processor, to be performed when the delay elapses.
    ///
    /// The delayed twin of [`perform_host_send`](Self::perform_host_send),
    /// called from the generated send site in its place when the document wrote
    /// a `delay`. §scxml-6.2.4 makes the wait a property of the send and not of
    /// the processor, so the two differ in when the act happens and in nothing
    /// else — including the report owed when nobody performs it, which
    /// [`tick`](Engine::tick) makes at the deadline.
    ///
    /// The act goes in the same queue as [`schedule_event`](Self::schedule_event),
    /// so [`cancel_event`](Self::cancel_event) drops it (§scxml-6.3) and
    /// [`time_until_next_scheduled_ms`](Engine::time_until_next_scheduled_ms)
    /// counts it. Returns the id used, generated when `send_id` is empty.
    #[cfg(feature = "std")]
    pub fn schedule_host_send(
        &mut self,
        request: crate::host_processor::HostSendRequest,
        delay: Duration,
        send_id: &str,
    ) -> SceString {
        let ready_at = self.sched_now_plus(delay);
        self.scheduler
            .schedule_host_send_at(request, ready_at, send_id)
    }

    /// Perform a host-served send whose delay has now elapsed, and report it if
    /// nobody did.
    ///
    /// The immediate path raises §scxml-6.2's `error.execution` at the send
    /// site, which knows the document's event enum by name. A deferred one
    /// cannot: that site returned when the send was armed, so the engine owes
    /// the report — and it can make it, because
    /// [`get_event_from_name`](StatePolicy::get_event_from_name) is the same
    /// lookup [`perform_host_send`](Self::perform_host_send) already uses to
    /// turn a handler's replies into events. A document that declares no
    /// `error.execution` transition resolves nothing and nothing is raised,
    /// which is what the generated site's own `{% if %}` guard does.
    ///
    /// Without this, a wiring mistake on a delayed send is perfect silence: the
    /// act never happens, nothing says so, and the document waits for a reply
    /// that has nobody left to come from.
    #[cfg(feature = "std")]
    fn perform_deferred_host_send(&mut self, request: crate::host_processor::HostSendRequest) {
        // §scxml-C-2 + §scxml-6.2.4: a delayed BasicHTTP send waits in this
        // queue as a host-served one does, and its deadline performs the POST
        // the immediate send would have made — through the same callback, so
        // the reply it draws comes back as it does from an immediate one.
        if request.processor_type
            == crate::helpers::scxml_constants::BASIC_HTTP_EVENT_PROCESSOR_TYPE
        {
            self.perform_http_send(
                request.target,
                request.event_name,
                request.content,
                request.params,
                request.send_id,
            );
            return;
        }
        let processor_type = request.processor_type.clone();
        let send_id = request.send_id.clone();
        let served = self.perform_host_send(request);
        if served.is_none() && !self.has_event_processor(&processor_type) {
            if let Some(evt) = P::get_event_from_name("error.execution") {
                let mut err = EventWithMetadata::platform_error(
                    evt,
                    crate::ErrorReason::ProcessorUnregistered,
                    // The same sentence the immediate site emits. One wording
                    // for one fact: a consumer matching on the message must not
                    // have to know whether the send it wrote carried a delay.
                    &format!(
                        "<send type='{processor_type}'> names a processor the host declared but never registered"
                    ),
                );
                // §scxml-6.2.4 + §scxml-5.10 (test 332): the error event MUST carry the
                // sendid. A deferred send always has one — the scheduler needed
                // it to be cancellable — so unlike the immediate site this is
                // not conditional on the document having a script engine.
                err.metadata.send_id = crate::sce_string_from_str(&send_id);
                self.raise(err);
            }
        }
    }

    /// Cancel a previously scheduled event by send ID.
    pub fn cancel_event(&mut self, send_id: &str) -> bool {
        self.scheduler.cancel_event(send_id)
    }

    /// Whether the scheduler has events ready to fire.
    pub fn has_ready_events(&self) -> bool {
        self.scheduler.has_ready_events_at(self.sched_now())
    }

    /// The instant, on this machine's [`clock`](Self::clock), the earliest
    /// delayed send waiting in its queue comes due, whether or not it is due
    /// yet; `None` when nothing waits.
    ///
    /// The absolute twin of
    /// [`time_until_next_scheduled_ms`](Engine::time_until_next_scheduled_ms),
    /// for a host that keeps the next deadline of each of its machines in one
    /// word and so stores an instant rather than a wait (docs/adr/0172, D5). It
    /// answers from this machine's own queue: a child session's deadline is in
    /// the relative answer and not here.
    pub fn next_ready_at(&self) -> Option<SchedTimePoint> {
        self.scheduler.next_ready_at()
    }

    // ════════════════════════════════════════
    // Clock (§scxml-6.2.2)
    // ════════════════════════════════════════

    /// Where this engine reads "now" from — see [`SceClock`].
    pub fn clock(&self) -> SceClock {
        self.core.clock
    }

    /// Install the [`SceClock`] this engine measures its `<send delay>`
    /// deadlines against.
    ///
    /// Must be called before [`initialize`](Engine::initialize): the entry
    /// configuration's `<onentry>` can arm delayed sends, and swapping the
    /// clock under deadlines already computed from another one would leave the
    /// queue holding two incomparable time bases. That is a programming error
    /// rather than a recoverable condition, so it panics — the same fail-loud
    /// convention [`NoOpHal`](crate::NoOpHal) uses for a HAL that was never
    /// wired.
    ///
    /// # Panics
    ///
    /// If the engine has already been initialized.
    pub fn set_clock(&mut self, clock: SceClock) {
        assert!(
            !self.core.main_loop.is_running,
            "Engine::set_clock must be called before initialize(): this engine has \
             already armed its entry configuration against the previous clock, and \
             deadlines from two clocks do not compare"
        );
        self.core.clock = clock;
    }

    /// §scxml-6.4: move an invoked session's host-owned clock to its parent's
    /// reading. The parent calls it on every child as it opens a turn (see
    /// [`StatePolicy::follow_clock_in_children`]), so whatever the turn
    /// delivers or ticks in a child is measured from the parent's instant.
    ///
    /// A child is given its parent's [`SceClock`] when it is started, and for
    /// [`SceClock::Hal`] and [`SceClock::SourceUs`] that is the parent's time for
    /// good — both read the same source. [`SceClock::Manual`] is a value: the
    /// child got the reading of the moment it started, and the host advances
    /// the engine it holds, never the ones that engine invoked. So a child's
    /// `<send delay>` on a host-owned clock never came due. Measured
    /// 2026-09-29: the delayed-send fixture's child reply stayed parked when
    /// its parent was driven through [`advance_time_ms`](Engine::advance_time_ms).
    ///
    /// Only ever forward: a parent's reading is never behind its child's, and
    /// a clock is required to be non-decreasing.
    pub fn follow_clock(&mut self, parent: SceClock) {
        if let (SceClock::Manual(own), SceClock::Manual(theirs)) = (self.core.clock, parent) {
            self.core.clock = SceClock::Manual(own.max(theirs));
        }
    }

    /// This engine's current reading of [`clock`](Self::clock), in
    /// microseconds since that clock's origin.
    ///
    /// The absolute counterpart of
    /// [`time_until_next_scheduled_us`](Engine::time_until_next_scheduled_us)'s
    /// relative answer. A host owning time through [`SceClock::Manual`] uses it
    /// to say where in the run it is; a host on the wall clock uses it to
    /// correlate an engine's deadlines with its own log.
    ///
    /// Inside a turn this is the turn's latched instant, which is what the
    /// engine itself is judging against; between turns it is a live reading.
    /// A clock that went backwards between two readings would un-due an entry
    /// the scheduler had already judged ready, so an [`SceClock::SourceUs`] must
    /// be non-decreasing.
    pub fn now_us(&self) -> u64 {
        self.sched_now()
    }

    /// [`now_us`](Self::now_us) in whole milliseconds: the millisecond the
    /// reading falls in, as a clock face shows it. The instant a document
    /// reads as `_x.now_ms` is this reading of the turn (docs/adr/0172).
    pub fn now_ms(&self) -> u64 {
        self.sched_now() / 1_000
    }

    // ════════════════════════════════════════
    // Callbacks
    // ════════════════════════════════════════

    /// §scxml-6.4: Register a callback invoked when the engine reaches a final state.
    ///
    /// SCE Protocol-Synthesis RFC §synth-5-J-2: gated to `!no_std` because `Box<dyn FnMut>` is
    /// alloc-coupled (mirrors `helpers::entry_exit::execute_*_blocks` gate from
    /// B-γ2d-2). Embedded consumers poll [`is_in_final_state`](Self::is_in_final_state)
    /// instead.
    #[cfg(feature = "std")]
    pub fn set_completion_callback<F: FnMut() + Send + 'static>(&mut self, callback: F) {
        self.completion_callback = Some(Box::new(callback));
    }

    /// Tell `observer` each transition this engine takes from now on, by the
    /// row of its emitted transition table: its source state and its position
    /// among that state's own transitions in document order (docs/adr/0089).
    ///
    /// The observer is told after the selection and before the microstep's
    /// first exit, each transition of the optimal enabled set once and in
    /// selection order, so a run's set of pairs is the set of rows it took. It
    /// reads and is asked nothing: a machine with one set takes the same
    /// transitions as one without. It runs on the thread that drives the
    /// engine, inside the macrostep; being `'static`, it cannot hold the engine
    /// it observes, and a panic in it unwinds out of the call that drove the
    /// engine. Set it before [`initialize`](Engine::initialize) to be told the
    /// transitions the first macrostep takes.
    ///
    /// The bare-metal profile takes a `fn` pointer of the same signature, which
    /// this form accepts too.
    #[cfg(all(feature = "transition-observer", feature = "std"))]
    pub fn set_transition_observer<F>(&mut self, observer: F)
    where
        F: FnMut(crate::transition_observer::TransitionTaken<P::State>) + Send + 'static,
    {
        self.transition_observer = Some(Box::new(observer));
    }

    /// Tell `observer` each transition this engine takes from now on, by the
    /// row of its emitted transition table: its source state and its position
    /// among that state's own transitions in document order (docs/adr/0089).
    ///
    /// The observer is told after the selection and before the microstep's
    /// first exit, each transition of the optimal enabled set once and in
    /// selection order. The bare-metal profile has no allocator to box a
    /// closure in, so it is a `fn` pointer; what it keeps across calls it keeps
    /// in storage of its own. Set it before [`initialize`](Engine::initialize) to
    /// be told the transitions the first macrostep takes.
    #[cfg(all(feature = "transition-observer", not(feature = "std")))]
    pub fn set_transition_observer(
        &mut self,
        observer: fn(crate::transition_observer::TransitionTaken<P::State>),
    ) {
        self.transition_observer = Some(observer);
    }

    /// Stop telling an observer anything; the engine is then as it was before
    /// one was set (docs/adr/0089).
    #[cfg(feature = "transition-observer")]
    pub fn clear_transition_observer(&mut self) {
        self.transition_observer = None;
    }

    /// Tell `port` each step this engine takes from now on, as the run trace
    /// format says it (docs/adr/0115, D4 and D8): the start, each microstep on
    /// eventless transitions, each event taken off the internal or the
    /// external queue with the microstep it selects, and the exit of the
    /// interpreter, each with the transitions it took by their rows, the states
    /// it exited and entered in the order it exited and entered them, and the
    /// configuration it left ([`TraceStep`](crate::trace_port::TraceStep)).
    ///
    /// Each step is told once it is over. The port reads and is asked nothing:
    /// a machine with one set takes the steps one without takes. It runs on the
    /// thread that drives the engine, inside the macrostep; being `'static`, it
    /// cannot hold the engine it is told of. Set it before
    /// [`initialize`](Engine::initialize) to be told the start. A test sets
    /// one; [`RunTrace`](crate::trace_port::RunTrace) keeps what it is told and
    /// writes the file `sce-codegen formal traces` judges.
    #[cfg(feature = "trace-port")]
    pub fn set_trace_port<F>(&mut self, port: F)
    where
        F: FnMut(&crate::trace_port::TraceStep) + Send + 'static,
    {
        self.trace.set(Box::new(port));
    }

    /// Tell no trace port anything; the engine is then as it was before one
    /// was set (docs/adr/0115, D4).
    #[cfg(feature = "trace-port")]
    pub fn clear_trace_port(&mut self) {
        self.trace.clear();
    }

    /// Tell `port` each item that enters this machine's external queue from
    /// now on, once it has entered, and where it came from
    /// ([`Entered`](crate::inbox_port::Entered)): an input the machine's inbox
    /// held, put there by a drain, or an event of the machine's own (docs/adr/0147,
    /// D3). The C11 lane's port is a machine's `_external_enqueue`.
    ///
    /// The port reads and is asked nothing: a machine with one set takes the
    /// steps one without takes. It runs on the thread that drives the engine,
    /// inside the call that put the item there. A host that posts to the
    /// machine and drives it learns from it which of its posts a step took in,
    /// as the simulation host of docs/adr/0178 does.
    #[cfg(feature = "inbox-port")]
    pub fn set_inbox_port<F>(&mut self, port: F)
    where
        F: FnMut(crate::inbox_port::Entered) + Send + 'static,
    {
        self.inbox_port.set(Box::new(port));
    }

    /// Tell no inbox port anything; the engine is then as it was before one
    /// was set (docs/adr/0147, D3).
    #[cfg(feature = "inbox-port")]
    pub fn clear_inbox_port(&mut self) {
        self.inbox_port.clear();
    }

    /// §scxml-C-2: Register an HTTP send dispatcher callback.
    ///
    /// The callback receives an [`HttpSendRequest`] and answers what became of
    /// it ([`HttpSendOutcome`]): `Ok(Some(response))`
    /// is a delivery the receiver answered with an event, which the engine
    /// injects into the external queue — enabling real HTTP round-trips against
    /// the shared W3C test server (`standalone_http_server.js`); `Ok(None)` is a
    /// delivery answered with no event; `Err(`[`HttpSendFailure`](crate::HttpSendFailure)`)`
    /// says the request was not delivered, and the engine reports the send as
    /// one it was unable to dispatch ([`perform_http_send`](Self::perform_http_send)).
    ///
    /// Present with the `http-send` feature, which is the BasicHTTP processor
    /// (docs/adr/0053); a build without it has no processor to hand a
    /// transport to. The bare-metal profile never has it, and the
    /// codegen-time validator rejects `BasicHTTPEventProcessor` `<send>` under
    /// `--no-std` via `codegen/no-std-http-not-supported`.
    #[cfg(feature = "http-send")]
    pub fn set_http_send_callback<F>(&mut self, callback: F)
    where
        F: FnMut(HttpSendRequest) -> HttpSendOutcome + Send + 'static,
    {
        self.on_http_send = Some(Box::new(callback));
    }

    /// §scxml-C-2: Dispatch a BasicHTTP send through the registered callback.
    ///
    /// The callback is the sole dispatch mechanism. If it returns
    /// `Ok(Some(HttpSendResponse))`, the engine injects the response event into
    /// the external queue. The engine has no knowledge of HTTP transport —
    /// callers supply the implementation via `set_http_send_callback`.
    ///
    /// §scxml-6.2.4: a send the processor is unable to dispatch puts
    /// `error.communication`, carrying the send id, on the internal queue. That
    /// is a callback that answers `Err`, saying the request was not delivered,
    /// and a machine given no callback at all, which has no way to dispatch it:
    /// neither is dropped unsaid.
    ///
    /// Present in every `std` build, because a generated machine names it
    /// whatever features its build has; the processor itself is the
    /// `http-send` feature (docs/adr/0053). Without that feature the build has
    /// no BasicHTTP processor, and the send is refused as §scxml-6.2 refuses a
    /// type the platform does not support: `error.execution`, carrying the
    /// send id, goes on the internal queue when the document declares that
    /// event, and nothing is posted. A generated send site asks
    /// [`is_supported_send_type`](crate::helpers::send::is_supported_send_type)
    /// first and refuses before it reads the send's payload, so what reaches
    /// this refusal is a host's own call, or a delayed send a saved state
    /// carried from a build that had the processor.
    #[cfg(feature = "std")]
    pub fn perform_http_send(
        &mut self,
        target: String,
        event_name: String,
        content: String,
        params: std::collections::HashMap<String, Vec<String>>,
        send_id: String,
    ) {
        #[cfg(not(feature = "http-send"))]
        {
            let _ = (target, event_name, content, params);
            self.refuse_unserved_http_send(&send_id);
        }
        #[cfg(feature = "http-send")]
        self.post_through_http_callback(HttpSendRequest {
            target,
            event_name,
            content,
            params,
            send_id,
        });
    }

    /// The BasicHTTP processor: hand the request to the host's transport, and
    /// queue the event its answer names (§scxml-C-2).
    #[cfg(feature = "http-send")]
    fn post_through_http_callback(&mut self, request: HttpSendRequest) {
        let Some(cb) = self.on_http_send.as_mut() else {
            self.raise_undelivered_http_send(
                &request.send_id,
                "no BasicHTTP transport is registered (set_http_send_callback)",
            );
            return;
        };
        let send_id = request.send_id.clone();
        let target = request.target.clone();
        match cb(request) {
            Ok(Some(resp)) => {
                // The BasicHTTP processor's rules give a response no reply
                // address beyond its data, so it carries no origin
                // (docs/adr/0090, section 2).
                let mut metadata = EventMetadata::external("");
                metadata.data = resp.event_data;
                if let Some(meta) = Self::arriving_event(&resp.event_name, metadata) {
                    self.enqueue_external(meta);
                }
            }
            Ok(None) => {}
            Err(failure) => {
                let message = format!(
                    "the BasicHTTP request to {target} was not delivered: {}",
                    failure.reason
                );
                self.raise_undelivered_http_send(&send_id, &message);
            }
        }
    }

    /// §scxml-6.2.4: report a BasicHTTP send this processor was unable to
    /// dispatch: `error.communication` carrying the send id, on the internal
    /// queue. A document that declares no `error.communication` resolves
    /// nothing, and nothing is raised.
    #[cfg(feature = "http-send")]
    fn raise_undelivered_http_send(&mut self, send_id: &str, reason: &str) {
        if let Some(communication_error) = P::get_event_from_name("error.communication") {
            let mut err = EventWithMetadata::platform_error(
                communication_error,
                crate::ErrorReason::TargetUnreachable,
                reason,
            );
            err.metadata.send_id = crate::sce_string_from_str(send_id);
            self.raise(err);
        }
    }

    /// §scxml-6.2: a BasicHTTP send in a build with no BasicHTTP processor
    /// (no `http-send` feature) names a type the platform does not support:
    /// `error.execution` carrying the send id, with the words the generated
    /// site uses for a type it does not support, and nothing posted. A
    /// document that declares no `error.execution` transition resolves
    /// nothing and nothing is raised, as at the generated site.
    #[cfg(all(feature = "std", not(feature = "http-send")))]
    fn refuse_unserved_http_send(&mut self, send_id: &str) {
        let processor = crate::helpers::scxml_constants::BASIC_HTTP_EVENT_PROCESSOR_TYPE;
        let message =
            format!("<send type='{processor}'> names a processor this platform does not support");
        log_event!(ENGINE_HTTP_SEND_UNSUPPORTED, Str(processor));
        if let Some(evt) = P::get_event_from_name("error.execution") {
            let mut err = EventWithMetadata::platform_error(
                evt,
                crate::ErrorReason::SendTypeUnsupported,
                &message,
            );
            err.metadata.send_id = crate::sce_string_from_str(send_id);
            self.raise(err);
        }
    }

    /// §scxml-C-2 + §scxml-6.2.4: dispatch a BasicHTTP send once its delay has
    /// elapsed.
    ///
    /// A delay is a property of the send and not of the processor it named, so a
    /// delayed BasicHTTP send waits in the queue every delayed send does: one
    /// deadline order, one `<cancel sendid>` path (§scxml-6.3), one answer from
    /// [`time_until_next_scheduled_ms`](Engine::time_until_next_scheduled_ms). Its
    /// entry is the host-served shape carrying the BasicHTTP type, and the
    /// deadline performs the POST through
    /// [`perform_http_send`](Self::perform_http_send).
    ///
    /// A non-positive delay is performed at once: `delay="0s"` is not a
    /// deferral, and the document must not need a tick to see it.
    ///
    /// A build with no BasicHTTP processor (no `http-send` feature) refuses the
    /// send now, as [`perform_http_send`](Self::perform_http_send) does, rather
    /// than arm a deadline nothing could perform: §scxml-6.2 refuses the type
    /// when the send runs, delayed or not. Present in every `std` build, like
    /// [`perform_http_send`](Self::perform_http_send).
    #[cfg(feature = "std")]
    pub fn schedule_http_send(
        &mut self,
        target: String,
        event_name: String,
        content: String,
        params: std::collections::HashMap<String, Vec<String>>,
        delay: Duration,
        send_id: String,
    ) {
        if delay.is_zero()
            || !crate::helpers::send::is_supported_send_type(
                crate::helpers::scxml_constants::BASIC_HTTP_EVENT_PROCESSOR_TYPE,
            )
        {
            self.perform_http_send(target, event_name, content, params, send_id);
            return;
        }
        let request = crate::host_processor::HostSendRequest {
            processor_type: crate::helpers::scxml_constants::BASIC_HTTP_EVENT_PROCESSOR_TYPE
                .to_string(),
            event_name,
            target,
            content,
            params,
            send_id: send_id.clone(),
            ..Default::default()
        };
        self.schedule_host_send(request, delay, &send_id);
    }

    /// §scxml-6.2.5: register `handler` as the Event I/O Processor for
    /// `processor_type`, so `<send type="processor_type">` reaches the
    /// host instead of raising `error.execution`.
    ///
    /// The build must also have been told about the type
    /// (`sce-codegen --host-processor <type>`, or
    /// `host_processor_types` on the `build.rs` facade): codegen decides
    /// at compile time whether a site is a dispatch or a refusal, and a
    /// registration alone cannot change emitted code. Registering a type
    /// the build did not declare is inert — which is why the build
    /// reports the declaration on its manifest, so the mismatch is
    /// visible rather than silent.
    ///
    /// Replaces any handler already registered for the type; see
    /// `HostProcessorRegistry::register` for why replacing beats
    /// refusing.
    ///
    /// # Panics
    ///
    /// When `processor_type` is under
    /// [`crate::host_processor::RESERVED_TYPE_PREFIX`]: those types are SCE's
    /// own, and a handler registered under one would replace SCE's processor
    /// with nothing saying so. The Mesh router has its own door,
    /// [`EngineState::register_mesh_router`]. A panic rather than a `Result`
    /// because this is wiring the host writes once, like a route table, and a
    /// refusal a caller could ignore would bring back the silent replacement
    /// it exists to prevent.
    #[cfg(feature = "std")]
    pub fn register_event_processor<F>(&mut self, processor_type: &str, handler: F)
    where
        F: FnMut(
                crate::host_processor::HostSendRequest,
            ) -> Vec<crate::host_processor::HostSendResponse>
            + Send
            + 'static,
    {
        crate::host_processor::refuse_reserved_type("register_event_processor", processor_type);
        self.host_processors
            .register(processor_type, Box::new(handler));
    }

    /// Register `router` as the Event I/O Processor Mesh sends reach — the
    /// build lowers a `<send target="#peer">` to
    /// `<send type="sce:mesh">` and reports `needs_mesh_router` on its
    /// manifest when the machine has one.
    ///
    /// The one way to serve [`crate::host_processor::MESH_PROCESSOR_TYPE`]:
    /// [`EngineState::register_event_processor`] refuses the reserved prefix, so a
    /// router is only ever installed by a call that names itself one.
    /// Unregistered, a Mesh send raises `error.execution` as any host
    /// processor without a handler does; a registered router that cannot
    /// reach the peer raises `error.communication` itself.
    #[cfg(feature = "std")]
    pub fn register_mesh_router<F>(&mut self, router: F)
    where
        F: FnMut(
                crate::host_processor::HostSendRequest,
            ) -> Vec<crate::host_processor::HostSendResponse>
            + Send
            + 'static,
    {
        self.host_processors
            .register(crate::host_processor::MESH_PROCESSOR_TYPE, Box::new(router));
    }

    /// Register `revoke` as the Event I/O Processor a `<send
    /// type="sce:revocation">` reaches (docs/adr/0238, step 8): it is handed the
    /// person each says stands no more, in the macrostep that says it, and keeps
    /// them until the write of the checkpoint that holds that macrostep, which
    /// ends every incarnation that acts for them.
    ///
    /// The one way to serve
    /// [`crate::host_processor::REVOCATION_PROCESSOR_TYPE`], for the reason
    /// [`EngineState::register_mesh_router`] is the one way to serve its type. A
    /// host whose write does not end them registers none: the send is
    /// `error.execution` then, as one to any processor nobody registered is, and
    /// the document is not left believing that a person was turned out. A request
    /// that names no person, which the build writes none of, is answered
    /// `error.communication`.
    #[cfg(feature = "std")]
    pub fn register_revocation_processor<F>(&mut self, mut revoke: F)
    where
        F: FnMut(crate::host_processor::RevokedPerson) + Send + 'static,
    {
        let processor = move |request: crate::host_processor::HostSendRequest| {
            let Some(person) = crate::host_processor::RevokedPerson::named_by(&request) else {
                return vec![crate::host_processor::HostSendResponse {
                    event_name: "error.communication".to_string(),
                    ..crate::host_processor::HostSendResponse::default()
                }];
            };
            revoke(person);
            Vec::new()
        };
        self.host_processors.register(
            crate::host_processor::REVOCATION_PROCESSOR_TYPE,
            Box::new(processor),
        );
    }

    /// Register `router` as the invoker Mesh request/replies reach — the
    /// build lowers `<invoke type="sce:mesh-rpc">` (SCE_MESH.md §mesh-9.5)
    /// to a host-run invoke of
    /// [`crate::host_processor::MESH_RPC_INVOKE_TYPE`], with the request's
    /// event in the reserved `_mesh_event` param and its deadline, when the
    /// document gave one, in `_mesh_deadline_ms`.
    ///
    /// The invoke half of [`EngineState::register_mesh_router`], and for the same
    /// reason the one way to serve the type: [`EngineState::register_invoker`]
    /// refuses the reserved prefix. Unregistered, a Mesh request raises
    /// `error.execution` as any host-run invoke without an invoker does; the
    /// router answers with [`EngineState::complete_host_invoke_from`] or
    /// [`EngineState::fail_host_invoke`], naming the peer that answered.
    #[cfg(feature = "std")]
    pub fn register_mesh_rpc_invoker<F>(&mut self, mut router: F)
    where
        F: FnMut(
                crate::host_processor::HostInvokeEvent,
            ) -> Option<crate::host_processor::HostInvokeResponse>
            + Send
            + 'static,
    {
        // docs/adr/0116, D4: nothing passes on by itself, so the router a
        // request crosses to a peer by is handed no person.
        self.host_processors.register_invoker(
            crate::host_processor::MESH_RPC_INVOKE_TYPE,
            Box::new(move |event, _acting: Option<&crate::event::Principal>| router(event)),
        );
    }

    /// Mark this machine as a child a restore resumed, whose router its
    /// parent's factory has not been asked for yet (docs/adr/0045). Called by
    /// the generated parent as it resumes the child, in place of
    /// [`EngineState::start_child_mesh`].
    #[cfg(feature = "std")]
    pub fn owe_child_mesh(&mut self) {
        self.child_mesh_owed = true;
    }

    /// Ask this machine's factory for the router of `child` if `child` is a
    /// resumed child whose router has not been asked for yet
    /// ([`EngineState::owe_child_mesh`]), as [`EngineState::start_child_mesh`] asks for
    /// a child that starts; leave it as it is otherwise. With no factory
    /// registered the child stays owed, so the factory registered later is
    /// asked for it.
    #[cfg(feature = "std")]
    pub fn start_owed_child_mesh<Q: StatePolicy>(
        &mut self,
        child: &mut Engine<Q>,
        invoke_id: &str,
        document: &str,
    ) {
        if !child.state.child_mesh_owed || self.child_mesh_routers.is_none() {
            return;
        }
        child.state.child_mesh_owed = false;
        self.start_child_mesh(child, invoke_id, document);
    }

    /// Ask this machine's factory of children's routers for the router of
    /// `child`, which the invoke `invoke_id` is starting from the document
    /// whose stem is `document` (empty for a child written inline), and
    /// install the answer on `child`: its `sce:mesh` sends and `sce:mesh-rpc`
    /// requests go to it, and its own children are asked of it.
    ///
    /// Called by the generated parent before `child` initializes, since an
    /// `<onentry>` of its initial state may already send. Leaves `child` as it
    /// is when no factory is registered or the factory answers `None`.
    #[cfg(feature = "std")]
    pub fn start_child_mesh<Q: StatePolicy>(
        &mut self,
        child: &mut Engine<Q>,
        invoke_id: &str,
        document: &str,
    ) {
        let Some(factory) = self.child_mesh_routers.as_mut() else {
            return;
        };
        if let Some(router) = factory(invoke_id, document) {
            child.install_child_mesh_router(router);
        }
    }

    /// Apply what arrived for this machine on the router its parent gave it,
    /// in the order the router released it ([`EngineState::apply_mesh_call`]).
    ///
    /// The generated parent calls it each time it drives this child, before
    /// the child's macrostep, where it already drains the child's events to
    /// itself. Does nothing for a machine given no router.
    #[cfg(feature = "std")]
    pub fn apply_mesh_calls(&mut self) {
        let calls = match &self.installed_mesh {
            Some(router) => router.lock().expect(CHILD_MESH_ROUTER_HELD).take_calls(),
            None => return,
        };
        for call in calls {
            self.apply_mesh_call(call);
        }
    }

    /// Tell this engine one thing its Mesh endpoint has for it: raise an
    /// event with the `_event` the endpoint built, or end a Mesh request. An
    /// event name the machine does not declare is dropped, as the engine
    /// drops any such event; an end the engine no longer waits for (its state
    /// exited, or it was started again) is refused by the token check.
    ///
    /// An answer carries `_event.origin` `mesh://<source>` and origin type
    /// `sce:mesh-rpc` (SCE_MESH.md §mesh-9.5); a deadline the requester
    /// reached itself has no peer to name, and carries neither. The one body
    /// a host core's top-level machine and a child session are told through.
    #[cfg(feature = "std")]
    pub fn apply_mesh_call(&mut self, call: crate::host_processor::MeshCall) {
        use crate::host_processor::{MeshCall, MESH_ORIGIN_SCHEME, MESH_RPC_INVOKE_TYPE};
        match call {
            MeshCall::Raise { name, metadata } => {
                self.raise_external_by_name_with_meta(&name, &metadata);
            }
            MeshCall::EndInvoke {
                invoke_id,
                token,
                failed,
                data,
                source,
            } => {
                // docs/adr/0090, section 2: the pair the Mesh transport gives
                // the peer that answered, written where the event is built.
                let origin = source.map(|source| {
                    crate::EventOrigin::new(
                        MESH_RPC_INVOKE_TYPE,
                        format!("{MESH_ORIGIN_SCHEME}{source}"),
                    )
                });
                let kind = MESH_RPC_INVOKE_TYPE;
                if failed {
                    self.fail_host_invoke(kind, &invoke_id, token, &data, origin);
                } else {
                    self.complete_host_invoke_from(kind, &invoke_id, token, &data, origin);
                }
            }
        }
    }

    /// The child session this machine is has ended: tell the router its
    /// parent gave it, once (SCE_MESH.md, Child Sessions in Mesh). The
    /// generated parent calls it after the child reached a top-level
    /// `<final>`, or after it stopped the child because the invoking state
    /// exited, so a send the child made while stopping was handed over
    /// first. Does nothing for a machine given no router, or detached already.
    #[cfg(feature = "std")]
    pub fn detach_mesh(&mut self) {
        if let Some(router) = self.installed_mesh.take() {
            router.lock().expect(CHILD_MESH_ROUTER_HELD).detach();
        }
    }

    /// §scxml-6.4.1: register `handler` as the invoker for
    /// `processor_type`, so `<invoke type="processor_type">` starts a
    /// host-run process instead of raising `error.execution`.
    ///
    /// The build must also have been told about the type
    /// (`sce-codegen --host-invoker <type>`): codegen decides at compile
    /// time whether a site starts an invocation or refuses, and a
    /// registration alone cannot change emitted code.
    ///
    /// The handler receives both halves of the lifecycle —
    /// [`crate::host_processor::HostInvokeEvent::Start`] when the state
    /// is entered and the macrostep has settled, `Cancel` when the state
    /// exits. One registration rather than two because a host that can
    /// start an invocation and cannot stop it is not a working invoker.
    ///
    /// What SCE does NOT route to a host invoker: parent-to-child
    /// `<send target="#_invokeid">`, `autoforward`, and `<finalize>`.
    /// Those are session-to-session mechanics between two SCXML
    /// documents; a host invoker gets its input from the `Start`
    /// request's `<param>` / `<content>` and answers by raising events on
    /// the engine. Stated here because the surrounding §scxml-6.4
    /// machinery exists for SCXML children and silence would read as a
    /// promise.
    ///
    /// # Panics
    ///
    /// When `processor_type` is under
    /// [`crate::host_processor::RESERVED_TYPE_PREFIX`], for the reason
    /// [`EngineState::register_event_processor`] gives.
    #[cfg(feature = "std")]
    pub fn register_invoker<F>(&mut self, processor_type: &str, mut handler: F)
    where
        F: FnMut(
                crate::host_processor::HostInvokeEvent,
            ) -> Option<crate::host_processor::HostInvokeResponse>
            + Send
            + 'static,
    {
        self.register_invoker_for(
            processor_type,
            move |event, _acting: Option<&crate::event::Principal>| handler(event),
        );
    }

    /// [`register_invoker`](Self::register_invoker), for a host that records who
    /// did what (docs/adr/0116, D7): `handler` is handed, beside each event, the
    /// person the macrostep that starts the invocation acts for, `None` for one
    /// made for nobody and on a cancel. The person is lent for the call and is no
    /// field of the request: a document never writes it, and a machine whose
    /// document reads no person hands `None` and holds none. A saved state holds
    /// no person, so a machine running an invocation started for one is saved
    /// once it ends ([`crate::saved_state::save`]), and a restart is made for
    /// nobody.
    ///
    /// # Panics
    ///
    /// As [`register_invoker`](Self::register_invoker) does.
    #[cfg(feature = "std")]
    pub fn register_invoker_for<F>(&mut self, processor_type: &str, handler: F)
    where
        F: FnMut(
                crate::host_processor::HostInvokeEvent,
                Option<&crate::event::Principal>,
            ) -> Option<crate::host_processor::HostInvokeResponse>
            + Send
            + 'static,
    {
        crate::host_processor::refuse_reserved_type("register_invoker", processor_type);
        self.host_processors
            .register_invoker(processor_type, Box::new(handler));
    }

    /// Whether an invoker is registered for `processor_type`.
    #[cfg(feature = "std")]
    pub fn has_invoker(&self, processor_type: &str) -> bool {
        self.host_processors.invoker_is_registered(processor_type)
    }

    /// Hand this machine's invokers to `child`, a session it is starting or
    /// resuming, before the child runs (docs/adr/0045): the types a host
    /// registers through [`EngineState::register_invoker`] serve every session of
    /// the tree, as the set of invocable types is the processor's
    /// (§scxml-6.4.1), and each request names the session that made it
    /// ([`crate::host_processor::HostInvokeRequest::session_id`]). An invoker
    /// registered afterwards serves the child too. The Mesh request invoker
    /// is not handed on: a child's is the router its parent's factory gave it
    /// (docs/adr/0043).
    #[cfg(feature = "std")]
    pub fn share_host_invokers_with<Q: StatePolicy>(&self, child: &mut Engine<Q>) {
        child.adopt_host_invokers(self.host_processors.tree_invokers());
    }

    /// docs/adr/0084, D2: hand host-run starts tokens from at least the one the
    /// inbox attached with `attach_inbox` says no engine attached to it gave,
    /// and tell it the one this engine gives next. That inbox outlives the
    /// engine it is attached to, and an ending it took for an engine attached
    /// before is applied by this one, so a token is unique for as long as the
    /// inbox is attached to one engine after another, and that ending is refused
    /// by the token check (§scxml-6.4: what a cancelled process sends is
    /// ignored). Nothing to do with no inbox attached: the engine's own inbox
    /// lives and ends with it.
    #[cfg(feature = "std")]
    fn count_host_invoke_tokens_with_attached_inbox(&mut self) {
        if let Some(&crate::inbox::SessionInbox::Attached(attached)) = self.inbox.get() {
            let next = crate::inbox::InboxSource::host_invoke_tokens_from(
                attached,
                self.host_processors.next_token(),
            );
            self.host_processors.set_next_token(next);
        }
    }

    /// The start itself, which an invocation the document begins and one a
    /// restore begins again both go through: record the request, hand it to the
    /// host, arm the deadline at `deadline_at` (a moment of the engine's clock),
    /// and take a completion the host reported at once.
    ///
    /// `false` when no invoker is registered, and in a machine whose document
    /// hands no `<invoke>` to a host ([`StatePolicy::HAS_HOST_INVOKES`]),
    /// which runs none: the code that would start, end or expire one is left
    /// out of it.
    ///
    /// `session_id` is the session that starts it, as its policy names itself
    /// ([`StatePolicy::own_session_id`]), and `incarnation` its root's
    /// ([`StatePolicy::own_incarnation`]): the state holds no identity of its
    /// own, so the caller that holds the policy hands it over (docs/adr/0131).
    #[cfg(feature = "std")]
    fn start_host_invoke(
        &mut self,
        mut request: crate::host_processor::HostInvokeRequest,
        deadline_at: Option<SchedTimePoint>,
        session_id: &str,
        incarnation: Option<crate::helpers::session_id::Incarnation>,
    ) -> bool {
        if !P::HAS_HOST_INVOKES {
            return false;
        }
        // docs/adr/0045: the session that starts it, which the host may serve
        // or refuse it by, and names again to end it; ADR 0150, D6: with its
        // root's incarnation, which tells this life of the session from an
        // earlier one under the same id.
        request.session_id = session_id.to_string();
        request.incarnation = incarnation;
        // docs/adr/0150, D2: a host that makes or ends a blob asks the door of the
        // session's.
        request.blobs = P::BLOBS
            .any()
            .then(|| self.host_processors.tree_invokers().blob_door())
            .flatten()
            .map(|door| crate::SessionBlobs::new(Arc::clone(door), session_id));
        let processor_type = request.processor_type.clone();
        let invoke_id = request.invoke_id.clone();
        // docs/adr/0243, D6: a call made for the entry of a journal is named by
        // the entry the session took last, the document's own start and a
        // restore's alike; made before it took one, it carries nothing out, and
        // nothing is started.
        if processor_type == crate::host_processor::SEAM_INVOKE_TYPE {
            if let Some((journal, waiting)) = P::waiting_seam_call(&invoke_id)
                .and_then(|waiting| waiting.made_for.map(|journal| (journal, waiting)))
            {
                request.carried = self.entry_carried(journal, &waiting);
                if request.carried.is_none() {
                    if let Some(evt) = P::get_event_from_name("error.execution") {
                        self.raise(EventWithMetadata::platform_error(
                            evt,
                            crate::ErrorReason::ParamUnfit,
                            &format!(
                                "<invoke type='{processor_type}' id='{invoke_id}'> is made for \
                                 the entry of '{journal}' the session took last, and it took none"
                            ),
                        ));
                    }
                    return true;
                }
            }
        }
        // The start's token is one no engine attached to this engine's inbox
        // gave, and the inbox is told it was given.
        self.count_host_invoke_tokens_with_attached_inbox();
        // docs/adr/0116, D7: the person the macrostep that starts it acts for,
        // whom a host that records who did what records its work as done for,
        // lent to its invoker for the call.
        let Some((token, response)) = self
            .host_processors
            .start_invoke(request, self.acting.person())
        else {
            return false;
        };
        self.count_host_invoke_tokens_with_attached_inbox();
        // §scxml-6.4.1: the host could not start it, so it never started —
        // taken back out of the running set, with no deadline armed, and the
        // element's error raised with what the host said.
        if let Some(refusal) = response.as_ref().and_then(|r| r.refusal.as_deref()) {
            self.host_processors
                .take_started(&processor_type, &invoke_id, token);
            if let Some(evt) = P::get_event_from_name("error.execution") {
                // The host's refusal is the event's data as the host wrote it:
                // the host owns the shape of what it refuses with, as a peer
                // owns the status of its reply (docs/adr/0106 #111), so it is
                // not wrapped in a code of the engine's vocabulary.
                let mut refused = EventWithMetadata::new(evt);
                refused.metadata.event_type = crate::EventType::Platform;
                refused.set_event_data(refusal);
                self.raise(refused);
            }
            return true;
        }
        // docs/adr/0111, D1: a dial the host was handed is running.
        self.dial_stepped(&processor_type, &invoke_id, None);
        if let Some(ready_at) = deadline_at {
            self.scheduler.schedule_host_invoke_deadline_at(
                &processor_type,
                &invoke_id,
                token,
                ready_at,
            );
        }
        // §scxml-6.4: a completion the host reported now takes the same door
        // as one it reports later, so the two cannot disagree about whether
        // the invocation is over. The engine never synthesises a completion
        // the host did not report.
        if let Some(done_data) = response.and_then(|r| r.done_data) {
            self.complete_host_invoke(&processor_type, &invoke_id, token, &done_data);
        }
        true
    }

    /// Re-arm a host-run invocation a saved state listed (SCE Accepted Subset
    /// §2.15): it starts again, from `request`, at the top of the first
    /// macrostep the host drives. A restore calls this once per invocation, in
    /// the order the state lists them.
    #[cfg(feature = "std")]
    pub(crate) fn rearm_host_invoke(
        &mut self,
        mut request: crate::host_processor::HostInvokeRequest,
        deadline: RestoredDeadline,
    ) {
        request.restarted = true;
        self.restored_host_invokes
            .push(RestoredHostInvoke { request, deadline });
    }

    /// Start the invocations a restore re-armed, as the macrostep's start would
    /// start ones the document had just entered (§scxml-6.4).
    ///
    /// A deadline that came due while the machine was away ends the invocation
    /// without a start: the host is not asked to begin what it would be told to
    /// stop at once, and the document receives the `error.invoke` the deadline
    /// raises. An invoker that is not registered by now is the same error a
    /// document's own start gets.
    ///
    /// `session_id` is this session's and `incarnation` its root's, which each
    /// start names ([`start_host_invoke`](Self::start_host_invoke)).
    #[cfg(feature = "std")]
    pub(crate) fn start_restored_host_invokes(
        &mut self,
        session_id: &str,
        incarnation: Option<crate::helpers::session_id::Incarnation>,
    ) {
        // A restore re-arms only what the document hands to a host
        // (`StatePolicy::host_invoke_owner`), so a machine with no such
        // `<invoke>` has nothing here, and leaves the code out.
        if !P::HAS_HOST_INVOKES || self.restored_host_invokes.is_empty() {
            return;
        }
        for restored in std::mem::take(&mut self.restored_host_invokes) {
            let invoke_id = restored.request.invoke_id.clone();
            // A request SCE sends on the document's behalf (a Mesh request) may already
            // have reached its peer, which would act on it twice if it were sent again,
            // and the router that carried it is gone with the process that saved it. It
            // is not started: the document is told the call was interrupted, and sends
            // a new one if it means to ask again.
            // A dial is not such a request: an attempt to reach a peer asks the
            // peer for nothing, and the dial starts again, restarted
            // (docs/adr/0111, D1).
            // Nor is a call of a seam that waits: it is started again under
            // the identity it had, which the world's calls name it by
            // (docs/adr/0243, D1).
            let processor_type = restored.request.processor_type.as_str();
            let sent_by_sce = crate::host_processor::is_reserved_type(processor_type)
                && processor_type != crate::link_table::DIAL_TYPE
                && processor_type != crate::host_processor::SEAM_INVOKE_TYPE;
            match restored.deadline {
                RestoredDeadline::Passed => {
                    self.raise_host_invoke_deadline(processor_type, &invoke_id);
                }
                _ if sent_by_sce => self.raise_host_invoke_failure(&invoke_id, "\"interrupted\""),
                RestoredDeadline::None | RestoredDeadline::At(_) => {
                    let deadline_at = match restored.deadline {
                        RestoredDeadline::At(at) => Some(at),
                        _ => None,
                    };
                    if !self.start_host_invoke(
                        restored.request,
                        deadline_at,
                        session_id,
                        incarnation,
                    ) {
                        if let Some(evt) = P::get_event_from_name("error.execution") {
                            self.raise(EventWithMetadata::platform_error(
                                evt,
                                crate::ErrorReason::ProcessorUnregistered,
                                "<invoke> names an invoker the host declared but never registered",
                            ));
                        }
                    }
                }
            }
        }
    }

    /// The host-run invocations that are running, or re-armed and waiting to
    /// start, for a save: each with the request it was started with and the
    /// moment of the engine's clock its deadline comes due. Ordered by
    /// `(type, id)`, so every backend writes them in the same order.
    #[cfg(feature = "std")]
    pub(crate) fn running_host_invokes(&self) -> Vec<RunningHostInvoke> {
        let pending = self.scheduler.pending();
        let now = self.now_us();
        let mut running: Vec<RunningHostInvoke> = self
            .host_processors
            .running()
            .map(|started| RunningHostInvoke {
                request: started.request.clone(),
                for_a_person: started.for_a_person,
                due_at: pending.iter().find_map(|(ready_at, act)| match act {
                    ScheduledAct::HostInvokeDeadline { token, .. } if *token == started.token => {
                        Some(*ready_at)
                    }
                    _ => None,
                }),
            })
            .collect();
        running.extend(
            self.restored_host_invokes
                .iter()
                .map(|restored| RunningHostInvoke {
                    request: restored.request.clone(),
                    // Not yet started again, and the saved state it was
                    // restored from held no person: it starts again for nobody.
                    for_a_person: false,
                    due_at: match restored.deadline {
                        RestoredDeadline::None => None,
                        RestoredDeadline::At(at) => Some(at),
                        RestoredDeadline::Passed => Some(now),
                    },
                }),
        );
        running.sort_by(|a, b| {
            (&a.request.processor_type, &a.request.invoke_id)
                .cmp(&(&b.request.processor_type, &b.request.invoke_id))
        });
        running
    }

    /// Whether the start `token` of the host-run invocation `(type, id)` is
    /// running: what decides whether a deadline on the scheduler belongs to one.
    #[cfg(feature = "std")]
    pub(crate) fn host_invoke_is_running(
        &self,
        processor_type: &str,
        invoke_id: &str,
        token: u64,
    ) -> bool {
        self.host_processors.running().any(|started| {
            started.token == token
                && started.request.processor_type == processor_type
                && started.request.invoke_id == invoke_id
        })
    }

    /// The token the next host-run start receives, which a save writes so that
    /// a restore carries on from it.
    #[cfg(feature = "std")]
    pub(crate) fn next_host_invoke_token(&self) -> u64 {
        self.host_processors.next_token()
    }

    /// Hand host-run starts tokens from `next` on.
    #[cfg(feature = "std")]
    pub(crate) fn set_next_host_invoke_token(&mut self, next: u64) {
        self.host_processors.set_next_token(next);
    }

    /// How many times each host-run `<invoke>` has started in this session, by
    /// its id and ordered by the id's bytes, which a save writes so that a
    /// restore numbers starts on from it (docs/adr/0107, D4).
    #[cfg(feature = "std")]
    pub(crate) fn host_invoke_starts(&self) -> Vec<(String, u64)> {
        self.host_processors
            .starts()
            .map(|(id, count)| (id.to_string(), count))
            .collect()
    }

    /// Number host-run starts on from `starts`, the counts a saved state held.
    #[cfg(feature = "std")]
    pub(crate) fn set_host_invoke_starts(&mut self, starts: &[(String, u64)]) {
        self.host_processors.set_starts(starts.iter().cloned());
    }

    /// The id for a `<send idlocation>`, which the document keeps and may name
    /// in a `<cancel>` later: `_auto_send_` and the number of ids this machine
    /// has generated, counted from one. Unique within the machine, as the send's
    /// id must be, and the same text on every backend
    /// ([`crate::helpers::unique_id_generator::format_auto_send_id`]).
    pub fn next_auto_send_id(&mut self) -> crate::SendIdString<AUTO_SEND_ID_MAX_LEN> {
        self.auto_send_seq += 1;
        crate::helpers::unique_id_generator::format_auto_send_id(self.auto_send_seq)
    }

    /// The number the last id from [`next_auto_send_id`](Self::next_auto_send_id)
    /// carried, which a save writes so that a restore carries on from it.
    #[cfg(feature = "std")]
    pub(crate) fn auto_send_seq(&self) -> u64 {
        self.auto_send_seq
    }

    /// Hand `<send idlocation>` ids numbers after `seq` from here on.
    #[cfg(feature = "std")]
    pub(crate) fn set_auto_send_seq(&mut self, seq: u64) {
        self.auto_send_seq = seq;
    }

    /// §scxml-6.4: a host-run invocation finished; raise its
    /// `done.invoke.<invoke_id>` with `done_data` as `_event.data`.
    ///
    /// `token` is the one the invocation's
    /// [`HostInvokeEvent::Start`](crate::host_processor::HostInvokeEvent::Start)
    /// request carried. The completion is accepted only while that start is
    /// still running, and accepting it ends the invocation, so it is
    /// accepted at most once and the state's exit no longer cancels it.
    /// Returns `false` — raising nothing — for a completion of an invocation
    /// that was cancelled, already completed, or restarted since (a stale
    /// token): §scxml-6.4 has the processor ignore what a cancelled process
    /// sends, and a restarted `<invoke>` is a different process under the
    /// same id.
    ///
    /// This is the only way a host-run invocation's `done.invoke` reaches the
    /// document. One raised through the ordinary external-event API skips the
    /// check above, so the engine refuses it when it is dequeued.
    #[cfg(feature = "std")]
    pub fn complete_host_invoke(
        &mut self,
        processor_type: &str,
        invoke_id: &str,
        token: u64,
        done_data: &str,
    ) -> bool {
        self.complete_host_invoke_from(processor_type, invoke_id, token, done_data, None)
    }

    /// [`complete_host_invoke`](Self::complete_host_invoke), with the
    /// `_event.origin` and `_event.origintype` the completion carries
    /// (§scxml-5.10.1) as one pair — for a host whose invocation stands for
    /// another party it can name, as a Mesh router's `sce:mesh-rpc` stands for
    /// the peer that answered (`mesh://<peer>`, SCE_MESH.md §mesh-9.5). The host
    /// names it in its own terms (docs/adr/0090, section 2): its declared type
    /// and the address a `<send>` of that type reaches the party at. `None`
    /// reads both fields empty; the engine never fills in the SCXML
    /// processor's type for a host.
    #[cfg(feature = "std")]
    pub fn complete_host_invoke_from(
        &mut self,
        processor_type: &str,
        invoke_id: &str,
        token: u64,
        done_data: &str,
        origin: Option<crate::EventOrigin>,
    ) -> bool {
        self.end_host_invoke_by_host(crate::host_processor::HostInvokeEnding {
            processor_type,
            invoke_id,
            token,
            done: true,
            data: done_data,
            origin: origin.as_ref(),
        })
    }

    /// §scxml-6.4: a host-run invocation failed; raise its
    /// `error.invoke.<invoke_id>` — or the generic `error.invoke` when the
    /// document names no specific one — with `error_data` as `_event.data`.
    ///
    /// The same door as a completion, and the same rules: accepted only
    /// while start `token` is still running, ending the invocation, so a run
    /// ends once, by success, failure or deadline, whichever comes first.
    /// Returns `false` — raising nothing — for an invocation that was
    /// cancelled, already ended, or restarted since. `origin` is the pair the
    /// failure carries, as for
    /// [`complete_host_invoke_from`](Self::complete_host_invoke_from).
    #[cfg(feature = "std")]
    pub fn fail_host_invoke(
        &mut self,
        processor_type: &str,
        invoke_id: &str,
        token: u64,
        error_data: &str,
        origin: Option<crate::EventOrigin>,
    ) -> bool {
        self.end_host_invoke_by_host(crate::host_processor::HostInvokeEnding {
            processor_type,
            invoke_id,
            token,
            done: false,
            data: error_data,
            origin: origin.as_ref(),
        })
    }

    /// The one body behind a host-run invocation's completion and failure:
    /// the token check and the event, which are the same for every machine
    /// (`HostProcessorRegistry::end_started`), then the deadline drop and the
    /// enqueue, which are this machine's.
    ///
    /// A machine whose document hands no `<invoke>` to a host
    /// ([`StatePolicy::HAS_HOST_INVOKES`]) starts none, so no ending finds
    /// its start running, and the body is left out of that machine.
    ///
    /// `None` when the start `ending` names is not running, and nothing was
    /// raised; otherwise whether the event was queued, which it is not when
    /// no transition of the document could take its name.
    #[cfg(feature = "std")]
    pub(crate) fn end_host_invoke(
        &mut self,
        ending: crate::host_processor::HostInvokeEnding<'_>,
    ) -> Option<bool> {
        if !P::HAS_HOST_INVOKES {
            return None;
        }
        // docs/adr/0153, D3: a blob the host made is the session's to take in with
        // the completion, whose name is the specific one `BLOBS` lists.
        if ending.done && !P::BLOBS.events.is_empty() {
            let door = self.host_processors.tree_invokers().blob_door();
            if let Some((door, session)) = door.zip(self.host_processors.started_by(&ending)) {
                let event = crate::invoke::create_done_invoke_event_name(ending.invoke_id);
                for blob in crate::saved_state::in_transit(P::BLOBS.events, &event, ending.data) {
                    door.brought(session, &blob);
                }
            }
        }
        let (event_name, metadata) = self.host_processors.end_started(ending)?;
        self.scheduler.drop_host_invoke_deadline(ending.token);
        // §scxml-5.10: `_event.name` is the specific name, whichever descriptor
        // of the document it was matched through.
        let arriving = Self::arriving_event(&event_name, metadata);
        let queued = arriving.is_some();
        if let Some(meta) = arriving {
            self.enqueue_external(meta);
        }
        Some(queued)
    }

    /// A host's ending of a host-run invocation: [`end_host_invoke`](Self::end_host_invoke),
    /// and whether the start it names was running.
    ///
    /// A dial (`crate::link_table::DIAL_TYPE`) ends only through the link
    /// table's own door, which mints the handle its completion carries
    /// (`EngineState::complete_link_dial`), so an ending a host reports here
    /// for one is refused, as a stale one is.
    #[cfg(feature = "std")]
    fn end_host_invoke_by_host(
        &mut self,
        ending: crate::host_processor::HostInvokeEnding<'_>,
    ) -> bool {
        ending.processor_type != crate::link_table::DIAL_TYPE
            && self.end_host_invoke(ending).is_some()
    }

    /// How many host-run invocations' `done.invoke` events the engine refused
    /// because they did not arrive through
    /// [`complete_host_invoke`](Self::complete_host_invoke).
    ///
    /// A refusal is correct — such an event may be a cancelled run's late
    /// reply — and saying it happened is not optional: a host that raised its
    /// completion the old way and saw the document never move would
    /// otherwise have nothing to find.
    #[cfg(feature = "std")]
    pub fn refused_host_invoke_completions(&self) -> u64 {
        self.refused_host_invoke_completions
    }

    /// §scxml-6.4: stop a host-run invocation whose state has exited.
    ///
    /// Unconditional from the emitted exit chain; the engine knows
    /// whether the invocation is still running and stays silent when it
    /// never started or already completed. Returns whether a cancel was
    /// delivered.
    #[cfg(feature = "std")]
    pub fn cancel_host_invoke(&mut self, processor_type: &str, invoke_id: &str) -> bool {
        // One a restore re-armed and has not started again was never started
        // by this engine, so there is nothing to tell the host to stop.
        self.restored_host_invokes.retain(|r| {
            !(r.request.processor_type == processor_type && r.request.invoke_id == invoke_id)
        });
        let Some(token) = self
            .host_processors
            .cancel_invoke(processor_type, invoke_id)
        else {
            return false;
        };
        self.scheduler.drop_host_invoke_deadline(token);
        self.dial_stepped(
            processor_type,
            invoke_id,
            Some(crate::contract::DialEnd::Cancelled),
        );
        true
    }

    /// The deadline of start `token` came due. If that start is still
    /// running, end it: the host is told to stop, and the document receives
    /// `error.invoke.<id>` — or the generic `error.invoke` when it names no
    /// specific one — with `_event.invokeid` set and `_event.data` the string
    /// `"deadline"`. A start that already completed or was cancelled finds
    /// nothing, so the deadline does nothing. A dial's `_event.data` is the
    /// record `dial_failed` with the cause `deadline` instead.
    #[cfg(feature = "std")]
    fn expire_host_invoke(&mut self, processor_type: &str, invoke_id: &str, token: u64) {
        // Only a start arms a deadline, and a machine with no host-run
        // `<invoke>` starts none (`StatePolicy::HAS_HOST_INVOKES`).
        if !P::HAS_HOST_INVOKES
            || !self
                .host_processors
                .expire_invoke(processor_type, invoke_id, token)
        {
            return;
        }
        self.raise_host_invoke_deadline(processor_type, invoke_id);
        self.dial_stepped(
            processor_type,
            invoke_id,
            Some(crate::contract::DialEnd::Expired),
        );
    }

    /// Tell the document the deadline of its invocation `invoke_id` of
    /// `processor_type` passed: `error.invoke.<id>` with what a deadline
    /// passing says ([`deadline_data`](Self::deadline_data)), or, for a call
    /// of a seam that waits, `error.seam.timeout` naming the seam and the
    /// operation, the call having taken all of its `<sce:returns within>`
    /// (docs/adr/0243, D1).
    #[cfg(feature = "std")]
    fn raise_host_invoke_deadline(&mut self, processor_type: &str, invoke_id: &str) {
        if processor_type == crate::host_processor::SEAM_INVOKE_TYPE {
            if let Some(waiting) = P::waiting_seam_call(invoke_id) {
                let within_us = waiting.within_us.unwrap_or_default();
                self.fail_seam_call(
                    invoke_id,
                    crate::host_processor::SeamBreach::Timeout {
                        seam: waiting.seam,
                        operation: waiting.operation,
                        within_us,
                        took_us: within_us,
                    },
                );
                return;
            }
        }
        self.raise_host_invoke_failure(invoke_id, &Self::deadline_data(processor_type));
    }

    /// Tell the document an invocation did not finish: `error.invoke.<id>`, or the
    /// generic `error.invoke` when it names no specific one, with `_event.invokeid`
    /// set and `_event.data` the JSON `data`: what its deadline passing says
    /// ([`deadline_data`](Self::deadline_data)), or the string `"interrupted"`
    /// when a restore found a call it must not send again.
    #[cfg(feature = "std")]
    fn raise_host_invoke_failure(&mut self, invoke_id: &str, data: &str) {
        let event_name = format!("{}{invoke_id}", crate::invoke::ERROR_INVOKE_PREFIX);
        let mut metadata = EventMetadata::external("");
        metadata.data = crate::sce_string_from_str(data);
        metadata.invoke_id = crate::sce_string_from_str(invoke_id);
        if let Some(meta) = Self::arriving_event(&event_name, metadata) {
            self.enqueue_external(meta);
        }
    }

    /// A call of a seam the machine made as its `<invoke type="sce:seam"
    /// id="invoke_id">` started answered (docs/adr/0170, the amendment of order
    /// step 6, item 6): raise `done.invoke.<invoke_id>` with `done_data`, the
    /// JSON of the call's completion record, as `_event.data`.
    ///
    /// The call ends where it starts, so its completion is delivered as an
    /// immediate completion of a host-run invocation is: on the external queue,
    /// with `_event.invokeid` the invocation's id. It is stamped as one, so
    /// the guard that refuses a completion of a host-run invocation raised any
    /// other way (`StatePolicy::HOST_INVOKE_IDS`) admits it. Called from the
    /// generated start site, which is why it is public.
    #[cfg(feature = "std")]
    pub fn complete_seam_call(&mut self, invoke_id: &str, done_data: &str) {
        let event_name = crate::invoke::create_done_invoke_event_name(invoke_id);
        self.deliver_seam_call_outcome(&event_name, invoke_id, done_data);
    }

    /// A call of a seam the machine made as its `<invoke type="sce:seam"
    /// id="invoke_id">` started broke the operation's contract (docs/adr/0170,
    /// the amendment of order step 6, items 5 and 6): raise
    /// `error.seam.contract` or `error.seam.timeout`, as `breach` says, on the
    /// external queue with `_event.invokeid` the invocation's id, in place of
    /// the completion the call did not make. Called from the generated start
    /// site, which is why it is public.
    #[cfg(feature = "std")]
    pub fn fail_seam_call(
        &mut self,
        invoke_id: &str,
        breach: crate::host_processor::SeamBreach<'_>,
    ) {
        self.deliver_seam_call_outcome(breach.event_name(), invoke_id, &breach.data());
    }

    /// Queue `event_name`, the outcome of the call of a seam made as
    /// `invoke_id` started, with `data` as its `_event.data`.
    #[cfg(feature = "std")]
    fn deliver_seam_call_outcome(&mut self, event_name: &str, invoke_id: &str, data: &str) {
        let mut metadata = EventMetadata::external("");
        metadata.data = crate::sce_string_from_str(data);
        // The outcome is an event of the invocation, so `_event.invokeid` is its id.
        metadata.invoke_id = crate::sce_string_from_str(invoke_id);
        // A token of its own, as a start's completion carries its start's: the
        // engine raised it, and no host could.
        metadata.host_invoke_token = Some(self.issue_engine_token());
        if let Some(meta) = Self::arriving_event(event_name, metadata) {
            self.enqueue_external(meta);
        }
    }

    /// A token no start has had or will have, for an event the engine raises
    /// on its own and stamps as a start's completion is stamped: the outcome
    /// of a call of a seam, or a link's handle event, which the link table
    /// knows by it. One no engine attached to this engine's inbox gave, and
    /// the inbox is told it was given.
    #[cfg(feature = "std")]
    pub(crate) fn issue_engine_token(&mut self) -> u64 {
        self.count_host_invoke_tokens_with_attached_inbox();
        let token = self.host_processors.issue_token();
        self.count_host_invoke_tokens_with_attached_inbox();
        token
    }

    /// Whether a handler is registered for `processor_type`.
    ///
    /// The generated send site asks this to tell a processor that ran
    /// and had nothing to reply from one that was never registered.
    /// Both return `None` from
    /// [`perform_host_send`](Self::perform_host_send), and only the
    /// second is an error.
    #[cfg(feature = "std")]
    pub fn has_event_processor(&self, processor_type: &str) -> bool {
        self.host_processors.is_registered(processor_type)
    }

    /// §scxml-6.2: dispatch a `<send>` addressed to a host-served
    /// processor and raise, in order, every event the handler says the
    /// act produced.
    ///
    /// With no handler registered the send raises `error.execution`,
    /// the same outcome an undeclared type produces. That is the point:
    /// the document asked for an act, and from its side "no processor
    /// implements this type" and "the processor was never wired up" are
    /// one fact. Reporting them differently would make a wiring mistake
    /// look like a document error, or worse, look like success.
    ///
    /// The two answers are therefore `None` ("no handler") and a list
    /// ("the handler ran and produced these"). An empty list is a
    /// success: plenty of acts report nothing, and real work answers
    /// later through the host's own loop.
    ///
    /// Raised in list order, because a handler reporting two
    /// observations is reporting a sequence — see `HostSendHandler` for
    /// the case that decided the shape. Named without a link for the
    /// reason `register_event_processor` names its sibling that way: the
    /// type is `pub(crate)`, and an intra-doc link from public
    /// documentation to a private item is what `rustdoc-links` refuses.
    /// The handler's borrow ends before the first
    /// raise, which is what lets one call do both without the handler
    /// needing the engine.
    ///
    /// Called from the generated send site, which is why it is public.
    #[cfg(feature = "std")]
    pub fn perform_host_send(
        &mut self,
        request: crate::host_processor::HostSendRequest,
    ) -> Option<Vec<crate::host_processor::HostSendResponse>> {
        let processor_type = request.processor_type.clone();
        let handler = self.host_processors.handler_for(&processor_type)?;
        let replies = handler(request);
        for reply in &replies {
            // §scxml-C-1: a reply from outside the machine arrives on the external
            // queue, like any event the host raises; and `_event.name` is the name
            // the host gave it (§scxml-5.10). Its origin is the pair the host
            // named for it, or none; never the SCXML processor's by default
            // (docs/adr/0090, section 2).
            let mut metadata = EventMetadata::external("");
            metadata.data = reply.event_data.clone();
            metadata.origin = reply.origin.clone();
            if let Some(meta) = Self::arriving_event(&reply.event_name, metadata) {
                self.enqueue_external(meta);
            }
        }
        Some(replies)
    }

    // ════════════════════════════════════════
    // Internal: microstep + macrostep implementation
    // ════════════════════════════════════════

    /// Put `event` on `queue`: its number and metadata, as the engine's code
    /// that is the same for every machine drives the queue, and its typed
    /// payload and `person`, whom it was said for, beside it when this machine's
    /// events carry either (docs/adr/0068, docs/adr/0116). A schemaless
    /// machine's payload is `()`, and the person of a machine whose document
    /// reads none is `NoPrincipal`, which nothing stores. Either of the
    /// machine's two queue types (docs/adr/0076), the internal one holding no
    /// person.
    fn enqueue<A, Q: EventQueueStorage<P::Payload, A>>(
        queue: &mut Q,
        event: EventWithMetadata<P::Event, P::Payload>,
        person: A,
    ) {
        let EventWithMetadata {
            event,
            payload,
            metadata,
            #[cfg(feature = "std")]
            target,
        } = event;
        let queued = QueuedEvent {
            event: P::event_id(event),
            metadata,
            #[cfg(feature = "std")]
            target,
        };
        Self::enqueue_queued(queue, queued, || (payload, person));
    }

    /// Put `queued`, an event already held by its number, on `queue`, with what
    /// `carried` gives when this machine's events carry anything of a size: the
    /// one push behind [`enqueue`](Self::enqueue) and an event the engine's own
    /// inbox held. `carried` is not called for a payload and a person that
    /// together have no size.
    fn enqueue_queued<A, Q: EventQueueStorage<P::Payload, A>>(
        queue: &mut Q,
        queued: QueuedEvent,
        carried: impl FnOnce() -> (P::Payload, A),
    ) {
        if core::mem::size_of::<(P::Payload, A)>() != 0 {
            let (payload, person) = carried();
            queue.push_carried(payload, person);
        }
        queue.events().push(queued);
    }

    /// The event of this machine a queued number names.
    #[inline]
    fn event_of(event: EventId) -> P::Event {
        P::event_of(event)
    }

    /// §scxml-6.4: whether the external event `queued` is one the machine
    /// takes. A host-run invocation's `done.invoke` counts only when
    /// `complete_host_invoke` confirmed the invocation was still running and
    /// stamped its token. Without the stamp it may be a cancelled run's late
    /// reply, which the processor ignores — so it is refused here, counted, and
    /// never reaches transition selection. An event was taken all the same,
    /// and the loop goes on to the next. Only the `std` profile has host-run
    /// invocations.
    #[cfg(feature = "std")]
    fn admit_external(&mut self, queued: &QueuedEvent) -> bool {
        let refused = queued.metadata.host_invoke_token.is_none()
            && crate::host_processor::is_host_invoke_completion(
                P::get_event_name(Self::event_of(queued.event)),
                queued.metadata.invoke_id.as_str(),
                P::HOST_INVOKE_IDS,
            );
        if refused {
            self.refused_host_invoke_completions =
                self.refused_host_invoke_completions.saturating_add(1);
            if core::mem::size_of::<(P::Payload, P::Principal)>() != 0 {
                self.external_queue.pop_carried();
            }
        }
        !refused
    }
}

/// An engine reads and writes through its state as a `Vec<T>` does through
/// `[T]`: the owner adds the policy, and a host that holds `&mut Engine<P>`
/// calls every method of [`EngineState`] on it, none of which reaches the
/// policy (docs/adr/0131).
impl<P: StatePolicy> core::ops::Deref for Engine<P> {
    type Target = EngineState<P>;

    fn deref(&self) -> &EngineState<P> {
        &self.state
    }
}

impl<P: StatePolicy> core::ops::DerefMut for Engine<P> {
    fn deref_mut(&mut self) -> &mut EngineState<P> {
        &mut self.state
    }
}

// ════════════════════════════════════════
// Appendix D over the generated policy
//
// The policy answers what only the document knows: whether a transition's
// guard holds (which of a state's transitions an event enables is a row of
// the document's tables, docs/adr/0127), what a transition's content is,
// what a state's onentry and onexit do, what a history recorded. What Appendix D
// does with those answers is `helpers::microstep`, written once for every
// machine; `EngineHost` is how this engine hands it the policy.
//
// A machine with a `<parallel>` used to take a second microstep written
// into its generated code while every other machine took an LCA walk
// here. Neither was the appendix's, and they disagreed about eventless
// selection (one never looked above the atomic state, the other looked at
// every active state without walking), about the order transition content
// runs in, about which states a transition to an ancestor exits, and about
// how many targets a transition has — both kept only the first.
// ════════════════════════════════════════

/// This engine as [`helpers::microstep`](crate::helpers::microstep) drives it.
///
/// The document is the policy's static tables; the history values and the
/// configuration are the engine's run store. Every hook is dispatched through
/// [`Engine::with_policy`], with the numbers the procedures speak: the
/// policy's hooks are indexed by the same numbers as its tables, so nothing is
/// converted here and no machine compiles a lookup of its own for it
/// (docs/adr/0123).
///
/// What each hook of [`Behaviour`] and [`MainLoop`] still is for every
/// machine, and why (docs/adr/0123, decision 3): `store`, `queue` and `core`
/// hand out views of storage sized by the machine's document, and the hooks
/// that run the machine's executable content borrow the engine's state
/// mutably — an In() reads the configuration, a `<raise>` or a `<send>`
/// writes a queue, a raise reads and counts the error chain in the core — so
/// no view can be held across them for the length of a turn; `behaviour` is
/// the coercion to the second trait object, which trait upcasting would
/// replace and the crate's MSRV does not have.
///
/// The data of the event being processed is held here, beside the engine and
/// not in it (docs/adr/0124): a hook is handed `&mut EngineState<P>`, so data
/// held in the state could not be lent to the same call. `current` is moved in
/// when an event is taken and stays until the next one is taken, and
/// `lend` is what [`Engine::process_event_with`] lends until its event is
/// taken.
struct EngineHost<'e, 'd, P: StatePolicy + 'd> {
    engine: &'e mut Engine<P>,
    /// The data of the event being processed: what every hook is handed.
    current: CurrentEventData<'d, P>,
    /// The data lent with an event not yet taken, and how many external
    /// events are taken before it.
    lend: Option<Lend<'d, P>>,
}

/// The data [`Engine::process_event_with`] lends with its event, until the
/// turn takes that event (docs/adr/0124).
struct Lend<'d, P: StatePolicy + 'd> {
    /// The event's data, as the host holds it.
    data: P::EventData<'d>,
    /// The external events queued ahead of the lent one, each taken before it.
    ahead: usize,
}

impl<'e, 'd, P: StatePolicy> EngineHost<'e, 'd, P> {
    /// A turn of `engine`, with no event taken yet. What a hook is handed
    /// before an event is taken is the data of none: no reader of
    /// `_event.data` runs before the event it reads is taken
    /// (docs/adr/0124, D5).
    fn new(engine: &'e mut Engine<P>, lend: Option<Lend<'d, P>>) -> Self {
        Self {
            engine,
            current: CurrentEventData::Queued(P::Payload::default()),
            lend,
        }
    }

    /// The data lent with the external event just taken, if it is the lent
    /// one: each external event taken before it counts one off `ahead`, and
    /// the lent one takes the lend.
    fn take_lent(&mut self) -> Option<P::EventData<'d>> {
        let lend = self.lend.as_mut()?;
        if lend.ahead > 0 {
            lend.ahead -= 1;
            return None;
        }
        self.lend.take().map(|lend| lend.data)
    }
}

impl<P: StatePolicy> Behaviour for EngineHost<'_, '_, P> {
    fn store(&mut self) -> RunStoreMut<'_> {
        self.engine.state.run_store.view_mut()
    }

    // Asked only of tables written by hand: a generated machine's tables carry
    // selection rows, which ask `guard_holds` below (docs/adr/0127).
    fn first_enabled_transition(&mut self, state: StateId, event: EventId) -> Option<TransitionId> {
        let event_data = P::event_data(&self.current);
        self.engine.with_policy(|policy, engine| {
            policy.first_enabled_transition(state, event, event_data, engine)
        })
    }

    fn guard_holds(&mut self, transition: TransitionId) -> bool {
        let event_data = P::event_data(&self.current);
        self.engine
            .with_policy(|policy, engine| policy.guard_holds(transition, event_data, engine))
    }

    // docs/SCE_TEST_PROFILE.md §4.4 (P4 step 1): only a policy whose document
    // takes a transition is asked. The hook exists only with the crate's
    // `test-component` feature; without it a statechart's microstep has no
    // take step to call.
    #[cfg(feature = "test-component")]
    fn take_transition(&mut self, transition: TransitionId) {
        if P::TAKES_TRANSITIONS {
            self.engine
                .with_policy(|policy, engine| policy.take_transition(transition, engine));
        }
    }

    fn exit_state(&mut self, state: StateId) {
        // docs/adr/0115, D4: the step being traced exits it, in this order.
        #[cfg(feature = "trace-port")]
        if self.engine.state.trace.is_open() {
            self.engine
                .state
                .trace
                .exited(P::get_state_name(P::state_of(state)));
        }
        let event_data = P::event_data(&self.current);
        self.engine
            .with_policy(|policy, engine| policy.execute_exit_actions(state, event_data, engine));
    }

    fn execute_transition_content(&mut self, transition: TransitionId) {
        let event_data = P::event_data(&self.current);
        self.engine.with_policy(|policy, engine| {
            policy.execute_transition_content(transition, event_data, engine)
        });
    }

    fn enter_state(&mut self, state: StateId, is_default_entry: bool) {
        // §scxml-D-enterStates: the state's onentry, and its initial
        // transition's content when it is entered by default. Whether the
        // state ends the run is the core's answer from the tables
        // (`Entered::ended_in`), not this machine's.
        //
        // docs/adr/0115, D4: the step being traced enters it, in this order.
        #[cfg(feature = "trace-port")]
        if self.engine.state.trace.is_open() {
            self.engine
                .state
                .trace
                .entered(P::get_state_name(P::state_of(state)));
        }
        let event_data = P::event_data(&self.current);
        self.engine.with_policy(|policy, engine| {
            policy.execute_entry_actions(state, event_data, engine, is_default_entry)
        });
    }

    fn execute_history_default_content(&mut self, history: HistoryId) {
        let event_data = P::event_data(&self.current);
        self.engine.with_policy(|policy, engine| {
            policy.execute_history_default_content(history, event_data, engine)
        });
    }
}

// ════════════════════════════════════════
// The main event loop, once for every program (docs/adr/0064)
//
// What the loop decides — when a macrostep is complete, which queue is read
// next, when the budgets stop it — is the same for every machine, so it is
// written below over `MainLoop` and compiled once. What only a machine's own
// types can do — take a typed event off its queue and bind it as `_event`,
// count it, start its invocations — is the hooks `EngineHost` implements.
// ════════════════════════════════════════

/// What the main event loop reads and writes as it runs, the same for every
/// machine: a field of the engine, which the loop holds through
/// [`MainLoop::state`] and not through a hook per question.
#[derive(Debug, Clone)]
pub(crate) struct LoopState {
    /// Whether the engine is running: set when a run starts, cleared by
    /// `stop()`.
    pub(crate) is_running: bool,
    /// The top-level `<final>` the run ended in, as Appendix D's enterStates
    /// ends a run — set from the entry set that entered it
    /// ([`EngineCore::settle`]), cleared when a run starts. See
    /// [`EngineState::terminal_state`].
    pub(crate) terminal_state: Option<StateId>,
    /// Microsteps taken by the macrostep now in progress, against
    /// [`MAX_MACROSTEP_MICROSTEPS`].
    ///
    /// A field rather than a local, for the reason Appendix D's loop is one loop:
    /// the eventless branch and the internal-event branch take turns inside a
    /// single macrostep, so a counter that lives in either one alone is reset by
    /// the other and bounds nothing. Cleared where a macrostep begins, which is
    /// the external dequeue, and where a run starts.
    pub(crate) macrostep_microsteps_taken: usize,
    /// Whether the macrostep now in progress has already been stopped at
    /// [`MAX_MACROSTEP_MICROSTEPS`].
    ///
    /// Every host call runs §scxml-D-mainEventLoop again, so without this the
    /// ceiling is not a ceiling: each call would re-enter the inner loop with
    /// the chain it just refused, walk it to the budget again, and count each
    /// refusal separately. Cleared where the algorithm's main event loop starts
    /// a macrostep, which is the external dequeue, and where a run starts.
    pub(crate) macrostep_truncated: bool,
    /// Microsteps one macrostep may take — see
    /// [`EngineState::set_max_microsteps_per_macrostep`].
    pub(crate) max_microsteps_per_macrostep: usize,
    /// How many links the current error chain has, reset the moment the drain
    /// does anything else, and when a run starts — see
    /// [`EngineState::error_cascade_events`].
    pub(crate) error_cascade_depth: u32,
    /// External events one invocation of the main event loop may take — see
    /// [`EngineState::max_external_events_per_call`].
    ///
    /// Present on every profile: it is the BOUND, not the report, so it does
    /// not wait for the `macrostep-diagnostics` feature.
    pub(crate) max_external_events_per_call: u32,
}

impl LoopState {
    /// A run not yet started.
    pub(crate) const NEW: Self = Self {
        is_running: false,
        terminal_state: None,
        macrostep_microsteps_taken: 0,
        macrostep_truncated: false,
        max_microsteps_per_macrostep: MAX_MACROSTEP_MICROSTEPS,
        error_cascade_depth: 0,
        max_external_events_per_call: MAX_EXTERNAL_EVENTS_PER_CALL,
    };

    /// Whether the run goes on: started, not stopped, not ended in a final.
    pub(crate) fn goes_on(&self) -> bool {
        self.is_running && self.terminal_state.is_none()
    }
}

/// What the engine keeps that has no type of the machine's: the main loop's
/// state, the flags the loop sets as it takes events, and the counts a host
/// reads, each event they name as its number (docs/adr/0068).
///
/// A field of the engine, so the code that takes events off the queues, counts
/// what became of them and ends a run reads and writes it without knowing the
/// machine, and is compiled once for every program. The typed accessors on
/// [`Engine`] turn a number back into the machine's event.
#[derive(Debug, Clone)]
pub(crate) struct EngineCore {
    /// What the main event loop decides on — whether the run goes on, where it
    /// ended, the budgets (docs/adr/0064).
    pub(crate) main_loop: LoopState,
    /// The atomic state under the first target of the last transition that
    /// entered one, or the tables' default state before any did — see
    /// [`EngineState::get_current_state`].
    pub(crate) current_state: StateId,
    /// §scxml-D-exitInterpreter has run for this run: the configuration is
    /// empty. `current_state` still names the state the run was last in (it
    /// has no "none"), so [`EngineState::get_active_states`] answers from this
    /// flag rather than from it.
    pub(crate) interpreter_exited: bool,
    /// §scxml-5.10.1: whether the event being processed was taken off the
    /// external queue. Set where it is dequeued — the one moment the queue is
    /// known — and read when `_event` is bound, so interleaved internal and
    /// external events each carry their own `_event.type`.
    pub(crate) current_event_from_external_queue: bool,
    /// Whether the drain is currently executing a transition selected by an
    /// `error.*` event — the state in which a newly raised error is a *link in
    /// a chain* rather than a first failure.
    ///
    /// This is the whole discriminator behind
    /// [`EngineState::error_cascade_events`]: a document that answers five hundred
    /// separate failures cleanly never sets it twice in a row, and one whose
    /// error handler fails sets it on every link.
    pub(crate) handling_error_event: bool,
    /// Events taken off the external queue that no transition matched — see
    /// [`EngineState::discarded_external_events`].
    pub(crate) discarded_external_events: u32,
    /// The most recent event this engine discarded — see
    /// [`EngineState::last_discarded_event`].
    pub(crate) last_discarded_event: Option<EventId>,
    /// External events this machine never dequeued because it had stopped —
    /// see [`EngineState::unseen_external_events`].
    pub(crate) unseen_external_events: u32,
    /// The most recent event this machine never looked at — see
    /// [`EngineState::last_unseen_event`].
    pub(crate) last_unseen_event: Option<EventId>,
    /// `error.*` events this engine raised that no transition matched — see
    /// [`EngineState::unhandled_error_events`].
    pub(crate) unhandled_error_events: u32,
    /// The most recent `error.*` event that went unhandled — see
    /// [`EngineState::last_unhandled_error`].
    pub(crate) last_unhandled_error: Option<EventId>,
    /// `error.*` events refused because the chain that raised them had reached
    /// [`MAX_ERROR_CASCADE_DEPTH`] — see [`EngineState::error_cascade_events`].
    pub(crate) error_cascade_events: u32,
    /// The most recent `error.*` event refused that way — see
    /// [`EngineState::last_error_cascade_event`].
    pub(crate) last_error_cascade_event: Option<EventId>,
    /// Events delivered with a payload the datamodel could not read as
    /// structure — see [`EngineState::undecodable_payloads`].
    pub(crate) undecodable_payloads: u32,
    /// The most recent event whose payload could not be read — see
    /// [`EngineState::last_undecodable_payload`].
    pub(crate) last_undecodable_payload: Option<EventId>,
    /// Invocations of the main event loop this engine handed back with an
    /// external event still queued — see `EngineState::truncated_event_chains`.
    ///
    /// Present with the `macrostep-diagnostics` feature only, with its sibling
    /// below: per-ENGINE RAM, whether or not anything reads it.
    #[cfg(feature = "macrostep-diagnostics")]
    pub(crate) truncated_event_chains: u32,
    /// The event at the head of the queue the last time a call was handed back
    /// that way — see `EngineState::last_truncated_event`.
    #[cfg(feature = "macrostep-diagnostics")]
    pub(crate) last_truncated_event: Option<EventId>,
    /// Macrosteps this engine stopped at [`MAX_MACROSTEP_MICROSTEPS`] with the
    /// chain still going — see `EngineState::truncated_macrosteps`.
    ///
    /// Present with the `macrostep-diagnostics` feature only, and the RAM is
    /// the point of leaving it out: this and its sibling below are per-ENGINE,
    /// so an MCU image holding five machines carries five copies whether or
    /// not anything reads them.
    #[cfg(feature = "macrostep-diagnostics")]
    pub(crate) truncated_macrosteps: u32,
    /// The state the drain was in when it last stopped that way — see
    /// `EngineState::last_truncated_macrostep_state`.
    #[cfg(feature = "macrostep-diagnostics")]
    pub(crate) last_truncated_macrostep_state: Option<StateId>,
    /// Where this engine reads "now" from — see [`SceClock`] and
    /// [`EngineState::clock`].
    pub(crate) clock: SceClock,
    /// The reading [`clock`](Self::clock) gave when the current turn began, or
    /// `None` between turns. See [`open_turn`](Self::open_turn).
    pub(crate) turn_now: Option<SchedTimePoint>,
    /// Whether [`Engine::tick`] has ever run on this engine.
    ///
    /// A machine whose policy sets
    /// [`NEEDS_EVENT_SCHEDULER`](StatePolicy::NEEDS_EVENT_SCHEDULER) has delayed
    /// events that only `tick` can deliver, so a host driving it with `step`
    /// alone waits forever with nothing said. This flag is what tells the two
    /// cases apart: once `tick` has run the host owns a clock and its `step`
    /// calls are its own business, so the count below stops.
    pub(crate) tick_has_run: bool,
    /// Macrosteps taken on a scheduler-driven machine before any
    /// [`Engine::tick`] — see [`EngineState::unattended_scheduler_steps`].
    pub(crate) unattended_scheduler_steps: u32,
}

impl EngineCore {
    /// An engine that has not started, naming `default_state` (the tables'
    /// [`DocumentTables::default_state`]).
    pub(crate) const fn new(default_state: StateId) -> Self {
        Self {
            main_loop: LoopState::NEW,
            current_state: default_state,
            interpreter_exited: false,
            current_event_from_external_queue: false,
            handling_error_event: false,
            discarded_external_events: 0,
            last_discarded_event: None,
            unseen_external_events: 0,
            last_unseen_event: None,
            unhandled_error_events: 0,
            last_unhandled_error: None,
            error_cascade_events: 0,
            last_error_cascade_event: None,
            undecodable_payloads: 0,
            last_undecodable_payload: None,
            #[cfg(feature = "macrostep-diagnostics")]
            truncated_event_chains: 0,
            #[cfg(feature = "macrostep-diagnostics")]
            last_truncated_event: None,
            #[cfg(feature = "macrostep-diagnostics")]
            truncated_macrosteps: 0,
            #[cfg(feature = "macrostep-diagnostics")]
            last_truncated_macrostep_state: None,
            clock: SceClock::START,
            turn_now: None,
            tick_has_run: false,
            unattended_scheduler_steps: 0,
        }
    }

    /// Take a fresh reading from [`clock`](Self::clock), whatever turn the
    /// engine is in. `hal_now` is what the machine's HAL answers for
    /// [`SceClock::Hal`], the one part of the reading that is the machine's.
    ///
    /// Only [`open_turn`](Self::open_turn) and the between-turn branch of
    /// [`sched_now`](Self::sched_now) call this — everything else asks
    /// `sched_now`, so that the turn latch is the default and a live reading
    /// is the exception that has to be spelled.
    #[inline]
    fn clock_read(&self, hal_now: fn() -> SchedTimePoint) -> SchedTimePoint {
        self.clock.read(hal_now)
    }

    /// What time it is for the turn the engine is in: the latched reading
    /// inside one, a live reading between them. Why "now" belongs to the turn
    /// is on `EngineState::sched_now`, which every machine reaches this through.
    #[inline(never)]
    pub(crate) fn sched_now(&self, hal_now: fn() -> SchedTimePoint) -> SchedTimePoint {
        self.clock.now_in_turn(self.turn_now, hal_now)
    }

    /// Open a turn: latch the single [`clock`](Self::clock) reading that
    /// everything inside it uses, and return whether this call is the one
    /// that opened it. A call made inside an open turn changes nothing and
    /// returns `false`, so it does not close the outer turn early through
    /// [`close_turn`](Self::close_turn).
    ///
    /// Why a turn reads the clock once, and what reading it per statement did,
    /// is on `Engine::begin_turn`, which also moves the invoked sessions'
    /// clocks: that part needs the machine.
    #[inline(never)]
    pub(crate) fn open_turn(&mut self, hal_now: fn() -> SchedTimePoint) -> bool {
        if self.turn_now.is_some() {
            return false;
        }
        self.turn_now = Some(self.clock_read(hal_now));
        true
    }

    /// Close a turn [`open_turn`](Self::open_turn) opened: release the latch
    /// only if `opened`, so a nested entry point leaves its caller's turn open.
    #[inline]
    pub(crate) fn close_turn(&mut self, opened: bool) {
        if opened {
            self.turn_now = None;
        }
    }

    /// Count one macrostep [`Engine::step`] took on a machine whose delayed
    /// events only [`Engine::tick`] delivers, until a tick has run, and say so
    /// the first time. The caller asks only for a machine that has delayed
    /// sends — see [`EngineState::unattended_scheduler_steps`].
    #[inline(never)]
    pub(crate) fn note_unattended_step(&mut self) {
        if self.tick_has_run {
            return;
        }
        self.unattended_scheduler_steps = self.unattended_scheduler_steps.saturating_add(1);
        if self.unattended_scheduler_steps == 1 {
            log_event!(ENGINE_UNATTENDED_STEP);
        }
    }

    /// Record which reading the payload of `event`, just bound, was given: the
    /// one place the count of payloads that could not be read is kept.
    pub(crate) fn note_payload_reading(&mut self, event: EventId, reading: crate::PayloadReading) {
        // §scxml-B-2-8-1 is the clause the reading comes from, named in
        // prose rather than as a `§` citation: this method REPORTS the rung a
        // script engine chose, and a bound citation here would claim it
        // implements the clause. The ladder itself is where that claim belongs.
        if reading.is_undecodable() {
            self.undecodable_payloads = self.undecodable_payloads.saturating_add(1);
            self.last_undecodable_payload = Some(event);
        }
    }

    /// Point `current_state` at the atomic state the last targeted transition
    /// brought the machine into ([`Entered::current`]). A microstep of
    /// targetless transitions entered nothing and moves nothing.
    ///
    /// And record the top-level `<final>` the entry set entered as the run's
    /// end ([`Entered::ended_in`]), so "where did it end" is a fact the
    /// engine keeps rather than a reading of the configuration, decided once
    /// for every machine from the tables (docs/adr/0123).
    pub(crate) fn settle(&mut self, entered: Entered) {
        if let Some(current) = entered.current {
            self.current_state = current;
        }
        if let Some(ended_in) = entered.ended_in {
            self.main_loop.terminal_state = Some(ended_in);
        }
    }

    /// Publish a macrostep the main loop stopped short at
    /// [`MAX_MACROSTEP_MICROSTEPS`], from whichever branch of Appendix D's inner
    /// loop ran out of budget, naming the state the machine is standing in —
    /// on the walk that cannot end, rather than one the refused microstep would
    /// have entered.
    ///
    /// The report only. The bound is [`LoopState::macrostep_truncated`], which
    /// the loop sets itself in every profile: it is what stops the drain
    /// re-entering a chain it already refused — without it the engine spins.
    /// The counter and the state snapshot are what a host READS, and they are
    /// kept only with the `macrostep-diagnostics` feature, which `default`
    /// carries and a bare-metal crate asks for when it reads them (see this
    /// crate's Cargo.toml for why it is in `default`).
    #[cfg(feature = "macrostep-diagnostics")]
    pub(crate) fn record_truncated_macrostep(&mut self) {
        self.truncated_macrosteps = self.truncated_macrosteps.saturating_add(1);
        self.last_truncated_macrostep_state = Some(self.current_state);
        log_event!(
            ENGINE_MACROSTEP_TRUNCATED,
            U32(crate::log_seam::count(
                self.main_loop.max_microsteps_per_macrostep
            ))
        );
    }

    /// Record one external event this machine will never look at: the one place
    /// it is recorded, whether a door refused it before queueing or the loop
    /// that would have dequeued it ended.
    pub(crate) fn note_unseen_event(&mut self, event: EventId) {
        // §scxml-D-mainEventLoop: the loop that would have dequeued this has
        // ended, so the event is not "pending" — it is over.
        self.unseen_external_events = self.unseen_external_events.saturating_add(1);
        self.last_unseen_event = Some(event);
    }

    /// Say that a call was handed back with work still waiting: the count, and
    /// what it was still taking (`head`). The one place it is recorded, for the
    /// main loop's external drain and the scheduler's same-instant pops alike.
    /// The bound itself is the caller's; this is only the report, which waits
    /// for the `macrostep-diagnostics` feature.
    pub(crate) fn record_truncated_event_chain(&mut self, head: Option<EventId>) {
        #[cfg(feature = "macrostep-diagnostics")]
        {
            self.truncated_event_chains = self.truncated_event_chains.saturating_add(1);
            self.last_truncated_event = head;
        }
        #[cfg(not(feature = "macrostep-diagnostics"))]
        let _ = head;
    }
}

/// What [`MainLoop::bind_queued`] made of the event it took off a queue
/// (docs/adr/0086, section 4.2).
///
/// A door refuses only a delivery it lifts from the `data` wire, which a
/// `no_std` build does not carry: there the one variant is `Delivered`, and
/// matching it costs nothing in the loop every machine shares.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Bound {
    /// The event taken off the queue, bound as `_event`.
    Delivered(EventId),
    /// The `error.execution` a door took in a refused delivery's place, bound
    /// as `_event`.
    #[cfg(feature = "std")]
    InPlace(EventId),
    /// A delivery its door refused in a document that declares no
    /// `error.execution`: nothing is bound in its place.
    #[cfg(feature = "std")]
    Refused,
}

/// An event a hook took off a queue and bound as `_event`, as the loop offers
/// it to the configuration.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TakenEvent {
    event: EventId,
    /// Whether it is an `error.*` event the engine raised, which counts when
    /// it matches nothing: one taken off the internal queue, or the
    /// `error.execution` a door took in an external delivery's place.
    is_error: bool,
}

/// What [`Turn::take_external_event`] took off the external queue.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ExternalEvent {
    /// The queue was empty.
    Empty,
    /// An event was taken and refused before selection, with nothing taken in
    /// its place: a host-run invocation's late reply, or a delivery its door
    /// refused in a document that declares no `error.execution`. A `no_std`
    /// build has neither: it runs no host invocation and lifts no wire.
    #[cfg(feature = "std")]
    Refused,
    /// An event was taken and bound; the loop offers it to the configuration.
    Taken(TakenEvent),
}

/// The engine as the main event loop drives it: object-safe, so the loop is
/// one copy for every machine, and implemented once for each machine by
/// [`EngineHost`].
///
/// What is here is what only the machine can do: hand out its queues and the
/// engine's numbers, bind `_event` through its policy, start its invocations,
/// and point its current state. Taking events off the queues, counting what
/// became of them and ending the run are the loop's own, written once over
/// these (docs/adr/0068).
trait MainLoop {
    /// The same engine as Appendix D's procedures drive it.
    fn behaviour(&mut self) -> &mut dyn Behaviour;
    /// What the engine keeps as numbers, which the loop reads and writes itself.
    fn core(&mut self) -> &mut EngineCore;
    /// The internal queue's events, or the external queue's when `external`.
    fn queue(&mut self, external: bool) -> EventQueueMut<'_>;
    /// Bind `event` as the `_event` the guards of the coming selection read.
    fn bind_current_event(&mut self, event: EventId);
    /// Bind the event just taken off the internal queue, or the external one
    /// when `external`, through the machine's policy, with the typed payload
    /// queued with it; for an external event, after the preliminary
    /// `<finalize>` and autoforward step. What is bound is the event, or the
    /// `error.execution` its door took in its place, or nothing when the door
    /// refused it with nothing to take in its place ([`Bound`]).
    fn bind_queued(&mut self, queued: QueuedEvent, external: bool) -> Bound;
    /// Whether the external event just taken is one the machine takes: a
    /// host-run invocation's late reply is refused (§scxml-6.4).
    #[cfg(feature = "std")]
    fn admit_external(&mut self, queued: &QueuedEvent) -> bool;
    /// The external event just taken is done with, and a transition took it
    /// when `claimed`: a link's handle event it is, if any, is claimed or its
    /// instance closed (docs/adr/0111, D1). Only the `std` profile keeps a
    /// link table.
    #[cfg(feature = "std")]
    fn settle_link_claim(&mut self, claimed: bool);
    /// The event bound for the last selection is done with.
    fn end_event(&mut self);
    /// The payloads still queued on the external queue, dropped with its
    /// events when the run ends.
    fn drop_external_payloads(&mut self);
    /// Start the invocations of the states this macrostep entered.
    fn start_pending_invokes(&mut self);
    /// Apply what other threads posted to the engine's inbox (docs/adr/0084);
    /// only in a build that has one.
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    fn drain_inbox(&mut self);
    /// The run ended: the door's tables end every handle the machine still
    /// holds (docs/adr/0111, D3); only in a build that has an inbox.
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    fn end_host_handles(&mut self);
    /// Tell the transition observer, if one is set, each transition of
    /// `enabled` by its row of the emitted transition table (docs/adr/0089).
    #[cfg(feature = "transition-observer")]
    fn observe_transitions(&mut self, enabled: &[TransitionId]);
    /// Begin a step of the run's trace (docs/adr/0115, D4), which took `event`
    /// when it is an event step; nothing when no trace port is set.
    #[cfg(feature = "trace-port")]
    fn trace_begin(&mut self, kind: crate::trace_port::StepKind, event: Option<EventId>);
    /// The transitions of `enabled`, the step's microstep, by their rows.
    #[cfg(feature = "trace-port")]
    fn trace_fired(&mut self, enabled: &[TransitionId]);
    /// The step is over: tell the trace port it, with the configuration it left
    /// and, for a stop, the top-level `<final>` the run ended in.
    #[cfg(feature = "trace-port")]
    fn trace_end(&mut self);
}

impl<P: StatePolicy> MainLoop for EngineHost<'_, '_, P> {
    fn behaviour(&mut self) -> &mut dyn Behaviour {
        self
    }

    fn core(&mut self) -> &mut EngineCore {
        &mut self.engine.state.core
    }

    fn queue(&mut self, external: bool) -> EventQueueMut<'_> {
        if external {
            self.engine.state.external_queue.events()
        } else {
            self.engine.state.internal_queue.events()
        }
    }

    fn bind_current_event(&mut self, event: EventId) {
        self.engine
            .with_policy(|policy, engine| policy.bind_current_event(event, engine));
    }

    fn bind_queued(&mut self, queued: QueuedEvent, external: bool) -> Bound {
        // docs/adr/0111, D1: a link's handle event is known by the token it was
        // stamped with, and the one taken now is the one a transition claims.
        #[cfg(feature = "std")]
        if external {
            self.engine
                .state
                .take_link_claim(queued.metadata.host_invoke_token);
        }
        // docs/adr/0124: the event taken now is `_event` until the next one
        // is, so its data is what the hooks are handed from here: the data
        // lent with it, when it is the event `process_event_with` lent data
        // with, and the payload its queue handed over otherwise.
        let lent = if external { self.take_lent() } else { None };
        // A `no_std` build has no door that refuses: data a host lent past what
        // its schema holds is taken as a delivery that carries none, as such a
        // build takes any delivery its typed payload did not ride with
        // (docs/adr/0124, D2).
        #[cfg(not(feature = "std"))]
        let lent = crate::door::admitted_lent::<P>(lent);
        let (bound, payload) = self.engine.bind_queued(queued, external, lent);
        // The data lent is `_event.data` only where its door delivered it: one
        // refused, or replaced by the `error.execution` that says why, binds
        // the payload the queue handed over, as for a queued delivery.
        self.current = match (lent, bound) {
            (Some(data), Bound::Delivered(_)) => CurrentEventData::Lent(data),
            _ => CurrentEventData::Queued(payload),
        };
        // docs/adr/0111, D3: the machine took an end of a handle off its
        // queue, and the door's table of the handle's kind lets go of what
        // the end lets it.
        #[cfg(any(feature = "std", feature = "bounded-inbox"))]
        if let (true, Some(door)) = (
            external && matches!(bound, Bound::Delivered(_)),
            self.engine.state.host_handles,
        ) {
            if let Some((kind, end)) = P::host_handle_end(P::event_data(&self.current)) {
                door.taken(kind, &end);
            }
        }
        // docs/adr/0156, D17: the event step that takes a delivered event says
        // its data from the typed data every reader reads, the data a host lent
        // included, which no wire carries.
        #[cfg(feature = "trace-port")]
        if matches!(bound, Bound::Delivered(_)) {
            let data = P::trace_event_data(P::event_data(&self.current));
            self.engine.state.trace.taken_typed(data.as_deref());
        }
        bound
    }

    #[cfg(feature = "std")]
    fn admit_external(&mut self, queued: &QueuedEvent) -> bool {
        let admitted = self.engine.state.admit_external(queued);
        if !admitted {
            // Taken off the queue and never bound: a late reply refused here is
            // an event the turn has taken, and `_event` stays what it was. Were
            // it the lent one, its lend opens nothing (docs/adr/0124).
            let _ = self.take_lent();
        }
        admitted
    }

    #[cfg(feature = "std")]
    fn settle_link_claim(&mut self, claimed: bool) {
        self.engine.state.settle_link_claim(claimed);
    }

    fn end_event(&mut self) {
        self.engine.policy.clear_event_metadata();
    }

    fn drop_external_payloads(&mut self) {
        if core::mem::size_of::<(P::Payload, P::Principal)>() != 0 {
            while self.engine.state.external_queue.pop_carried().is_some() {}
        }
    }

    fn start_pending_invokes(&mut self) {
        if concepts::has_invoke_support::<P>() {
            self.engine
                .with_policy(|policy, engine| policy.execute_pending_invokes(engine));
        }
        // The host-run invocations a restore re-armed start here too: where
        // an invocation the document entered would have started, before the
        // external queue is touched (SCE Accepted Subset §2.15).
        #[cfg(feature = "std")]
        {
            let engine = &mut *self.engine;
            engine.state.start_restored_host_invokes(
                engine.policy.own_session_id(),
                engine.policy.own_incarnation(),
            );
        }
    }

    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    fn drain_inbox(&mut self) {
        self.engine.state.drain_inbox();
        // docs/adr/0111, D3: the drain made room, so the ends the door's
        // tables held for a full inbox are posted now, each before any later
        // end of its handle.
        if let Some(door) = self.engine.state.host_handles {
            door.flush();
        }
    }

    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    fn end_host_handles(&mut self) {
        if let Some(door) = self.engine.state.host_handles {
            door.end_run();
        }
    }

    #[cfg(feature = "transition-observer")]
    fn observe_transitions(&mut self, enabled: &[TransitionId]) {
        let Some(observer) = self.engine.state.transition_observer.as_mut() else {
            return;
        };
        for &transition in enabled {
            // The selection returns written transitions only, and every one of
            // them has a source; a row without one names nothing to tell.
            if let Some((source, index)) = P::TABLES.position_in_source(transition) {
                observer(crate::transition_observer::TransitionTaken {
                    source: P::state_of(source),
                    index,
                });
            }
        }
    }

    #[cfg(feature = "trace-port")]
    fn trace_begin(&mut self, kind: crate::trace_port::StepKind, event: Option<EventId>) {
        let event = event.map(|event| P::get_event_name(P::event_of(event)));
        self.engine.state.trace.begin(kind, event);
    }

    #[cfg(feature = "trace-port")]
    fn trace_fired(&mut self, enabled: &[TransitionId]) {
        let trace = &mut self.engine.state.trace;
        if !trace.is_open() {
            return;
        }
        for &transition in enabled {
            // The selection returns written transitions only, each with a
            // source, as the transition observer reads them (docs/adr/0089).
            if let Some((source, index)) = P::TABLES.position_in_source(transition) {
                trace.fired(P::get_state_name(P::state_of(source)), index);
            }
        }
    }

    #[cfg(feature = "trace-port")]
    fn trace_end(&mut self) {
        if !self.engine.state.trace.is_open() {
            return;
        }
        // docs/adr/0156, D17: the calls of the host the step made, as the host
        // tells them, and the variables it left, in the saved form.
        self.engine.with_policy(|policy, engine| {
            policy.told_calls(&mut |name: &'static str, arguments: Option<&str>| {
                engine.trace.called(name, arguments);
            });
        });
        let datamodel = self.engine.policy.trace_datamodel();
        let state = &mut self.engine.state;
        let configuration = state
            .run_store
            .view()
            .configuration()
            .iter()
            .map(|active| P::get_state_name(P::state_of(active)))
            .collect();
        let outcome = state
            .core
            .main_loop
            .terminal_state
            .map(|ended| P::get_state_name(P::state_of(ended)));
        state.trace.end(configuration, outcome, datamodel);
    }
}

/// §scxml-D-exitInterpreter, once per run: every state still active is exited,
/// and the run is over.
///
/// Out of line and over `&mut dyn MainLoop`, so the end of a run, whether the
/// main loop reached a top-level `<final>` or the host stopped the machine, is
/// one body for every machine (docs/adr/0135).
#[inline(never)]
fn exit_interpreter(host: &mut dyn MainLoop) {
    if host.core().interpreter_exited {
        return;
    }
    #[cfg(feature = "trace-port")]
    host.trace_begin(crate::trace_port::StepKind::Stop, None);
    microstep::exit_interpreter(host.behaviour());
    #[cfg(any(feature = "std", feature = "bounded-inbox"))]
    host.end_host_handles();
    let core = host.core();
    core.interpreter_exited = true;
    core.main_loop.is_running = false;
    #[cfg(feature = "trace-port")]
    host.trace_end();
}

/// One call of the main event loop: the engine it drives, the document it
/// reads, and the buffers the call lends every microstep it takes. Held by
/// the procedures below through one pointer, so what they share is not handed
/// from call to call.
///
/// Not generic: the engine is a trait object and the document its tables, so
/// the program compiles the loop once whatever number of machines it holds,
/// and each reaches the procedures its document needs through the tables'
/// walk (docs/adr/0064, docs/adr/0135).
struct Turn<'a> {
    host: &'a mut dyn MainLoop,
    tables: &'static DocumentTables<'static>,
    enabled: microstep::SliceVec<'a, TransitionId>,
    scratch: microstep::Scratch<'a>,
}

impl Turn<'_> {
    /// One turn: the entry into the initial configuration first when
    /// `initial`, then the main event loop.
    ///
    /// Out of line, so it is one body that every machine's `run_turn` calls
    /// and not inlined into the only caller an image of one machine has, where
    /// a second machine would then bring a second copy (docs/adr/0135).
    ///
    /// `reactive` is the machine's [`StatePolicy::REACTIVE_TURN`]
    /// (docs/adr/0148): for a machine of the reactive class the steps of the
    /// loop that complete a macrostep and start invocations have nothing to do,
    /// and they are skipped, so each pass takes one external event and its one
    /// microstep. Every caller hands a constant, so a program whose machines
    /// all hand the same one has the other branch folded away by the compiler.
    #[inline(never)]
    fn run(&mut self, initial: bool, reactive: bool) {
        if initial {
            self.enter_initial_configuration();
        }
        // §scxml-D-mainEventLoop: hand over to the outer loop. The macrostep
        // completes on eventless transitions and internal events, then the
        // invokes for the states just entered run, and only then is anything
        // taken off the external queue — so an `autoforward` child is live for
        // every event `<onentry>` queued on the way in.
        self.run_main_event_loop(reactive);
    }

    /// §scxml-D-interpret: enterStates([doc.initialTransition]) — the
    /// document's own initial transition, whose source is the `<scxml>`
    /// element, entered by the same procedure every microstep enters by. It
    /// may name several states and a `<history>`, so it is a target list, not a
    /// leaf to walk down to. The configuration starts empty.
    fn enter_initial_configuration(&mut self) {
        self.host.behaviour().store().configuration().clear();
        #[cfg(feature = "trace-port")]
        self.host
            .trace_begin(crate::trace_port::StepKind::Start, None);
        let entered = microstep::enter_initial_configuration(
            self.tables,
            self.host.behaviour(),
            self.scratch.reborrow(),
        );
        self.host.core().settle(entered);
        #[cfg(feature = "trace-port")]
        self.host.trace_end();
    }

    /// §scxml-D-mainEventLoop, for any machine: complete the macrostep, start
    /// the invocations it entered, take one external event, and again, until
    /// the run ends, the external queue is empty, or the call's budget of
    /// external events is spent.
    fn run_main_event_loop(&mut self, reactive: bool) {
        // External events this invocation has taken off the queue, against
        // `max_external_events_per_call`. A local, because the budget is one
        // invocation's: a cut leaves the queue as it is and the next invocation
        // gets a budget of its own (ARCHITECTURE.md "External-Event Budget").
        let mut taken: u32 = 0;
        loop {
            // §scxml-D-mainEventLoop: complete the macrostep on eventless
            // transitions and internal events alone. A machine of the reactive
            // class has neither (docs/adr/0148).
            if !reactive {
                self.complete_macrostep();
            }
            debug_assert!(
                !reactive || !self.host.queue(false).has_events(),
                "a machine of the reactive class raised an internal event: its internal queue bound is wrong"
            );

            if !self.loop_state().goes_on() {
                // §scxml-D-mainEventLoop ends here, and whatever the host put
                // on the external queue ends with it. That is the clause: a
                // machine that has reached a top-level final state exits the
                // interpreter, and events that arrive afterwards are not
                // processed. Saying nothing about it is not the clause.
                //
                // The host cannot tell this outcome from the two it already
                // has. `discarded_external_events` counts an event that WAS
                // dequeued and matched nothing; a guard that evaluated false
                // leaves no count at all. All three leave the configuration
                // alone, so "I sent it and nothing happened" has three
                // explanations and the host could distinguish none of them —
                // measured 2026-08-22 against a consumer that spent four
                // attempts rewriting a guard that was never evaluated.
                //
                // §scxml-D-exitInterpreter: the loop is over because the run
                // entered a top-level final, so every state still active is
                // exited now — before the completion callback tells a parent.
                self.end_run();
                break;
            }

            // §scxml-6.4: invokes for states entered during this macrostep. A
            // machine of the reactive class invokes nothing, and its internal
            // queue is proven empty (docs/adr/0148).
            if !reactive {
                self.host.start_pending_invokes();

                // §scxml-D-mainEventLoop: invoking may have raised internal error
                // events (and a child that completed synchronously may already
                // have raised `done.invoke`); handle them before touching the
                // external queue.
                //
                // Not when this macrostep was already stopped at the ceiling: the
                // queue is non-empty *because* the drain refused it, so looping
                // back is a spin that takes no microstep, logs nothing, and never
                // ends. Falling through to the external dequeue instead is what
                // keeps a machine inside an endless chain reachable at all — the
                // event that rescues it is on that queue, and the clause's
                // internal-first priority would otherwise hold it behind a chain
                // that never ends.
                if !self.loop_state().macrostep_truncated && self.host.queue(false).has_events() {
                    continue;
                }
            }

            // docs/adr/0084: the macrostep is complete, and this is the point
            // before the external queue is consulted. What other threads
            // posted since the last boundary is applied here, in the order the
            // inbox took it, so an event it carries joins the external queue
            // behind what this macrostep queued. Every input is applied by a
            // call that queues on the external queue alone, so nothing it does
            // comes before the internal queue checked above. A build with no
            // inbox has nothing posted to apply.
            #[cfg(any(feature = "std", feature = "bounded-inbox"))]
            self.host.drain_inbox();

            if !self.host.queue(true).has_events() {
                break;
            }
            // Every macrostep this loop runs ends, so `MAX_MACROSTEP_MICROSTEPS`
            // bounds none of this: a machine that sends itself an external event
            // on every one never empties the queue. Past the budget the queue is
            // left exactly as it is and the call hands back, counted.
            if taken >= self.loop_state().max_external_events_per_call {
                #[cfg(feature = "macrostep-diagnostics")]
                self.report_truncated_event_chain();
                break;
            }
            taken += 1;
            match self.take_external_event() {
                ExternalEvent::Empty => break,
                #[cfg(feature = "std")]
                ExternalEvent::Refused => {}
                ExternalEvent::Taken(event) => {
                    #[cfg(feature = "trace-port")]
                    self.host
                        .trace_begin(crate::trace_port::StepKind::External, Some(event.event));
                    let outcome = self.take_event(event.event);
                    #[cfg(feature = "trace-port")]
                    self.host.trace_end();
                    self.end_external_event(event, outcome);
                }
            }
        }
    }

    /// §scxml-D-mainEventLoop's inner loop: take microsteps on eventless
    /// transitions and internal events until nothing is enabled by NULL and the
    /// internal queue is empty — the stable configuration a macrostep ends in —
    /// or until the macrostep's budget is spent.
    ///
    /// ```text
    /// while running and not macrostepDone:
    ///     enabledTransitions = selectEventlessTransitions()
    ///     if enabledTransitions.isEmpty():
    ///         if internalQueue.isEmpty():
    ///             macrostepDone = true
    ///         else:
    ///             internalEvent = internalQueue.dequeue()
    ///             datamodel["_event"] = internalEvent
    ///             enabledTransitions = selectTransitions(internalEvent)
    ///     if not enabledTransitions.isEmpty():
    ///         microstep(enabledTransitions.toList())
    /// ```
    ///
    /// Eventless transitions are selected again after EVERY microstep, whatever
    /// took it. A targetless transition that only ran content can enable one as
    /// surely as a transition that entered a state, and the internal event
    /// queued behind it waits until that has been asked.
    ///
    /// One budget for both branches — see [`MAX_MACROSTEP_MICROSTEPS`]. A
    /// `<raise>` answered by a transition that raises again is a macrostep that
    /// never ends, exactly as a cyclic eventless transition is; until
    /// 2026-08-20 the internal branch had no ceiling in any of the seven
    /// engines here, so that document did not return at all.
    fn complete_macrostep(&mut self) {
        // §scxml-D-enterStates sets `running = false` on entering a top-level
        // `<final>`; this engine keeps `is_running` for the host's `stop()` and
        // the final it entered for the other half.
        loop {
            let state = self.loop_state();
            if !state.goes_on() || state.macrostep_truncated {
                return;
            }
            match self.take_eventless_transitions() {
                Eventless::Taken => continue,
                Eventless::Refused => return,
                Eventless::NoneEnabled => {}
            }

            if !self.host.queue(false).has_events() {
                // The queue emptied, so the chain — refused or merely finished —
                // is over. A machine whose next macrostep starts a new one
                // starts it from zero, and the count of what was refused stays
                // where the host reads it.
                self.loop_state().error_cascade_depth = 0;
                return;
            }
            if self.refuse_spent_macrostep() {
                // Work is still queued one microstep past the budget. Refuse the
                // microstep rather than take it: the event stays on the queue,
                // which is where the next macrostep will find it.
                return;
            }
            let Some(event) = self.take_internal_event() else {
                return;
            };
            #[cfg(feature = "trace-port")]
            self.host
                .trace_begin(crate::trace_port::StepKind::Internal, Some(event.event));
            let outcome = self.take_event(event.event);
            #[cfg(feature = "trace-port")]
            self.host.trace_end();
            if outcome == EventOutcome::Taken {
                // Appendix D: the loop turn that selects nothing takes no
                // microstep, so it spends no budget. Only a turn that answered
                // the event moved the machine, and only those are what a
                // ceiling on microsteps can be counted in.
                self.loop_state().macrostep_microsteps_taken += 1;
            }
            self.end_internal_event(event, outcome);
        }
    }

    /// With this macrostep's budget of microsteps spent, stop
    /// it, say so, and answer `true`: the next microstep must not be taken.
    ///
    /// The one place a macrostep is refused, for both branches of the inner loop,
    /// for the reason the budget is one number: a host reads a macrostep that did
    /// not reach a stable configuration, and the branch it died in is a detail of
    /// the document.
    fn refuse_spent_macrostep(&mut self) -> bool {
        let state = self.loop_state();
        if state.macrostep_microsteps_taken < state.max_microsteps_per_macrostep {
            return false;
        }
        state.macrostep_truncated = true;
        #[cfg(feature = "macrostep-diagnostics")]
        self.host.core().record_truncated_macrostep();
        true
    }

    /// §scxml-D-mainEventLoop: one turn of the inner loop on eventless
    /// transitions — select them, and take the microstep they select unless the
    /// macrostep's budget is spent.
    fn take_eventless_transitions(&mut self) -> Eventless {
        let null_event = self.tables.null_event;
        self.select_transitions(null_event);
        if self.enabled.is_empty() {
            return Eventless::NoneEnabled;
        }
        if self.refuse_spent_macrostep() {
            // The chain is still going one microstep past the budget, so this is
            // the case the specification calls a macrostep that does not
            // terminate. Refuse the microstep rather than take it, and publish
            // the refusal: the configuration left behind is not a stable one and
            // only the count says so.
            return Eventless::Refused;
        }
        self.loop_state().macrostep_microsteps_taken += 1;
        #[cfg(feature = "trace-port")]
        self.host
            .trace_begin(crate::trace_port::StepKind::Eventless, None);
        self.take_microstep();
        #[cfg(feature = "trace-port")]
        self.host.trace_end();
        Eventless::Taken
    }

    /// Appendix D's selectTransitions, or its selectEventlessTransitions for the
    /// null event: the optimal enabled transition set, in selection order, left in
    /// `enabled`.
    fn select_transitions(&mut self, event: EventId) {
        // §scxml-5.10: the event whose transitions are about to be selected is
        // the `_event` their guards read — bound before the first guard runs.
        self.host.bind_current_event(event);
        microstep::select_transitions(
            self.tables,
            self.host.behaviour(),
            event,
            &mut self.enabled,
            self.scratch.reborrow(),
        );
    }

    /// Appendix D's microstep over the enabled set, and the current state it
    /// leaves the machine in.
    fn take_microstep(&mut self) {
        // docs/adr/0089: the selected set, before the first exit, each
        // transition once and in selection order, as the Python engine tells it.
        #[cfg(feature = "transition-observer")]
        self.host.observe_transitions(&self.enabled);
        // docs/adr/0115, D4: the rows the traced step takes, in selection order.
        #[cfg(feature = "trace-port")]
        self.host.trace_fired(&self.enabled);
        let entered = microstep::microstep(
            self.tables,
            self.host.behaviour(),
            &self.enabled,
            self.scratch.reborrow(),
        );
        self.host.core().settle(entered);
    }

    /// What the main loop decides on.
    #[inline]
    fn loop_state(&mut self) -> &mut LoopState {
        &mut self.host.core().main_loop
    }

    /// §scxml-D-mainEventLoop: take one event off the internal queue and bind it
    /// as `_event`; the loop selects and takes the microstep it selects, then
    /// hands the outcome to [`end_internal_event`](Self::end_internal_event).
    /// `None` when the queue is empty.
    fn take_internal_event(&mut self) -> Option<TakenEvent> {
        // A delivery its door refused with nothing to take in its place is
        // gone, and the next event is taken: it took no microstep and moved
        // nothing, so the eventless selection and the budget asked before it
        // would answer as they did (docs/adr/0086, section 4.2). A `no_std`
        // build lifts no wire, so its door refuses nothing: the first event
        // popped is the one taken.
        #[cfg(feature = "std")]
        let event = loop {
            let queued = self.host.queue(false).pop()?;
            // §scxml-5.10.1: this event came off the internal queue.
            self.host.core().current_event_from_external_queue = false;
            match self.host.bind_queued(queued, false) {
                Bound::Delivered(event) | Bound::InPlace(event) => break event,
                Bound::Refused => {}
            }
        };
        #[cfg(not(feature = "std"))]
        let event = {
            let queued = self.host.queue(false).pop()?;
            // §scxml-5.10.1: this event came off the internal queue.
            self.host.core().current_event_from_external_queue = false;
            let Bound::Delivered(event) = self.host.bind_queued(queued, false);
            event
        };
        // §scxml-3.12.2: the processor raises `error.*` into this queue and
        // the clause says they "are ignored if no transition is found that
        // matches them". Ignoring them is the clause; staying silent about
        // it is not. `discarded_external_events` deliberately stops at the
        // external queue because an unmatched `<raise>` has both ends
        // inside the document — but the sender of an error event is this
        // engine, so that reasoning does not reach it. The host never wrote
        // the document, cannot see the failure in the configuration, and is
        // the only party able to act on it.
        //
        // An error raised from here on is raised *by an error handler*,
        // which is the one situation the engine cannot leave to the
        // document: the handler that failed is the same one that will
        // answer the failure. The flag is what `raise` reads to tell that
        // apart from a first failure, and it is cleared before anything
        // else can run so a chain cannot be attributed to the wrong event.
        //
        // The chain is not ended by the drain doing something else. An
        // earlier draft reset the depth on every non-error event, which
        // reads as the careful choice and is the opposite: a handler that
        // raises its own event before failing — a document that logs, then
        // fails, which is most of them — leaves the queue alternating
        // `tick, error, tick, error…`, and each `tick` put the ceiling
        // back out of reach. The count needs no such guard, because it
        // only ever rises while an error handler is running.
        let is_error = self.tables.is_error_event(event);
        self.host.core().handling_error_event = is_error;
        Some(TakenEvent { event, is_error })
    }

    /// What the internal event [`take_internal_event`](Self::take_internal_event)
    /// bound came to, once the loop has offered it to the configuration. The
    /// microstep it took, if any, the loop has already counted against the
    /// macrostep's budget.
    fn end_internal_event(&mut self, taken: TakenEvent, outcome: EventOutcome) {
        let core = self.host.core();
        core.handling_error_event = false;
        if outcome == EventOutcome::Discarded && taken.is_error {
            core.unhandled_error_events = core.unhandled_error_events.saturating_add(1);
            core.last_unhandled_error = Some(taken.event);
            log_event!(ENGINE_ERROR_UNHANDLED);
        }
        self.host.end_event();
    }

    /// §scxml-D-mainEventLoop: take exactly one event off the external queue,
    /// run the preliminary `<finalize>` / autoforward step against it and bind
    /// it as `_event`; the loop then selects transitions and hands the outcome
    /// to [`end_external_event`](Self::end_external_event).
    ///
    /// One event, not a drain: Appendix D returns to the top of the outer loop
    /// after each external event, so a state entered by this event's
    /// transition gets its invokes started before the next one is dequeued.
    fn take_external_event(&mut self) -> ExternalEvent {
        let Some(queued) = self.host.queue(true).pop() else {
            return ExternalEvent::Empty;
        };
        #[cfg(feature = "std")]
        if !self.host.admit_external(&queued) {
            return ExternalEvent::Refused;
        }
        // §scxml-D-mainEventLoop: taking an event off the external queue is
        // where a macrostep begins, so it is where the previous one's ceiling
        // stops applying. A machine left inside an endless chain gets a full
        // budget for each event it is given, and each refusal is counted
        // separately — which is what tells a host that spins once from one
        // that spins on everything.
        //
        // Here and not at the entry to the loop above, which reads like the
        // more general boundary and is not one: a machine whose chain was
        // refused would spend a whole budget re-walking it before it ever
        // looked at the event the host sent to get it out. The refused events
        // stay queued either way — this is where the budget that drains them
        // comes back.
        let core = self.host.core();
        core.main_loop.macrostep_truncated = false;
        core.main_loop.macrostep_microsteps_taken = 0;
        // §scxml-5.10.1: this event came off the external queue.
        core.current_event_from_external_queue = true;
        #[cfg(feature = "std")]
        let delivered = queued.event;
        #[cfg(feature = "std")]
        let taken = match self.host.bind_queued(queued, true) {
            Bound::Delivered(event) => TakenEvent {
                event,
                is_error: false,
            },
            Bound::InPlace(event) => {
                // The `error.execution` a door took in a refused delivery's
                // place is the engine's own error, not an external event.
                let core = self.host.core();
                core.current_event_from_external_queue = false;
                // An error raised while it is answered is raised by an error
                // handler, as for one taken off the internal queue.
                core.handling_error_event = true;
                TakenEvent {
                    event,
                    is_error: true,
                }
            }
            Bound::Refused => {
                // A delivery its door refused in a document that declares no
                // `error.execution` has nothing taken in its place, and is not
                // dropped unseen: it is counted as a discarded external event,
                // the hook every lane shares for an external event that moved
                // nothing (docs/adr/0086, section 4.2).
                self.record_discarded(delivered);
                log_event!(ENGINE_EXTERNAL_REFUSED);
                self.host.settle_link_claim(false);
                return ExternalEvent::Refused;
            }
        };
        // A `no_std` build lifts no wire, so its door refuses nothing.
        #[cfg(not(feature = "std"))]
        let Bound::Delivered(event) = self.host.bind_queued(queued, true);
        #[cfg(not(feature = "std"))]
        let taken = TakenEvent {
            event,
            is_error: false,
        };
        ExternalEvent::Taken(taken)
    }

    /// What the external event [`take_external_event`](Self::take_external_event)
    /// bound came to.
    ///
    /// §scxml-3.1.2: "If no transition matches in any state, the event is
    /// discarded." Discarding it is the rule; being unable to say so is not
    /// part of the rule. The host that put this event on the queue is the one
    /// party that cannot see the outcome — a discard leaves the configuration
    /// exactly as a self transition does — and it is the party that got the
    /// event wrong. Recorded on the external queue only: an internal `<raise>`
    /// that matches nothing is the document's own business, and both ends of
    /// it are in the document.
    ///
    /// The `error.execution` a door took in a refused delivery's place is the
    /// engine's own error, and is answered as one off the internal queue is.
    fn end_external_event(&mut self, taken: TakenEvent, outcome: EventOutcome) {
        // docs/adr/0111, D1: the handle a link's event carried is claimed only
        // by a transition that took that event; the `error.execution` its door
        // took in its place claims nothing.
        #[cfg(feature = "std")]
        self.host
            .settle_link_claim(!taken.is_error && outcome == EventOutcome::Taken);
        #[cfg(feature = "std")]
        if taken.is_error {
            self.end_internal_event(taken, outcome);
            return;
        }
        if outcome == EventOutcome::Discarded {
            self.record_discarded(taken.event);
            log_event!(ENGINE_EXTERNAL_DISCARDED);
        }
        self.host.end_event();
    }

    /// Count `event` as an external event this engine took and that moved
    /// nothing, and name it the last one: one no transition matched, or one
    /// its door refused with nothing to take in its place.
    fn record_discarded(&mut self, event: EventId) {
        let core = self.host.core();
        core.discarded_external_events = core.discarded_external_events.saturating_add(1);
        core.last_discarded_event = Some(event);
    }

    /// The loop is over. What the host put on the external queue is counted
    /// as never looked at and dropped, and the interpreter is exited if the run
    /// ended in a top-level `<final>`.
    ///
    /// Drained rather than left in place so each event is counted exactly once:
    /// a host that keeps calling `step()` on a halted machine would otherwise
    /// re-count the same queue on every call, and a count that grows while
    /// nothing arrives is a count nobody can use.
    ///
    /// The inbox is drained first (docs/adr/0084): this is the boundary the
    /// owner reached, and what another thread posted is applied here as the
    /// direct call made now would be, so an event posted to a machine whose run
    /// is over is counted with the rest and not held unseen.
    fn end_run(&mut self) {
        #[cfg(any(feature = "std", feature = "bounded-inbox"))]
        self.host.drain_inbox();
        while let Some(queued) = self.host.queue(true).pop() {
            self.host.core().note_unseen_event(queued.event);
        }
        self.host.drop_external_payloads();
        if self.loop_state().terminal_state.is_some() {
            exit_interpreter(&mut *self.host);
        }
    }

    /// Say that the call is handed back with external events still queued: the
    /// count, and the event at the head of the queue. The bound itself is the
    /// caller's; this is only the report.
    #[cfg(feature = "macrostep-diagnostics")]
    fn report_truncated_event_chain(&mut self) {
        let head = self.host.queue(true).front().map(|queued| queued.event);
        self.host.core().record_truncated_event_chain(head);
    }

    /// Offer one event to the configuration and take the microstep it selects.
    ///
    /// Out of line: the loop offers an internal event and an external one in
    /// two places, and each would otherwise carry its own copy of the
    /// selection's call and of the microstep's.
    #[inline(never)]
    fn take_event(&mut self, event: EventId) -> EventOutcome {
        self.select_transitions(event);
        if self.enabled.is_empty() {
            return EventOutcome::Discarded;
        }
        self.take_microstep();
        EventOutcome::Taken
    }
}
