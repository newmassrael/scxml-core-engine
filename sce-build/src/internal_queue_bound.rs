// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How deep a Rust machine's internal event queue must be, proven from its
//! document (docs/adr/0076).
//!
//! The internal queue holds only what the machine raises for itself during a
//! macrostep, so the most it can hold follows from the document, where the
//! external queue's depth is the host's statement. A push past a bare-metal
//! queue's depth stops the program, so the number this module gives is a
//! claim that must hold for every run: an undercount stops a machine. Where
//! the claim cannot be made from what the model says, the answer is
//! [`InternalQueueBound::NotProven`] with the reason, and the queue takes the
//! external rule.
//!
//! # The bound
//!
//! Each block of executable content (an `<onentry>`, an `<onexit>`, a
//! transition's content, an `<initial>` transition's content, a `<history>`
//! default transition's content) is counted for the most internal events one
//! run of it can enqueue. `R`, the most one microstep can enqueue, is the sum
//! over the blocks (each runs at most once in a microstep, since the exit set,
//! the transition set and the entry set are sets), the `done.state` events and
//! the `<donedata>` errors entering states can raise, and what the start of a
//! macrostep can raise before its first microstep (see below; adding it to `R`
//! rather than once is an overcount, never an undercount). Then:
//!
//! - `R == 0`: nothing reaches the internal queue, and its depth is `0`;
//! - when a dequeued internal event puts nothing more on the queue, and,
//!   besides, every eventless transition has a target, reads no `_event` in
//!   its condition and no chain of them can return to itself, at most `1 + D`
//!   microsteps run before the first internal dequeue, `D` being the most
//!   eventless transitions one chain of microsteps can take, and the bound is
//!   `R x (1 + D)`;
//! - when a dequeued internal event starts a microstep that enqueues at most
//!   `r` more, and the events those raise lead along chains of at most `L`
//!   such events and never back to one before them (a `done.state` event
//!   whose transition enters another `<final>`, whose own `done.state` event
//!   is the next), the bound is `R x (1 + D) x H`, where `H`, what one
//!   event of the first generation and its chains hold at once, is at most
//!   `r^L` and less where a chain's links fan out less than `r` (see below);
//! - otherwise nothing is proven.
//!
//! A dequeued internal event puts nothing more on the queue in two cases.
//! When no transition's event descriptor matches an event the internal queue
//! can hold, it takes no microstep. When every transition that matches one
//! starts a microstep that enqueues nothing, no eventless microstep, which
//! can follow it, enqueues anything, and no guard of a transition with an
//! event can fail, its microstep and the eventless ones after it add nothing.
//! A microstep is judged by the content it can run: the transition's own; the
//! `<onexit>` of every state below the transition's domain, any of which can
//! be active and exited; and the `<onentry>`, `<initial>` and `<history>`
//! default content, the `done.state` events and the `<donedata>` errors only
//! of the states it can enter (`Tree::entered`: its targets and the states
//! up to the domain, what lies below a target, which a default entry or a
//! history's record can enter, and every region of a `<parallel>` among
//! them). A state below the domain that the microstep only exits runs none of
//! its entry content. Both sets hold Appendix D's exit and entry sets, so the
//! count can only overcount.
//!
//! Where a dequeued event's microstep enqueues more, under the same two
//! conditions on the eventless microsteps and the guards, the queue is still
//! bounded when what the internal events raise cannot return to an event
//! before it. Call an event raised by a microstep before the first dequeue
//! one of the first generation, and one raised by the microstep a dequeued
//! event of generation `k` starts one of generation `k + 1`. A microstep a
//! dequeued event starts enqueues at most `r` (summed over every transition
//! that takes that event), so a generation is at most `r` times the one
//! before; an event of generation `k` that raises more is the start of a
//! chain of `k + 1` events each raised by the one before, so no generation
//! past `L`, the longest such chain, raises anything. The queue holds at most
//! `R x (1 + D)` at the first dequeue, and each dequeue then adds at most
//! `r - 1`, only for the events of the generations before `L`, which number
//! at most `R x (1 + D) x (1 + r + ... + r^(L - 1))`: together at most
//! `R x (1 + D) x r^L`. A chain that can return to an event before it has no
//! `L`, and nothing is proven.
//!
//! The same is counted along each chain, link by link (`Chains`): an event
//! of the first generation and what its chains raise hold at most `H` on the
//! queue at once, the most product of the fan-outs along one chain, which is
//! `r^L` only where every link of the longest chain fans out `r`. The bound
//! takes `R x (1 + D) x H`, `H` never more than `r^L`. What it bounds is
//! what the queue holds at once, which a bare-metal queue counts in 16 bits,
//! and so is held to 65535; what a macrostep takes in all, every generation
//! of it (`MacrostepLength`), is more, and is no slot count.
//!
//! A chain is followed by the transitions that take its events, each only
//! where its state can be active when the event is dequeued: the states a
//! microstep leaves are carried along the chain, with every state the events
//! queued before the next, and the eventless transitions, can enter. An event
//! the transition that raised it leaves no state to take ends its chain, so a
//! handler of an error that leaves the failing state for one the macrostep
//! never leaves again raises its error once, where it was read as raising it
//! without end.
//!
//! Two eventless transitions follow one another when the source of the second
//! can be in the configuration with a target of the first: an ancestor or a
//! descendant of it, or a state in another region of a `<parallel>` above
//! both. That last case is why a `<parallel>` whose regions each take an
//! eventless transition is not proven: either region's can follow the other's,
//! since a condition the one's content makes true can enable the other's on
//! the next microstep.
//!
//! # Where an internal event comes from
//!
//! `Engine::raise` in `backends/rust/runtime/src/engine.rs` is the only code
//! that puts an event on the internal queue. Every caller is listed here with
//! the construct that causes it, the runtime profile that reaches it, and how
//! this analysis counts it. A new caller belongs in this list and in the walk
//! below, or in the refusals that make the bound not proven.
//!
//! The generated code (`tools/codegen/templates/rust`), each `engine.raise_event(`,
//! `engine.raise_with(` and `engine.raise_platform_error` (`_for_send`), which
//! build the event in a call of their own and queue it through `Engine::raise`:
//!
//! - `actions/raise.rs.jinja2`: `<raise>`, its event; both profiles. One.
//! - `actions/send.rs.jinja2`: a `<send>` to `#_internal`, its event, at once,
//!   or, delayed, when it comes due (`EngineState::schedule_internal_as`, both
//!   profiles; see the drains below); a computed `targetexpr` handed to
//!   `Engine::send_to_target` (std), its event when the target is `#_internal`;
//!   `error.execution` for an argument that cannot be evaluated or a type,
//!   target or delay refused, and for a `<param>` whose value cannot be
//!   computed under `sce-static`, which discards the message and ends the block
//!   (docs/adr/0167, D1); once more for a `<param>` a script engine cannot read
//!   or a `<content expr>` that fails, the message still going before the block
//!   ends; `error.communication` for a target nothing answers at (`#_parent`
//!   under `no_std`). Counted as its delivery (its event, or the error of a
//!   refusal or of a delivery nothing answers) with one for each such `<param>`
//!   and content before it, or one for an argument that stops it. A delayed send to anything
//!   but this session's external queue is not proven: it is delivered after
//!   the macrostep that made it. An internal send whose event name is computed
//!   is not proven: it can raise any event the document names.
//! - `actions/assign.rs.jinja2`, `actions/log.rs.jinja2`,
//!   `actions/sce_append.rs.jinja2` through `actions/_native_statement.rs.jinja2`:
//!   `error.execution` for a statement the static lowering marks
//!   `native_fails` ([`Action::statement_can_fail`]), which ends the block;
//!   both profiles. One per block at most, since the first error ends it. The
//!   lowering marks exactly the statements the build did not prove total
//!   (docs/adr/0133): one whose every operation and store the declared types
//!   prove cannot fail has no error path, and is counted as raising nothing.
//! - `actions/cancel.rs.jinja2`: `error.execution` for a `native_sendid_fails`
//!   id, ending the block. Counted as a statement that fails.
//! - `actions/if.rs.jinja2`: `error.execution` for each condition that fails
//!   (`native_cond_fails`, raised by the lowered condition); the chain goes on
//!   to the next branch and the block ends after it. Counted as one for each
//!   such condition before the branch taken, with the branch.
//! - `actions/foreach.rs.jinja2`: the native loop raises nothing of its own;
//!   its body runs once per item, at most as many times as the `list<T>[N]`
//!   variable it walks declares, so a body that enqueues is counted `N` times
//!   (a nested loop multiplies), and over a list whose bound the model does not
//!   state it is not proven; a body's error ends the block and is counted once,
//!   after the passes before it.
//! - `actions/native_action.rs.jinja2` (the call `forge::native_action`
//!   renders): `error.execution` when an argument fails or the payload it reads
//!   was not delivered, and only when the model declares that event; the call
//!   is refused and the block ends (docs/adr/0167, D4). Counted as a statement
//!   that fails, one per block at most, so a loop of them raises one however
//!   many passes it makes; one with no argument is a bare host call
//!   (`forge::native_action`, `CallRendering::lower`) and raises nothing. In
//!   a statechart that imports a seam, an action is a call of an operation of
//!   one, which raises `error.seam.contract` or `error.seam.timeout` when it
//!   breaks the operation's contract, and ends the block: counted as one
//!   statement that fails, with arguments or without.
//! - `entry_exit_actions.rs.jinja2`: `done.state.<parent>` on entering a
//!   `<final>` whose parent is a state, and `done.state.<grandparent>` when the
//!   `<parallel>` above it completes; `error.execution` for each `<donedata>`
//!   `<param>` and content that cannot be computed. Counted as one for each
//!   compound state with a `<final>` child, and one plus one for each `<final>`
//!   child for each `<parallel>`: a compound enters one child in a microstep,
//!   a `<parallel>` completes once in it, and each of its own `<final>`
//!   children raises for it.
//! - `process_transition.rs.jinja2`: a guard that fails (`native_guard_fails`)
//!   raises `error.execution` each time a selection evaluates it. A guard of an
//!   eventless transition is evaluated again after every internal dequeue, so
//!   one that can fail is not proven; a guard of a transition with an event is
//!   evaluated only for the event that starts a macrostep (where a transition
//!   takes an internal event, none of these guards can fail), at most once for
//!   each atomic state of the configuration, and is counted that many times.
//! - `datamodel_macros.rs.jinja2`, `scriptengine_helpers.rs.jinja2` and the
//!   script-engine arms of the statements above: std only. A document a script
//!   engine evaluates is not proven: any expression can fail, in its data
//!   bindings, its `<donedata>` and every guard.
//! - `invoke_methods.rs.jinja2`, `invoke_macros.rs.jinja2`,
//!   `param_macros.rs.jinja2`: std only. A local `<invoke type="scxml">`
//!   raises `error.execution` as it starts, at the end of the macrostep that
//!   entered its state: one for each argument the static lowering did not prove
//!   computed (the child still starts), and one when its child runs a script
//!   engine whose start fails. Counted with what the start of a macrostep can
//!   raise before its first microstep, since the main event loop takes them
//!   before it looks at the external queue (docs/adr/0168, stage 2, step 5).
//!   An `idlocation` the static lowering wrote is a write the variable is
//!   proven to hold, and raises nothing; one a script engine evaluates is
//!   counted with the entry of its state. What the child sends `#_parent`, its
//!   `done.invoke` and an `autoforward` copy reach an external queue and are
//!   not counted. Any other invocation is not proven: a hybrid one, a host-run
//!   one, a Mesh request or peer and one of an unsupported type raise their
//!   errors in ways this bound does not count, and a `<finalize>` body runs
//!   before the event it forwards.
//!
//! The bare-metal drain of the delayed-send queue, `Engine::tick` under
//! `no_std`: a delayed `<send>` to `#_internal` at the end of its delay, its
//! event (not proven, above).
//!
//! The engine's own callers, all std only:
//!
//! - `send_named_internal`: a `<send target="#_internal">` with a computed name
//!   (not proven, above); delayed, it waits for `deliver_routed`.
//! - `send_to_target`: a computed target that is `#_internal` (counted with the
//!   send).
//! - `deliver_routed`: a delayed routed send at the end of its delay, its event
//!   or `error.communication` (not proven, above).
//! - `perform_deferred_host_send`: a delayed host-served send, `error.execution`
//!   (not proven, above).
//! - `refuse_unserved_http_send`: a BasicHTTP send in a build without
//!   `http-send`, `error.execution` (counted with the send).
//! - `perform_host_invoke`, `start_host_invoke`, `start_restored_host_invokes`:
//!   a host-run `<invoke>` (not proven, above).
//!
//! The door of a typed payload (`bind_lifted_payload`) raises nothing: a delivery
//! whose data does not fit its type is refused whole where it is dequeued, and
//! the `error.execution` that says why is answered in its place, never queued
//! (docs/adr/0086, section 4.2).
//!
//! `Engine::raise` is public: a host that calls it puts events on the
//! internal queue that no document accounts for, and is outside this bound.

use std::collections::{BTreeMap, BTreeSet};

use crate::bound_reading::{self, BlockPlaces, Tree};
use crate::event_descriptor::attribute_matches;
use crate::forge::value_path::Place;
use crate::microstep_bounds::MicrostepBounds;
use crate::model::{Action, BlockRole, DoneData, DoneDataContent, SCXMLModel};

/// The error events generated code and the engine raise into the internal
/// queue, each only in a document that names it (a machine's event enum has
/// no member for an event the document does not): a breach of a seam's
/// contract is named by every document that imports one.
const ERROR_EVENTS: [&str; 4] = [
    "error.execution",
    "error.communication",
    crate::forge::seam_call::CONTRACT_EVENT,
    crate::forge::seam_call::TIMEOUT_EVENT,
];

/// The internal queue's depth for one document, or why none is proven.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InternalQueueBound {
    /// The queue never holds more than `bound` events, for the reason `case`.
    Proven {
        /// The depth.
        bound: usize,
        /// Which case of the bound gave it.
        case: ProvenCase,
    },
    /// No depth is proven, and the queue takes the external queue's.
    NotProven {
        /// The construct that keeps the bound from being proven, in words the
        /// generated policy repeats.
        reason: String,
    },
}

/// Which case of the bound a proven depth comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvenCase {
    /// Nothing in the document reaches the internal queue: the depth is `0`.
    NothingRaises,
    /// At most `per_microstep` events a microstep, over at most
    /// `1 + eventless_depth` microsteps before the first internal dequeue.
    Chain {
        /// `R`: the most one microstep can enqueue, with what the start of a
        /// macrostep can raise before its first microstep.
        per_microstep: usize,
        /// `D`: the most eventless transitions one chain of microsteps takes.
        eventless_depth: usize,
    },
    /// At most `per_microstep` events a microstep, over at most
    /// `1 + eventless_depth` microsteps before the first internal dequeue, as
    /// in [`Self::Chain`]; then each internal event taken starts a microstep
    /// that enqueues at most `per_internal_event` more, along chains of at most
    /// `cascade_depth` events each raised by the one before.
    Cascade {
        /// `R`, as in [`Self::Chain`].
        per_microstep: usize,
        /// `D`, as in [`Self::Chain`].
        eventless_depth: usize,
        /// `r`: the most the microstep one internal event starts can enqueue,
        /// summed over every transition that takes it.
        per_internal_event: usize,
        /// `L`: the most internal events one chain holds after its first, each
        /// raised by the microstep the one before started.
        cascade_depth: usize,
        /// `H`: the most events one event raised before the first dequeue and
        /// those raised along its chains hold on the queue at once, the
        /// product of the fan-outs along a chain (`Chains`); never more than
        /// `r^L`. The depth is `R x (1 + D) x H`.
        held_at_once: usize,
        /// `F`: the most internal events raised along the chains of one event
        /// raised before the first dequeue, after it; never more than
        /// `r + ... + r^L`.
        followed_by: u128,
    },
}

impl InternalQueueBound {
    /// The bound of `model`, read as the static lowering left it: which
    /// statement and which guard can fail is known only once it has lowered
    /// them.
    pub fn of(model: &SCXMLModel) -> Self {
        match Analysis::new(model).run() {
            Ok(bound) => bound,
            Err(reason) => Self::NotProven { reason },
        }
    }

    /// The proven depth, `None` when none is.
    pub fn depth(&self) -> Option<usize> {
        match self {
            Self::Proven { bound, .. } => Some(*bound),
            Self::NotProven { .. } => None,
        }
    }

    /// The reason for the depth, as the generated policy states it, so a
    /// change to the document that moves the depth is visible in the
    /// generated diff.
    pub fn basis(&self) -> String {
        match self {
            Self::Proven {
                case: ProvenCase::NothingRaises,
                ..
            } => "Proven depth 0: nothing this document does can put an event on its internal \
                  queue."
                .to_string(),
            Self::Proven {
                bound,
                case:
                    ProvenCase::Chain {
                        per_microstep,
                        eventless_depth,
                    },
            } => format!(
                "Proven depth {bound}: one microstep enqueues at most {per_microstep} internal \
                 event(s), and at most 1 + {eventless_depth} microstep(s) run before the first \
                 internal event is taken, so {per_microstep} x (1 + {eventless_depth}) = {bound}."
            ),
            Self::Proven {
                bound,
                case:
                    ProvenCase::Cascade {
                        per_microstep,
                        eventless_depth,
                        per_internal_event,
                        cascade_depth,
                        held_at_once,
                        ..
                    },
            } if generations(*per_internal_event, *cascade_depth).0 == *held_at_once as u128 => {
                format!(
                    "Proven depth {bound}: one microstep enqueues at most {per_microstep} \
                     internal event(s), and at most 1 + {eventless_depth} microstep(s) run \
                     before the first internal event is taken; each internal event taken starts \
                     a microstep that enqueues at most {per_internal_event} more, along chains \
                     of at most {cascade_depth} such event(s), so {per_microstep} x (1 + \
                     {eventless_depth}) x {per_internal_event}^{cascade_depth} = {bound}."
                )
            }
            Self::Proven {
                bound,
                case:
                    ProvenCase::Cascade {
                        per_microstep,
                        eventless_depth,
                        per_internal_event,
                        cascade_depth,
                        held_at_once,
                        ..
                    },
            } => format!(
                "Proven depth {bound}: one microstep enqueues at most {per_microstep} internal \
                 event(s), and at most 1 + {eventless_depth} microstep(s) run before the first \
                 internal event is taken; each internal event taken starts a microstep that \
                 enqueues at most {per_internal_event} more, along chains of at most \
                 {cascade_depth} such event(s), whose fan-outs multiply to at most \
                 {held_at_once} event(s) one of the first holds on the queue at once, so \
                 {per_microstep} x (1 + {eventless_depth}) x {held_at_once} = {bound}."
            ),
            Self::NotProven { reason } => {
                format!("No depth is proven, so it is the external queue's: {reason}.")
            }
        }
    }

    /// [`basis`](Self::basis) in lines of a comment's width.
    pub fn basis_lines(&self) -> Vec<String> {
        bound_reading::wrap(&self.basis(), 72)
    }
}

/// How many microsteps one macrostep of a document takes at most, read from the
/// bound of its internal queue (docs/adr/0169, D2 item 5): the microstep of the
/// event the macrostep takes and the eventless ones after it, `1 + D`, and as
/// many for each internal event it takes, of which there are at most `E`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacrostepLength {
    /// `D`, the most eventless transitions one chain of microsteps takes.
    pub eventless_depth: usize,
    /// `E`, the most internal events one macrostep takes: none where nothing
    /// is raised; every one enqueued before the first is taken, `R x (1 + D)`,
    /// where a taken event raises nothing more; and each of those with what its
    /// chains raise after it, `R x (1 + D) x (1 + F)`, where it does, `F`
    /// never more than `r + ... + r^L`.
    pub internal_events: u128,
}

impl MacrostepLength {
    /// The length of a macrostep of `model`, a model the static lowering has
    /// lowered, as the queue's bound is read; or why it has none: the queue's
    /// bound is not proven, or a chain of eventless transitions has no end.
    pub fn of(model: &SCXMLModel) -> Result<Self, String> {
        let case = match InternalQueueBound::of(model) {
            InternalQueueBound::Proven { case, .. } => case,
            InternalQueueBound::NotProven { reason } => return Err(reason),
        };
        // Asked again where nothing is raised, which the queue's bound does
        // not need and the length does.
        let eventless_depth = Analysis::new(model).eventless_depth()?;
        let first = |per_microstep: usize| (per_microstep as u128) * (1 + eventless_depth as u128);
        let internal_events = match case {
            ProvenCase::NothingRaises => 0,
            ProvenCase::Chain { per_microstep, .. } => first(per_microstep),
            ProvenCase::Cascade {
                per_microstep,
                followed_by,
                ..
            } => first(per_microstep).saturating_mul(followed_by.saturating_add(1)),
        };
        Ok(Self {
            eventless_depth,
            internal_events,
        })
    }

    /// `(1 + D) x (1 + E)`.
    pub fn microsteps(self) -> u128 {
        (1 + self.eventless_depth as u128).saturating_mul(self.internal_events.saturating_add(1))
    }
}

/// What one statement, or one list of them, can put on the internal queue in
/// one run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Cost {
    /// At most, when it runs to its end and the list goes on.
    completes: usize,
    /// At most, when an error raised in it ends the block it is in; `0` when
    /// it cannot end one.
    ends: usize,
}

impl Cost {
    const NONE: Self = Self {
        completes: 0,
        ends: 0,
    };

    fn completing(events: usize) -> Self {
        Self {
            completes: events,
            ends: 0,
        }
    }

    fn ending(events: usize) -> Self {
        Self {
            completes: 0,
            ends: events,
        }
    }

    /// The most a run of it enqueues, however it ends.
    fn worst(self) -> usize {
        self.completes.max(self.ends)
    }
}

/// What one microstep can put on the internal queue.
#[derive(Debug, Default)]
struct Enqueued {
    /// At most this many events.
    count: usize,
    /// The events, by name, the error events among them.
    events: BTreeSet<String>,
}

/// What the internal events a macrostep takes can raise in turn, where some
/// can: the most one starts a microstep that enqueues, the longest chain of
/// internal events each raised by the one before, after its first, and what
/// the chains from one internal event hold on the queue at once and raise in
/// all ([`Reach`]), never more than the most of every link of the longest
/// chain gives.
#[derive(Debug, Clone, Copy)]
struct InternalChains {
    per_internal_event: usize,
    cascade_depth: usize,
    held_at_once: u128,
    followed_by: u128,
}

/// What the chains from one transition that takes an internal event hold
/// ([`Chains::follow`]), the event it takes their first.
#[derive(Debug, Clone, Copy)]
struct Reach {
    /// How many transitions that enqueue the longest of them holds.
    chain: usize,
    /// The most events the event it takes, and those raised along its chains,
    /// hold on the queue at once.
    held: u128,
    /// The most internal events raised along its chains after the event it
    /// takes.
    after: u128,
}

/// `r^L` and `r + r^2 + ... + r^L`: what a chain of at most `cascade_depth`
/// links, each enqueuing at most `per_internal_event`, holds on the queue at
/// once and raises in all, saturated.
fn generations(per_internal_event: usize, cascade_depth: usize) -> (u128, u128) {
    let mut generation = 1u128;
    let mut after = 0u128;
    for _ in 0..cascade_depth {
        generation = generation.saturating_mul(per_internal_event as u128);
        after = after.saturating_add(generation);
    }
    (generation, after)
}

/// The states that can be active at one point of a macrostep, by name: a set
/// that holds every state of the configuration, and may hold more.
type Active<'m> = BTreeSet<&'m str>;

/// A transition that takes an event the internal queue can hold.
struct Taker<'m> {
    /// The state it is written in.
    source: &'m str,
    /// Its targets: none for one that exits and enters nothing.
    targets: &'m [String],
    /// The events it takes, by their place among those the queue can hold.
    takes: Vec<usize>,
    /// The events the microstep that takes it can enqueue, by their place
    /// among those the queue can hold.
    enqueues: Vec<usize>,
}

/// The chains of internal events: a transition that takes an event leads to
/// each transition that takes an event its microstep enqueues, where the
/// second's state can be active when that event is dequeued.
///
/// Which states can be active is carried along the chain. A chain starts at
/// any state that can be active beside the first transition's. After a
/// microstep the states it exits are gone, the transition's domain below and
/// all ([`Tree::below`]), and those it enters are added ([`Tree::entered`]);
/// one with no target leaves them as they were. Before the next event is
/// dequeued the events queued before it are taken, and eventless transitions,
/// each by a transition whose state can be active then, which may enter more:
/// every state such a transition can enter is added, and none taken away, until
/// no transition adds one. Each step keeps every state the configuration can
/// hold, so a chain a macrostep can run is a chain here, and an event the
/// transition that raised it leaves no state to take leads nowhere further. A
/// chain that returns to a transition from the states it started at has no
/// end, and nothing is proven.
///
/// What the chains from a transition hold is counted along them
/// ([`Reach`]). Each link is the microstep an event dequeued starts, which
/// enqueues at most its event's fan-out, `f` (what every transition that takes
/// the event enqueues, summed: one microstep may take them all), and each event
/// it enqueues is taken, if at all, by a transition that follows it here. So one
/// event's descendants `k` links down number at most the product of the
/// fan-outs along some chain of `k` links, the largest such product: an event
/// `x` with `f` children, each of whose descendants `k - 1` down number at most
/// `P`, has at most `f x P`. The queue is first in, first out, and every event
/// raised by the microstep of one of generation `k` is queued behind every event
/// of generation `k`, so at any moment it holds, of the descendants of one event
/// of the first generation, some of generation `k` not yet taken and the children
/// of those taken: at most the generation's count with each event's fan-out in its
/// place where that is more, `max(1, f)` for each. Along one chain that is
/// `f1 x ... x fk x max(1, f(k+1))`, so one event and its chains hold at most
/// `H = max(1, f x max(1, H'))`, `H'` the most a transition that follows holds,
/// and raise at most `F = f x (1 + F')`. Both are at most what the longest chain
/// gives with the most fan-out at every link, `r^L` and `r + ... + r^L`, and are
/// less where a chain's links fan out less than the most: a chain that fans out
/// wide once and then narrow holds the wide one's events, not the wide one's
/// raised to the chain's length.
struct Chains<'a, 'm> {
    tree: Tree<'m>,
    takers: &'a [Taker<'m>],
    /// Each transition a macrostep can take after its first microstep that
    /// enters states: an eventless one, or one that takes an event the queue
    /// can hold, with a target; its state, and the states it can enter.
    moves: Vec<(&'m str, Vec<&'m str>)>,
    /// The fan-out of each event the queue can hold, by its place among them:
    /// what every transition that takes it enqueues, summed.
    fan_outs: Vec<u128>,
    /// What the chains from a transition taken from some states hold, as
    /// [`Self::follow`] counts it.
    followed: BTreeMap<(usize, Active<'m>), Reach>,
    /// The transitions, each with its states, on the chain being followed.
    on_path: BTreeSet<(usize, Active<'m>)>,
}

impl<'a, 'm> Chains<'a, 'm> {
    /// The chains of `model`, whose internal queue can hold `held`, each of
    /// fan-out `fan_outs`, through `takers`.
    fn of(
        model: &'m SCXMLModel,
        held: &[String],
        fan_outs: Vec<u128>,
        takers: &'a [Taker<'m>],
    ) -> Self {
        let tree = Tree::of(model);
        let mut moves = Vec::new();
        for (id, state) in &model.states {
            for transition in &state.transitions {
                let taken = transition.event.is_empty()
                    || transition.matches_any_event
                    || held
                        .iter()
                        .any(|event| attribute_matches(&transition.event, event));
                if taken && !transition.targets.is_empty() {
                    let domain = tree.transition_domain(id, &transition.targets);
                    moves.push((id.as_str(), tree.entered(domain, &transition.targets)));
                }
            }
        }
        Self {
            tree,
            takers,
            moves,
            fan_outs,
            followed: BTreeMap::new(),
            on_path: BTreeSet::new(),
        }
    }

    /// The states of `states` that can be active beside `state`.
    fn beside(&self, state: &str, states: impl IntoIterator<Item = &'m str>) -> Active<'m> {
        states
            .into_iter()
            .filter(|other| self.tree.coexist(state, other))
            .collect()
    }

    /// The states that can be active once a microstep that takes `taker` from
    /// `active` has run: what lies below its domain exited and what it can
    /// enter entered, or `active` itself for a transition with no target.
    fn after(&self, taker: &Taker<'m>, active: &Active<'m>) -> Active<'m> {
        if taker.targets.is_empty() {
            return active.clone();
        }
        let domain = self.tree.transition_domain(taker.source, taker.targets);
        let exited: BTreeSet<&str> = self.tree.below(domain).into_iter().collect();
        active
            .iter()
            .copied()
            .filter(|state| !exited.contains(state))
            .chain(self.tree.entered(domain, taker.targets))
            .collect()
    }

    /// `active` and every state a transition of [`Self::moves`] whose state
    /// is among them can enter, until none adds one.
    fn reached(&self, mut active: Active<'m>) -> Active<'m> {
        loop {
            let before = active.len();
            for (source, enters) in &self.moves {
                if active.contains(source) {
                    active.extend(enters.iter().copied());
                }
            }
            if active.len() == before {
                return active;
            }
        }
    }

    /// The most fan-out of an event `taker` takes ([`Self::fan_outs`]).
    fn fan_out(&self, taker: &Taker<'m>) -> u128 {
        taker
            .takes
            .iter()
            .map(|&event| self.fan_outs[event])
            .max()
            .unwrap_or(0)
    }

    /// What the chains from `taker`, taken with `active` the states that can be
    /// active, hold ([`Reach`]): a longest chain of `0` transitions that enqueue
    /// for one whose microstep enqueues nothing, and one more than the longest of
    /// the chains from what takes what it enqueues; on the queue at once and in
    /// all, its event's fan-out times the most those chains hold. `Err` names a
    /// transition the chain can return to from the same states.
    fn follow(&mut self, taker: usize, active: Active<'m>) -> Result<Reach, usize> {
        let takers = self.takers;
        let at = &takers[taker];
        let fan_out = self.fan_out(at);
        if at.enqueues.is_empty() {
            return Ok(Reach {
                chain: 0,
                held: fan_out.max(1),
                after: fan_out,
            });
        }
        let key = (taker, active);
        if let Some(&known) = self.followed.get(&key) {
            return Ok(known);
        }
        if !self.on_path.insert(key.clone()) {
            return Err(taker);
        }
        let reached = self.reached(self.after(at, &key.1));
        let mut below = Reach {
            chain: 0,
            held: 1,
            after: 0,
        };
        for (next, taking) in takers.iter().enumerate() {
            if taking.takes.iter().any(|event| at.enqueues.contains(event))
                && reached.contains(taking.source)
            {
                let active = self.beside(taking.source, reached.iter().copied());
                let reach = self.follow(next, active)?;
                below.chain = below.chain.max(reach.chain);
                below.held = below.held.max(reach.held);
                below.after = below.after.max(reach.after);
            }
        }
        self.on_path.remove(&key);
        let reach = Reach {
            chain: below.chain + 1,
            held: fan_out.saturating_mul(below.held).max(1),
            after: fan_out.saturating_mul(below.after.saturating_add(1)),
        };
        self.followed.insert(key, reach);
        Ok(reach)
    }
}

/// One walk of a document, collecting what the bound needs.
struct Analysis<'m> {
    model: &'m SCXMLModel,
    /// Whether generated code can raise `error.execution`: every site that
    /// does is written under the document's naming it.
    raises_execution: bool,
    /// Whether it can raise `error.communication`, likewise.
    raises_communication: bool,
    /// The events the internal queue can hold, by name, errors aside.
    held: BTreeSet<String>,
    /// Whether some counted site raises an error event.
    may_raise_error: bool,
    /// The places that hold a value where the walk stands, which a
    /// `<foreach>` walks.
    places: BlockPlaces,
}

impl<'m> Analysis<'m> {
    fn new(model: &'m SCXMLModel) -> Self {
        Self {
            model,
            raises_execution: model.events.contains("error.execution"),
            raises_communication: model.events.contains("error.communication"),
            held: BTreeSet::new(),
            may_raise_error: false,
            places: BlockPlaces::of(model),
        }
    }

    /// The most one run of a transition's content enqueues: the content read
    /// where `_event.data` is the payload of the event it is taken on.
    fn transition(&mut self, transition: &crate::model::Transition) -> Result<usize, String> {
        let held = self.places.enter_transition(self.model, transition);
        let run = self.block(&transition.actions);
        if held {
            self.places.release();
        }
        run
    }

    fn run(mut self) -> Result<InternalQueueBound, String> {
        let model = self.model;
        if model.needs_script_engine {
            return Err(
                "a script engine evaluates this document's expressions, and one that \
                        fails raises error.execution in places this bound does not count (data \
                        bindings, <donedata> and the guards of every selection)"
                    .to_string(),
            );
        }
        // What the invocations raise as they start, at the end of the
        // macrostep that entered their states, and the idlocations a script
        // engine writes as their states are entered (docs/adr/0168, stage 2,
        // step 5).
        let invocations = self.invocations()?;
        if self.raises_execution {
            for (id, state) in &model.states {
                if state
                    .transitions
                    .iter()
                    .any(|t| t.event.is_empty() && t.native_guard_fails)
                {
                    return Err(format!(
                        "the guard of an eventless transition of `{id}` can fail, and the \
                         eventless selection that raises error.execution for it runs again \
                         after every internal event"
                    ));
                }
            }
        }

        let mut per_microstep = 0usize;
        // Every block of content, a `<history>`'s default transition's among
        // them; a transition's is read where `_event.data` is its event's.
        for block in model.content_blocks() {
            let raised = match block.transition() {
                Some(transition) => self.transition(transition)?,
                None => self.block(block.actions())?,
            };
            per_microstep = per_microstep.saturating_add(raised);
        }
        for state in model.states.values() {
            if state.is_final {
                if let Some(data) = &state.donedata {
                    per_microstep = per_microstep.saturating_add(self.donedata(data));
                }
            }
        }
        per_microstep = per_microstep.saturating_add(self.done_events());
        per_microstep = per_microstep.saturating_add(self.selection_errors());
        per_microstep = per_microstep.saturating_add(invocations);

        if per_microstep == 0 {
            return Ok(InternalQueueBound::Proven {
                bound: 0,
                case: ProvenCase::NothingRaises,
            });
        }
        let cascade = self.internal_events_settle()?;
        let eventless_depth = self.eventless_depth()?;
        let before_first_dequeue = per_microstep.checked_mul(eventless_depth.saturating_add(1));
        let Some(InternalChains {
            per_internal_event,
            cascade_depth,
            held_at_once,
            followed_by,
        }) = cascade
        else {
            let bound = before_first_dequeue
                .filter(|bound| *bound <= usize::from(u16::MAX))
                .ok_or_else(|| {
                    format!(
                        "{per_microstep} x (1 + {eventless_depth}) is more than a queue counts \
                         (65535)"
                    )
                })?;
            return Ok(InternalQueueBound::Proven {
                bound,
                case: ProvenCase::Chain {
                    per_microstep,
                    eventless_depth,
                },
            });
        };
        // What the queue holds at once, never what a macrostep takes in all: a
        // queue of a bare-metal build counts its slots in 16 bits.
        let (bound, held_at_once) = before_first_dequeue
            .zip(usize::try_from(held_at_once).ok())
            .and_then(|(queued, held)| Some((queued.checked_mul(held)?, held)))
            .filter(|(bound, _)| *bound <= usize::from(u16::MAX))
            .ok_or_else(|| {
                format!(
                    "{per_microstep} x (1 + {eventless_depth}) x {held_at_once}, what each event \
                     raised before the first dequeue and its chains of at most {cascade_depth} \
                     internal event(s), each enqueuing at most {per_internal_event}, hold at \
                     once, is more than a queue counts (65535)"
                )
            })?;
        Ok(InternalQueueBound::Proven {
            bound,
            case: ProvenCase::Cascade {
                per_microstep,
                eventless_depth,
                per_internal_event,
                cascade_depth,
                held_at_once,
                followed_by,
            },
        })
    }

    /// The one breach a call of an operation of a seam raises when it breaks
    /// the operation's contract, or the `error.execution` raised in its place
    /// for a payload it reads that was not delivered (docs/adr/0170, the
    /// amendment of order step 6, item 8).
    fn seam_breach(&mut self) -> usize {
        self.may_raise_error = true;
        1
    }

    /// One `error.execution`, when the document names that event.
    fn execution_error(&mut self) -> usize {
        if self.raises_execution {
            self.may_raise_error = true;
            1
        } else {
            0
        }
    }

    /// What the document's invocations can raise on the internal queue: for
    /// each local `<invoke type="scxml">`, an `error.execution` for each
    /// argument the static lowering did not prove computed and one when its
    /// child runs a script engine, raised as it starts, and one for an
    /// `idlocation` a script engine writes, raised as its state is entered.
    /// Every invocation of a microstep's entry set starts once the macrostep is
    /// complete, so the sum over all of them is an overcount of what one start
    /// raises, never an undercount. Any other invocation is not proven.
    fn invocations(&mut self) -> Result<usize, String> {
        let model = self.model;
        let mut count = 0usize;
        for (id, state) in &model.states {
            for invoke in &state.invokes {
                let crate::model::Invoke::Scxml(info) = invoke else {
                    return Err(format!(
                        "the state `{id}` holds an <invoke> that is no local child session \
                         (a hybrid, host-run, Mesh or unsupported one), which raises its errors \
                         when it starts, after the macrostep, in ways this bound does not count"
                    ));
                };
                if info.remote_mesh_target.is_some() {
                    return Err(format!(
                        "the state `{id}` invokes a Mesh peer, whose start this bound does \
                         not count"
                    ));
                }
                if !info.finalize_content.trim().is_empty() {
                    return Err(format!(
                        "the state `{id}` holds an <invoke> whose <finalize> runs before the \
                         event it forwards"
                    ));
                }
                let common = &info.common;
                let failing = common
                    .base
                    .params
                    .iter()
                    .filter(|param| param.native_fails)
                    .count()
                    + usize::from(common.child_needs_script_engine)
                    + usize::from(
                        !common.base.idlocation.is_empty() && common.native_idlocation.is_empty(),
                    );
                if failing > 0 {
                    count = count.saturating_add(failing.saturating_mul(self.execution_error()));
                }
            }
        }
        Ok(count)
    }

    /// One error of a `<send>`, `error.execution` or `error.communication`,
    /// when the document names either.
    fn send_error(&mut self) -> usize {
        if self.raises_execution || self.raises_communication {
            self.may_raise_error = true;
            1
        } else {
            0
        }
    }

    /// The most one run of a block enqueues.
    fn block(&mut self, actions: &[Action]) -> Result<usize, String> {
        Ok(self.list(actions)?.worst())
    }

    /// A list of statements: what each runs to its end enqueues, or, when one
    /// ends the block, what those before it enqueued and what it did.
    fn list(&mut self, actions: &[Action]) -> Result<Cost, String> {
        let mut cost = Cost::NONE;
        for action in actions {
            let one = self.statement(action)?;
            cost.ends = cost.ends.max(cost.completes.saturating_add(one.ends));
            cost.completes = cost.completes.saturating_add(one.completes);
        }
        Ok(cost)
    }

    fn statement(&mut self, action: &Action) -> Result<Cost, String> {
        match action.action_type.as_str() {
            "raise" => {
                self.held.insert(action.event.clone());
                Ok(Cost::completing(1))
            }
            "send" => self.send(action),
            // A `<sce:render>` fails as an `<assign>` does, where a hole's value
            // fails (docs/adr/0087, section 3.1, item 6), and a put or a remove
            // of a map as an append to a list does (docs/adr/0108, D4), and a
            // clear of a list, a map or a set held at a key of a map, whose key
            // may be absent (D12 rule 3).
            "assign" | "log" | "sce_append" | "sce_render" | "sce_put" | "sce_remove"
            | "sce_clear" => {
                if action.statement_can_fail() {
                    Ok(Cost::ending(self.execution_error()))
                } else {
                    Ok(Cost::NONE)
                }
            }
            "cancel" => {
                if action.native_sendid_fails {
                    Ok(Cost::ending(self.execution_error()))
                } else {
                    Ok(Cost::NONE)
                }
            }
            // A lift writes a record or a refusal and raises nothing
            // (docs/adr/0087, section 2.1): `actions/sce_lift.rs.jinja2`.
            "sce_lift" => Ok(Cost::NONE),
            // ... and so does a print, which writes a text or a refusal
            // (docs/adr/0185, D1).
            "sce_print" => Ok(Cost::NONE),
            // A call of an algorithm that writes a map in place raises nothing:
            // the algorithm declares no `may-fail`, so the call cannot fail, and
            // its writes and the store into its location happen together when
            // it returns (docs/adr/0108, D6 item 2).
            "sce_call" => Ok(Cost::NONE),
            // The end of a host handle from the machine's side posts nothing
            // and cannot fail (docs/adr/0111, D3).
            "sce_handle_end" => Ok(Cost::NONE),
            // A send over a link queues no event. One that fails raises one
            // error, `error.communication` for a frame its link did not take
            // or `error.execution` for a value it could not compute, and ends
            // the block (docs/adr/0111, D3).
            "sce_link_send" => Ok(Cost::ending(self.send_error())),
            // A statement over a graph raises nothing: it holds no error path,
            // the build having proven its expressions total and each result's
            // bound where the document is read (docs/adr/0165, D3).
            tag if crate::forge::graph::Search::of_action_type(tag).is_some() => Ok(Cost::NONE),
            // A test component's statements raise nothing: a verdict is the
            // component's own, and a timer's expiry is seen on a snapshot of
            // a later round, not on the internal queue
            // (docs/SCE_TEST_PROFILE.md §3.2, §4.7, §5.1).
            "sce_setverdict" | "sce_start_timer" | "sce_stop_timer" => Ok(Cost::NONE),
            // A native action with no argument is a bare host call, which
            // cannot fail; one with arguments raises when one fails or the
            // payload it reads was not delivered, and the call refused ends
            // the block (docs/adr/0167, D4).
            // In a statechart that imports a seam, every action calls an
            // operation of one, which raises its breach and ends the block, with
            // its arguments or without (docs/adr/0170, the amendment of order
            // step 6, item 8).
            "native_action" if !self.model.imported_seams.is_empty() => {
                Ok(Cost::ending(self.seam_breach()))
            }
            "native_action" if action.params.is_empty() => Ok(Cost::NONE),
            "native_action" => Ok(Cost::ending(self.execution_error())),
            "if" => self.conditional(action),
            "foreach" => self.foreach(action),
            "script" if action.content.is_empty() => Ok(Cost::NONE),
            other => Err(format!(
                "a <{other}> statement is not one this bound knows how to count"
            )),
        }
    }

    /// An `<if>`: the branch the chain takes, after the conditions before it,
    /// each of which may have failed and raised its error. A failed condition
    /// is false, so the chain goes on, and ends the block once it has run.
    fn conditional(&mut self, action: &Action) -> Result<Cost, String> {
        // The branches through the model's one definition of what lies inside
        // an action, in document order: the then-block (selected by the
        // action's own condition), each `<elseif>`, then the `<else>`.
        let mut cost = Cost::NONE;
        let mut failed_before = 0usize;
        for block in action.nested_blocks() {
            let condition_fails = match block.role {
                BlockRole::Then => action.native_cond_fails,
                BlockRole::ElseIf => block.cond_fails,
                BlockRole::Else => false,
                // `<foreach>`'s body, which an `<if>` leaves empty.
                BlockRole::Body => continue,
            };
            let run = self.list(block.actions)?;
            cost.completes = cost.completes.max(run.completes);
            cost.ends = cost.ends.max(after_conditions(failed_before, run));
            if condition_fails {
                failed_before = failed_before.saturating_add(self.execution_error());
            }
        }
        Ok(cost)
    }

    /// A `<foreach>`: its body runs once per item, at most as many times as
    /// the list it walks declares it holds (docs/adr/0076, docs/adr/0086
    /// section 6.3), so `N` passes enqueue `N` times what one pass does, and a
    /// `<foreach>` inside it multiplies again. An error in a pass ends the
    /// block: at most in the last pass, after the passes before it ran whole.
    /// The passes are the bound of the list's type, wherever the list is held
    /// (a variable typed `list<T>[N]`, a list of the payload, a list an
    /// enclosing loop's item holds), the number the build holds after its
    /// limit name. A body that enqueues anything over a list whose bound the
    /// model does not state is not proven; a body that only fails raises once
    /// however many items there are.
    fn foreach(&mut self, action: &Action) -> Result<Cost, String> {
        // A loop over a place held at a key of a map that a lowering opens by
        // reading the place may fail there, a key on the way absent, raising its
        // error and running no loop (docs/adr/0108, D12 rules 3 and 8).
        let opening = if action.statement_can_fail() {
            self.execution_error()
        } else {
            0
        };
        let walked = self.walked(action)?;
        Ok(Cost {
            completes: walked.completes,
            ends: walked.ends.max(opening),
        })
    }

    /// The loop of a `<foreach>` once it is open: each pass of its body.
    fn walked(&mut self, action: &Action) -> Result<Cost, String> {
        // The list walked is a place, a variable's, the payload's or an
        // enclosing item's, and its item is a place of its body's.
        let list = self.places.walked_list(action);
        let item = list.as_ref().and_then(Place::element);
        let bound_item = item.is_some();
        if let Some(item) = item {
            self.places.hold(&action.item, item);
        }
        let body = self.list(&action.actions);
        if bound_item {
            self.places.release();
        }
        let body = body?;
        if body.completes == 0 {
            return Ok(Cost::ending(body.ends));
        }
        let Some(passes) = bound_reading::passes(list.as_ref()) else {
            return Err(format!(
                "a <foreach> body enqueues an internal event on each pass, and `{}` is not a \
                 list whose bound the document declares, so the passes are not counted",
                action.array.trim()
            ));
        };
        Ok(Cost {
            completes: body.completes.saturating_mul(passes),
            ends: body
                .completes
                .saturating_mul(passes.saturating_sub(1))
                .saturating_add(body.ends),
        })
    }

    /// A `<send>`: its delivery, and its errors when it can fail.
    fn send(&mut self, action: &Action) -> Result<Cost, String> {
        let host_served = action.send_type_host_served;
        // docs/adr/0114, D1: a fact said into the session's journal is taken as
        // `<raise>` takes its event, and a record with no encoding is the
        // argument error, which says nothing.
        let journal = crate::forge::journal::is_journal_send(action);
        let to_internal = journal
            || (!host_served && action.targetexpr.is_empty() && action.target == "#_internal");
        let to_own_external = !host_served
            && action.target.is_empty()
            && crate::scxml_self_send::sends_to_itself(action);
        let computed_target = !action.targetexpr.is_empty() || !action.native_target.is_empty();
        let computed_event = !action.eventexpr.is_empty() || !action.native_event.is_empty();
        let delayed = action.delays();
        let refused = action.send_type_unsupported
            || action.target_unsupported
            || (action.delay_invalid && action.delayexpr.is_empty());

        // A `<param>` a script engine reads raises its own error and the message
        // still goes; one lowered to native code that can fail refuses the
        // message whole, one error and nothing delivered (docs/adr/0167, D1),
        // which the argument error below counts.
        let read_params = action
            .params
            .iter()
            .filter(|param| !param.is_static_literal && param.native_value.is_empty())
            .count();
        let refusing_param = action.params.iter().any(|param| param.native_fails);
        let failing_values = if self.raises_execution {
            read_params + usize::from(action.native_content_value_fails)
        } else {
            0
        };
        if failing_values > 0 {
            self.may_raise_error = true;
        }
        // A send to this session's own queue, with nothing computed and
        // nothing that can fail, raises no error; any other can.
        let can_fail = refused
            || journal
            || failing_values > 0
            || refusing_param
            || !(to_internal || to_own_external)
            || computed_event
            || computed_target
            // A delay proven a time wherever the send runs is no argument
            // error (`Action::native_delay_us_total`).
            || (action.delay_is_native() && !action.native_delay_us_total);
        let error = if can_fail { self.send_error() } else { 0 };

        let delivered = if refused {
            0
        } else if delayed {
            if !to_own_external {
                let target = if computed_target {
                    "a computed target"
                } else if action.target.is_empty() {
                    "another processor"
                } else {
                    action.target.as_str()
                };
                return Err(format!(
                    "a delayed <send> to {target} is delivered after the macrostep that made it, \
                     and its delivery can reach the internal queue"
                ));
            }
            0
        } else if to_internal || computed_target {
            if computed_event {
                return Err(
                    "a <send> that can reach #_internal computes its event's name, so it \
                            can put any event the document names on the internal queue"
                        .to_string(),
                );
            }
            self.held.insert(action.event.clone());
            1
        } else if to_own_external {
            0
        } else {
            // A literal target that is not this session, or another
            // processor: what reaches the internal queue is the error of a
            // delivery nothing answers.
            error
        };

        // What the send raises once its payload is built: a refusal, or a
        // delivery nothing answers. A send to this session's own queue is
        // delivered whenever it is not refused.
        let after_payload = if refused || !(to_internal || to_own_external) {
            error
        } else {
            0
        };
        // An argument that cannot be evaluated, or a value lowered to native
        // code that cannot be computed, raises one error and sends nothing;
        // otherwise each value a script engine could not read raises its own,
        // the message goes, and the block ends.
        let ends = if can_fail {
            error.max(failing_values.saturating_add(delivered.max(after_payload)))
        } else {
            0
        };
        Ok(Cost {
            completes: if refused { 0 } else { delivered },
            ends,
        })
    }

    /// The `<donedata>` of a `<final>`: one `error.execution` for each
    /// `<param>` and content that cannot be computed, raised as it is entered.
    fn donedata(&mut self, data: &DoneData) -> usize {
        let params = data
            .params
            .iter()
            .filter(|param| param.native_value.is_empty() || param.native_fails)
            .count();
        let content = if !data.native_content.is_empty() {
            0
        } else if !data.native_content_value.is_empty() {
            usize::from(data.native_content_value_fails)
        } else {
            usize::from(matches!(
                data.content,
                DoneDataContent::Expression(_) | DoneDataContent::InlineText(_)
            ))
        };
        let failing = params + content;
        if failing > 0 && self.raises_execution {
            self.may_raise_error = true;
            failing
        } else {
            0
        }
    }

    /// The `done.state` events one microstep can raise: one for each compound
    /// state with a `<final>` child, which enters one child at a time, and for
    /// each `<parallel>` one for its completing plus one for each `<final>`
    /// child it has, each of which raises for it on entry.
    fn done_events(&mut self) -> usize {
        let model = self.model;
        let mut final_children: BTreeMap<&str, usize> = BTreeMap::new();
        for state in model.states.values() {
            if let (true, Some(parent)) = (state.is_final, state.parent.as_deref()) {
                *final_children.entry(parent).or_default() += 1;
            }
        }
        let mut count = 0usize;
        for (id, state) in &model.states {
            let finals = final_children.get(id.as_str()).copied().unwrap_or(0);
            let raised = if state.is_parallel {
                1 + finals
            } else {
                usize::from(finals > 0)
            };
            if raised > 0 {
                self.held.insert(format!("done.state.{id}"));
                count = count.saturating_add(raised);
            }
        }
        count
    }

    /// The errors of the selection for the event that starts a macrostep: a
    /// guard of a transition with an event that can fail is evaluated at most
    /// once for each atomic state of the configuration.
    fn selection_errors(&mut self) -> usize {
        if !self.raises_execution {
            return 0;
        }
        let fallible = self
            .model
            .states
            .values()
            .flat_map(|state| &state.transitions)
            .filter(|t| !t.event.is_empty() && t.native_guard_fails)
            .count();
        if fallible == 0 {
            return 0;
        }
        self.may_raise_error = true;
        fallible.saturating_mul(MicrostepBounds::of(self.model).enabled)
    }

    /// What a dequeued internal event can put on the queue. Nothing, `None`:
    /// no transition takes an event the internal queue can hold, so a dequeued
    /// one starts no microstep; or every transition that takes one starts a
    /// microstep that enqueues nothing ([`microstep_enqueues`](Self::microstep_enqueues)).
    /// Otherwise the most one such microstep enqueues and the longest chain of
    /// transitions each taking an event the one before enqueued, where none can
    /// lead back to one before it ([`Chains`]). Either way no eventless
    /// microstep, which can follow the microstep of an internal event, may
    /// enqueue anything, and no guard asked for one may fail, so what follows a
    /// dequeue is that microstep's alone.
    fn internal_events_settle(&mut self) -> Result<Option<InternalChains>, String> {
        let model = self.model;
        let errors = ERROR_EVENTS
            .iter()
            .filter(|name| self.may_raise_error && model.events.contains(**name))
            .map(|name| (*name).to_string());
        let held: Vec<String> = self.held.iter().cloned().chain(errors).collect();
        // Each transition that takes an event the queue can hold, in words.
        let mut taking: Vec<String> = Vec::new();
        // What the microstep a dequeued event starts can enqueue, for each
        // event the queue can hold: summed over every transition that takes
        // it, which one microstep may select together.
        let mut raised: Vec<Enqueued> = std::iter::repeat_with(Enqueued::default)
            .take(held.len())
            .collect();
        // Each transition that takes an event the queue can hold, with what
        // its microstep can enqueue.
        let mut takers: Vec<Taker<'m>> = Vec::new();
        for (id, state) in &model.states {
            for transition in &state.transitions {
                if transition.event.is_empty() {
                    continue;
                }
                let taken: Vec<usize> = (0..held.len())
                    .filter(|&event| {
                        transition.matches_any_event
                            || attribute_matches(&transition.event, &held[event])
                    })
                    .collect();
                let Some(&first) = taken.first() else {
                    continue;
                };
                taking.push(format!(
                    "the transition of `{id}` on `{}` takes `{}`, an event the internal \
                     queue can hold",
                    transition.event, held[first]
                ));
                let enqueued = self.microstep_enqueues(id, transition)?;
                for &event in &taken {
                    raised[event].count = raised[event].count.saturating_add(enqueued.count);
                }
                // Every event it enqueues was gathered by the walk of the
                // whole document before this one, so each is among `held`.
                takers.push(Taker {
                    source: id.as_str(),
                    targets: &transition.targets,
                    takes: taken,
                    enqueues: enqueued
                        .events
                        .iter()
                        .filter_map(|name| held.iter().position(|known| known == name))
                        .collect(),
                });
            }
        }
        let Some(takes) = taking.first() else {
            return Ok(None);
        };
        for (id, state) in &model.states {
            for eventless in state.transitions.iter().filter(|t| t.event.is_empty()) {
                if self.microstep_raises(id, eventless)? {
                    return Err(format!(
                        "{takes}, and the eventless transition of `{id}` can follow the \
                         microstep it starts and raise more"
                    ));
                }
            }
        }
        if self.selection_errors() > 0 {
            return Err(format!(
                "{takes}, and a guard of a transition with an event can fail, which raises \
                 error.execution each time an internal event is taken"
            ));
        }
        let per_internal_event = raised.iter().map(|event| event.count).max().unwrap_or(0);
        if per_internal_event == 0 {
            return Ok(None);
        }
        // Each transition that takes an event the queue can hold leads to the
        // transitions that take what its microstep enqueues, where their
        // state can be active when that event is dequeued.
        let fan_outs = raised.iter().map(|event| event.count as u128).collect();
        let mut chains = Chains::of(model, &held, fan_outs, &takers);
        let mut cascade_depth = 0usize;
        let mut held_at_once = 1u128;
        let mut followed_by = 0u128;
        for (start, taker) in takers.iter().enumerate() {
            let active = chains.beside(taker.source, model.states.keys().map(String::as_str));
            let reach = chains.follow(start, active).map_err(|at| {
                format!(
                    "an internal event `{}` starts a microstep that raises more, and what that \
                     raises leads back to it, so the internal events of one macrostep are not \
                     bounded",
                    held[takers[at].takes[0]]
                )
            })?;
            cascade_depth = cascade_depth.max(reach.chain);
            held_at_once = held_at_once.max(reach.held);
            followed_by = followed_by.max(reach.after);
        }
        // Each is sound, and so is the most of every link along the longest
        // chain: the bound takes the less.
        let (uniform_held, uniform_after) = generations(per_internal_event, cascade_depth);
        Ok(Some(InternalChains {
            per_internal_event,
            cascade_depth,
            held_at_once: held_at_once.min(uniform_held),
            followed_by: followed_by.min(uniform_after),
        }))
    }

    /// Whether a microstep that takes `transition`, written in `source`, can
    /// put an event on the internal queue
    /// ([`microstep_enqueues`](Self::microstep_enqueues)).
    fn microstep_raises(
        &mut self,
        source: &str,
        transition: &crate::model::Transition,
    ) -> Result<bool, String> {
        Ok(self.microstep_enqueues(source, transition)?.count > 0)
    }

    /// What a microstep that takes `transition`, written in `source`, can put
    /// on the internal queue, as Appendix D's microstep runs content: its
    /// content; the `<onexit>` of every state below its domain
    /// ([`Tree::transition_domain`]), any of which can be active and exited;
    /// and, for the states it can enter ([`Tree::entered`]), their `<onentry>`
    /// and `<initial>` content, the `done.state` events and the `<donedata>`
    /// errors of a `<final>` among them, and the default content of a
    /// `<history>` whose parent is among them or is the domain. A state below
    /// the domain that it can only exit runs no entry content. Both sets hold
    /// Appendix D's whatever the configuration, the records and the defaults
    /// are, so the answer can only overcount. A transition with no target
    /// exits and enters nothing. The events it names are gathered apart from
    /// the document's and added to them.
    fn microstep_enqueues(
        &mut self,
        source: &str,
        transition: &crate::model::Transition,
    ) -> Result<Enqueued, String> {
        let document_held = std::mem::take(&mut self.held);
        let document_raises_error = std::mem::replace(&mut self.may_raise_error, false);
        let count = self.microstep_count(source, transition);
        let mut events = std::mem::replace(&mut self.held, document_held);
        self.held.extend(events.iter().cloned());
        if self.may_raise_error {
            events.extend(
                ERROR_EVENTS
                    .iter()
                    .filter(|name| self.model.events.contains(**name))
                    .map(|name| (*name).to_string()),
            );
        }
        self.may_raise_error |= document_raises_error;
        Ok(Enqueued {
            count: count?,
            events,
        })
    }

    /// The most a microstep that takes `transition`, written in `source`, can
    /// enqueue ([`microstep_enqueues`](Self::microstep_enqueues)).
    fn microstep_count(
        &mut self,
        source: &str,
        transition: &crate::model::Transition,
    ) -> Result<usize, String> {
        let mut count = self.transition(transition)?;
        if transition.targets.is_empty() {
            return Ok(count);
        }
        let model = self.model;
        let tree = Tree::of(model);
        let domain = tree.transition_domain(source, &transition.targets);
        // The exit set: any state below the domain can be active, and is
        // exited with its `<onexit>`.
        let below = tree.below(domain);
        for id in &below {
            let Some(state) = model.states.get(*id) else {
                continue;
            };
            for block in &state.on_exit_blocks {
                count = count.saturating_add(self.block(block)?);
            }
        }
        // The entry set: only a state the microstep can enter runs its
        // `<onentry>` and its `<initial>` content, and only a `<final>` it
        // enters raises its `done.state` events and its `<donedata>` errors.
        // A state it only exits runs none of them.
        let entered = tree.entered(domain, &transition.targets);
        for id in &entered {
            let Some(state) = model.states.get(*id) else {
                continue;
            };
            for block in &state.on_entry_blocks {
                count = count.saturating_add(self.block(block)?);
            }
            count = count.saturating_add(self.block(&state.initial_transition_actions)?);
            if state.is_final {
                count = count.saturating_add(self.done_raised(state));
                if let Some(data) = &state.donedata {
                    count = count.saturating_add(self.donedata(data));
                }
            }
        }
        // A `<history>`'s default content runs when the history is entered
        // with no record: its parent is then entered, or is the domain the
        // history is a target below.
        for history in model.history_states.values() {
            let parent = history.parent.as_str();
            if domain == Some(parent) || entered.contains(&parent) {
                count = count.saturating_add(self.block(&history.default_actions)?);
            }
        }
        Ok(count)
    }

    /// The `done.state` events entering `state`, a `<final>`, raises, each
    /// held by its name: one for its parent when it is below a state, and one
    /// for the `<parallel>` above that parent, which completes when its
    /// regions are all in a `<final>`.
    fn done_raised(&mut self, state: &crate::model::State) -> usize {
        let Some(parent) = state.parent.as_deref() else {
            return 0;
        };
        self.held.insert(format!("done.state.{parent}"));
        let model = self.model;
        let parallel = model
            .states
            .get(parent)
            .and_then(|parent| parent.parent.as_deref())
            .filter(|above| model.states.get(*above).is_some_and(|s| s.is_parallel));
        match parallel {
            Some(parallel) => {
                self.held.insert(format!("done.state.{parallel}"));
                2
            }
            None => 1,
        }
    }

    /// `D`: the most eventless transitions one chain of microsteps can take.
    fn eventless_depth(&self) -> Result<usize, String> {
        let model = self.model;
        // Each eventless transition as its source and the states its targets
        // enter: a `<history>` enters its parent and states below it.
        let mut eventless: Vec<(&str, Vec<&str>)> = Vec::new();
        for (id, state) in &model.states {
            for transition in state.transitions.iter().filter(|t| t.event.is_empty()) {
                if transition.cond.contains("_event") {
                    return Err(format!(
                        "the condition of an eventless transition of `{id}` reads `_event`, \
                         which each internal event changes, so an eventless microstep can \
                         follow any of them"
                    ));
                }
                if transition.targets.is_empty() {
                    return Err(format!(
                        "an eventless transition of `{id}` has no target, so it can be taken \
                         again on the next microstep"
                    ));
                }
                let entered = transition
                    .targets
                    .iter()
                    .map(|target| match model.history_states.get(target) {
                        Some(history) => history.parent.as_str(),
                        None => target.as_str(),
                    })
                    .collect();
                eventless.push((id.as_str(), entered));
            }
        }
        let tree = Tree::of(model);
        let next: Vec<Vec<usize>> = eventless
            .iter()
            .map(|(_, entered)| {
                (0..eventless.len())
                    .filter(|&j| entered.iter().any(|t| tree.coexist(t, eventless[j].0)))
                    .collect()
            })
            .collect();
        let mut longest: Vec<Option<usize>> = vec![None; eventless.len()];
        let mut on_path = vec![false; eventless.len()];
        let mut depth = 0usize;
        for start in 0..eventless.len() {
            let from = longest_chain(start, &next, &mut longest, &mut on_path).map_err(|at| {
                format!(
                    "the eventless transitions of `{}` can follow one another in a cycle, so \
                     the microsteps of one macrostep are not bounded",
                    eventless[at].0
                )
            })?;
            depth = depth.max(from);
        }
        Ok(depth)
    }
}

/// What a branch of an `<if>` taken after `failed` errors of its conditions
/// enqueues when the `<if>` ends its block: the errors and the whole branch,
/// since the block ends after the chain whatever the branch does, or, when no
/// condition failed, what the branch enqueues when it ends the block itself.
fn after_conditions(failed: usize, run: Cost) -> usize {
    if failed > 0 {
        failed.saturating_add(run.worst())
    } else {
        run.ends
    }
}

/// The most transitions on a chain from `start` through `next`, or a
/// transition on a cycle when the chain can return to one it has taken.
fn longest_chain(
    start: usize,
    next: &[Vec<usize>],
    longest: &mut [Option<usize>],
    on_path: &mut [bool],
) -> Result<usize, usize> {
    if let Some(known) = longest[start] {
        return Ok(known);
    }
    if on_path[start] {
        return Err(start);
    }
    on_path[start] = true;
    let mut below = 0usize;
    for &following in &next[start] {
        below = below.max(longest_chain(following, next, longest, on_path)?);
    }
    on_path[start] = false;
    longest[start] = Some(below + 1);
    Ok(below + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::{AlgorithmValueType, SceType};
    use crate::model::{Param, State, Transition, Variable};

    /// A document built state by state, as the static lowering leaves one.
    #[derive(Default)]
    struct Doc {
        model: SCXMLModel,
    }

    impl Doc {
        fn new() -> Self {
            Self::default()
        }

        fn add(
            mut self,
            id: &str,
            parent: Option<&str>,
            is_final: bool,
            is_parallel: bool,
        ) -> Self {
            self.model.states.insert(
                id.to_string(),
                State {
                    id: id.to_string(),
                    parent: parent.map(str::to_string),
                    is_final,
                    is_parallel,
                    ..State::default()
                },
            );
            self
        }

        fn state(self, id: &str, parent: Option<&str>) -> Self {
            self.add(id, parent, false, false)
        }

        fn final_state(self, id: &str, parent: Option<&str>) -> Self {
            self.add(id, parent, true, false)
        }

        fn parallel(self, id: &str, parent: Option<&str>) -> Self {
            self.add(id, parent, false, true)
        }

        fn entry(mut self, id: &str, block: Vec<Action>) -> Self {
            self.model
                .states
                .get_mut(id)
                .expect("the state is added first")
                .on_entry_blocks
                .push(block);
            self
        }

        fn exit(mut self, id: &str, block: Vec<Action>) -> Self {
            self.model
                .states
                .get_mut(id)
                .expect("the state is added first")
                .on_exit_blocks
                .push(block);
            self
        }

        /// `id`'s `<initial>` transition runs `block`.
        fn initial(mut self, id: &str, block: Vec<Action>) -> Self {
            self.model
                .states
                .get_mut(id)
                .expect("the state is added first")
                .initial_transition_actions = block;
            self
        }

        /// A `<history>` `id` of `parent`, of `kind` (`shallow` or `deep`),
        /// whose default transition targets `default_target` and runs
        /// `default_actions`.
        fn history(
            mut self,
            id: &str,
            parent: &str,
            kind: &str,
            default_target: &str,
            default_actions: Vec<Action>,
        ) -> Self {
            self.model.history_states.insert(
                id.to_string(),
                crate::model::HistoryInfo {
                    parent: parent.to_string(),
                    history_type: kind.to_string(),
                    default_target: default_target.to_string(),
                    default_targets: vec![default_target.to_string()],
                    default_actions,
                    ..crate::model::HistoryInfo::default()
                },
            );
            self
        }

        fn transition(mut self, id: &str, transition: Transition) -> Self {
            self.model
                .states
                .get_mut(id)
                .expect("the state is added first")
                .transitions
                .push(transition);
            self
        }

        /// The document names `event`, as the analyzer records an event a
        /// raise site of generated code needs a member for.
        fn names(mut self, event: &str) -> Self {
            self.model.events.insert(event.to_string());
            self
        }

        /// The document declares `id`, a `list<uint8>[capacity]` variable.
        fn list(mut self, id: &str, capacity: u32) -> Self {
            self.model.variables.push(bounded_list(id, capacity));
            self
        }

        fn bound(&self) -> InternalQueueBound {
            InternalQueueBound::of(&self.model)
        }
    }

    /// A `sce-static` variable typed `list<uint8>[capacity]`, as the parser
    /// leaves one.
    fn bounded_list(id: &str, capacity: u32) -> Variable {
        Variable {
            id: id.to_string(),
            value_type: Some(AlgorithmValueType::List {
                elem: Box::new(AlgorithmValueType::Scalar(SceType::Uint8)),
                max: Some(crate::forge::value_type::Bound::of(capacity)),
            }),
            ..Variable::default()
        }
    }

    fn raise(event: &str) -> Action {
        Action {
            action_type: "raise".to_string(),
            event: event.to_string(),
            ..Action::default()
        }
    }

    /// An `<assign>` the static lowering marked as one that can fail.
    fn failing_assign() -> Action {
        Action {
            action_type: "assign".to_string(),
            location: "x".to_string(),
            native_code: "self.x.checked_add(1)".to_string(),
            native_fails: true,
            ..Action::default()
        }
    }

    /// An `<sce:action>` with one argument, read from its event's payload.
    fn native_action(name: &str) -> Action {
        Action {
            action_type: "native_action".to_string(),
            native_action_name: name.to_string(),
            params: vec![Param {
                name: "n".to_string(),
                expr: "_event.data.n".to_string(),
                ..Param::default()
            }],
            ..Action::default()
        }
    }

    /// An `<sce:action>` with no argument: a bare host call.
    fn bare_native_action(name: &str) -> Action {
        Action {
            action_type: "native_action".to_string(),
            native_action_name: name.to_string(),
            ..Action::default()
        }
    }

    fn on(event: &str, target: &str, actions: Vec<Action>) -> Transition {
        Transition {
            event: event.to_string(),
            target: target.to_string(),
            targets: if target.is_empty() {
                Vec::new()
            } else {
                vec![target.to_string()]
            },
            actions,
            ..Transition::default()
        }
    }

    fn eventless(target: &str) -> Transition {
        on("", target, Vec::new())
    }

    fn chain(per_microstep: usize, eventless_depth: usize) -> InternalQueueBound {
        InternalQueueBound::Proven {
            bound: per_microstep * (1 + eventless_depth),
            case: ProvenCase::Chain {
                per_microstep,
                eventless_depth,
            },
        }
    }

    /// A cascade with no eventless transition: `per_microstep` events before
    /// the first dequeue, each taken one enqueuing at most `per_internal_event`
    /// more, along chains of `cascade_depth`.
    fn cascade(
        per_microstep: usize,
        per_internal_event: usize,
        cascade_depth: usize,
    ) -> InternalQueueBound {
        InternalQueueBound::Proven {
            bound: per_microstep * per_internal_event.pow(cascade_depth as u32),
            case: ProvenCase::Cascade {
                per_microstep,
                eventless_depth: 0,
                per_internal_event,
                cascade_depth,
                held_at_once: per_internal_event.pow(cascade_depth as u32),
                followed_by: (1..=cascade_depth)
                    .map(|link| per_internal_event.pow(link as u32) as u128)
                    .sum(),
            },
        }
    }

    fn not_proven_because(bound: &InternalQueueBound, words: &str) {
        match bound {
            InternalQueueBound::NotProven { reason } => assert!(
                reason.contains(words),
                "the reason should name `{words}`: {reason}"
            ),
            proven => panic!("expected no proven depth ({words}), got {proven:?}"),
        }
    }

    /// Two states and two events, nothing raised: the internal queue has no
    /// slot, and the policy says so.
    #[test]
    fn a_document_that_raises_nothing_has_a_queue_of_depth_zero() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .transition("a", on("go", "b", Vec::new()))
            .transition("b", on("stop", "a", Vec::new()));
        let bound = doc.bound();
        assert_eq!(
            bound,
            InternalQueueBound::Proven {
                bound: 0,
                case: ProvenCase::NothingRaises
            }
        );
        assert_eq!(bound.depth(), Some(0));
        assert!(bound.basis().starts_with("Proven depth 0:"));
    }

    /// One `<raise>` in one block and no eventless transition: one event a
    /// microstep, one microstep before the first internal dequeue.
    #[test]
    fn a_raise_in_one_block_with_no_eventless_transition_is_a_depth_of_one() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .transition("a", on("go", "b", vec![raise("note")]));
        assert_eq!(doc.bound(), chain(1, 0));
        assert_eq!(doc.bound().depth(), Some(1));
    }

    /// Two eventless transitions in a row: the event's microstep and the two
    /// eventless ones, each of which can enter `b` or `c` and run what it
    /// raises.
    #[test]
    fn an_eventless_chain_of_two_is_three_microsteps() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .state("d", None)
            .entry("b", vec![raise("note")])
            .transition("a", on("go", "b", Vec::new()))
            .transition("b", eventless("c"))
            .transition("c", eventless("d"));
        assert_eq!(doc.bound(), chain(1, 2));
        assert_eq!(doc.bound().depth(), Some(3));
    }

    /// An eventless transition whose source is an ancestor of the state the
    /// one before it entered follows it: the compound is still active.
    #[test]
    fn an_eventless_transition_of_an_ancestor_follows_one_into_its_child() {
        let doc = Doc::new()
            .state("a", None)
            .state("c", None)
            .state("c1", Some("c"))
            .state("c2", Some("c"))
            .state("out", None)
            .entry("c2", vec![raise("note")])
            .transition("a", on("go", "c1", Vec::new()))
            .transition("c1", eventless("c2"))
            .transition("c", eventless("out"));
        assert_eq!(doc.bound(), chain(1, 2));
    }

    #[test]
    fn an_eventless_cycle_is_not_proven() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .entry("b", vec![raise("note")])
            .transition("a", on("go", "b", Vec::new()))
            .transition("b", eventless("c"))
            .transition("c", eventless("b"));
        not_proven_because(&doc.bound(), "cycle");
    }

    /// Two regions of a `<parallel>`, each with an eventless transition: the
    /// second can be enabled by what the first's microstep did, and the first
    /// by the second's, so no chain length is proven.
    #[test]
    fn eventless_transitions_in_two_regions_can_follow_each_other() {
        let doc = Doc::new()
            .state("idle", None)
            .parallel("p", None)
            .state("ra", Some("p"))
            .state("a1", Some("ra"))
            .state("a2", Some("ra"))
            .state("rb", Some("p"))
            .state("b1", Some("rb"))
            .state("b2", Some("rb"))
            .entry("a2", vec![raise("note")])
            .transition("idle", on("go", "p", Vec::new()))
            .transition("a1", eventless("a2"))
            .transition("b1", eventless("b2"));
        not_proven_because(&doc.bound(), "cycle");
    }

    /// Two regions of a `<parallel>` take one event in one microstep, and the
    /// content of each raises: a printed body, as the engine, runs both
    /// transitions' content before the first dequeue (docs/adr/0168, stage 3),
    /// and each block counts toward what one microstep enqueues, beside the
    /// `done.state.p` every `<parallel>` is counted for (`done_events`).
    #[test]
    fn two_regions_raising_on_one_event_count_both_raises() {
        let doc = Doc::new()
            .state("idle", None)
            .parallel("p", None)
            .state("ra", Some("p"))
            .state("a1", Some("ra"))
            .state("rb", Some("p"))
            .state("b1", Some("rb"))
            .transition("idle", on("go", "p", Vec::new()))
            .transition("a1", on("step", "", vec![raise("left")]))
            .transition("b1", on("step", "", vec![raise("right")]));
        assert_eq!(doc.bound(), chain(3, 0));
        assert_eq!(doc.bound().depth(), Some(3));
    }

    /// An internal event both regions of a `<parallel>` take starts one
    /// microstep of both transitions, so what the two raise for it is summed:
    /// `note` enqueues two, which lead nowhere further. A microstep counts
    /// `note`, the two raises and the `done.state.p` every `<parallel>` is
    /// counted for (`done_events`).
    #[test]
    fn an_internal_event_two_regions_take_enqueues_what_both_raise() {
        let doc = Doc::new()
            .state("idle", None)
            .parallel("p", None)
            .state("ra", Some("p"))
            .state("a1", Some("ra"))
            .state("rb", Some("p"))
            .state("b1", Some("rb"))
            .transition("idle", on("go", "p", vec![raise("note")]))
            .transition("a1", on("note", "", vec![raise("left")]))
            .transition("b1", on("note", "", vec![raise("right")]));
        let bound = doc.bound();
        assert_eq!(
            bound,
            InternalQueueBound::Proven {
                bound: 8,
                case: ProvenCase::Cascade {
                    per_microstep: 4,
                    eventless_depth: 0,
                    per_internal_event: 2,
                    cascade_depth: 1,
                    held_at_once: 2,
                    followed_by: 2,
                },
            }
        );
        assert!(
            bound.basis().contains("4 x (1 + 0) x 2^1 = 8"),
            "{}",
            bound.basis()
        );
    }

    /// Each internal event taken changes `_event`, so an eventless condition
    /// that reads it can enable a microstep after any of them.
    #[test]
    fn an_eventless_condition_that_reads_the_event_is_not_proven() {
        let mut reads_event = eventless("b");
        reads_event.cond = "_event.name == 'note'".to_string();
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .entry("a", vec![raise("note")])
            .transition("a", reads_event);
        not_proven_because(&doc.bound(), "_event");
    }

    #[test]
    fn a_targetless_eventless_transition_is_not_proven() {
        let doc = Doc::new()
            .state("a", None)
            .entry("a", vec![raise("note")])
            .transition("a", eventless(""));
        not_proven_because(&doc.bound(), "no target");
    }

    /// A transition on the error a statement raises takes it off the internal
    /// queue and starts a microstep, which raises it again where it runs the
    /// failing statement, in the `<onentry>` of the state it enters again or
    /// in its own content, and leaves its own state active to take that error.
    #[test]
    fn a_transition_on_error_execution_that_runs_the_failing_content_is_not_proven() {
        let reentering = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .entry("a", vec![failing_assign()])
            .transition("a", on("error.execution", "a", Vec::new()));
        not_proven_because(&reentering.bound(), "error.execution");

        let wildcard = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .entry("a", vec![failing_assign()])
            .transition("a", on("error.*", "a", Vec::new()));
        not_proven_because(&wildcard.bound(), "error.execution");

        let staying = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .entry("a", vec![failing_assign()])
            .transition("a", on("error.execution", "", vec![failing_assign()]));
        not_proven_because(&staying.bound(), "error.execution");
    }

    /// A transition on the error a statement raises that leaves for a state
    /// that takes no error raises it once more, in the `<onexit>` of what it
    /// leaves or in its own content, and the error is dequeued where nothing
    /// takes it: the chain ends after it. The handler is written in `a`, which
    /// no transition the macrostep can take enters again.
    #[test]
    fn a_transition_on_error_execution_that_leaves_for_a_state_that_takes_none_is_proven() {
        let exiting = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .exit("a", vec![failing_assign()])
            .transition("a", on("error.execution", "b", Vec::new()));
        assert_eq!(exiting.bound(), cascade(1, 1, 1));

        let in_content = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .entry("a", vec![failing_assign()])
            .transition("a", on("error.execution", "b", vec![failing_assign()]));
        assert_eq!(in_content.bound(), cascade(2, 1, 1));
    }

    /// The same handler where `b` returns to `a` on an event the handler's
    /// own microstep raises before the error: that event is dequeued first,
    /// `a` is active again when the error is, and the handler runs for ever.
    #[test]
    fn a_handler_whose_state_an_earlier_event_enters_again_is_not_proven() {
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .entry("a", vec![failing_assign()])
            .transition(
                "a",
                on(
                    "error.execution",
                    "b",
                    vec![raise("back"), failing_assign()],
                ),
            )
            .transition("b", on("back", "a", Vec::new()));
        not_proven_because(&doc.bound(), "`error.execution` starts a microstep");
    }

    /// An internal event the microstep that takes it leaves no state to take
    /// ends its chain, unless an event queued before it can enter that state
    /// again: `go` raises `x`, `a` takes `x` into `b` and raises `y` and
    /// `x`, and `b` takes `y` back into `a` before `x` is dequeued, so `x` is
    /// taken in `a` again and again.
    #[test]
    fn an_event_queued_before_another_can_enter_the_state_that_takes_it() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .transition("a", on("go", "", vec![raise("x")]))
            .transition("a", on("x", "b", vec![raise("y"), raise("x")]))
            .transition("b", on("y", "a", Vec::new()));
        not_proven_because(&doc.bound(), "`x` starts a microstep that raises more");
    }

    /// A macrostep whose handler of an error leaves for a state that takes
    /// none: the first microstep's two errors, and the one each handler's
    /// content raises, four internal events, five microsteps.
    #[test]
    fn a_macrostep_whose_handler_leaves_the_failing_state_has_a_length() {
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .entry("a", vec![failing_assign()])
            .transition("a", on("error.execution", "b", vec![failing_assign()]));
        let length = MacrostepLength::of(&doc.model).expect("a macrostep has a length");
        assert_eq!(
            length,
            MacrostepLength {
                eventless_depth: 0,
                internal_events: 4,
            }
        );
        assert_eq!(length.microsteps(), 5);
    }

    /// A transition on `error.execution` that leaves the state whose
    /// `<onentry>` raised it does not run that entry again, and `b` runs
    /// nothing that fails: the error leads nowhere further, and the queue
    /// holds the one error the entry raised.
    #[test]
    fn a_transition_on_error_execution_that_leaves_the_failing_entry_is_proven() {
        for event in ["error.execution", "error.*"] {
            let doc = Doc::new()
                .names("error.execution")
                .state("a", None)
                .state("b", None)
                .entry("a", vec![failing_assign()])
                .transition("a", on(event, "b", Vec::new()));
            assert_eq!(doc.bound(), chain(1, 0), "a transition on `{event}`");
        }
    }

    /// The same transition in a document where nothing can fail takes no
    /// internal event: the error it names is never raised.
    #[test]
    fn a_transition_on_an_error_nothing_raises_is_proven() {
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .entry("a", vec![raise("note")])
            .transition("a", on("error.execution", "b", Vec::new()));
        assert_eq!(doc.bound(), chain(1, 0));
    }

    /// A transition on a raised event whose microstep enqueues nothing, the
    /// states below its domain included: what the events raised before the
    /// first dequeue start adds nothing, so the queue holds what the first
    /// microstep raised, in the order it raised it.
    #[test]
    fn a_raised_event_answered_by_a_microstep_that_raises_nothing_is_proven() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .transition("a", on("go", "b", vec![raise("x"), raise("y")]))
            .transition("b", on("x", "c", Vec::new()))
            .transition("c", on("y", "a", Vec::new()));
        assert_eq!(doc.bound(), chain(2, 0));
    }

    /// The same, with a transition on the raised event that has no target:
    /// it exits and enters nothing, so only its own content is judged, and an
    /// eventless transition that raises nothing may follow it.
    #[test]
    fn a_targetless_answer_and_a_quiet_eventless_transition_are_proven() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .entry("c", vec![bare_native_action("arrived")])
            .transition("a", on("go", "b", vec![raise("x")]))
            .transition("b", on("x", "", vec![bare_native_action("noted")]))
            .transition("b", eventless("c"));
        assert_eq!(doc.bound(), chain(1, 1));
    }

    /// A state a transition on a raised event enters raises on entry: the
    /// microstep can enqueue again, and nothing bounds the chain.
    #[test]
    fn a_raised_event_whose_microstep_can_raise_again_is_not_proven() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .entry("b", vec![raise("x")])
            .transition("a", on("x", "b", Vec::new()))
            .transition("b", on("x", "a", Vec::new()));
        not_proven_because(&doc.bound(), "raises more");
    }

    /// A state outside the domain of the transition on the raised event may
    /// raise: the microstep neither exits nor enters it.
    #[test]
    fn a_raising_state_outside_the_domain_keeps_the_bound() {
        let doc = Doc::new()
            .state("a", None)
            .state("p", None)
            .state("p1", Some("p"))
            .state("p2", Some("p"))
            .entry("a", vec![raise("x")])
            .transition("a", on("go", "p1", Vec::new()))
            .transition("p1", on("x", "p2", Vec::new()));
        assert_eq!(doc.bound(), chain(1, 0));
        // Its domain is `p`, so it exits `p1` and enters `p2` and nothing
        // above them. One on the same event that leaves `p` for `a` enters
        // `a`, whose entry raises `x` again; `a` takes no `x`, and nothing
        // the macrostep takes leaves `a`, so the chain ends there.
        let leaving = doc.transition("p2", on("x", "a", Vec::new()));
        assert_eq!(leaving.bound(), cascade(1, 1, 1));
        // With one in `a` that takes `x` back into `p2`, whose entry raises
        // it too, the two take each other's `x` for ever.
        let returning = leaving
            .entry("p2", vec![raise("x")])
            .transition("a", on("x", "p2", Vec::new()));
        not_proven_because(&returning.bound(), "raises more");
    }

    /// An eventless transition can follow the microstep a raised event starts,
    /// and one that raises keeps the chain going.
    #[test]
    fn a_raising_eventless_transition_beside_an_answered_event_is_not_proven() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .transition("a", on("go", "b", vec![raise("x")]))
            .transition("b", on("x", "", Vec::new()))
            .transition("b", on("", "c", vec![raise("note")]));
        not_proven_because(&doc.bound(), "eventless transition of `b`");
    }

    /// A guard that can fail is asked again for each internal event taken, and
    /// raises each time.
    #[test]
    fn a_fallible_guard_beside_an_answered_event_is_not_proven() {
        let mut fallible = on("go", "b", Vec::new());
        fallible.native_guard_fails = true;
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .transition("a", on("start", "", vec![raise("x")]))
            .transition("a", on("x", "", Vec::new()))
            .transition("a", fallible);
        not_proven_because(
            &doc.bound(),
            "a guard of a transition with an event can fail",
        );
    }

    /// A transition on a raised event that leaves the state whose `<onentry>`
    /// raised it exits that state and does not enter it, so its microstep runs
    /// none of that entry content: the event leads nowhere further, and the
    /// queue holds the one the entry raised. The same transition back into
    /// the state enters it again, and the event leads back to itself.
    #[test]
    fn a_transition_on_a_raised_event_runs_the_entry_of_what_it_enters() {
        let leaving = Doc::new()
            .state("a", None)
            .state("b", None)
            .entry("a", vec![raise("go")])
            .transition("a", on("go", "b", Vec::new()));
        assert_eq!(leaving.bound(), chain(1, 0));

        let returning = Doc::new()
            .state("a", None)
            .state("b", None)
            .entry("a", vec![raise("go")])
            .transition("a", on("go", "a", Vec::new()));
        not_proven_because(&returning.bound(), "`go`");
    }

    /// A microstep runs the `<onexit>` of what it exits, which may be any
    /// state below its domain: `b`'s exit raises `y` in the microstep `x`
    /// starts, and `y` leads nowhere further.
    #[test]
    fn the_exit_content_of_a_state_below_the_domain_is_counted() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .exit("b", vec![raise("y")])
            .transition("a", on("go", "b", vec![raise("x")]))
            .transition("b", on("x", "c", Vec::new()))
            .transition("c", on("y", "", Vec::new()));
        assert_eq!(
            doc.bound(),
            InternalQueueBound::Proven {
                bound: 2,
                case: ProvenCase::Cascade {
                    per_microstep: 2,
                    eventless_depth: 0,
                    per_internal_event: 1,
                    cascade_depth: 1,
                    held_at_once: 1,
                    followed_by: 1,
                },
            }
        );
    }

    /// A microstep into one region of a `<parallel>` enters every region,
    /// so `r2a`'s entry raises `y` in it; `idle`, below the same domain,
    /// is only exited, and its entry, which raised `x`, does not run again.
    #[test]
    fn a_microstep_into_a_parallel_enters_every_region_and_not_what_it_leaves() {
        let doc = Doc::new()
            .state("outer", None)
            .state("idle", Some("outer"))
            .parallel("p", Some("outer"))
            .state("r1", Some("p"))
            .state("r1a", Some("r1"))
            .state("r2", Some("p"))
            .state("r2a", Some("r2"))
            .entry("idle", vec![raise("x")])
            .entry("r2a", vec![raise("y")])
            .transition("idle", on("x", "r1a", Vec::new()));
        // `R`: the two entries and the `done.state.p` every `<parallel>` is
        // counted for; `r`: `r2a`'s `y`, which no transition takes.
        assert_eq!(
            doc.bound(),
            InternalQueueBound::Proven {
                bound: 3,
                case: ProvenCase::Cascade {
                    per_microstep: 3,
                    eventless_depth: 0,
                    per_internal_event: 1,
                    cascade_depth: 1,
                    held_at_once: 1,
                    followed_by: 1,
                },
            }
        );
    }

    /// A microstep that enters a compound state by default runs its
    /// `<initial>` content: `b`'s raises `y`. `a`, which it exits, runs
    /// no `<initial>` content again, so `a`'s `x` does not lead back to
    /// itself.
    #[test]
    fn a_microstep_runs_the_initial_content_of_what_it_enters_alone() {
        let doc = Doc::new()
            .state("outer", None)
            .state("a", Some("outer"))
            .state("a1", Some("a"))
            .state("b", Some("outer"))
            .state("b1", Some("b"))
            .initial("a", vec![raise("x")])
            .initial("b", vec![raise("y")])
            .transition("a1", on("x", "b", Vec::new()));
        assert_eq!(
            doc.bound(),
            InternalQueueBound::Proven {
                bound: 2,
                case: ProvenCase::Cascade {
                    per_microstep: 2,
                    eventless_depth: 0,
                    per_internal_event: 1,
                    cascade_depth: 1,
                    held_at_once: 1,
                    followed_by: 1,
                },
            }
        );
    }

    /// A transition to a `<history>` enters what its record holds, or its
    /// default: `room`, the default content's `y`, and any child of `room`
    /// a shallow record can hold, `second`'s `z` among them, though the
    /// default names `first`. `idle`, which it exits, does not run its
    /// entry's `x` again. `R` is the three blocks, `r` is `y` and `z`.
    #[test]
    fn a_microstep_to_a_shallow_history_enters_what_its_record_can_hold() {
        let doc = Doc::new()
            .state("outer", None)
            .state("idle", Some("outer"))
            .state("room", Some("outer"))
            .state("first", Some("room"))
            .state("second", Some("room"))
            .entry("idle", vec![raise("x")])
            .entry("second", vec![raise("z")])
            .history("room_h", "room", "shallow", "first", vec![raise("y")])
            .transition("idle", on("x", "room_h", Vec::new()));
        assert_eq!(
            doc.bound(),
            InternalQueueBound::Proven {
                bound: 6,
                case: ProvenCase::Cascade {
                    per_microstep: 3,
                    eventless_depth: 0,
                    per_internal_event: 2,
                    cascade_depth: 1,
                    held_at_once: 2,
                    followed_by: 2,
                },
            }
        );
    }

    /// A deep record can hold any state below the history's parent: `w2`,
    /// below `wing`, whose default the history names, is among what the
    /// microstep can enter, and `idle`, which it exits, is not.
    #[test]
    fn a_microstep_to_a_deep_history_enters_any_state_below_its_parent() {
        let doc = Doc::new()
            .state("outer", None)
            .state("idle", Some("outer"))
            .state("room", Some("outer"))
            .state("wing", Some("room"))
            .state("w1", Some("wing"))
            .state("w2", Some("wing"))
            .entry("idle", vec![raise("x")])
            .entry("w2", vec![raise("z")])
            .history("room_h", "room", "deep", "wing", vec![raise("y")])
            .transition("idle", on("x", "room_h", Vec::new()));
        assert_eq!(
            doc.bound(),
            InternalQueueBound::Proven {
                bound: 6,
                case: ProvenCase::Cascade {
                    per_microstep: 3,
                    eventless_depth: 0,
                    per_internal_event: 2,
                    cascade_depth: 1,
                    held_at_once: 2,
                    followed_by: 2,
                },
            }
        );
    }

    #[test]
    fn a_foreach_whose_body_raises_is_not_proven() {
        let foreach = Action {
            action_type: "foreach".to_string(),
            native_loop: "for item in self.items.clone()".to_string(),
            actions: vec![raise("tick")],
            ..Action::default()
        };
        let doc = Doc::new().state("a", None).entry("a", vec![foreach]);
        not_proven_because(&doc.bound(), "<foreach>");
    }

    /// A `<foreach>` over the list `array` whose body is `body`.
    fn foreach_over(array: &str, body: Vec<Action>) -> Action {
        Action {
            action_type: "foreach".to_string(),
            array: array.to_string(),
            native_loop: format!("for item in self.{array}.clone()"),
            actions: body,
            ..Action::default()
        }
    }

    /// A `<foreach>` over a list the document bounds runs its body at most as
    /// many times as the bound, so a body that raises one event raises that
    /// many (docs/adr/0086, section 6.3).
    #[test]
    fn a_foreach_over_a_bounded_list_raises_once_per_pass() {
        for capacity in [1u32, 4, 64] {
            let doc = Doc::new()
                .list("items", capacity)
                .state("a", None)
                .entry("a", vec![foreach_over("items", vec![raise("tick")])]);
            assert_eq!(doc.bound(), chain(capacity as usize, 0), "{capacity}");
        }
    }

    /// Nested loops multiply their bounds, a state's own `<datamodel>` bounds
    /// a list as the document's does, and what the body raises beside the
    /// inner loop is counted once per outer pass.
    #[test]
    fn nested_foreaches_multiply_their_bounds() {
        let mut doc = Doc::new().list("rows", 3).state("a", None);
        doc.model
            .states
            .get_mut("a")
            .expect("the state is added first")
            .datamodel
            .push(bounded_list("cells", 4));
        let inner = foreach_over("cells", vec![raise("cell")]);
        let outer = foreach_over("rows", vec![inner, raise("row")]);
        assert_eq!(doc.entry("a", vec![outer]).bound(), chain(3 * 4 + 3, 0));
    }

    /// A `<foreach>` over a list the payload holds, and one inside it over a
    /// list each of its items holds, run their bodies at most as many times as
    /// the bounds their types declare, multiplied (docs/adr/0086, section 6.3):
    /// three items of at most four tags each raise twelve events, and a loop
    /// over the tags of one item, reached by an index, four more. The item's
    /// list is read in the scope of the item's own document.
    #[test]
    fn nested_foreaches_over_a_payload_multiply_the_bounds_its_type_declares() {
        use crate::forge::value_type::{ScopedRecord, TypeScope, WrittenType};
        let ty = |text: &str| {
            WrittenType::read(text)
                .expect("a type")
                .bounded()
                .expect("every bound stated")
        };
        let mut doc = Doc::new().state("a", None);
        let schema = crate::forge::model::EventSchemaModel {
            name: "event_batch".to_string(),
            event_name: "batch.sent".to_string(),
            fields: Vec::new(),
            payload_none: false,
            datamodel_markers: Vec::new(),
            revision: None,
            source_location: None,
        };
        doc.model
            .imported_event_schemas
            .insert("batch.sent".to_string(), schema.clone());
        doc.model
            .imported_records
            .insert("Batch".to_string(), schema);
        let mut batch_scope = TypeScope::default();
        batch_scope.records.insert(
            "Item".to_string(),
            ScopedRecord {
                identity: "event_batch_item".to_string(),
                name: "event_batch_item".to_string(),
                fields: vec![("tags".to_string(), ty("list<string[8]>[4]"))],
                scope: TypeScope::default(),
                added: Default::default(),
                lineage: Default::default(),
            },
        );
        doc.model.imported_type_scope.records.insert(
            "Batch".to_string(),
            ScopedRecord {
                identity: "event_batch".to_string(),
                name: "event_batch".to_string(),
                fields: vec![("items".to_string(), ty("list<record:Item>[3]"))],
                scope: batch_scope,
                added: Default::default(),
                lineage: Default::default(),
            },
        );
        let mut inner = foreach_over("row.tags", vec![raise("tag")]);
        inner.item = "word".to_string();
        let mut outer = foreach_over("_event.data.items", vec![inner]);
        outer.item = "row".to_string();
        // A list reached through an index is the list of every element alike.
        let mut first = foreach_over("_event.data.items[0].tags", vec![raise("first")]);
        first.item = "word".to_string();
        let doc = doc.transition("a", on("batch.sent", "a", vec![outer, first]));
        assert_eq!(doc.bound(), chain(3 * 4 + 4, 0));
    }

    /// A pass whose body raises and then fails ends the block in its last
    /// pass, after the passes before it ran whole: `(N - 1) x 1 + 2`, more than
    /// the `N` the passes that run to their end raise.
    #[test]
    fn an_error_in_the_last_pass_follows_the_passes_before_it() {
        let doc = Doc::new()
            .names("error.execution")
            .list("items", 4)
            .state("a", None)
            .entry(
                "a",
                vec![foreach_over("items", vec![raise("tick"), failing_assign()])],
            );
        assert_eq!(doc.bound(), chain(3 + 2, 0));
    }

    /// A name that is no list the document bounds gives the loop no count.
    #[test]
    fn a_foreach_over_what_is_not_a_bounded_list_is_not_proven() {
        let mut scalar = bounded_list("count", 4);
        scalar.value_type = Some(AlgorithmValueType::Scalar(SceType::Uint8));
        let mut unbounded = bounded_list("open", 4);
        unbounded.value_type = unbounded.value_type.map(|ty| ty.split_outer_bound().0);
        for array in ["count", "open", "missing"] {
            let mut doc = Doc::new().state("a", None);
            doc.model.variables.push(scalar.clone());
            doc.model.variables.push(unbounded.clone());
            let doc = doc.entry("a", vec![foreach_over(array, vec![raise("tick")])]);
            not_proven_because(&doc.bound(), &format!("`{array}` is not a list"));
        }
    }

    /// A `<foreach>` whose body only fails ends its block at the first error,
    /// so it raises one however many items it walks.
    #[test]
    fn a_foreach_whose_body_only_fails_raises_one_error() {
        let foreach = Action {
            action_type: "foreach".to_string(),
            native_loop: "for item in self.items.clone()".to_string(),
            actions: vec![failing_assign(), failing_assign()],
            ..Action::default()
        };
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![foreach]);
        assert_eq!(doc.bound(), chain(1, 0));
    }

    /// A compound state with a `<final>` child raises `done.state.<id>` once
    /// in a microstep, whichever child it enters.
    #[test]
    fn a_compound_with_a_final_child_counts_its_done_event() {
        let doc = Doc::new()
            .state("c", None)
            .state("s", Some("c"))
            .final_state("f", Some("c"))
            .transition("s", on("go", "f", Vec::new()));
        assert_eq!(doc.bound(), chain(1, 0));

        // The transition that takes the done event exits `f` and enters
        // `after`: a `<final>` raises as it is entered, so the microstep the
        // done event starts raises nothing.
        let taken = Doc::new()
            .state("c", None)
            .state("s", Some("c"))
            .final_state("f", Some("c"))
            .state("after", None)
            .transition("s", on("go", "f", Vec::new()))
            .transition("c", on("done.state.c", "after", Vec::new()));
        assert_eq!(taken.bound(), chain(1, 0));
    }

    /// A done event whose transition enters another `<final>` raises that
    /// one's parent's done event, which leads nowhere further: the chain is
    /// one long, and each internal event taken enqueues at most one more,
    /// so the queue never holds more than the first microstep raised.
    #[test]
    fn a_chain_of_done_events_is_bounded_by_its_length() {
        let doc = Doc::new()
            .state("outer", None)
            .state("inner", Some("outer"))
            .state("a", Some("inner"))
            .final_state("inner_done", Some("inner"))
            .final_state("outer_done", Some("outer"))
            .state("after", None)
            .transition("a", on("go", "inner_done", Vec::new()))
            .transition("outer", on("done.state.inner", "outer_done", Vec::new()))
            .transition("outer", on("done.state.outer", "after", Vec::new()));
        let bound = doc.bound();
        assert_eq!(
            bound,
            InternalQueueBound::Proven {
                bound: 2,
                case: ProvenCase::Cascade {
                    per_microstep: 2,
                    eventless_depth: 0,
                    per_internal_event: 1,
                    cascade_depth: 1,
                    held_at_once: 1,
                    followed_by: 1,
                },
            }
        );
        assert!(
            bound.basis().contains("2 x (1 + 0) x 1^1 = 2"),
            "{}",
            bound.basis()
        );
    }

    /// A done event whose transition enters a `<final>` of the same state
    /// raises that done event again: no chain of them is bounded.
    #[test]
    fn a_done_event_that_raises_itself_is_not_proven() {
        let doc = Doc::new()
            .state("c", None)
            .state("s", Some("c"))
            .final_state("f", Some("c"))
            .transition("s", on("go", "f", Vec::new()))
            .transition("c", on("done.state.c", "f", Vec::new()));
        not_proven_because(
            &doc.bound(),
            "`done.state.c` starts a microstep that raises more",
        );
    }

    /// A `<final>` of a region raises its region's done event and, the
    /// `<parallel>` above it completing, the `<parallel>`'s: the microstep that
    /// enters it enqueues both.
    #[test]
    fn a_final_of_a_region_raises_its_regions_done_event_and_its_parallels() {
        let doc = Doc::new()
            .state("idle", None)
            .parallel("p", None)
            .state("r1", Some("p"))
            .state("r1a", Some("r1"))
            .final_state("r1f", Some("r1"))
            .state("r2", Some("p"))
            .transition("idle", on("go", "", vec![raise("x")]))
            .transition("idle", on("x", "r1f", Vec::new()));
        assert_eq!(
            doc.bound(),
            InternalQueueBound::Proven {
                bound: 6,
                case: ProvenCase::Cascade {
                    per_microstep: 3,
                    eventless_depth: 0,
                    per_internal_event: 2,
                    cascade_depth: 1,
                    held_at_once: 2,
                    followed_by: 2,
                },
            }
        );
    }

    /// An internal event whose microstep raises two, one of which raises one
    /// more: the chain is two long and fans out two at its first link and one
    /// at its second, so one of the first microstep's four holds at most
    /// `2 x 1` on the queue at once, where the most fan-out at every link would
    /// give `2^2`, and raises at most `2 x (1 + 1)` after it.
    #[test]
    fn internal_events_that_raise_more_grow_the_bound_by_each_generation() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .transition("a", on("go", "b", vec![raise("x")]))
            .transition("b", on("x", "c", vec![raise("y"), raise("z")]))
            .transition("c", on("y", "", vec![raise("w")]));
        assert_eq!(
            doc.bound(),
            InternalQueueBound::Proven {
                bound: 8,
                case: ProvenCase::Cascade {
                    per_microstep: 4,
                    eventless_depth: 0,
                    per_internal_event: 2,
                    cascade_depth: 2,
                    held_at_once: 2,
                    followed_by: 4,
                },
            }
        );
    }

    /// Two chains from the first microstep's events, of other fan-outs: `x`
    /// raises two `p` and each `p` three `q`, a chain of two links that
    /// holds at most `2 x 3` at once; `y` raises one `u`, `u` one `v` and `v`
    /// one `w`, a chain of three links of one each. The longest chain is three
    /// links and the most fan-out three, so `r^L` is `3^3`; no chain holds
    /// more than six. `R` is every block: `go`'s two, `x`'s two, `p`'s three
    /// and one each for `y`, `u` and `v`. What one of the first raises after
    /// it is at most `2 x (1 + 3)`, where `3 + 3^2 + 3^3` would be read.
    #[test]
    fn a_chain_is_bounded_by_the_product_of_its_own_fan_outs() {
        let doc = Doc::new()
            .list("pairs", 2)
            .list("triples", 3)
            .state("s", None)
            .transition("s", on("go", "", vec![raise("x"), raise("y")]))
            .transition(
                "s",
                on("x", "", vec![foreach_over("pairs", vec![raise("p")])]),
            )
            .transition(
                "s",
                on("p", "", vec![foreach_over("triples", vec![raise("q")])]),
            )
            .transition("s", on("y", "", vec![raise("u")]))
            .transition("s", on("u", "", vec![raise("v")]))
            .transition("s", on("v", "", vec![raise("w")]));
        let bound = doc.bound();
        assert_eq!(
            bound,
            InternalQueueBound::Proven {
                bound: 60,
                case: ProvenCase::Cascade {
                    per_microstep: 10,
                    eventless_depth: 0,
                    per_internal_event: 3,
                    cascade_depth: 3,
                    held_at_once: 6,
                    followed_by: 8,
                },
            }
        );
        assert!(
            bound.basis().contains("multiply to at most 6")
                && bound.basis().contains("10 x (1 + 0) x 6 = 60"),
            "{}",
            bound.basis()
        );
        let length = MacrostepLength::of(&doc.model).expect("a macrostep has a length");
        assert_eq!(
            length,
            MacrostepLength {
                eventless_depth: 0,
                internal_events: 10 * (1 + 8),
            }
        );
    }

    /// Every transition that takes one event can be selected in one
    /// microstep, so what they enqueue is summed for that event.
    #[test]
    fn the_transitions_that_take_one_internal_event_are_summed() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .transition("a", on("go", "", vec![raise("x")]))
            .transition("a", on("x", "", vec![raise("y")]))
            .transition("b", on("x", "", vec![raise("z")]));
        match doc.bound() {
            InternalQueueBound::Proven {
                case:
                    ProvenCase::Cascade {
                        per_internal_event,
                        cascade_depth,
                        ..
                    },
                ..
            } => assert_eq!((per_internal_event, cascade_depth), (2, 1)),
            other => panic!("expected a cascade, got {other:?}"),
        }
    }

    /// What a transition enters: the states from its target up to its domain,
    /// every state below the target, and every region of a `<parallel>` among
    /// them; a `<history>` target stands for its parent's subtree. What it
    /// only exits is not among them.
    #[test]
    fn a_microstep_enters_its_targets_path_and_what_lies_below_it() {
        let mut doc = Doc::new()
            .state("c", None)
            .state("s", Some("c"))
            .final_state("f", Some("c"))
            .parallel("p", None)
            .state("r1", Some("p"))
            .final_state("r1f", Some("r1"))
            .state("r2", Some("p"))
            .state("r2a", Some("r2"))
            .state("h_parent", None)
            .state("h_child", Some("h_parent"));
        doc.model.history_states.insert(
            "h".to_string(),
            crate::model::HistoryInfo {
                parent: "h_parent".to_string(),
                ..crate::model::HistoryInfo::default()
            },
        );
        let tree = Tree::of(&doc.model);
        assert_eq!(tree.entered(None, &["s".to_string()]), ["c", "s"]);
        assert_eq!(tree.entered(Some("c"), &["s".to_string()]), ["s"]);
        assert_eq!(
            tree.entered(None, &["r1".to_string()]),
            ["p", "r1", "r1f", "r2", "r2a"]
        );
        assert_eq!(
            tree.entered(None, &["h".to_string()]),
            ["h_child", "h_parent"]
        );
    }

    /// A transition from a state to an ancestor of it exits and enters that
    /// ancestor again, its domain lying above the ancestor. One from a state
    /// to a state below it is given the domain above its source, as an
    /// external transition's is: what it enters holds the source, which an
    /// internal one, whose domain is the source, leaves active.
    #[test]
    fn a_transition_along_one_path_enters_what_lies_between_up_to_the_domain() {
        let doc = Doc::new()
            .state("top", None)
            .state("c", Some("top"))
            .state("s", Some("c"))
            .state("t", Some("s"));
        let tree = Tree::of(&doc.model);
        let up = ["c".to_string()];
        assert_eq!(tree.transition_domain("t", &up), Some("top"));
        assert_eq!(tree.entered(Some("top"), &up), ["c", "s", "t"]);
        let down = ["t".to_string()];
        assert_eq!(tree.transition_domain("c", &down), Some("top"));
        assert_eq!(tree.entered(Some("top"), &down), ["c", "s", "t"]);
    }

    /// A `<parallel>` completes once in a microstep; each region that is a
    /// compound with a `<final>` raises its own done event besides.
    #[test]
    fn a_parallel_counts_its_completion_and_each_region_its_own() {
        let doc = Doc::new()
            .parallel("p", None)
            .state("r1", Some("p"))
            .state("r1a", Some("r1"))
            .final_state("r1f", Some("r1"))
            .state("r2", Some("p"))
            .transition("r1a", on("go", "r1f", Vec::new()));
        assert_eq!(doc.bound(), chain(2, 0));
    }

    /// The first error ends the block, so three statements that can fail in
    /// one block raise one error, and the same three in three blocks three.
    #[test]
    fn a_fallible_statement_is_counted_once_per_block() {
        let one_block = Doc::new().names("error.execution").state("a", None).entry(
            "a",
            vec![failing_assign(), failing_assign(), failing_assign()],
        );
        assert_eq!(one_block.bound(), chain(1, 0));

        let three_blocks = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![failing_assign()])
            .entry("a", vec![failing_assign()])
            .entry("a", vec![failing_assign()]);
        assert_eq!(three_blocks.bound(), chain(3, 0));
    }

    /// A statement that can fail raises nothing in a document that does not
    /// name `error.execution`: every raise site is written under it.
    #[test]
    fn a_fallible_statement_raises_nothing_without_the_error_event() {
        let doc = Doc::new()
            .state("a", None)
            .entry("a", vec![failing_assign(), failing_assign()]);
        assert_eq!(doc.bound().depth(), Some(0));
    }

    /// A put into a map and a remove from one raise their error and end the
    /// block as an append to a list does (docs/adr/0108, D4): two in one block
    /// are one error, and a block of each is one each.
    #[test]
    fn a_put_and_a_remove_of_a_map_count_as_a_failing_statement() {
        let keyed = |action_type: &str| Action {
            action_type: action_type.to_string(),
            location: "faces".to_string(),
            key: "7".to_string(),
            native_code: "faces.put(7, 1)".to_string(),
            native_fails: true,
            ..Action::default()
        };
        let one_block = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![keyed("sce_put"), keyed("sce_remove")]);
        assert_eq!(one_block.bound(), chain(1, 0));
        let two_blocks = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![keyed("sce_put")])
            .entry("a", vec![keyed("sce_remove")]);
        assert_eq!(two_blocks.bound(), chain(2, 0));
    }

    /// A loop over a place held at a key of a map that a lowering opens by
    /// reading the place raises its error where a key on the way is absent, and
    /// runs no loop (docs/adr/0108, D12 rules 3 and 8): a body that raises
    /// nothing leaves that one error. The same loop opened by no read raises
    /// none.
    #[test]
    fn a_loop_that_fails_where_it_opens_raises_one_error() {
        let walk = |opening: &str| Action {
            action_type: "foreach".to_string(),
            native_loop: "for item in sce_place_0.clone()".to_string(),
            native_code: opening.to_string(),
            native_fails: !opening.is_empty(),
            actions: vec![Action {
                action_type: "assign".to_string(),
                ..Action::default()
            }],
            ..Action::default()
        };
        let opened = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![walk("if let Some(sce_place_0) = place")]);
        assert_eq!(opened.bound(), chain(1, 0));
        let unread = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![walk("")]);
        assert_eq!(unread.bound().depth(), Some(0));
    }

    /// A call of an algorithm that writes a map in place raises nothing, even
    /// where the document names `error.execution`: the algorithm cannot fail
    /// (docs/adr/0108, D6 item 2), so a `<raise>` beside it is the block's one
    /// event.
    #[test]
    fn a_call_that_writes_a_map_in_place_raises_nothing() {
        let call = Action {
            action_type: "sce_call".to_string(),
            expr: "Take(resets, peer, 3)".to_string(),
            location: "took".to_string(),
            ..Action::default()
        };
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![call, raise("note")]);
        assert_eq!(doc.bound(), chain(1, 0));
    }

    /// A `<cancel>` whose id cannot be computed raises its error and ends the
    /// block, as a failing statement does.
    #[test]
    fn a_cancel_whose_id_fails_counts_its_error() {
        let cancel = Action {
            action_type: "cancel".to_string(),
            native_sendid: "self.id()".to_string(),
            native_sendid_fails: true,
            ..Action::default()
        };
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![cancel]);
        assert_eq!(doc.bound(), chain(1, 0));
    }

    /// A native action's error ends its block (docs/adr/0167, D4), so two in
    /// one block raise one between them.
    #[test]
    fn a_native_actions_error_ends_its_block() {
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![native_action("open"), native_action("close")]);
        assert_eq!(doc.bound(), chain(1, 0));

        let without_the_event = Doc::new()
            .state("a", None)
            .entry("a", vec![native_action("open"), native_action("close")]);
        assert_eq!(without_the_event.bound().depth(), Some(0));
    }

    /// A loop whose body calls the host once per pass raises one error however
    /// many items it walks: the first refused call ends the loop and its block
    /// (docs/adr/0167, D4), where a call that let its block go on counted one
    /// for every pass.
    #[test]
    fn a_loop_of_native_actions_raises_one_error() {
        let doc = Doc::new()
            .names("error.execution")
            .list("items", 8)
            .state("a", None)
            .entry(
                "a",
                vec![foreach_over(
                    "items",
                    vec![native_action("each"), native_action("also")],
                )],
            );
        assert_eq!(doc.bound(), chain(1, 0));
    }

    /// A native action with no argument cannot fail, so a document of them
    /// raises nothing even where it names `error.execution`.
    #[test]
    fn a_native_action_with_no_argument_raises_nothing() {
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .entry("a", vec![bare_native_action("open")])
            .transition("a", on("go", "b", vec![bare_native_action("close")]));
        assert_eq!(doc.bound().depth(), Some(0));
    }

    /// Each condition of an `<if>` that fails raises its error and the chain
    /// goes on, so the `<else>` can follow two errors with its own event.
    #[test]
    fn each_failing_condition_of_an_if_counts_before_the_branch_taken() {
        // Built through the model's own builders, as every reader outside the
        // model and the parser goes through its accessors.
        let mut conditional = Action {
            action_type: "if".to_string(),
            native_cond_fails: true,
            ..Action::default()
        };
        conditional.push_elseif("", Vec::new());
        for branch in conditional.branch_conditions_mut() {
            branch.native_cond_fails = true;
        }
        conditional.set_else(vec![raise("note")]);
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![conditional]);
        assert_eq!(doc.bound(), chain(3, 0));
    }

    /// A `<send>` whose `<param>` value cannot be computed is not sent: one
    /// error, however many of its values can fail, and the block ends
    /// (docs/adr/0167, D1), where a message that went without the pairs counted
    /// one error for each.
    #[test]
    fn a_send_whose_value_fails_counts_one_error() {
        let failing_param = Param {
            name: "n".to_string(),
            native_value: "self.n.checked_add(1)".to_string(),
            native_fails: true,
            ..Param::default()
        };
        let send = Action {
            action_type: "send".to_string(),
            event: "report".to_string(),
            params: vec![failing_param.clone(), failing_param],
            ..Action::default()
        };
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![send]);
        // One refusal: the first value that fails refuses the message, which
        // would have gone to this session's external queue and added nothing
        // here.
        assert_eq!(doc.bound(), chain(1, 0));
    }

    /// Entering a `<final>` computes its `<donedata>`, and each `<param>` that
    /// cannot be computed raises its error.
    #[test]
    fn each_failing_donedata_param_counts() {
        let failing = crate::model::DoneDataParam {
            name: "n".to_string(),
            native_value: "self.n.checked_add(1)".to_string(),
            native_fails: true,
            ..crate::model::DoneDataParam::default()
        };
        let mut doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .final_state("done", None)
            .transition("a", on("go", "done", Vec::new()));
        doc.model
            .states
            .get_mut("done")
            .expect("added above")
            .donedata = Some(DoneData {
            params: vec![failing.clone(), failing],
            ..DoneData::default()
        });
        assert_eq!(doc.bound(), chain(2, 0));
    }

    /// A guard of a transition with an event that can fail raises its error
    /// in the selection for the event that starts a macrostep, once for each
    /// atomic state that asks it.
    #[test]
    fn a_fallible_guard_counts_once_for_each_atomic_state_that_asks_it() {
        let mut guarded = on("go", "b", Vec::new());
        guarded.native_guard_fails = true;
        let flat = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .transition("a", guarded.clone());
        assert_eq!(flat.bound(), chain(1, 0));

        // On a `<parallel>` of two atomic regions it is asked from each, and
        // the `<parallel>` itself completes once.
        let parallel = Doc::new()
            .names("error.execution")
            .parallel("a", None)
            .state("r1", Some("a"))
            .state("r2", Some("a"))
            .state("b", None)
            .transition("a", guarded);
        assert_eq!(parallel.bound(), chain(3, 0));
    }

    /// The event that starts a macrostep can carry data its typed payload
    /// cannot be read from. The door refuses it whole and answers the
    /// `error.execution` that says why in its place, so nothing reaches the
    /// internal queue (docs/adr/0086, section 4.2).
    #[test]
    fn a_typed_payload_that_cannot_be_lifted_raises_nothing_into_the_queue() {
        let mut doc = Doc::new().names("error.execution").state("a", None);
        doc.model.imported_event_schemas.insert(
            "Ping".to_string(),
            crate::forge::model::EventSchemaModel {
                name: "Ping".to_string(),
                event_name: "ping".to_string(),
                fields: Vec::new(),
                payload_none: false,
                datamodel_markers: Vec::new(),
                revision: None,
                source_location: None,
            },
        );
        assert_eq!(
            doc.bound(),
            InternalQueueBound::Proven {
                bound: 0,
                case: ProvenCase::NothingRaises
            }
        );
    }

    #[test]
    fn a_send_to_the_internal_queue_counts_its_event() {
        let send = Action {
            action_type: "send".to_string(),
            event: "note".to_string(),
            target: "#_internal".to_string(),
            ..Action::default()
        };
        let doc = Doc::new().state("a", None).entry("a", vec![send]);
        assert_eq!(doc.bound(), chain(1, 0));
    }

    #[test]
    fn a_delayed_send_to_the_internal_queue_is_not_proven() {
        let send = Action {
            action_type: "send".to_string(),
            event: "note".to_string(),
            target: "#_internal".to_string(),
            delay: "1s".to_string(),
            delay_us: 1_000_000,
            ..Action::default()
        };
        let doc = Doc::new().state("a", None).entry("a", vec![send]);
        not_proven_because(&doc.bound(), "delayed");
    }

    /// A delay computed when a send to this session's own queue runs can be no
    /// time, which raises `error.execution`, unless the lowering proved it a
    /// time wherever the send runs (`Action::native_delay_us_total`).
    #[test]
    fn a_computed_delay_counts_its_error_unless_it_is_proven_a_time() {
        let send = |total: bool| Action {
            action_type: "send".to_string(),
            event: "tick".to_string(),
            delayexpr: "wait + 'ms'".to_string(),
            native_delay_us: "delay_of_count(self.wait, DelayUnit::Milliseconds)".to_string(),
            native_delay_us_total: total,
            ..Action::default()
        };
        let unproven = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![send(false)]);
        assert_eq!(unproven.bound(), chain(1, 0));
        let proven = Doc::new()
            .names("error.execution")
            .state("a", None)
            .entry("a", vec![send(true)]);
        assert_eq!(
            proven.bound(),
            InternalQueueBound::Proven {
                bound: 0,
                case: ProvenCase::NothingRaises
            }
        );
    }

    #[test]
    fn a_script_engine_document_is_not_proven() {
        let mut doc = Doc::new().state("a", None);
        doc.model.needs_script_engine = true;
        not_proven_because(&doc.bound(), "script engine");
    }

    #[test]
    fn a_fallible_eventless_guard_is_not_proven() {
        let mut guarded = eventless("b");
        guarded.native_guard_fails = true;
        let doc = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .transition("a", guarded);
        not_proven_because(&doc.bound(), "guard");
    }

    #[test]
    fn the_basis_is_written_in_lines_of_a_comment_width() {
        let bound = InternalQueueBound::NotProven {
            reason: "a reason long enough to need more than one line of a comment to hold all \
                     of the words it is written in"
                .to_string(),
        };
        let lines = bound.basis_lines();
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|line| line.len() <= 72));
        assert_eq!(lines.join(" "), bound.basis());
    }

    // ── docs/adr/0133: a statement the build proves cannot fail ──────────

    /// A `sce-static` document whose `idle` state's `tick` transition holds
    /// `assigns`, and whose `busy` state takes `error.execution`.
    fn session(assigns: &str) -> String {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="m">
  <datamodel>
    <data id="count" sce:type="uint8" expr="0"/>
    <data id="wide" sce:type="uint16" expr="0"/>
    <data id="phase" sce:type="string" sce:capacity="16" expr="'idle'"/>
    <data id="last" sce:type="string" sce:capacity="16" expr="'none'"/>
  </datamodel>
  <state id="idle">
    <transition event="tick" target="busy">{assigns}
    </transition>
  </state>
  <state id="busy">
    <transition event="error.execution" target="idle"/>
    <transition event="done" target="idle"/>
  </state>
</scxml>"#
        )
    }

    /// Each `<assign>` here is total: a literal into its own type, a widening
    /// read, arithmetic the declared ranges keep in its type (one under a
    /// condition of its own), a literal text within its place's bound, and a
    /// text place copied into one of the same bound.
    const TOTAL_ASSIGNS: &str = r#"
      <assign location="count" expr="7"/>
      <assign location="wide" expr="count"/>
      <assign location="count" expr="count / 2 + 1"/>
      <assign location="count" expr="count > 0 ? count - 1 : 0"/>
      <assign location="phase" expr="'waiting'"/>
      <assign location="last" expr="phase"/>"#;

    /// The statements of `session(assigns)`'s `tick` transition as the Rust
    /// lowering leaves them, and the document's internal queue bound read from
    /// the same lowered model, as the generator reads it.
    fn lowered_session(assigns: &str) -> (Vec<Action>, InternalQueueBound) {
        let mut model = crate::parser::SCXMLParser::new()
            .parse_string(&session(assigns), "m")
            .expect("parses");
        crate::analyzer::analyze(&mut model, "m.scxml");
        crate::forge::static_lowering::lower_rust(&mut model, "M").expect("lowers");
        let actions = model.states["idle"].transitions[0].actions.clone();
        (actions, InternalQueueBound::of(&model))
    }

    /// A document whose only statements are total assigns raises nothing, so
    /// its internal queue is 0 deep, and the Rust each assign is lowered to
    /// holds no error path: no `?` and no `error.execution` raised.
    #[test]
    fn total_assigns_leave_the_internal_queue_bound_at_zero() {
        let (actions, bound) = lowered_session(TOTAL_ASSIGNS);
        assert_eq!(actions.len(), 6, "{actions:?}");
        for action in &actions {
            assert!(!action.statement_can_fail(), "{}", action.native_code);
            assert!(
                !action.native_code.contains('?') && !action.native_code.contains("platform_error"),
                "{}",
                action.native_code
            );
        }
        assert_eq!(
            bound,
            InternalQueueBound::Proven {
                bound: 0,
                case: ProvenCase::NothingRaises,
            }
        );
    }

    /// The same document with one assign the declared types do not prove — a
    /// `uint8` sum that can pass 255 — raises `error.execution` there, and the
    /// bound counts it.
    #[test]
    fn one_assign_that_can_fail_is_counted_by_the_bound() {
        let (actions, bound) = lowered_session(&format!(
            "{TOTAL_ASSIGNS}\n      <assign location=\"count\" expr=\"count + 1\"/>"
        ));
        let added = actions.last().expect("the added assign");
        assert!(added.statement_can_fail(), "{}", added.native_code);
        assert!(
            added.native_code.contains("platform_error"),
            "{}",
            added.native_code
        );
        assert_ne!(bound.depth(), Some(0), "{bound:?}");
    }

    /// `a` invokes `job`, a local child session, handing it `args`.
    fn invoking(args: Vec<Param>) -> Doc {
        let mut doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .transition("a", on("go", "b", Vec::new()));
        doc.model
            .states
            .get_mut("a")
            .expect("the state is added first")
            .invokes
            .push(crate::model::Invoke::Scxml(crate::model::ScxmlInvokeInfo {
                common: crate::model::InvokeSessionCommon {
                    base: crate::model::InvokeBase {
                        invoke_id: "job".to_string(),
                        params: args,
                        ..crate::model::InvokeBase::default()
                    },
                    ..crate::model::InvokeSessionCommon::default()
                },
                ..crate::model::ScxmlInvokeInfo::default()
            }));
        doc
    }

    /// A local child session whose start raises nothing puts nothing on the
    /// internal queue: what its child sends and its `done.invoke` reach the
    /// external queue (docs/adr/0168, stage 2, step 5).
    #[test]
    fn an_invocation_whose_start_raises_nothing_raises_nothing() {
        let doc = invoking(Vec::new()).names("error.execution");
        assert_eq!(doc.bound().depth(), Some(0));
    }

    /// An argument the static lowering did not prove computed raises
    /// `error.execution` as the child starts, counted with what the start of a
    /// macrostep raises; one it proved raises nothing.
    #[test]
    fn a_failing_argument_of_an_invocation_is_counted_as_it_starts() {
        let argument = |native_fails: bool| Param {
            name: "n".to_string(),
            expr: "big + 1".to_string(),
            native_seed: "self.big.checked_add(1)".to_string(),
            native_fails,
            ..Param::default()
        };
        let doc = invoking(vec![argument(true), argument(true), argument(false)])
            .names("error.execution");
        assert_eq!(doc.bound(), chain(2, 0));
        // A document that names no `error.execution` has no member to raise.
        assert_eq!(invoking(vec![argument(true)]).bound().depth(), Some(0));
    }

    /// An invocation that is no local child session is not proven.
    #[test]
    fn an_invocation_of_another_kind_is_not_proven() {
        let mut doc = invoking(Vec::new());
        let invokes = &mut doc
            .model
            .states
            .get_mut("a")
            .expect("the state is added first")
            .invokes;
        invokes.clear();
        invokes.push(crate::model::Invoke::Hybrid(
            crate::model::HybridInvokeInfo::default(),
        ));
        not_proven_because(&doc.bound(), "no local child session");
        let mut peer = invoking(Vec::new());
        if let Some(crate::model::Invoke::Scxml(info)) = peer
            .model
            .states
            .get_mut("a")
            .expect("the state is added first")
            .invokes
            .first_mut()
        {
            info.remote_mesh_target = Some("peer".to_string());
        }
        not_proven_because(&peer.bound(), "Mesh peer");
    }

    /// Nothing raised: a macrostep is the event's microstep and the eventless
    /// chain after it, two long here.
    #[test]
    fn a_macrostep_that_raises_nothing_is_its_eventless_chain() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .state("d", None)
            .transition("a", on("go", "b", Vec::new()))
            .transition("b", eventless("c"))
            .transition("c", eventless("d"));
        let length = MacrostepLength::of(&doc.model).expect("a macrostep has a length");
        assert_eq!(
            length,
            MacrostepLength {
                eventless_depth: 2,
                internal_events: 0,
            }
        );
        assert_eq!(length.microsteps(), 3);
    }

    /// One event raised a microstep, three microsteps before the first is
    /// taken: three internal events, each with its own chain of three.
    #[test]
    fn a_macrostep_takes_each_event_its_chain_enqueued() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .state("d", None)
            .entry("b", vec![raise("note")])
            .transition("a", on("go", "b", Vec::new()))
            .transition("b", eventless("c"))
            .transition("c", eventless("d"));
        let length = MacrostepLength::of(&doc.model).expect("a macrostep has a length");
        assert_eq!(length.internal_events, 3);
        assert_eq!(length.microsteps(), 3 * 4);
    }

    /// Four events of the first generation, each of which raises two more:
    /// twelve internal events taken, each one microstep.
    #[test]
    fn a_macrostep_takes_every_generation_of_a_cascade() {
        let doc = Doc::new()
            .state("idle", None)
            .parallel("p", None)
            .state("ra", Some("p"))
            .state("a1", Some("ra"))
            .state("rb", Some("p"))
            .state("b1", Some("rb"))
            .transition("idle", on("go", "p", vec![raise("note")]))
            .transition("a1", on("note", "", vec![raise("left")]))
            .transition("b1", on("note", "", vec![raise("right")]));
        let length = MacrostepLength::of(&doc.model).expect("a macrostep has a length");
        assert_eq!(length.internal_events, 4 + 4 * 2);
        assert_eq!(length.microsteps(), 13);
    }

    /// An eventless cycle in a document that raises nothing: its queue is
    /// proven empty, and its macrostep has no end.
    #[test]
    fn a_macrostep_of_an_eventless_cycle_has_no_length() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .transition("a", on("go", "b", Vec::new()))
            .transition("b", eventless("c"))
            .transition("c", eventless("b"));
        assert_eq!(doc.bound().depth(), Some(0));
        let refused = MacrostepLength::of(&doc.model).expect_err("an eventless cycle has no end");
        assert!(refused.contains("cycle"), "{refused}");
    }
}
