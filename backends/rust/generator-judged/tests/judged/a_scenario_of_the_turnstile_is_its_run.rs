// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Each scenario of the properties judge's turnstile, replayed by the Rust lane
// (docs/adr/0115, D15 and the converse of D8). A scenario is the run TLC gave
// of a violation or a witness, with the events its environment put on the
// external queue (`sce_gen_emit::run_trace`); this test gives the machine those
// events, on a manual clock, with its trace port on, and holds the run the port
// is told to be the scenario's, step for step (`sce_gen_formal::formal::replay`),
// and to the recorded run `<name>.rust.json` beside the scenario, which the
// same judge reads with the C11 lane's (sce-build/tests/a_scenario_is_the_run_of_every_lane.rs).
//
// The harness gives an input once the machine has taken every step it can,
// which is after the step the input names unless the model's environment put
// it on the queue in the middle of a macrostep. A macrostep that also sends to
// its own external queue after that point would take the two in another order
// here; the runs then part, which is a defect of this harness to settle, and
// not a verdict about the document. A delayed send comes due by the clock
// moving to the next deadline, which is the earliest, and that move makes every
// send of the deadline due at once, where the model's time may make them due
// one at a time with steps between: a `due` input that finds no send pending
// was given by the move before it, and gives nothing. Two sends of one deadline
// that the model makes due around another event, or a later deadline made due
// first, is a run no clock replays, and the runs part there.
//
// The scenarios are written by `sce-codegen formal properties --scenarios
// sce-build/tests/fixtures/formal_properties/scenarios`, and the paths the
// model gives as the turnstile's tests (docs/adr/0156, D16), replayed the same
// way, by `sce-codegen formal paths --suite
// sce-build/tests/fixtures/formal_properties/paths`. The same paths are
// replayed on the turnstile with one transition taken out
// (`turnstile_altered.scxml`), where each that takes it must part. Recording
// the lane's runs again, after a change that moves a run on purpose:
//   UPDATE_EXPECT=1 cargo test -p sce-rust-generator-judged a_scenario_of_the_turnstile_is_its_run

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sce_gen_emit::run_trace::{Input, InputKind, RunTrace as Scenario, Step};
use sce_gen_formal::formal::replay::{parting, SCENARIO_SUFFIX};
use sce_rust_runtime::trace_port::{RunTrace, TraceStep};
use sce_rust_runtime::{
    ChildMeshRouter, Engine, EventMetadata, EventType, HostInvokeEvent, HostInvokeResponse,
    HostSendRequest, HostSendResponse, IScriptEngine, MeshCall, SceClock, StatePolicy,
};

use turnstiles::turnstile_altered_sm::TurnstileAlteredPolicy;
use turnstiles::turnstile_sm::TurnstilePolicy;

/// The turnstile and its twin, which `build.rs` generates.
mod turnstiles {
    include!(concat!(env!("OUT_DIR"), "/turnstiles.rs"));
}

/// A directory of scenarios and of each lane's run of them: the turnstile's
/// `scenarios`, a property's, and `paths`, its suite of paths, and the
/// placard's `child_scenarios`.
pub(super) fn fixture_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../sce-build/tests/fixtures/formal_properties")
        .join(name)
}

fn script_engine() -> Arc<dyn IScriptEngine> {
    Arc::new(sce_rust_lua::LuaEngine::new())
}

/// Each scenario in the directory, by its name, in the order of the names.
fn scenarios(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{} cannot be read: {e}", dir.display()))
        .map(|entry| entry.expect("a directory entry").path())
        .filter_map(|path| {
            let name = path
                .file_name()?
                .to_str()?
                .strip_suffix(SCENARIO_SUFFIX)?
                .to_string();
            Some((name, path))
        })
        .collect();
    found.sort();
    found
}

/// The run the trace port is told when the turnstile is given `inputs`.
fn replay(name: &str, inputs: &[Input]) -> RunTrace {
    replay_on(TurnstilePolicy::new(script_engine()), name, inputs)
}

/// What waits for each running child a replay gave a router to, by the path of
/// the ids of the invokes that started it, joined by `/`, until its parent
/// takes it (docs/adr/0043). The replay of the scenarios every lane replays
/// has routers that write down what a child sends as well
/// (`sce_rust_scenarios::child_mesh`), in the package of every static
/// machine, which a test of one machine does not build.
#[derive(Clone, Default)]
struct Children(Arc<Mutex<BTreeMap<String, Vec<MeshCall>>>>);

impl Children {
    /// The router of the child of `path`, which runs from here on.
    fn router(&self, path: String) -> Box<dyn ChildMeshRouter> {
        self.waiting().insert(path.clone(), Vec::new());
        Box::new(ChildRouter {
            path,
            children: self.clone(),
        })
    }

    /// Hand `event` to the running child of `path`; `false` when none runs.
    fn deliver(&self, path: &str, event: &str, data: &str) -> bool {
        let mut waiting = self.waiting();
        let Some(calls) = waiting.get_mut(path) else {
            return false;
        };
        calls.push(MeshCall::Raise {
            name: event.to_string(),
            metadata: EventMetadata {
                data: data.to_string(),
                event_type: EventType::External,
                ..EventMetadata::default()
            },
        });
        true
    }

    fn waiting(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Vec<MeshCall>>> {
        self.0.lock().expect("the children are not poisoned")
    }
}

/// The router of one child: it hands over what waits for the child, and what
/// the child sends reaches nobody, as the model's sends to a peer leave it.
struct ChildRouter {
    path: String,
    children: Children,
}

impl ChildMeshRouter for ChildRouter {
    fn send(&mut self, _request: HostSendRequest) -> Vec<HostSendResponse> {
        Vec::new()
    }

    fn invoke(&mut self, _event: HostInvokeEvent) -> Option<HostInvokeResponse> {
        None
    }

    fn take_calls(&mut self) -> Vec<MeshCall> {
        self.children
            .waiting()
            .get_mut(&self.path)
            .map(std::mem::take)
            .unwrap_or_default()
    }

    fn detach(&mut self) {
        self.children.waiting().remove(&self.path);
    }

    fn child_router(&mut self, invoke: &str, _document: &str) -> Option<Box<dyn ChildMeshRouter>> {
        Some(self.children.router(format!("{}/{invoke}", self.path)))
    }
}

/// The run the trace port is told when the machine `policy` is of is given
/// `inputs`, each one that names a child by way of the child's router
/// (docs/adr/0261, D5).
pub(super) fn replay_on<P: StatePolicy>(policy: P, name: &str, inputs: &[Input]) -> RunTrace {
    let children = Children::default();
    let trace = Arc::new(Mutex::new(RunTrace::new()));
    let sink = Arc::clone(&trace);
    let mut engine = Engine::new(policy);
    engine.set_clock(SceClock::Manual(0));
    engine.set_trace_port(move |step: &TraceStep| {
        sink.lock().expect("the trace is not poisoned").push(step);
    });
    let routers = children.clone();
    engine.register_child_mesh_routers(move |invoke: &str, _document: &str| {
        Some(routers.router(invoke.to_string()))
    });
    engine
        .initialize()
        .expect("the machine's script session is established");
    for input in inputs {
        let told = trace
            .lock()
            .expect("the trace is not poisoned")
            .steps()
            .len();
        assert!(
            told >= input.after,
            "{name}: the machine took {told} steps, and the model {} before `{}` came",
            input.after,
            input.event
        );
        match input.kind {
            InputKind::Arrive => {
                // docs/adr/0156, D17: the event carries the data the scenario
                // gives it, one value in the saved form, the JSON its delivery
                // reads; one that carries none is given none.
                let data = input
                    .data
                    .as_ref()
                    .map_or_else(String::new, serde_json::Value::to_string);
                match &input.invoke {
                    None => {
                        engine.raise_external_by_name(&input.event, &data);
                    }
                    Some(path) => assert!(
                        children.deliver(path, &input.event, &data),
                        "{name}: no child of `{path}` is running to be sent `{}`",
                        input.event
                    ),
                }
                engine.tick();
            }
            InputKind::Due => {
                // None pending: the send came due with an earlier one of its
                // deadline, and the steps compared below say whether it did.
                if let Some(wait) = engine.time_until_next_scheduled_ms() {
                    engine.advance_time_ms(wait);
                }
            }
        }
    }
    drop(engine);
    Arc::try_unwrap(trace)
        .unwrap_or_else(|_| panic!("the port is dropped with the engine that held it"))
        .into_inner()
        .expect("the trace is not poisoned")
}

/// Hold `trace` to the recorded run at `path`, or record it again when
/// `UPDATE_EXPECT` is set.
fn holds_to_the_recorded_run(path: &Path, trace: &RunTrace) {
    let text = trace.to_json();
    if std::env::var_os("UPDATE_EXPECT").is_some() {
        std::fs::write(path, &text).expect("the recorded run is writable");
        return;
    }
    let recorded = std::fs::read_to_string(path).unwrap_or_else(|e| {
        panic!(
            "{} cannot be read ({e}): record it with `UPDATE_EXPECT=1 cargo test -p \
             sce-rust-generator-judged --test judged a_scenario`",
            path.display()
        )
    });
    assert_eq!(
        text,
        recorded,
        "the run of {} is not the recorded one the replay judge reads",
        path.display()
    );
}

/// Two sends of one deadline: the turnstile unlocked twice at the same moment
/// arms `relock` twice for the same deadline. The model makes them due one at
/// a time, a step apart, and one move of the clock makes both due; the run is
/// the same. Turns red if the harness reads the second `due` as asking for a
/// move of the clock of its own, which finds no send pending.
#[test]
fn two_sends_of_one_deadline_come_due_with_one_move_of_the_clock() {
    let step = |kind: &str, event: &str, fired: &str, exited: &str, entered: &str, at: &str| {
        format!(
            r#"{{"kind": "{kind}", "event": "{event}", "data": null, "fired": [{fired}], "exited": [{exited}], "entered": [{entered}], "configuration": ["{at}"], "datamodel": null, "called": []}}"#
        )
    };
    let fired = |source: &str, index: u32| format!(r#"{{"source": "{source}", "index": {index}}}"#);
    let steps = [
        r#"{"kind": "start", "entered": ["locked"], "configuration": ["locked"], "datamodel": null, "called": []}"#.to_string(),
        step(
            "external",
            "coin",
            &fired("locked", 0),
            r#""locked""#,
            r#""unlocked""#,
            "unlocked",
        ),
        step(
            "external",
            "push",
            &fired("unlocked", 1),
            r#""unlocked""#,
            r#""locked""#,
            "locked",
        ),
        step(
            "external",
            "coin",
            &fired("locked", 0),
            r#""locked""#,
            r#""unlocked""#,
            "unlocked",
        ),
        step(
            "external",
            "relock",
            &fired("unlocked", 2),
            r#""unlocked""#,
            r#""locked""#,
            "locked",
        ),
        step("external", "relock", "", "", "", "locked"),
    ];
    let text = format!(
        r#"{{"version": 3, "lane": "model", "steps": [{}], "inputs": [
            {{"kind": "arrive", "after": 1, "event": "coin", "data": null}},
            {{"kind": "arrive", "after": 2, "event": "push", "data": null}},
            {{"kind": "arrive", "after": 3, "event": "coin", "data": null}},
            {{"kind": "due", "after": 4, "event": "relock", "data": null}},
            {{"kind": "due", "after": 5, "event": "relock", "data": null}}]}}"#,
        steps.join(", ")
    );
    let scenario = Scenario::from_json(&text).expect("the scenario is a run trace");
    let trace = replay("two sends of one deadline", &scenario.inputs);
    let run = Scenario::from_json(&trace.to_json()).expect("the lane writes the run trace form");
    assert_eq!(parting(&scenario, &run), None);
}

/// Replay each scenario in `dir` by `replay` and hold the run to the model's
/// and to the recorded one; `writer` names how the scenarios are written.
pub(super) fn each_scenario_is_its_run(
    dir: &Path,
    writer: &str,
    replay: impl Fn(&str, &[Input]) -> RunTrace,
) {
    let found = scenarios(dir);
    assert!(
        !found.is_empty(),
        "{} holds no scenario: write them with `{writer}`",
        dir.display()
    );
    for (name, path) in found {
        let text = std::fs::read_to_string(&path).expect("the scenario is readable");
        let scenario = Scenario::from_json(&text)
            .unwrap_or_else(|e| panic!("{} is no scenario: {e}", path.display()));
        let trace = replay(&name, &scenario.inputs);
        let run =
            Scenario::from_json(&trace.to_json()).expect("the lane writes the run trace form");
        if let Some(parted) = parting(&scenario, &run) {
            panic!("{name}: the Rust lane's run is not the model's: {parted}");
        }
        holds_to_the_recorded_run(&dir.join(format!("{name}.rust.json")), &trace);
    }
}

#[test]
fn each_scenario_of_the_turnstile_is_its_run_on_the_rust_lane() {
    each_scenario_is_its_run(
        &fixture_dir("scenarios"),
        "sce-codegen formal properties --scenarios",
        replay,
    );
}

/// docs/adr/0156, D16: each path of the turnstile's suite, the model's own
/// test of it, is its run on this lane. Turns red if the suite is not
/// replayed here, which the every-lane judge refuses as a lane that replayed
/// none of it.
#[test]
fn each_path_of_the_turnstile_is_its_run_on_the_rust_lane() {
    each_scenario_is_its_run(
        &fixture_dir("paths"),
        "sce-codegen formal paths --suite",
        replay,
    );
}

/// Whether a step of `scenario` takes transition `index` of `source`.
fn takes(scenario: &Scenario, source: &str, index: u32) -> bool {
    scenario.steps.iter().any(|step| {
        let microstep = match step {
            Step::Eventless(microstep)
            | Step::Internal { microstep, .. }
            | Step::External { microstep, .. } => microstep,
            Step::Start { .. } | Step::Stop { .. } => return false,
        };
        microstep
            .fired
            .iter()
            .any(|fired| fired.source == source && fired.index == index)
    })
}

/// docs/adr/0156, D16: the paths are tests that find a fault. On the turnstile
/// with transition 1 of `unlocked` taken out (`turnstile_altered.scxml`, held
/// to the coverage judge's alteration by
/// sce-build/tests/a_scenario_is_the_run_of_every_lane.rs), the paths whose
/// run parts from the model's are exactly those that take that transition, and
/// there is one, since the suite takes every row. Turns red if the suite has no
/// path through the push, or if a path that takes it replays the same on a
/// machine without it.
#[test]
fn a_path_through_a_transition_taken_out_parts_on_the_rust_lane() {
    let dir = fixture_dir("paths");
    let found = scenarios(&dir);
    assert!(
        !found.is_empty(),
        "{} holds no path: write them with `sce-codegen formal paths --suite`",
        dir.display()
    );
    let mut taking = BTreeSet::new();
    let mut parting_paths = BTreeSet::new();
    for (name, path) in found {
        let text = std::fs::read_to_string(&path).expect("the path is readable");
        let scenario = Scenario::from_json(&text)
            .unwrap_or_else(|e| panic!("{} is no scenario: {e}", path.display()));
        if takes(&scenario, "unlocked", 1) {
            taking.insert(name.clone());
        }
        let trace = replay_on(
            TurnstileAlteredPolicy::new(script_engine()),
            &name,
            &scenario.inputs,
        );
        let run =
            Scenario::from_json(&trace.to_json()).expect("the lane writes the run trace form");
        if parting(&scenario, &run).is_some() {
            parting_paths.insert(name);
        }
    }
    assert!(
        !taking.is_empty(),
        "no path of the suite takes transition 1 of `unlocked`"
    );
    assert_eq!(parting_paths, taking);
}
