// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! One generation judges each algorithm once (docs/adr/0189, D3). The analysis
//! of an algorithm's integers is asked twice of a body that declares no
//! failure, by the pass that refuses it and by the backend that writes what was
//! proved, and both are given the one judgement: the fact `int-ranges`. A
//! generation that asks it again, or asks another question of the same body,
//! pays for the dearest pass of a long algorithm twice and says nothing. A
//! count and not a time, which depends on the machine.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;

/// The namespace of `<sce:import>`.
const SCE: &str = "http://sce.dev/ext";

/// Algorithms that call others: `lww_classify`, which declares no failure as
/// the one it calls declares none, and `undo_field_plan`, which declares one,
/// above two that declare none.
const ALGORITHMS: [&str; 2] = [
    "stdlib/merge/lww_classify.scxml",
    "stdlib/merge/undo_field_plan.scxml",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Puts `document` in `found` and every algorithm its imports reach, at any
/// depth, each once: the bodies a generation of it judges.
fn algorithms_of(document: &Path, found: &mut BTreeSet<PathBuf>) {
    let document = std::fs::canonicalize(document)
        .unwrap_or_else(|e| panic!("{} is there: {e}", document.display()));
    if !found.insert(document.clone()) {
        return;
    }
    let text = std::fs::read_to_string(&document).expect("the document reads");
    let parsed = roxmltree::Document::parse(&text).expect("the document is well-formed");
    let dir = document.parent().expect("a document has a directory");
    for import in parsed.root_element().children().filter(|node| {
        node.has_tag_name((SCE, "import")) && node.attribute("kind") == Some("algorithm")
    }) {
        let src = import.attribute("src").expect("an import names its src");
        algorithms_of(&dir.join(src), found);
    }
}

/// How many times a generation of `document` in `language` computed the fact
/// `int-ranges`, and how many times it was given it again.
fn judged(document: &Path, language: Language) -> (u64, u64) {
    let out = tempfile::tempdir().expect("a scratch directory");
    let report = out.path().join("timings.jsonl");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("generate")
        .arg(document)
        .args([
            "-l",
            language.canonical_name(),
            "--go-module-prefix",
            "judged",
        ])
        .arg("-o")
        .arg(out.path().join("written"))
        .arg("--timings")
        .arg(&report)
        .output()
        .expect("invoke sce-codegen");
    assert!(
        output.status.success(),
        "generate {} in {language:?}:\n{}",
        document.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let written = std::fs::read_to_string(&report).expect("the timings are written");
    let line: serde_json::Value = serde_json::from_str(&written).expect("one JSON line");
    let judge = line["queries"]
        .as_array()
        .expect("queries")
        .iter()
        .find(|query| query["kind"] == "int-ranges")
        .unwrap_or_else(|| panic!("no body was judged:\n{written}"));
    let count = |name: &str| judge[name].as_u64().expect("a count");
    (count("computed"), count("reused"))
}

/// Each backend is given the judgement the body was admitted by. Turns red if
/// the backend analyses the body again, past the store or in a scope that is
/// not the one the judge read it in.
#[test]
fn each_algorithm_a_generation_reaches_is_judged_once_in_every_language() {
    let mut wrong = Vec::new();
    for algorithm in ALGORITHMS {
        let document = repo_root().join(algorithm);
        let mut bodies = BTreeSet::new();
        algorithms_of(&document, &mut bodies);
        assert!(bodies.len() > 1, "{algorithm} calls another algorithm");
        for &language in Language::ALL {
            let (computed, reused) = judged(&document, language);
            if computed != bodies.len() as u64 || reused == 0 {
                wrong.push(format!(
                    "{algorithm} in {language:?}: {} bodies, judged {computed} times and \
                     given again {reused} times",
                    bodies.len()
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
