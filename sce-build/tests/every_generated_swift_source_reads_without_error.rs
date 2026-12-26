// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Swift output for every build of a product line is merged from the
//! sources its variants generate, read with tree-sitter-swift (ADR 0057 §10),
//! and a source the reader reads with an error is refused. So every Swift
//! source the generator writes must read without one: a template that writes
//! what the reader cannot read fails here, and not in a consumer's build of a
//! gated document.
//!
//! The sources are the generated ones the tree commits under `backends/swift`,
//! and those of every tree a manifest of `tools/codegen/trees/` places there
//! and the checkout does not commit: a build output of the Swift packages
//! (docs/adr/0097, the amendment of 2026-12-16), which is not in the checkout
//! to be read, so each is materialized here from its actions, as a package's
//! build writes it (`sce-codegen materialize`), through this machine's action
//! cache. A result the cache holds is the one its action gives (docs/adr/0097,
//! section 5; `a_declared_tree_reproduces_its_committed_tree` holds that), so
//! the sources read are the generator's whether they ran here or were kept.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::action::tree::trees;
use sce_build::variant_dialect::swift::unreadable;

/// The first line of every file the generator writes.
const GENERATED: &str = "// SCE-GENERATED — DO NOT EDIT";

/// Where the Swift packages lie, under the checkout.
const SWIFT: &str = "backends/swift";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Every `.swift` file under `dir`, SwiftPM's build output aside.
fn swift_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != ".build") {
                swift_files(&path, out);
            }
        } else if path
            .extension()
            .is_some_and(|extension| extension == "swift")
        {
            out.push(path);
        }
    }
}

/// `sce-codegen materialize <tree> --into <into>`.
fn materialize(tree: &str, into: &Path) {
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("materialize")
        .arg(tree)
        .arg("--into")
        .arg(into)
        .arg("--jobs")
        .arg(common::materialized::jobs())
        .current_dir(repo_root())
        .output()
        .expect("sce-codegen runs");
    assert!(
        out.status.success(),
        "materialize {tree} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn every_generated_swift_source_reads_without_error() {
    let root = repo_root();
    let mut files = Vec::new();
    swift_files(&root.join(SWIFT), &mut files);

    // The trees under `backends/swift` the checkout does not commit.
    let built = tempfile::tempdir().expect("a directory to materialize into");
    let mut materialized = Vec::new();
    for manifest in &trees(&root).expect("the tree manifests read") {
        let head = &manifest.tree;
        if head.committed
            || !head
                .roots
                .iter()
                .any(|tree_root| tree_root.starts_with(SWIFT))
        {
            continue;
        }
        let into = built.path().join(&head.name);
        materialize(&head.name, &into);
        swift_files(&into, &mut files);
        materialized.push(head.name.clone());
    }
    assert!(
        !materialized.is_empty(),
        "no tree a manifest declares under {SWIFT} is a build output"
    );

    files.sort();
    let mut read = 0;
    let mut errors = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).expect("a Swift source");
        if text.lines().next() != Some(GENERATED) {
            continue;
        }
        read += 1;
        if let Some(error) = unreadable(&text) {
            errors.push(format!("{}: {error}", file.display()));
        }
    }
    // Held to something: the trees write hundreds of Swift sources.
    assert!(
        read > 100,
        "only {read} generated Swift sources found under {SWIFT} and in the trees {}",
        materialized.join(", ")
    );
    assert!(
        errors.is_empty(),
        "{} of {read} generated Swift sources read with an error:\n{}",
        errors.len(),
        errors.join("\n")
    );
}
