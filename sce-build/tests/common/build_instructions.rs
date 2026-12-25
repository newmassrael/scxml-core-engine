// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a build script of the generator told cargo, held to what the tree
//! determines.
//!
//! Each script keeps the instructions it gives in `build_instructions.txt` of
//! its `OUT_DIR` as well (`keep_instructions` of
//! `sce-build/src/build_support.rs`), because the file cargo keeps them in is in
//! cargo's own build directory, whose layout moved between releases. They are
//! the whole of what a script can tell the compiler; the other files it writes
//! into `OUT_DIR` are copies of files of the tree and the registries that
//! compile the templates and the standard library in from those copies, which
//! the dep-info test of `generator_source_witness.rs` holds to the witness.
//!
//! `OUT_DIR` is a crate's own, and each crate of the generator has a script
//! (docs/adr/0245), so each asks this of its own: the topmost in an integration
//! test, the core in a unit test, which includes this file by path.

// Every test binary that declares `mod common` compiles this file, and one of
// them asks it.
#![allow(dead_code)]

use std::path::Path;

/// One build script, and what it may say.
pub struct BuildScript<'a> {
    /// The `OUT_DIR` of its crate.
    pub out_dir: &'a Path,
    /// The directory of its crate's manifest, which cargo reads a watched path
    /// against.
    pub package: &'a Path,
    /// The root of the checkout.
    pub root: &'a Path,
    /// Each variable it sets, with the value this tree gives it: all of them,
    /// so that one it stopped setting is found as one it began to set is.
    pub derived: &'a [(&'a str, &'a str)],
    /// The files and directories of the checkout the generator is built or run
    /// from, by their paths from its root.
    pub inputs: &'a [&'a str],
}

impl BuildScript<'_> {
    /// Panics unless the script set exactly the variables [`Self::derived`]
    /// names, to the values it gives them, and watched only paths of
    /// [`Self::inputs`].
    pub fn says_only_what_the_tree_determines(&self) {
        let instructions = self.instructions();
        let root = self
            .root
            .canonicalize()
            .expect("the checkout has a canonical path");
        let mut set = Vec::new();
        let mut stray = Vec::new();
        for (kind, value) in &instructions {
            match kind.as_str() {
                "rustc-env" => {
                    let (name, given) = value.split_once('=').unwrap_or((value.as_str(), ""));
                    match self.derived.iter().find(|(known, _)| *known == name) {
                        Some((known, expected)) => {
                            assert_eq!(
                                given, *expected,
                                "the build script set {name} to a value this tree does not give it"
                            );
                            set.push(*known);
                        }
                        None => stray.push(format!("rustc-env {value}")),
                    }
                }
                "rerun-if-changed" => {
                    // Relative to the package, so the watch names the same file
                    // in a copy of the tree at another path (`watch` of
                    // build_support.rs).
                    if Path::new(value).is_absolute() {
                        stray.push(format!("rerun-if-changed {value} (an absolute path)"));
                        continue;
                    }
                    let path = self.package.join(value).canonicalize().unwrap_or_else(|e| {
                        panic!("the build script watches {value}, which is not on disk: {e}")
                    });
                    let input = path.strip_prefix(&root).is_ok_and(|relative| {
                        self.inputs.iter().any(|input| relative.starts_with(input))
                    });
                    if !input {
                        stray.push(format!("rerun-if-changed {}", path.display()));
                    }
                }
                _ => stray.push(format!("{kind} {value}")),
            }
        }
        assert!(
            stray.is_empty(),
            "the build script hands the compiler something this tree does not \
             determine, so two builds of the same sources can differ by it. Derive \
             it from the sources (and name it in `derived` with what it is \
             derived from), or leave it out of the build:\n  {}",
            stray.join("\n  ")
        );
        let expected: Vec<&str> = self.derived.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            set, expected,
            "the variables the build script set are not those the tree determines"
        );
    }

    /// The instructions the script gave for the compilation this test belongs
    /// to, as `(instruction, value)` pairs: `cargo:rustc-env=K=V` reads as
    /// `("rustc-env", "K=V")`.
    fn instructions(&self) -> Vec<(String, String)> {
        let kept = self.out_dir.join("build_instructions.txt");
        let text = std::fs::read_to_string(&kept).unwrap_or_else(|e| {
            panic!(
                "the build script keeps its instructions at {}, and it could not \
                 be read: {e}",
                kept.display()
            )
        });
        text.lines()
            .filter_map(|line| {
                let rest = line
                    .strip_prefix("cargo::")
                    .or_else(|| line.strip_prefix("cargo:"))?;
                let (instruction, value) = rest.split_once('=')?;
                Some((instruction.to_string(), value.to_string()))
            })
            .collect()
    }
}
