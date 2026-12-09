// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Replay of an engine-neutral scenario against the Rust engine
//! (`datamodel="sce-static"`, docs/SCE_ACCEPTED_SUBSET.md §2.15).
//!
//! A scenario (`sce-build/tests/fixtures/static_datamodel/scenarios/*.json`) is
//! data: a list of steps, each an external event with its payload and what the
//! machine must hold after it runs to quiescence — its current state, the set of
//! its active states (`configuration`), any of its variables, what it asked of
//! its host (`host_calls`), what each child session was given as its host and
//! asked of it (`child_hosts`) and what it sent its Mesh peers (`sent`). A
//! scenario and a step may say what the machine's host holds for each of its
//! inputs (`inputs`, docs/adr/0172, D4), which the machine reads from the next
//! turn it opens on. What the machine holds is read from its saved state, the text
//! every backend saves byte for byte, so one scenario judges every backend by the
//! same answer and needs no per-type glue.
//!
//! A byte string is written `{"hex": "<digits>"}`, two hexadecimal digits a byte,
//! and the machine's wire writes one as the text of its bytes, each byte the
//! character of that code point: a scenario is read into that spelling as it is
//! read ([`scenario_value`]), every value but its `deployment`, so a step's data
//! is handed to the machine and what it holds is compared as the wire writes them.
//! A machine built from the values its deployment supplies is given the scenario's
//! `deployment`, the JSON a configuration file holds, through the reader its build
//! wrote ([`deployment_of`]).

pub mod child_mesh;
// docs/adr/0165: the checks of the machine that keeps a router's table, a
// machine of the Rust lane alone that no scenario replays.
pub mod graph;
pub mod hosts;
pub mod integration;
pub mod machines;
#[cfg(target_arch = "wasm32")]
pub mod wasm;

use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::{Engine, StatePolicy};
use serde_json::Value;

/// How many rounds a host gives a machine that needs `tick` after an event
/// before it reads the machine back. The engine reports no point at which it has
/// settled, so a host runs rounds: a child session takes an event the parent
/// forwarded in one round and its end reaches the parent in the next, which is
/// two for each level of child. Five is what the other backends' suites give a
/// machine, and a round that finds nothing to do changes nothing.
const SETTLE_TICKS: usize = 5;

/// Give the machine the rounds it needs before it is read back. The generator
/// says which call a machine needs: `step` drains the queues and nothing else,
/// and a machine with a delayed send or a child session is driven by `tick`,
/// which also runs those.
fn settle<P: StatePolicy>(engine: &mut Engine<P>) {
    if P::NEEDS_EVENT_SCHEDULER {
        for _ in 0..SETTLE_TICKS {
            engine.tick();
        }
    } else {
        engine.step();
    }
}

/// Replay `scenario` against `engine`, reading the machine back with
/// `save` after every step. An event name no event of the machine matches
/// fails the replay: the engine drops one silently, which would otherwise
/// pass a misspelt step without running it — unless the step says it expects
/// the drop (`"dropped": true`), which is then what is held. A name matches an
/// event of the machine as the engine delivers it
/// ([`StatePolicy::resolve_event_by_name`], §scxml-3.12.1): the document need
/// not write it.
///
/// A mismatch panics with the step and what differed: a test fails on it, and
/// on a target where a panic stops the module the message is what says why.
pub fn replay<P: StatePolicy>(
    engine: Engine<P>,
    save: impl Fn(&Engine<P>) -> SavedState,
    scenario: &str,
) {
    replay_recording(Box::new(engine), save, Hosts::none(), scenario);
}

/// [`replay`] for a machine whose `<sce:action>`s go to a host that records them.
///
/// `host_calls` answers what the machine asked of its host since the last time
/// it was asked, oldest first, each as the scenario writes it
/// (`{"action": "showAttempts", "args": [0, false]}`, the arguments in the order
/// the document gives them). A step's `expect.host_calls` holds the calls made in
/// THAT step, the machine's start included in the first, and a step that states
/// none is not judged on them: they are not carried into the next step.
pub fn replay_with_host<P: StatePolicy>(
    engine: Engine<P>,
    save: impl Fn(&Engine<P>) -> SavedState,
    host_calls: impl FnMut(&Engine<P>) -> Vec<Value>,
    scenario: &str,
) {
    replay_recording(
        Box::new(engine),
        save,
        Hosts::none().host_calls(host_calls),
        scenario,
    );
}

/// [`replay`] for a machine whose host is read through [`Hosts`]: its own, its
/// children's, or both. The machine is handed in the box it was built in
/// (`Engine::new_boxed_with`, docs/adr/0175, D6), and a step that restores it
/// takes the box its restorer builds, so no copy of it is made on the stack.
pub fn replay_with_hosts<P: StatePolicy>(
    engine: Box<Engine<P>>,
    save: impl Fn(&Engine<P>) -> SavedState,
    hosts: Hosts<'_, P>,
    scenario: &str,
) {
    replay_recording(engine, save, hosts, scenario);
}

/// What a driver offers to read of the hosts a machine acts through, and how it
/// builds the machine again from a saved state. A step that states what a host
/// was asked needs the driver to have a reader for it, and one that restores the
/// machine needs it to restore; a driver with none FAILS that step: a step that
/// judged nothing would pass.
pub struct Hosts<'a, P: StatePolicy> {
    host_calls: Option<HostCallsReader<'a, P>>,
    child_hosts: Option<ChildHostsReader<'a>>,
    inputs: Option<InputWriter<'a, P>>,
    restore: Option<Restorer<'a, P>>,
}

/// Reads what the machine asked of its own host since it was last asked.
type HostCallsReader<'a, P> = Box<dyn FnMut(&Engine<P>) -> Vec<Value> + 'a>;

/// Reads the child hosts the machine's host was asked for since it was last asked.
type ChildHostsReader<'a> = Box<dyn FnMut() -> Vec<Value> + 'a>;

/// Builds the machine again from a saved state, as its driver built it first, in
/// a box of its own.
type Restorer<'a, P> = Box<dyn FnMut(&SavedState) -> Box<Engine<P>> + 'a>;

/// Writes what the machine's host holds for the input of a name, the value as the
/// scenario states it (docs/adr/0172, D4).
type InputWriter<'a, P> = Box<dyn FnMut(&Engine<P>, &str, &Value) + 'a>;

impl<'a, P: StatePolicy> Hosts<'a, P> {
    /// A machine whose hosts record nothing.
    pub fn none() -> Self {
        Self {
            host_calls: None,
            child_hosts: None,
            inputs: None,
            restore: None,
        }
    }

    /// The machine a saved state restores (docs/adr/0045): built as the driver
    /// built it first, its host included, and restored from the state, in a box
    /// (`restore_boxed`, docs/adr/0175, D6). What a step that `restore`s takes
    /// in place of the machine it saved.
    pub fn restorer(mut self, restore: impl FnMut(&SavedState) -> Box<Engine<P>> + 'a) -> Self {
        self.restore = Some(Box::new(restore));
        self
    }

    /// What the machine asked of its own host since it was last asked, oldest
    /// first, each as a scenario's `host_calls` writes it.
    pub fn host_calls(mut self, read: impl FnMut(&Engine<P>) -> Vec<Value> + 'a) -> Self {
        self.host_calls = Some(Box::new(read));
        self
    }

    /// The child hosts the machine's host was asked for since it was last asked,
    /// and what the children asked of them, as a scenario's `child_hosts` writes
    /// them ([`hosts::ChildHosts::take`]). A child's host is owned by the child, so
    /// the reader holds a handle of its own to what they recorded.
    pub fn child_hosts(mut self, read: impl FnMut() -> Vec<Value> + 'a) -> Self {
        self.child_hosts = Some(Box::new(read));
        self
    }

    /// What the machine's host holds for each of its inputs (docs/adr/0172, D4): the
    /// host's own word, which it writes while the machine holds it and with no call
    /// into the machine, and which the machine reads from the next turn it opens on.
    /// A scenario states the values as the start finds them and as a step changes
    /// them, each by the input's name.
    pub fn inputs(mut self, write: impl FnMut(&Engine<P>, &str, &Value) + 'a) -> Self {
        self.inputs = Some(Box::new(write));
        self
    }
}

/// Hand the machine's host the value of each input `inputs` names, `at` saying
/// where the scenario states them. A driver that gives its host no inputs fails
/// here: a scenario that sets one describes a machine the driver would not run.
fn give_inputs<P: StatePolicy>(
    hosts: &mut Hosts<'_, P>,
    engine: &Engine<P>,
    inputs: &Value,
    at: &str,
) {
    let inputs = inputs
        .as_object()
        .unwrap_or_else(|| panic!("{at}: `inputs` is an object of each input's value"));
    let write = hosts.inputs.as_mut().unwrap_or_else(|| {
        panic!("{at}: this driver gives its machine's host no inputs, so it cannot replay a scenario that sets one")
    });
    for (name, value) in inputs {
        write(engine, name.as_str(), value);
    }
}

/// What the machine and its children sent their Mesh peers, oldest first.
type Sent = std::sync::Arc<std::sync::Mutex<Vec<Value>>>;

/// The registrations a replay makes on the machine it drives, as a host makes
/// them on a machine it starts: on the first machine, and again on one a step
/// restored, which a host is handed without them. A machine that is not
/// `routed` is of a host that attached no link (docs/adr/0046, section 4): it is
/// given no router and no factory for its children, so every send to a peer is
/// refused where it is made.
fn register<P: StatePolicy>(
    engine: &mut Engine<P>,
    sent: &Sent,
    children: &child_mesh::Children,
    routed: bool,
) {
    if !routed {
        return;
    }
    // What the machine sends a Mesh peer (`<send target="#name">`) reaches its host
    // through the router the host registers, and a machine with no router has the
    // send refused as error.execution. A replay is every machine's host, so it
    // registers one that only writes the send down: the peer is not there, and what
    // a scenario holds a step to is that the machine asked for the send.
    let log = std::sync::Arc::clone(sent);
    engine.register_mesh_router(move |request| {
        let mut send = serde_json::Map::new();
        send.insert("target".into(), Value::String(request.target));
        send.insert("event".into(), Value::String(request.event_name));
        if !request.event_data.is_empty() {
            send.insert(
                "data".into(),
                serde_json::from_str(&request.event_data).expect("the data of a send is JSON"),
            );
        }
        log.lock()
            .expect("the list of what was sent is never left mid-update")
            .push(Value::Object(send));
        Vec::new()
    });
    // A child session the machine starts is given a router of its own by the
    // factory its host registers (SCE_MESH.md, Child Sessions in Mesh), never
    // the machine's: what a child sends is written into the same list, told by
    // the invoke that started it and the start, and a step's `invoke` hands its
    // event to the child through it.
    engine.register_child_mesh_routers(children.factory());
}

fn replay_recording<P: StatePolicy>(
    mut engine: Box<Engine<P>>,
    save: impl Fn(&Engine<P>) -> SavedState,
    mut hosts: Hosts<'_, P>,
    scenario: &str,
) {
    let scenario = scenario_value(scenario);
    let steps = scenario["steps"].as_array().expect("steps");
    assert!(!steps.is_empty(), "a scenario with no steps judges nothing");
    // A scenario that says `"router": false` is of a machine whose host attached no
    // link (docs/adr/0046, section 4).
    let routed = scenario.get("router").and_then(Value::as_bool) != Some(false);
    let sent: Sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let children = child_mesh::Children::new(std::sync::Arc::clone(&sent));
    register(&mut engine, &sent, &children, routed);
    // docs/adr/0172, D4: what the host holds for each input as the machine starts,
    // which the start's turn reads.
    if let Some(inputs) = scenario.get("inputs") {
        give_inputs(&mut hosts, &engine, inputs, "the scenario");
    }
    engine.initialize().expect("the machine starts");
    // A machine that starts a child session in its first state has that child
    // running, and maybe ended, before any event arrives; it is read as the
    // events leave it, after the rounds that take.
    if P::NEEDS_EVENT_SCHEDULER {
        settle(&mut engine);
    }
    for (n, step) in steps.iter().enumerate() {
        // A step that restores (docs/adr/0045): the machine is saved, discarded and
        // restored from the text before the step's event or time, and the step
        // drives the restored one, made the registrations a host makes.
        if step.get("restore").and_then(Value::as_bool) == Some(true) {
            // What a host recorded is the host's own, and a restored machine is
            // built with a host of its own, which records from nothing: a reader
            // of the first host's record would read the wrong one, so a machine
            // read through its hosts is not restored here, and says so.
            assert!(
                hosts.host_calls.is_none() && hosts.child_hosts.is_none() && hosts.inputs.is_none(),
                "step {n}: a machine whose hosts' records a step reads, or whose host a step gives \
                 inputs, is not restored by this driver"
            );
            let restore = hosts.restore.as_mut().unwrap_or_else(|| {
                panic!("step {n}: this driver cannot restore its machine, so it cannot replay a step that restores")
            });
            let text = save(&engine).to_json();
            let saved = SavedState::from_json(&text)
                .unwrap_or_else(|refusal| panic!("step {n}: the saved text reads back: {refusal}"));
            engine = restore(&saved);
            // The factory is asked for the resumed children's routers as it is
            // registered: those are the sessions that were running, not starts.
            children.resuming(|| register(&mut engine, &sent, &children, routed));
        }
        // docs/adr/0172, D4: what the host holds for an input from this step on, set
        // before the step's time or event, so the turns the step opens read it.
        if let Some(inputs) = step.get("inputs") {
            give_inputs(&mut hosts, &engine, inputs, &format!("step {n}"));
        }
        // A step that moves the machine's time on, for a scenario of a delayed
        // send: the engine is handed a manual clock by its caller, so the wait
        // is the one the step names and not the one the test happened to take.
        if let Some(us) = step_wait_us(step, &format!("step {n}")) {
            engine.advance_time_us(us);
        }
        if let Some(event) = step.get("event").and_then(Value::as_str) {
            let data = step.get("data").map(Value::to_string).unwrap_or_default();
            match step.get("invoke").and_then(Value::as_str) {
                // A peer's event for the running child of that invoke, handed to
                // the router the child was given; its parent applies it when it
                // next drives the child. The child's events are not the
                // machine's, so the machine is not asked whether it matches.
                Some(path) => assert!(
                    children.deliver(path, event, &data),
                    "step {n}: no child of `{path}` is running to be sent `{event}`"
                ),
                None => {
                    let dropped = step.get("dropped").and_then(Value::as_bool) == Some(true);
                    assert_eq!(
                        P::resolve_event_by_name(event).is_none(),
                        dropped,
                        "step {n}: the machine's events {} `{event}`",
                        if dropped { "match" } else { "do not match" }
                    );
                    engine.raise_external_by_name(event, &data);
                }
            }
            settle(&mut engine);
        }
        let expect = &step["expect"];
        let note = step.get("note").and_then(Value::as_str).unwrap_or("");
        // What the machine asked of its host in this step. Read on every step so
        // that a step which states nothing does not hand its calls to the next.
        let asked = hosts.host_calls.as_mut().map(|read| read(&engine));
        match (expect.get("host_calls"), asked) {
            (Some(want), Some(got)) => assert_eq!(
                &Value::Array(got),
                want,
                "step {n} ({note}): what the machine asked of its host"
            ),
            (Some(_), None) => panic!(
                "step {n} ({note}): this driver records no host calls, so it cannot hold a step to them"
            ),
            (None, _) => {}
        }
        // The child hosts the machine's host was asked for in this step, and what
        // each child asked of its host, read and held the same way.
        let children = hosts.child_hosts.as_mut().map(|read| read());
        match (expect.get("child_hosts"), children) {
            (Some(want), Some(got)) => assert_eq!(
                &Value::Array(got),
                want,
                "step {n} ({note}): the child hosts the machine's host was asked for, and what their children asked of them"
            ),
            (Some(_), None) => panic!(
                "step {n} ({note}): this driver records no child hosts, so it cannot hold a step to them"
            ),
            (None, _) => {}
        }
        // What the machine sent its peers in this step, taken on every step for the
        // same reason.
        let sends = std::mem::take(
            &mut *sent
                .lock()
                .expect("the list of what was sent is never left mid-update"),
        );
        if let Some(want) = expect.get("sent") {
            assert_eq!(
                &Value::Array(sends),
                want,
                "step {n} ({note}): what the machine sent its peers"
            );
        }
        // A machine that ended in a top-level <final> has no saved state to
        // read — the save refuses one — so what a scenario can say of it is
        // that it ended, and that is the whole of the step.
        if expect.get("ended").and_then(Value::as_bool) == Some(true) {
            assert!(
                expect.get("state").is_none() && expect.get("variables").is_none(),
                "step {n} ({note}): an ended machine has no state or variables to read"
            );
            assert!(
                engine.is_in_final_state(),
                "step {n} ({note}): the machine ended in a top-level <final>"
            );
            // The data its <donedata> left for the invoking parent, as the
            // JSON the done event carries; compared as a value, so the order
            // the pairs were written in is not part of the answer.
            if let Some(want) = expect.get("donedata") {
                let got: Value = serde_json::from_str(engine.donedata_at_final())
                    .expect("the data of a done event is JSON");
                assert_eq!(
                    &got, want,
                    "step {n} ({note}): the data the final's done event carries"
                );
            }
            continue;
        }
        let saved: Value =
            serde_json::from_str(&save(&engine).to_json()).expect("a saved state is JSON");
        if let Some(state) = expect.get("state") {
            assert_eq!(
                &saved["current"], state,
                "step {n} ({note}): the current state"
            );
        }
        // Every active state, a compound or a parallel one with the atomic ones
        // below it. A set: the order the machine lists them in is not part of the
        // answer.
        if let Some(want) = expect.get("configuration") {
            assert_eq!(
                id_set(&saved["configuration"]),
                id_set(want),
                "step {n} ({note}): the active states"
            );
        }
        if let Some(variables) = expect.get("variables").and_then(Value::as_object) {
            for (name, want) in variables {
                let got = &saved["variables"][name];
                assert!(
                    holds(got, want),
                    "step {n} ({note}): variable `{name}` is {got}, not {want}"
                );
            }
        }
    }
}

/// The microseconds `step` moves its machine's clock on by, or `None` for a step
/// that moves no time: its `advance_us`, or its `advance_ms` a thousand to one,
/// held at the largest count (docs/adr/0134). A step states its wait once, so one
/// that states both members fails the replay, named by `at`.
pub fn step_wait_us(step: &Value, at: &str) -> Option<u64> {
    let ms = step.get("advance_ms").and_then(Value::as_u64);
    let us = step.get("advance_us").and_then(Value::as_u64);
    assert!(
        ms.is_none() || us.is_none(),
        "{at}: the step states its wait twice, as `advance_ms` and as `advance_us`"
    );
    us.or_else(|| ms.map(|ms| ms.saturating_mul(1_000)))
}

/// The scenario `text` as a driver replays it: every byte string it states outside
/// its `deployment` ([`bytes_as_wire`]) written as the machine's wire writes one.
/// The `deployment` is the text of a configuration, which spells a byte string as
/// a configuration file does, and is handed to the machine's reader as it is.
pub fn scenario_value(text: &str) -> Value {
    match serde_json::from_str(text).expect("a scenario is JSON") {
        Value::Object(members) => Value::Object(
            members
                .into_iter()
                .map(|(key, member)| {
                    let member = if key == "deployment" {
                        member
                    } else {
                        bytes_as_wire(member)
                    };
                    (key, member)
                })
                .collect(),
        ),
        other => bytes_as_wire(other),
    }
}

/// `value` with every byte string in it, an object whose one member is `hex` and
/// holds two hexadecimal digits a byte, either case, written as the machine's wire
/// writes one: the text of its bytes, each byte the character of that code point.
/// Digits that are not two a byte fail the replay: `sce-codegen scenarios` refuses
/// the scenario (`bytes-hex`), and a replay that passed the object on would hold
/// the machine to a value nobody meant.
pub fn bytes_as_wire(value: Value) -> Value {
    match value {
        Value::Object(members) if members.len() == 1 && members.contains_key("hex") => {
            let digits = members["hex"]
                .as_str()
                .expect("a byte string's `hex` is a text of hexadecimal digits");
            Value::String(wire_text(digits))
        }
        Value::Object(members) => Value::Object(
            members
                .into_iter()
                .map(|(key, member)| (key, bytes_as_wire(member)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(bytes_as_wire).collect()),
        other => other,
    }
}

/// The wire's text of the bytes `digits` writes, two hexadecimal digits a byte.
fn wire_text(digits: &str) -> String {
    let (pairs, rest) = digits.as_bytes().as_chunks::<2>();
    assert!(
        rest.is_empty(),
        "a byte string's `hex` is two digits a byte, and `{digits}` is an odd number of digits"
    );
    pairs
        .iter()
        .map(|&[high, low]| {
            let digit = |byte: u8| char::from(byte).to_digit(16);
            let code = digit(high)
                .zip(digit(low))
                .map(|(high, low)| high * 16 + low)
                .unwrap_or_else(|| panic!("`{digits}` holds a pair that is no hexadecimal byte"));
            char::from_u32(code).expect("a byte is a code point")
        })
        .collect()
}

/// The values a machine's deployment supplies, read from the scenario `text`'s
/// `deployment` by `read`, the reader the machine's build wrote
/// (`<Machine>Deployment::read`), as a host reads a configuration file: a
/// `deployment` the reader refuses fails the replay with the refusal, and a
/// scenario that gives none fails it too.
pub fn deployment_of<D, R: core::fmt::Debug>(
    text: &str,
    read: impl FnOnce(&str) -> Result<D, R>,
) -> D {
    supplied(text, Supplier::Deployment, read)
}

/// Fails the replay when the scenario `text` gives a `deployment`: the machine is
/// built from none, so the values would be read by nothing.
pub fn no_deployment(text: &str) {
    supplied_to_none(text, Supplier::Deployment);
}

/// The values a machine reads when it is opened (docs/adr/0206, D3), read from
/// the scenario `text`'s `open` by `read`, the reader the machine's build wrote
/// (`<Machine>Open::read`): an `open` the reader refuses fails the replay with
/// the refusal, and a scenario that gives none fails it too. The range of each
/// value is held where the machine is opened, which the row does with them.
pub fn open_of<O, R: core::fmt::Debug>(text: &str, read: impl FnOnce(&str) -> Result<O, R>) -> O {
    supplied(text, Supplier::Open, read)
}

/// Fails the replay when the scenario `text` gives an `open`: the machine
/// declares no value it is opened with, so the values would be read by nothing.
pub fn no_open(text: &str) {
    supplied_to_none(text, Supplier::Open);
}

/// Who gives a machine values from outside its document, each under the member
/// of a scenario that states them: its deployment (docs/adr/0109, D12), as a
/// configuration file, and its opener (docs/adr/0206, D3), once, where it is
/// opened.
#[derive(Clone, Copy)]
enum Supplier {
    Deployment,
    Open,
}

impl Supplier {
    /// The scenario's member that states the values.
    fn member(self) -> &'static str {
        match self {
            Self::Deployment => "deployment",
            Self::Open => "open",
        }
    }

    /// Who gives them, as a reader of a replay's failure is told.
    fn giver(self) -> &'static str {
        match self {
            Self::Deployment => "its deployment supplies",
            Self::Open => "it is opened with",
        }
    }
}

/// The values `supplier` gives, read from the scenario `text`'s member of them
/// by `read`, handed the member's JSON text as a host would hand it a file of
/// them. A member the reader refuses, and a scenario that gives none, fail the
/// replay.
fn supplied<V, R: core::fmt::Debug>(
    text: &str,
    supplier: Supplier,
    read: impl FnOnce(&str) -> Result<V, R>,
) -> V {
    let (member, giver) = (supplier.member(), supplier.giver());
    let scenario: Value = serde_json::from_str(text).expect("a scenario is JSON");
    let given = scenario.get(member).unwrap_or_else(|| {
        panic!("the machine is built from the values {giver}, and the scenario gives no `{member}`")
    });
    read(&given.to_string())
        .unwrap_or_else(|refusal| panic!("the scenario's `{member}` is refused: {refusal:?}"))
}

/// Fails the replay when the scenario `text` gives the member `supplier` states
/// its values in, to a machine that declares none.
fn supplied_to_none(text: &str, supplier: Supplier) {
    let (member, giver) = (supplier.member(), supplier.giver());
    let scenario: Value = serde_json::from_str(text).expect("a scenario is JSON");
    assert!(
        scenario.get(member).is_none(),
        "the scenario gives `{member}`, and its machine declares no value {giver}"
    );
}

/// The state ids of a JSON array, as a set.
fn id_set(ids: &Value) -> std::collections::BTreeSet<&str> {
    ids.as_array()
        .expect("a configuration is an array of state ids")
        .iter()
        .map(|id| id.as_str().expect("a state id is text"))
        .collect()
}

/// Whether a saved value is the scenario's. The saved state writes a 64-bit
/// integer as its decimal text (a JSON number past 2^53 is not exact
/// everywhere), so an expected number matches that text of the same
/// integer; everything else must be equal as written.
fn holds(got: &Value, want: &Value) -> bool {
    match (got, want) {
        (Value::String(text), Value::Number(n)) => {
            (n.is_i64() || n.is_u64()) && *text == n.to_string()
        }
        _ => got == want,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A byte string is handed to the machine as the wire's text of its bytes, read
    /// in either case, wherever the scenario states one; a text, and a record of more
    /// than one member, stay as they are; and the `deployment` is a configuration's
    /// text, left as the file would hold it.
    #[test]
    fn a_byte_string_is_read_as_the_wire_writes_it_and_the_deployment_is_not() {
        let text = r#"{"machine": "m", "inputs": {"seed": {"hex": "0A"}},
            "deployment": {"key": {"hex": "00"}},
            "steps": [{"event": "e", "data": {"frame": {"hex": "00ff41"}, "label": "hex",
                       "pair": {"hex": "00", "more": 1}},
                       "expect": {"variables": {"frames": [{"hex": ""}, {"hex": "E9"}]}}}]}"#;
        assert_eq!(
            scenario_value(text),
            json!({"machine": "m", "inputs": {"seed": "\n"},
                   "deployment": {"key": {"hex": "00"}},
                   "steps": [{"event": "e", "data": {"frame": "\u{0}\u{ff}A", "label": "hex",
                              "pair": {"hex": "00", "more": 1}},
                              "expect": {"variables": {"frames": ["", "\u{e9}"]}}}]})
        );
    }

    /// A step's wait is its microseconds whichever member states it: `advance_us`
    /// as written, `advance_ms` a thousand to one and held at the largest count,
    /// and none for a step that moves no time.
    #[test]
    fn a_wait_is_read_as_microseconds_from_either_member() {
        assert_eq!(
            step_wait_us(&json!({"advance_us": 199_999}), "s"),
            Some(199_999)
        );
        assert_eq!(step_wait_us(&json!({"advance_ms": 5}), "s"), Some(5_000));
        assert_eq!(
            step_wait_us(&json!({"advance_ms": u64::MAX}), "s"),
            Some(u64::MAX)
        );
        assert_eq!(step_wait_us(&json!({"event": "go"}), "s"), None);
    }

    #[test]
    #[should_panic(expected = "step 3: the step states its wait twice")]
    fn a_wait_stated_in_both_units_fails_the_replay() {
        step_wait_us(&json!({"advance_ms": 1, "advance_us": 1_000}), "step 3");
    }

    #[test]
    #[should_panic(expected = "an odd number of digits")]
    fn an_odd_number_of_digits_fails_the_replay() {
        bytes_as_wire(json!({"hex": "abc"}));
    }

    #[test]
    #[should_panic(expected = "no hexadecimal byte")]
    fn a_pair_that_is_no_hexadecimal_byte_fails_the_replay() {
        bytes_as_wire(json!({"hex": "0g"}));
    }

    /// A machine built from its deployment's values is given the scenario's
    /// `deployment` as the text a configuration file holds, and a scenario that
    /// gives none, or gives one a machine reads nothing of, fails the replay.
    #[test]
    fn the_deployment_is_handed_to_the_reader_as_a_configuration_text() {
        let read = |text: &str| -> Result<String, ()> { Ok(text.to_string()) };
        let given = r#"{"machine": "m", "deployment": {"hosts": ["a"]}, "steps": []}"#;
        assert_eq!(deployment_of(given, read), r#"{"hosts":["a"]}"#);
        no_deployment(r#"{"machine": "m", "steps": []}"#);
        let none = std::panic::catch_unwind(|| deployment_of(r#"{"steps": []}"#, read));
        assert!(
            none.is_err(),
            "a scenario that gives no deployment builds nothing"
        );
        let refused = std::panic::catch_unwind(|| {
            deployment_of(given, |_: &str| -> Result<(), &str> { Err("too many") })
        });
        assert!(
            refused.is_err(),
            "a deployment the reader refuses fails the replay"
        );
        let unread = std::panic::catch_unwind(|| no_deployment(given));
        assert!(
            unread.is_err(),
            "a deployment nothing reads fails the replay"
        );
    }

    /// A machine opened with values is given the scenario's `open` as the text
    /// its opener reads them from, apart from a `deployment` the same scenario
    /// gives; and a scenario that gives none, or gives one a machine reads
    /// nothing of, fails the replay (docs/adr/0206, D3).
    #[test]
    fn the_open_is_handed_to_the_reader_apart_from_the_deployment() {
        let read = |text: &str| -> Result<String, ()> { Ok(text.to_string()) };
        let given = r#"{"machine": "m", "open": {"rooms": 3}, "deployment": {"hosts": ["a"]},
            "steps": []}"#;
        assert_eq!(open_of(given, read), r#"{"rooms":3}"#);
        assert_eq!(deployment_of(given, read), r#"{"hosts":["a"]}"#);
        no_open(r#"{"machine": "m", "deployment": {"hosts": ["a"]}, "steps": []}"#);
        let none = std::panic::catch_unwind(|| {
            open_of(r#"{"deployment": {"hosts": ["a"]}, "steps": []}"#, read)
        });
        assert!(none.is_err(), "a scenario that gives no open opens nothing");
        let refused = std::panic::catch_unwind(|| {
            open_of(given, |_: &str| -> Result<(), &str> { Err("too many") })
        });
        assert!(
            refused.is_err(),
            "an open the reader refuses fails the replay"
        );
        let unread = std::panic::catch_unwind(|| no_open(given));
        assert!(unread.is_err(), "an open nothing reads fails the replay");
    }
}
