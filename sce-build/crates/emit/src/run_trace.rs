// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The run trace: the one JSON format in which every lane writes a run of a
//! machine as the steps of Appendix D it took (docs/adr/0115, D4 and D8), so one
//! judge, `sce-codegen formal traces`, can decide whether the run is a
//! behaviour of the document's model.
//!
//! A run is a sequence of steps, each one of the steps `docs/formal/AppendixD.tla`
//! names an action of the interpreter:
//!
//! | Step | AppendixD | What it says |
//! |---|---|---|
//! | `start` | `Start` | `entered`, `configuration`, `datamodel`, `called` |
//! | `eventless` | `Eventless` | `fired`, `exited`, `entered`, `configuration`, `datamodel`, `called` |
//! | `internal` | `Internal` | `event`, `data`, `fired`, `exited`, `entered`, `configuration`, `datamodel`, `called` |
//! | `external` | `External` | `event`, `data`, `fired`, `exited`, `entered`, `configuration`, `datamodel`, `called` |
//! | `stop` | `Stop` | `exited`, `outcome`, `datamodel`, `called` |
//!
//! `fired` is the transitions the step's microstep took, in the order they were
//! selected, each by its source state and its position among that state's own
//! transitions in document order (the row of the emitted transition table,
//! docs/adr/0089); `exited` and `entered` are the states in the order the step
//! exited and entered them; `configuration` is the states active once it was
//! over, a set; `event` is the name of the event an event step took off its
//! queue, the one `_event.name` holds while it is taken: the whole name it was
//! raised or sent under, never a descriptor that matched it, the event of the
//! document a runtime resolved it to, nor the wildcard; `outcome` is the
//! top-level `<final>` a stop ended the run in, or `null`. They are
//! AppendixD's record `told` and the variables
//! `configuration`, `currentEvent` and `outcome` after the step.
//!
//! Beside them a step says the data the model holds (docs/adr/0156, D17):
//! `datamodel` is the variables once the step is over, each `<data>` by its
//! id with its value in the saved form every lane writes (a map as the array
//! of its entries in put order, a 64-bit integer as the text of its digits;
//! `schemas/sce-saved-state.v4.schema.json`), computed after the step and not
//! by `save()`, which is valid only between macrosteps; it is `null` at every
//! step of a run whose lane writes no saved form of the machine's variables,
//! a document of a data model other than `sce-static`, and an object at every
//! step otherwise. `data` is the data of the event an event step took, one
//! value in the same form: the object of its schema's fields, or the value
//! itself where its data are one value of a kind the schema types, a number,
//! a boolean, a text or a byte string (docs/adr/0156, the amendment of
//! 2026-12-09); or `null` for an event that carries none; and `called` is the calls of the host the step made
//! (`<sce:action>`), in the order it made them, each by its `name` with its
//! `arguments`, the object of them, or `null` for a call of none: AppendixD's
//! `told.called`, `currentEvent`'s data and `datamodel`. An event step
//! whose event selects nothing says so with no transition, no state exited and
//! none entered. A macrostep is the steps from a `start` or an `external` step
//! to the next one.
//!
//! Every step says every field its kind has, and no other (D4): a trace that
//! leaves something unsaid may be accepted though the run was wrong, so the
//! reader refuses it rather than let the judge guess. What the format does not
//! say is the environment's: an event from outside and a delayed send that comes
//! due (AppendixD's `Arrive` and `Due`). A runtime cannot tell where an event on
//! its external queue came from; the `external` step that takes one names it,
//! and the judge lets the model's environment have put it there.
//!
//! A run the model made, rather than a lane, is a scenario (docs/adr/0115, D8's
//! converse and D15): the run TLC gives of a violation or a witness, which every
//! lane replays. It says, beside its steps, what its environment did, which a
//! lane must do to replay it: its `inputs`, each event that came from outside
//! (`arrive`, AppendixD's `Arrive`) or a delayed send that came due (`due`,
//! `Due`), with its data and the count of steps taken before it came, and an
//! event that came to a child the machine invokes with the path of invoke ids
//! that started the child (`invoke`, docs/adr/0261, D5); and, for a run that
//! ends in a cycle the model takes again and again, the place of the step the
//! `cycle` starts at, which a lane replays once. A lane's trace port writes
//! neither: what came to it is the harness's, and is not the run's to say.
//! A scenario of a machine that reads a value the deployment supplies or an
//! input of the host's says too what its environment gave them
//! (docs/adr/0115, D15): `deployed`, the object of each value the deployment
//! supplies by its `<data>`'s id, and `sampled`, each set of the inputs the
//! host holds from a moment of the run on, with the count of steps over then
//! (`after`, from 0, the start) and the object of each input by its id
//! (`inputs`); a turn reads the set held as it opens (docs/adr/0172, D2).
//! Each value is in the saved form.
//!
//! Beside its steps a run may say the steps of a door's tables of host handles
//! (docs/adr/0111, D3), the actions `docs/formal/HostHandle.tla` names, in its
//! `handles`: each with the count of the run's steps that were over when it
//! was taken (`after`), what it did (`op`), and, for a step of one handle,
//! the kind of the table as the document names it (`table`) and the handle's
//! index (`handle`, its `slot` and `generation`):
//!
//! | `op` | HostHandle | What it says beside |
//! |---|---|---|
//! | `take` | `Take` | `scope`, the handle it was taken in, or `null` |
//! | `release` | `Release` | |
//! | `let-go` | `LetGo` | |
//! | `end-delivery` | `EndDelivery` | |
//! | `machine-end` | `MachineEnd` | |
//! | `take-end` | `TakeEnd` | `end`, `how`, `scoped` |
//! | `flush` | `Flush` | `end`, `how`, `scoped` |
//! | `start-run` | `StartRun` | |
//! | `run-refused` | none: `StartRun` not enabled | |
//! | `finish-run` | `FinishRun` | |
//! | `drop` | `HostDropHandle` | |
//! | `run-end` | `RunEnd` | no `table` and no `handle` |
//!
//! `end` is which of the kind's ends a step posted or took (`released`,
//! `delivery-ended`), `how` whether the host said so or dropped its value
//! (`explicit`, `dropped`), and `scoped` how many handles ended with it. A
//! judge of the machine's steps reads `steps` alone; the judge of the door
//! reads `handles` (`sce-codegen formal traces`, the manifest's `doors`). A
//! run of a door alone says no step of the machine and its `handles`.
//!
//! Nothing here knows a language or a model: each lane's trace port writes the
//! form ([`RunTrace::to_json`] is the writer of reference), described by
//! `tests/forge/conformance/run_trace.schema.json`, and
//! `sce-codegen formal traces` reads it ([`RunTrace::from_json`]) and judges it.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

pub use crate::history_common::HistoryError as TraceError;

/// The version of the JSON form this module reads and writes. A reader that
/// meets another refuses the file instead of guessing at it. Version 2 is
/// version 1 with each step's data (docs/adr/0156, D17): a reader of one never
/// reads the other, so a run recorded before the data were written is
/// recorded again rather than judged on its control alone. Version 3 is
/// version 2 with the steps of a door's tables (`handles`, docs/adr/0111, D3),
/// which a reader of version 2 would refuse as a field it does not know.
pub const TRACE_FORMAT_VERSION: u64 = 3;

/// A transition a step took, by the row of the emitted transition table that
/// names it (docs/adr/0089).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fired {
    /// The id of the state the transition is written in.
    pub source: String,
    /// Its position among `source`'s own transitions in document order, from 0.
    pub index: u32,
}

/// What a microstep did, as a step on eventless transitions or on an event says
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Microstep {
    /// The transitions taken, in the order they were selected.
    pub fired: Vec<Fired>,
    /// The states exited, in the order they were exited.
    pub exited: Vec<String>,
    /// The states entered, in the order they were entered.
    pub entered: Vec<String>,
    /// The states active once the step was over.
    pub configuration: Vec<String>,
}

/// One step of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The entry into the initial configuration.
    Start {
        /// The states entered, in the order they were entered.
        entered: Vec<String>,
        /// The states active once the entry was over.
        configuration: Vec<String>,
    },
    /// A microstep on eventless transitions.
    Eventless(Microstep),
    /// An event taken off the internal queue and what it selected.
    Internal {
        /// The event's name, as `_event.name` holds it.
        event: String,
        /// The microstep it selected, which takes nothing when it selected
        /// nothing.
        microstep: Microstep,
    },
    /// An event taken off the external queue and what it selected.
    External {
        /// The event's name, as `_event.name` holds it.
        event: String,
        /// The microstep it selected, which takes nothing when it selected
        /// nothing.
        microstep: Microstep,
    },
    /// The exit of the interpreter.
    Stop {
        /// The states exited, in the order they were exited.
        exited: Vec<String>,
        /// The top-level `<final>` the run ended in, or none.
        outcome: Option<String>,
    },
}

impl Step {
    /// The step's kind, as the form names it.
    pub fn kind(&self) -> &'static str {
        match self {
            Step::Start { .. } => "start",
            Step::Eventless(_) => "eventless",
            Step::Internal { .. } => "internal",
            Step::External { .. } => "external",
            Step::Stop { .. } => "stop",
        }
    }
}

/// The fields each kind of step says, in the order the form lists them.
pub fn fields_of(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "start" => Some(&["entered", "configuration", "datamodel", "called"]),
        "eventless" => Some(&[
            "fired",
            "exited",
            "entered",
            "configuration",
            "datamodel",
            "called",
        ]),
        "internal" | "external" => Some(&[
            "event",
            "data",
            "fired",
            "exited",
            "entered",
            "configuration",
            "datamodel",
            "called",
        ]),
        "stop" => Some(&["exited", "outcome", "datamodel", "called"]),
        _ => None,
    }
}

/// A call of the host a step made (an `<sce:action>`), as AppendixD tells it
/// in `told.called` (docs/adr/0156, D17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Called {
    /// The operation the action names.
    pub name: String,
    /// Its arguments, each by its name with its value in the saved form; none
    /// for a call of no argument.
    pub arguments: Option<Map<String, Value>>,
}

/// What a step says of the data the model holds, beside the control the
/// step's [`Step`] says (docs/adr/0156, D17).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said {
    /// The variables once the step was over, each `<data>` by its id with its
    /// value in the saved form; none where the lane writes no saved form of
    /// the machine's variables, which a run says at every step or at none.
    pub datamodel: Option<Map<String, Value>>,
    /// The data of the event an event step took, one value: the object of
    /// its schema's fields, or the one value its data are; none for an event
    /// that carries none, and for a step that takes no event.
    pub data: Option<Value>,
    /// The calls of the host the step made, in the order it made them.
    pub called: Vec<Called>,
}

/// Every kind of step the form has.
pub const KINDS: &[&str] = &["start", "eventless", "internal", "external", "stop"];

/// Every `op` a step of a door's tables has, in the order the form lists them.
pub const HANDLE_OPS: &[&str] = &[
    "take",
    "release",
    "let-go",
    "end-delivery",
    "machine-end",
    "take-end",
    "flush",
    "start-run",
    "run-refused",
    "finish-run",
    "drop",
    "run-end",
];

/// Every `op` a step of a machine's link table has, in the order the form
/// lists them (docs/adr/0111, D1): the actions of `docs/formal/LinkChannel.tla`
/// a table takes. They are steps of the run's `handles` beside a door's.
pub const LINK_OPS: &[&str] = &[
    "start-dial",
    "complete-dial",
    "end-dial",
    "host-open",
    "host-accept",
    "claim",
    "unclaim",
    "machine-close",
    "host-close",
];

/// The fields a step of a door's tables or of a link table says beside its
/// `after` and its `op`, by its op, in the order the form lists them.
pub fn handle_fields_of(op: &str) -> Option<&'static [&'static str]> {
    match op {
        "take" => Some(&["table", "handle", "scope"]),
        "release" | "let-go" | "end-delivery" | "machine-end" | "start-run" | "run-refused"
        | "finish-run" | "drop" | "host-open" | "claim" | "unclaim" => Some(&["table", "handle"]),
        "take-end" | "flush" => Some(&["table", "handle", "end", "how", "scoped"]),
        "run-end" => Some(&[]),
        "start-dial" => Some(&["table", "dial"]),
        "complete-dial" => Some(&["table", "dial", "handle"]),
        "end-dial" => Some(&["table", "dial", "ended"]),
        "machine-close" => Some(&["table", "handle", "reason"]),
        "host-close" => Some(&["table", "handle", "cause"]),
        "host-accept" => Some(&["table", "handle", "listener"]),
        _ => None,
    }
}

/// A handle of a door's table, by its index (docs/adr/0111, D4's generational
/// index): its slot in the table and its generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HandleIndex {
    /// The handle's slot in its table.
    pub slot: u32,
    /// The handle's generation.
    pub generation: u64,
}

/// Which of a kind's ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EndEvent {
    /// The kind's `released`.
    Released,
    /// The kind's `delivery-ended`.
    DeliveryEnded,
}

impl EndEvent {
    /// The end as the form names it.
    pub fn as_str(self) -> &'static str {
        match self {
            EndEvent::Released => "released",
            EndEvent::DeliveryEnded => "delivery-ended",
        }
    }
}

/// How an end came about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EndHow {
    /// The host said so.
    Explicit,
    /// The host's value was dropped without its end, which the runtime made
    /// in its place.
    Dropped,
}

impl EndHow {
    /// How, as the form names it.
    pub fn as_str(self) -> &'static str {
        match self {
            EndHow::Explicit => "explicit",
            EndHow::Dropped => "dropped",
        }
    }
}

/// An end of a handle as a step that posts it or takes it says it: which of
/// the kind's ends, how it came about, and how many handles ended with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HandleEnd {
    /// Which of the kind's ends.
    pub event: EndEvent,
    /// How it came about.
    pub how: EndHow,
    /// How many handles ended with it, at every depth of its scopes.
    pub scoped: u32,
}

/// What a step of one handle of a door's table did: the action of
/// `docs/formal/HostHandle.tla` it is, or a run the adapter did not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HandleOp {
    /// `Take`, in the handle `scope` names for a kind taken in a scope.
    Take {
        /// The handle the entry was taken in, for a kind with a scope.
        scope: Option<HandleIndex>,
    },
    /// `Release`.
    Release,
    /// `LetGo`.
    LetGo,
    /// `EndDelivery`.
    EndDelivery,
    /// `MachineEnd`.
    MachineEnd,
    /// `TakeEnd`: the machine took this end off its queue.
    TakeEnd(HandleEnd),
    /// `Flush`: this end, held for a full inbox, was posted.
    Flush(HandleEnd),
    /// `StartRun`.
    StartRun,
    /// No run started, the delivery having ended: no action, `StartRun` not
    /// enabled.
    RunRefused,
    /// `FinishRun`.
    FinishRun,
    /// `HostDropHandle`.
    Drop,
}

/// How a dial ended with no instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DialEnded {
    /// Its host failed it.
    Failed,
    /// Its deadline passed.
    Expired,
    /// The machine left the state that asked for it.
    Cancelled,
}

impl DialEnded {
    /// How, as the form names it.
    pub fn as_str(self) -> &'static str {
        match self {
            DialEnded::Failed => "failed",
            DialEnded::Expired => "expired",
            DialEnded::Cancelled => "cancelled",
        }
    }
}

/// Why a host closed an instance of a link on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostCloseCause {
    /// Its driver saw the peer close, or lost the transport.
    Peer,
    /// By its own decision.
    Host,
}

impl HostCloseCause {
    /// Why, as the form names it.
    pub fn as_str(self) -> &'static str {
        match self {
            HostCloseCause::Peer => "peer",
            HostCloseCause::Host => "host",
        }
    }
}

/// How the machine asked an instance of a link closed (`<sce:link-close>`,
/// docs/adr/0111, D3, as amended 2026-12-14): the `how` of the model's
/// `MachineClose`, and the reason the instance's `closed` carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MachineCloseReason {
    /// Once what it armed is taken.
    Asked,
    /// At once, what it armed returned unsent.
    Discarded,
}

impl MachineCloseReason {
    /// How, as the form names it.
    pub fn as_str(self) -> &'static str {
        match self {
            MachineCloseReason::Asked => "asked",
            MachineCloseReason::Discarded => "discarded",
        }
    }
}

/// What a step of a machine's link table did: the action of
/// `docs/formal/LinkChannel.tla` it is (docs/adr/0111, D1).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LinkOp {
    /// `StartDial`: the machine started the dial.
    StartDial {
        /// The dial's id.
        dial: String,
    },
    /// `CompleteDial`: the host completed the dial, and its instance entered
    /// the table at the handle.
    CompleteDial {
        /// The dial's id.
        dial: String,
        /// The handle.
        handle: HandleIndex,
    },
    /// `EndDial`: the dial ended with no instance.
    EndDial {
        /// The dial's id.
        dial: String,
        /// How.
        ended: DialEnded,
    },
    /// `HostOpen`: the host opened an instance on its own, which entered the
    /// table at the handle.
    HostOpen {
        /// The handle.
        handle: HandleIndex,
    },
    /// `HostAccept`: the host accepted an instance of a link that names its
    /// listeners, which entered the table at the handle.
    HostAccept {
        /// The handle.
        handle: HandleIndex,
        /// The listener it came in on, by the name the link declares.
        listener: String,
    },
    /// `Claim`: a transition took the event that carried the handle.
    Claim {
        /// The handle.
        handle: HandleIndex,
    },
    /// `Unclaim`: no transition took it, and the engine closed the instance.
    Unclaim {
        /// The handle.
        handle: HandleIndex,
    },
    /// `MachineClose`: the machine asked the host to close the instance
    /// (`<sce:link-close>`, D3, as amended 2026-12-14).
    MachineClose {
        /// The handle.
        handle: HandleIndex,
        /// How.
        reason: MachineCloseReason,
    },
    /// `HostClose`: the host closed the instance on its own.
    HostClose {
        /// The handle.
        handle: HandleIndex,
        /// Why.
        cause: HostCloseCause,
    },
}

impl LinkOp {
    /// The step's `op`, as the form names it.
    pub fn name(&self) -> &'static str {
        match self {
            LinkOp::StartDial { .. } => "start-dial",
            LinkOp::CompleteDial { .. } => "complete-dial",
            LinkOp::EndDial { .. } => "end-dial",
            LinkOp::HostOpen { .. } => "host-open",
            LinkOp::HostAccept { .. } => "host-accept",
            LinkOp::Claim { .. } => "claim",
            LinkOp::Unclaim { .. } => "unclaim",
            LinkOp::MachineClose { .. } => "machine-close",
            LinkOp::HostClose { .. } => "host-close",
        }
    }

    /// The dial the step names, for a step of a dial.
    pub fn dial(&self) -> Option<&str> {
        match self {
            LinkOp::StartDial { dial }
            | LinkOp::CompleteDial { dial, .. }
            | LinkOp::EndDial { dial, .. } => Some(dial),
            _ => None,
        }
    }

    /// The handle the step names, for a step of an instance.
    pub fn handle(&self) -> Option<HandleIndex> {
        match self {
            LinkOp::CompleteDial { handle, .. }
            | LinkOp::HostOpen { handle }
            | LinkOp::HostAccept { handle, .. }
            | LinkOp::Claim { handle }
            | LinkOp::Unclaim { handle }
            | LinkOp::MachineClose { handle, .. }
            | LinkOp::HostClose { handle, .. } => Some(*handle),
            LinkOp::StartDial { .. } | LinkOp::EndDial { .. } => None,
        }
    }

    /// The listener the step names, for the host's accept of an instance.
    pub fn listener(&self) -> Option<&str> {
        match self {
            LinkOp::HostAccept { listener, .. } => Some(listener),
            _ => None,
        }
    }
}

/// A step of a door's tables, or of a machine's link table.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DoorStep {
    /// A step of one handle: the kind of its table, as the document names it,
    /// the handle's index and what the step did.
    Handle {
        /// The kind of the handle's table, as the document's
        /// `<sce:host-handle kind>` names it.
        table: String,
        /// The handle's index.
        handle: HandleIndex,
        /// What the step did.
        op: HandleOp,
    },
    /// `RunEnd`: the run ended, and with it every handle the machine held.
    RunEnd,
    /// A step of a machine's link table (docs/adr/0111, D1): the link, as the
    /// alias the document imports it as, and what the step did.
    Link {
        /// The alias of the document's `<sce:import kind="link">`.
        table: String,
        /// What the step did.
        op: LinkOp,
    },
}

impl DoorStep {
    /// The step's `op`, as the form names it.
    pub fn op(&self) -> &'static str {
        match self {
            DoorStep::Handle { op, .. } => match op {
                HandleOp::Take { .. } => "take",
                HandleOp::Release => "release",
                HandleOp::LetGo => "let-go",
                HandleOp::EndDelivery => "end-delivery",
                HandleOp::MachineEnd => "machine-end",
                HandleOp::TakeEnd(_) => "take-end",
                HandleOp::Flush(_) => "flush",
                HandleOp::StartRun => "start-run",
                HandleOp::RunRefused => "run-refused",
                HandleOp::FinishRun => "finish-run",
                HandleOp::Drop => "drop",
            },
            DoorStep::RunEnd => "run-end",
            DoorStep::Link { op, .. } => op.name(),
        }
    }
}

/// A step of a door's tables taken during a run (docs/adr/0111, D3), and where
/// among the run's steps it was taken.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HandleStep {
    /// How many of the run's steps were over when it was taken: from 0, since
    /// a host may take a handle before the interpreter starts.
    pub after: usize,
    /// What it was.
    pub step: DoorStep,
}

/// Where an event that came from the environment came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    /// It came from outside (AppendixD's `Arrive`).
    Arrive,
    /// A delayed send the machine made came due (AppendixD's `Due`).
    Due,
}

impl InputKind {
    /// The kind as the form names it.
    pub fn as_str(self) -> &'static str {
        match self {
            InputKind::Arrive => "arrive",
            InputKind::Due => "due",
        }
    }
}

/// One event the environment put on the external queue during a scenario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub kind: InputKind,
    /// The child session it came to, by the path of invoke ids that started
    /// it from the machine, joined by `/`, as a step of a scenario every lane
    /// replays names one; none for an event that came to the machine
    /// (docs/adr/0261, D5).
    pub invoke: Option<String>,
    /// How many steps of the run were over when it came: from 1, since an
    /// event comes once the interpreter has started.
    pub after: usize,
    /// Its name, as `_event.name` holds it once it is taken.
    pub event: String,
    /// Its data, one value in the saved form, the object of its schema's
    /// fields or the one value its data are, which a lane replaying the
    /// scenario gives the event; none for an event that carries none
    /// (docs/adr/0156, D17 and the amendment of 2026-12-09).
    pub data: Option<Value>,
}

/// The values a scenario's environment gave the machine's data
/// (docs/adr/0115, D15), each `<data>` by its id with its value in the saved
/// form, which a lane replaying the scenario gives it as its deployment and
/// its host do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Given {
    /// The values the deployment supplies (`sce:from="deployment"`,
    /// docs/adr/0109, D12), read once as the session starts.
    pub deployed: Map<String, Value>,
    /// The values the host holds for the machine's inputs
    /// (`sce:direction="in"`, docs/adr/0172, D1), each set from the moment
    /// it says on, in the order of the steps; a turn reads the set held as
    /// it opens (D2).
    pub sampled: Vec<Sampled>,
}

/// The values the host holds for the machine's inputs from a moment of a
/// scenario on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sampled {
    /// How many steps of the run were over when the host began to hold
    /// them: from 0, the start.
    pub after: usize,
    /// Each input by its id, with its value in the saved form, and the
    /// turn's instant by its name `_x.now_ms` where the model chose it
    /// (docs/adr/0172, D6).
    pub inputs: Map<String, Value>,
}

/// One run of one machine by one lane, or by the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunTrace {
    /// The lane that ran it: `rust`, `c11`, `cpp`, ..., or `model` for a
    /// scenario.
    pub lane: String,
    /// Its steps, in the order the run took them.
    pub steps: Vec<Step>,
    /// What each step says of the data, by the step's place: one for each of
    /// `steps`, so a judge of the control alone reads `steps` as it did
    /// before the data were written, and the judge of the data pairs them.
    pub said: Vec<Said>,
    /// The steps of a door's tables of host handles, in the order they were
    /// taken; none in a run of a machine with no door, and in a scenario.
    pub handles: Vec<HandleStep>,
    /// What came from the environment, in the order it came; none in a run a
    /// lane's trace port wrote.
    pub inputs: Vec<Input>,
    /// The values the environment gave the machine's data; none in a run a
    /// lane's trace port wrote, and in a scenario of a machine that reads no
    /// value the deployment supplies and no input.
    pub given: Given,
    /// The place of the step a cycle the run takes again and again starts at:
    /// the steps from there to the end, and the inputs that came after the
    /// step before it, are the cycle, replayed once. `None` for a run that
    /// does not end in one.
    pub cycle: Option<usize>,
}

// ─────────────────────────────── The JSON form ───────────────────────────────

/// The document as it sits in a file. Unknown fields are refused, so a field a
/// writer adds that this reader would drop is an error and not a silent loss of
/// what the writer meant.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TraceDocument {
    version: u64,
    lane: String,
    steps: Vec<StepWire>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    handles: Vec<HandleStepWire>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    inputs: Vec<InputWire>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    deployed: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sampled: Vec<SampledWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cycle: Option<usize>,
}

/// The values the host holds for the inputs from a moment of a scenario on.
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct SampledWire {
    after: usize,
    inputs: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum InputKindWire {
    Arrive,
    Due,
}

/// One input of a scenario. Its `data` is said, `null` where the event
/// carries none.
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct InputWire {
    kind: InputKindWire,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    invoke: Option<String>,
    after: usize,
    event: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    data: Option<Value>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum KindWire {
    Start,
    Eventless,
    Internal,
    External,
    Stop,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct FiredWire {
    source: String,
    index: u32,
}

/// A call of the host a step made: its `arguments` are said, `null` for a
/// call of none.
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct CalledWire {
    name: String,
    arguments: Value,
}

/// One step. Which fields it carries is its kind's; `outcome` is `null` when a
/// stop ended no run in a top-level final state, `data` when the event
/// carries none and `datamodel` when the lane writes no saved form of the
/// variables, each of which is not its absence.
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct StepWire {
    kind: KindWire,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    event: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    data: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fired: Option<Vec<FiredWire>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exited: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    entered: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    configuration: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    outcome: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    datamodel: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    called: Option<Vec<CalledWire>>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum OpWire {
    Take,
    Release,
    LetGo,
    EndDelivery,
    MachineEnd,
    TakeEnd,
    Flush,
    StartRun,
    RunRefused,
    FinishRun,
    Drop,
    RunEnd,
    StartDial,
    CompleteDial,
    EndDial,
    HostOpen,
    HostAccept,
    Claim,
    Unclaim,
    MachineClose,
    HostClose,
}

impl OpWire {
    fn name(self) -> &'static str {
        match self {
            OpWire::Take => "take",
            OpWire::Release => "release",
            OpWire::LetGo => "let-go",
            OpWire::EndDelivery => "end-delivery",
            OpWire::MachineEnd => "machine-end",
            OpWire::TakeEnd => "take-end",
            OpWire::Flush => "flush",
            OpWire::StartRun => "start-run",
            OpWire::RunRefused => "run-refused",
            OpWire::FinishRun => "finish-run",
            OpWire::Drop => "drop",
            OpWire::RunEnd => "run-end",
            OpWire::StartDial => "start-dial",
            OpWire::CompleteDial => "complete-dial",
            OpWire::EndDial => "end-dial",
            OpWire::HostOpen => "host-open",
            OpWire::HostAccept => "host-accept",
            OpWire::Claim => "claim",
            OpWire::Unclaim => "unclaim",
            OpWire::MachineClose => "machine-close",
            OpWire::HostClose => "host-close",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum EndedWire {
    Failed,
    Expired,
    Cancelled,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum CauseWire {
    Peer,
    Host,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum ReasonWire {
    Asked,
    Discarded,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum EndWire {
    Released,
    DeliveryEnded,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum HowWire {
    Explicit,
    Dropped,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct IndexWire {
    slot: u32,
    generation: u64,
}

impl IndexWire {
    fn of(index: HandleIndex) -> Self {
        Self {
            slot: index.slot,
            generation: index.generation,
        }
    }

    fn read(self) -> HandleIndex {
        HandleIndex {
            slot: self.slot,
            generation: self.generation,
        }
    }
}

/// One step of a door's tables or of a link table. Which fields it carries is
/// its op's; `scope` is `null` for a take of a kind with no scope, which is
/// not its absence.
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct HandleStepWire {
    after: usize,
    op: OpWire,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    table: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dial: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    handle: Option<IndexWire>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    scope: Option<Option<IndexWire>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end: Option<EndWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    how: Option<HowWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scoped: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ended: Option<EndedWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cause: Option<CauseWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    listener: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<ReasonWire>,
}

/// A field that is present, even as `null`: `Some` of what it holds.
fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

impl RunTrace {
    /// Read a run from its JSON form.
    ///
    /// Refuses a document that is not JSON, names another version, has a field
    /// this form does not, or a step that does not say every field its kind has
    /// or says one its kind has not; a name that is empty, an event name with an
    /// empty token, a configuration that names a state twice, and a run of no
    /// step, which shows nothing. Of a scenario's inputs it refuses one that
    /// comes before the first step is over or after the last, one out of the
    /// order of the steps, and an event name with an empty token; and a cycle
    /// that starts at no step.
    pub fn from_json(text: &str) -> Result<RunTrace, TraceError> {
        let document: TraceDocument =
            serde_json::from_str(text).map_err(|e| TraceError(format!("not a run trace: {e}")))?;
        Self::from_document(document)
    }

    /// The run a document of the form says, held to every rule
    /// [`RunTrace::from_json`] names.
    fn from_document(document: TraceDocument) -> Result<RunTrace, TraceError> {
        if document.version != TRACE_FORMAT_VERSION {
            return Err(TraceError(format!(
                "version {} is not the version this reader reads ({TRACE_FORMAT_VERSION})",
                document.version
            )));
        }
        if document.lane.is_empty() {
            return Err(TraceError("a run trace names its lane".to_string()));
        }
        if document.steps.is_empty() && document.handles.is_empty() {
            return Err(TraceError(
                "a run trace of no step shows nothing".to_string(),
            ));
        }
        let (steps, said): (Vec<Step>, Vec<Said>) = document
            .steps
            .into_iter()
            .enumerate()
            .map(|(at, step)| step.observed(at))
            .collect::<Result<Vec<(Step, Said)>, TraceError>>()?
            .into_iter()
            .unzip();
        if let Some(at) = said
            .iter()
            .position(|step| step.datamodel.is_some() != said[0].datamodel.is_some())
        {
            return Err(TraceError(format!(
                "steps[{at}] {} the datamodel and steps[0] {}: a run says it at every step or \
                 at none",
                if said[at].datamodel.is_some() {
                    "says"
                } else {
                    "does not say"
                },
                if said[0].datamodel.is_some() {
                    "does"
                } else {
                    "does not"
                },
            )));
        }
        let handles = handles_read(document.handles, steps.len())?;
        let inputs = inputs_read(document.inputs, steps.len())?;
        let given = given_read(document.deployed, document.sampled, steps.len())?;
        if let Some(cycle) = document.cycle.filter(|cycle| *cycle >= steps.len()) {
            return Err(TraceError(format!(
                "`cycle` starts at step {cycle}, and the run has {} steps",
                steps.len()
            )));
        }
        Ok(RunTrace {
            lane: document.lane,
            steps,
            said,
            handles,
            inputs,
            given,
            cycle: document.cycle,
        })
    }

    /// Whether the run says the datamodel, which it does at every step or at
    /// none ([`Said::datamodel`]).
    pub fn says_datamodel(&self) -> bool {
        self.said.iter().any(|said| said.datamodel.is_some())
    }

    /// Write the run in its JSON form, as [`RunTrace::from_json`] reads it.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.document()).expect("a run trace serialises")
    }

    /// The run as a document of the form.
    fn document(&self) -> TraceDocument {
        TraceDocument {
            version: TRACE_FORMAT_VERSION,
            lane: self.lane.clone(),
            steps: self
                .steps
                .iter()
                .enumerate()
                .map(|(at, step)| StepWire::of(step, self.said.get(at)))
                .collect(),
            handles: self.handles.iter().map(HandleStepWire::of).collect(),
            inputs: self
                .inputs
                .iter()
                .map(|input| InputWire {
                    kind: match input.kind {
                        InputKind::Arrive => InputKindWire::Arrive,
                        InputKind::Due => InputKindWire::Due,
                    },
                    invoke: input.invoke.clone(),
                    after: input.after,
                    event: input.event.clone(),
                    data: Some(datum_or_null(input.data.as_ref())),
                })
                .collect(),
            deployed: self.given.deployed.clone(),
            sampled: self
                .given
                .sampled
                .iter()
                .map(|sampled| SampledWire {
                    after: sampled.after,
                    inputs: sampled.inputs.clone(),
                })
                .collect(),
            cycle: self.cycle,
        }
    }
}

/// A run is written inside another record, a judgement of properties that
/// holds the scenario of a violation (docs/adr/0115, D15), in its own form.
impl Serialize for RunTrace {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.document().serialize(serializer)
    }
}

/// A run read from inside another record is held to every rule its own file
/// is ([`RunTrace::from_json`]).
impl<'de> Deserialize<'de> for RunTrace {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let document = TraceDocument::deserialize(deserializer)?;
        RunTrace::from_document(document).map_err(serde::de::Error::custom)
    }
}

/// The inputs of a scenario of `steps` steps, each held to the run: it comes
/// once a step is over and before the run is, in the order of the steps.
fn inputs_read(inputs: Vec<InputWire>, steps: usize) -> Result<Vec<Input>, TraceError> {
    let mut read = Vec::with_capacity(inputs.len());
    let mut last = 0usize;
    for (at, input) in inputs.into_iter().enumerate() {
        let refuse = |reason: String| TraceError(format!("inputs[{at}]: {reason}"));
        if input.after == 0 || input.after > steps {
            return Err(refuse(format!(
                "comes after step {}, and an event comes after one of the run's {steps} \
                 steps is over",
                input.after
            )));
        }
        if input.after < last {
            return Err(refuse(format!(
                "comes after step {}, before the input ahead of it, after step {last}",
                input.after
            )));
        }
        last = input.after;
        if input.event.is_empty() || input.event.split('.').any(str::is_empty) {
            return Err(refuse(format!(
                "`event` {:?} is no event name: its tokens are separated by `.`, none empty",
                input.event
            )));
        }
        if let Some(path) = &input.invoke {
            if path.split('/').any(str::is_empty) {
                return Err(refuse(format!(
                    "`invoke` {path:?} is no path of a child: the ids of the invokes from \
                     the machine to it, joined by `/`, none empty"
                )));
            }
            if input.kind != InputKindWire::Arrive {
                return Err(refuse(format!(
                    "`invoke` names the child {path:?} beside a send that came due, and a \
                     scenario gives no child a moment"
                )));
            }
        }
        let data = match input.data {
            None => {
                return Err(refuse(
                    "`data` is unsaid: an input says its event's data, `null` where it \
                     carries none"
                        .to_string(),
                ))
            }
            Some(data) => datum_read(data).map_err(|what| refuse(format!("`data` {what}")))?,
        };
        read.push(Input {
            kind: match input.kind {
                InputKindWire::Arrive => InputKind::Arrive,
                InputKindWire::Due => InputKind::Due,
            },
            invoke: input.invoke,
            after: input.after,
            event: input.event,
            data,
        });
    }
    Ok(read)
}

/// The values a scenario of `steps` steps says its environment gave the
/// data, each held to the run: no value by an empty name, and each set of
/// the inputs held from a moment of the run on, later than the one before
/// it, and never after the run is over.
fn given_read(
    deployed: Map<String, Value>,
    sampled: Vec<SampledWire>,
    steps: usize,
) -> Result<Given, TraceError> {
    if deployed.keys().any(String::is_empty) {
        return Err(TraceError(
            "`deployed` names a value by an empty name".to_string(),
        ));
    }
    let mut read: Vec<Sampled> = Vec::with_capacity(sampled.len());
    for (at, wire) in sampled.into_iter().enumerate() {
        let refuse = |reason: String| TraceError(format!("sampled[{at}]: {reason}"));
        if wire.after > steps {
            return Err(refuse(format!(
                "is held from step {}, and the run has {steps} steps",
                wire.after
            )));
        }
        if let Some(before) = read.last().filter(|before| before.after >= wire.after) {
            return Err(refuse(format!(
                "is held from step {}, not after the set ahead of it, held from step {}",
                wire.after, before.after
            )));
        }
        if wire.inputs.keys().any(String::is_empty) {
            return Err(refuse("names an input by an empty name".to_string()));
        }
        read.push(Sampled {
            after: wire.after,
            inputs: wire.inputs,
        });
    }
    Ok(Given {
        deployed,
        sampled: read,
    })
}

/// The steps of a door's tables of a run of `steps` steps, each held to the
/// run: taken once as many steps were over as its `after` says, never more
/// than the run took, in the order of the steps; each saying every field its
/// op has and no other, and naming the kind of its table as the document names
/// a kind, a letter, then letters, digits or `_`.
fn handles_read(handles: Vec<HandleStepWire>, steps: usize) -> Result<Vec<HandleStep>, TraceError> {
    let mut read = Vec::with_capacity(handles.len());
    let mut last = 0usize;
    for (at, wire) in handles.into_iter().enumerate() {
        let op = wire.op.name();
        let refuse = |reason: String| TraceError(format!("handles[{at}] ({op}): {reason}"));
        if wire.after > steps {
            return Err(refuse(format!(
                "comes after step {}, and the run has {steps} steps",
                wire.after
            )));
        }
        if wire.after < last {
            return Err(refuse(format!(
                "comes after step {}, before the step of the door ahead of it, after step {last}",
                wire.after
            )));
        }
        last = wire.after;
        let says = handle_fields_of(op).expect("every op of the wire is an op of the form");
        let carried = wire.carried();
        if let Some(missing) = says.iter().find(|field| !carried.contains(*field)) {
            return Err(refuse(format!(
                "`{missing}` is unsaid, and a trace that leaves it unsaid may be accepted \
                 though the run was wrong"
            )));
        }
        if let Some(extra) = carried.iter().find(|field| !says.contains(*field)) {
            return Err(refuse(format!("`{extra}` is no field of this op")));
        }
        // What an end a step posted or took says; read only of a step whose op
        // says one, which the fields above hold it to.
        let end = HandleEnd {
            event: match wire.end {
                Some(EndWire::DeliveryEnded) => EndEvent::DeliveryEnded,
                _ => EndEvent::Released,
            },
            how: match wire.how {
                Some(HowWire::Dropped) => EndHow::Dropped,
                _ => EndHow::Explicit,
            },
            scoped: wire.scoped.unwrap_or_default(),
        };
        if let Some(link) = wire.link_op() {
            let table = wire.table.unwrap_or_default();
            if !is_kind_name(&table) {
                return Err(refuse(format!(
                    "`table` {table:?} is no link's alias: a letter, then letters, digits or `_`"
                )));
            }
            if link.dial().is_some_and(str::is_empty) {
                return Err(refuse(
                    "`dial` is empty, and it is the id of the dial's <invoke>".to_string(),
                ));
            }
            if let Some(listener) = link.listener().filter(|name| !is_kind_name(name)) {
                return Err(refuse(format!(
                    "`listener` {listener:?} is no listener's name: a letter, then letters, \
                     digits or `_`"
                )));
            }
            read.push(HandleStep {
                after: wire.after,
                step: DoorStep::Link { table, op: link },
            });
            continue;
        }
        let of_one = match wire.op {
            OpWire::RunEnd => None,
            OpWire::Take => Some(HandleOp::Take {
                scope: wire.scope.flatten().map(IndexWire::read),
            }),
            OpWire::Release => Some(HandleOp::Release),
            OpWire::LetGo => Some(HandleOp::LetGo),
            OpWire::EndDelivery => Some(HandleOp::EndDelivery),
            OpWire::MachineEnd => Some(HandleOp::MachineEnd),
            OpWire::TakeEnd => Some(HandleOp::TakeEnd(end)),
            OpWire::Flush => Some(HandleOp::Flush(end)),
            OpWire::StartRun => Some(HandleOp::StartRun),
            OpWire::RunRefused => Some(HandleOp::RunRefused),
            OpWire::FinishRun => Some(HandleOp::FinishRun),
            OpWire::Drop => Some(HandleOp::Drop),
            // Read above, as a step of a link table.
            OpWire::StartDial
            | OpWire::CompleteDial
            | OpWire::EndDial
            | OpWire::HostOpen
            | OpWire::HostAccept
            | OpWire::Claim
            | OpWire::Unclaim
            | OpWire::MachineClose
            | OpWire::HostClose => None,
        };
        // The fields held above give a step of one handle its table and its
        // handle, and the run's end neither.
        let step = match (of_one, wire.table, wire.handle) {
            (Some(what), Some(table), Some(handle)) => {
                if !is_kind_name(&table) {
                    return Err(refuse(format!(
                        "`table` {table:?} is no kind's name: a letter, then letters, digits \
                         or `_`"
                    )));
                }
                DoorStep::Handle {
                    table,
                    handle: handle.read(),
                    op: what,
                }
            }
            _ => DoorStep::RunEnd,
        };
        read.push(HandleStep {
            after: wire.after,
            step,
        });
    }
    Ok(read)
}

/// Whether `name` is a kind's name as a document declares one: a letter, then
/// letters, digits or `_`.
fn is_kind_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl HandleStepWire {
    /// `step` as the form writes it.
    fn of(step: &HandleStep) -> HandleStepWire {
        let bare = |op: OpWire| HandleStepWire {
            after: step.after,
            op,
            table: None,
            dial: None,
            handle: None,
            scope: None,
            end: None,
            how: None,
            scoped: None,
            ended: None,
            cause: None,
            listener: None,
            reason: None,
        };
        let (table, handle, op) = match &step.step {
            DoorStep::Handle { table, handle, op } => (table, handle, op),
            DoorStep::RunEnd => return bare(OpWire::RunEnd),
            DoorStep::Link { table, op } => {
                let link = |wire: OpWire| HandleStepWire {
                    table: Some(table.clone()),
                    dial: op.dial().map(str::to_string),
                    handle: op.handle().map(IndexWire::of),
                    ..bare(wire)
                };
                return match op {
                    LinkOp::StartDial { .. } => link(OpWire::StartDial),
                    LinkOp::CompleteDial { .. } => link(OpWire::CompleteDial),
                    LinkOp::EndDial { ended, .. } => HandleStepWire {
                        ended: Some(match ended {
                            DialEnded::Failed => EndedWire::Failed,
                            DialEnded::Expired => EndedWire::Expired,
                            DialEnded::Cancelled => EndedWire::Cancelled,
                        }),
                        ..link(OpWire::EndDial)
                    },
                    LinkOp::HostOpen { .. } => link(OpWire::HostOpen),
                    LinkOp::HostAccept { listener, .. } => HandleStepWire {
                        listener: Some(listener.clone()),
                        ..link(OpWire::HostAccept)
                    },
                    LinkOp::Claim { .. } => link(OpWire::Claim),
                    LinkOp::Unclaim { .. } => link(OpWire::Unclaim),
                    LinkOp::MachineClose { reason, .. } => HandleStepWire {
                        reason: Some(match reason {
                            MachineCloseReason::Asked => ReasonWire::Asked,
                            MachineCloseReason::Discarded => ReasonWire::Discarded,
                        }),
                        ..link(OpWire::MachineClose)
                    },
                    LinkOp::HostClose { cause, .. } => HandleStepWire {
                        cause: Some(match cause {
                            HostCloseCause::Peer => CauseWire::Peer,
                            HostCloseCause::Host => CauseWire::Host,
                        }),
                        ..link(OpWire::HostClose)
                    },
                };
            }
        };
        let with = |op: OpWire| HandleStepWire {
            table: Some(table.clone()),
            handle: Some(IndexWire::of(*handle)),
            ..bare(op)
        };
        let ended = |op: OpWire, end: &HandleEnd| HandleStepWire {
            end: Some(match end.event {
                EndEvent::Released => EndWire::Released,
                EndEvent::DeliveryEnded => EndWire::DeliveryEnded,
            }),
            how: Some(match end.how {
                EndHow::Explicit => HowWire::Explicit,
                EndHow::Dropped => HowWire::Dropped,
            }),
            scoped: Some(end.scoped),
            ..with(op)
        };
        match op {
            HandleOp::Take { scope } => HandleStepWire {
                scope: Some(scope.map(IndexWire::of)),
                ..with(OpWire::Take)
            },
            HandleOp::Release => with(OpWire::Release),
            HandleOp::LetGo => with(OpWire::LetGo),
            HandleOp::EndDelivery => with(OpWire::EndDelivery),
            HandleOp::MachineEnd => with(OpWire::MachineEnd),
            HandleOp::TakeEnd(end) => ended(OpWire::TakeEnd, end),
            HandleOp::Flush(end) => ended(OpWire::Flush, end),
            HandleOp::StartRun => with(OpWire::StartRun),
            HandleOp::RunRefused => with(OpWire::RunRefused),
            HandleOp::FinishRun => with(OpWire::FinishRun),
            HandleOp::Drop => with(OpWire::Drop),
        }
    }

    /// The fields beside `after` and `op` this step carries, in the order the
    /// form lists them.
    fn carried(&self) -> Vec<&'static str> {
        let mut carried = Vec::new();
        if self.table.is_some() {
            carried.push("table");
        }
        if self.dial.is_some() {
            carried.push("dial");
        }
        if self.handle.is_some() {
            carried.push("handle");
        }
        if self.scope.is_some() {
            carried.push("scope");
        }
        if self.end.is_some() {
            carried.push("end");
        }
        if self.how.is_some() {
            carried.push("how");
        }
        if self.scoped.is_some() {
            carried.push("scoped");
        }
        if self.ended.is_some() {
            carried.push("ended");
        }
        if self.cause.is_some() {
            carried.push("cause");
        }
        if self.listener.is_some() {
            carried.push("listener");
        }
        if self.reason.is_some() {
            carried.push("reason");
        }
        carried
    }

    /// The step of a link table this is, for an op of one, read from the
    /// fields [`handle_fields_of`] has held it to.
    fn link_op(&self) -> Option<LinkOp> {
        let dial = || self.dial.clone();
        let handle = || self.handle.map(IndexWire::read);
        Some(match self.op {
            OpWire::StartDial => LinkOp::StartDial { dial: dial()? },
            OpWire::CompleteDial => LinkOp::CompleteDial {
                dial: dial()?,
                handle: handle()?,
            },
            OpWire::EndDial => LinkOp::EndDial {
                dial: dial()?,
                ended: match self.ended? {
                    EndedWire::Failed => DialEnded::Failed,
                    EndedWire::Expired => DialEnded::Expired,
                    EndedWire::Cancelled => DialEnded::Cancelled,
                },
            },
            OpWire::HostOpen => LinkOp::HostOpen { handle: handle()? },
            OpWire::HostAccept => LinkOp::HostAccept {
                handle: handle()?,
                listener: self.listener.clone()?,
            },
            OpWire::Claim => LinkOp::Claim { handle: handle()? },
            OpWire::Unclaim => LinkOp::Unclaim { handle: handle()? },
            OpWire::MachineClose => LinkOp::MachineClose {
                handle: handle()?,
                reason: match self.reason? {
                    ReasonWire::Asked => MachineCloseReason::Asked,
                    ReasonWire::Discarded => MachineCloseReason::Discarded,
                },
            },
            OpWire::HostClose => LinkOp::HostClose {
                handle: handle()?,
                cause: match self.cause? {
                    CauseWire::Peer => HostCloseCause::Peer,
                    CauseWire::Host => HostCloseCause::Host,
                },
            },
            _ => return None,
        })
    }
}

/// An object of values said by name, or `null`, read as the object it is or
/// none; or what else it is.
fn object_read(value: Value) -> Result<Option<Map<String, Value>>, String> {
    match value {
        Value::Null => Ok(None),
        Value::Object(fields) => match fields.keys().find(|name| name.is_empty()) {
            Some(_) => Err("names a value by an empty name".to_string()),
            None => Ok(Some(fields)),
        },
        other => Err(format!("is {other}, which is neither an object nor null")),
    }
}

/// An event's data, one value or `null`, read as the value it is or none:
/// the object of its schema's fields, each by a name, or any other value
/// (docs/adr/0156, the amendment of 2026-12-09); or what is wrong with it.
fn datum_read(value: Value) -> Result<Option<Value>, String> {
    match value {
        Value::Null => Ok(None),
        Value::Object(fields) => {
            object_read(Value::Object(fields)).map(|read| read.map(Value::Object))
        }
        other => Ok(Some(other)),
    }
}

/// An event's data as the form writes it: the value, or `null` for none.
fn datum_or_null(data: Option<&Value>) -> Value {
    data.cloned().unwrap_or(Value::Null)
}

/// An object of values said by name as the form writes it: the object, or
/// `null` for none.
fn object_or_null(fields: Option<&Map<String, Value>>) -> Value {
    fields.map_or(Value::Null, |fields| Value::Object(fields.clone()))
}

impl StepWire {
    /// `step` as the form writes it, with what `said` says of its data; a
    /// step with nothing said of its data says no datamodel, no event data
    /// and no call.
    fn of(step: &Step, said: Option<&Said>) -> StepWire {
        let nothing = Said::default();
        let said = said.unwrap_or(&nothing);
        let empty = || StepWire {
            kind: KindWire::Start,
            event: None,
            data: None,
            fired: None,
            exited: None,
            entered: None,
            configuration: None,
            outcome: None,
            datamodel: Some(object_or_null(said.datamodel.as_ref())),
            called: Some(
                said.called
                    .iter()
                    .map(|call| CalledWire {
                        name: call.name.clone(),
                        arguments: object_or_null(call.arguments.as_ref()),
                    })
                    .collect(),
            ),
        };
        let microstep = |kind: KindWire, event: Option<&String>, took: &Microstep| StepWire {
            kind,
            event: event.cloned(),
            data: event.map(|_| datum_or_null(said.data.as_ref())),
            fired: Some(
                took.fired
                    .iter()
                    .map(|fired| FiredWire {
                        source: fired.source.clone(),
                        index: fired.index,
                    })
                    .collect(),
            ),
            exited: Some(took.exited.clone()),
            entered: Some(took.entered.clone()),
            configuration: Some(took.configuration.clone()),
            ..empty()
        };
        match step {
            Step::Start {
                entered,
                configuration,
            } => StepWire {
                entered: Some(entered.clone()),
                configuration: Some(configuration.clone()),
                ..empty()
            },
            Step::Eventless(took) => microstep(KindWire::Eventless, None, took),
            Step::Internal {
                event,
                microstep: took,
            } => microstep(KindWire::Internal, Some(event), took),
            Step::External {
                event,
                microstep: took,
            } => microstep(KindWire::External, Some(event), took),
            Step::Stop { exited, outcome } => StepWire {
                kind: KindWire::Stop,
                exited: Some(exited.clone()),
                outcome: Some(outcome.clone()),
                ..empty()
            },
        }
    }

    fn kind_name(&self) -> &'static str {
        match self.kind {
            KindWire::Start => "start",
            KindWire::Eventless => "eventless",
            KindWire::Internal => "internal",
            KindWire::External => "external",
            KindWire::Stop => "stop",
        }
    }

    /// The fields this step carries, in the order the form lists them.
    fn carried(&self) -> Vec<&'static str> {
        let mut carried = Vec::new();
        if self.event.is_some() {
            carried.push("event");
        }
        if self.data.is_some() {
            carried.push("data");
        }
        if self.fired.is_some() {
            carried.push("fired");
        }
        if self.exited.is_some() {
            carried.push("exited");
        }
        if self.entered.is_some() {
            carried.push("entered");
        }
        if self.configuration.is_some() {
            carried.push("configuration");
        }
        if self.outcome.is_some() {
            carried.push("outcome");
        }
        if self.datamodel.is_some() {
            carried.push("datamodel");
        }
        if self.called.is_some() {
            carried.push("called");
        }
        carried
    }

    fn observed(self, at: usize) -> Result<(Step, Said), TraceError> {
        let kind = self.kind_name();
        let refuse = |reason: String| TraceError(format!("steps[{at}] ({kind}): {reason}"));
        let says = fields_of(kind).expect("every kind of the wire is a kind of the form");
        let carried = self.carried();
        if let Some(missing) = says.iter().find(|field| !carried.contains(*field)) {
            return Err(refuse(format!(
                "`{missing}` is unsaid, and a trace that leaves it unsaid may be accepted \
                 though the run was wrong"
            )));
        }
        if let Some(extra) = carried.iter().find(|field| !says.contains(*field)) {
            return Err(refuse(format!("`{extra}` is no field of this kind")));
        }
        let names = |field: &str, listed: Option<Vec<String>>| -> Result<Vec<String>, TraceError> {
            let listed = listed.unwrap_or_default();
            if listed.iter().any(String::is_empty) {
                return Err(refuse(format!("`{field}` names a state by an empty id")));
            }
            Ok(listed)
        };
        let configuration = |listed: Option<Vec<String>>| -> Result<Vec<String>, TraceError> {
            let listed = names("configuration", listed)?;
            let mut sorted = listed.clone();
            sorted.sort();
            if let Some(twice) = sorted.windows(2).find(|pair| pair[0] == pair[1]) {
                return Err(refuse(format!(
                    "`configuration` is a set and names `{}` twice",
                    twice[0]
                )));
            }
            Ok(listed)
        };
        let event = |name: Option<String>| -> Result<String, TraceError> {
            let name = name.unwrap_or_default();
            if name.is_empty() || name.split('.').any(str::is_empty) {
                return Err(refuse(format!(
                    "`event` {name:?} is no event name: its tokens are separated by `.`, none empty"
                )));
            }
            Ok(name)
        };
        let fired = |fired: Option<Vec<FiredWire>>| -> Result<Vec<Fired>, TraceError> {
            let fired = fired.unwrap_or_default();
            if fired.iter().any(|row| row.source.is_empty()) {
                return Err(refuse(
                    "`fired` names a transition of a state with an empty id".to_string(),
                ));
            }
            Ok(fired
                .into_iter()
                .map(|row| Fired {
                    source: row.source,
                    index: row.index,
                })
                .collect())
        };
        let object =
            |field: &str, value: Option<Value>| -> Result<Option<Map<String, Value>>, TraceError> {
                value
                    .map_or(Ok(None), object_read)
                    .map_err(|what| refuse(format!("`{field}` {what}")))
            };
        let called = self
            .called
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(place, call)| {
                if call.name.is_empty() {
                    return Err(refuse(format!("`called[{place}]` names no operation")));
                }
                let arguments = object_read(call.arguments)
                    .map_err(|what| refuse(format!("`called[{place}].arguments` {what}")))?;
                Ok(Called {
                    name: call.name,
                    arguments,
                })
            })
            .collect::<Result<Vec<Called>, TraceError>>()?;
        let said = Said {
            datamodel: object("datamodel", self.datamodel)?,
            data: self
                .data
                .map_or(Ok(None), datum_read)
                .map_err(|what| refuse(format!("`data` {what}")))?,
            called,
        };
        let step = match self.kind {
            KindWire::Start => Step::Start {
                entered: names("entered", self.entered)?,
                configuration: configuration(self.configuration)?,
            },
            KindWire::Eventless | KindWire::Internal | KindWire::External => {
                let took = Microstep {
                    fired: fired(self.fired)?,
                    exited: names("exited", self.exited)?,
                    entered: names("entered", self.entered)?,
                    configuration: configuration(self.configuration)?,
                };
                match self.kind {
                    KindWire::Internal => Step::Internal {
                        event: event(self.event)?,
                        microstep: took,
                    },
                    KindWire::External => Step::External {
                        event: event(self.event)?,
                        microstep: took,
                    },
                    _ => Step::Eventless(took),
                }
            }
            KindWire::Stop => {
                let outcome = self.outcome.flatten();
                if outcome.as_deref() == Some("") {
                    return Err(refuse("`outcome` names a state by an empty id".to_string()));
                }
                Step::Stop {
                    exited: names("exited", self.exited)?,
                    outcome,
                }
            }
        };
        Ok((step, said))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn trace(steps: &str) -> String {
        format!(r#"{{"version": 3, "lane": "rust", "steps": [{steps}]}}"#)
    }

    fn refused(text: &str) -> String {
        RunTrace::from_json(text)
            .expect_err("the reader refuses this run")
            .to_string()
    }

    /// What a step of a run that writes no saved form says of the data.
    const NO_DATA: &str = r#""datamodel": null, "called": []"#;

    const START: &str = r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": null, "called": []}"#;

    fn object(text: &str) -> Map<String, Value> {
        match serde_json::from_str(text).expect("JSON") {
            Value::Object(fields) => fields,
            other => panic!("{other} is no object"),
        }
    }

    #[test]
    fn each_kind_reads_with_what_it_says() {
        let read = RunTrace::from_json(&trace(&format!(
            "{START}, \
             {{\"kind\": \"eventless\", \"fired\": [{{\"source\": \"s0\", \"index\": 1}}], \
               \"exited\": [\"s0\"], \"entered\": [\"s1\"], \"configuration\": [\"s1\"], {NO_DATA}}}, \
             {{\"kind\": \"internal\", \"event\": \"a.b\", \"data\": null, \"fired\": [], \"exited\": [], \
               \"entered\": [], \"configuration\": [\"s1\"], {NO_DATA}}}, \
             {{\"kind\": \"external\", \"event\": \"go\", \"data\": null, \"fired\": [], \"exited\": [], \
               \"entered\": [], \"configuration\": [\"s1\"], {NO_DATA}}}, \
             {{\"kind\": \"stop\", \"exited\": [\"s1\"], \"outcome\": null, {NO_DATA}}}"
        )))
        .expect("every kind reads");
        let kinds: Vec<&str> = read.steps.iter().map(Step::kind).collect();
        assert_eq!(kinds, KINDS);
        assert_eq!(
            read.steps[1],
            Step::Eventless(Microstep {
                fired: vec![Fired {
                    source: "s0".to_string(),
                    index: 1
                }],
                exited: vec!["s0".to_string()],
                entered: vec!["s1".to_string()],
                configuration: vec!["s1".to_string()],
            })
        );
        assert_eq!(
            read.steps[4],
            Step::Stop {
                exited: vec!["s1".to_string()],
                outcome: None
            }
        );
        assert_eq!(read.said, vec![Said::default(); 5]);
        assert!(!read.says_datamodel());
        let again = RunTrace::from_json(&read.to_json()).expect("what is written reads");
        assert_eq!(again, read, "a written run reads back the same");
    }

    /// Turns red if a step's datamodel, its event's data or its calls are
    /// dropped on the way through the form, or read as another value.
    #[test]
    fn a_step_says_the_data_the_model_holds() {
        let read = RunTrace::from_json(&trace(
            r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"],
                "datamodel": {"count": 0, "big": "4294967296", "name": "a"},
                "called": [{"name": "show", "arguments": {"count": 0}}, {"name": "open", "arguments": null}]},
               {"kind": "external", "event": "go", "data": {"by": 2},
                "fired": [], "exited": [], "entered": [], "configuration": ["s0"],
                "datamodel": {"count": 2, "big": "4294967296", "name": "a"}, "called": []}"#,
        ))
        .expect("a run with its data reads");
        assert!(read.says_datamodel());
        assert_eq!(
            read.said[0],
            Said {
                datamodel: Some(object(r#"{"count": 0, "big": "4294967296", "name": "a"}"#)),
                data: None,
                called: vec![
                    Called {
                        name: "show".to_string(),
                        arguments: Some(object(r#"{"count": 0}"#)),
                    },
                    Called {
                        name: "open".to_string(),
                        arguments: None,
                    },
                ],
            }
        );
        assert_eq!(read.said[1].data, Some(json!({"by": 2})));
        assert_eq!(
            RunTrace::from_json(&read.to_json()).expect("what is written reads"),
            read
        );
    }

    /// docs/adr/0156, the amendment of 2026-12-09: an event's data is one
    /// value, said at a step and at an input as it is. Turns red if a value
    /// that is no object is refused, or changed on the way through the form.
    #[test]
    fn an_events_data_is_one_value() {
        for data in [
            json!(7),
            json!(true),
            json!("A1"),
            json!([1, 2]),
            json!("4294967296"),
        ] {
            let read = RunTrace::from_json(&format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}, {{"kind": "external", "event": "go", "data": {data}, "fired": [], "exited": [], "entered": [], "configuration": ["s0"], {NO_DATA}}}], "inputs": [{{"kind": "arrive", "after": 1, "event": "go", "data": {data}}}]}}"#
            ))
            .unwrap_or_else(|e| panic!("data {data} reads: {e}"));
            assert_eq!(read.said[1].data, Some(data.clone()));
            assert_eq!(read.inputs[0].data, Some(data.clone()));
            assert_eq!(
                RunTrace::from_json(&read.to_json()).expect("what is written reads"),
                read
            );
        }
    }

    /// Turns red if a run that says the datamodel at some steps and not at
    /// others, a value of the datamodel that is no object, or event data
    /// that name a value by an empty name, is read.
    #[test]
    fn the_data_are_said_at_every_step_or_at_none() {
        assert!(refused(&trace(&format!(
            r#"{START}, {{"kind": "stop", "exited": ["s0"], "outcome": null, "datamodel": {{"n": 1}}, "called": []}}"#
        )))
        .contains("steps[1] says the datamodel and steps[0] does not"));
        assert!(refused(&trace(
            r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": 3, "called": []}"#
        ))
        .contains("`datamodel` is 3, which is neither an object nor null"));
        assert!(refused(&trace(&format!(
            r#"{START}, {{"kind": "internal", "event": "e", "data": {{"": 1}}, "fired": [], "exited": [], "entered": [], "configuration": [], {NO_DATA}}}"#
        )))
        .contains("`data` names a value by an empty name"));
        assert!(refused(&trace(
            r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": null, "called": [{"name": "", "arguments": null}]}"#
        ))
        .contains("`called[0]` names no operation"));
        assert!(refused(&trace(
            r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": null, "called": [{"name": "show"}]}"#
        ))
        .contains("not a run trace"));
    }

    #[test]
    fn a_step_says_every_field_its_kind_has_and_no_other() {
        assert!(refused(&trace(&format!(
            r#"{{"kind": "start", "entered": ["s0"], {NO_DATA}}}"#
        )))
        .contains("steps[0] (start): `configuration` is unsaid"));
        assert!(refused(&trace(&format!(
            r#"{START}, {{"kind": "stop", "exited": ["s0"], {NO_DATA}}}"#
        )))
        .contains("steps[1] (stop): `outcome` is unsaid"));
        assert!(refused(&trace(&format!(
            r#"{START}, {{"kind": "internal", "data": null, "fired": [], "exited": [], "entered": [], "configuration": [], {NO_DATA}}}"#
        )))
        .contains("steps[1] (internal): `event` is unsaid"));
        assert!(refused(&trace(&format!(
            r#"{START}, {{"kind": "internal", "event": "e", "fired": [], "exited": [], "entered": [], "configuration": [], {NO_DATA}}}"#
        )))
        .contains("steps[1] (internal): `data` is unsaid"));
        assert!(refused(&trace(
            r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "called": []}"#
        ))
        .contains("steps[0] (start): `datamodel` is unsaid"));
        assert!(refused(&trace(
            r#"{"kind": "start", "entered": ["s0"], "configuration": ["s0"], "datamodel": null}"#
        ))
        .contains("steps[0] (start): `called` is unsaid"));
        assert!(refused(&trace(&format!(
            r#"{{"kind": "start", "event": "e", "entered": ["s0"], "configuration": ["s0"], {NO_DATA}}}"#
        )))
        .contains("steps[0] (start): `event` is no field of this kind"));
        assert!(refused(&trace(&format!(
            r#"{START}, {{"kind": "eventless", "event": "e", "fired": [], "exited": [], "entered": [], "configuration": [], {NO_DATA}}}"#
        )))
        .contains("steps[1] (eventless): `event` is no field of this kind"));
        assert!(refused(&trace(&format!(
            r#"{START}, {{"kind": "eventless", "data": null, "fired": [], "exited": [], "entered": [], "configuration": [], {NO_DATA}}}"#
        )))
        .contains("steps[1] (eventless): `data` is no field of this kind"));
    }

    /// Turns red if a scenario's inputs, their data, the child one came to or
    /// its cycle are dropped on the way through the form, or one that cannot be the run's is read.
    #[test]
    fn a_scenario_says_its_inputs_and_its_cycle() {
        let microstep = format!(
            r#""data": null, "fired": [], "exited": [], "entered": [], "configuration": ["s0"], {NO_DATA}"#
        );
        let scenario = |inputs: &str, cycle: &str| {
            format!(
                r#"{{"version": 3, "lane": "model", "steps": [{START}, {{"kind": "external", "event": "go", {microstep}}}], "inputs": [{inputs}]{cycle}}}"#
            )
        };
        let read = RunTrace::from_json(&scenario(
            r#"{"kind": "arrive", "after": 1, "event": "go", "data": {"by": 1}}, {"kind": "arrive", "invoke": "peer/inner", "after": 1, "event": "told", "data": null}, {"kind": "due", "after": 1, "event": "late.one", "data": null}"#,
            r#", "cycle": 1"#,
        ))
        .expect("a scenario reads");
        assert_eq!(
            read.inputs,
            vec![
                Input {
                    kind: InputKind::Arrive,
                    invoke: None,
                    after: 1,
                    event: "go".to_string(),
                    data: Some(json!({"by": 1})),
                },
                Input {
                    kind: InputKind::Arrive,
                    invoke: Some("peer/inner".to_string()),
                    after: 1,
                    event: "told".to_string(),
                    data: None,
                },
                Input {
                    kind: InputKind::Due,
                    invoke: None,
                    after: 1,
                    event: "late.one".to_string(),
                    data: None,
                },
            ]
        );
        assert_eq!(read.cycle, Some(1));
        assert_eq!(
            RunTrace::from_json(&read.to_json()).expect("what is written reads"),
            read
        );
        for (inputs, cycle, refusal) in [
            (
                r#"{"kind": "arrive", "after": 0, "event": "go", "data": null}"#,
                "",
                "inputs[0]: comes after step 0",
            ),
            (
                r#"{"kind": "arrive", "after": 3, "event": "go", "data": null}"#,
                "",
                "inputs[0]: comes after step 3",
            ),
            (
                r#"{"kind": "arrive", "after": 2, "event": "go", "data": null}, {"kind": "arrive", "after": 1, "event": "go", "data": null}"#,
                "",
                "inputs[1]: comes after step 1, before the input ahead of it",
            ),
            (
                r#"{"kind": "due", "after": 1, "event": "a..b", "data": null}"#,
                "",
                "is no event name",
            ),
            (
                r#"{"kind": "arrive", "invoke": "peer/", "after": 1, "event": "go", "data": null}"#,
                "",
                "inputs[0]: `invoke` \"peer/\" is no path of a child",
            ),
            (
                r#"{"kind": "arrive", "invoke": null, "after": 1, "event": "go", "data": null}"#,
                "",
                "invalid type: null",
            ),
            (
                r#"{"kind": "due", "invoke": "peer", "after": 1, "event": "go", "data": null}"#,
                "",
                "a scenario gives no child a moment",
            ),
            (
                r#"{"kind": "arrive", "after": 1, "event": "go"}"#,
                "",
                "inputs[0]: `data` is unsaid",
            ),
            (
                r#"{"kind": "arrive", "after": 1, "event": "go", "data": {"": "x"}}"#,
                "",
                "inputs[0]: `data` names a value by an empty name",
            ),
            (
                r#"{"kind": "arrive", "after": 1, "event": "go", "data": null}"#,
                r#", "cycle": 2"#,
                "`cycle` starts at step 2, and the run has 2 steps",
            ),
        ] {
            let found = refused(&scenario(inputs, cycle));
            assert!(found.contains(refusal), "{found}");
        }
        let lane_run = RunTrace::from_json(&trace(START)).expect("a lane's run reads");
        assert!(lane_run.inputs.is_empty() && lane_run.cycle.is_none());
        assert!(
            !lane_run.to_json().contains("inputs") && !lane_run.to_json().contains("cycle"),
            "a run with no input and no cycle is written as a lane's run is"
        );
    }

    #[test]
    fn the_reader_refuses_what_is_not_the_form() {
        assert!(refused("not json").contains("not a run trace"));
        assert!(refused(&format!(
            r#"{{"version": 1, "lane": "rust", "steps": [{START}]}}"#
        ))
        .contains(&format!(
            "is not the version this reader reads ({TRACE_FORMAT_VERSION})"
        )));
        assert!(refused(&trace("")).contains("of no step shows nothing"));
        assert!(refused(r#"{"version": 3, "lane": "", "steps": []}"#).contains("names its lane"));
        assert!(refused(&format!(
            r#"{{"version": 3, "lane": "rust", "steps": [{START}], "note": 1}}"#
        ))
        .contains("not a run trace"));
        assert!(refused(&trace(r#"{"kind": "pause"}"#)).contains("not a run trace"));
        assert!(refused(&trace(&format!(
            r#"{{"kind": "start", "entered": ["s0"], "configuration": ["s0", "s0"], {NO_DATA}}}"#
        )))
        .contains("names `s0` twice"));
        assert!(refused(&trace(&format!(
            r#"{{"kind": "start", "entered": [""], "configuration": [], {NO_DATA}}}"#
        )))
        .contains("an empty id"));
        assert!(refused(&trace(&format!(
            r#"{START}, {{"kind": "internal", "event": "a..b", "data": null, "fired": [], "exited": [], "entered": [], "configuration": [], {NO_DATA}}}"#
        )))
        .contains("is no event name"));
        assert!(refused(&trace(&format!(
            r#"{START}, {{"kind": "eventless", "fired": [{{"source": "s0", "index": -1}}], "exited": [], "entered": [], "configuration": [], {NO_DATA}}}"#
        )))
        .contains("not a run trace"));
    }

    /// The steps of a door with the run they were taken in: each op with the
    /// fields it says.
    fn door_run(steps: &str, handles: &str) -> String {
        format!(r#"{{"version": 3, "lane": "rust", "steps": [{steps}], "handles": [{handles}]}}"#)
    }

    const PEER: &str = r#""table": "peer", "handle": {"slot": 0, "generation": 0}"#;
    const SUB: &str = r#""table": "subscriber", "handle": {"slot": 1, "generation": 4294967296}"#;

    /// docs/adr/0111, D3: a run says the steps of its door beside its own,
    /// each read as the action of HostHandle.tla it names, with the handle's
    /// index past 32 bits among them, and written back as it was read; a run
    /// of a door alone, which says no step of the machine, is a run. Turns red
    /// if a step of the door is dropped, read as another, or placed among the
    /// run's steps elsewhere than where it was taken.
    #[test]
    fn a_run_says_the_steps_of_its_door() {
        let handles = format!(
            r#"{{"after": 0, "op": "take", {PEER}, "scope": null}},
               {{"after": 0, "op": "take", {SUB}, "scope": {{"slot": 0, "generation": 0}}}},
               {{"after": 1, "op": "start-run", {SUB}}},
               {{"after": 1, "op": "finish-run", {SUB}}},
               {{"after": 1, "op": "end-delivery", {SUB}}},
               {{"after": 1, "op": "take-end", {SUB}, "end": "delivery-ended", "how": "explicit", "scoped": 0}},
               {{"after": 1, "op": "run-refused", {SUB}}},
               {{"after": 1, "op": "machine-end", {SUB}}},
               {{"after": 1, "op": "let-go", {SUB}}},
               {{"after": 1, "op": "drop", {PEER}}},
               {{"after": 1, "op": "flush", {PEER}, "end": "released", "how": "dropped", "scoped": 2}},
               {{"after": 1, "op": "release", {PEER}}},
               {{"after": 1, "op": "run-end"}}"#
        );
        let read =
            RunTrace::from_json(&door_run(START, &handles)).expect("a run with its door reads");
        let ops: Vec<&str> = read.handles.iter().map(|step| step.step.op()).collect();
        assert_eq!(
            ops,
            [
                "take",
                "take",
                "start-run",
                "finish-run",
                "end-delivery",
                "take-end",
                "run-refused",
                "machine-end",
                "let-go",
                "drop",
                "flush",
                "release",
                "run-end"
            ]
        );
        let mut every = ops;
        every.sort_unstable();
        every.dedup();
        let mut listed = HANDLE_OPS.to_vec();
        listed.sort_unstable();
        assert_eq!(every, listed, "every op of the form is read");
        let sub = HandleIndex {
            slot: 1,
            generation: 1 << 32,
        };
        assert_eq!(
            read.handles[1],
            HandleStep {
                after: 0,
                step: DoorStep::Handle {
                    table: "subscriber".to_string(),
                    handle: sub,
                    op: HandleOp::Take {
                        scope: Some(HandleIndex {
                            slot: 0,
                            generation: 0
                        })
                    },
                },
            }
        );
        assert_eq!(
            read.handles[10].step,
            DoorStep::Handle {
                table: "peer".to_string(),
                handle: HandleIndex {
                    slot: 0,
                    generation: 0
                },
                op: HandleOp::Flush(HandleEnd {
                    event: EndEvent::Released,
                    how: EndHow::Dropped,
                    scoped: 2,
                }),
            }
        );
        assert_eq!(read.handles[12].after, 1);
        let again = RunTrace::from_json(&read.to_json()).expect("what is written reads");
        assert_eq!(again, read, "a written run reads back the same");

        let alone = RunTrace::from_json(&door_run("", r#"{"after": 0, "op": "run-end"}"#))
            .expect("a run of a door alone reads");
        assert!(alone.steps.is_empty());
        assert_eq!(alone.handles.len(), 1);
        let lane_run = RunTrace::from_json(&trace(START)).expect("a run with no door reads");
        assert!(
            !lane_run.to_json().contains("handles"),
            "a run with no door is written as it was before doors were"
        );
    }

    /// Turns red if a step of a door is read that says less than its op has,
    /// more, a table no kind is named by, or comes where the run was not.
    #[test]
    fn a_step_of_a_door_says_every_field_its_op_has_and_no_other() {
        for (handles, refusal) in [
            (
                format!(r#"{{"after": 0, "op": "take", {PEER}}}"#),
                "handles[0] (take): `scope` is unsaid",
            ),
            (
                format!(r#"{{"after": 0, "op": "release", {PEER}, "scope": null}}"#),
                "handles[0] (release): `scope` is no field of this op",
            ),
            (
                format!(r#"{{"after": 0, "op": "take-end", {PEER}, "end": "released", "how": "explicit"}}"#),
                "handles[0] (take-end): `scoped` is unsaid",
            ),
            (
                r#"{"after": 0, "op": "run-end", "table": "peer"}"#.to_string(),
                "handles[0] (run-end): `table` is no field of this op",
            ),
            (
                r#"{"after": 0, "op": "drop", "table": "peer"}"#.to_string(),
                "handles[0] (drop): `handle` is unsaid",
            ),
            (
                r#"{"after": 0, "op": "drop", "table": "9peer", "handle": {"slot": 0, "generation": 0}}"#
                    .to_string(),
                "is no kind's name",
            ),
            (
                format!(r#"{{"after": 2, "op": "release", {PEER}}}"#),
                "handles[0] (release): comes after step 2, and the run has 1 steps",
            ),
            (
                format!(
                    r#"{{"after": 1, "op": "release", {PEER}}}, {{"after": 0, "op": "release", {PEER}}}"#
                ),
                "handles[1] (release): comes after step 0, before the step of the door ahead of it",
            ),
            (
                format!(r#"{{"after": 0, "op": "pause", {PEER}}}"#),
                "not a run trace",
            ),
            (
                r#"{"after": 0, "op": "drop", "table": "peer", "handle": {"slot": 0}}"#.to_string(),
                "not a run trace",
            ),
            (
                format!(r#"{{"after": 0, "op": "flush", {PEER}, "end": "closed", "how": "explicit", "scoped": 0}}"#),
                "not a run trace",
            ),
        ] {
            let found = refused(&door_run(START, &handles));
            assert!(found.contains(refusal), "{found}");
        }
        assert!(refused(&door_run("", "")).contains("of no step shows nothing"));
    }

    const DIALED: &str = r#""table": "dialed", "handle": {"slot": 1, "generation": 4294967296}"#;

    /// docs/adr/0111, D1: a run says the steps of its link tables among its
    /// door's, each read as the action of LinkChannel.tla it names, the dial
    /// it names, the handle past 32 bits it enters at, how a dial ended, why
    /// its host closed an instance and the listener it accepted one on, and
    /// written back as it was read. Turns red if a step of a link table is
    /// dropped, read as a door's or as another of its ops, or loses its dial,
    /// its handle, its end, its cause, its listener or how the machine asked
    /// an instance closed.
    #[test]
    fn a_run_says_the_steps_of_its_link_tables() {
        let handles = format!(
            r#"{{"after": 0, "op": "take", {PEER}, "scope": null}},
               {{"after": 0, "op": "start-dial", "table": "dialed", "dial": "dial"}},
               {{"after": 1, "op": "complete-dial", "table": "dialed", "dial": "dial", "handle": {{"slot": 1, "generation": 4294967296}}}},
               {{"after": 1, "op": "claim", {DIALED}}},
               {{"after": 1, "op": "unclaim", {DIALED}}},
               {{"after": 1, "op": "host-open", {DIALED}}},
               {{"after": 1, "op": "end-dial", "table": "datagram", "dial": "first", "ended": "expired"}},
               {{"after": 1, "op": "host-close", {DIALED}, "cause": "peer"}},
               {{"after": 1, "op": "host-accept", {DIALED}, "listener": "legacy"}},
               {{"after": 1, "op": "machine-close", {DIALED}, "reason": "discarded"}},
               {{"after": 1, "op": "run-end"}}"#
        );
        let read =
            RunTrace::from_json(&door_run(START, &handles)).expect("a run with its tables reads");
        let ops: Vec<&str> = read.handles.iter().map(|step| step.step.op()).collect();
        assert_eq!(
            ops,
            [
                "take",
                "start-dial",
                "complete-dial",
                "claim",
                "unclaim",
                "host-open",
                "end-dial",
                "host-close",
                "host-accept",
                "machine-close",
                "run-end"
            ]
        );
        let mut every: Vec<&str> = ops
            .iter()
            .copied()
            .filter(|op| LINK_OPS.contains(op))
            .collect();
        every.sort_unstable();
        let mut listed = LINK_OPS.to_vec();
        listed.sort_unstable();
        assert_eq!(every, listed, "every op of a link table is read");
        let handle = HandleIndex {
            slot: 1,
            generation: 1 << 32,
        };
        assert_eq!(
            read.handles[2].step,
            DoorStep::Link {
                table: "dialed".to_string(),
                op: LinkOp::CompleteDial {
                    dial: "dial".to_string(),
                    handle,
                },
            }
        );
        assert_eq!(
            read.handles[6].step,
            DoorStep::Link {
                table: "datagram".to_string(),
                op: LinkOp::EndDial {
                    dial: "first".to_string(),
                    ended: DialEnded::Expired,
                },
            }
        );
        assert_eq!(
            read.handles[7].step,
            DoorStep::Link {
                table: "dialed".to_string(),
                op: LinkOp::HostClose {
                    handle,
                    cause: HostCloseCause::Peer,
                },
            }
        );
        assert_eq!(
            read.handles[8].step,
            DoorStep::Link {
                table: "dialed".to_string(),
                op: LinkOp::HostAccept {
                    handle,
                    listener: "legacy".to_string(),
                },
            }
        );
        assert_eq!(
            read.handles[9].step,
            DoorStep::Link {
                table: "dialed".to_string(),
                op: LinkOp::MachineClose {
                    handle,
                    reason: MachineCloseReason::Discarded,
                },
            }
        );
        assert_eq!(read.handles[1].after, 0);
        let again = RunTrace::from_json(&read.to_json()).expect("what is written reads");
        assert_eq!(again, read, "a written run reads back the same");
    }

    /// Turns red if a step of a link table is read that says less than its op
    /// has, more, an empty dial, a link no alias names, a listener no link
    /// could name, or an end or a cause its op has not.
    #[test]
    fn a_step_of_a_link_table_says_every_field_its_op_has_and_no_other() {
        for (handles, refusal) in [
            (
                r#"{"after": 0, "op": "start-dial", "table": "dialed"}"#.to_string(),
                "handles[0] (start-dial): `dial` is unsaid",
            ),
            (
                r#"{"after": 0, "op": "start-dial", "table": "dialed", "dial": ""}"#.to_string(),
                "handles[0] (start-dial): `dial` is empty",
            ),
            (
                r#"{"after": 0, "op": "complete-dial", "table": "dialed", "dial": "dial"}"#
                    .to_string(),
                "handles[0] (complete-dial): `handle` is unsaid",
            ),
            (
                format!(r#"{{"after": 0, "op": "claim", {DIALED}, "dial": "dial"}}"#),
                "handles[0] (claim): `dial` is no field of this op",
            ),
            (
                format!(r#"{{"after": 0, "op": "host-close", {DIALED}}}"#),
                "handles[0] (host-close): `cause` is unsaid",
            ),
            (
                format!(r#"{{"after": 0, "op": "host-open", {DIALED}, "cause": "peer"}}"#),
                "handles[0] (host-open): `cause` is no field of this op",
            ),
            (
                r#"{"after": 0, "op": "end-dial", "table": "dialed", "dial": "dial", "ended": "failed", "cause": "peer"}"#
                    .to_string(),
                "handles[0] (end-dial): `cause` is no field of this op",
            ),
            (
                r#"{"after": 0, "op": "start-dial", "table": "a-b", "dial": "dial"}"#.to_string(),
                "is no link's alias",
            ),
            (
                r#"{"after": 0, "op": "end-dial", "table": "dialed", "dial": "dial", "ended": "done"}"#
                    .to_string(),
                "not a run trace",
            ),
            (
                format!(r#"{{"after": 0, "op": "host-close", {DIALED}, "cause": "unclaimed"}}"#),
                "not a run trace",
            ),
            (
                format!(r#"{{"after": 0, "op": "host-accept", {DIALED}}}"#),
                "handles[0] (host-accept): `listener` is unsaid",
            ),
            (
                format!(r#"{{"after": 0, "op": "host-open", {DIALED}, "listener": "legacy"}}"#),
                "handles[0] (host-open): `listener` is no field of this op",
            ),
            (
                format!(r#"{{"after": 0, "op": "host-accept", {DIALED}, "listener": "a-b"}}"#),
                "handles[0] (host-accept): `listener` \"a-b\" is no listener's name",
            ),
            (
                format!(r#"{{"after": 0, "op": "host-accept", {DIALED}, "listener": null}}"#),
                "handles[0] (host-accept): `listener` is unsaid",
            ),
            (
                format!(r#"{{"after": 0, "op": "machine-close", {DIALED}}}"#),
                "handles[0] (machine-close): `reason` is unsaid",
            ),
            (
                format!(r#"{{"after": 0, "op": "host-close", {DIALED}, "cause": "peer", "reason": "asked"}}"#),
                "handles[0] (host-close): `reason` is no field of this op",
            ),
            (
                format!(r#"{{"after": 0, "op": "machine-close", {DIALED}, "reason": "peer"}}"#),
                "not a run trace",
            ),
        ] {
            let found = refused(&door_run(START, &handles));
            assert!(found.contains(refusal), "{found}");
        }
    }
}
