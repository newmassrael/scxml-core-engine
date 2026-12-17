// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A machine of the reactive class (docs/adr/0148) whose content is host calls is printed
// as one `match` on its state and the event it is told (docs/adr/0159, decision 3;
// docs/adr/0168, stage 1 and the note of 2026-12-17): a flat state-event table compiled
// to a `match`, the standard lowering of a flat Mealy machine. Each arm asks the guards of
// its candidates in order and takes the effect of the first that holds. Such a machine
// keeps no clock, no internal queue, no done data, no invocation and no configuration, so
// its run is `CompiledRun<State, Event>` and nothing more, and its printed body names
// nothing of the engine's turn: no macrostep, no queue, no main loop.
//
// The reading is made on the code the generator prints for Rust, hosted and bare-metal,
// with its whole-line comments left out and its whitespace removed, so that it does not
// depend on how the code is laid out. A document that takes an eventless transition is
// read beside it as the control: its printed body completes Appendix D's macrostep, and
// the same reading finds that, so the reading is one that can fail.

use std::path::PathBuf;
use std::process::Command;

use regex::Regex;

/// The machine's name: the file stem, from which the generator names its types.
const STEM: &str = "lamp";

/// The names a printed body would call or keep if it ran any part of the engine's turn:
/// the engine and its main loop, the macrostep and its queue, the clock of a turn, the
/// main loop of a machine that invokes, and the configuration of a machine with a
/// `<parallel>` or a `<history>`.
const TURN: &[&str] = &[
    "Engine",
    "run_turn",
    "MainLoop",
    "::engine::",
    "helpers::",
    "sce_complete_macrostep",
    "sce_run_loop",
    "sce_take",
    "sce_open_turn",
    "sce_tick",
    "take_internal",
    "begin_macrostep",
    "count_microstep",
    "CompiledQueue",
    "CompiledClock",
    "CompiledInvokes",
    "Configured",
    "Enabled",
];

/// A machine of three states shaped as a downstream consumer's reactive machines are:
/// every effect is an `<sce:action>` call, no transition is eventless, nothing is raised,
/// sent or invoked, and the one `<final>` is a child of the `<scxml>` element. Two of its
/// states take events, and the `<final>` takes none.
fn reactive() -> String {
    document("")
}

/// The control: the same machine with one more state, left at once by an eventless
/// transition, so that its document completes a macrostep (docs/adr/0168, stage 2,
/// step 3) and leaves the reactive class.
fn with_eventless() -> String {
    document(
        r#"
    <transition event="flicker" target="flickering"/>
  </state>
  <state id="flickering">
    <transition target="on"/>"#,
    )
}

/// The document, with `more` written at the end of the state `on`.
fn document(more: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" name="{STEM}" initial="off" datamodel="null">
  <state id="off">
    <onentry>
      <sce:action name="dark" effect="notice"/>
    </onentry>
    <transition event="press" target="on">
      <sce:action name="click" effect="notice"/>
    </transition>
  </state>
  <state id="on">
    <transition event="press" target="off"/>
    <transition event="fail" target="broken">
      <sce:action name="report" effect="notice"/>
    </transition>{more}
  </state>
  <final id="broken"/>
</scxml>
"#
    )
}

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent dir")
        .to_path_buf()
}

/// The Rust source the generator prints for `document`, with the flags `extra` beside
/// `-l rust`.
fn generate(document: &str, extra: &[&str]) -> String {
    let dir = tempfile::tempdir().expect("tempdir");
    let doc = dir.path().join(format!("{STEM}.scxml"));
    std::fs::write(&doc, document).expect("write the document");
    let out = dir.path().join("out");
    let output = Command::new(sce_codegen_bin())
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "rust"])
        .args(extra)
        .arg("-o")
        .arg(&out)
        .arg(&doc)
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "generate -l rust {extra:?} failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let machine = out.join(format!("{STEM}_sm.rs"));
    std::fs::read_to_string(&machine).unwrap_or_else(|e| panic!("read {}: {e}", machine.display()))
}

/// The code of `source`: its whole-line comments left out and every whitespace removed.
fn code(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// The machine printed as its own transition body: the code from its struct to the
/// `Deref` that hands a host its run.
fn compiled_part(code: &str) -> &str {
    let start = code
        .find("pubstructLampCompiled")
        .expect("the machine is printed as its own transition body");
    let end = start
        + code[start..]
            .find("::core::ops::DerefforLampCompiled")
            .expect("the printed machine hands a host its run");
    &code[start..end]
}

/// The body of the first function of `code` whose head starts with `head`: what lies
/// between the brace that opens it and the brace that closes it.
fn body<'c>(code: &'c str, head: &str) -> &'c str {
    let at = code
        .find(head)
        .unwrap_or_else(|| panic!("no `{head}` in the printed machine"));
    let open = at + code[at..].find('{').expect("a function has a body");
    let mut depth = 0usize;
    for (offset, c) in code[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &code[open + 1..open + offset];
                }
            }
            _ => {}
        }
    }
    panic!("the body of `{head}` is not closed")
}

/// The methods `body` calls on the machine, its run and its policy, in order.
fn calls(body: &str) -> Vec<String> {
    Regex::new(r"self\.((?:run\.|policy\.)?[A-Za-z_][A-Za-z0-9_]*)\(")
        .expect("the pattern of a call")
        .captures_iter(body)
        .map(|call| call[1].to_string())
        .collect()
}

/// The calls of a selection that are not its own: anything but reading the state, a
/// guard, telling the observer, an effect and counting an event no transition takes.
fn not_the_selections_own(select: &str) -> Vec<String> {
    calls(select)
        .into_iter()
        .filter(|callee| !is_the_selections_own(callee))
        .collect()
}

/// Whether `callee` is one a selection calls of its own.
fn is_the_selections_own(callee: &str) -> bool {
    matches!(
        callee,
        "run.get_current_state" | "run.observe" | "run.untaken"
    ) || callee.starts_with("policy.sce_guard_")
        || callee.starts_with("sce_effect_")
}

/// The names of `TURN` that `part` holds.
fn turn_named(part: &str) -> Vec<&'static str> {
    TURN.iter()
        .copied()
        .filter(|name| part.contains(name))
        .collect()
}

/// The form constant of a machine printed as its own transition body.
const COMPILED_FORM: &str =
    "pubconstLAMP_FORM:::sce_rust_runtime::MachineForm=::sce_rust_runtime::MachineForm::Compiled;";

/// The run of a machine that keeps nothing but its state, its counts and its observer.
const BARE_RUN: &str = "run:::sce_rust_runtime::CompiledRun<LampState,LampEvent>,";

/// The assertion, where the machine is built, that its document takes the reactive turn.
fn reactive_class() -> Regex {
    Regex::new(
        r"constCLASS:\(\)=assert!\(<LampPolicy(?:<[^>]*>)?as::sce_rust_runtime::StatePolicy>::REACTIVE_TURN,",
    )
    .expect("the pattern of the class assertion")
}

#[test]
fn a_reactive_machine_is_printed_as_one_match_on_its_state_and_event() {
    for extra in [&[][..], &["--no-std"][..]] {
        let code = code(&generate(&reactive(), extra));
        assert!(
            code.contains(COMPILED_FORM),
            "{extra:?}: the machine a host names is not the compiled form"
        );
        let part = compiled_part(&code);
        assert!(
            part.contains(BARE_RUN),
            "{extra:?}: the run keeps more than its state and its counts"
        );
        assert!(
            reactive_class().is_match(part),
            "{extra:?}: the machine does not assert the reactive turn where it is built"
        );
        // `process_event` reaches the selection through the door, and nothing else.
        assert_eq!(
            calls(body(part, "pubfnprocess_event(")),
            ["sce_deliver"],
            "{extra:?}: `process_event` does more than deliver"
        );
        let deliver = calls(body(part, "fnsce_deliver"));
        assert!(
            deliver.iter().any(|callee| callee == "sce_select"),
            "{extra:?}: the delivery reaches no selection: {deliver:?}"
        );
        assert!(
            deliver.iter().all(|callee| {
                ["run.is_running", "run.refuse", "sce_select", "run.discard"]
                    .contains(&callee.as_str())
            }),
            "{extra:?}: the delivery calls more than the run's flag, its counts and the selection: {deliver:?}"
        );
        // The selection is one `match` on the state, each arm one `match` on the event:
        // `off` and `on` take events, and the `<final>` takes none.
        let select = body(part, "fnsce_select");
        assert_eq!(
            select.matches("matchself.run.get_current_state(){").count(),
            1,
            "{extra:?}: the selection is not one `match` on the state"
        );
        assert_eq!(
            select.matches("=>matchevent{").count(),
            2,
            "{extra:?}: the arms of the states that take events do not each match the event"
        );
        assert_eq!(
            not_the_selections_own(select),
            Vec::<String>::new(),
            "{extra:?}: the selection calls what is not its own"
        );
        assert_eq!(
            turn_named(part),
            Vec::<&str>::new(),
            "{extra:?}: the printed machine names a part of the engine's turn"
        );
    }
}

#[test]
fn a_machine_that_completes_a_macrostep_is_read_as_one_that_runs_more() {
    let code = code(&generate(&with_eventless(), &[]));
    assert!(
        code.contains(COMPILED_FORM),
        "the control is not printed as its own transition body, so it controls nothing"
    );
    let part = compiled_part(&code);
    assert!(
        !part.contains(BARE_RUN),
        "the run of a machine that completes a macrostep is read as keeping nothing more"
    );
    assert!(
        !reactive_class().is_match(part),
        "a machine that completes a macrostep is read as asserting the reactive turn"
    );
    let mut foreign = not_the_selections_own(body(part, "fnsce_select"));
    foreign.dedup();
    assert_eq!(
        foreign,
        ["run.count_microstep"],
        "the selection of a machine that completes a macrostep is read as calling only its own"
    );
    let named = turn_named(part);
    for name in ["sce_complete_macrostep", "CompiledQueue", "count_microstep"] {
        assert!(
            named.contains(&name),
            "the printed machine that completes a macrostep is not read as naming `{name}`: {named:?}"
        );
    }
}
