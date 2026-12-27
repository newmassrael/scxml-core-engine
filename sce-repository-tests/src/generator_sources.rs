// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Where the sources of the generator are, and the tests of the generator and of the repository.
//!
//! The generator is every package of the workspace under `sce-build/`
//! (docs/adr/0245). A check that walks its sources used to start from the
//! `src` beside its own manifest, which was all of them while the generator
//! was one package. Such a walk does not fail when files leave that directory:
//! it reads fewer, finds nothing wrong in them and passes. So no check names a
//! directory. It asks here, the packages are what the workspace's manifest
//! says they are, and one that gives no source is an error.
//!
//! The tests stand in three packages, `sce-build`, `sce-forge-goldens` and
//! `sce-repository-tests`, and a check of what tests do asks here for all of
//! them: one that names the directory it lies in itself would stop seeing a test
//! the day it moves to another.
//!
//! The checkout is a parameter: an integration test has it from its own
//! manifest, and the unit tests of the generator's crates, which include this
//! file by path, from the constant their crate has for it.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// One package of the generator.
pub struct Package {
    pub name: String,
    /// The directory of its library's root file, which its modules are under.
    pub root: PathBuf,
}

/// The packages of the generator, in the order the workspace names them: its
/// members under `sce-build/`. `sce-build-wasm` is beside that directory and
/// not in it.
pub fn packages(checkout: &Path) -> Vec<Package> {
    let workspace = manifest(checkout);
    let packages: Vec<Package> = workspace["workspace"]["members"]
        .as_array()
        .expect("the workspace lists its members")
        .iter()
        .filter_map(|member| member.as_str())
        .filter(|member| Path::new(member).starts_with("sce-build"))
        .map(|member| {
            let package = checkout.join(member);
            Package {
                name: manifest(&package)["package"]["name"]
                    .as_str()
                    .unwrap_or_else(|| panic!("{member}/Cargo.toml names its package"))
                    .to_string(),
                root: source_root(&package),
            }
        })
        .collect();
    assert!(
        !packages.is_empty(),
        "the workspace at {} has no member under sce-build/, so nothing here is the generator",
        checkout.display()
    );
    packages
}

/// The directory a package's modules are under: that of its library's root
/// file, which is `src/lib.rs` where the manifest says nothing else.
pub fn source_root(package: &Path) -> PathBuf {
    let manifest = manifest(package);
    let library = manifest
        .get("lib")
        .and_then(|library| library.get("path"))
        .and_then(|path| path.as_str())
        .unwrap_or("src/lib.rs");
    package
        .join(library)
        .parent()
        .expect("a file of a package is in a directory")
        .to_path_buf()
}

/// Every Rust source of the generator, sorted. Each package gives at least one:
/// a package that gives none is one the walk does not read, and what it holds
/// would pass every check that walks.
pub fn files(checkout: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for package in packages(checkout) {
        let of_the_package = rust_files_under(&package.root);
        assert!(
            !of_the_package.is_empty(),
            "the package `{}` gives no source under {}, so a check of the generator's sources \
             would pass without reading it",
            package.name,
            package.root.display()
        );
        files.extend(of_the_package);
    }
    files.sort();
    files
}

/// The directories of the integration tests, from the root of the checkout: the generator's, that
/// of its goldens and the repository's.
const TEST_DIRECTORIES: [&str; 3] = [
    "sce-build/tests",
    "sce-forge-goldens/tests",
    "sce-repository-tests/tests",
];

/// Each file of integration tests of the generator and of the repository, sorted: the root of a
/// target, or a module of a group of them (`crate::test_groups`). Each directory gives at least
/// one, as each package of [`files`] does.
pub fn test_sources(checkout: &Path) -> Vec<PathBuf> {
    let mut sources = Vec::new();
    for directory in TEST_DIRECTORIES {
        let directory = checkout.join(directory);
        let before = sources.len();
        sources.extend(
            std::fs::read_dir(&directory)
                .unwrap_or_else(|e| panic!("read {}: {e}", directory.display()))
                .map(|entry| entry.expect("a directory entry").path())
                .filter(|path| path.extension().is_some_and(|extension| extension == "rs")),
        );
        assert!(
            sources.len() > before,
            "{} holds no test, so a check of the tests would pass without reading them",
            directory.display()
        );
    }
    sources.sort();
    sources
}

/// Every Rust file of those tests, sorted: the tests themselves, the roots of the groups that
/// compile them, and what they share, which is `sce-build/tests/common` and the library of
/// `sce-repository-tests`.
pub fn test_files(checkout: &Path) -> Vec<PathBuf> {
    let mut files = rust_files_under(&checkout.join("sce-build/tests"));
    files.extend(rust_files_under(&checkout.join("sce-forge-goldens")));
    files.extend(rust_files_under(&checkout.join("sce-repository-tests")));
    files.sort();
    files
}

/// Every `.rs` file under `dir`, however deep, sorted.
pub fn rust_files_under(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        let entries =
            std::fs::read_dir(&next).unwrap_or_else(|e| panic!("read {}: {e}", next.display()));
        for entry in entries {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn manifest(package: &Path) -> toml::Table {
    let path = package.join("Cargo.toml");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
        .parse()
        .unwrap_or_else(|e| panic!("{} is TOML: {e}", path.display()))
}
