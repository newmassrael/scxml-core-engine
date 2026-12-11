// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! No committed Rust tree joins texts by handing one `format!` to another.
//!
//! The Rust emitter wrote `a + b + c` as a `format!` for each `+`, each
//! handed to the next as an argument:
//! `format!("{}{}", format!("{}{}", a, b), c)`. Clippy warns on every one of
//! them (`clippy::format_in_format_args`, warn by default), and each makes a
//! `String` of a prefix only to copy it into the next. Measured on a consumer's
//! generated statecharts: sixteen warnings, a chain of five among them. The
//! emitter now writes one `format!` over every operand of the chain
//! (`rust_concatenation` in sce-build/src/forge/expr.rs), and its spelling is
//! held by the unit tests beside it; this holds what is committed, every Rust
//! file of every tree a manifest of `tools/codegen/trees` declares committed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sce_build::action::materialize::is_generated_file;
use sce_build::action::tree::trees;

/// What a chain of two `+` used to be written as.
const NESTED: &str = "format!(\"{}{}\", format!(";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The directory a root pattern of a manifest lists: its components before
/// the first that holds `*`.
fn listed_directory(pattern: &str) -> String {
    pattern
        .split('/')
        .take_while(|component| !component.contains('*'))
        .collect::<Vec<_>>()
        .join("/")
}

/// Every `.rs` file under `dir`, into `found`.
fn rust_files_under(dir: &Path, found: &mut BTreeSet<PathBuf>) {
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in std::fs::read_dir(&current).expect("a directory of a tree reads") {
            let entry = entry.expect("an entry");
            let kind = entry.file_type().expect("the kind of an entry");
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|e| e == "rs") {
                found.insert(path);
            }
        }
    }
}

#[test]
fn no_committed_rust_tree_hands_a_format_to_a_format() {
    let root = repo_root();
    let manifests = trees(&root).expect("the tree manifests read");
    let mut files = BTreeSet::new();
    for manifest in manifests.iter().filter(|m| m.tree.committed) {
        for pattern in &manifest.tree.roots {
            let dir = root.join(listed_directory(pattern));
            if dir.is_dir() {
                rust_files_under(&dir, &mut files);
            }
        }
    }
    let mut generated = 0usize;
    let mut nested = Vec::new();
    for file in &files {
        if !is_generated_file(file).expect("a file of a tree reads") {
            continue;
        }
        generated += 1;
        let text = std::fs::read_to_string(file).expect("a generated Rust file is UTF-8");
        for (number, line) in text.lines().enumerate() {
            if line.contains(NESTED) {
                nested.push(format!(
                    "{}:{}: {}",
                    file.strip_prefix(&root).unwrap_or(file).display(),
                    number + 1,
                    line.trim()
                ));
            }
        }
    }
    // The committed Rust trees (the runtime's engine, the link runtime, Mesh,
    // the seam conformance crate, the specs) held more than seventy generated
    // files when this was written: a scan that finds few has lost its way.
    assert!(
        generated >= 40,
        "only {generated} generated Rust file(s) were found in the committed trees: \
         the scan is broken, not the trees"
    );
    assert!(
        nested.is_empty(),
        "{} line(s) of committed generated Rust hand a `format!` to another \
         (clippy::format_in_format_args); regenerate the tree:\n  {}",
        nested.len(),
        nested.join("\n  ")
    );
}
