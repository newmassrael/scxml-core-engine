// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A bare-metal Rust build of a document whose internal queue has no proven
//! depth is refused, and nothing else of the document is (docs/adr/0076, the
//! amendment of 2026-12-09, fourth). The document raises `ping` on entry and
//! answers each `ping` with another while a condition holds: what a microstep
//! raises leads back to it through a transition with a condition, which the
//! bound does not read, so no depth is proven. Such a chain is no loop the
//! validation refuses for every target (docs/adr/0169, D2 item 4,
//! `obligation/state-unbounded`, which refuses a chain that leads back to
//! itself with no condition), and the document loads no data from a file,
//! invokes nothing, runs no script and sends nothing, so the no_std check of
//! the command passes it. The generator's refusal is then the one the command
//! reports, on the wire, with no machine written. The refusal read from the
//! generator alone is held in `c3_no_std_template.rs`
//! (`rust_template_sizes_the_internal_queue_by_what_the_document_can_raise`).

use std::process::Command;

/// The only bare-metal fault of this document is its internal queue.
const GUARDED_ECHO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static">
  <datamodel>
    <data id="echoing" sce:type="bool" expr="true"/>
  </datamodel>
  <state id="a">
    <onentry>
      <raise event="ping"/>
    </onentry>
    <transition event="ping" cond="echoing">
      <raise event="ping"/>
    </transition>
  </state>
</scxml>
"#;

/// Refused under `--no-std` by `codegen/no-std-internal-queue-unbounded`,
/// located on the `<scxml>` element and naming the condition the chain
/// passes, with no machine written. Turns red when the generator builds a
/// bare-metal machine whose internal queue it proved no depth for
/// (`sce-build/crates/emit/src/generator.rs`, the refusal after `InternalQueueBound::of`),
/// when a stage before the generator refuses the document (the command's
/// no_std check, or the validation reading the guarded chain as a loop), and
/// when the bound proves a depth for a chain that can lead back to itself
/// (`chain_stop` in `sce-build/src/internal_queue_bound.rs`).
#[test]
fn a_bare_metal_build_whose_internal_queue_has_no_proven_depth_is_refused_by_that_code() {
    let dir = tempfile::tempdir().expect("tempdir");
    let document = dir.path().join("guarded_echo.scxml");
    std::fs::write(&document, GUARDED_ECHO).expect("write the document");
    let out = dir.path().join("out");
    std::fs::create_dir(&out).expect("output dir");
    let run = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--error-format=json")
        .arg("generate")
        .arg(&document)
        .args(["-l", "rust", "--no-std", "-o"])
        .arg(&out)
        .arg("--no-format")
        .output()
        .expect("sce-codegen runs");
    let stderr = String::from_utf8_lossy(&run.stderr).into_owned();
    assert!(
        !run.status.success(),
        "a bare-metal build with no proven queue depth is refused:\n{stderr}"
    );
    let records: Vec<&str> = stderr
        .lines()
        .filter(|line| line.starts_with('{'))
        .collect();
    assert_eq!(
        records.len(),
        1,
        "the queue is the one refusal of the document:\n{stderr}"
    );
    let record = records[0];
    assert!(
        record.contains("\"code\":\"codegen/no-std-internal-queue-unbounded\""),
        "the refusal is the code of an internal queue with no depth:\n{record}"
    );
    assert!(
        record.contains("through a transition with a condition"),
        "the refusal names the condition the chain passes:\n{record}"
    );
    assert!(
        record.contains("\"line\":2"),
        "the refusal is located on the <scxml> element:\n{record}"
    );
    assert!(
        run.stdout.is_empty(),
        "a refused run writes no manifest: {}",
        String::from_utf8_lossy(&run.stdout)
    );
    let written: Vec<String> = std::fs::read_dir(&out)
        .expect("output dir")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !written.iter().any(|name| name.ends_with(".rs")),
        "a refused build writes no machine: {written:?}"
    );
}
