// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A Rust transition binds its event's data as `ev` only where the content it
//! was written as reads `ev` (docs/adr/0124, amendment of 2026-12-13).
//!
//! Content that reads the payload in the document runs only for a delivery
//! that carries it (docs/SCE_ACCEPTED_SUBSET.md section 2.15), and that test
//! stays. But the target may refuse every element that read it: a
//! `<send type>` of a processor the build does not have is written as the
//! `error.execution` it raises and the end of its block, and reads nothing.
//! The binding was decided from the document, so such a transition bound
//! `ev` and never read it: a relay that hands many answers to a console
//! gave its consumer one `unused variable: ev` warning for each, a build
//! failure under `deny(warnings)`, once the machine's file stopped allowing
//! unused variables.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::toolchain;
use sce_build::{compile_scxml_lang_typed, find_template_dir_for};
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// An answer the relay hands on whole.
const ANSWER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_answer" sce:event-name="answer.sent">
  <datamodel>
    <data id="left" sce:type="uint8" sce:direction="in"/>
    <data id="right" sce:type="uint8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A note the relay reads a field of.
const NOTE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_note" sce:event-name="note.sent">
  <datamodel>
    <data id="left" sce:type="uint8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// `answer.sent` is handed whole to a console by a processor no build of SCE
/// has, the only content of its transition, so Rust refuses all of it;
/// `note.sent` keeps a field of its data, which Rust reads.
const RELAY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="relaying" datamodel="sce-static" name="refused_relay">
  <sce:import kind="event-schema" src="probe_answer.scxml" as="Answer"/>
  <sce:import kind="event-schema" src="probe_note.scxml" as="Note"/>
  <datamodel>
    <data id="left" sce:type="uint8" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="relaying">
    <transition event="answer.sent">
      <send type="x-probe-console" event="answer.sent">
        <content expr="_event.data"/>
      </send>
    </transition>
    <transition event="note.sent">
      <assign location="left" expr="_event.data.left"/>
    </transition>
  </state>
</scxml>
"#;

/// The Rust machine of [`RELAY`], written beside its schemas.
fn relay_machine() -> String {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("probe_answer.scxml"), ANSWER).expect("write a schema");
    std::fs::write(dir.path().join("probe_note.scxml"), NOTE).expect("write a schema");
    let path = dir.path().join("refused_relay.scxml");
    std::fs::write(&path, RELAY).expect("write the relay");
    let output = compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &find_template_dir_for(Language::Rust),
        Language::Rust,
    )
    .unwrap_or_else(|e| panic!("Rust generates the relay: {e:?}"));
    output
        .files
        .into_iter()
        .find(|(name, _)| name == "refused_relay_sm.rs")
        .map(|(_, code)| code)
        .expect("the machine's Rust is generated")
}

/// The refused relay keeps the test that it runs only for its own event's
/// data, and binds nothing; the note, whose content reads its data, binds it
/// and reads it.
#[test]
fn a_transition_whose_payload_reads_are_all_refused_tests_the_data_and_binds_none() {
    let code = relay_machine();
    assert!(
        code.contains("SendTypeUnsupported"),
        "the console send is no longer refused on Rust, so this measures nothing:\n{code}"
    );
    assert!(
        code.contains(
            "if !matches!(sce_event_data, RefusedRelayEventData::AnswerSent(_)) {\n                    return;\n                }"
        ),
        "the refused relay runs only for a delivery of its own event's data:\n{code}"
    );
    assert!(
        !code.contains("RefusedRelayEventData::AnswerSent(ev) => ev"),
        "the refused relay binds data its content never reads:\n{code}"
    );
    assert!(
        code.contains("RefusedRelayEventData::NoteSent(ev) => ev,") && code.contains("ev.left"),
        "the note's content reads its data, so it binds it:\n{code}"
    );
    assert_eq!(
        code.matches("let ev = match sce_event_data {").count(),
        1,
        "only the note binds its data:\n{code}"
    );
}

/// The machine compiles in a crate that denies every warning and allows
/// nothing of its own: what the machine's file allows is all that is
/// allowed, and an unused `ev` is not among it.
#[test]
fn the_relay_compiles_where_every_warning_is_denied() {
    let code = relay_machine();
    let Some(cargo) = toolchain::locate("cargo") else {
        toolchain::skipped("the_relay_compiles_where_every_warning_is_denied: cargo not on PATH");
        return;
    };
    let work = tempdir().expect("tempdir");
    let machine = work.path().join("refused_relay_sm.rs");
    std::fs::write(&machine, &code).expect("write the machine");
    let project = work.path().join("project");
    std::fs::create_dir_all(project.join("src")).expect("create the project");
    std::fs::write(
        project.join("src/lib.rs"),
        format!(
            "#![deny(warnings)]\n\n#[path = {:?}]\npub mod machine;\n",
            machine.to_str().expect("a utf-8 path")
        ),
    )
    .expect("write lib.rs");
    std::fs::write(
        project.join("Cargo.toml"),
        format!(
            "[package]\nname = \"refused-relay-check\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\
             publish = false\n\n[lib]\npath = \"src/lib.rs\"\n\n\
             [dependencies]\nsce-rust-runtime = {{ path = {:?} }}\n\n[workspace]\n",
            repo_root()
                .join("backends/rust/runtime")
                .to_str()
                .expect("a utf-8 path")
        ),
    )
    .expect("write the manifest");
    // The repository's own lock, so the runtime's dependencies resolve to the
    // versions already fetched and the check needs no network.
    std::fs::copy(repo_root().join("Cargo.lock"), project.join("Cargo.lock"))
        .expect("copy the lock file");
    let manifest = project.join("Cargo.toml");
    // Kept between runs, so the runtime is checked once.
    let target_dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("refused_relay_target");
    let check = common::run_cargo_offline_first(|| {
        let mut check = Command::new(&cargo);
        check
            .args(["check", "--manifest-path"])
            .arg(&manifest)
            .env("CARGO_TARGET_DIR", &target_dir);
        check
    });
    assert!(
        check.output.status.success(),
        "the relay does not compile under #![deny(warnings)]:\n{}",
        String::from_utf8_lossy(&check.output.stderr)
    );
}
