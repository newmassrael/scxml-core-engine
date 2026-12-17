// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a machine printed as its own transition body names for its delayed sends and for
// `In()` (docs/adr/0168, the amendment of 2026-12-17). A document none of whose sends is
// armed while it waits is printed with one instant for each slot, and its machine names
// nothing of the scheduler its engine keeps the same sends in: no type of it, no call of
// it and no id of a send. A document one of whose sends may be is printed with the
// scheduler and says which send keeps it. An `In()` of a document with no <parallel> and
// no <history> is printed as what it answers, so the machine asks no configuration, and
// a guard it settles is no guard.
//
// The reading is made on the code the generator prints for Rust, hosted and bare-metal,
// from the machine's form constant on, with its comments left out and its whitespace
// removed, so it does not depend on how the code is laid out; the engine's hooks, printed
// before it from the same document, name all that it must not. A run of the same documents
// beside their engine is backends/rust/tests/tests/a_compiled_machine_runs_as_its_engine_does.rs.

use std::path::PathBuf;
use std::process::Command;

use regex::Regex;

/// The calls and types by which a machine keeps a delayed send in the runtime's scheduler.
const SCHEDULED: &[&str] = &[
    "Scheduler",
    "ScheduledEvent",
    "schedule_event",
    "cancel_event",
    "pop_due",
];

/// The flags the generator is given beside `-l rust`: a hosted machine's and a bare-metal
/// one's.
const TARGETS: &[&[&str]] = &[&[], &["--no-std"]];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent dir")
        .to_path_buf()
}

/// The document `stem` of tests/integration/static_class.
fn fixture(stem: &str) -> String {
    let path = repo_root()
        .join("tests/integration/static_class")
        .join(format!("{stem}.scxml"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The Rust source the generator prints for `document`, named `stem`, with the flags
/// `extra`.
fn generate(stem: &str, document: &str, extra: &[&str]) -> String {
    let dir = tempfile::tempdir().expect("tempdir");
    let doc = dir.path().join(format!("{stem}.scxml"));
    std::fs::write(&doc, document).expect("write the document");
    let out = dir.path().join("out");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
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
        "generate -l rust {extra:?} of {stem} failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let machine = out.join(format!("{stem}_sm.rs"));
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

/// The code of the machine printed as its own transition body, its policy's functions
/// among it: what follows its form constant.
fn compiled(stem: &str, source: &str) -> String {
    let code = code(source);
    let form = format!(
        "pubconst{}_FORM:::sce_rust_runtime::MachineForm=::sce_rust_runtime::MachineForm::Compiled;",
        stem.to_uppercase()
    );
    let start = code
        .find(&form)
        .unwrap_or_else(|| panic!("{stem} is not printed as its own transition body"));
    code[start..].to_string()
}

/// The names of `SCHEDULED` that `code` holds.
fn scheduled(code: &str) -> Vec<&'static str> {
    SCHEDULED
        .iter()
        .copied()
        .filter(|name| code.contains(name))
        .collect()
}

/// The slot each `what` of `code` names, in the order printed.
fn slots(code: &str, what: &str) -> Vec<usize> {
    Regex::new(&format!(r"engine\.{what}\(([0-9]+)"))
        .expect("the pattern of a slot")
        .captures_iter(code)
        .map(|slot| slot[1].parse().expect("a slot is a number"))
        .collect()
}

#[test]
fn a_machine_whose_sends_never_wait_beside_themselves_names_no_scheduler() {
    for extra in TARGETS {
        let source = generate("due_slots", &fixture("due_slots"), extra);
        let machine = compiled("due_slots", &source);
        assert!(
            machine.contains("pubconstDUE_SLOTS_DUE_SLOTS:usize=3;"),
            "{extra:?}: four sends, two of which never wait together, are not in three slots"
        );
        assert!(
            machine.contains("::sce_rust_runtime::DueSlots<DUE_SLOTS_DUE_SLOTS>"),
            "{extra:?}: the run keeps no slots"
        );
        assert_eq!(
            scheduled(&machine),
            Vec::<&str>::new(),
            "{extra:?}: the printed machine names the scheduler"
        );
        for id in ["retire", "probe", "give_up", "rest"] {
            assert!(
                !machine.contains(&format!("\"{id}\"")),
                "{extra:?}: the printed machine keeps the id `{id}`"
            );
        }
        // Each `<send>` arms one slot and each `<cancel>` empties one: the engine's hooks,
        // printed from the same templates, do neither.
        let (armed, cancelled) = (slots(&machine, "arm_slot"), slots(&machine, "cancel_slot"));
        assert_eq!(armed.len(), 6, "{extra:?}: {armed:?}");
        assert_eq!(cancelled.len(), 6, "{extra:?}: {cancelled:?}");
        for slot in 0..3 {
            assert!(armed.contains(&slot), "{extra:?}: {armed:?}");
            assert!(cancelled.contains(&slot), "{extra:?}: {cancelled:?}");
        }
        let all = code(&source);
        assert_eq!(slots(&all, "arm_slot").len(), armed.len(), "{extra:?}");
        let hooks = scheduled(&all[..all.len() - machine.len()]);
        assert!(
            hooks.contains(&"schedule_event") && hooks.contains(&"cancel_event"),
            "{extra:?}: the engine's hooks of the same document are read as naming no scheduler, \
             so the reading above controls nothing: {hooks:?}"
        );
        // The slot two sends share sends the one that can wait in the machine's state.
        let due = &machine[machine
            .find("fnsce_due_event(")
            .expect("the machine says what a slot sends")..];
        let due = &due[..due.find("}fn").unwrap_or(due.len())];
        assert!(
            due.contains("DueSlotsState::Probing=>DueSlotsEvent::Probe,")
                || due.contains("DueSlotsState::Steady=>DueSlotsEvent::Rest,"),
            "{extra:?}: the shared slot does not choose its event by the state: {due}"
        );
    }
}

#[test]
fn a_machine_with_a_send_armed_while_it_waits_keeps_the_scheduler_and_says_which() {
    for extra in TARGETS {
        // A bare-metal machine's queue has a capacity, which this document declares none of.
        let document = fixture("settle_timer").replacen(
            r#"name="settle_timer""#,
            r#"name="settle_timer" sce:scheduler-capacity="4""#,
            1,
        );
        let source = generate("settle_timer", &document, extra);
        let machine = compiled("settle_timer", &source);
        assert!(
            scheduled(&machine).contains(&"pop_due"),
            "{extra:?}: the control takes nothing of the scheduler"
        );
        assert!(
            !machine.contains("DueSlots<"),
            "{extra:?}: a send that may wait twice is kept in a slot"
        );
        assert!(
            source.contains("Its delayed sends wait in the queue `Engine` keeps them in")
                && source.contains("may be armed while one is still waiting"),
            "{extra:?}: the printed machine does not say why it keeps the queue"
        );
    }
}

#[test]
fn in_is_printed_as_what_it_answers() {
    for extra in TARGETS {
        let ladder = compiled(
            "in_ladder",
            &generate("in_ladder", &fixture("in_ladder"), extra),
        );
        assert!(
            !ladder.contains("is_active(") && !ladder.contains("is_state_active("),
            "{extra:?}: the printed machine asks a configuration"
        );
        assert!(
            !ladder.contains("sce_guard_"),
            "{extra:?}: a guard `In()` settles is asked"
        );
        // The content of `note` runs in each child of the compound state, which settles its
        // `In()` two ways: one function for each set of answers.
        let contents = Regex::new(r"fnsce_content_([0-9]+)_in_([01]+)")
            .expect("the pattern of a content's name")
            .captures_iter(&ladder)
            .map(|name| (name[1].to_string(), name[2].to_string()))
            .collect::<Vec<_>>();
        let of_note: Vec<&str> = contents
            .iter()
            .filter(|(_, answers)| answers.len() == 2)
            .map(|(_, answers)| answers.as_str())
            .collect();
        assert_eq!(
            of_note,
            ["00", "01", "10"],
            "{extra:?}: in neither, in `middle`, in `low`: {contents:?}"
        );

        let beside = compiled(
            "in_beside_data",
            &generate("in_beside_data", &fixture("in_beside_data"), extra),
        );
        assert!(
            beside.contains("constSCE_IN_Left:bool=true;")
                && beside.contains("constSCE_IN_Left:bool=false;"),
            "{extra:?}: the <assign> of `In('left')` is not printed for each answer"
        );
        let written = Regex::new(r"fnsce_content_[0-9]+_in_([01]+)")
            .expect("the pattern of a content's name")
            .captures_iter(&beside)
            .map(|name| name[1].to_string())
            .collect::<Vec<_>>();
        assert_eq!(written, ["0", "1"], "{extra:?}: in `right`, in `left`");
        // In `left` the variable decides both guards of `go`; in `right` `In()` settles
        // both, so neither is asked there.
        let guards = Regex::new(r"fnsce_guard_[0-9]+_in_([01]+)")
            .expect("the pattern of a guard's name")
            .captures_iter(&beside)
            .map(|name| name[1].to_string())
            .collect::<Vec<_>>();
        assert_eq!(guards, ["1", "0"], "{extra:?}");
    }
}

/// With a <parallel> the configuration is a set the run keeps, so the document is outside
/// the class and its machine is its engine's alone.
#[test]
fn in_beside_a_parallel_is_printed_over_the_tables_alone() {
    let document = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" name="regions" initial="both" datamodel="null">
  <parallel id="both">
    <state id="left"><state id="one"/></state>
    <state id="right"><transition event="go" cond="In('one')" target="done"/></state>
  </parallel>
  <final id="done"/>
</scxml>"#;
    for extra in TARGETS {
        let code = code(&generate("regions", document, extra));
        assert!(
            code.contains(
                "pubconstREGIONS_FORM:::sce_rust_runtime::MachineForm=::sce_rust_runtime::MachineForm::Tables;"
            ),
            "{extra:?}: a machine whose `In()` asks a set of states is printed as its own body"
        );
        assert!(
            code.contains("is_active(RegionsState::One)"),
            "{extra:?}: the engine's guard asks no configuration"
        );
    }
}
