// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `datamodel="sce-static"`: an expression reads the payload of an event, `_event.data.<field>`,
// its origin, `_event.origin`, and its invokeid, `_event.invokeid`, and no other member of
// `_event` (docs/SCE_ACCEPTED_SUBSET.md §2.15).
//
// The generated machine is native code with no `_event` of its own to read the rest of the
// metadata of an event from (its name, its type), so an expression that names one was written
// into the code as it stood: `check` accepted it, `generate` wrote `if _event.name == …` in
// every language, and the compiler of the generated language was what refused it, as an
// unknown name nobody had declared. It is refused where it is written, under the data model
// that has no such read, and says what it reads instead. The origin is the one the Rust
// machine holds while it processes the event (docs/adr/0113, D2, amended), a text compared and
// stored as any text is (docs/adr/0214, the amendment of 2026-12-09, S15), and so is the invokeid
// (docs/adr/0240, D2); a lane whose machine holds none refuses it by name where it lowers the
// document. Under `ecmascript` every member is the script engine's to evaluate and is not refused
// here.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A statechart under `datamodel` whose one transition has the guard `cond` and the
/// assignment `expr`.
fn machine(datamodel: &str, cond: &str, expr: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="{datamodel}">
  <datamodel>
    <data id="n" sce:type="uint32" expr="0"/>
    <data id="word" sce:type="string" sce:capacity="16" expr="''"/>
  </datamodel>
  <state id="s">
    <transition event="go" cond="{cond}" type="internal">
      <assign location="n" expr="{expr}"/>
    </transition>
  </state>
</scxml>
"##
    )
}

fn check(doc: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["check", "-l", "rust"])
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// The origin is the one member of the metadata the machine holds: a guard compares it as
/// any text. Turns red if the parser refuses `origin` beside the rest of the metadata again.
#[test]
fn a_guard_that_reads_the_origin_of_an_event_is_taken() {
    let (ok, out) = check(&machine(
        "sce-static",
        "_event.origin === 'mesh://alice'",
        "n + 1",
    ));
    assert!(ok, "a guard that compares the origin as a text:\n{out}");
}

/// A guard that reads a member of the metadata the machine does not hold is refused where it
/// is written, naming what it read and what is read instead. Turns red if the parser takes
/// the rest of the metadata with the origin.
#[test]
fn a_guard_that_reads_the_name_of_an_event_is_refused() {
    let (ok, out) = check(&machine("sce-static", "_event.name === 'go'", "n + 1"));
    assert!(!ok, "expected a refusal, got:\n{out}");
    assert!(
        out.contains("_event.name") && out.contains("payload of an event"),
        "the refusal must name what was read and what is read instead:\n{out}"
    );
}

#[test]
fn an_assignment_that_reads_other_metadata_is_refused() {
    for member in ["name", "type", "sendid", "origintype"] {
        let (ok, out) = check(&machine("sce-static", "true", &format!("_event.{member}")));
        assert!(!ok, "_event.{member} was taken:\n{out}");
        assert!(
            out.contains(&format!("_event.{member}")),
            "the refusal must name _event.{member}:\n{out}"
        );
    }
}

/// `sce-codegen generate -l <lang>` of `doc`: whether it succeeded, what it said, and the
/// text of every file it wrote.
fn generate(lang: &str, doc: &str) -> (bool, String, String) {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["generate", "-l", lang, "-o"])
        .arg(&out_dir)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
        written_under(&out_dir),
    )
}

/// The text of every file under `dir`, at any depth.
fn written_under(dir: &Path) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(dir).expect("read out").flatten() {
        let path = entry.path();
        if path.is_dir() {
            text.push_str(&written_under(&path));
        } else if let Ok(written) = std::fs::read_to_string(&path) {
            text.push_str(&written);
        }
    }
    text
}

/// docs/adr/0240, D2: the invokeid is a member of the metadata the Rust machine holds, the one
/// it carries a reply out with: a guard compares it as any text, and the Rust machine reads it
/// from what it holds of the event it processes. Turns red if the parser refuses `invokeid`
/// beside the rest of the metadata again, or if the Rust lowering reads it from anywhere else.
#[test]
fn a_guard_that_reads_the_invokeid_of_an_event_is_taken() {
    let doc = machine("sce-static", "_event.invokeid !== ''", "n + 1");
    let (ok, out) = check(&doc);
    assert!(ok, "a guard that compares the invokeid as a text:\n{out}");
    let (ok, out, written) = generate("rust", &doc);
    assert!(ok, "the Rust machine holds the invokeid:\n{out}");
    assert!(
        written.contains("self.pending_event_invokeid.as_str()"),
        "the guard reads the invokeid the machine holds"
    );
}

/// A lane whose machine holds no invokeid refuses a document that reads it, by its name,
/// before it writes anything. Turns red if a lane takes the read: its code then names a value
/// the machine does not have.
#[test]
fn a_lane_that_holds_no_invokeid_refuses_a_document_that_reads_it() {
    let doc = machine("sce-static", "_event.invokeid !== ''", "n + 1");
    let (ok, out, _) = generate("go", &doc);
    assert!(!ok, "the Go machine holds no invokeid:\n{out}");
    assert!(
        out.contains("generate/unsupported-feature") && out.contains("_event.invokeid"),
        "the refusal names the read and its code:\n{out}"
    );
}

#[test]
fn the_payload_of_an_event_and_a_text_that_names_it_are_not_refused() {
    // The payload is what a machine of this data model reads (the document has no schema
    // for `go`, so it is an untyped guard here only for the shape of the probe), and a
    // string that says `_event.origin` reads nothing.
    let (ok, out) = check(&machine("sce-static", "true", "n + 1"));
    assert!(ok, "a machine that reads nothing of an event:\n{out}");
    let doc =
        machine("sce-static", "true", "n + 1").replace("expr=\"''\"", "expr=\"'_event.origin'\"");
    let (ok, out) = check(&doc);
    assert!(ok, "a literal that spells it reads nothing:\n{out}");
}

#[test]
fn the_script_engine_data_model_reads_the_metadata_as_it_always_did() {
    let doc = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="ecmascript">
  <datamodel>
    <data id="n" expr="0"/>
  </datamodel>
  <state id="s">
    <transition event="go" cond="_event.name === 'go'" type="internal">
      <assign location="n" expr="1"/>
    </transition>
  </state>
</scxml>
"##;
    let (ok, out) = check(doc);
    assert!(ok, "the script engine evaluates it:\n{out}");
}
