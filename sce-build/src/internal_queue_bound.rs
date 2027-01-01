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
//! [`InternalQueueBound::NotProven`] with the reason: a hosted queue, which
//! grows, then takes the external rule, and a bare-metal build is refused
//! (`codegen/no-std-internal-queue-unbounded`).
//!
//! # The bound
//!
//! Each block of executable content (an `<onentry>`, an `<onexit>`, a
//! transition's content, an `<initial>` transition's content, a `<history>`
//! default transition's content) is counted for the most internal events one
//! run of it can enqueue. `R`, the most one microstep can enqueue, is the most
//! over the microsteps Appendix D can run (see below), with what the start of a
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
//! What one microstep can enqueue is read from the state tree, and never from
//! a guard (`Analysis::most_in_one_microstep`; docs/adr/0076, amended
//! 2026-12-31):
//!
//! - a microstep is started by one event, or by none (an eventless one), so
//!   only transitions one event can select are counted together: every event
//!   selects no more than the token prefix of some descriptor of the document
//!   does, or than a name only a wildcard matches (`deciding_events`);
//! - each atomic state of the configuration selects one transition at most, its
//!   own or one of a state above it, and two transitions whose exit sets meet
//!   are not both taken, so what is summed are the regions of a `<parallel>`,
//!   and never two children of a compound state, a state with one above it that
//!   the same atomic state asks for, or two transitions one of whose domains
//!   holds the other's (`Selection`);
//! - the states a microstep exits are of the configuration before it and those
//!   it enters of the one after it, so of a compound state's children one is
//!   exited and one entered (`in_one_configuration`), a `<parallel>` raises its
//!   `done.state` event once, and only one each of whose regions can be in a
//!   final state raises it at all (`Configurations::can_be_final`);
//! - the entry of the first configuration is a microstep, and so is the exit of
//!   the last: a machine a host stops exits it on an empty queue, and one that
//!   ends by entering a `<final>` of the `<scxml>` element exits that `<final>` on
//!   the queue as its entry left it.
//!
//! Each block runs at most once in a microstep, since the exit set, the
//! transition set and the entry set are sets, so `R` is never more than the sum
//! over the blocks, the `done.state` events and the `<donedata>` errors of the
//! document, and the bound takes the less.
//!
//! A dequeued internal event puts nothing more on the queue in two cases.
//! When no transition's event descriptor matches an event the internal queue
//! can hold, it takes no microstep. When every transition that can take one,
//! its state active when the event is dequeued (see below), starts a
//! microstep that enqueues nothing, no eventless microstep that can follow
//! it, its state active once that microstep has run, enqueues anything, and
//! no guard of a transition with an event can fail, its microstep and the
//! eventless ones after it add nothing.
//! A microstep is judged by the content it can run: the transition's own; the
//! `<onexit>` of the states below the transition's domain that can be active
//! with its source; and the `<onentry>`, `<initial>` and `<history>`
//! default content, the `done.state` events and the `<donedata>` errors only
//! of the states it can enter (`Tree::entered`: its targets and the states
//! up to the domain, what the `<initial>` transitions below a target lead
//! to, every state a history's record can hold, and every region of a
//! `<parallel>` among them). A state below the domain that the microstep only exits runs none of
//! its entry content. Both sets hold Appendix D's exit and entry sets, so the
//! count can only overcount.
//!
//! Where a dequeued event's microstep enqueues more, under the same two
//! conditions on the eventless microsteps and the guards, the queue is still
//! bounded when what the internal events raise cannot return to an event
//! before it. Call an event raised by a microstep before the first dequeue
//! one of the first generation, and one raised by the microstep a dequeued
//! event of generation `k` starts one of generation `k + 1`. A microstep a
//! dequeued event starts enqueues at most `r` (over the transitions that take
//! that event, those one microstep can take together), so a generation is at
//! most `r` times the one before; an event of generation `k` that raises more is the start of a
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
//! A chain is followed from the events of the first generation, by the
//! transitions that take its events, each only where its state can be active
//! when the event is dequeued. The queue is first in, first out, so what can be
//! active then is what the microstep that raised the event leaves, with what
//! the transitions on the events queued ahead of it, and the eventless
//! transitions, can enter: the states and the events that wait behind are
//! carried along the chain (`Chains`). An event the transition that raised it
//! leaves no state to take ends its chain, so a handler of an error that leaves
//! the failing state for one the macrostep never leaves again raises its error
//! once, where it was read as raising it without end; and a state that raises
//! `e` and then more on entry, and leaves on `e` for a sibling that would take
//! `e` back, does not lead back to `e`, since what could move it to the sibling
//! first is queued behind the `e`.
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
//!   and content before it, or one for an argument that stops it. A delayed
//!   send to `#_internal` waits on the delayed-send queue and joins the
//!   internal queue when it comes due, which is only between macrosteps (the
//!   drains below): its event is then alone on the queue and starts a
//!   macrostep of its own, whose first microstep it is. It adds nothing to the
//!   macrostep that arms it, and is counted as one there all the same, which
//!   holds the slot it takes when it comes due. A delayed send to any target
//!   but `#_internal` and this session's external queue is not proven: what it
//!   delivers reaches the internal queue after the macrostep that made it. A
//!   send at once to `#_internal` whose event name is computed is not proven:
//!   it can raise any event the document names.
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
//!   `<param>` and content that cannot be computed. Counted where the microstep
//!   can enter the `<final>`, one for its parent, and one for a `<parallel>`
//!   above that parent whose every region can be in a final state, which
//!   completes once in a microstep.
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
//!   `param_macros.rs.jinja2`: std only. An `<invoke>` raises `error.execution`
//!   as it starts, at the end of the macrostep that entered its state. A local
//!   `<invoke type="scxml">` raises one for each argument the static lowering
//!   did not prove computed (the child still starts), and one when its child
//!   runs a script engine whose start fails; any other kind (a hybrid one, a
//!   host-run one, a Mesh request or peer, one of an unsupported type) one for
//!   each argument that can fail to be computed, whose pair is left out, and at
//!   most one more, which ends its start. Counted with what the start of a
//!   macrostep can raise before its first microstep, since the main event loop
//!   takes them before it looks at the external queue (docs/adr/0168, stage 2,
//!   step 5; docs/adr/0076, amended 2026-12-09). An `idlocation` the static
//!   lowering wrote is a write the variable is proven to hold, and raises
//!   nothing; one a script engine evaluates is counted with the entry of its
//!   state. What the child sends `#_parent`, its `done.invoke`, an
//!   `autoforward` copy, a host-run invocation's completion and what a Mesh
//!   peer answers reach an external queue and are not counted. A `<finalize>`
//!   body runs before the event it forwards is processed, and is counted as one
//!   more block of content; one the model holds only as script text is not
//!   proven.
//!
//! The bare-metal drain of the delayed-send queue, `Engine::tick` under
//! `no_std`: a delayed `<send>` to `#_internal` at the end of its delay, its
//! event, taken one at a time and each before the macrostep it starts, so onto
//! an empty queue (counted with the send, above).
//!
//! The engine's own callers, all std only:
//!
//! - `send_named_internal`: a `<send target="#_internal">` with a computed name
//!   (not proven at once, above); delayed, it waits for `deliver_routed`.
//! - `send_to_target`: a computed target that is `#_internal` (counted with the
//!   send).
//! - `deliver_routed`: a delayed routed send at the end of its delay, taken as
//!   the bare-metal drain takes one: to `#_internal`, its event onto an empty
//!   queue (counted with the send); to any other target, its event or
//!   `error.communication` (not proven, above).
//! - `perform_deferred_host_send`: a delayed host-served send, `error.execution`
//!   (not proven, above).
//! - `refuse_unserved_http_send`: a BasicHTTP send in a build without
//!   `http-send`, `error.execution` (counted with the send).
//! - `perform_host_invoke`, `start_host_invoke`, `start_restored_host_invokes`:
//!   a host-run `<invoke>` as it starts (counted with the invocation, above).
//!
//! The door of a typed payload (`bind_lifted_payload`) raises nothing: a delivery
//! whose data does not fit its type is refused whole where it is dequeued, and
//! the `error.execution` that says why is answered in its place, never queued
//! (docs/adr/0086, section 4.2).
//!
//! `Engine::raise` is public: a host that calls it puts events on the
//! internal queue that no document accounts for, and is outside this bound.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::bound_reading::{self, takes, BlockPlaces, Configurations, Tree};
use crate::event_descriptor::descriptors;
use crate::forge::error::{GenerateError, ValidationError};
use crate::forge::value_path::Place;
use crate::microstep_bounds::MicrostepBounds;
use crate::model::{
    Action, BlockRole, ContentBlock, ContentSite, Datamodel, DoneData, DoneDataContent, SCXMLModel,
    Transition,
};

/// The error events generated code and the engine raise into the internal
/// queue, each only in a document that names it (a machine's event enum has
/// no member for an event the document does not): a breach of a seam's
/// contract is named by every document that imports one.
const ERROR_EVENTS: [&str; 4] = [
    EXECUTION,
    COMMUNICATION,
    crate::forge::seam_call::CONTRACT_EVENT,
    crate::forge::seam_call::TIMEOUT_EVENT,
];

/// The error of an argument, a statement or a guard that cannot be computed.
const EXECUTION: &str = "error.execution";

/// The error of a `<send>` whose message did not go, besides `EXECUTION`.
const COMMUNICATION: &str = "error.communication";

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
    /// No depth is proven: a hosted queue takes the external queue's, and a
    /// bare-metal build is refused.
    NotProven {
        /// The construct that keeps the bound from being proven, in words the
        /// generated policy repeats.
        reason: String,
        /// Whether a loop grows the queue, or a construct this bound does not
        /// count leaves it unjudged.
        kind: Unproven,
    },
}

/// Why no depth is proven (docs/adr/0169, D2 item 4): a part of the machine's
/// state that grows without end, which is refused, or one this bound does not
/// count, which is not judged and is named as such.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unproven {
    /// A loop that grows the internal queue: an internal event whose
    /// microstep raises what leads back to it through transitions that need
    /// no condition, or an eventless guard that can fail, whose error the
    /// selection after every internal event raises again. The internal queue
    /// has no bound (`obligation/state-unbounded`).
    Loop,
    /// A construct this bound does not count, named by its cause.
    Uncounted(Uncounted),
}

/// A construct the bound of the internal queue does not count, so the queue is
/// not judged: each is work the bound still owes (docs/adr/0169, D2 item 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uncounted {
    /// A script engine evaluates the document's expressions.
    ScriptEngine,
    /// An `<invoke>` whose `<finalize>` the model holds only as its script
    /// text, a model not built from the text of a document: the body is not
    /// there to count.
    Finalize,
    /// A delayed `<send>` whose delivery can reach the internal queue after the
    /// macrostep that made it.
    DelayedSend,
    /// A `<send>` that can reach `#_internal` with an event name it computes.
    ComputedEvent,
    /// A `<foreach>` whose body enqueues, over a list of no declared bound.
    UnboundedForeach,
    /// A statement this bound does not know how to count.
    Statement,
    /// The condition of an eventless transition reads `_event`.
    EventlessReadsEvent,
    /// What follows an internal event can raise more than its own microstep:
    /// an eventless microstep after it, or a guard that can fail.
    AfterInternalEvent,
    /// A depth past what a queue counts.
    PastQueueCount,
    /// What a microstep of an internal event raises can lead back to it only
    /// through a transition with a condition, which can end the chain; the
    /// bound does not read conditions.
    GuardedChain,
    /// Eventless transitions can follow one another in a cycle: whether a
    /// macrostep ends is docs/adr/0169's D2 item 3, which the bound does not
    /// judge, and the cycle it reads may be one no configuration holds (two
    /// regions of a `<parallel>`).
    EventlessCycle,
    /// An eventless transition with no target, which its condition alone
    /// ends (D2 item 3, as above).
    EventlessWithoutTarget,
}

impl Uncounted {
    /// Every cause, in the order of the enum.
    pub const ALL: [Self; 12] = [
        Self::ScriptEngine,
        Self::Finalize,
        Self::DelayedSend,
        Self::ComputedEvent,
        Self::UnboundedForeach,
        Self::Statement,
        Self::EventlessReadsEvent,
        Self::AfterInternalEvent,
        Self::PastQueueCount,
        Self::GuardedChain,
        Self::EventlessCycle,
        Self::EventlessWithoutTarget,
    ];

    /// The cause as the obligation manifest names it.
    pub fn name(self) -> &'static str {
        match self {
            Self::ScriptEngine => "script-engine",
            Self::Finalize => "finalize",
            Self::DelayedSend => "delayed-send",
            Self::ComputedEvent => "computed-event",
            Self::UnboundedForeach => "unbounded-foreach",
            Self::Statement => "uncounted-statement",
            Self::EventlessReadsEvent => "eventless-reads-event",
            Self::AfterInternalEvent => "raises-after-internal-event",
            Self::PastQueueCount => "past-queue-count",
            Self::GuardedChain => "guarded-internal-cycle",
            Self::EventlessCycle => "eventless-cycle",
            Self::EventlessWithoutTarget => "eventless-without-target",
        }
    }
}

/// Why the walk of a document stopped: what [`InternalQueueBound::NotProven`]
/// records.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stop {
    kind: Unproven,
    reason: String,
}

impl Stop {
    /// A loop, which grows the queue or the macrostep without end.
    fn looping(reason: String) -> Self {
        Self {
            kind: Unproven::Loop,
            reason,
        }
    }

    /// A construct this bound does not count.
    fn uncounted(cause: Uncounted, reason: String) -> Self {
        Self {
            kind: Unproven::Uncounted(cause),
            reason,
        }
    }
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
        /// over the transitions that take it and one microstep can take
        /// together.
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
            Err(Stop { kind, reason }) => Self::NotProven { reason, kind },
        }
    }

    /// The bound of the machine `model` is, read from `model` as the static
    /// lowering leaves it ([`as_lowered`]); `Err` with the lowering's refusal,
    /// where which of its statements can fail is not known.
    pub fn of_document(model: &SCXMLModel) -> Result<Self, GenerateError> {
        as_lowered(model).map(|lowered| Self::of(&lowered))
    }

    /// The refusal of the machine `machine` whose internal queue a loop grows
    /// without end (docs/adr/0169, D2 item 4,
    /// `obligation/state-unbounded`). `None` for a proven depth, and for one
    /// this bound does not count: that is not judged, and the obligation
    /// manifest names it (`sce_gen_formal::formal::obligations`).
    pub fn refusal(&self, machine: &str) -> Option<ValidationError> {
        match self {
            Self::NotProven {
                reason,
                kind: Unproven::Loop,
            } => Some(ValidationError::ObligationStateUnbounded {
                machine: machine.to_string(),
                reason: reason.clone(),
            }),
            Self::Proven { .. } | Self::NotProven { .. } => None,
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
            Self::NotProven { reason, .. } => {
                format!("No depth is proven, so it is the external queue's: {reason}.")
            }
        }
    }

    /// [`basis`](Self::basis) in lines of a comment's width.
    pub fn basis_lines(&self) -> Vec<String> {
        bound_reading::wrap(&self.basis(), 72)
    }
}

/// `model` as the static lowering leaves it, which the bounds read: which
/// statement and which guard can fail is known only once it is lowered. A
/// document under a data model other than `sce-static` is one the lowering
/// leaves as written (`crate::forge::static_lowering::lower`), so it is read as
/// it is, with no copy lowered for nothing; a `sce-static` one is read from a
/// copy the Rust lowering lowers, the one lowering every lane's verdict reads,
/// so the verdict is alike on every lane. `Err` with that lowering's refusal.
pub fn as_lowered(model: &SCXMLModel) -> Result<Cow<'_, SCXMLModel>, GenerateError> {
    if model.datamodel != Datamodel::SceStatic {
        return Ok(Cow::Borrowed(model));
    }
    let mut lowered = model.clone();
    crate::forge::static_lowering::lower_rust(&mut lowered, &model.name)?;
    Ok(Cow::Owned(lowered))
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
        Self::with_events(model).map(|(length, _)| length)
    }

    /// [`Self::of`], with the events the internal queue of a macrostep can
    /// hold and the events a delayed `<send>` to it starts a macrostep with
    /// ([`InternalEvents`]), read by the one walk of the document the length
    /// is read by.
    pub fn with_events(model: &SCXMLModel) -> Result<(Self, InternalEvents), String> {
        Self::measured(model).map_err(|stop| stop.reason)
    }

    /// Why a macrostep of `model`, a model the static lowering has lowered,
    /// has no proven length: the cause as the analysis names it, and its
    /// words. `None` where it has one. What a test component is refused for
    /// (docs/adr/0242, D6).
    pub(crate) fn unproven(model: &SCXMLModel) -> Option<(&'static str, String)> {
        let stop = Self::measured(model).err()?;
        let cause = match stop.kind {
            Unproven::Loop => "internal-queue-loop",
            Unproven::Uncounted(cause) => cause.name(),
        };
        Some((cause, stop.reason))
    }

    fn measured(model: &SCXMLModel) -> Result<(Self, InternalEvents), Stop> {
        let mut analysis = Analysis::new(model);
        let case = match analysis.run() {
            Ok(InternalQueueBound::Proven { case, .. }) => case,
            Ok(InternalQueueBound::NotProven { reason, kind }) => {
                return Err(Stop { kind, reason })
            }
            Err(stop) => return Err(stop),
        };
        let events = analysis.internal_events();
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
        Ok((
            Self {
                eventless_depth,
                internal_events,
            },
            events,
        ))
    }

    /// Whether the limits of the build are all that leaves a macrostep of
    /// `model` with no length: what its internal queue holds is past what a
    /// queue counts, the last thing the bound asks, so nothing else keeps it
    /// from being proven, and the same count with each list a limit bounds walked
    /// once is not. The count only grows with a bound, so a build of lower
    /// limits has a length and one of these limits does not.
    pub fn past_by_limits(model: &SCXMLModel) -> bool {
        let past = Analysis::new(model)
            .run()
            .is_err_and(|stop| stop.kind == Unproven::Uncounted(Uncounted::PastQueueCount));
        past && Analysis {
            limits_at_one: true,
            ..Analysis::new(model)
        }
        .run()
        .is_ok_and(|bound| matches!(bound, InternalQueueBound::Proven { .. }))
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

/// What one statement can enqueue: the most, and the events by name.
type StatementEvents = (Cost, BTreeSet<String>);

/// What one microstep, or a part of one, can put on the internal queue.
#[derive(Debug, Clone, Default)]
struct Enqueued {
    /// At most this many events.
    count: usize,
    /// The events, by name, the error events among them.
    events: BTreeSet<String>,
}

impl Enqueued {
    /// This and `other` in one microstep.
    fn join(&mut self, other: Self) {
        self.count = self.count.saturating_add(other.count);
        self.events.extend(other.events);
    }
}

/// What entering a state, or exiting it, enqueues, by the state's id: only the
/// states whose content enqueues something.
type ByState<'m> = BTreeMap<&'m str, Enqueued>;

/// What the content a microstep runs for the states it exits and enters
/// enqueues, state by state, as the walk of the document read it.
#[derive(Debug, Default)]
struct Contents<'m> {
    /// Entering a state: its `<onentry>` and `<initial>` content, the default
    /// content of each `<history>` it holds, and of a `<final>` its
    /// `<donedata>` errors, its parent's `done.state` event and, for one that is
    /// a child of the `<scxml>` element, its `<onexit>`: the run ends as it is
    /// entered, and leaves it with the queue as it stands.
    entering: ByState<'m>,
    /// The `<parallel>` that entering a `<final>` of one of its regions can
    /// complete, by the `<final>`'s id.
    completing: BTreeMap<&'m str, &'m str>,
    /// Exiting a state: its `<onexit>` content.
    leaving: ByState<'m>,
    /// The default content of the `<history>` elements of a state, which runs
    /// too where the state is the domain of the transition that targets one.
    defaults: ByState<'m>,
    /// What the content of a `<history>` whose parent is no state enqueues,
    /// counted in every microstep, since which one runs it is not said.
    unplaced: usize,
}

impl<'m> Contents<'m> {
    /// Keeps what one run of `block` enqueues where the microstep runs it.
    fn place(&mut self, model: &SCXMLModel, block: &ContentBlock<'m>, enqueued: Enqueued) {
        if enqueued.count == 0 {
            return;
        }
        let by_state = match block.site {
            ContentSite::Entry(_) | ContentSite::Initial => &mut self.entering,
            ContentSite::Exit(_) => &mut self.leaving,
            ContentSite::HistoryDefault(_) if model.states.contains_key(block.state) => {
                self.defaults
                    .entry(block.state)
                    .or_default()
                    .join(enqueued.clone());
                &mut self.entering
            }
            ContentSite::HistoryDefault(_) => {
                self.unplaced = self.unplaced.saturating_add(enqueued.count);
                return;
            }
            // Counted with the transition that runs it.
            ContentSite::Transition(_) => return,
        };
        by_state.entry(block.state).or_default().join(enqueued);
    }

    /// What exiting those of `exited`, states below `domain`, that lie in one
    /// configuration enqueues at most.
    fn exit(
        &self,
        configurations: &Configurations<'_>,
        domain: Option<&str>,
        exited: &BTreeSet<&str>,
    ) -> Enqueued {
        in_one_configuration(
            configurations,
            &self.leaving,
            &BTreeSet::new(),
            domain,
            exited,
        )
    }

    /// What entering those of `entered`, states below `domain`, that lie in one
    /// configuration enqueues at most. A `<parallel>` completes once in a
    /// microstep, with the last of its regions to come to be in a final state,
    /// so its `done.state` event is counted once however many `<final>`s of its
    /// regions are among them.
    fn entry(
        &self,
        configurations: &Configurations<'_>,
        domain: Option<&str>,
        entered: &BTreeSet<&str>,
    ) -> Enqueued {
        let completed: BTreeSet<&str> = self
            .completing
            .iter()
            .filter(|(state, _)| entered.contains(*state))
            .map(|(_, parallel)| *parallel)
            .collect();
        let mut enqueued =
            in_one_configuration(configurations, &self.entering, &completed, domain, entered);
        // A `<final>` of the region that is the domain completes a `<parallel>`
        // above it, which is not among the states below it.
        let above = domain.and_then(|region| configurations.parent_of(region));
        if above.is_some_and(|above| completed.contains(above)) {
            enqueued.count = enqueued.count.saturating_add(1);
        }
        enqueued
            .events
            .extend(completed.iter().map(|id| format!("done.state.{id}")));
        enqueued
    }
}

/// The most the states of `among` enqueue in one microstep, each as `contents`
/// says and each of `completed` one more, where all of those it runs lie in one
/// configuration, strictly below `domain`: of a compound state's children the
/// one that enqueues most, of a `<parallel>`'s all
/// ([`Configurations::heaviest`]). The events are every one that any of them
/// enqueues.
fn in_one_configuration(
    configurations: &Configurations<'_>,
    contents: &ByState<'_>,
    completed: &BTreeSet<&str>,
    domain: Option<&str>,
    among: &BTreeSet<&str>,
) -> Enqueued {
    let count = configurations.heaviest(domain, &|id| {
        let own = contents
            .get(id)
            .filter(|_| among.contains(id))
            .map_or(0, |one| one.count);
        own.saturating_add(usize::from(completed.contains(id)))
    });
    let events = contents
        .iter()
        .filter(|(id, _)| among.contains(*id))
        .flat_map(|(_, one)| one.events.iter().cloned())
        .collect();
    Enqueued { count, events }
}

/// What a transition exits, as far as which others one microstep can take with
/// it depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exits<'m> {
    /// Nothing: it has no target, and conflicts with no other.
    Nothing,
    /// Every active state strictly below this one, the `<scxml>` element for
    /// `None`, and maybe below a state above it.
    Below(Option<&'m str>),
}

impl<'m> Exits<'m> {
    /// What `transition`, written in `source`, exits. Its domain is
    /// [`Tree::transition_domain`]'s answer, but for two kinds of transition,
    /// whose domain can lie below that answer: one of `type="internal"`, whose
    /// source can be its domain, and one to a `<history>`, whose record can name
    /// states a lower state holds. Theirs is read as the source, which no
    /// domain lies below.
    fn of(tree: &Tree<'m>, model: &SCXMLModel, source: &'m str, transition: &Transition) -> Self {
        if transition.targets.is_empty() {
            return Self::Nothing;
        }
        let may_lie_lower = transition.transition_type == "internal"
            || transition
                .targets
                .iter()
                .any(|target| model.history_states.contains_key(target));
        Self::Below(if may_lie_lower {
            Some(source)
        } else {
            tree.transition_domain(source, &transition.targets)
        })
    }
}

/// A transition a selection can take, with the most the microstep enqueues for
/// it.
#[derive(Debug, Clone, Copy)]
struct Selectable<'m> {
    /// The state it is written in.
    source: &'m str,
    exits: Exits<'m>,
    /// The most its content, and that of the states it exits and enters,
    /// enqueues.
    count: usize,
}

/// The most the transitions one selection takes at or below a state enqueue.
#[derive(Debug, Clone, Copy, Default)]
struct Taken {
    /// Whatever they are.
    any: usize,
    /// Where none of them has a target.
    staying: usize,
}

/// Which transitions one microstep can take together, read from the state tree
/// alone (docs/adr/0076, amended 2026-12-31).
///
/// Appendix D asks each atomic state of the configuration for one transition,
/// its own or one of a state above it, and drops every one whose exit set
/// meets that of another it keeps. So:
///
/// - the sources of all of them lie in one configuration: of the children of a
///   compound state only one counts, of a `<parallel>` all;
/// - where one configuration holds a single atomic state at or below a state,
///   the transitions written there are taken one at a time, a child's or its
///   ancestor's;
/// - two with a target whose domains are one state, or one above the other,
///   are never both taken: the lower domain is active, holds the source of
///   one, and what is active below it both exit. One with no target exits
///   nothing and is taken beside any.
///
/// Which guard holds is not read, and which event is the caller's to choose.
struct Selection<'m> {
    configurations: Configurations<'m>,
    /// The states, and `None` for the `<scxml>` element, below which one
    /// configuration can hold more than one atomic state.
    several: BTreeSet<Option<&'m str>>,
}

impl<'m> Selection<'m> {
    /// The selections of `model`.
    fn of(model: &'m SCXMLModel) -> Self {
        let configurations = Configurations::of(model);
        let several = model
            .states
            .keys()
            .map(|id| Some(id.as_str()))
            .chain([None])
            .filter(|state| configurations.atomic_states(*state) > 1)
            .collect();
        Self {
            configurations,
            several,
        }
    }

    /// The most the transitions one microstep can take of `chosen` enqueue,
    /// `chosen` being those one event, or no event, can select.
    fn most(&self, chosen: &[Selectable<'m>]) -> usize {
        match chosen {
            [] => 0,
            [one] => one.count,
            _ => self.within(None, chosen).any,
        }
    }

    /// [`Self::most`] of the transitions of `chosen` written at or below
    /// `state` whose domain does not lie above it.
    fn within(&self, state: Option<&str>, chosen: &[Selectable<'m>]) -> Taken {
        let together = self.configurations.is_parallel(state);
        let mut below = Taken::default();
        for child in self.configurations.children_of(state) {
            let child = self.within(Some(child), chosen);
            if together {
                below.any = below.any.saturating_add(child.any);
                below.staying = below.staying.saturating_add(child.staying);
            } else {
                below.any = below.any.max(child.any);
                below.staying = below.staying.max(child.staying);
            }
        }
        // Of those that exit what is active below this state, one is taken, and
        // of the rest only what exits nothing.
        let moving = chosen
            .iter()
            .filter(|one| matches!(one.exits, Exits::Below(domain) if domain == state))
            .map(|one| one.count)
            .max()
            .unwrap_or(0);
        let own = chosen
            .iter()
            .filter(|one| one.exits == Exits::Nothing && Some(one.source) == state)
            .map(|one| one.count);
        if self.several.contains(&state) {
            // More than one atomic state can ask for a transition here, and a
            // guard is asked again for each, so each may be given another.
            let own = own.fold(0, usize::saturating_add);
            let staying = below.staying.saturating_add(own);
            Taken {
                any: below
                    .any
                    .saturating_add(own)
                    .max(moving.saturating_add(staying)),
                staying,
            }
        } else {
            let staying = below.staying.max(own.max().unwrap_or(0));
            Taken {
                any: below.any.max(moving).max(staying),
                staying,
            }
        }
    }
}

/// An event name no descriptor of a document names, which only a wildcard
/// matches: `*` is no token of an event's name.
const ANY_OTHER_EVENT: &str = "*";

/// The events by which to choose transitions of `transitions`, so that every
/// event chooses no more than one of them does: the token prefix of each
/// descriptor, and a name none of them matches. The descriptors that match an
/// event are token prefixes of it, and so of one another, so the longest of
/// them is itself an event that every one of them matches
/// ([`crate::event_descriptor`]).
fn deciding_events<'t>(transitions: impl Iterator<Item = &'t Transition>) -> BTreeSet<&'t str> {
    transitions
        .flat_map(|transition| descriptors(&transition.event))
        .filter_map(|descriptor| descriptor.prefix())
        .chain([ANY_OTHER_EVENT])
        .collect()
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

/// Events the internal queue can hold, by their place among them.
type Events = BTreeSet<usize>;

/// A transition that takes an event the queue can hold, by its place among
/// them, taken where the states of the first set can be active and the events
/// of the second can wait behind its event ([`Chains::follow`]).
type Situation<'m> = (usize, Active<'m>, Events);

/// An event of the first generation by its place among those the queue can
/// hold, with the states that can be active where it is raised and the events
/// that can be queued ahead of it ([`Chains::start`]).
type Start<'m> = (usize, Active<'m>, Events);

/// The states a microstep that takes a transition written in `source` to
/// `targets`, from `active`, can leave active: what lies below its domain
/// exited ([`Tree::below`]) and what it can enter entered ([`Tree::entered`]), or
/// `active` itself for a transition with no target.
fn left<'m>(tree: &Tree<'m>, source: &str, targets: &[String], active: &Active<'m>) -> Active<'m> {
    if targets.is_empty() {
        return active.clone();
    }
    let domain = tree.transition_domain(source, targets);
    let exited: BTreeSet<&str> = tree.below(domain).into_iter().collect();
    active
        .iter()
        .copied()
        .filter(|state| !exited.contains(state))
        .chain(tree.entered(domain, targets))
        .collect()
}

/// The states that can be active once a microstep that takes `transition`,
/// written in `source` with no target, has run: `active`, the states beside
/// `source`, with every state a transition the same microstep can select
/// besides can enter. One with no target exits nothing, so no transition
/// conflicts with it (Appendix D's `removeConflictingTransitions` compares
/// exit sets), and one selected for another atomic state, with an event when
/// it has one and eventless when it is, can exit `source` and enter what
/// does not lie beside it. A transition with a target is not read so: what
/// another one selected with it enters lies outside its exit set, beside its
/// source.
fn co_selected<'m>(
    model: &SCXMLModel,
    tree: &Tree<'m>,
    source: &str,
    transition: &crate::model::Transition,
    mut active: Active<'m>,
) -> Active<'m> {
    for (id, state) in &model.states {
        if !selected_together(model, tree, source, id) {
            continue;
        }
        for other in state.transitions.iter().filter(|other| {
            !other.targets.is_empty() && other.event.is_empty() == transition.event.is_empty()
        }) {
            let domain = tree.transition_domain(id, &other.targets);
            active.extend(tree.entered(domain, &other.targets));
        }
    }
    active
}

/// Whether a transition written in `a` and one written in `b` can be selected
/// in one microstep: each is selected for an atomic state of its own, at or
/// below the state it is written in, and two atomic states of one configuration
/// lie in two regions of a `<parallel>`. So the two must be two states that
/// can be active together, and where one lies above the other a `<parallel>`
/// must lie between, at the upper one or below it, for an atomic state below
/// the upper one to lie in another region than the lower one.
fn selected_together(model: &SCXMLModel, tree: &Tree<'_>, a: &str, b: &str) -> bool {
    if a == b || !tree.coexist(a, b) {
        return false;
    }
    // The states above `lower` up to `upper`, `upper` among them, when
    // `upper` lies above it; a parent chain that loops is cut after as many
    // steps as there are states.
    let between = |lower: &str, upper: &str| -> Option<bool> {
        let mut parallel = false;
        let mut current = model.states.get(lower)?.parent.as_deref();
        for _ in 0..model.states.len() {
            let id = current?;
            let state = model.states.get(id)?;
            parallel |= state.is_parallel;
            if id == upper {
                return Some(parallel);
            }
            current = state.parent.as_deref();
        }
        None
    };
    // Neither above the other: two states that coexist then lie in two
    // regions of the `<parallel>` nearest above both.
    between(b, a).or_else(|| between(a, b)).unwrap_or(true)
}

/// A transition that takes an event the internal queue can hold.
#[derive(Clone)]
struct Taker<'m> {
    /// The state it is written in.
    source: &'m str,
    /// Whether it has a condition, which can leave it untaken.
    guarded: bool,
    /// Its targets: none for one that exits and enters nothing.
    targets: &'m [String],
    /// What it exits.
    exits: Exits<'m>,
    /// The events it takes, by their place among those the queue can hold.
    takes: Vec<usize>,
    /// The most a microstep enqueues for it.
    count: usize,
    /// The events the microstep that takes it can enqueue, by their place
    /// among those the queue can hold.
    enqueues: Vec<usize>,
}

impl<'m> Taker<'m> {
    /// The transition as a selection takes it.
    fn selectable(&self) -> Selectable<'m> {
        Selectable {
            source: self.source,
            exits: self.exits,
            count: self.count,
        }
    }
}

/// A transition with a target that a macrostep can take after its first
/// microstep: an eventless one, or one that takes an event the queue can hold.
struct Move<'m> {
    /// The state it is written in.
    source: &'m str,
    /// The states it can enter.
    enters: Vec<&'m str>,
    /// The events it takes, by their place among those the queue can hold;
    /// `None` for an eventless one, which can be taken whatever is dequeued.
    takes: Option<Vec<usize>>,
}

/// An event of the first generation, one raised before a macrostep's first
/// dequeue, where it is raised ([`Analysis::first_generation`]).
struct FirstRaised<'m> {
    /// Its name.
    event: String,
    /// The states that can be active once the microstep that raised it has run.
    active: Active<'m>,
    /// The events that can be queued ahead of it, by name; `None` for every one.
    ahead: Option<BTreeSet<String>>,
}

/// The chains of internal events: a transition that takes an event leads to
/// each transition that takes an event its microstep enqueues, where the
/// second's state can be active when that event is dequeued.
///
/// The chains start where a macrostep's internal events start, at the events
/// of the first generation ([`Self::start`]). Every internal event of a
/// macrostep is one of them or is raised by the microstep of a dequeued one,
/// so the chains from the first generation hold every chain a macrostep runs,
/// and a transition none of them reaches takes no internal event, whatever it
/// would raise.
///
/// Which states can be active is carried along the chain, with the events that
/// can wait behind its event, and both read the queue's order. The queue is
/// first in, first out: an event is dequeued after the events queued ahead of
/// it and only those, the events behind the one whose microstep raised it and
/// what that microstep raised before it. So the states that can be active when
/// it is dequeued are those its microstep leaves ([`left`]), with what the
/// other transitions on the same event, taken in the same microstep, can enter,
/// and every state a transition on an event ahead of it, or an eventless one,
/// can enter from them, none taken away, until no transition adds one. Behind
/// it then wait the rest of what its microstep raised and every event a
/// transition on an event ahead of it can enqueue, since those microsteps run
/// after it was queued. Each step keeps every state the configuration can hold
/// and every event the queue can hold behind it, so a chain a macrostep can run
/// is a chain here. An event the transition that raised it leaves no state to
/// take leads nowhere further, and a state that raises `e` and then more on
/// entry and leaves on `e` for a sibling that would take `e` back is not read as
/// a cycle: what can move it to the sibling is queued behind the `e`. A chain
/// that returns to a transition from the same states, with the same events
/// behind it, has no end, and nothing is proven.
///
/// What the chains from a transition hold is counted along them
/// ([`Reach`]). Each link is the microstep an event dequeued starts, which
/// enqueues at most its fan-out, `f` (the most the transitions that take the
/// event, their states among those that can be active then, enqueue in one
/// selection: [`Selection`]), and each event it enqueues is taken, if at all, by
/// a transition that follows it here. So one event's descendants `k` links down
/// number at most the product of the fan-outs along some chain of `k` links, the
/// largest such product: an event `x` with `f` children, each of whose
/// descendants `k - 1` down number at most `P`, has at most `f x P`. The queue is first in,
/// first out, and every event raised by the microstep of one of generation `k`
/// is queued behind every event of generation `k`, so at any moment it holds, of
/// the descendants of one event of the first generation, some of generation `k`
/// not yet taken and the children of those taken: at most the generation's
/// count with each event's fan-out in its place where that is more, `max(1, f)`
/// for each. Along one chain that is `f1 x ... x fk x max(1, f(k+1))`, so one event
/// and its chains hold at most `H = max(1, f x max(1, H'))`, `H'` the most a
/// transition that follows holds, and raise at most `F = f x (1 + F')`. Both are at
/// most what the longest chain gives with the most fan-out at every link, `r^L`
/// and `r + ... + r^L`, and are less where a chain's links fan out less than the
/// most: a chain that fans out wide once and then narrow holds the wide one's
/// events, not the wide one's raised to the chain's length.
struct Chains<'a, 'm> {
    tree: Tree<'m>,
    selection: Selection<'m>,
    takers: &'a [Taker<'m>],
    /// Each transition a macrostep can take after its first microstep that
    /// enters states.
    moves: Vec<Move<'m>>,
    /// What the chains from a transition, taken in a situation, hold, as
    /// [`Self::follow`] counts it.
    followed: BTreeMap<Situation<'m>, Reach>,
    /// The transitions, each in its situation, on the chain being followed.
    on_path: BTreeSet<Situation<'m>>,
    /// Every state that can be active once the microstep of a dequeued
    /// internal event has run, over the chains followed.
    after_internal: Active<'m>,
}

impl<'a, 'm> Chains<'a, 'm> {
    /// The chains of `model`, whose internal queue can hold `held`, through
    /// `takers`.
    fn of(model: &'m SCXMLModel, held: &[String], takers: &'a [Taker<'m>]) -> Self {
        let tree = Tree::of(model);
        let mut moves = Vec::new();
        for (id, state) in &model.states {
            for transition in state.transitions.iter().filter(|t| !t.targets.is_empty()) {
                let taken = if transition.event.is_empty() {
                    None
                } else {
                    Some(
                        (0..held.len())
                            .filter(|&event| takes(transition, &held[event]))
                            .collect::<Vec<usize>>(),
                    )
                };
                if taken.as_ref().is_none_or(|taken| !taken.is_empty()) {
                    let domain = tree.transition_domain(id, &transition.targets);
                    moves.push(Move {
                        source: id.as_str(),
                        enters: tree.entered(domain, &transition.targets),
                        takes: taken,
                    });
                }
            }
        }
        Self {
            tree,
            selection: Selection::of(model),
            takers,
            moves,
            followed: BTreeMap::new(),
            on_path: BTreeSet::new(),
            after_internal: BTreeSet::new(),
        }
    }

    /// The states of `states` that can be active beside `state`.
    fn beside(&self, state: &str, states: impl IntoIterator<Item = &'m str>) -> Active<'m> {
        states
            .into_iter()
            .filter(|other| self.tree.coexist(state, other))
            .collect()
    }

    /// The states `taker` can enter, none for one with no target.
    fn enters(&self, taker: &Taker<'m>) -> Vec<&'m str> {
        if taker.targets.is_empty() {
            return Vec::new();
        }
        let domain = self.tree.transition_domain(taker.source, taker.targets);
        self.tree.entered(domain, taker.targets)
    }

    /// `active` and every state a transition of [`Self::moves`] whose state is
    /// among them, eventless or taking an event of `ahead`, can enter, until none
    /// adds one.
    fn reached(&self, mut active: Active<'m>, ahead: &Events) -> Active<'m> {
        loop {
            let before = active.len();
            for step in &self.moves {
                let taken = step
                    .takes
                    .as_ref()
                    .is_none_or(|takes| takes.iter().any(|event| ahead.contains(event)));
                if taken && active.contains(step.source) {
                    active.extend(step.enters.iter().copied());
                }
            }
            if active.len() == before {
                return active;
            }
        }
    }

    /// Every event a transition that takes an event of `ahead` can enqueue.
    fn raised_by(&self, ahead: &Events) -> Events {
        self.takers
            .iter()
            .filter(|taker| taker.takes.iter().any(|event| ahead.contains(event)))
            .flat_map(|taker| taker.enqueues.iter().copied())
            .collect()
    }

    /// What the chains from `event`, of the first generation, hold: raised
    /// where the states of `active` can be active, with the events of `ahead`
    /// queued ahead of it and those of `behind` behind, the most the chains from
    /// each transition that can take it hold. `Err` names a transition a chain
    /// can return to, as [`Self::follow`] does.
    fn start(
        &mut self,
        event: usize,
        active: Active<'m>,
        ahead: &Events,
        behind: &Events,
    ) -> Result<Reach, usize> {
        let active = self.reached(active, ahead);
        let takers = self.takers;
        let mut most = Reach {
            chain: 0,
            held: 1,
            after: 0,
        };
        for (taker, taking) in takers.iter().enumerate() {
            if taking.takes.contains(&event) && active.contains(taking.source) {
                let beside = self.beside(taking.source, active.iter().copied());
                let reach = self.follow(taker, beside, behind.clone())?;
                most.chain = most.chain.max(reach.chain);
                most.held = most.held.max(reach.held);
                most.after = most.after.max(reach.after);
            }
        }
        Ok(most)
    }

    /// What the chains from `taker`, taken with `active` the states that can be
    /// active and `behind` the events that can wait behind its event, hold
    /// ([`Reach`]): a longest chain of `0` transitions that enqueue for one whose
    /// microstep enqueues nothing, and one more than the longest of the chains
    /// from what takes what it enqueues; on the queue at once and in all, the
    /// fan-out of its microstep times the most those chains hold. `Err` names a
    /// transition the chain can return to in the same situation.
    fn follow(&mut self, taker: usize, active: Active<'m>, behind: Events) -> Result<Reach, usize> {
        let key = (taker, active, behind);
        if let Some(&known) = self.followed.get(&key) {
            return Ok(known);
        }
        if !self.on_path.insert(key.clone()) {
            return Err(taker);
        }
        let takers = self.takers;
        let at = &takers[taker];
        let (_, active, behind) = &key;
        // The microstep its event starts takes, of the transitions on the event
        // whose state can be active, what one selection can.
        let fan_out = at
            .takes
            .iter()
            .map(|event| {
                let chosen: Vec<Selectable<'m>> = takers
                    .iter()
                    .filter(|taking| taking.count > 0 && taking.takes.contains(event))
                    .filter(|taking| active.contains(taking.source))
                    .map(Taker::selectable)
                    .collect();
                self.selection.most(&chosen) as u128
            })
            .max()
            .unwrap_or(0);
        let mut raised = Events::new();
        let mut after = left(&self.tree, at.source, at.targets, active);
        for (other, taking) in takers.iter().enumerate() {
            if taking.takes.iter().any(|event| at.takes.contains(event))
                && active.contains(taking.source)
            {
                raised.extend(taking.enqueues.iter().copied());
                if other != taker {
                    after.extend(self.enters(taking));
                }
            }
        }
        // Ahead of each event the microstep raised wait what was queued behind
        // its own event and, of what the microstep raised, any raised first.
        let ahead: Events = behind.union(&raised).copied().collect();
        let reached = self.reached(after, &ahead);
        self.after_internal.extend(reached.iter().copied());
        let waiting: Events = raised
            .iter()
            .copied()
            .chain(self.raised_by(&ahead))
            .collect();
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
                let reach = self.follow(next, active, waiting.clone())?;
                below.chain = below.chain.max(reach.chain);
                below.held = below.held.max(reach.held);
                below.after = below.after.max(reach.after);
            }
        }
        self.on_path.remove(&key);
        let reach = if at.enqueues.is_empty() {
            Reach {
                chain: 0,
                held: fan_out.max(1),
                after: fan_out,
            }
        } else {
            Reach {
                chain: below.chain + 1,
                held: fan_out.saturating_mul(below.held).max(1),
                after: fan_out.saturating_mul(below.after.saturating_add(1)),
            }
        };
        self.followed.insert(key, reach);
        Ok(reach)
    }
}

/// The events that reach the internal queue of a statechart in Appendix D's
/// main event loop, by name: what a microstep after the first of a macrostep is
/// started by, besides an eventless transition, and what the transitions that
/// take each can cost (`crate::macrostep_cost`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InternalEvents {
    /// Each event the queue can hold within a macrostep: each a `<raise>`, a
    /// `<send>` to `#_internal` and the end of a compound or a parallel state
    /// names, and each error event a site can raise that the document names.
    pub held: BTreeSet<String>,
    /// Each event a delayed `<send>` to `#_internal` names: it joins the
    /// queue between macrosteps and starts a macrostep of its own.
    pub delayed: BTreeSet<String>,
    /// Whether a delayed `<send>` to `#_internal` computes its event's name,
    /// so that any event the document names can start a macrostep from the
    /// queue.
    pub delayed_computed: bool,
}

/// One walk of a document, collecting what the bound needs.
struct Analysis<'m> {
    model: &'m SCXMLModel,
    /// Whether a list a limit of the build bounds is counted as walked once, the
    /// least its bound can be ([`MacrostepLength::past_by_limits`]).
    limits_at_one: bool,
    /// Whether generated code can raise `error.execution`: every site that
    /// does is written under the document's naming it.
    raises_execution: bool,
    /// Whether it can raise `error.communication`, likewise.
    raises_communication: bool,
    /// The events the internal queue can hold, by name, errors aside.
    held: BTreeSet<String>,
    /// The error events some counted site can raise, each by the site's own
    /// kind: what fails to be computed raises `error.execution` alone, a
    /// `<send>` either error of a send, and a call of a seam every error of
    /// one. A site that raises one error is not read as raising the others,
    /// so a handler of `error.communication` that can fail only to compute
    /// raises no `error.communication` (docs/adr/0169, D2 item 4).
    may_raise: BTreeSet<&'static str>,
    /// The events a delayed `<send>` to `#_internal` names, and whether one
    /// computes its event's name ([`InternalEvents::delayed`]).
    delayed: BTreeSet<String>,
    delayed_computed: bool,
    /// The places that hold a value where the walk stands, which a
    /// `<foreach>` walks.
    places: BlockPlaces,
    /// Which transitions one microstep can take together, and which states one
    /// configuration holds.
    selection: Selection<'m>,
    /// What entering and exiting each state enqueues, once the walk of the
    /// document has counted its blocks.
    contents: Contents<'m>,
}

impl<'m> Analysis<'m> {
    fn new(model: &'m SCXMLModel) -> Self {
        Self {
            model,
            limits_at_one: false,
            raises_execution: model.events.contains(EXECUTION),
            raises_communication: model.events.contains(COMMUNICATION),
            held: BTreeSet::new(),
            may_raise: BTreeSet::new(),
            delayed: BTreeSet::new(),
            delayed_computed: false,
            places: BlockPlaces::of(model),
            selection: Selection::of(model),
            contents: Contents::default(),
        }
    }

    /// Each event the queue can hold by name, the error events last: those
    /// the walk gathered, and each error event a counted site can raise that
    /// the document names (a handler takes it).
    fn queued(&self) -> Vec<String> {
        let errors = ERROR_EVENTS
            .iter()
            .filter(|name| self.may_raise.contains(**name) && self.model.events.contains(**name))
            .map(|name| (*name).to_string());
        self.held.iter().cloned().chain(errors).collect()
    }

    /// The events of the internal queue the walk found, once it has run.
    fn internal_events(&self) -> InternalEvents {
        InternalEvents {
            held: self.queued().into_iter().collect(),
            delayed: self.delayed.clone(),
            delayed_computed: self.delayed_computed,
        }
    }

    /// The most one run of a transition's content enqueues: the content read
    /// where `_event.data` is the payload of the event it is taken on.
    fn transition(&mut self, transition: &Transition) -> Result<usize, Stop> {
        let held = self.places.enter_transition(self.model, transition);
        let run = self.block(&transition.actions);
        if held {
            self.places.release();
        }
        run
    }

    fn run(&mut self) -> Result<InternalQueueBound, Stop> {
        if self.model.needs_script_engine {
            return Err(Stop::uncounted(
                Uncounted::ScriptEngine,
                "a script engine evaluates this document's expressions, and one that \
                 fails raises error.execution in places this bound does not count (data \
                 bindings, <donedata> and the guards of every selection)"
                    .to_string(),
            ));
        }
        // What the invocations raise as they start, at the end of the
        // macrostep that entered their states, and the idlocations a script
        // engine writes as their states are entered (docs/adr/0168, stage 2,
        // step 5). An invocation this bound does not count (a `<finalize>`
        // the model holds only as script text, or a body that holds what the
        // bound does not count) leaves the depth unproven, and the rest of the
        // document is walked all the same: a loop it holds is refused whatever
        // else is not counted (docs/adr/0169, D2 item 4).
        let invocations = self.invocations();
        let walked = self.walk(invocations.as_ref().map_or(0, |count| *count));
        match (walked, invocations) {
            (Err(stop), _) if stop.kind == Unproven::Loop => Err(stop),
            (_, Err(stop)) => Err(stop),
            (walked, Ok(_)) => walked,
        }
    }

    /// The bound of the document, `invocations` the most its invocations
    /// raise as they start.
    fn walk(&mut self, invocations: usize) -> Result<InternalQueueBound, Stop> {
        let model = self.model;
        if self.raises_execution {
            for (id, state) in &model.states {
                if state
                    .transitions
                    .iter()
                    .any(|t| t.event.is_empty() && t.native_guard_fails)
                {
                    return Err(Stop::looping(format!(
                        "the guard of an eventless transition of `{id}` can fail, and the \
                         eventless selection that raises error.execution for it runs again \
                         after every internal event"
                    )));
                }
            }
        }

        // Every block of content, a `<history>`'s default transition's among
        // them; a transition's is read where `_event.data` is its event's.
        let mut document = 0usize;
        for block in model.content_blocks() {
            let (count, events) = self.capturing(|this| match block.transition() {
                Some(transition) => this.transition(transition),
                None => this.block(block.actions()),
            })?;
            document = document.saturating_add(count);
            self.contents
                .place(model, &block, Enqueued { count, events });
        }
        for (id, state) in &model.states {
            if !state.is_final {
                continue;
            }
            let mut entered = Enqueued::default();
            if let Some(data) = &state.donedata {
                let (count, events) = self.capturing(|this| Ok(this.donedata(data)))?;
                document = document.saturating_add(count);
                entered.join(Enqueued { count, events });
            }
            let (count, events) = self.capturing(|this| Ok(this.done_raised(state)))?;
            entered.join(Enqueued { count, events });
            if let Some(parallel) = self.completed_by(state) {
                self.contents.completing.insert(id, parallel);
            }
            if state.parent.is_none() {
                entered.join(
                    self.contents
                        .leaving
                        .get(id.as_str())
                        .cloned()
                        .unwrap_or_default(),
                );
            }
            if entered.count > 0 {
                self.contents
                    .entering
                    .entry(id.as_str())
                    .or_default()
                    .join(entered);
            }
        }
        document = document.saturating_add(self.done_events());
        // Both hold for every microstep, so the less does.
        let mut per_microstep = self.most_in_one_microstep()?.min(document);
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
                    Stop::uncounted(
                        Uncounted::PastQueueCount,
                        format!(
                            "{per_microstep} x (1 + {eventless_depth}) is more than a queue \
                             counts (65535)"
                        ),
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
                Stop::uncounted(
                    Uncounted::PastQueueCount,
                    format!(
                        "{per_microstep} x (1 + {eventless_depth}) x {held_at_once}, what each \
                         event raised before the first dequeue and its chains of at most \
                         {cascade_depth} internal event(s), each enqueuing at most \
                         {per_internal_event}, hold at once, is more than a queue counts (65535)"
                    ),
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
        self.may_raise.extend(ERROR_EVENTS);
        1
    }

    /// One `error.execution`, when the document names that event.
    fn execution_error(&mut self) -> usize {
        if self.raises_execution {
            self.may_raise.insert(EXECUTION);
            1
        } else {
            0
        }
    }

    /// What the document's invocations can raise on the internal queue as they
    /// start (docs/adr/0076, amended 2026-12-09). Every other way an invocation
    /// answers reaches the external queue, never the internal one: what a child
    /// session sends `#_parent` and its `done.invoke`, a host's completion and
    /// the `error.invoke` of its deadline, a seam's outcome, a Mesh peer's
    /// reply and the `error.execution` its `InvokeError` carries.
    ///
    /// A local `<invoke type="scxml">` raises an `error.execution` for each
    /// argument the static lowering did not prove computed, one when its child
    /// runs a script engine, and one for an `idlocation` a script engine
    /// writes. Any other invocation (a hybrid, a host-run or unsupported one, a
    /// Mesh request or a Mesh peer's session) raises one `error.execution` for
    /// each argument that can fail, whose pair is left out while the start goes
    /// on, and one more for the failure that ends its start: an attribute or an
    /// `idlocation` that cannot be evaluated, a value naming no candidate, a
    /// child that cannot start, a type nothing serves, a host's refusal or a
    /// transport that is absent. Each of those ends the start, so at most one
    /// of them is raised ([`non_local_start`]).
    ///
    /// Every invocation of a microstep's entry set starts once (at the end of
    /// the macrostep, or as its state is entered where a Mesh request starts),
    /// so the sum over all of them is an overcount of what one start raises,
    /// never an undercount. A `<finalize>` body is counted as any other block
    /// is, once for the macrostep each event of its child starts; one the model
    /// holds only as its script text is not counted.
    fn invocations(&mut self) -> Result<usize, Stop> {
        let model = self.model;
        let mut count = 0usize;
        for (id, state) in &model.states {
            for invoke in &state.invokes {
                let failing = match invoke {
                    crate::model::Invoke::Scxml(info) => {
                        // The body runs before each event of the child is
                        // processed, once at the start of the macrostep that
                        // event starts: one more block of `R`.
                        if !info.finalize_actions.is_empty() {
                            count = count.saturating_add(self.block(&info.finalize_actions)?);
                        } else if !info.finalize_content.trim().is_empty() {
                            return Err(Stop::uncounted(
                                Uncounted::Finalize,
                                format!(
                                    "the state `{id}` holds an <invoke> whose <finalize> the \
                                     model keeps only as script text, so what it raises before \
                                     the event it forwards is not counted"
                                ),
                            ));
                        }
                        if info.remote_mesh_target.is_some() {
                            non_local_start(invoke)
                        } else {
                            let common = &info.common;
                            common
                                .base
                                .params
                                .iter()
                                .filter(|param| param.native_fails)
                                .count()
                                + usize::from(common.child_needs_script_engine)
                                + usize::from(
                                    !common.base.idlocation.is_empty()
                                        && common.native_idlocation.is_empty(),
                                )
                        }
                    }
                    other => non_local_start(other),
                };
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
            self.may_raise.extend([EXECUTION, COMMUNICATION]);
            1
        } else {
            0
        }
    }

    /// The most one run of a block enqueues.
    fn block(&mut self, actions: &[Action]) -> Result<usize, Stop> {
        Ok(self.list(actions)?.worst())
    }

    /// A list of statements: what each runs to its end enqueues, or, when one
    /// ends the block, what those before it enqueued and what it did.
    fn list(&mut self, actions: &[Action]) -> Result<Cost, Stop> {
        let mut cost = Cost::NONE;
        for action in actions {
            let one = self.statement(action)?;
            cost.ends = cost.ends.max(cost.completes.saturating_add(one.ends));
            cost.completes = cost.completes.saturating_add(one.completes);
        }
        Ok(cost)
    }

    fn statement(&mut self, action: &Action) -> Result<Cost, Stop> {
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
            // A close of a link queues no event. One the host serves no dialer
            // for raises `error.execution` and ends the block (docs/adr/0111,
            // D3, as amended 2026-12-14).
            "sce_link_close" => Ok(Cost::ending(self.execution_error())),
            // A statement over a graph raises nothing: it holds no error path,
            // the build having proven its expressions total and each result's
            // bound where the document is read (docs/adr/0165, D3).
            tag if crate::forge::graph::Search::of_action_type(tag).is_some() => Ok(Cost::NONE),
            // A test component's statements raise nothing: a verdict is the
            // component's own, and a timer's expiry is seen on a snapshot of
            // a later round, not on the internal queue
            // (docs/SCE_TEST_PROFILE.md §3.2, §4.7, §5.1).
            "sce_dynamic_error" | "sce_setverdict" | "sce_start_timer" | "sce_stop_timer" => {
                Ok(Cost::NONE)
            }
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
            other => Err(Stop::uncounted(
                Uncounted::Statement,
                format!("a <{other}> statement is not one this bound knows how to count"),
            )),
        }
    }

    /// An `<if>`: the branch the chain takes, after the conditions before it,
    /// each of which may have failed and raised its error. A failed condition
    /// is false, so the chain goes on, and ends the block once it has run.
    fn conditional(&mut self, action: &Action) -> Result<Cost, Stop> {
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
    fn foreach(&mut self, action: &Action) -> Result<Cost, Stop> {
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
    fn walked(&mut self, action: &Action) -> Result<Cost, Stop> {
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
            return Err(Stop::uncounted(
                Uncounted::UnboundedForeach,
                format!(
                    "a <foreach> body enqueues an internal event on each pass, and `{}` is not a \
                 list whose bound the document declares, so the passes are not counted",
                    action.array.trim()
                ),
            ));
        };
        let limited = list
            .as_ref()
            .is_some_and(|list| list.list_limit().is_some());
        let passes = if self.limits_at_one && limited {
            passes.min(1)
        } else {
            passes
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
    fn send(&mut self, action: &Action) -> Result<Cost, Stop> {
        let host_served = action.send_type_host_served;
        // docs/adr/0114, D1: a fact said into the session's journal is taken as
        // `<raise>` takes its event, and a record with no encoding is the
        // argument error, which says nothing. An observation (docs/adr/0238,
        // step 8) is kept and raises nothing: that error, which ends the block,
        // is all it can put on the queue.
        let journal = crate::forge::journal::says_a_fact(action);
        let observation = crate::forge::journal::is_observation(action);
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
            self.may_raise.insert(EXECUTION);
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
            if to_internal && !journal && !computed_target {
                // It joins the internal queue only when it comes due, between
                // macrosteps, onto an empty queue, and starts a macrostep of
                // its own as an external event does, whatever its name: it is
                // not held in this one, and counted as the one slot it takes
                // then (the module's account of a `<send>`).
                if computed_event {
                    self.delayed_computed = true;
                } else {
                    self.delayed.insert(action.event.clone());
                }
                1
            } else if to_own_external {
                0
            } else {
                let target = if computed_target {
                    "a computed target"
                } else if action.target.is_empty() {
                    "another processor"
                } else {
                    action.target.as_str()
                };
                return Err(Stop::uncounted(
                    Uncounted::DelayedSend,
                    format!(
                    "a delayed <send> to {target} is delivered after the macrostep that made it, \
                     and its delivery can reach the internal queue"
                ),
                ));
            }
        } else if to_internal || computed_target {
            if computed_event {
                return Err(Stop::uncounted(
                    Uncounted::ComputedEvent,
                    "a <send> that can reach #_internal computes its event's name, so it \
                     can put any event the document names on the internal queue"
                        .to_string(),
                ));
            }
            self.held.insert(action.event.clone());
            1
        } else if to_own_external || observation {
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
        let content = if !data.native_content_value.is_empty() {
            usize::from(data.native_content_value_fails)
        } else {
            match data.content {
                DoneDataContent::None => 0,
                // Text no data model but this one reads as an expression.
                DoneDataContent::InlineText(_) => {
                    usize::from(self.model.datamodel == Datamodel::EcmaScript)
                }
                DoneDataContent::Expression(_) => 1,
            }
        };
        let failing = params + content;
        if failing > 0 && self.raises_execution {
            self.may_raise.insert(EXECUTION);
            failing
        } else {
            0
        }
    }

    /// The `done.state` events the document can raise in one microstep: one for
    /// each compound state with a `<final>` child, which enters one child at a
    /// time, and for each `<parallel>` one for its completing, where it can
    /// ([`Configurations::can_be_final`]), plus one for each `<final>` child it
    /// has, each of which raises for it on entry.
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
                usize::from(self.selection.configurations.can_be_final(id)) + finals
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
        self.may_raise.insert(EXECUTION);
        fallible.saturating_mul(MicrostepBounds::of(self.model).enabled)
    }

    /// What a dequeued internal event can put on the queue. Nothing, `None`:
    /// no transition takes an event the internal queue can hold, so a dequeued
    /// one starts no microstep; or every transition that can take one, where
    /// its state can be active when it is dequeued ([`Chains`]), starts a
    /// microstep that enqueues nothing ([`microstep_enqueues`](Self::microstep_enqueues)).
    /// Otherwise the most one such microstep enqueues and the longest chain of
    /// transitions each taking an event the one before enqueued, where none can
    /// lead back to one before it ([`Chains`]). Either way no eventless
    /// microstep that can follow the microstep of an internal event, its state
    /// active once that microstep has run, may enqueue anything, and no guard
    /// asked for one may fail, so what follows a dequeue is that microstep's
    /// alone.
    fn internal_events_settle(&mut self) -> Result<Option<InternalChains>, Stop> {
        let model = self.model;
        let tree = Tree::of(model);
        // Where each event of the first generation is raised, read by a walk of
        // the document that adds no event the first one did not.
        let first_generation = self.first_generation()?;
        let held: Vec<String> = self.queued();
        // Each transition that takes an event the queue can hold, in words.
        let mut taking: Vec<String> = Vec::new();
        // Each transition that takes an event the queue can hold, with what
        // its microstep can enqueue.
        let mut takers: Vec<Taker<'m>> = Vec::new();
        for (id, state) in &model.states {
            for transition in &state.transitions {
                if transition.event.is_empty() {
                    continue;
                }
                let taken: Vec<usize> = (0..held.len())
                    .filter(|&event| takes(transition, &held[event]))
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
                // Every event it enqueues was gathered by the walk of the
                // whole document before this one, so each is among `held`.
                takers.push(Taker {
                    source: id.as_str(),
                    guarded: !transition.cond.trim().is_empty(),
                    targets: &transition.targets,
                    exits: Exits::of(&tree, model, id, transition),
                    takes: taken,
                    count: enqueued.count,
                    enqueues: enqueued
                        .events
                        .iter()
                        .filter_map(|name| held.iter().position(|known| known == name))
                        .collect(),
                });
            }
        }
        let Some(answered) = taking.first() else {
            return Ok(None);
        };
        // The chains from each event of the first generation, by the
        // transitions that take its events where their state can be active
        // when the event is dequeued.
        let place = |name: &String| held.iter().position(|known| known == name);
        let every: Events = (0..held.len()).collect();
        let mut chains = Chains::of(model, &held, &takers);
        let starts: Vec<Start<'m>> = first_generation
            .into_iter()
            .filter_map(|one| {
                let event = place(&one.event)?;
                let ahead: Events = match &one.ahead {
                    Some(names) => names.iter().filter_map(place).collect(),
                    None => every.clone(),
                };
                Some((event, one.active, ahead))
            })
            .collect();
        let mut cascade_depth = 0usize;
        let mut held_at_once = 1u128;
        let mut followed_by = 0u128;
        for (event, active, ahead) in &starts {
            let reach = chains
                .start(*event, active.clone(), ahead, &every)
                .map_err(|at| chain_stop(model, &held, &takers, &starts, &every, at))?;
            cascade_depth = cascade_depth.max(reach.chain);
            held_at_once = held_at_once.max(reach.held);
            followed_by = followed_by.max(reach.after);
        }
        // An eventless transition follows the microstep of an internal event
        // only where its state can be active once that microstep has run.
        for (id, state) in &model.states {
            if !chains.after_internal.contains(id.as_str()) {
                continue;
            }
            for eventless in state.transitions.iter().filter(|t| t.event.is_empty()) {
                if self.microstep_raises(id, eventless)? {
                    return Err(Stop::uncounted(
                        Uncounted::AfterInternalEvent,
                        format!(
                            "{answered}, and the eventless transition of `{id}` can follow the \
                         microstep it starts and raise more"
                        ),
                    ));
                }
            }
        }
        if self.selection_errors() > 0 {
            return Err(Stop::uncounted(
                Uncounted::AfterInternalEvent,
                format!(
                    "{answered}, and a guard of a transition with an event can fail, which raises \
                 error.execution each time an internal event is taken"
                ),
            ));
        }
        // What the microstep a dequeued event starts can enqueue, for each
        // event the queue can hold: the most one selection of the transitions
        // that take it does.
        let per_internal_event = (0..held.len())
            .map(|event| {
                let chosen: Vec<Selectable<'m>> = takers
                    .iter()
                    .filter(|taker| taker.count > 0 && taker.takes.contains(&event))
                    .map(Taker::selectable)
                    .collect();
                self.selection.most(&chosen)
            })
            .max()
            .unwrap_or(0);
        // No chain a macrostep runs holds a transition that enqueues: what it
        // takes from the queue adds nothing to it.
        if per_internal_event == 0 || cascade_depth == 0 {
            return Ok(None);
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

    /// Each event of the first generation, those raised before a macrostep's
    /// first dequeue, where it is raised ([`FirstRaised`]). An event raised in
    /// a block is read beside the state whose `<onentry>`, `<initial>` or
    /// `<history>` content raises it, from the states a transition whose content
    /// raises it leaves ([`left`]; for one with no target, with what a
    /// transition selected beside it can enter, [`co_selected`]), and from
    /// every state for an `<onexit>`, whose
    /// transition is not known; ahead of it are the events of the statements
    /// before it in its block, what its own statement raises besides it, the
    /// events of every other block and those raised outside a block, any of
    /// which the same microstep can raise first. Where an eventless transition
    /// can add microsteps before the first dequeue, any event can be ahead. A
    /// `done.state` event and an error raised outside a block (a `<donedata>`'s,
    /// a guard's, an invocation's) are read from every state with every event
    /// ahead.
    fn first_generation(&mut self) -> Result<Vec<FirstRaised<'m>>, Stop> {
        let model = self.model;
        let tree = Tree::of(model);
        let every_state: Active<'m> = model.states.keys().map(String::as_str).collect();
        let beside = |state: &str| -> Active<'m> {
            every_state
                .iter()
                .copied()
                .filter(|other| tree.coexist(state, other))
                .collect()
        };
        let mut outside = self.capturing(|this| Ok(this.done_events()))?.1;
        for state in model.states.values().filter(|state| state.is_final) {
            if let Some(data) = &state.donedata {
                outside.extend(self.capturing(|this| Ok(this.donedata(data)))?.1);
            }
        }
        outside.extend(self.capturing(|this| Ok(this.selection_errors()))?.1);
        // An invocation this bound does not count is reported by `run`, which
        // asks for it apart; what the rest raises is read all the same, so a
        // loop beside it is still found.
        outside.extend(
            self.capturing(|this| Ok(this.invocations().unwrap_or_default()))?
                .1,
        );
        let blocks = model.content_blocks();
        let mut statements = Vec::with_capacity(blocks.len());
        for block in &blocks {
            statements.push(self.statements(block)?);
        }
        let any_eventless = model
            .states
            .values()
            .flat_map(|state| &state.transitions)
            .any(|transition| transition.event.is_empty());
        let mut first: Vec<FirstRaised<'m>> = outside
            .iter()
            .map(|event| FirstRaised {
                event: event.clone(),
                active: every_state.clone(),
                ahead: None,
            })
            .collect();
        for (index, block) in blocks.iter().enumerate() {
            let active = match (block.site, block.transition()) {
                (ContentSite::Exit(_), _) => every_state.clone(),
                (ContentSite::Transition(_), Some(transition)) if transition.targets.is_empty() => {
                    co_selected(model, &tree, block.state, transition, beside(block.state))
                }
                (ContentSite::Transition(_), Some(transition)) => left(
                    &tree,
                    block.state,
                    &transition.targets,
                    &beside(block.state),
                ),
                _ => beside(block.state),
            };
            let mut before: BTreeSet<String> = statements
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index)
                .flat_map(|(_, others)| {
                    others.iter().flat_map(|(_, events)| events.iter().cloned())
                })
                .chain(outside.iter().cloned())
                .collect();
            for (cost, events) in &statements[index] {
                // A statement that enqueues one event at most, and only that
                // one, puts nothing of its own ahead of it.
                let alone = events.len() == 1 && cost.worst() <= 1;
                for event in events {
                    let ahead = if any_eventless {
                        None
                    } else if alone {
                        Some(before.clone())
                    } else {
                        Some(before.iter().chain(events).cloned().collect())
                    };
                    first.push(FirstRaised {
                        event: event.clone(),
                        active: active.clone(),
                        ahead,
                    });
                }
                before.extend(events.iter().cloned());
            }
        }
        Ok(first)
    }

    /// What each statement written directly in `block` can enqueue, in order:
    /// the most, and the events by name ([`capturing`](Self::capturing)).
    fn statements(&mut self, block: &ContentBlock<'m>) -> Result<Vec<StatementEvents>, Stop> {
        let model = self.model;
        let held = block
            .transition()
            .is_some_and(|transition| self.places.enter_transition(model, transition));
        let mut statements = Vec::new();
        let mut walked = Ok(());
        for action in block.actions() {
            match self.capturing(|this| this.statement(action)) {
                Ok(one) => statements.push(one),
                Err(reason) => {
                    walked = Err(reason);
                    break;
                }
            }
        }
        if held {
            self.places.release();
        }
        walked.map(|()| statements)
    }

    /// What `walk` returns, with the events it can enqueue by name, among them
    /// the error events its sites can raise (`may_raise`). The
    /// events are gathered apart from the document's and added to them.
    fn capturing<T>(
        &mut self,
        walk: impl FnOnce(&mut Self) -> Result<T, Stop>,
    ) -> Result<(T, BTreeSet<String>), Stop> {
        let document_held = std::mem::take(&mut self.held);
        let document_raises = std::mem::take(&mut self.may_raise);
        let walked = walk(self);
        let mut events = std::mem::replace(&mut self.held, document_held);
        self.held.extend(events.iter().cloned());
        events.extend(
            self.may_raise
                .iter()
                .filter(|name| self.model.events.contains(**name))
                .map(|name| (*name).to_string()),
        );
        self.may_raise.extend(document_raises);
        Ok((walked?, events))
    }

    /// Whether a microstep that takes `transition`, written in `source`, can
    /// put an event on the internal queue
    /// ([`microstep_enqueues`](Self::microstep_enqueues)).
    fn microstep_raises(&mut self, source: &str, transition: &Transition) -> Result<bool, Stop> {
        Ok(self.microstep_enqueues(source, transition)?.count > 0)
    }

    /// What a microstep enqueues for `transition`, written in `source`, one it
    /// takes, as Appendix D's microstep runs content: its content; the
    /// `<onexit>` of the states it exits, which lie below its domain
    /// ([`Tree::transition_domain`]) and are active with `source`; and, for the
    /// states it can enter ([`Tree::entered`]), their `<onentry>` and
    /// `<initial>` content, the `done.state` events and the `<donedata>` errors
    /// of a `<final>` among them, and the default content of a `<history>` whose
    /// parent is among them or is the domain. A state below the domain that it
    /// can only exit runs no entry content.
    ///
    /// The states it exits lie in the one configuration before the microstep,
    /// and those it enters in the one after it, so of a compound state's
    /// children one is exited and one entered, and of a `<parallel>`'s every one
    /// ([`in_one_configuration`]). Both sets hold Appendix D's whatever the
    /// configuration, the records and the defaults are, so the answer can only
    /// overcount. A transition with no target exits and enters nothing. The
    /// events it names are gathered apart from the document's and added to them.
    fn microstep_enqueues(
        &mut self,
        source: &str,
        transition: &Transition,
    ) -> Result<Enqueued, Stop> {
        let (count, events) = self.capturing(|this| this.transition(transition))?;
        let mut enqueued = Enqueued { count, events };
        if transition.targets.is_empty() {
            return Ok(enqueued);
        }
        let tree = Tree::of(self.model);
        let domain = tree.transition_domain(source, &transition.targets);
        let configurations = &self.selection.configurations;
        let contents = &self.contents;
        // The exit set: a state below the domain that is active with the
        // source is exited with its `<onexit>`.
        if !contents.leaving.is_empty() {
            let mut exited: BTreeSet<&str> = tree.below(domain).into_iter().collect();
            exited.retain(|state| tree.coexist(source, state));
            enqueued.join(contents.exit(configurations, domain, &exited));
        }
        // The entry set: only a state the microstep can enter runs its
        // `<onentry>` and its `<initial>` content, and only a `<final>` it
        // enters raises its `done.state` events and its `<donedata>` errors.
        // A state it only exits runs none of them.
        if !contents.entering.is_empty() {
            let entered = tree.entered(domain, &transition.targets);
            let entered: BTreeSet<&str> = entered.into_iter().collect();
            enqueued.join(contents.entry(configurations, domain, &entered));
        }
        // A `<history>`'s default content runs when the history is entered
        // with no record: its parent is then entered, or is the domain the
        // history is a target below.
        if let Some(run) = domain.and_then(|domain| contents.defaults.get(domain)) {
            enqueued.join(run.clone());
        }
        Ok(enqueued)
    }

    /// The most one microstep enqueues, what the start of a macrostep raises
    /// before it aside. A microstep is one of these, and the answer is the most
    /// of them:
    ///
    /// - the transitions one event selects, or those with no event, that one
    ///   configuration can take together ([`Selection`]), each with what the
    ///   microstep enqueues for it
    ///   ([`microstep_enqueues`](Self::microstep_enqueues));
    /// - the entry of the initial configuration, read as that of any one
    ///   configuration of the document, so that no reading of what the document
    ///   enters first can leave a state out;
    /// - the exit of a whole configuration, as a host stops the machine.
    ///
    /// Asked once the walk has placed what each state's content enqueues
    /// ([`Contents`]).
    fn most_in_one_microstep(&mut self) -> Result<usize, Stop> {
        let model = self.model;
        let tree = Tree::of(model);
        let mut enqueuing: Vec<(&'m Transition, Selectable<'m>)> = Vec::new();
        for (id, state) in &model.states {
            for transition in &state.transitions {
                let count = self.microstep_enqueues(id, transition)?.count;
                if count > 0 {
                    let selectable = Selectable {
                        source: id,
                        exits: Exits::of(&tree, model, id, transition),
                        count,
                    };
                    enqueuing.push((transition, selectable));
                }
            }
        }
        let selected = |takes: &dyn Fn(&Transition) -> bool| {
            let chosen: Vec<Selectable<'m>> = enqueuing
                .iter()
                .filter(|(transition, _)| takes(transition))
                .map(|(_, selectable)| *selectable)
                .collect();
            self.selection.most(&chosen)
        };
        let eventless = selected(&|transition| transition.event.is_empty());
        let on_one_event = deciding_events(enqueuing.iter().map(|(transition, _)| *transition))
            .into_iter()
            .map(|event| selected(&|transition| takes(transition, event)))
            .max()
            .unwrap_or(0);
        let configurations = &self.selection.configurations;
        let every: BTreeSet<&str> = tree.below(None).into_iter().collect();
        let entry = self.contents.entry(configurations, None, &every).count;
        let exit = self.contents.exit(configurations, None, &every).count;
        Ok(eventless
            .max(on_one_event)
            .max(entry)
            .max(exit)
            .saturating_add(self.contents.unplaced))
    }

    /// The `done.state` event of its parent that entering `state`, a `<final>`,
    /// raises when it is below a state, held by its name.
    fn done_raised(&mut self, state: &crate::model::State) -> usize {
        let Some(parent) = state.parent.as_deref() else {
            return 0;
        };
        self.held.insert(format!("done.state.{parent}"));
        1
    }

    /// The `<parallel>` above the parent of `state`, a `<final>`, that entering
    /// it can complete, raising the `<parallel>`'s `done.state` event besides its
    /// parent's: one each of whose regions can be in a final state
    /// ([`Configurations::can_be_final`]).
    fn completed_by(&self, state: &crate::model::State) -> Option<&'m str> {
        let configurations = &self.selection.configurations;
        configurations
            .parent_of(state.parent.as_deref()?)
            .filter(|above| {
                configurations.is_parallel(Some(above)) && configurations.can_be_final(above)
            })
    }

    /// `D`: the most eventless transitions one chain of microsteps can take.
    fn eventless_depth(&self) -> Result<usize, Stop> {
        let model = self.model;
        // Each eventless transition as its source and the states its targets
        // enter: a `<history>` enters its parent and states below it.
        let mut eventless: Vec<(&str, Vec<&str>)> = Vec::new();
        for (id, state) in &model.states {
            for transition in state.transitions.iter().filter(|t| t.event.is_empty()) {
                if transition.cond.contains("_event") {
                    return Err(Stop::uncounted(
                        Uncounted::EventlessReadsEvent,
                        format!(
                            "the condition of an eventless transition of `{id}` reads `_event`, \
                         which each internal event changes, so an eventless microstep can \
                         follow any of them"
                        ),
                    ));
                }
                if transition.targets.is_empty() {
                    return Err(Stop::uncounted(
                        Uncounted::EventlessWithoutTarget,
                        format!(
                            "an eventless transition of `{id}` has no target, so it can be taken \
                         again on the next microstep"
                        ),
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
                Stop::uncounted(
                    Uncounted::EventlessCycle,
                    format!(
                        "the eventless transitions of `{}` can follow one another in a cycle, so \
                         the microsteps of one macrostep are not bounded",
                        eventless[at].0
                    ),
                )
            })?;
            depth = depth.max(from);
        }
        Ok(depth)
    }
}

/// The most `error.execution` events the start of `invoke`, an invocation
/// that is no local child session, raises on the internal queue: one for each
/// argument that can fail to be computed, whose pair is left out while the
/// start goes on, and one for the failure that ends the start
/// ([`Analysis::invocations`]). An argument can fail unless it is a literal or
/// the static lowering proved its value computed.
fn non_local_start(invoke: &crate::model::Invoke) -> usize {
    invoke
        .base()
        .params
        .iter()
        .filter(|param| {
            !param.is_static_literal && (param.native_value.is_empty() || param.native_fails)
        })
        .count()
        .saturating_add(1)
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

/// Why the chains of internal events of `model` have no bound, `at` a
/// transition of `takers` on a cycle the chains from `starts`, the events of
/// the first generation, reach. A loop where the transitions that need no
/// condition hold a cycle by themselves, followed from the same events of the
/// first generation: each can be taken whatever the data, so nothing ends it
/// (docs/adr/0169, D2 item 4). Else every cycle passes a condition, which can
/// end it, and which this bound does not read.
fn chain_stop<'m>(
    model: &'m SCXMLModel,
    held: &[String],
    takers: &[Taker<'m>],
    starts: &[Start<'m>],
    every: &Events,
    at: usize,
) -> Stop {
    let unguarded: Vec<Taker<'m>> = takers.iter().filter(|t| !t.guarded).cloned().collect();
    let mut chains = Chains::of(model, held, &unguarded);
    for (event, active, ahead) in starts {
        if let Err(looping) = chains.start(*event, active.clone(), ahead, every) {
            return Stop::looping(format!(
                "an internal event `{}` starts a microstep that raises more, and what that \
                 raises leads back to it, so the internal events of one macrostep are not \
                 bounded",
                held[unguarded[looping].takes[0]]
            ));
        }
    }
    Stop::uncounted(
        Uncounted::GuardedChain,
        format!(
            "an internal event `{}` starts a microstep that raises more, and what that raises \
             can lead back to it through a transition with a condition, so the internal events \
             of one macrostep are not bounded unless a condition ends the chain",
            held[takers[at].takes[0]]
        ),
    )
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

        /// `id` is entered by default through `targets`, as its `<initial>`
        /// transition names them.
        fn initial_to(mut self, id: &str, targets: &[&str]) -> Self {
            self.model
                .states
                .get_mut(id)
                .expect("the state is added first")
                .initial_targets = targets.iter().map(|target| target.to_string()).collect();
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
            InternalQueueBound::NotProven { reason, .. } => assert!(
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
    /// and each block counts toward what one microstep enqueues. Neither region
    /// has a `<final>`, so `p` never completes and raises no `done.state.p`.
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
        assert_eq!(doc.bound(), chain(2, 0));
        assert_eq!(doc.bound().depth(), Some(2));
    }

    /// An internal event both regions of a `<parallel>` take starts one
    /// microstep of both transitions, so what the two raise for it is summed:
    /// `note` enqueues two, which lead nowhere further. No microstep takes `go`
    /// and `note`, so `R` is the two as well.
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
                bound: 4,
                case: ProvenCase::Cascade {
                    per_microstep: 2,
                    eventless_depth: 0,
                    per_internal_event: 2,
                    cascade_depth: 1,
                    held_at_once: 2,
                    followed_by: 2,
                },
            }
        );
        assert!(
            bound.basis().contains("2 x (1 + 0) x 2^1 = 4"),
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
    /// no transition the macrostep can take enters again. The error `a`'s entry
    /// raises and the handler's own are of two microsteps.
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
        assert_eq!(in_content.bound(), cascade(1, 1, 1));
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
    /// none: the one error a microstep raises, and the one its handler's
    /// content raises, two internal events, three microsteps.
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
                internal_events: 2,
            }
        );
        assert_eq!(length.microsteps(), 3);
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

    /// A state a transition on a raised event enters raises on entry, and the
    /// event is the one it leaves on: `b`'s `x` is dequeued with `b` active, nothing
    /// queued ahead of it, so `a`, which would take it back into `b`, is never
    /// active then, and the queue holds the one `x`. Where `a` raises `x` on entry
    /// too, each takes the other's `x` for ever.
    #[test]
    fn a_raised_event_taken_only_where_it_was_raised_leads_nowhere_further() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .entry("b", vec![raise("x")])
            .transition("a", on("x", "b", Vec::new()))
            .transition("b", on("x", "a", Vec::new()));
        assert_eq!(doc.bound(), chain(1, 0));

        let both = doc.entry("a", vec![raise("x")]);
        not_proven_because(&both.bound(), "raises more");
    }

    /// A region whose state raises `e1`, then `ev`, then `fault` on entry, and
    /// leaves on any of them for a sibling, `a2` or `a3`, that takes `e1` back into
    /// it: the `e1` is at the head of what the entry raised, so it is dequeued
    /// with `a1` active and moves the region to `a2`, and the two behind it find
    /// no transition. Neither sibling is active when an `e1` is dequeued, and
    /// the queue holds what one microstep raised, the entry's three. With `ev`
    /// raised first,
    /// it moves the region to `a2` before the `e1` is dequeued, `a2` takes the `e1`
    /// back into `a1`, whose entry raises the three again behind `fault`, and the
    /// region turns for ever.
    #[test]
    fn a_region_that_leaves_on_the_head_of_what_its_entry_raised_is_proven() {
        let region = |entry: Vec<Action>| {
            Doc::new()
                .parallel("top", None)
                .state("ra", Some("top"))
                .state("a1", Some("ra"))
                .state("a2", Some("ra"))
                .state("a3", Some("ra"))
                .state("rb", Some("top"))
                .state("b1", Some("rb"))
                .state("b2", Some("rb"))
                .entry("a1", entry)
                .transition("a1", on("e1", "a2", Vec::new()))
                .transition("a1", on("ev", "a2", Vec::new()))
                .transition("a1", on("fault", "a3", Vec::new()))
                .transition("a2", on("e1", "a1", Vec::new()))
                .transition("a3", on("e1", "a1", Vec::new()))
                .transition("b1", on("e1", "b2", Vec::new()))
                .transition("b2", on("e2", "b1", Vec::new()))
        };
        let head_first = region(vec![raise("e1"), raise("ev"), raise("fault")]);
        assert_eq!(head_first.bound(), chain(3, 0));

        let head_second = region(vec![raise("ev"), raise("e1"), raise("fault")]);
        not_proven_because(
            &head_second.bound(),
            "`e1` starts a microstep that raises more",
        );
    }

    /// An eventless transition beside the states a raised event's microstep
    /// leaves cannot follow it: `settling`'s enters `up`, whose `idle` raises
    /// `e2`, and `up` takes `e2` into `busy`, where `settling`, a sibling of `up`,
    /// is not active. The queue holds what the microsteps before the first
    /// dequeue raised, the event's and the one eventless transition's.
    #[test]
    fn an_eventless_transition_follows_an_internal_microstep_only_where_it_can_be_active() {
        let doc = Doc::new()
            .state("link", None)
            .state("down", Some("link"))
            .state("settling", Some("link"))
            .state("up", Some("link"))
            .state("idle", Some("up"))
            .state("busy", Some("up"))
            .entry("idle", vec![raise("e2")])
            .transition("down", on("e1", "settling", Vec::new()))
            .transition("settling", eventless("up"))
            .transition("up", on("e2", "busy", Vec::new()));
        assert_eq!(doc.bound(), chain(1, 1));
    }

    /// A transition with no target exits nothing, so one selected with it for
    /// the state of another region can leave the `<parallel>` the same
    /// microstep: `b1`'s takes `go` into `out` beside `a1`'s, which raises
    /// `x`, and `out` is active when `x` is dequeued and takes it, raising two
    /// more, which is the most one microstep raises.
    #[test]
    fn a_transition_beside_a_targetless_one_can_leave_its_state() {
        let doc = Doc::new()
            .state("out", None)
            .parallel("p", None)
            .state("ra", Some("p"))
            .state("a1", Some("ra"))
            .state("rb", Some("p"))
            .state("b1", Some("rb"))
            .transition("a1", on("go", "", vec![raise("x")]))
            .transition("b1", on("go", "out", Vec::new()))
            .transition("out", on("x", "", vec![raise("y"), raise("z")]));
        assert_eq!(doc.bound(), cascade(2, 2, 1));
    }

    /// Two transitions are selected in one microstep only for two atomic
    /// states in two regions of a `<parallel>`: a state and one below it with
    /// no `<parallel>` between are never both selected.
    #[test]
    fn two_transitions_are_selected_together_only_across_a_parallel() {
        let doc = Doc::new()
            .state("outer", None)
            .state("rest", Some("outer"))
            .parallel("p", Some("outer"))
            .state("ra", Some("p"))
            .state("a1", Some("ra"))
            .state("rb", Some("p"))
            .state("b1", Some("rb"));
        let tree = Tree::of(&doc.model);
        let together = |a: &str, b: &str| selected_together(&doc.model, &tree, a, b);
        assert!(together("a1", "b1"));
        assert!(together("outer", "b1"));
        assert!(together("b1", "outer"));
        assert!(!together("a1", "a1"));
        assert!(!together("a1", "ra"));
        assert!(!together("outer", "rest"));
        assert!(!together("rest", "b1"));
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
        // above them. One on the same event that leaves `p` for `a` would
        // enter `a`, whose entry raises `x` again; but the only `x` is the one
        // `a`'s entry raises, dequeued with `a` active, where `p2` is not, and
        // `a` takes no `x`.
        let leaving = doc.transition("p2", on("x", "a", Vec::new()));
        assert_eq!(leaving.bound(), chain(1, 0));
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
    /// starts, and `y` leads nowhere further. `x` is taken before `y` is raised.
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
                bound: 1,
                case: ProvenCase::Cascade {
                    per_microstep: 1,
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
        // `R`: one of the two entries, since `idle` and `r2a` are in no one
        // configuration; `r`: `r2a`'s `y`, which no transition takes.
        assert_eq!(
            doc.bound(),
            InternalQueueBound::Proven {
                bound: 1,
                case: ProvenCase::Cascade {
                    per_microstep: 1,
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
                bound: 1,
                case: ProvenCase::Cascade {
                    per_microstep: 1,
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
    /// entry's `x` again. `R` and `r` are `y` and `z`.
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
                bound: 4,
                case: ProvenCase::Cascade {
                    per_microstep: 2,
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
                bound: 4,
                case: ProvenCase::Cascade {
                    per_microstep: 2,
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
                blobs: Default::default(),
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
                blobs: Default::default(),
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
    /// so the queue never holds more than the one the first microstep raised.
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
                bound: 1,
                case: ProvenCase::Cascade {
                    per_microstep: 1,
                    eventless_depth: 0,
                    per_internal_event: 1,
                    cascade_depth: 1,
                    held_at_once: 1,
                    followed_by: 1,
                },
            }
        );
        assert!(
            bound.basis().contains("1 x (1 + 0) x 1^1 = 1"),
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
    /// enters `p` enqueues one for each region and one for `p`. Where the other
    /// region has no `<final>`, `p` never completes, and the region's own done
    /// event is all there is.
    #[test]
    fn a_final_of_a_region_raises_its_regions_done_event_and_its_parallels() {
        let doc = || {
            Doc::new()
                .state("idle", None)
                .parallel("p", None)
                .state("r1", Some("p"))
                .state("r1a", Some("r1"))
                .final_state("r1f", Some("r1"))
                .state("r2", Some("p"))
                .transition("idle", on("go", "", vec![raise("x")]))
                .transition("idle", on("x", "r1f", Vec::new()))
        };
        assert_eq!(
            doc().final_state("r2f", Some("r2")).bound(),
            cascade(3, 3, 1)
        );
        assert_eq!(doc().bound(), cascade(1, 1, 1));
    }

    /// An internal event whose microstep raises two, one of which raises one
    /// more: the chain is two long and fans out two at its first link and one
    /// at its second, so one of the two a microstep raises holds at most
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
                bound: 4,
                case: ProvenCase::Cascade {
                    per_microstep: 2,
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
    /// more than six. `R` is `p`'s three, the most any one event's transition
    /// raises. What one of the first raises after it is at most `2 x (1 + 3)`, where `3 + 3^2 + 3^3` would be read.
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
                bound: 18,
                case: ProvenCase::Cascade {
                    per_microstep: 3,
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
                && bound.basis().contains("3 x (1 + 0) x 6 = 18"),
            "{}",
            bound.basis()
        );
        let length = MacrostepLength::of(&doc.model).expect("a macrostep has a length");
        assert_eq!(
            length,
            MacrostepLength {
                eventless_depth: 0,
                internal_events: 3 * (1 + 8),
            }
        );
    }

    /// The transitions that take one internal event are summed where one
    /// configuration holds their states, two regions of a `<parallel>`, and the
    /// most of them counted where none does, two children of the `<scxml>`
    /// element.
    #[test]
    fn the_transitions_that_take_one_internal_event_are_summed() {
        let taking = |doc: Doc| {
            doc.transition("a", on("go", "", vec![raise("x")]))
                .transition("a", on("x", "", vec![raise("y")]))
                .transition("b", on("x", "", vec![raise("z")]))
                .bound()
        };
        let regions = Doc::new()
            .parallel("p", None)
            .state("a", Some("p"))
            .state("b", Some("p"));
        assert_eq!(taking(regions), cascade(2, 2, 1));
        let siblings = Doc::new().state("a", None).state("b", None);
        assert_eq!(taking(siblings), cascade(1, 1, 1));
    }

    /// What a transition enters: the states from its target up to its domain,
    /// what lies below the target, every state where no `<initial>` is known,
    /// and every region of a `<parallel>` among them; a `<history>` target
    /// stands for its parent's subtree. What it only exits is not among them.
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

    /// Below a target, only what its default entry leads to is entered: the
    /// child its `<initial>` transition names and not the one beside it, a state
    /// deeper down with those between, and of a `<parallel>` every region. A
    /// region that holds a target is entered through it, not by default.
    #[test]
    fn a_default_entry_enters_what_the_initial_transitions_name() {
        let doc = Doc::new()
            .state("c", None)
            .state("first", Some("c"))
            .state("other", Some("c"))
            .state("deep", Some("first"))
            .state("beside", Some("first"))
            .initial_to("c", &["deep"])
            .initial_to("first", &["beside"])
            .parallel("p", None)
            .state("r1", Some("p"))
            .state("r1a", Some("r1"))
            .state("r1b", Some("r1"))
            .initial_to("r1", &["r1a"])
            .state("r2", Some("p"))
            .state("r2a", Some("r2"))
            .state("r2b", Some("r2"))
            .initial_to("r2", &["r2a"]);
        let tree = Tree::of(&doc.model);
        let entered = |target: &str| tree.entered(None, &[target.to_string()]);
        assert_eq!(entered("c"), ["c", "deep", "first"]);
        assert_eq!(entered("first"), ["beside", "c", "first"]);
        assert_eq!(entered("p"), ["p", "r1", "r1a", "r2", "r2a"]);
        assert_eq!(entered("r1b"), ["p", "r1", "r1b", "r2", "r2a"]);
        assert_eq!(
            tree.entered(None, &["r1b".to_string(), "r2b".to_string()]),
            ["p", "r1", "r1b", "r2", "r2b"]
        );
    }

    /// Where the document does not fix a default entry, every state below is
    /// read as entered: an `<initial>` that takes a `<history>`, whose record can
    /// hold any of them, one that names no state below its own, and one whose
    /// target some build leaves out, which enters its first child then
    /// (docs/adr/0057).
    #[test]
    fn a_default_entry_the_document_does_not_fix_enters_every_state_below() {
        let nested = || {
            Doc::new()
                .state("c", None)
                .state("a", Some("c"))
                .state("b", Some("c"))
                .state("out", None)
        };
        let entered = |doc: &Doc| {
            let tree = Tree::of(&doc.model);
            let entered = tree.entered(None, &["c".to_string()]);
            entered.join(" ")
        };
        assert_eq!(entered(&nested().initial_to("c", &["a"])), "a c");
        let through_history = nested()
            .history("h", "c", "shallow", "a", Vec::new())
            .initial_to("c", &["h"]);
        assert_eq!(entered(&through_history), "a b c");
        assert_eq!(entered(&nested()), "a b c");
        assert_eq!(entered(&nested().initial_to("c", &["out"])), "a b c");
        let features = [crate::feature_model::FeatureDeclaration {
            name: "extra".to_string(),
            requires: Vec::new(),
        }];
        let features = crate::feature_model::FeatureModel::new(&features).expect("a model");
        let written = crate::presence_condition::parse("extra").expect("a condition");
        let resolved = crate::presence_condition::PresenceCondition::resolve(&written, &features);
        let mut gated = nested().initial_to("c", &["a"]);
        let child = gated.model.states.get_mut("a").expect("a state");
        child.presence = crate::presence_condition::CanonicalCondition::of(
            &resolved.expect("the feature is declared"),
            &features,
        );
        assert!(child.presence.is_some());
        assert_eq!(entered(&gated), "a b c");
    }

    /// The machine starts in the default entry of the `<scxml>` element's
    /// `initial`, and in any state where the document fixes none.
    #[test]
    fn a_machine_starts_in_what_its_initial_leads_to() {
        let mut doc = Doc::new()
            .state("c", None)
            .state("a", Some("c"))
            .state("b", Some("c"))
            .initial_to("c", &["b"])
            .state("out", None);
        assert_eq!(Tree::of(&doc.model).started(), ["a", "b", "c", "out"]);
        doc.model.initial_targets = vec!["c".to_string()];
        assert_eq!(Tree::of(&doc.model).started(), ["b", "c"]);
    }

    /// Appendix D's `computeEntrySet` as it is written, of a transition whose
    /// domain is `domain`, with what each `<history>` recorded.
    struct EntryProcedure<'m> {
        model: &'m SCXMLModel,
        recorded: BTreeMap<&'m str, Vec<&'m str>>,
        states_to_enter: BTreeSet<&'m str>,
    }

    impl<'m> EntryProcedure<'m> {
        fn children(&self, state: &str) -> Vec<&'m str> {
            let states = self.model.states.iter();
            states
                .filter(|(_, row)| row.parent.as_deref() == Some(state))
                .map(|(id, _)| id.as_str())
                .collect()
        }

        fn regions(&mut self, parallel: &str) {
            for child in self.children(parallel) {
                let entered = self
                    .states_to_enter
                    .iter()
                    .any(|state| *state != child && line_of(self.model, state).contains(&child));
                if !entered {
                    self.add_descendants(child);
                }
            }
        }

        fn add_descendants(&mut self, state: &'m str) {
            let model = self.model;
            if let Some(history) = model.history_states.get(state) {
                let named: Vec<&'m str> = match self.recorded.get(state) {
                    Some(recorded) => recorded.clone(),
                    None => history.default_targets.iter().map(String::as_str).collect(),
                };
                self.add_each(&named, Some(&history.parent));
                return;
            }
            self.states_to_enter.insert(state);
            if model.states[state].is_parallel {
                self.regions(state);
            } else {
                let initial = &model.states[state].initial_targets;
                let initial: Vec<&'m str> = initial.iter().map(String::as_str).collect();
                self.add_each(&initial, Some(state));
            }
        }

        fn add_each(&mut self, targets: &[&'m str], stop: Option<&str>) {
            for target in targets {
                self.add_descendants(target);
            }
            for target in targets {
                // The states a `<history>` holds have it for no ancestor: its
                // parent is the lowest state above it that is entered for it.
                let mut above = match self.model.history_states.get(*target) {
                    Some(history) => Some(history.parent.as_str()),
                    None => self.model.states[*target].parent.as_deref(),
                };
                while let Some(state) = above.filter(|state| Some(*state) != stop) {
                    self.states_to_enter.insert(state);
                    if self.model.states[state].is_parallel {
                        self.regions(state);
                    }
                    above = self.model.states[state].parent.as_deref();
                }
            }
        }
    }

    /// What a microstep enters is among what [`Tree::entered`] answers, and is
    /// all of it where no `<history>` is on the way: over many small documents
    /// with `<initial>` transitions to a state or a `<history>` at any depth, each
    /// transition's entry set is computed as Appendix D writes it, with nothing
    /// recorded and with records drawn at random.
    #[test]
    fn an_entry_set_is_never_more_than_what_the_bounds_read() {
        let mut numbers = Numbers(248);
        let mut exact = 0usize;
        let mut less_than_every_state_below = 0usize;
        let documents = 600;
        for document in 0..documents {
            let size = 4 + numbers.below(8);
            let ids: Vec<String> = (0..size).map(|index| format!("s{index}")).collect();
            let mut doc = Doc::new();
            for (index, id) in ids.iter().enumerate() {
                let parent =
                    (index > 0 && numbers.below(6) > 0).then(|| ids[numbers.below(index)].as_str());
                doc = doc.state(id, parent);
            }
            let below: BTreeMap<String, Vec<String>> = {
                let tree = Tree::of(&doc.model);
                let below = |id: &str| tree.below(Some(id)).iter().map(|s| s.to_string()).collect();
                ids.iter().map(|id| (id.clone(), below(id))).collect()
            };
            for (id, below) in below.iter().filter(|(_, below)| !below.is_empty()) {
                let drawn = below[numbers.below(below.len())].clone();
                if numbers.below(3) == 0 {
                    let default = below[numbers.below(below.len())].as_str();
                    doc = doc.history(&format!("h{id}"), id, "deep", default, Vec::new());
                }
                if numbers.below(3) == 0 {
                    doc.model.states.get_mut(id).expect("a state").is_parallel = true;
                } else if doc.model.history_states.contains_key(&format!("h{id}"))
                    && numbers.below(2) == 0
                {
                    doc = doc.initial_to(id, &[&format!("h{id}")]);
                } else {
                    doc = doc.initial_to(id, &[&drawn]);
                }
            }
            let model = &doc.model;
            let tree = Tree::of(model);
            let mut targets: Vec<&str> = ids.iter().map(String::as_str).collect();
            targets.extend(model.history_states.keys().map(String::as_str));
            for source in &ids {
                let target = targets[numbers.below(targets.len())];
                let named = [target.to_string()];
                let domain = tree.transition_domain(source, &named);
                let read: BTreeSet<&str> = tree.entered(domain, &named).into_iter().collect();
                for recorded in 0..3 {
                    let mut procedure = EntryProcedure {
                        model,
                        recorded: BTreeMap::new(),
                        states_to_enter: BTreeSet::new(),
                    };
                    for (id, history) in model.history_states.iter().filter(|_| recorded > 0) {
                        let held = &below[&history.parent];
                        let one = held[numbers.below(held.len())].as_str();
                        procedure.recorded.insert(id.as_str(), vec![one]);
                    }
                    procedure.add_each(&[target], domain);
                    let entered = procedure.states_to_enter;
                    assert!(
                        entered.is_subset(&read),
                        "document {document}: {source} to {target} enters {entered:?}, and \
                         {read:?} is read: {:?} {:?}",
                        model.states,
                        model.history_states
                    );
                    if model.history_states.is_empty() {
                        assert_eq!(entered, read, "document {document}: {source} to {target}");
                        exact += 1;
                    }
                }
                let every_below = tree.below(Some(target)).len();
                less_than_every_state_below += usize::from(read.len() < every_below);
            }
        }
        assert!(exact > documents, "{exact} entry sets are exact");
        assert!(
            less_than_every_state_below > 0,
            "no entry set leaves out a state below its target"
        );
    }

    /// A state its parent does not enter by default is not entered with it: the
    /// four `<raise>`s of the entry of `other` are in no microstep that `go`
    /// starts, so `go` leads to no event.
    #[test]
    fn a_state_beside_the_default_child_raises_nothing_when_the_parent_is_entered() {
        let raising = |names: [&str; 4]| names.iter().map(|name| raise(name)).collect();
        let doc = Doc::new()
            .state("start", None)
            .transition("start", on("go", "c", Vec::new()))
            .state("c", None)
            .state("first", Some("c"))
            .state("other", Some("c"))
            .entry("other", raising(["w", "x", "y", "z"]))
            .transition("start", on("kick", "", vec![raise("go")]));
        assert_eq!(doc.bound(), cascade(4, 4, 1));
        assert_eq!(doc.initial_to("c", &["first"]).bound(), chain(4, 0));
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
            .state("r2a", Some("r2"))
            .final_state("r2f", Some("r2"))
            .transition("r1a", on("go", "r1f", Vec::new()))
            .transition("r2a", on("go", "r2f", Vec::new()));
        assert_eq!(doc.bound(), chain(3, 0));
    }

    /// A `<parallel>` completes only where each of its regions can be in a final
    /// state: one with a region of no `<final>`, an atomic region or a region
    /// that is a `<parallel>` that cannot complete raises no `done.state` event,
    /// and the queue holds none; one whose every region can, a nested
    /// `<parallel>` among them, raises it with the last region's own.
    #[test]
    fn a_parallel_that_cannot_complete_raises_no_done_event() {
        let region = |doc: Doc| {
            doc.parallel("p", None)
                .state("r1", Some("p"))
                .state("r1a", Some("r1"))
                .final_state("r1f", Some("r1"))
                .transition("r1a", on("go", "r1f", Vec::new()))
        };
        let events = |doc: &Doc| {
            MacrostepLength::with_events(&doc.model)
                .expect("a macrostep has a length")
                .1
                .held
        };
        let open = region(Doc::new())
            .state("r2", Some("p"))
            .state("r2a", Some("r2"));
        assert_eq!(open.bound(), chain(1, 0));
        assert_eq!(events(&open), BTreeSet::from(["done.state.r1".to_string()]));

        let atomic = region(Doc::new()).state("r2", Some("p"));
        assert_eq!(atomic.bound(), chain(1, 0));

        let nested = |doc: Doc| {
            region(doc)
                .parallel("q", Some("p"))
                .state("q1", Some("q"))
                .state("q1a", Some("q1"))
        };
        assert_eq!(nested(Doc::new()).bound(), chain(1, 0));

        // Entering `r1f` raises `done.state.r1` and `done.state.p`; the entry of
        // `q1f` its region's and `q`'s own. A whole configuration of them, which
        // the entry of the document is read as, is all four.
        let completing = nested(Doc::new()).final_state("q1f", Some("q1"));
        assert_eq!(completing.bound(), chain(4, 0));
        assert!(events(&completing).contains("done.state.p"));
    }

    /// Two states of one region are never active together, so what their
    /// transitions raise on one event is not summed: the most of them counts.
    #[test]
    fn the_transitions_of_siblings_of_one_region_are_not_summed() {
        let doc = Doc::new()
            .state("r", None)
            .state("a", Some("r"))
            .state("b", Some("r"))
            .state("c", Some("r"))
            .transition("a", on("go", "b", vec![raise("x")]))
            .transition("b", on("go", "c", vec![raise("x"), raise("y")]))
            .transition("c", on("go", "", vec![raise("z")]));
        assert_eq!(doc.bound(), chain(2, 0));
    }

    /// Two regions that raise on one event are summed; on two events that no
    /// name both match they are not. Descriptors that overlap are one event's: `alarm` and `alarm.fire` both take `alarm.fire`.
    #[test]
    fn two_regions_are_summed_only_on_an_event_both_take() {
        let on_events = |first: &str, second: &str| {
            Doc::new()
                .parallel("p", None)
                .state("r1", Some("p"))
                .state("r2", Some("p"))
                .transition("r1", on(first, "", vec![raise("x"), raise("y")]))
                .transition("r2", on(second, "", vec![raise("z")]))
                .bound()
        };
        for (first, second, together) in [
            ("go", "go", true),
            ("go", "stop", false),
            ("alarm", "alarm.fire", true),
            ("alarm.smoke", "alarm.fire", false),
            ("alarm", "alarms", false),
            ("start go", "stop go", true),
        ] {
            let expected = if together { 3 } else { 2 };
            let depth = on_events(first, second).depth();
            assert_eq!(depth, Some(expected), "`{first}` and `{second}`");
        }
    }

    /// A transition of a state and one of a state above it are asked of one
    /// atomic state, which takes one of them: the most counts. Where a
    /// `<parallel>` lies between, another region's atomic state can take the
    /// one above beside the one below: both count when the one above has no
    /// target, and when it has one it exits what the one below exits, so
    /// one of the two is dropped.
    #[test]
    fn a_childs_transition_is_summed_with_its_ancestors_only_across_a_parallel() {
        let line = Doc::new()
            .state("top", None)
            .state("a", Some("top"))
            .state("b", Some("top"))
            .transition("top", on("go", "", vec![raise("x"), raise("y")]))
            .transition("a", on("go", "", vec![raise("z")]));
        assert_eq!(line.bound(), chain(2, 0));

        let across = |above: &str| {
            Doc::new()
                .state("out", None)
                .parallel("p", None)
                .state("r1", Some("p"))
                .state("a", Some("r1"))
                .state("b", Some("r1"))
                .state("r2", Some("p"))
                .transition("p", on("go", above, vec![raise("x"), raise("y")]))
                .transition("a", on("go", "b", vec![raise("z")]))
                .bound()
        };
        assert_eq!(across(""), chain(3, 0));
        assert_eq!(across("out"), chain(2, 0));
    }

    /// Two transitions with a target in two regions exit two sets that do not
    /// meet, and both count, whether each is written in the region's child or,
    /// with `type="internal"`, in the region. Two that both leave the
    /// `<parallel>` meet, and one counts.
    #[test]
    fn two_transitions_with_targets_are_summed_where_their_exits_do_not_meet() {
        let regions = || {
            Doc::new()
                .state("out", None)
                .parallel("p", None)
                .state("r1", Some("p"))
                .state("a1", Some("r1"))
                .state("a2", Some("r1"))
                .state("r2", Some("p"))
                .state("b1", Some("r2"))
                .state("b2", Some("r2"))
        };
        let apart = regions()
            .transition("a1", on("go", "a2", vec![raise("x")]))
            .transition("b1", on("go", "b2", vec![raise("y")]));
        assert_eq!(apart.bound(), chain(2, 0));

        let internal = |target: &str, event: &str| Transition {
            transition_type: "internal".to_string(),
            ..on("go", target, vec![raise(event)])
        };
        let within = regions()
            .transition("r1", internal("a2", "x"))
            .transition("r2", internal("b2", "y"));
        assert_eq!(within.bound(), chain(2, 0));

        let leaving = regions()
            .transition("a1", on("go", "out", vec![raise("x")]))
            .transition("b1", on("go", "out", vec![raise("y")]));
        assert_eq!(leaving.bound(), chain(1, 0));

        // One with no target exits nothing, and is taken beside one that
        // leaves the `<parallel>` from the other region.
        let beside = regions()
            .transition("a1", on("go", "", vec![raise("x")]))
            .transition("b1", on("go", "out", vec![raise("y"), raise("z")]));
        assert_eq!(beside.bound(), chain(3, 0));
    }

    /// The content of an eventless transition is a microstep's of its own: the
    /// one event it raises is the most a microstep does, over the two that run
    /// before the first dequeue.
    #[test]
    fn what_an_eventless_transition_raises_is_counted() {
        let doc = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .transition("a", on("go", "b", Vec::new()))
            .transition("b", on("", "c", vec![raise("note")]));
        assert_eq!(doc.bound(), chain(1, 1));
    }

    /// A transition on `*` is taken on an event no descriptor names, and beside
    /// one of another region on an event it names.
    #[test]
    fn a_wildcard_is_chosen_with_every_event() {
        let alone = Doc::new()
            .state("a", None)
            .state("b", None)
            .transition("a", on("*", "b", vec![raise("x")]));
        assert_eq!(alone.bound(), chain(1, 0));

        let beside = Doc::new()
            .parallel("p", None)
            .state("r1", Some("p"))
            .state("a1", Some("r1"))
            .state("a2", Some("r1"))
            .state("r2", Some("p"))
            .state("b1", Some("r2"))
            .state("b2", Some("r2"))
            .transition("a1", on("*", "a2", vec![raise("x")]))
            .transition("b1", on("stop", "b2", vec![raise("y")]));
        assert_eq!(beside.bound().depth(), Some(2));
    }

    /// A transition to a `<history>` from inside the history's parent has the
    /// parent for its domain and does not enter it; the default content is
    /// counted with the transition's own all the same.
    #[test]
    fn a_history_targeted_from_inside_its_parent_counts_its_default_content() {
        let doc = Doc::new()
            .state("room", None)
            .state("first", Some("room"))
            .state("second", Some("room"))
            .history("room_h", "room", "shallow", "first", vec![raise("y")])
            .transition("second", on("go", "room_h", vec![raise("x")]));
        assert_eq!(doc.bound(), chain(2, 0));
    }

    /// A transition to a `<history>` can have a domain below the state that
    /// holds the history: a record of a descendant narrows it. Two such in two
    /// regions of a `<parallel>` below the history's parent, each back to where
    /// it stands, are both taken, so both count.
    #[test]
    fn two_transitions_to_a_history_are_summed_across_a_parallel() {
        let doc = Doc::new()
            .state("top", None)
            .history("top_h", "top", "deep", "p", Vec::new())
            .parallel("p", Some("top"))
            .state("r1", Some("p"))
            .state("a1", Some("r1"))
            .state("r2", Some("p"))
            .state("b1", Some("r2"))
            .transition("a1", on("go", "top_h", vec![raise("x")]))
            .transition("b1", on("go", "top_h", vec![raise("y")]));
        assert_eq!(doc.bound(), chain(2, 0));
    }

    /// The exits of a microstep are of one configuration, and so are its
    /// entries: of the children of a compound the one that raises most, of the
    /// regions of a `<parallel>` every one. Leaving `p` exits `a2` or `a1`, and
    /// `b1`; entering it by default is read as entering any child of a region.
    #[test]
    fn exits_and_entries_are_those_of_one_configuration() {
        let regions = || {
            Doc::new()
                .state("out", None)
                .parallel("p", None)
                .state("r1", Some("p"))
                .state("a1", Some("r1"))
                .state("a2", Some("r1"))
                .state("r2", Some("p"))
                .state("b1", Some("r2"))
        };
        let exiting = regions()
            .exit("a1", vec![raise("x")])
            .exit("a2", vec![raise("x"), raise("y")])
            .exit("b1", vec![raise("z")])
            .transition("p", on("go", "out", vec![raise("w")]));
        assert_eq!(exiting.bound(), chain(3 + 1, 0));
        // One written in `a1` leaves with `a1` active, and `a2` is not.
        let from_a1 = regions()
            .exit("a1", vec![raise("x")])
            .exit("a2", vec![raise("x"), raise("y")])
            .transition("a1", on("go", "out", vec![raise("w"), raise("w")]));
        assert_eq!(from_a1.bound(), chain(1 + 2, 0));

        let entering = regions()
            .entry("a1", vec![raise("x")])
            .entry("a2", vec![raise("x"), raise("y")])
            .entry("b1", vec![raise("z")])
            .transition("out", on("go", "p", vec![raise("w")]));
        assert_eq!(entering.bound(), chain(3 + 1, 0));
        // A transition within `r1` enters nothing of `r2`: the most is then the
        // entry of the whole configuration.
        let within = regions()
            .entry("a2", vec![raise("x"), raise("y")])
            .entry("b1", vec![raise("z"), raise("z")])
            .transition("a1", on("go", "a2", vec![raise("w")]));
        assert_eq!(within.bound(), chain(2 + 2, 0));
    }

    /// The configuration the document starts in is entered in one microstep,
    /// and the one a host stops the machine in is exited in one: with no
    /// transition that does either, the whole of each counts.
    #[test]
    fn the_first_entry_and_the_last_exit_are_microsteps() {
        let regions = || {
            Doc::new()
                .parallel("p", None)
                .state("r1", Some("p"))
                .state("r2", Some("p"))
        };
        let started = regions()
            .entry("p", vec![raise("x")])
            .entry("r1", vec![raise("x")])
            .entry("r2", vec![raise("x")]);
        assert_eq!(started.bound(), chain(3, 0));
        let stopped = regions()
            .exit("p", vec![raise("x")])
            .exit("r1", vec![raise("x")])
            .exit("r2", vec![raise("x")]);
        assert_eq!(stopped.bound(), chain(3, 0));
    }

    /// Entering a `<final>` of the `<scxml>` element ends the run, which exits
    /// it at once with what the microstep raised still queued: its `<onexit>` is
    /// counted with its `<onentry>` and the transition's content.
    #[test]
    fn a_top_level_final_is_exited_on_the_queue_its_entry_left() {
        let doc = Doc::new()
            .state("a", None)
            .final_state("end", None)
            .entry("end", vec![raise("x")])
            .exit("end", vec![raise("y")])
            .transition("a", on("go", "end", vec![raise("z")]));
        assert_eq!(doc.bound(), chain(3, 0));
    }

    /// Fifty `<raise>`s in the transitions of one region of a `<parallel>`, at
    /// most three in any one, and none elsewhere: a microstep takes one
    /// transition of the region, and no region has a `<final>`, so the queue is
    /// three deep, where the sum of the document and a completion that cannot
    /// happen made it fifty-one.
    #[test]
    fn fifty_raises_in_one_region_need_the_slots_of_its_largest_transition() {
        let mut doc = Doc::new()
            .parallel("panel", None)
            .state("mode", Some("panel"))
            .state("lamp", Some("panel"))
            .state("dark", Some("lamp"))
            .state("lit", Some("lamp"))
            .transition("dark", on("lamp.toggle", "lit", Vec::new()))
            .transition("lit", on("lamp.toggle", "dark", Vec::new()));
        let sizes: Vec<usize> = (0..17).map(|mode| if mode < 16 { 3 } else { 2 }).collect();
        assert_eq!(sizes.iter().sum::<usize>(), 50);
        for mode in 0..sizes.len() {
            doc = doc.state(&format!("mode_{mode}"), Some("mode"));
        }
        for (mode, raises) in sizes.iter().enumerate() {
            let next = format!("mode_{}", (mode + 1) % sizes.len());
            let shown = (0..*raises)
                .map(|line| raise(&format!("show.{line}")))
                .collect();
            doc = doc.transition(&format!("mode_{mode}"), on("mode.next", &next, shown));
        }
        assert_eq!(doc.bound(), chain(3, 0));
        assert_eq!(doc.bound().depth(), Some(3));
    }

    /// A small generator of numbers, the same on every run.
    struct Numbers(u64);

    impl Numbers {
        fn below(&mut self, limit: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as usize % limit
        }
    }

    /// `id` and every state above it, nearest first.
    fn line_of<'m>(model: &'m SCXMLModel, id: &'m str) -> Vec<&'m str> {
        let mut line = vec![id];
        while let Some(parent) = model.states[line[line.len() - 1]].parent.as_deref() {
            line.push(parent);
        }
        line
    }

    /// Every configuration of what lies below `state`, written out.
    fn every_configuration<'m>(
        model: &'m SCXMLModel,
        state: Option<&str>,
    ) -> Vec<BTreeSet<&'m str>> {
        let below: Vec<Vec<BTreeSet<&'m str>>> = model
            .states
            .iter()
            .filter(|(_, child)| child.parent.as_deref() == state)
            .map(|(id, _)| {
                let mut each = every_configuration(model, Some(id));
                for configuration in &mut each {
                    configuration.insert(id);
                }
                each
            })
            .collect();
        if below.is_empty() {
            return vec![BTreeSet::new()];
        }
        if !state.is_some_and(|id| model.states[id].is_parallel) {
            return below.into_iter().flatten().collect();
        }
        below
            .into_iter()
            .fold(vec![BTreeSet::new()], |regions, region| {
                regions
                    .iter()
                    .flat_map(|others| region.iter().map(move |one| others | one))
                    .collect()
            })
    }

    /// What `transition`, written in `source`, exits of `configuration`, as
    /// Appendix D says; of the records a `<history>` target can hold, by the
    /// one that has it exit least.
    fn exited<'m>(
        model: &'m SCXMLModel,
        source: &'m str,
        transition: &Transition,
        configuration: &BTreeSet<&'m str>,
    ) -> BTreeSet<&'m str> {
        let Some(target) = transition.targets.first() else {
            return BTreeSet::new();
        };
        let strictly_below =
            |id: &'m str, above: &str| id != above && line_of(model, id).contains(&above);
        let effective: Vec<&str> = match model.history_states.get(target) {
            Some(history) => model
                .states
                .keys()
                .map(String::as_str)
                .filter(|id| strictly_below(id, &history.parent))
                .collect(),
            None => vec![model.states.get_key_value(target).expect("a state").0],
        };
        effective
            .into_iter()
            .map(|target| {
                let compound = |id: &str| !model.states[id].is_parallel;
                let domain = if transition.transition_type == "internal"
                    && compound(source)
                    && strictly_below(target, source)
                {
                    Some(source)
                } else {
                    line_of(model, source)
                        .into_iter()
                        .skip(1)
                        .find(|id| compound(id) && strictly_below(target, id))
                };
                configuration
                    .iter()
                    .copied()
                    .filter(|id| domain.is_none_or(|domain| strictly_below(id, domain)))
                    .collect::<BTreeSet<&str>>()
            })
            .min_by_key(BTreeSet::len)
            .expect("a history's parent has a child")
    }

    /// The most the transitions one microstep takes count, each as its state
    /// does, where every state has at most one and one event selects them all,
    /// found by trying every configuration, and for each of its
    /// atomic states every transition of it or a state above it, or none, whatever
    /// a guard would say; a choice two of whose transitions conflict is one
    /// Appendix D cuts down to another of those tried.
    fn most_by_trying(model: &SCXMLModel, count: impl Fn(&str) -> usize) -> usize {
        let mut most = 0;
        for configuration in every_configuration(model, None) {
            let mut choices: Vec<BTreeSet<&str>> = vec![BTreeSet::new()];
            for atomic in configuration.iter().filter(|id| {
                !model
                    .states
                    .values()
                    .any(|state| state.parent.as_deref() == Some(**id))
            }) {
                let asked: Vec<&str> = line_of(model, atomic)
                    .into_iter()
                    .filter(|id| !model.states[*id].transitions.is_empty())
                    .collect();
                let mut next = choices.clone();
                for choice in &choices {
                    for source in &asked {
                        let mut with = choice.clone();
                        with.insert(source);
                        next.push(with);
                    }
                }
                next.sort();
                next.dedup();
                choices = next;
            }
            for choice in choices {
                let exits: Vec<BTreeSet<&str>> = choice
                    .iter()
                    .map(|id| exited(model, id, &model.states[*id].transitions[0], &configuration))
                    .collect();
                let conflict = exits
                    .iter()
                    .enumerate()
                    .any(|(index, one)| exits[..index].iter().any(|other| !one.is_disjoint(other)));
                if !conflict {
                    most = most.max(choice.iter().map(|id| count(id)).sum());
                }
            }
        }
        most
    }

    /// What one selection takes is never more than [`Selection::most`] says:
    /// over many small documents, each state with at most one transition on one
    /// event, with or without a target, internal or external, to a state or to
    /// a `<history>`, the answer is held to what trying every configuration and
    /// every choice of its atomic states finds. It is the sum of them all in
    /// few, so the answer is not that sum.
    #[test]
    fn a_selection_is_never_more_than_what_the_bound_reads() {
        let mut numbers = Numbers(76);
        let mut exact = 0usize;
        let mut below_the_sum = 0usize;
        let documents = 600;
        for document in 0..documents {
            let size = 3 + numbers.below(6);
            let ids: Vec<String> = (0..size).map(|index| format!("s{index}")).collect();
            let mut doc = Doc::new();
            for (index, id) in ids.iter().enumerate() {
                let parent =
                    (index > 0 && numbers.below(5) > 0).then(|| ids[numbers.below(index)].as_str());
                doc = doc.state(id, parent);
            }
            let parents: BTreeSet<String> = doc
                .model
                .states
                .values()
                .filter_map(|state| state.parent.clone())
                .collect();
            for (index, parent) in parents.iter().enumerate() {
                doc.model
                    .states
                    .get_mut(parent)
                    .expect("a state")
                    .is_parallel = numbers.below(2) == 0;
                doc = doc.history(&format!("h{index}"), parent, "deep", parent, Vec::new());
            }
            for id in &ids {
                let target = match numbers.below(6) {
                    0 => continue,
                    1 | 2 => String::new(),
                    3 if !parents.is_empty() => format!("h{}", numbers.below(parents.len())),
                    _ => ids[numbers.below(size)].clone(),
                };
                let mut transition = on("go", &target, Vec::new());
                if numbers.below(3) == 0 {
                    transition.transition_type = "internal".to_string();
                }
                doc = doc.transition(id, transition);
            }
            let model = &doc.model;
            let tree = Tree::of(model);
            let count = |id: &str| 1 << ids.iter().position(|known| known == id).expect("a state");
            let chosen: Vec<Selectable<'_>> = model
                .states
                .iter()
                .filter_map(|(id, state)| {
                    let transition = state.transitions.first()?;
                    Some(Selectable {
                        source: id,
                        exits: Exits::of(&tree, model, id, transition),
                        count: count(id),
                    })
                })
                .collect();
            let read = Selection::of(model).most(&chosen);
            let tried = most_by_trying(model, count);
            assert!(
                read >= tried,
                "document {document}: {read} read, {tried} taken by {:?}",
                model.states
            );
            exact += usize::from(read == tried);
            below_the_sum += usize::from(read < chosen.iter().map(|one| one.count).sum());
        }
        assert!(exact > documents / 2, "{exact} of {documents} are exact");
        assert!(
            below_the_sum > documents / 2,
            "{below_the_sum} of {documents} are below the sum"
        );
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

    /// Inline `<content>` can fail only where its text can be an expression: a
    /// data model that evaluates none carries the text the build finished.
    #[test]
    fn an_inline_donedata_content_counts_only_where_it_can_be_an_expression() {
        let nothing_raised = InternalQueueBound::Proven {
            bound: 0,
            case: ProvenCase::NothingRaises,
        };
        for (datamodel, proven) in [
            (Datamodel::EcmaScript, chain(1, 0)),
            (Datamodel::SceStatic, nothing_raised.clone()),
            (Datamodel::Null, nothing_raised),
        ] {
            let mut doc = Doc::new()
                .names("error.execution")
                .state("a", None)
                .final_state("done", None)
                .transition("a", on("go", "done", Vec::new()));
            doc.model.datamodel = datamodel;
            doc.model
                .states
                .get_mut("done")
                .expect("added above")
                .donedata = Some(DoneData {
                content: DoneDataContent::InlineText("two words".to_string()),
                ..DoneData::default()
            });
            assert_eq!(doc.bound(), proven, "{datamodel:?}");
        }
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

        // On a `<parallel>` of two atomic regions it is asked from each.
        let parallel = Doc::new()
            .names("error.execution")
            .parallel("a", None)
            .state("r1", Some("a"))
            .state("r2", Some("a"))
            .state("b", None)
            .transition("a", guarded);
        assert_eq!(parallel.bound(), chain(2, 0));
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

    /// A fact said into the session's journal raises its event as `<raise>`
    /// does (docs/adr/0114, D1); an observation, the same send of another
    /// system's thing, raises nothing (docs/adr/0238, step 8), and counts the
    /// one error it can be refused with only where the document takes it. Red if
    /// the bound counts an observation as the fact it is not.
    #[test]
    fn an_observation_counts_no_event_of_its_own() {
        let send = |origin: &str, version: &str| Action {
            action_type: "send".to_string(),
            send_type: crate::forge::journal::SEND_TYPE.to_string(),
            event: "note".to_string(),
            observed_origin: origin.to_string(),
            observed_version: version.to_string(),
            ..Action::default()
        };
        let fact = Doc::new()
            .state("a", None)
            .entry("a", vec![send("", ""), send("", "")]);
        assert_eq!(fact.bound(), chain(2, 0));

        let observations = || {
            Doc::new()
                .state("a", None)
                .entry("a", vec![send("'a1'", "'1'"), send("'a2'", "'1'")])
        };
        assert_eq!(
            observations().bound(),
            InternalQueueBound::Proven {
                bound: 0,
                case: ProvenCase::NothingRaises
            }
        );
        assert_eq!(
            observations().names("error.execution").bound(),
            chain(1, 0),
            "the first that is refused ends the block"
        );
    }

    /// A delayed send to `#_internal` joins the internal queue only when it
    /// comes due, between macrosteps, onto an empty queue: it starts a
    /// macrostep of its own, and is counted as the one slot it takes then. A
    /// timer that arms itself again from the transition that takes it is a
    /// chain of macrosteps, not of internal events, and its depth is proven; the
    /// same send at once takes its own event for ever.
    #[test]
    fn a_delayed_send_to_the_internal_queue_starts_a_macrostep_of_its_own() {
        let send = |delay_us: i64| Action {
            action_type: "send".to_string(),
            event: "tick".to_string(),
            target: "#_internal".to_string(),
            delay: if delay_us > 0 { "1s" } else { "" }.to_string(),
            delay_us,
            ..Action::default()
        };
        let armed = Doc::new()
            .state("a", None)
            .entry("a", vec![send(1_000_000)]);
        assert_eq!(armed.bound(), chain(1, 0));

        let periodic = armed.transition("a", on("tick", "", vec![send(1_000_000)]));
        assert_eq!(periodic.bound(), chain(1, 0));

        let at_once = Doc::new()
            .state("a", None)
            .entry("a", vec![send(0)])
            .transition("a", on("tick", "", vec![send(0)]));
        not_proven_because(
            &at_once.bound(),
            "`tick` starts a microstep that raises more",
        );
    }

    /// A delayed send to any other target is delivered after the macrostep
    /// that made it, where what it delivers or the error of its delivery can
    /// reach the internal queue of a macrostep under way.
    #[test]
    fn a_delayed_send_to_another_target_is_not_proven() {
        let send = Action {
            action_type: "send".to_string(),
            event: "note".to_string(),
            target: "#_parent".to_string(),
            delay: "1s".to_string(),
            delay_us: 1_000_000,
            ..Action::default()
        };
        let doc = Doc::new().state("a", None).entry("a", vec![send]);
        not_proven_because(&doc.bound(), "a delayed <send> to #_parent");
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

    // ── docs/adr/0169, D2 item 4: a loop is refused, the rest is not judged ──

    /// The kind of `bound`'s reason, where no depth is proven.
    fn kind_of(bound: &InternalQueueBound) -> Unproven {
        match bound {
            InternalQueueBound::NotProven { kind, .. } => *kind,
            proven => panic!("expected no proven depth, got {proven:?}"),
        }
    }

    /// `doc` with the invocation of `a` holding a `<finalize>` the model keeps
    /// only as its text, which this bound does not count.
    fn hosting(mut doc: Doc) -> Doc {
        if let Some(crate::model::Invoke::Scxml(info)) = doc
            .model
            .states
            .get_mut("a")
            .expect("the state is added first")
            .invokes
            .first_mut()
        {
            info.finalize_content = "seen = 1".to_string();
        }
        doc
    }

    /// Each loop that grows the internal queue is refused as
    /// `obligation/state-unbounded` with the reason the bound gives: a handler
    /// of `error.execution` that runs a statement that can fail and stays, and
    /// an eventless guard that can fail.
    #[test]
    fn a_loop_of_the_internal_queue_is_refused() {
        let handler = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .entry("a", vec![failing_assign()])
            .transition("a", on("error.execution", "", vec![failing_assign()]));
        let mut guarded = eventless("b");
        guarded.native_guard_fails = true;
        let guard = Doc::new()
            .names("error.execution")
            .state("a", None)
            .state("b", None)
            .transition("a", guarded);
        for doc in [&handler, &guard] {
            let bound = doc.bound();
            assert_eq!(kind_of(&bound), Unproven::Loop, "{bound:?}");
            let Some(ValidationError::ObligationStateUnbounded { machine, reason }) =
                bound.refusal("m")
            else {
                panic!("a loop is refused: {bound:?}");
            };
            assert_eq!(machine, "m");
            assert!(bound.basis().contains(&reason), "{reason}");
        }
    }

    /// A chain of internal events that leads back to itself only through a
    /// transition with a condition can be ended by the condition, which the
    /// bound does not read: not judged, not refused. The same chain with no
    /// condition is a loop.
    #[test]
    fn a_chain_that_passes_a_condition_is_not_judged() {
        let mut echo = on("ping", "", vec![raise("ping")]);
        echo.cond = "first".to_string();
        let conditional = Doc::new()
            .state("a", None)
            .entry("a", vec![raise("ping")])
            .transition("a", echo);
        let bound = conditional.bound();
        assert_eq!(
            kind_of(&bound),
            Unproven::Uncounted(Uncounted::GuardedChain),
            "{bound:?}"
        );
        assert!(bound.refusal("m").is_none());
        not_proven_because(&bound, "condition");

        let unconditional = Doc::new()
            .state("a", None)
            .entry("a", vec![raise("ping")])
            .transition("a", on("ping", "", vec![raise("ping")]));
        let bound = unconditional.bound();
        assert_eq!(kind_of(&bound), Unproven::Loop, "{bound:?}");
        assert!(bound.refusal("m").is_some());
    }

    /// Whether a macrostep ends is docs/adr/0169's D2 item 3, not the bound of
    /// the state: eventless transitions in a cycle, and one with no target, are
    /// not judged and not refused, each named by its cause.
    #[test]
    fn an_eventless_cycle_is_not_judged() {
        let cycle = Doc::new()
            .state("a", None)
            .state("b", None)
            .state("c", None)
            .entry("b", vec![raise("note")])
            .transition("a", on("go", "b", Vec::new()))
            .transition("b", eventless("c"))
            .transition("c", eventless("b"));
        let targetless = Doc::new()
            .state("a", None)
            .entry("a", vec![raise("note")])
            .transition("a", eventless(""));
        for (doc, cause) in [
            (&cycle, Uncounted::EventlessCycle),
            (&targetless, Uncounted::EventlessWithoutTarget),
        ] {
            let bound = doc.bound();
            assert_eq!(kind_of(&bound), Unproven::Uncounted(cause), "{bound:?}");
            assert!(bound.refusal("m").is_none());
        }
        assert_eq!(Uncounted::EventlessCycle.name(), "eventless-cycle");
    }

    /// A construct the bound does not count is not judged: it is not refused,
    /// and its cause is named.
    #[test]
    fn a_construct_the_bound_does_not_count_is_not_judged() {
        let host = hosting(invoking(Vec::new()));
        let bound = host.bound();
        assert_eq!(
            kind_of(&bound),
            Unproven::Uncounted(Uncounted::Finalize),
            "{bound:?}"
        );
        assert!(bound.refusal("m").is_none());
        assert_eq!(Uncounted::Finalize.name(), "finalize");
        let mut script = Doc::new().state("a", None);
        script.model.needs_script_engine = true;
        assert_eq!(
            kind_of(&script.bound()),
            Unproven::Uncounted(Uncounted::ScriptEngine)
        );
        assert!(script.bound().refusal("m").is_none());
    }

    /// The walk goes on past an invocation the bound does not count, so a loop
    /// beside it is found and refused; without the loop the invocation's
    /// reason stands, as the policy states it.
    #[test]
    fn a_loop_beside_an_uncounted_invocation_is_still_refused() {
        let looping = hosting(
            invoking(Vec::new())
                .names("error.execution")
                .entry("a", vec![failing_assign()])
                .transition("a", on("error.execution", "", vec![failing_assign()])),
        );
        let bound = looping.bound();
        assert_eq!(kind_of(&bound), Unproven::Loop, "{bound:?}");
        assert!(bound.refusal("m").is_some());
        not_proven_because(&bound, "error.execution");

        let quiet = hosting(invoking(Vec::new()).names("error.execution"));
        not_proven_because(&quiet.bound(), "<finalize>");
    }

    /// A `sce-static` handler of `error.execution` that counts by `+ 1` fails
    /// at the count's largest value and raises the event it takes, so the
    /// machine is refused; counted by `saturatingAdd`, the handler raises
    /// nothing and the depth is proven. Read as every lane reads it
    /// ([`InternalQueueBound::of_document`]).
    #[test]
    fn a_handler_that_counts_by_a_sum_that_can_fail_is_refused() {
        let read = |count: &str| {
            let document = format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="m">
  <datamodel>
    <data id="count" sce:type="uint8" expr="0"/>
    <data id="errors" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="tick">
      <assign location="count" expr="count + 1"/>
    </transition>
    <transition event="error.execution" type="internal">
      <assign location="errors" expr="{count}"/>
    </transition>
  </state>
</scxml>"#
            );
            let mut model = crate::parser::SCXMLParser::new()
                .parse_string(&document, "m")
                .expect("parses");
            crate::analyzer::analyze(&mut model, "m.scxml");
            InternalQueueBound::of_document(&model).expect("lowers")
        };
        let plus = read("errors + 1");
        assert_eq!(kind_of(&plus), Unproven::Loop, "{plus:?}");
        assert!(plus.refusal("m").is_some());
        let saturating = read("saturatingAdd(errors, 1)");
        assert!(saturating.depth().is_some(), "{saturating:?}");
        assert!(saturating.refusal("m").is_none());
    }

    /// A handler of `error.communication` that counts by `+ 1` can fail only
    /// to compute, which raises `error.execution` and never the event it
    /// takes; with `error.execution` counted by a sum that cannot fail, the
    /// chain ends and the depth is proven. A handler that sends where nothing
    /// may answer raises its own event again, and the machine is refused.
    /// Red if a site that fails to compute is read as raising every error
    /// event the document names (`Analysis::may_raise`).
    #[test]
    fn a_site_raises_its_own_error_and_not_every_error_of_the_document() {
        let send = || Action {
            action_type: "send".to_string(),
            event: "ping".to_string(),
            target: "#_parent".to_string(),
            ..Action::default()
        };
        let peer = |handler: Action| {
            Doc::new()
                .names("error.execution")
                .names("error.communication")
                .state("a", None)
                .transition("a", on("tick", "", vec![send()]))
                .transition("a", on("error.communication", "", vec![handler]))
                .transition("a", on("error.execution", "", Vec::new()))
        };
        let counting = peer(failing_assign()).bound();
        assert!(counting.depth().is_some(), "{counting:?}");
        assert!(counting.refusal("m").is_none());

        let sending = peer(send()).bound();
        assert_eq!(kind_of(&sending), Unproven::Loop, "{sending:?}");
        not_proven_because(&sending, "error.communication");
    }

    #[test]
    fn the_basis_is_written_in_lines_of_a_comment_width() {
        let bound = InternalQueueBound::NotProven {
            reason: "a reason long enough to need more than one line of a comment to hold all \
                     of the words it is written in"
                .to_string(),
            kind: Unproven::Uncounted(Uncounted::Statement),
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

    /// `doc` with the invocation of `a` replaced by `invoke`.
    fn invoking_as(mut doc: Doc, invoke: crate::model::Invoke) -> Doc {
        let invokes = &mut doc
            .model
            .states
            .get_mut("a")
            .expect("the state is added first")
            .invokes;
        invokes.clear();
        invokes.push(invoke);
        doc
    }

    /// An invocation that is no local child session, which was not counted,
    /// raises on the internal queue only as it starts: one `error.execution`
    /// for the failure that ends its start, whatever its kind, and one for
    /// each argument that can fail to be computed. What it answers later
    /// reaches the external queue. Turns red if `non_local_start` drops the
    /// start's own failure (`.saturating_add(1)`), counts an argument the
    /// lowering proved or a literal, or misses one it did not.
    #[test]
    fn an_invocation_of_another_kind_counts_its_arguments_and_its_end() {
        use crate::model::{
            HybridInvokeInfo, Invoke, InvokeBase, MeshRpcInvokeInfo, UnsupportedInvokeInfo,
        };
        let base = |params: Vec<Param>| InvokeBase {
            invoke_id: "job".to_string(),
            params,
            ..InvokeBase::default()
        };
        let kinds = [
            Invoke::Hybrid(HybridInvokeInfo::default()),
            Invoke::MeshRpc(MeshRpcInvokeInfo {
                base: base(Vec::new()),
                ..MeshRpcInvokeInfo::default()
            }),
            Invoke::Unsupported(UnsupportedInvokeInfo {
                base: base(Vec::new()),
                ..UnsupportedInvokeInfo::default()
            }),
        ];
        for invoke in kinds {
            let doc = invoking_as(invoking(Vec::new()), invoke).names("error.execution");
            assert_eq!(doc.bound(), chain(1, 0));
        }

        let mut peer = invoking(Vec::new()).names("error.execution");
        if let Some(Invoke::Scxml(info)) = peer
            .model
            .states
            .get_mut("a")
            .expect("the state is added first")
            .invokes
            .first_mut()
        {
            info.remote_mesh_target = Some("peer".to_string());
        }
        assert_eq!(peer.bound(), chain(1, 0));

        let literal = Param {
            name: "l".to_string(),
            is_static_literal: true,
            static_value: "1".to_string(),
            ..Param::default()
        };
        let proven = Param {
            name: "p".to_string(),
            expr: "n".to_string(),
            native_value: "self.n".to_string(),
            ..Param::default()
        };
        let failing = Param {
            name: "f".to_string(),
            expr: "n + 1".to_string(),
            native_value: "self.n.checked_add(1)".to_string(),
            native_fails: true,
            ..Param::default()
        };
        let unlowered = Param {
            name: "u".to_string(),
            expr: "n".to_string(),
            ..Param::default()
        };
        let host = invoking_as(
            invoking(Vec::new()),
            Invoke::Unsupported(UnsupportedInvokeInfo {
                base: base(vec![literal, proven, failing, unlowered]),
                ..UnsupportedInvokeInfo::default()
            }),
        )
        .names("error.execution");
        assert_eq!(host.bound(), chain(3, 0));

        // A document that names no `error.execution` has no member to raise.
        let silent = invoking_as(
            invoking(Vec::new()),
            Invoke::Hybrid(HybridInvokeInfo::default()),
        );
        assert_eq!(silent.bound().depth(), Some(0));
    }

    /// A `<finalize>` body, which was not counted, is counted as any other
    /// block is: what it raises, and the error of a statement in it that fails,
    /// whether or not the model has script text for it. Turns red if
    /// `invocations` drops `self.block(&info.finalize_actions)`, or reads the
    /// body only where the text is not empty.
    #[test]
    fn a_finalize_body_is_counted_as_a_block() {
        let finalizing = |text: &str, actions: Vec<Action>| {
            let mut doc = invoking(Vec::new()).names("error.execution");
            if let Some(crate::model::Invoke::Scxml(info)) = doc
                .model
                .states
                .get_mut("a")
                .expect("the state is added first")
                .invokes
                .first_mut()
            {
                info.finalize_content = text.to_string();
                info.finalize_actions = actions;
            }
            doc
        };
        assert_eq!(
            finalizing("seen = 1", vec![raise("seen")]).bound(),
            chain(1, 0)
        );
        assert_eq!(
            finalizing("seen = 1", vec![raise("seen"), failing_assign()]).bound(),
            chain(2, 0)
        );
        // A body the script text leaves out is counted all the same.
        assert_eq!(finalizing("", vec![raise("seen")]).bound(), chain(1, 0));
        // The script text alone is not counted.
        assert_eq!(
            kind_of(&finalizing("seen = 1", Vec::new()).bound()),
            Unproven::Uncounted(Uncounted::Finalize)
        );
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

    /// Two events of the first generation, each of which raises two more: six
    /// internal events taken, each one microstep.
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
        assert_eq!(length.internal_events, 2 + 2 * 2);
        assert_eq!(length.microsteps(), 7);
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
