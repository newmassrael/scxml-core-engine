// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A lowering that sizes a buffer by a place's declared bound reads the place by
//! the name its author wrote (`resolve_then_rename`,
//! `sce-build/src/forge/expr.rs`): a text a union's case holds, read where a test
//! proves the case (docs/adr/0092, section 6.1), and a text a map holds at a key
//! (docs/adr/0108, D3), are each joined into a buffer of the document's own
//! bounds, as a variable's text is.
//!
//! # What was wrong
//!
//! The joins were sized after the reads they join had been spelled for the
//! target, `one.as.label.text` for `one.text` and the value of a lookup for
//! `labels[3]`, which are places no declaration types. The static judge, which
//! reads the document before anything is spelled, had admitted the join, so C11
//! alone refused a document six languages generate, naming a missing bound the
//! document states; and a Rust `<send>` joined its delay on the heap, which
//! docs/adr/0134, decision 2, says it does not. A list a case holds lost the test
//! of its array's extent the same way, and the machine that reads one at a
//! constant index past its bound did not compile with warnings as errors.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::toolchain;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The documents the shapes of `static_union.scxml` are declared by, which the
/// probes import beside them.
const IMPORTED: &[&str] = &[
    "enum_shape_kind.scxml",
    "event_shapes.scxml",
    "union_shape.scxml",
    "shape_radius.scxml",
    "shape_rect.scxml",
    "shape_label.scxml",
    "shape_path.scxml",
];

/// The variables that hold a map, and the transition that puts an entry in each.
const MAPS: (&str, &str) = (
    r#"<data id="labels" sce:type="map&lt;uint8, string[8]&gt;[2]" sce:direction="out"/>
    <data id="samples" sce:type="map&lt;uint8, list&lt;uint8&gt;[3]&gt;[2]" sce:direction="out"/>"#,
    r#"<transition event="put" type="internal">
      <sce:put target="labels" key="3" expr="'seen'"/>
      <sce:put target="samples" key="1"/>
    </transition>"#,
);

/// A statechart that runs `content` where `shapes.sent` hands it a shape of the
/// case `case`, and, holding the maps it reads, `of_a_map` on `ask`.
fn machine(case: &str, content: &str, of_a_map: &str) -> String {
    let (maps, put) = if of_a_map.is_empty() { ("", "") } else { MAPS };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="probe">
  <sce:import kind="enum" src="enum_shape_kind.scxml" as="Kind"/>
  <sce:import kind="event-schema" src="event_shapes.scxml" as="Shapes"/>
  <sce:import kind="event-schema" src="shape_radius.scxml" as="Radius"/>
  <sce:import kind="event-schema" src="shape_rect.scxml" as="Rect"/>
  <sce:import kind="event-schema" src="shape_label.scxml" as="Label"/>
  <sce:import kind="event-schema" src="shape_path.scxml" as="Path"/>
  <sce:import kind="union" src="union_shape.scxml" as="Shape"/>
  <datamodel>
    {maps}
    <data id="said" sce:type="string[10]" expr="''" sce:direction="out"/>
    <data id="point" sce:type="uint8" expr="0" sce:direction="out"/>
    <data id="beats" sce:type="uint32" expr="0" sce:direction="out"/>
    <data id="errors" sce:type="uint8" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="shapes.sent" type="internal">
      <if cond="_event.data.one.kind === Kind.{case}">
        {content}
      </if>
    </transition>
    {put}
    <transition event="ask" type="internal">
      {of_a_map}
    </transition>
    <transition event="beat" type="internal">
      <assign location="beats" expr="beats + 1"/>
    </transition>
    <transition event="error.execution" type="internal">
      <assign location="errors" expr="saturatingAdd(errors, 1)"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// What `generate -l <language>` of `document` writes: the directory it wrote and
/// every file of it joined, or what it printed where it refuses.
fn generated(document: &str, language: Language) -> Result<(tempfile::TempDir, String), String> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    for name in IMPORTED {
        std::fs::copy(fixtures.join(name), dir.path().join(name)).expect("copy a fixture");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, document).expect("write the document");
    let out = dir.path().join("out");
    std::fs::create_dir(&out).expect("create the output directory");
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", language.canonical_name(), "-o"])
        .arg(&out);
    if language == Language::Go {
        command.args(["--go-module-prefix", "example.test/generated"]);
    }
    let run = command.arg(&path).output().expect("invoke sce-codegen");
    if !run.status.success() {
        return Err(String::from_utf8_lossy(&run.stderr).into_owned());
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&out)
        .expect("read the output")
        .map(|entry| entry.expect("an output file").path())
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    let code = files
        .iter()
        .map(|path| std::fs::read_to_string(path).expect("read a generated file"))
        .collect::<Vec<_>>()
        .join("\n");
    Ok((dir, code))
}

/// The code `language` generates for `document`, which it accepts.
fn accepted(document: &str, language: Language) -> (tempfile::TempDir, String) {
    generated(document, language)
        .unwrap_or_else(|refusal| panic!("{language:?} refused:\n{refusal}\n{document}"))
}

/// Compiles the C11 machine generated into `dir` optimized with every warning an
/// error, as the integration build compiles one; nothing where there is no gcc.
fn compiles_as_c11(dir: &Path, code: &str) {
    let Some(cc) = toolchain::locate("gcc") else {
        toolchain::skipped("compiles_as_c11: gcc not on PATH");
        return;
    };
    let root = repo_root();
    let out = dir.join("out");
    let run = Command::new(&cc)
        .args([
            "-x",
            "c",
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Wpedantic",
            "-Werror",
            "-O2",
        ])
        .arg("-I")
        .arg(&out)
        .arg("-I")
        .arg(root.join("backends/c/runtime/include"))
        .arg("-I")
        .arg(root.join("backends/c/forge-runtime/include"))
        .arg(out.join("probe_sm.c"))
        .args(["-c", "-o", "/dev/null"])
        .output()
        .expect("run the C compiler");
    assert!(
        run.status.success(),
        "the C11 machine does not compile:\n{}\n{code}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// A text of the case the branch proves, between two brackets.
const JOINED: &str = r#"<assign location="said" expr="'[' + _event.data.one.text + ']'"/>"#;

/// A text a map holds at a key, between two brackets.
const JOINED_AT_A_KEY: &str = r#"<assign location="said" expr="'[' + labels[3] + ']'"/>"#;

/// Every language joins the text of a case, and each that holds a map in a
/// variable (docs/adr/0108, D10) the text at a key. Red on C11 where a join is
/// sized after the read of a union's member or of a map's value is spelled.
#[test]
fn every_language_joins_a_text_a_case_or_a_map_holds() {
    let mut refused = Vec::new();
    for (content, of_a_map, languages) in [
        (JOINED, "", Language::ALL),
        ("", JOINED_AT_A_KEY, &[Language::Rust, Language::C11][..]),
    ] {
        for &language in languages {
            if let Err(refusal) = generated(&machine("label", content, of_a_map), language) {
                refused.push(format!("{language:?}: `{content}{of_a_map}`: {refusal}"));
            }
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

/// The buffer is of the bounds the documents state, 1 + 8 + 1 bytes and the
/// terminator, and the machine compiles. Each text is joined there once: the join
/// whose reads cannot fail is copied by the length it came to, and the one whose
/// read of the map may fail is moved once no failure was seen. Red with the test
/// above.
#[test]
fn c11_joins_them_into_a_buffer_of_their_bounds() {
    let (dir, code) = accepted(&machine("label", JOINED, JOINED_AT_A_KEY), Language::C11);
    for join in [
        r#"SCE_FORGE_CONCAT_LENGTH(&sm->scratch.joined[0], 11, sce_forge_wire_string("["), sce_forge_wire_string("#,
        ".one.as.label.text.data)",
        "    char joined[11];",
    ] {
        assert!(code.contains(join), "no `{join}` in:\n{code}");
    }
    for (join, store) in [
        (
            "SCE_FORGE_CONCAT_LENGTH(&sm->scratch.joined[0], 11, ",
            "memcpy(sm->policy.v_said.data, &sm->scratch.joined[0], ",
        ),
        (
            "const char * sce_value = SCE_FORGE_CONCAT(&sm->scratch.joined[0], 11, ",
            "sce_text_move(sm->policy.v_said.data, sce_value);",
        ),
    ] {
        let stores: Vec<&str> = code.lines().filter(|line| line.contains(store)).collect();
        let [stored] = stores.as_slice() else {
            panic!("one `{store}`, of one text:\n{code}");
        };
        assert_eq!(
            stored.matches(join).count(),
            1,
            "joined once, in a buffer of its bounds, by `{join}`: {stored}"
        );
    }
    compiles_as_c11(dir.path(), &code);
}

/// A Rust `<send>` joins its delay into a buffer on the stack of 8 + 2 bytes
/// (docs/adr/0134, decision 2). Red where the delay is sized after the read is
/// spelled, and joined by `format!` on the heap instead.
#[test]
fn a_rust_delay_joined_from_them_needs_no_heap() {
    for (content, of_a_map) in [
        (
            r#"<send event="beat" delayexpr="_event.data.one.text + 'ms'"/>"#,
            "",
        ),
        ("", r#"<send event="beat" delayexpr="labels[3] + 'ms'"/>"#),
    ] {
        let (_dir, code) = accepted(&machine("label", content, of_a_map), Language::Rust);
        assert!(
            code.contains("::sce_rust_runtime::sce_delay_text!(10, "),
            "`{content}{of_a_map}` is not joined on the stack:\n{code}"
        );
    }
}

/// A list a case holds, and one a map holds at a key, are read at an index past
/// their bound of three, which the checked read refuses when the machine runs.
/// Red where the read tests the index against the length alone: the optimizer
/// follows the constant index into the arm that reads the element and finds it
/// outside the array (`-Warray-bounds`).
#[test]
fn a_c11_machine_that_reads_past_a_held_list_compiles_with_every_warning_an_error() {
    for (content, of_a_map) in [
        (
            r#"<assign location="point" expr="_event.data.one.points[5]"/>"#,
            "",
        ),
        ("", r#"<assign location="point" expr="samples[1][5]"/>"#),
    ] {
        let (dir, code) = accepted(&machine("path", content, of_a_map), Language::C11);
        assert!(
            code.contains("sce_forge_checked_held_index_from_i(&sce_failure_, 5, "),
            "`{content}{of_a_map}` does not test the array's extent:\n{code}"
        );
        compiles_as_c11(dir.path(), &code);
    }
}
