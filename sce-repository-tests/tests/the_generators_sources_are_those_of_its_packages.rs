// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What every walk of the generator's sources is given
//! (`common::generator_sources`): the files of each package of the workspace
//! under `sce-build/`, wherever its library stands, and never the files of
//! some of them without a word.
//!
//! The packages are those of a checkout made here, laid out as the cut of
//! docs/adr/0245 lays them out: the core keeps `sce-build/src` with a manifest
//! of its own in it, the command line has its library under `crates/facade`,
//! and a crate cut out is a directory of `crates` with a `src`.

use sce_repository_tests as common;

use common::generator_sources::{files, packages};
use std::path::{Path, PathBuf};

/// The members of the made workspace: the directory of each, what its manifest
/// says of the library, and its sources.
type Members<'a> = &'a [(&'a str, &'a str, &'a [&'a str])];

const CUT: Members = &[
    (
        "sce-build",
        "[lib]\npath = \"crates/facade/lib.rs\"\n",
        &["crates/facade/lib.rs", "crates/facade/cli/mod.rs"],
    ),
    (
        "sce-build/src",
        "[lib]\npath = \"lib.rs\"\n",
        &["lib.rs", "forge/mod.rs"],
    ),
    ("sce-build/crates/diagram", "", &["src/lib.rs"]),
    ("sce-build-wasm", "", &["src/lib.rs"]),
    ("tools/other", "", &["src/lib.rs"]),
];

fn checkout(members: Members) -> tempfile::TempDir {
    let made = tempfile::tempdir().expect("a directory for the checkout");
    let list: Vec<String> = members
        .iter()
        .map(|(dir, _, _)| format!("{dir:?}"))
        .collect();
    write(
        &made.path().join("Cargo.toml"),
        &format!("[workspace]\nmembers = [{}]\n", list.join(", ")),
    );
    for (dir, library, sources) in members {
        let package = made.path().join(dir);
        let name = dir.replace('/', "-");
        write(
            &package.join("Cargo.toml"),
            &format!("[package]\nname = \"{name}\"\n\n{library}"),
        );
        for source in *sources {
            write(&package.join(source), "");
        }
    }
    made
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a file is in a directory"))
        .and_then(|()| std::fs::write(path, text))
        .unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

/// `paths` from the root of `checkout`, as the repository writes one.
fn from_the_root(checkout: &Path, paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|path| {
            path.strip_prefix(checkout)
                .unwrap_or_else(|_| panic!("{} is outside the checkout", path.display()))
                .iter()
                .map(|part| part.to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect()
}

/// Every package under `sce-build/` gives its sources, from the directory of
/// its library's root file, and no package beside it does.
#[test]
fn a_walk_is_given_the_sources_of_every_package_of_the_generator() {
    let made = checkout(CUT);
    let names: Vec<String> = packages(made.path())
        .into_iter()
        .map(|package| package.name)
        .collect();
    assert_eq!(
        names,
        ["sce-build", "sce-build-src", "sce-build-crates-diagram"]
    );
    assert_eq!(
        from_the_root(made.path(), &files(made.path())),
        [
            "sce-build/crates/diagram/src/lib.rs",
            "sce-build/crates/facade/cli/mod.rs",
            "sce-build/crates/facade/lib.rs",
            "sce-build/src/forge/mod.rs",
            "sce-build/src/lib.rs",
        ]
    );
}

/// A package whose sources are not where its manifest says is not passed over:
/// the walk ends there, and with it the check that asked for it.
#[test]
#[should_panic(expected = "the package `sce-build-crates-diagram` gives no source under ")]
fn a_package_that_gives_no_source_ends_the_walk() {
    let mut members = CUT.to_vec();
    members[2].2 = &["src/README.md"];
    files(checkout(&members).path());
}

/// A workspace whose generator is somewhere else than under `sce-build/` ends
/// the walk too, which would otherwise be given nothing to read.
#[test]
#[should_panic(expected = "has no member under sce-build/")]
fn a_workspace_without_the_generator_ends_the_walk() {
    files(checkout(&CUT[3..]).path());
}

/// This checkout: the package `sce-build` is one of them, and the root of each
/// holds the file its library starts from.
#[test]
fn the_packages_of_this_checkout_start_where_they_say() {
    let checkout = common::repository::root();
    let packages = packages(&checkout);
    assert!(
        packages.iter().any(|package| package.name == "sce-build"),
        "the package sce-build is not among those of the generator"
    );
    let files = files(&checkout);
    for package in &packages {
        let start = package.root.join("lib.rs");
        assert!(
            files.contains(&start),
            "`{}` starts from {}, which the walk does not give",
            package.name,
            start.display()
        );
    }
}
