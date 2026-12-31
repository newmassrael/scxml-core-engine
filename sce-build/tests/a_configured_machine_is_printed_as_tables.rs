// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A machine printed as its own transition body whose document has a `<parallel>` may hold
// what a selection asks and what a transition does as tables it walks, where the build asks
// for them (`--transition-tables`, docs/adr/0168, the amendment of 2027-01-01). Three
// claims are held.
//
// - A transition more is a row more of a table and no function and no host call more: the
//   statements and guard functions a document writes are printed once each. The document
//   writes one guard and one content of a host call and an assignment on many transitions,
//   and is read at two counts of them. Read on the code the generator prints, with
//   whole-line comments left out and whitespace removed.
// - A build that does not ask prints what it printed before the tables existed: the rig
//   document's functions, from the policy's first to the machine's `Deref`, against a
//   copy of them.
// - The two forms run alike: built into one program and given the same events at random,
//   they make the same host calls and hold the same states and values after each.

use std::path::PathBuf;
use std::process::Command;

use crate::common;

/// The machine's name: the file stem, from which the generator names its types.
const STEM: &str = "rig";

/// A `<parallel>` of two regions, each with `events` transitions from its first state to
/// its second, every one guarded by `armed` and doing the same two things.
fn document(events: usize) -> String {
    let taken = |region: &str| {
        (0..events)
            .map(|event| {
                format!(
                    r#"
        <transition event="{region}.e{event}" cond="armed" target="{region}1">
          <sce:action name="beep" effect="notice"/>
          <assign location="armed" expr="false"/>
        </transition>"#
                )
            })
            .collect::<String>()
    };
    let region = |name: &str| {
        format!(
            r#"
    <state id="{name}" initial="{name}0">
      <state id="{name}0">{}
      </state>
      <state id="{name}1">
        <transition event="{name}.back" target="{name}0"/>
      </state>
    </state>"#,
            taken(name)
        )
    };
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" name="{STEM}" initial="both" datamodel="sce-static">
  <datamodel>
    <data id="armed" sce:type="bool" expr="true"/>
  </datamodel>
  <parallel id="both">{}{}
  </parallel>
</scxml>
"#,
        region("left"),
        region("right")
    )
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent dir")
        .to_path_buf()
}

/// The code of the Rust machine generated for [`document`] with `events` transitions a
/// region: whole-line comments left out and every whitespace removed.
fn code(events: usize) -> String {
    generated(&document(events), &["--transition-tables"])
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// The Rust machine generated for `document`, whose name is [`STEM`], with `flags`.
fn generated(document: &str, flags: &[&str]) -> String {
    let dir = tempfile::tempdir().expect("tempdir");
    let doc = dir.path().join(format!("{STEM}.scxml"));
    std::fs::write(&doc, document).expect("write the document");
    let out = dir.path().join("out");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "rust"])
        .args(flags)
        .arg("-o")
        .arg(&out)
        .arg(&doc)
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "generate -l rust failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let machine = out.join(format!("{STEM}_sm.rs"));
    std::fs::read_to_string(&machine).unwrap_or_else(|e| panic!("read {}: {e}", machine.display()))
}

/// The printed body: the policy's functions the machine calls, from the first of them,
/// and the machine, up to the `Deref` that hands a host its run.
fn printed_body(code: &str) -> &str {
    let start = code
        .find("fnsce_statement")
        .expect("the statements of a configured machine are one function");
    let end = start
        + code[start..]
            .find("::core::ops::DerefforRigCompiled")
            .expect("the printed machine hands a host its run");
    &code[start..end]
}

#[test]
fn a_transition_more_is_a_row_more_and_no_code_more() {
    let small = code(3);
    let large = code(12);
    for (code, events) in [(&small, 3usize), (&large, 12)] {
        let body = printed_body(code);
        assert_eq!(
            body.matches(".beep()").count(),
            1,
            "{events}: the host call a content repeats is printed more than once"
        );
        assert_eq!(
            body.matches("fnsce_guard_").count(),
            1,
            "{events}: the guard the transitions share has more than one function"
        );
        for per_transition in ["fnsce_content_", "matchsce_transition{"] {
            assert!(
                !body.contains(per_transition),
                "{events}: the printed body selects by the transition: `{per_transition}`"
            );
        }
        // The guards stay behind a call: inlined into the walk over the asks, the
        // compiler moves them ahead of it and every event evaluates them all. A
        // machine whose host acts lends it to each call, so the name may be
        // followed by its generics.
        assert!(
            ["(", "<"]
                .iter()
                .any(|next| body.contains(&format!("#[inline(never)]fnsce_pick{next}"))),
            "{events}: the guards may be inlined into the selection"
        );
        // Every transition is still a row the machine reads.
        assert_eq!(
            code.matches("RigSceRow{source:RigState::").count(),
            2 * events + 2,
            "{events}: the table does not hold a row for each transition"
        );
    }
    let functions = |code: &str| printed_body(code).matches("fnsce_").count();
    assert_eq!(
        functions(&small),
        functions(&large),
        "the printed functions grow with the transitions"
    );
}

/// The rig: a configured machine that asks of its printed body everything the two forms
/// write.
const RIG: &str = include_str!("fixtures/configured_rig/rig.scxml");

/// The functions of a generated machine, from the policy's first to the machine's
/// `Deref`, with blank lines and whole-line comments left out.
fn functions_of(code: &str) -> String {
    let lines: Vec<&str> = code.lines().collect();
    let first = lines
        .iter()
        .position(|line| line.contains("fn sce_"))
        .expect("the policy has a function of the machine");
    let end = lines
        .iter()
        .position(|line| line.contains("::core::ops::Deref for RigCompiled"))
        .expect("the printed machine hands a host its run");
    lines[first..end]
        .iter()
        .filter(|line| {
            let line = line.trim();
            !line.is_empty() && !line.starts_with("//")
        })
        .map(|line| format!("{line}\n"))
        .collect()
}

#[test]
fn a_build_that_asks_for_no_tables_prints_what_it_printed_before_them() {
    let printed = functions_of(&generated(RIG, &[]));
    let kept = include_str!("fixtures/configured_rig/rig_printed.rs.golden");
    for (line, (now, before)) in printed.lines().zip(kept.lines()).enumerate() {
        assert_eq!(
            now, before,
            "line {line} of the printed functions differs from the copy; if the printed \
             form is meant to change, regenerate the copy from the new output"
        );
    }
    assert_eq!(printed.lines().count(), kept.lines().count());
    let tables = generated(RIG, &["--transition-tables"]);
    assert!(tables.contains("RigSceRow") && !printed.contains("RigSceRow"));
}

/// The program the two forms of the rig are built into: each event of a random walk is
/// given to both, and what each then holds and has called is compared.
const PROGRAM: &str = r#"
#![deny(warnings)]
#![allow(dead_code)]
use std::cell::RefCell;
use std::rc::Rc;

mod printed;
mod tables;

type Calls = Rc<RefCell<Vec<&'static str>>>;

struct Host(Calls);

macro_rules! host {
    ($module:ident) => {
        impl $module::RigActions for Host {
            fn beep(&mut self) { self.0.borrow_mut().push("beep") }
            fn came(&mut self) { self.0.borrow_mut().push("came") }
            fn closed(&mut self) { self.0.borrow_mut().push("closed") }
            fn forgot(&mut self) { self.0.borrow_mut().push("forgot") }
            fn opened(&mut self) { self.0.borrow_mut().push("opened") }
            fn rose(&mut self) { self.0.borrow_mut().push("rose") }
        }
    };
}
host!(printed);
host!(tables);

macro_rules! start {
    ($module:ident, $calls:ident) => {{
        let mut machine = $module::RigMachine::new(
            $module::RigPolicy::new_with_session_id("row", Host($calls.clone()))
                .expect("a session id"),
        );
        let _ = machine.initialize();
        machine
    }};
}

macro_rules! seen {
    ($machine:ident, $calls:ident) => {
        format!(
            "{:?} {} {:?} {:?}",
            $machine.get_active_states(),
            $machine.is_running(),
            $machine.held(),
            std::mem::take(&mut *$calls.borrow_mut())
        )
    };
}

fn main() {
    let mut random: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut shown = std::collections::BTreeSet::new();
    for walk in 0..500 {
        let left = Calls::default();
        let right = Calls::default();
        let mut a = start!(printed, left);
        let mut b = start!(tables, right);
        assert_eq!(seen!(a, left), seen!(b, right), "walk {walk} as it starts");
        for step in 0..60 {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            let which = random % 6;
            macro_rules! tell {
                ($module:ident, $machine:ident) => {
                    $machine.process_event(match which {
                        0 => $module::RigEvent::Go,
                        1 => $module::RigEvent::Flip,
                        2 => $module::RigEvent::Back,
                        3 => $module::RigEvent::Leave,
                        4 => $module::RigEvent::Resume,
                        _ => $module::RigEvent::Finish,
                    })
                };
            }
            tell!(printed, a);
            tell!(tables, b);
            let now = seen!(a, left);
            assert_eq!(now, seen!(b, right), "walk {walk}, step {step}, event {which}");
            shown.insert(now);
        }
    }
    println!("{}", shown.len());
}
"#;

#[test]
fn the_two_forms_of_a_configured_machine_run_alike() {
    let dir = tempfile::tempdir().expect("tempdir");
    let dir = dir.path();
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("src");
    std::fs::write(src.join("printed.rs"), generated(RIG, &[])).expect("printed");
    std::fs::write(
        src.join("tables.rs"),
        generated(RIG, &["--transition-tables"]),
    )
    .expect("tables");
    std::fs::write(src.join("main.rs"), PROGRAM).expect("main");
    let runtime = repo_root()
        .join("backends/rust/runtime")
        .canonicalize()
        .expect("the runtime crate");
    let manifest = dir.join("Cargo.toml");
    std::fs::write(
        &manifest,
        format!(
            "[package]\nname = \"two-forms\"\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n\n\
             [dependencies]\nsce-rust-runtime = {{ path = {runtime:?} }}\n\n[workspace]\n"
        ),
    )
    .expect("manifest");
    let run = common::run_cargo_offline_first(dir, || {
        let mut cargo = Command::new("cargo");
        cargo
            .args(["run", "--quiet", "--manifest-path"])
            .arg(&manifest)
            .env("CARGO_TARGET_DIR", dir.join("target"));
        cargo
    })
    .output;
    assert!(
        run.status.success(),
        "the two forms part:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr),
    );
    let seen: usize = String::from_utf8_lossy(&run.stdout)
        .trim()
        .parse()
        .expect("how many distinct observations");
    assert!(
        seen > 20,
        "the walks reached only {seen} distinct observations"
    );
}
