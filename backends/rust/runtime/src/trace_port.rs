// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The trace port: what a run tells a test of each step Appendix D takes, so
//! the run can be judged a behaviour of the document's model (docs/adr/0115,
//! D4 and D8).
//!
//! A step is the start of the interpreter, a microstep on eventless
//! transitions, the taking of an internal or an external event (with the
//! microstep it selects, or none), or the exit of the interpreter: the steps
//! `docs/formal/AppendixD.tla` names `Start`, `Eventless`, `Internal`,
//! `External` and `Stop`. Each is told once it is over, with what its record
//! `told` holds there: the transitions it took by their rows, the states it
//! exited in the order it exited them, the states it entered in the order it
//! entered them, and the configuration it left. The macrosteps are the runs of
//! steps from a start or an external event to the next one.
//!
//! Beside what it took, a step says the data the model holds (docs/adr/0156,
//! D17): the machine's variables once it is over, in the saved form a saved
//! state writes them in, where the machine writes one (a `sce-static` machine
//! whose state a saved state holds); the data of the event an event step
//! took, as its delivery carried it, for an event whose data the model gives a
//! type; and the calls of the host it made, as the host tells them.
//!
//! What the port is told is written in the one run trace format every lane
//! writes ([`RunTrace::to_json`], `tests/forge/conformance/run_trace.schema.json`,
//! read by `sce-build`'s `run_trace`), and `sce-codegen formal traces` judges
//! the file against the model it names.
//!
//! The port is empty unless a test sets one
//! ([`EngineState::set_trace_port`](crate::EngineState::set_trace_port)), and
//! the whole of it is the `trace-port` feature, which no default asks for: a
//! build without it has no field, no call and no code for it, and with it and
//! no port set each step asks one `Option`. It reads and is never asked
//! anything, so a machine with a port set takes the steps one without takes.
//!
//! An event from outside, and a delayed send that comes due, are steps of the
//! environment and not of the interpreter (AppendixD's `Arrive` and `Due`):
//! the engine cannot tell where an event on its external queue came from, and
//! the external step that takes it names it.
//!
//! Beside the machine's steps a run holds the steps of its door's tables of
//! host handles (docs/adr/0111, D3), the actions `docs/formal/HostHandle.tla`
//! names: the door tells each to the observer of the host's contract its
//! deployment gave, and [`Tracing`] is the observer that writes them into the
//! run's trace ([`RunTrace::push_door`]), each after the steps of the machine
//! that were over when it was taken. The judge of the door reads them; the
//! judge of the document reads the machine's steps alone.

use sce_contract_observer::{ContractObserver, DoorStep, HandleOp, LinkOp, Report, Unobserved};

use crate::json::push_escaped;

/// The version of the run trace format [`RunTrace::to_json`] writes, the
/// `TRACE_FORMAT_VERSION` its reader in `sce-build` checks: 3, each step
/// with its data (docs/adr/0156, D17), and the steps of a door's tables beside
/// them (docs/adr/0111, D3).
pub const TRACE_FORMAT_VERSION: u64 = 3;

/// The lane this runtime is, as a run trace names it.
pub const LANE: &str = "rust";

/// Which step of Appendix D a [`TraceStep`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepKind {
    /// AppendixD's `Start`: the entry into the initial configuration.
    Start,
    /// AppendixD's `Eventless`: a microstep on eventless transitions.
    Eventless,
    /// AppendixD's `Internal`: an event taken off the internal queue, and the
    /// microstep it selects, if it selects one.
    Internal,
    /// AppendixD's `External`: an event taken off the external queue, and the
    /// microstep it selects, if it selects one.
    External,
    /// AppendixD's `Stop`: every state still active exited.
    Stop,
}

impl StepKind {
    /// The step's name in the run trace format.
    pub const fn name(self) -> &'static str {
        match self {
            StepKind::Start => "start",
            StepKind::Eventless => "eventless",
            StepKind::Internal => "internal",
            StepKind::External => "external",
            StepKind::Stop => "stop",
        }
    }
}

/// A transition a step took, by the pair its row of the emitted transition
/// table is named by (docs/adr/0089): the state it is written in and its
/// position among that state's own transitions in document order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fired {
    /// The state the transition is written in, by its id.
    pub source: &'static str,
    /// Its position among `source`'s own transitions, from 0.
    pub index: u32,
}

/// A call of the host a step made (an `<sce:action>`), as the host told it
/// (docs/adr/0156, D17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceCall {
    /// The act's name, as the document writes it.
    pub name: &'static str,
    /// Its arguments, the JSON object of them in the saved form; none for an
    /// act of no argument.
    pub arguments: Option<String>,
}

/// One step a run took, as the port is told it.
///
/// Each kind says what the run trace format asks of it and no more: a start
/// what it entered and the configuration; a microstep, eventless or on an
/// event, what it took, exited and entered and the configuration; an event
/// step the event too; a stop what it exited and the top-level final state the
/// run ended in. What a kind does not say is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceStep {
    /// Which step.
    pub kind: StepKind,
    /// The event an internal or external step took, by the name `_event.name`
    /// holds while it is taken: the whole name it was raised or sent under,
    /// which is not the name of the event of the document it matched when a
    /// door resolved a longer name, or one the document never writes, to it.
    pub event: Option<String>,
    /// The data of the event an event step took, the JSON its delivery
    /// carried, for an event whose data the model gives a type; none for
    /// another event, and for a delivery of such an event that carried none.
    pub data: Option<String>,
    /// The transitions the step's microstep took, in the order they were
    /// selected.
    pub fired: Vec<Fired>,
    /// The states exited, in the order they were exited.
    pub exited: Vec<&'static str>,
    /// The states entered, in the order they were entered.
    pub entered: Vec<&'static str>,
    /// The configuration the step left, in document order; empty for a stop.
    pub configuration: Vec<&'static str>,
    /// The top-level `<final>` the run ended in, of a stop that ends one.
    pub outcome: Option<&'static str>,
    /// The machine's variables once the step was over, the JSON object of
    /// them in the saved form; none for a machine that writes no saved form of
    /// them, at every step of its run.
    pub datamodel: Option<String>,
    /// The calls of the host the step made, in the order it made them.
    pub called: Vec<TraceCall>,
}

impl TraceStep {
    fn opened(kind: StepKind, event: Option<String>, data: Option<String>) -> TraceStep {
        TraceStep {
            kind,
            event,
            data,
            fired: Vec::new(),
            exited: Vec::new(),
            entered: Vec::new(),
            configuration: Vec::new(),
            outcome: None,
            datamodel: None,
            called: Vec::new(),
        }
    }

    /// The step as one object of the run trace format: the fields its kind
    /// says, in the order the format lists them.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\"kind\": ");
        push_text(&mut out, self.kind.name());
        match self.kind {
            StepKind::Start => {
                push_names(&mut out, "entered", &self.entered);
                push_names(&mut out, "configuration", &self.configuration);
            }
            StepKind::Eventless | StepKind::Internal | StepKind::External => {
                if self.kind != StepKind::Eventless {
                    out.push_str(", \"event\": ");
                    push_text(&mut out, self.event.as_deref().unwrap_or_default());
                    out.push_str(", \"data\": ");
                    push_json(&mut out, self.data.as_deref());
                }
                out.push_str(", \"fired\": [");
                for (at, fired) in self.fired.iter().enumerate() {
                    if at > 0 {
                        out.push_str(", ");
                    }
                    out.push_str("{\"source\": ");
                    push_text(&mut out, fired.source);
                    out.push_str(", \"index\": ");
                    out.push_str(&fired.index.to_string());
                    out.push('}');
                }
                out.push(']');
                push_names(&mut out, "exited", &self.exited);
                push_names(&mut out, "entered", &self.entered);
                push_names(&mut out, "configuration", &self.configuration);
            }
            StepKind::Stop => {
                push_names(&mut out, "exited", &self.exited);
                out.push_str(", \"outcome\": ");
                match self.outcome {
                    Some(outcome) => push_text(&mut out, outcome),
                    None => out.push_str("null"),
                }
            }
        }
        out.push_str(", \"datamodel\": ");
        push_json(&mut out, self.datamodel.as_deref());
        out.push_str(", \"called\": [");
        for (at, call) in self.called.iter().enumerate() {
            if at > 0 {
                out.push_str(", ");
            }
            out.push_str("{\"name\": ");
            push_text(&mut out, call.name);
            out.push_str(", \"arguments\": ");
            push_json(&mut out, call.arguments.as_deref());
            out.push('}');
        }
        out.push_str("]}");
        out
    }
}

/// `json`, a JSON text already written, or `null` for none.
fn push_json(out: &mut String, json: Option<&str>) {
    out.push_str(json.unwrap_or("null"));
}

/// The data a delivery carried, `text`, as a step says it: the JSON value it
/// is, written again, or none for a delivery that carried nothing. A text that
/// is no JSON is said as the string it is, a text, which the judge holds to
/// the type the model gives the event's data, one value (docs/adr/0156, the
/// amendment of 2026-12-09): the step says what came, and does not guess at
/// what was meant.
fn said_data(text: &str) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    Some(match crate::json::parse(text) {
        Ok(value) => crate::json::write(&value),
        Err(_) => crate::json::quote(text),
    })
}

fn push_text(out: &mut String, text: &str) {
    out.push('"');
    push_escaped(out, text);
    out.push('"');
}

fn push_names(out: &mut String, field: &str, names: &[&'static str]) {
    out.push_str(", ");
    push_text(out, field);
    out.push_str(": [");
    for (at, name) in names.iter().enumerate() {
        if at > 0 {
            out.push_str(", ");
        }
        push_text(out, name);
    }
    out.push(']');
}

/// A step of a door's tables, or of a machine's link table, as one object of
/// the run trace format's `handles`, taken once `after` of the run's steps
/// were over: its op, and, for a step of one handle, the kind of its table, the
/// handle's index and what its op says beside, and for a step of a link's
/// table, the link, the dial and the handle it names and what its op says
/// beside, in the order the format lists them.
pub fn door_step_json(after: usize, step: &DoorStep) -> String {
    let mut out = format!("{{\"after\": {after}, \"op\": ");
    push_text(&mut out, step.name());
    if let DoorStep::Link(link) = step {
        out.push_str(", \"table\": ");
        push_text(&mut out, link.kind);
        if let Some(dial) = link.op.dial() {
            out.push_str(", \"dial\": ");
            push_text(&mut out, dial);
        }
        if let Some((slot, generation)) = link.op.handle() {
            out.push_str(&format!(
                ", \"handle\": {{\"slot\": {slot}, \"generation\": {generation}}}"
            ));
        }
        match link.op {
            LinkOp::EndDial { ended, .. } => {
                out.push_str(", \"ended\": ");
                push_text(&mut out, ended.name());
            }
            LinkOp::HostClose { cause, .. } => {
                out.push_str(", \"cause\": ");
                push_text(&mut out, cause.name());
            }
            LinkOp::HostAccept { listener, .. } => {
                out.push_str(", \"listener\": ");
                push_text(&mut out, listener);
            }
            LinkOp::MachineClose { reason, .. } => {
                out.push_str(", \"reason\": ");
                push_text(&mut out, reason.name());
            }
            _ => {}
        }
    }
    if let DoorStep::Handle(handle) = step {
        out.push_str(", \"table\": ");
        push_text(&mut out, handle.kind);
        out.push_str(&format!(
            ", \"handle\": {{\"slot\": {}, \"generation\": {}}}",
            handle.slot, handle.generation
        ));
        match handle.op {
            HandleOp::Take { scope } => {
                out.push_str(", \"scope\": ");
                match scope {
                    Some((slot, generation)) => out.push_str(&format!(
                        "{{\"slot\": {slot}, \"generation\": {generation}}}"
                    )),
                    None => out.push_str("null"),
                }
            }
            HandleOp::TakeEnd(end) | HandleOp::Flush(end) => {
                out.push_str(", \"end\": ");
                push_text(
                    &mut out,
                    if end.released {
                        "released"
                    } else {
                        "delivery-ended"
                    },
                );
                out.push_str(", \"how\": ");
                push_text(&mut out, if end.dropped { "dropped" } else { "explicit" });
                out.push_str(&format!(", \"scoped\": {}", end.scoped));
            }
            _ => {}
        }
    }
    out.push('}');
    out
}

/// The steps of one run, kept as the port is told them, and the steps of its
/// door's tables, kept as [`Tracing`] is told them; written in the run trace
/// format.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunTrace {
    steps: Vec<TraceStep>,
    /// Each step of the door with the count of the run's steps that were over
    /// when it was taken.
    handles: Vec<(usize, DoorStep)>,
}

impl RunTrace {
    /// A trace of no step yet.
    pub fn new() -> RunTrace {
        RunTrace::default()
    }

    /// Keep `step`, after the steps kept before it.
    pub fn push(&mut self, step: &TraceStep) {
        self.steps.push(step.clone());
    }

    /// The steps kept, in the order the run took them.
    pub fn steps(&self) -> &[TraceStep] {
        &self.steps
    }

    /// Keep `step`, a step of the run's door, after the steps of the door kept
    /// before it and after every step of the run kept so far.
    pub fn push_door(&mut self, step: &DoorStep) {
        self.handles.push((self.steps.len(), *step));
    }

    /// The steps of the door kept, in the order they were taken, each with the
    /// count of the run's steps that were over when it was taken.
    pub fn handles(&self) -> &[(usize, DoorStep)] {
        &self.handles
    }

    /// The run in the run trace format: its version, its lane, its steps and
    /// the steps of its door where it kept any, one step to a line.
    pub fn to_json(&self) -> String {
        let mut out = format!(
            "{{\n  \"version\": {TRACE_FORMAT_VERSION},\n  \"lane\": \"{LANE}\",\n  \"steps\": ["
        );
        for (at, step) in self.steps.iter().enumerate() {
            out.push_str(if at == 0 { "\n    " } else { ",\n    " });
            out.push_str(&step.to_json());
        }
        out.push_str(if self.steps.is_empty() { "]" } else { "\n  ]" });
        if !self.handles.is_empty() {
            out.push_str(",\n  \"handles\": [");
            for (at, (after, step)) in self.handles.iter().enumerate() {
                out.push_str(if at == 0 { "\n    " } else { ",\n    " });
                out.push_str(&door_step_json(*after, step));
            }
            out.push_str("\n  ]");
        }
        out.push_str("\n}\n");
        out
    }
}

/// The observer of a host's contract that writes a run's trace
/// (docs/adr/0111, D3, "A violation is reported through a seam"): each step of
/// a door's tables it is told goes to its port, which a test points at the
/// run's [`RunTrace::push_door`], and each report to the observer it wraps,
/// [`Unobserved`] unless one is given ([`Tracing::with`]). A report a step
/// says is in the trace as that step: `handle/dropped` as the `drop`, and
/// `handle/after-delivery-end` as the `run-refused`.
pub struct Tracing<P, O = Unobserved> {
    port: P,
    inner: O,
}

impl<P> Tracing<P> {
    /// An observer that writes each step to `port` and passes no report on.
    pub const fn new(port: P) -> Self {
        Self {
            port,
            inner: Unobserved,
        }
    }
}

impl<P, O> Tracing<P, O> {
    /// An observer that writes each step to `port` and passes each report on
    /// to `inner`.
    pub const fn with(port: P, inner: O) -> Self {
        Self { port, inner }
    }

    /// The observer each report is passed on to.
    pub fn inner(&self) -> &O {
        &self.inner
    }
}

impl<P: Fn(&DoorStep), O: ContractObserver> ContractObserver for Tracing<P, O> {
    fn report(&self, report: Report, index: usize) {
        self.inner.report(report, index);
    }

    fn stepped(&self, step: DoorStep) {
        (self.port)(&step);
    }
}

/// What the engine holds for a port a test set: any `FnMut + Send` closure.
pub(crate) type Port = Box<dyn FnMut(&TraceStep) + Send>;

/// The port a test set, if any, and the step being told.
///
/// A step is opened where Appendix D begins it and closed where it ends; the
/// states exited and entered between are added to it as the engine exits and
/// enters each. With no port set, nothing is opened, so nothing is kept.
pub(crate) struct Recorder {
    port: Option<Port>,
    step: Option<TraceStep>,
    /// The name the event being taken was taken under, when it is not its
    /// member's own: what the event step it opens names.
    taken: Option<String>,
    /// The data the event being taken carried, as the event step it opens
    /// says it ([`taken_under`](Self::taken_under)).
    taken_data: Option<String>,
}

impl Recorder {
    /// No port, no step: what every engine starts with.
    pub(crate) const fn new() -> Recorder {
        Recorder {
            port: None,
            step: None,
            taken: None,
            taken_data: None,
        }
    }

    /// Tell `port` each step from now on.
    pub(crate) fn set(&mut self, port: Port) {
        self.port = Some(port);
        self.step = None;
        self.taken = None;
        self.taken_data = None;
    }

    /// Tell no port anything.
    pub(crate) fn clear(&mut self) {
        self.port = None;
        self.step = None;
        self.taken = None;
        self.taken_data = None;
    }

    /// The event the engine is taking off a queue was taken under `name`
    /// (`_event.name`), or under its member's own name when `name` is empty,
    /// and carried `data`, the JSON of its delivery, where the model gives its
    /// data a type (docs/adr/0156, D17), or none where it gives none. The next
    /// step opened, which is the event step that takes it, names it and says
    /// its data, `null` for a delivery that carried nothing.
    pub(crate) fn taken_under(&mut self, name: &str, data: Option<&str>) {
        if self.port.is_some() {
            self.taken = (!name.is_empty()).then(|| name.to_string());
            self.taken_data = data.and_then(said_data);
        }
    }

    /// The event the engine is taking carried `data`, the JSON of its typed
    /// data in the saved form (docs/adr/0156, D17), which the event step that
    /// takes it says in place of what its wire carried; none leaves what
    /// [`taken_under`](Self::taken_under) took, the wire's.
    pub(crate) fn taken_typed(&mut self, data: Option<&str>) {
        if let (Some(_), Some(data)) = (&self.port, data) {
            self.taken_data = said_data(data);
        }
    }

    /// Whether a step is being told.
    pub(crate) fn is_open(&self) -> bool {
        self.step.is_some()
    }

    /// Begin a step of `kind`, which took the event of member `event` when it
    /// is an event step: named by the name it was taken under
    /// ([`taken_under`](Self::taken_under)), or by the member's own when that
    /// is the name. Whatever step it is, the name taken is spent.
    pub(crate) fn begin(&mut self, kind: StepKind, event: Option<&'static str>) {
        let taken = self.taken.take();
        let data = self.taken_data.take();
        if self.port.is_some() {
            let data = event.and(data);
            let event = event.map(|member| taken.unwrap_or_else(|| member.to_string()));
            self.step = Some(TraceStep::opened(kind, event, data));
        }
    }

    /// The step's microstep takes the transition written `index`-th in
    /// `source`.
    pub(crate) fn fired(&mut self, source: &'static str, index: u32) {
        if let Some(step) = self.step.as_mut() {
            step.fired.push(Fired { source, index });
        }
    }

    /// The step exits `state`.
    pub(crate) fn exited(&mut self, state: &'static str) {
        if let Some(step) = self.step.as_mut() {
            step.exited.push(state);
        }
    }

    /// The step enters `state`.
    pub(crate) fn entered(&mut self, state: &'static str) {
        if let Some(step) = self.step.as_mut() {
            step.entered.push(state);
        }
    }

    /// The step called the host's act `name` with `arguments`, the JSON
    /// object of them in the saved form, or with none.
    pub(crate) fn called(&mut self, name: &'static str, arguments: Option<&str>) {
        if let Some(step) = self.step.as_mut() {
            step.called.push(TraceCall {
                name,
                arguments: arguments.map(str::to_string),
            });
        }
    }

    /// The step is over: tell the port it, with the configuration it left,
    /// or, for a stop, the top-level `<final>` the run ended in, and with the
    /// variables it left, the JSON object of them in the saved form, where
    /// the machine writes one.
    pub(crate) fn end(
        &mut self,
        configuration: Vec<&'static str>,
        outcome: Option<&'static str>,
        datamodel: Option<String>,
    ) {
        let (Some(port), Some(mut step)) = (self.port.as_mut(), self.step.take()) else {
            return;
        };
        if step.kind == StepKind::Stop {
            step.outcome = outcome;
        } else {
            step.configuration = configuration;
        }
        step.datamodel = datamodel;
        port(&step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// What the steps of [`step`] say of their data, as the format writes it.
    const SAID: &str = r#", "datamodel": {"x":1}, "called": [{"name": "beep", "arguments": {"n":2}}, {"name": "reset", "arguments": null}]"#;

    fn step(kind: StepKind) -> TraceStep {
        TraceStep {
            kind,
            event: Some("go.on".to_string()),
            data: Some(r#"{"n":1}"#.to_string()),
            fired: vec![Fired {
                source: "s0",
                index: 2,
            }],
            exited: vec!["s01", "s0"],
            entered: vec!["s1"],
            configuration: vec!["s1"],
            outcome: Some("pass"),
            datamodel: Some(r#"{"x":1}"#.to_string()),
            called: vec![
                TraceCall {
                    name: "beep",
                    arguments: Some(r#"{"n":2}"#.to_string()),
                },
                TraceCall {
                    name: "reset",
                    arguments: None,
                },
            ],
        }
    }

    /// [`step`] with nothing said of its data.
    fn bare(kind: StepKind) -> TraceStep {
        TraceStep {
            data: None,
            datamodel: None,
            called: Vec::new(),
            ..step(kind)
        }
    }

    /// Each kind writes the fields the format asks of it, in its order, the
    /// data of each step among them (docs/adr/0156, D17). Turns red if a
    /// field is dropped, moved, or written for a kind that has none.
    #[test]
    fn each_kind_writes_the_fields_the_format_asks_of_it() {
        assert_eq!(
            step(StepKind::Start).to_json(),
            format!(r#"{{"kind": "start", "entered": ["s1"], "configuration": ["s1"]{SAID}}}"#)
        );
        assert_eq!(
            step(StepKind::Eventless).to_json(),
            format!(
                r#"{{"kind": "eventless", "fired": [{{"source": "s0", "index": 2}}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]{SAID}}}"#
            )
        );
        assert_eq!(
            step(StepKind::Internal).to_json(),
            format!(
                r#"{{"kind": "internal", "event": "go.on", "data": {{"n":1}}, "fired": [{{"source": "s0", "index": 2}}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]{SAID}}}"#
            )
        );
        assert_eq!(
            step(StepKind::External).to_json(),
            format!(
                r#"{{"kind": "external", "event": "go.on", "data": {{"n":1}}, "fired": [{{"source": "s0", "index": 2}}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"]{SAID}}}"#
            )
        );
        assert_eq!(
            step(StepKind::Stop).to_json(),
            format!(r#"{{"kind": "stop", "exited": ["s01", "s0"], "outcome": "pass"{SAID}}}"#)
        );
        let unended = TraceStep {
            outcome: None,
            ..bare(StepKind::Stop)
        };
        assert_eq!(
            unended.to_json(),
            r#"{"kind": "stop", "exited": ["s01", "s0"], "outcome": null, "datamodel": null, "called": []}"#
        );
        assert_eq!(
            bare(StepKind::External).to_json(),
            r#"{"kind": "external", "event": "go.on", "data": null, "fired": [{"source": "s0", "index": 2}], "exited": ["s01", "s0"], "entered": ["s1"], "configuration": ["s1"], "datamodel": null, "called": []}"#
        );
    }

    #[test]
    fn a_trace_is_written_with_its_version_and_lane_one_step_to_a_line() {
        let mut trace = RunTrace::new();
        assert_eq!(
            trace.to_json(),
            "{\n  \"version\": 3,\n  \"lane\": \"rust\",\n  \"steps\": []\n}\n"
        );
        trace.push(&bare(StepKind::Start));
        trace.push(&bare(StepKind::Stop));
        assert_eq!(
            trace.to_json(),
            "{\n  \"version\": 3,\n  \"lane\": \"rust\",\n  \"steps\": [\n    \
             {\"kind\": \"start\", \"entered\": [\"s1\"], \"configuration\": [\"s1\"], \
             \"datamodel\": null, \"called\": []},\n    \
             {\"kind\": \"stop\", \"exited\": [\"s01\", \"s0\"], \"outcome\": \"pass\", \
             \"datamodel\": null, \"called\": []}\n  ]\n}\n"
        );
        assert_eq!(trace.steps().len(), 2);
    }

    #[test]
    fn a_name_is_written_as_a_json_string() {
        let quoted = TraceStep {
            entered: vec!["a\"b\\c"],
            configuration: Vec::new(),
            ..bare(StepKind::Start)
        };
        assert_eq!(
            quoted.to_json(),
            r#"{"kind": "start", "entered": ["a\"b\\c"], "configuration": [], "datamodel": null, "called": []}"#
        );
    }

    /// A recorder tells its port each step once the step ends, with what was
    /// added between, the calls the step made and the variables it left among
    /// them, and the configuration only of a step that leaves one.
    #[test]
    fn a_recorder_tells_its_port_each_step_once_it_ends() {
        let told: Arc<Mutex<Vec<TraceStep>>> = Arc::default();
        let sink = Arc::clone(&told);
        let mut recorder = Recorder::new();
        recorder.set(Box::new(move |step: &TraceStep| {
            sink.lock().expect("not poisoned").push(step.clone());
        }));

        recorder.begin(StepKind::Internal, Some("e"));
        assert!(recorder.is_open());
        recorder.fired("s0", 1);
        recorder.exited("s0");
        recorder.entered("s1");
        recorder.called("beep", Some(r#"{"n":2}"#));
        recorder.called("reset", None);
        assert!(
            told.lock().expect("not poisoned").is_empty(),
            "told only once it ends"
        );
        recorder.end(vec!["s1"], Some("ignored"), Some(r#"{"x":1}"#.to_string()));
        assert!(!recorder.is_open());

        recorder.begin(StepKind::Stop, None);
        recorder.exited("s1");
        recorder.end(vec!["ignored"], Some("pass"), None);

        let told = told.lock().expect("not poisoned").clone();
        assert_eq!(
            told,
            vec![
                TraceStep {
                    kind: StepKind::Internal,
                    event: Some("e".to_string()),
                    data: None,
                    fired: vec![Fired {
                        source: "s0",
                        index: 1
                    }],
                    exited: vec!["s0"],
                    entered: vec!["s1"],
                    configuration: vec!["s1"],
                    outcome: None,
                    datamodel: Some(r#"{"x":1}"#.to_string()),
                    called: vec![
                        TraceCall {
                            name: "beep",
                            arguments: Some(r#"{"n":2}"#.to_string()),
                        },
                        TraceCall {
                            name: "reset",
                            arguments: None,
                        },
                    ],
                },
                TraceStep {
                    kind: StepKind::Stop,
                    event: None,
                    data: None,
                    fired: Vec::new(),
                    exited: vec!["s1"],
                    entered: Vec::new(),
                    configuration: Vec::new(),
                    outcome: Some("pass"),
                    datamodel: None,
                    called: Vec::new(),
                },
            ]
        );
    }

    /// With no port set nothing is opened, and what the engine adds is kept
    /// nowhere; a cleared port is told nothing more.
    #[test]
    fn a_recorder_with_no_port_keeps_nothing() {
        let mut recorder = Recorder::new();
        recorder.begin(StepKind::Start, None);
        assert!(!recorder.is_open());
        recorder.entered("s0");
        recorder.called("beep", None);
        recorder.end(vec!["s0"], None, None);

        let told: Arc<Mutex<usize>> = Arc::default();
        let sink = Arc::clone(&told);
        recorder.set(Box::new(move |_: &TraceStep| {
            *sink.lock().expect("not poisoned") += 1;
        }));
        recorder.begin(StepKind::Start, None);
        recorder.clear();
        assert!(!recorder.is_open());
        recorder.end(vec!["s0"], None, None);
        assert_eq!(*told.lock().expect("not poisoned"), 0);
    }

    /// An event step names the event by the name it was taken under, which a
    /// door resolved to a shorter member (`request`), and by the member's own
    /// when that is the name; the name taken is spent by the step that opens
    /// next, so it names no later event.
    #[test]
    fn an_event_step_names_the_event_by_the_name_it_was_taken_under() {
        let told: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
        let sink = Arc::clone(&told);
        let mut recorder = Recorder::new();
        recorder.taken_under("request.new", None);
        recorder.begin(StepKind::External, Some("request"));
        assert!(!recorder.is_open(), "with no port set nothing is kept");
        recorder.set(Box::new(move |step: &TraceStep| {
            sink.lock().expect("not poisoned").push(step.event.clone());
        }));

        recorder.taken_under("request.new", None);
        recorder.begin(StepKind::External, Some("request"));
        recorder.end(vec!["s2"], None, None);
        recorder.begin(StepKind::Internal, Some("request"));
        recorder.end(vec!["s3"], None, None);
        recorder.taken_under("other.thing", None);
        recorder.begin(StepKind::Eventless, None);
        recorder.end(vec!["s3"], None, None);
        recorder.begin(StepKind::Internal, Some("*"));
        recorder.end(vec!["s4"], None, None);
        recorder.taken_under("", None);
        recorder.begin(StepKind::Internal, Some("request"));
        recorder.end(vec!["s5"], None, None);

        assert_eq!(
            *told.lock().expect("not poisoned"),
            vec![
                Some("request.new".to_string()),
                Some("request".to_string()),
                None,
                Some("*".to_string()),
                Some("request".to_string()),
            ]
        );
    }

    /// docs/adr/0156, D17: an event step says the data its delivery carried,
    /// the JSON written again as one value, `null` for a delivery that
    /// carried nothing and for an event whose data the model gives no type, and
    /// a text that is no JSON as the string it is; the data taken is spent by
    /// the step that opens next, so no later step says it. Turns red if the
    /// data are dropped, said of the wrong step, or guessed at.
    #[test]
    fn an_event_step_says_the_data_its_delivery_carried() {
        let told: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
        let sink = Arc::clone(&told);
        let mut recorder = Recorder::new();
        recorder.set(Box::new(move |step: &TraceStep| {
            sink.lock().expect("not poisoned").push(step.data.clone());
        }));
        let take = |recorder: &mut Recorder, data: Option<&str>| {
            recorder.taken_under("", data);
            recorder.begin(StepKind::External, Some("coin"));
            recorder.end(vec!["s"], None, None);
        };
        take(
            &mut recorder,
            Some(r#"{ "amount" : 200, "who": "a\u0062" }"#),
        );
        take(&mut recorder, Some(""));
        take(&mut recorder, None);
        take(&mut recorder, Some("not json"));
        recorder.taken_under("", Some(r#"{"amount":1}"#));
        recorder.begin(StepKind::Eventless, None);
        recorder.end(vec!["s"], None, None);
        recorder.begin(StepKind::Internal, Some("coin"));
        recorder.end(vec!["s"], None, None);

        assert_eq!(
            *told.lock().expect("not poisoned"),
            vec![
                Some(r#"{"amount":200,"who":"ab"}"#.to_string()),
                None,
                None,
                Some(r#""not json""#.to_string()),
                None,
                None,
            ]
        );
    }

    /// docs/adr/0156, D17: the typed data of the event being taken is said in
    /// place of what its wire carried, the data a host lent, which no wire
    /// carries, among it; with none, the wire's is said. Turns red if the typed
    /// data are dropped, or if a delivery with none loses its wire's.
    #[test]
    fn an_event_step_says_its_typed_data_in_place_of_its_wire() {
        let told: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
        let sink = Arc::clone(&told);
        let mut recorder = Recorder::new();
        recorder.set(Box::new(move |step: &TraceStep| {
            sink.lock().expect("not poisoned").push(step.data.clone());
        }));
        let take = |recorder: &mut Recorder, wire: Option<&str>, typed: Option<&str>| {
            recorder.taken_under("", wire);
            recorder.taken_typed(typed);
            recorder.begin(StepKind::External, Some("coin"));
            recorder.end(vec!["s"], None, None);
        };
        take(&mut recorder, Some(""), Some(r#"{"note": "lent"}"#));
        take(&mut recorder, Some(r#"{"note":"wire"}"#), None);
        take(
            &mut recorder,
            Some(r#"{"note":"wire"}"#),
            Some(r#"{"note":"typed"}"#),
        );
        assert_eq!(
            *told.lock().expect("not poisoned"),
            vec![
                Some(r#"{"note":"lent"}"#.to_string()),
                Some(r#"{"note":"wire"}"#.to_string()),
                Some(r#"{"note":"typed"}"#.to_string()),
            ]
        );
    }

    use sce_contract_observer::{
        CloseAsk, Counting, DialEnd, EndTold, HandleStep, HostCause, LinkStep,
    };

    fn handle_step(op: HandleOp, kind: &'static str) -> DoorStep {
        DoorStep::Handle(HandleStep {
            op,
            kind,
            slot: 1,
            generation: 4_294_967_296,
        })
    }

    /// docs/adr/0111, D3: each step of a door is written as the run trace
    /// format's `handles` take it, every field its op says and no other, in
    /// the order the format lists them. Turns red if a field is dropped,
    /// written for an op that does not say it, or a generation past 32 bits
    /// is cut.
    #[test]
    fn each_step_of_a_door_writes_the_fields_its_op_says() {
        assert_eq!(
            door_step_json(0, &handle_step(HandleOp::Take { scope: None }, "peer")),
            r#"{"after": 0, "op": "take", "table": "peer", "handle": {"slot": 1, "generation": 4294967296}, "scope": null}"#
        );
        assert_eq!(
            door_step_json(
                2,
                &handle_step(
                    HandleOp::Take {
                        scope: Some((0, 7))
                    },
                    "subscriber"
                )
            ),
            r#"{"after": 2, "op": "take", "table": "subscriber", "handle": {"slot": 1, "generation": 4294967296}, "scope": {"slot": 0, "generation": 7}}"#
        );
        assert_eq!(
            door_step_json(
                3,
                &handle_step(
                    HandleOp::TakeEnd(EndTold {
                        released: false,
                        dropped: true,
                        scoped: 0
                    }),
                    "subscriber"
                )
            ),
            r#"{"after": 3, "op": "take-end", "table": "subscriber", "handle": {"slot": 1, "generation": 4294967296}, "end": "delivery-ended", "how": "dropped", "scoped": 0}"#
        );
        assert_eq!(
            door_step_json(
                3,
                &handle_step(
                    HandleOp::Flush(EndTold {
                        released: true,
                        dropped: false,
                        scoped: 2
                    }),
                    "peer"
                )
            ),
            r#"{"after": 3, "op": "flush", "table": "peer", "handle": {"slot": 1, "generation": 4294967296}, "end": "released", "how": "explicit", "scoped": 2}"#
        );
        for op in [
            HandleOp::Release,
            HandleOp::LetGo,
            HandleOp::EndDelivery,
            HandleOp::MachineEnd,
            HandleOp::StartRun,
            HandleOp::RunRefused,
            HandleOp::FinishRun,
            HandleOp::Drop,
        ] {
            assert_eq!(
                door_step_json(1, &handle_step(op, "peer")),
                format!(
                    r#"{{"after": 1, "op": "{}", "table": "peer", "handle": {{"slot": 1, "generation": 4294967296}}}}"#,
                    op.name()
                )
            );
        }
        assert_eq!(
            door_step_json(4, &DoorStep::RunEnd),
            r#"{"after": 4, "op": "run-end"}"#
        );
    }

    fn link_step(op: LinkOp) -> DoorStep {
        DoorStep::Link(LinkStep { op, kind: "dialed" })
    }

    /// docs/adr/0111, D1: each step of a link's table is written as the run
    /// trace format's `handles` take it: the link as its table, the dial a step
    /// of a dial names, the handle a step of an instance names, and how a dial
    /// ended, why the host closed, the listener it accepted on or how the
    /// machine asked an instance closed, in the order the format lists them.
    /// Turns red if a field is dropped, written for an op that does not say
    /// it, or written out of its place.
    #[test]
    fn each_step_of_a_link_table_writes_the_fields_its_op_says() {
        assert_eq!(
            door_step_json(0, &link_step(LinkOp::StartDial { dial: "dial" })),
            r#"{"after": 0, "op": "start-dial", "table": "dialed", "dial": "dial"}"#
        );
        assert_eq!(
            door_step_json(
                1,
                &link_step(LinkOp::CompleteDial {
                    dial: "dial",
                    slot: 1,
                    generation: 4_294_967_296
                })
            ),
            r#"{"after": 1, "op": "complete-dial", "table": "dialed", "dial": "dial", "handle": {"slot": 1, "generation": 4294967296}}"#
        );
        assert_eq!(
            door_step_json(
                2,
                &link_step(LinkOp::EndDial {
                    dial: "dial",
                    ended: DialEnd::Cancelled
                })
            ),
            r#"{"after": 2, "op": "end-dial", "table": "dialed", "dial": "dial", "ended": "cancelled"}"#
        );
        assert_eq!(
            door_step_json(
                3,
                &link_step(LinkOp::HostClose {
                    slot: 0,
                    generation: 2,
                    cause: HostCause::Host
                })
            ),
            r#"{"after": 3, "op": "host-close", "table": "dialed", "handle": {"slot": 0, "generation": 2}, "cause": "host"}"#
        );
        assert_eq!(
            door_step_json(
                4,
                &link_step(LinkOp::HostAccept {
                    slot: 1,
                    generation: 0,
                    listener: "legacy"
                })
            ),
            r#"{"after": 4, "op": "host-accept", "table": "dialed", "handle": {"slot": 1, "generation": 0}, "listener": "legacy"}"#
        );
        assert_eq!(
            door_step_json(
                5,
                &link_step(LinkOp::MachineClose {
                    slot: 2,
                    generation: 3,
                    reason: CloseAsk::Discarded
                })
            ),
            r#"{"after": 5, "op": "machine-close", "table": "dialed", "handle": {"slot": 2, "generation": 3}, "reason": "discarded"}"#
        );
        for op in [
            LinkOp::HostOpen {
                slot: 0,
                generation: 1,
            },
            LinkOp::Claim {
                slot: 0,
                generation: 1,
            },
            LinkOp::Unclaim {
                slot: 0,
                generation: 1,
            },
        ] {
            assert_eq!(
                door_step_json(1, &link_step(op)),
                format!(
                    r#"{{"after": 1, "op": "{}", "table": "dialed", "handle": {{"slot": 0, "generation": 1}}}}"#,
                    op.name()
                )
            );
        }
    }

    /// A trace keeps each step of its door with the count of the run's steps
    /// that were over when it came, and writes them after its own steps, one
    /// to a line; a run of a door alone writes no step of the machine, and a
    /// run with no door writes no `handles`. Turns red if a step of the door
    /// is placed after a step of the run it came before.
    #[test]
    fn a_trace_writes_the_steps_of_its_door_after_its_own() {
        let mut trace = RunTrace::new();
        trace.push_door(&DoorStep::RunEnd);
        assert_eq!(
            trace.to_json(),
            "{\n  \"version\": 3,\n  \"lane\": \"rust\",\n  \"steps\": [],\n  \"handles\": [\n    \
             {\"after\": 0, \"op\": \"run-end\"}\n  ]\n}\n"
        );
        trace.push(&bare(StepKind::Start));
        trace.push_door(&DoorStep::RunEnd);
        assert_eq!(
            trace.handles(),
            &[(0, DoorStep::RunEnd), (1, DoorStep::RunEnd)]
        );
        assert_eq!(
            trace.to_json(),
            "{\n  \"version\": 3,\n  \"lane\": \"rust\",\n  \"steps\": [\n    \
             {\"kind\": \"start\", \"entered\": [\"s1\"], \"configuration\": [\"s1\"], \
             \"datamodel\": null, \"called\": []}\n  ],\n  \"handles\": [\n    \
             {\"after\": 0, \"op\": \"run-end\"},\n    \
             {\"after\": 1, \"op\": \"run-end\"}\n  ]\n}\n"
        );
    }

    /// The tracing observer writes each step of the door to its port and
    /// passes each report on to the observer it wraps. Turns red if a step is
    /// left untold, or a report is kept from the observer it wraps.
    #[test]
    fn the_tracing_observer_writes_steps_and_passes_reports_on() {
        let told: Arc<Mutex<RunTrace>> = Arc::default();
        let sink = Arc::clone(&told);
        let tracing = Tracing::with(
            move |step: &DoorStep| sink.lock().expect("not poisoned").push_door(step),
            Counting::default(),
        );
        tracing.stepped(DoorStep::RunEnd);
        tracing.report(Report::HandleDropped, 0);
        assert_eq!(
            told.lock().expect("not poisoned").handles(),
            &[(0, DoorStep::RunEnd)]
        );
        assert_eq!(tracing.inner().count(Report::HandleDropped), 1);
    }
}
