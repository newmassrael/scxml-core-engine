// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A machine printed as its own transition body whose document has a `<parallel>` holds what
// a selection asks and what a transition does as tables it walks (docs/adr/0168, the
// amendment of 2027-01-01), so its code grows with the distinct guards, statements and
// state hooks the document writes and not with its transitions. Read on the code the
// generator prints for Rust, with whole-line comments left out and whitespace removed.
//
// The document writes one guard and one content of a host call and an assignment on many
// transitions, and is read at two counts of them: a transition more is a row more of a
// table, and no function, no arm and no host call more.

use std::path::PathBuf;
use std::process::Command;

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
    let dir = tempfile::tempdir().expect("tempdir");
    let doc = dir.path().join(format!("{STEM}.scxml"));
    std::fs::write(&doc, document(events)).expect("write the document");
    let out = dir.path().join("out");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "rust", "-o"])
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
    std::fs::read_to_string(&machine)
        .unwrap_or_else(|e| panic!("read {}: {e}", machine.display()))
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect()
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
        // The guards stay behind a call: inlined into the walk over the candidates,
        // the compiler moves them ahead of it and every event evaluates them all.
        // A machine whose host acts lends it to each call, so the name may
        // be followed by its generics.
        assert!(
            ["(", "<"]
                .iter()
                .any(|next| body.contains(&format!("#[inline(never)]fnsce_guard{next}"))),
            "{events}: the guard dispatch may be inlined into the selection"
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
