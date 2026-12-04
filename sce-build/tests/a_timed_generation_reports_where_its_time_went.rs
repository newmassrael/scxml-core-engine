// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! `generate --timings <FILE>` says where a generation's time went, by phase,
//! with each kind of fact about its documents computed and given again
//! (`sce_build::timings`, `sce_build::query`), and changes nothing it writes: a timing
//! is a fact about one run, and the bytes of a generated file are a function of
//! the inputs alone (docs/SCE_CODEGEN_DETERMINISM.md).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A statechart that imports forge documents, so its generation parses some.
const DOCUMENT: &str = "tests/integration/static_class/payload_scout.scxml";

/// Generate `DOCUMENT` for Rust into `out`, with `extra` arguments.
fn generate(out: &Path, extra: &[&std::ffi::OsStr]) {
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("generate")
        .arg(repo_root().join(DOCUMENT))
        .args(["-l", "rust", "--source-root"])
        .arg(repo_root())
        .arg("-o")
        .arg(out)
        .args(extra)
        .output()
        .expect("invoke sce-codegen");
    assert!(
        output.status.success(),
        "generate {DOCUMENT}:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Every file under `dir`, by its path below it.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(at) = pending.pop() {
        for entry in std::fs::read_dir(&at).expect("an output directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let bytes = std::fs::read(&path).expect("a written file");
                found.insert(path.strip_prefix(dir).expect("below").to_path_buf(), bytes);
            }
        }
    }
    found
}

/// One JSON line for the document, naming the phases a statechart's
/// generation runs and the facts about the forge documents it made and gave
/// again (each parse, each import resolved, the scope of types its imports
/// give, the closure of what it reaches), and the same files as a run that did
/// not ask. Turns red if the report stops being written, a phase stops being
/// named, a kind of fact stops being counted, or a timed run writes other
/// bytes.
#[test]
fn a_timed_generation_reports_its_phases_and_writes_the_same_files() {
    let timed = tempdir().expect("tempdir");
    let plain = tempdir().expect("tempdir");
    let report = tempdir().expect("tempdir");
    let report_file = report.path().join("timings.jsonl");
    generate(
        timed.path(),
        &["--timings".as_ref(), report_file.as_os_str()],
    );
    generate(plain.path(), &[]);
    assert_eq!(files(timed.path()), files(plain.path()));

    let written = std::fs::read_to_string(&report_file).expect("the timings are written");
    let lines: Vec<&str> = written.lines().collect();
    assert_eq!(lines.len(), 1, "one line per document:\n{written}");
    let line: serde_json::Value = serde_json::from_str(lines[0]).expect("a JSON line");
    assert_eq!(line["v"], 2);
    assert_eq!(line["kind"], "timings");
    assert!(
        line["document"]
            .as_str()
            .is_some_and(|document| document.ends_with("payload_scout.scxml")),
        "{line}"
    );
    let phases: Vec<&str> = line["phases"]
        .as_array()
        .expect("phases")
        .iter()
        .map(|phase| phase["phase"].as_str().expect("a phase's name"))
        .collect();
    for phase in ["read", "input-closure", "parse", "analyze", "emit", "write"] {
        assert!(phases.contains(&phase), "{phase} in {phases:?}");
    }
    let queries = line["queries"].as_array().expect("queries");
    for kind in ["parse", "imports", "type_scope", "closure"] {
        let query = queries
            .iter()
            .find(|query| query["kind"] == kind)
            .unwrap_or_else(|| panic!("the fact {kind} is reported: {line}"));
        assert!(
            query["computed"].as_u64().is_some_and(|n| n >= 1),
            "{query}"
        );
        assert!(query["reused"].as_u64().is_some(), "{query}");
    }
    assert!(
        line["slowest_parses"]
            .as_array()
            .is_some_and(|slowest| !slowest.is_empty()),
        "{line}"
    );
}
