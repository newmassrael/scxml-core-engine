// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The digest the crate states is the one its documentation says: of the manifest and
//! the sources of every crate of this repository the runtime's manifest reaches, and
//! of no other file. The crates are read off the manifests here, and the files off
//! their directories, so a crate the runtime comes to link, or one it leaves, that the
//! build script's list does not follow is found.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The directory the crates of the Rust runtime stand in.
fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package stands beside the others")
        .to_path_buf()
}

/// The crates beside this one the manifest of `name` names by a path, in a table a
/// build of it reads: a test of a crate links what no program does.
fn linked_by(name: &str) -> Vec<String> {
    let path = crates_dir().join(name).join("Cargo.toml");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let manifest: toml::Table = text
        .parse()
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let of_targets = manifest
        .get("target")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|targets| targets.values())
        .filter_map(toml::Value::as_table);
    std::iter::once(&manifest)
        .chain(of_targets)
        .flat_map(|tables| ["dependencies", "build-dependencies"].map(|table| tables.get(table)))
        .flatten()
        .filter_map(toml::Value::as_table)
        .flat_map(|dependencies| dependencies.values())
        .filter_map(|dependency| dependency.get("path")?.as_str())
        .map(|path| {
            path.strip_prefix("../")
                .unwrap_or_else(|| panic!("{name} names {path}, which is not beside it"))
                .to_string()
        })
        .collect()
}

/// Every crate a build of the runtime may compile from this repository.
fn crates_of_the_runtime() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending = vec!["runtime".to_string()];
    while let Some(name) = pending.pop() {
        if found.insert(name.clone()) {
            pending.extend(linked_by(&name));
        }
    }
    found
}

/// Adds the file `path`, named `name`, or every file under it, to `files`.
fn collect(name: &str, path: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    if path.is_dir() {
        for entry in fs::read_dir(path).expect("a directory") {
            let entry = entry.expect("an entry");
            let within = entry.file_name();
            let within = within.to_str().expect("a name of text");
            collect(&format!("{name}/{within}"), &entry.path(), files);
        }
    } else if path.is_file() {
        files.insert(name.to_string(), fs::read(path).expect("a file"));
    }
}

fn hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn the_digest_is_of_the_manifest_and_the_sources_of_each() {
    let crates = crates_of_the_runtime();
    for name in ["runtime", "runtime-digest", "forge-runtime", "decimal"] {
        assert!(crates.contains(name), "{name} is linked: {crates:?}");
    }
    let mut files = BTreeMap::new();
    for name in &crates {
        for of_a_build in ["Cargo.toml", "build.rs", "src", "generated"] {
            let path = crates_dir().join(name).join(of_a_build);
            collect(&format!("{name}/{of_a_build}"), &path, &mut files);
        }
    }
    let printed: String = files
        .iter()
        .map(|(name, bytes)| format!("{}  {name}\n", hex(bytes)))
        .collect();
    assert_eq!(
        sce_rust_runtime_digest::SOURCE_DIGEST,
        hex(printed.as_bytes()),
        "the digest is of the files of {crates:?}"
    );
}
