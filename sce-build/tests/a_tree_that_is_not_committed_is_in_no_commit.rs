// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A declared tree that says `committed = false` is in no commit, and git
//! ignores every file it writes (docs/adr/0097).
//!
//! Such a tree is a build output. It is written into a checkout by the build
//! that compiles it or by `scripts/materialize.sh`, at the paths the sources
//! beside it are read from, so a copy git does not ignore is one `git add -A`
//! commits, and a committed copy is one the next template change leaves stale
//! while it is compiled as if it were the generator's output of today. Every
//! manifest of `tools/codegen/trees` is read, whatever language writes the tree
//! and whichever build does, so a tree that leaves the repository next is held
//! without a line here.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use sce_build::action::materialize::is_generated_file;
use sce_build::action::tree::{trees, TreeManifest};

/// The path `pattern` stands for with every name it leaves open written out as
/// one: `{document}` and `*` each become `a_document`.
fn spelled_out(pattern: &str) -> String {
    let mut path = String::new();
    let mut inside = false;
    for c in pattern.chars() {
        match c {
            '{' => inside = true,
            '}' => {
                inside = false;
                path.push_str("a_document");
            }
            _ if inside => {}
            '*' => path.push_str("a_document"),
            _ => path.push(c),
        }
    }
    path
}

/// A path in each place `manifest` writes a file: each `place` of a generation
/// joined to each of its `keep` patterns, and the index file of each index
/// rule.
fn written_paths(manifest: &TreeManifest) -> Vec<String> {
    let mut paths = Vec::new();
    for rule in &manifest.generation {
        for keep in &rule.keep {
            let pattern = if rule.place.is_empty() {
                keep.clone()
            } else {
                format!("{}/{keep}", rule.place)
            };
            paths.push(spelled_out(&pattern));
        }
    }
    for index in &manifest.index {
        let pattern = if index.file.contains("{dir}") {
            index.file.replace("{dir}", &index.directories)
        } else {
            format!("{}/{}", index.directories, index.file)
        };
        paths.push(spelled_out(&pattern));
    }
    paths
}

/// The reading of a manifest's places on the shapes the manifests write.
///
/// Turns red if `spelled_out` kept a brace or a wildcard, or lost what is
/// outside one.
#[test]
fn a_pattern_is_spelled_out_as_one_path() {
    assert_eq!(
        spelled_out("a/{document}/{document|camel}Sm.kt"),
        "a/a_document/a_documentSm.kt"
    );
    assert_eq!(
        spelled_out("a/*/test_*.rs"),
        "a/a_document/test_a_document.rs"
    );
}

/// No tracked file under the roots of a tree declared `committed = false` is
/// one the generator wrote.
///
/// Turns red if a tree is declared not committed while its files stay in git, or
/// if one is added back with `git add -f`.
#[test]
fn no_file_of_a_tree_that_is_not_committed_is_tracked() {
    let root = common::repository::root();
    let mut read = 0usize;
    let mut committed = Vec::new();
    for manifest in trees(&root).expect("the tree manifests read") {
        let head = manifest.tree;
        if head.committed {
            continue;
        }
        read += 1;
        let mut pathspecs: Vec<String> = Vec::new();
        for tree_root in &head.roots {
            pathspecs.push(format!(":(glob){tree_root}"));
            pathspecs.push(format!(":(glob){tree_root}/**"));
        }
        for except in &head.except {
            pathspecs.push(format!(":(exclude,glob){except}"));
            pathspecs.push(format!(":(exclude,glob){except}/**"));
        }
        let pathspecs: Vec<&str> = pathspecs.iter().map(String::as_str).collect();
        for rel in common::repository::paths_git_tracks(&pathspecs) {
            let path = root.join(&rel);
            if path.is_file() && is_generated_file(&path).expect("a tracked file reads") {
                committed.push(format!("{rel} (tree {})", head.name));
            }
        }
    }
    assert!(
        read >= 15,
        "only {read} tree(s) say `committed = false` — the manifests were not read, or were \
         emptied"
    );
    assert!(
        committed.is_empty(),
        "{} file(s) of a tree declared `committed = false` are committed: remove them from git, \
         since the build that compiles the tree writes it:\n  {}",
        committed.len(),
        committed.join("\n  ")
    );
}

/// Git ignores each file a tree declared `committed = false` writes into the
/// checkout.
///
/// Turns red if the `.gitignore` line of one of those trees' directories goes,
/// or if a generation gains a `place` or a `keep` no line covers.
#[test]
fn git_ignores_what_a_tree_that_is_not_committed_writes() {
    let root = common::repository::root();
    let mut written: BTreeMap<String, String> = BTreeMap::new();
    for manifest in trees(&root).expect("the tree manifests read") {
        if !manifest.tree.committed {
            for path in written_paths(&manifest) {
                written.insert(path, manifest.tree.name.clone());
            }
        }
    }
    assert!(
        written.len() >= 20,
        "only {} path(s) were read out of the manifests of the trees that are not committed — \
         the reading is broken, not the manifests",
        written.len()
    );
    let answered = Command::new("git")
        .args(["check-ignore", "--no-index", "--"])
        .args(written.keys())
        .current_dir(&root)
        .output()
        .expect("run git check-ignore");
    let answered = String::from_utf8_lossy(&answered.stdout).into_owned();
    let ignored: BTreeSet<&str> = answered.lines().collect();
    let open: Vec<String> = written
        .iter()
        .filter(|(path, _)| !ignored.contains(path.as_str()))
        .map(|(path, tree)| format!("{path} (tree {tree})"))
        .collect();
    assert!(
        open.is_empty(),
        "git does not ignore {} path(s) where a tree declared `committed = false` writes, so a \
         copy written into the checkout could be committed:\n  {}",
        open.len(),
        open.join("\n  ")
    );
}
