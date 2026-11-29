// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A proof read with the specification it includes (docs/adr/0165, D8; docs/adr/0115, D11
// and D13): an entry of a proofs manifest names the specification files its proved file
// includes by `#[path]`; the judge lays them out beside it as the work tree holds them, so
// Verus reads the proof whole, and the isolation of what a check says holds an included
// file whole, so a commit cannot edit it together with code. A mutant may be made in an
// included file, which is laid out changed in place of what the work tree holds. These need
// no Verus.

use std::path::Path;
use std::process::Command;

use sce_build::formal::isolation::{judged_ranges, Declared, Repository};
use sce_build::formal::proofs::{self, Proof};

const PROVED: &str = "#[cfg(verus_only)]\n#[path = \"../spec/order.rs\"]\npub mod spec;\n\npub fn low(a: u64) -> u64 {\n    a\n}\n";
const SPECIFICATION: &str = "pub fn order() -> u8 {\n    1\n}\n";
const MANIFEST: &str = r#"{"v": 1, "proofs": [{"file": "src/proved.rs", "compiled_by": "src/lib.rs", "decision": "docs/adr/0165", "verified": 1, "includes": ["spec/order.rs"], "mutants": [{"breaks": "b", "from": "    a\n", "to": "    0\n"}]}]}"#;

fn put(root: &Path, path: &str, text: &str) {
    let target = root.join(path);
    std::fs::create_dir_all(target.parent().expect("a file has a directory"))
        .expect("the directory is made");
    std::fs::write(target, text).expect("the file is written");
}

/// A work tree of one proved file, the specification it includes and the manifest.
fn tree(root: &Path) {
    put(root, "src/lib.rs", "pub mod proved;\n");
    put(root, "src/proved.rs", PROVED);
    put(root, "spec/order.rs", SPECIFICATION);
    put(root, "docs/formal/proofs.json", MANIFEST);
}

/// git in `root`, never in a repository the environment names.
fn git(root: &Path, args: &[&str]) {
    let done = Command::new("git")
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        done.status.success(),
        "git {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&done.stderr)
    );
}

#[test]
fn an_entry_with_includes_is_read_with_them() {
    let work = tempfile::tempdir().expect("a work tree");
    tree(work.path());
    let manifest = proofs::parse(MANIFEST).expect("a manifest");
    assert_eq!(
        proofs::declared(&manifest, work.path(), &["src/proved.rs".to_string()]),
        Vec::<String>::new()
    );

    let scratch = tempfile::tempdir().expect("a directory Verus reads from");
    let proof = Proof {
        file: "src/proved.rs".to_string(),
        verified: 1,
        mutants: Vec::new(),
        includes: vec!["spec/order.rs".to_string()],
    };
    let read = proofs::staged(scratch.path(), work.path(), &proof, PROVED).expect("laid out");
    assert_eq!(read, scratch.path().join("src/proved.rs"));
    let reached = read
        .parent()
        .expect("the proved file has a directory")
        .join("../spec/order.rs");
    assert_eq!(
        std::fs::read_to_string(reached).expect("the path the proved file names is there"),
        SPECIFICATION
    );
}

#[test]
fn a_mutant_made_in_an_included_specification_is_laid_out_in_it() {
    let work = tempfile::tempdir().expect("a work tree");
    tree(work.path());
    let manifest = proofs::parse(&MANIFEST.replace(
        r#""from": "    a\n""#,
        r#""in": "spec/order.rs", "from": "    1\n""#,
    ))
    .expect("a manifest");
    assert_eq!(
        proofs::declared(&manifest, work.path(), &["src/proved.rs".to_string()]),
        Vec::<String>::new()
    );

    let scratch = tempfile::tempdir().expect("a directory Verus reads from");
    let proof = Proof {
        file: "src/proved.rs".to_string(),
        verified: 1,
        mutants: Vec::new(),
        includes: vec!["spec/order.rs".to_string()],
    };
    let changed = SPECIFICATION.replace("    1", "    0");
    let read = proofs::staged_changed(
        scratch.path(),
        work.path(),
        &proof,
        PROVED,
        Some(("spec/order.rs", &changed)),
    )
    .expect("laid out");
    assert_eq!(
        std::fs::read_to_string(&read).expect("the proved file is there"),
        PROVED
    );
    let reached = read
        .parent()
        .expect("the proved file has a directory")
        .join("../spec/order.rs");
    assert_eq!(
        std::fs::read_to_string(&reached).expect("the specification is there"),
        changed
    );
    proofs::staged(scratch.path(), work.path(), &proof, PROVED).expect("laid out again");
    assert_eq!(
        std::fs::read_to_string(reached).expect("the specification is there"),
        SPECIFICATION
    );
}

#[test]
fn a_commit_that_edits_an_included_specification_with_code_is_refused() {
    let work = tempfile::tempdir().expect("a work tree");
    let root = work.path();
    let hooks = root.join("no-hooks");
    let hooks = hooks.to_str().expect("the directory is named in UTF-8");
    let setup: [&[&str]; 5] = [
        &["init", "-q"],
        &["config", "user.name", "t"],
        &["config", "user.email", "t@example.com"],
        &["config", "commit.gpgsign", "false"],
        &["config", "core.hooksPath", hooks],
    ];
    for args in setup {
        git(root, args);
    }
    tree(root);
    git(root, &["add", "-A"]);
    git(
        root,
        &[
            "commit",
            "-q",
            "-m",
            "feat: Prove a file against what it includes",
        ],
    );

    put(
        root,
        "spec/order.rs",
        &SPECIFICATION.replace("    1", "    2"),
    );
    put(
        root,
        "src/proved.rs",
        &PROVED.replace("    a\n", "    a + 0\n"),
    );
    git(root, &["add", "-A"]);
    git(
        root,
        &[
            "commit",
            "-q",
            "-m",
            "fix: Change both\n\n- Spec: the order was wrong",
        ],
    );

    let refused = judged_ranges(
        &Repository::new(root),
        &Declared::default(),
        &["HEAD~1..HEAD".to_string()],
    )
    .expect("the range is read");
    assert_eq!(refused.len(), 1, "{refused:?}");
    let problems = refused[0].problems.join("\n");
    assert!(
        problems.contains("spec/order.rs: a specification a proof includes"),
        "{problems}"
    );
    assert!(problems.contains("src/proved.rs: its code"), "{problems}");
}
