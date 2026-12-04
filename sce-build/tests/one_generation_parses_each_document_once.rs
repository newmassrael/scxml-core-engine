// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! One generation parses each document once (docs/adr/0189, D5). A statechart
//! whose imports reach a closure deep and wide, generated with `--timings`,
//! computes the fact `parse` as many times as its closure holds documents,
//! each document once, however many of the generation's readers ask for it:
//! every other ask is given the kept parse. The statechart itself is read by
//! the statechart parser, in the phase `parse`, and is not one of them. A
//! count, not a wall-clock budget: a time depends on the machine, a count does
//! not.
//!
//! The same generation made under `SCE_QUERY_VERIFY=1` (docs/adr/0189, D4),
//! which computes every fact again where it gives one again and refuses the run
//! when the two differ, ends as the plain one does, writes the same files,
//! reports the same counts, and says that it verified.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::query::VERIFY;
use tempfile::tempdir;

/// The namespace of `<sce:import>`.
const SCE: &str = "http://sce.dev/ext";

/// Statecharts whose imports reach a closure deep and wide. `static_grow_2`
/// imports nine documents, one of which reaches a record four imports below
/// the statechart (`grow_holding_2` holds `grow_outer_2`, which holds
/// `grow_inner_2`, which holds `grow_leaf`), and most of which are imported
/// again by others; `static_composed_relay` imports one schema, which imports
/// a record and an enum the record imports too.
const STATECHARTS: [&str; 2] = [
    "sce-build/tests/fixtures/static_datamodel/static_grow_2.scxml",
    "sce-build/tests/fixtures/static_datamodel/static_composed_relay.scxml",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The documents `<sce:import>`s of `document` name, each by its canonical
/// path.
fn imports_of(document: &Path) -> Vec<PathBuf> {
    let text = std::fs::read_to_string(document)
        .unwrap_or_else(|e| panic!("{} reads: {e}", document.display()));
    let parsed = roxmltree::Document::parse(&text)
        .unwrap_or_else(|e| panic!("{} is well-formed: {e}", document.display()));
    let dir = document.parent().expect("a document has a directory");
    parsed
        .root_element()
        .children()
        .filter(|node| {
            node.is_element()
                && node.tag_name().namespace() == Some(SCE)
                && node.tag_name().name() == "import"
        })
        .map(|import| {
            let src = import.attribute("src").expect("an import names its src");
            assert!(
                !src.starts_with("sce:std/"),
                "the closures here are of files, which a count can name: {src}"
            );
            std::fs::canonicalize(dir.join(src))
                .unwrap_or_else(|e| panic!("{src}, imported by {}: {e}", document.display()))
        })
        .collect()
}

/// Every document a statechart's imports reach, at any depth, each once, and
/// the length of its longest chain of imports.
struct Closure {
    documents: BTreeSet<PathBuf>,
    depth: usize,
}

fn closure_of(statechart: &Path) -> Closure {
    let mut documents = BTreeSet::new();
    let depth = reach(statechart, &mut documents, &mut BTreeMap::new());
    Closure { documents, depth }
}

/// The longest chain of imports below `document`, with each document it
/// reaches put in `reached`; `depths` keeps the chain below each document
/// already walked. A cycle of imports is refused by the generator, and is
/// not met here.
fn reach(
    document: &Path,
    reached: &mut BTreeSet<PathBuf>,
    depths: &mut BTreeMap<PathBuf, usize>,
) -> usize {
    let mut deepest = 0;
    for import in imports_of(document) {
        reached.insert(import.clone());
        let below = match depths.get(&import) {
            Some(below) => *below,
            None => {
                let below = reach(&import, reached, depths);
                depths.insert(import, below);
                below
            }
        };
        deepest = deepest.max(below + 1);
    }
    deepest
}

/// Generate `statechart` for Rust into `out`, timed into `report`, under
/// `SCE_QUERY_VERIFY=1` when `verify` says so and without it otherwise,
/// whatever the environment of the test run sets.
fn generate(statechart: &Path, out: &Path, report: &Path, verify: bool) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("generate")
        .arg(statechart)
        .args(["-l", "rust", "--source-root"])
        .arg(repo_root())
        .arg("-o")
        .arg(out)
        .arg("--timings")
        .arg(report);
    if verify {
        command.env(VERIFY, "1");
    } else {
        command.env_remove(VERIFY);
    }
    let output = command.output().expect("invoke sce-codegen");
    assert!(
        output.status.success(),
        "generate {} ({VERIFY} {}):\n{}",
        statechart.display(),
        if verify { "set" } else { "unset" },
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The one line `report` holds: the generation of one document.
fn line_of(report: &Path) -> serde_json::Value {
    let written = std::fs::read_to_string(report).expect("the timings are written");
    let lines: Vec<&str> = written.lines().collect();
    assert_eq!(lines.len(), 1, "one line per document:\n{written}");
    serde_json::from_str(lines[0]).expect("a JSON line")
}

/// Each kind of fact a line reports, in the order it was first met, with the
/// times it was computed and the times it was given again.
fn counts(line: &serde_json::Value) -> Vec<(String, u64, u64)> {
    line["queries"]
        .as_array()
        .expect("queries")
        .iter()
        .map(|query| {
            (
                query["kind"].as_str().expect("a kind").to_string(),
                query["computed"].as_u64().expect("a count"),
                query["reused"].as_u64().expect("a count"),
            )
        })
        .collect()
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

/// The fact `parse` of each generation is computed once for each document
/// its statechart's closure holds, and the documents it was computed for are
/// those documents, none twice. The report names each parse by the label it
/// was made under, at most ten of them, the slowest first; each closure here
/// holds fewer, so every parse is named. Turns red if a reader of a
/// generation parses a document its parse was kept for: under another label,
/// from another spelling of its text, or past the database (docs/adr/0189,
/// D3, D5).
#[test]
fn each_document_a_deep_and_wide_closure_holds_is_parsed_once() {
    let mut deepest = 0;
    let mut widest = 0;
    for statechart in STATECHARTS {
        let statechart = repo_root().join(statechart);
        let closure = closure_of(&statechart);
        deepest = deepest.max(closure.depth);
        widest = widest.max(closure.documents.len());

        let out = tempdir().expect("tempdir");
        let reports = tempdir().expect("tempdir");
        let report = reports.path().join("timings.jsonl");
        generate(&statechart, out.path(), &report, false);
        let line = line_of(&report);

        let parse = line["queries"]
            .as_array()
            .expect("queries")
            .iter()
            .find(|query| query["kind"] == "parse")
            .unwrap_or_else(|| panic!("the fact parse is reported: {line}"));
        assert_eq!(
            parse["computed"].as_u64(),
            Some(closure.documents.len() as u64),
            "{} parses once each of {:?}: {line}",
            statechart.display(),
            closure.documents
        );
        let parsed: Vec<PathBuf> = line["slowest_parses"]
            .as_array()
            .expect("slowest_parses")
            .iter()
            .map(|parse| {
                let label = parse["document"].as_str().expect("a document's label");
                std::fs::canonicalize(label).unwrap_or_else(|_| PathBuf::from(label))
            })
            .collect();
        let distinct: BTreeSet<PathBuf> = parsed.iter().cloned().collect();
        assert_eq!(
            distinct.len(),
            parsed.len(),
            "a document parsed twice: {parsed:?}"
        );
        assert_eq!(
            distinct, closure.documents,
            "the documents parsed are the documents of the closure"
        );
    }
    assert!(
        deepest >= 4 && widest >= 9,
        "the closures are deep and wide: {deepest} imports deep, {widest} documents"
    );
}

/// A generation made under `SCE_QUERY_VERIFY=1` computes again each fact it
/// gives again, finds each the value it kept (a fact that read an input no
/// accessor records refuses the run, naming the fact and its key), writes the
/// files a plain generation writes, counts what it counts, and says that it
/// verified. Turns red if a fact of a generation is not a function of its key
/// and its recorded reads (docs/adr/0189, D4), if verifying moves a file or a
/// count, or if the report stops saying whether its run verified (D6).
#[test]
fn a_generation_that_verifies_every_fact_writes_and_counts_what_a_plain_one_does() {
    for statechart in STATECHARTS {
        let statechart = repo_root().join(statechart);
        let plain = tempdir().expect("tempdir");
        let verified = tempdir().expect("tempdir");
        let reports = tempdir().expect("tempdir");
        let plain_report = reports.path().join("plain.jsonl");
        let verified_report = reports.path().join("verified.jsonl");
        generate(&statechart, plain.path(), &plain_report, false);
        generate(&statechart, verified.path(), &verified_report, true);

        let plain_line = line_of(&plain_report);
        let verified_line = line_of(&verified_report);
        assert_eq!(plain_line["verified"], false, "{plain_line}");
        assert_eq!(verified_line["verified"], true, "{verified_line}");
        assert_eq!(
            counts(&verified_line),
            counts(&plain_line),
            "a run that verifies counts what a run that does not counts"
        );
        assert!(
            counts(&verified_line)
                .iter()
                .any(|(_, _, reused)| *reused > 0),
            "a fact is given again, so the run verified one: {verified_line}"
        );
        assert_eq!(files(verified.path()), files(plain.path()));
    }
}
