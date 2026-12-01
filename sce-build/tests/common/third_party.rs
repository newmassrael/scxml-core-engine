// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Where a suite finds the tree of an upstream source (docs/adr/0176).
//!
//! `third_party/dependencies.json` names every upstream source a build reads,
//! and `cmake/SCEThirdParty.cmake` is the one implementation of fetching one
//! into the content-addressed store. A suite that compiles against a tree runs
//! no configure, so it asks the module's script mode for the tree's path, once
//! per name and test binary, and spells no version, hash or path of its own.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::{Mutex, OnceLock};

/// The record of every upstream source.
pub fn record() -> PathBuf {
    super::repository::root().join("third_party/dependencies.json")
}

/// The module that reads the record and fetches what it names.
pub fn module() -> PathBuf {
    super::repository::root().join("cmake/SCEThirdParty.cmake")
}

/// `cmake -D<definition> -P cmake/SCEThirdParty.cmake`: the module in script
/// mode, run from the repository's root.
pub fn run_module(definition: &str) -> Output {
    Command::new("cmake")
        .arg(format!("-D{definition}"))
        .arg("-P")
        .arg(module())
        .current_dir(super::repository::root())
        .output()
        .unwrap_or_else(|e| panic!("run cmake -D{definition} -P cmake/SCEThirdParty.cmake: {e}"))
}

/// The tree of the upstream source `name`: the store's tree of a fetched one,
/// the committed directory of a committed one, as the module answers it. Asked
/// the first time a test of this binary names it and reused after. Panics, with
/// what the module said, when it gives no tree.
pub fn third_party_dir(name: &str) -> PathBuf {
    static TREES: OnceLock<Mutex<BTreeMap<String, PathBuf>>> = OnceLock::new();
    let trees = TREES.get_or_init(|| Mutex::new(BTreeMap::new()));
    // A test that panicked while holding the lock left the map as it was, and
    // a tree is in it only once the module answered it.
    let mut trees = trees.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(tree) = trees.get(name) {
        return tree.clone();
    }
    let out = run_module(&format!("SCE_THIRD_PARTY={name}"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    let tree = if out.status.success() {
        tree_named(&stdout, name)
    } else {
        None
    };
    let Some(tree) = tree else {
        panic!(
            "cmake -DSCE_THIRD_PARTY={name} -P cmake/SCEThirdParty.cmake gave no tree of {name} \
             (exit {:?}):\n{stdout}{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
    };
    assert!(
        tree.is_dir(),
        "cmake/SCEThirdParty.cmake answered {} for {name}, which is not a directory",
        tree.display()
    );
    trees.insert(name.to_string(), tree.clone());
    tree
}

/// The path on the `<name>\t<path>` line the script mode prints for `name`.
fn tree_named(stdout: &str, name: &str) -> Option<PathBuf> {
    stdout.lines().find_map(|line| {
        let (named, path) = line.split_once('\t')?;
        (named == name).then(|| PathBuf::from(path))
    })
}
