// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The runtime crates a generated Rust file names, built from this tree for a
//! suite that compiles generated files with `rustc` itself.
//!
//! A unit names the forge runtime wherever its type is a key of a map
//! (docs/adr/0108, D6 item 4), holds a bounded text or a list, can fail or
//! computes an integer operation the interval analysis proved, and it names
//! the portable crate's types through the runtime's `portable` re-export, never
//! the crate itself (docs/adr/0053, amendment of 2026-12-07). A crate of
//! generated files is compiled against the runtime alone, at the version the
//! workspace tests, so a unit that named another crate does not compile.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// The crates [`rustc_flags`] builds and finds, by the name `rustc` links each
/// under: the runtime alone, the one crate a consumer of a generated unit
/// declares.
const CRATES: [&str; 1] = ["sce_forge_runtime"];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Build the crates a generated file names, once, under `scratch`, and answer
/// the flags that make `rustc` find them.
///
/// The crate that depends on them is a scratch one that is its own workspace and
/// carries a copy of the workspace's lock file, so cargo resolves the versions
/// the workspace resolved and, offline, from the cache the workspace filled
/// ([`sce_repository_tests::run_cargo_offline_first`]). What it built is read from cargo's own
/// artifact messages, not guessed from a file name, and the directory holds
/// only this run's build, so there is one candidate for every crate a flag has
/// to find.
pub fn rustc_flags(scratch: &Path) -> Vec<String> {
    rustc_flags_with(scratch, &[])
}

/// [`rustc_flags`], the runtime built with `features` besides the heap tier:
/// `ticks` for a unit generated to count the ticks it spends (docs/adr/0169,
/// D2 item 5).
pub fn rustc_flags_with(scratch: &Path, features: &[&str]) -> Vec<String> {
    built_flags(scratch, features, false)
}

/// [`rustc_flags`] for a generated statechart, which names the statechart
/// runtime, in its default features, beside the forge runtime.
pub fn statechart_rustc_flags(scratch: &Path) -> Vec<String> {
    built_flags(scratch, &[], true)
}

fn built_flags(scratch: &Path, features: &[&str], statechart: bool) -> Vec<String> {
    let root = repo_root();
    let statechart_dependency = if statechart {
        format!(
            "sce-rust-runtime = {{ path = {:?} }}\n",
            root.join("backends/rust/runtime").to_string_lossy()
        )
    } else {
        String::new()
    };
    let features: Vec<String> = std::iter::once("alloc")
        .chain(features.iter().copied())
        .map(|feature| format!("{feature:?}"))
        .collect();
    let crate_dir = scratch.join("runtime");
    std::fs::create_dir_all(crate_dir.join("src")).expect("mkdir");
    // The crate names each dependency it declares: one it only declared is an
    // unused dependency to cargo, which a build that denies warnings refuses.
    let named = if statechart {
        "use sce_forge_runtime as _;\nuse sce_rust_runtime as _;\n"
    } else {
        "use sce_forge_runtime as _;\n"
    };
    std::fs::write(crate_dir.join("src/lib.rs"), named).expect("write lib.rs");
    std::fs::write(
        crate_dir.join("Cargo.toml"),
        format!(
            "[package]\n\
             name = \"sce-rustc-runtime\"\n\
             version = \"0.0.0\"\n\
             edition = \"2021\"\n\
             publish = false\n\
             \n\
             [lib]\n\
             path = \"src/lib.rs\"\n\
             \n\
             # The one crate the generated files name, with the heap tier the\n\
             # conformance crate builds it with.\n\
             [dependencies]\n\
             sce-forge-runtime = {{ path = {forge:?}, default-features = false, features = [{features}] }}\n\
             {statechart_dependency}\
             \n\
             [workspace]\n",
            forge = root.join("backends/rust/forge-runtime").to_string_lossy(),
            features = features.join(", "),
        ),
    )
    .expect("write Cargo.toml");
    let target = scratch.join("target");
    let manifest = crate_dir.join("Cargo.toml");
    let built = sce_repository_tests::run_cargo_offline_first(&crate_dir, || {
        let mut cmd = Command::new("cargo");
        cmd.arg("build")
            .arg("--message-format=json")
            .arg("--manifest-path")
            .arg(&manifest)
            .env("CARGO_TARGET_DIR", &target);
        cmd
    });
    assert!(
        built.output.status.success(),
        "the runtime crates a generated Rust file names do not build:\n{}",
        String::from_utf8_lossy(&built.output.stderr)
    );

    let stdout = String::from_utf8_lossy(&built.output.stdout);
    // Each library cargo built, by the crate name `rustc` links it under, as
    // cargo's artifact messages name its files.
    let artifacts: Vec<serde_json::Value> = stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|message| message["reason"] == "compiler-artifact")
        .collect();
    let rlibs: Vec<(String, PathBuf)> = artifacts
        .iter()
        .filter_map(|message| {
            let name = message["target"]["name"].as_str()?.replace('-', "_");
            let rlib = message["filenames"]
                .as_array()?
                .iter()
                .filter_map(|file| file.as_str())
                .find(|file| file.ends_with(".rlib"))?;
            Some((name, PathBuf::from(rlib)))
        })
        .collect();
    // The directory of every library built, `heapless` among them, which a crate
    // `--extern` names depends on: what `rustc` searches for a dependency of a
    // dependency, as cargo passes it. Read from where the libraries are, not
    // assumed, since a target or a profile cargo is run under moves them.
    let mut flags = Vec::new();
    let mut searched: Vec<&Path> = Vec::new();
    let libraries = artifacts
        .iter()
        .filter_map(|message| message["filenames"].as_array())
        .flatten()
        .filter_map(|file| file.as_str())
        .map(Path::new)
        // A procedural macro is a dynamic library, which a dependency built
        // on it is looked up through.
        .filter(|file| {
            file.extension()
                .is_some_and(|x| x == "rlib" || x == "so" || x == "dylib" || x == "dll")
        });
    for library in libraries {
        let dir = library
            .parent()
            .expect("a built library lies in a directory");
        if !searched.contains(&dir) {
            searched.push(dir);
            flags.push("-L".to_string());
            flags.push(format!("dependency={}", dir.display()));
        }
    }
    let named = CRATES
        .iter()
        .copied()
        .chain(statechart.then_some("sce_rust_runtime"));
    for crate_name in named {
        let (_, rlib) = rlibs
            .iter()
            .find(|(name, _)| name == crate_name)
            .unwrap_or_else(|| panic!("cargo built no rlib of `{crate_name}`"));
        flags.push("--extern".to_string());
        flags.push(format!("{crate_name}={}", rlib.display()));
    }
    flags
}
