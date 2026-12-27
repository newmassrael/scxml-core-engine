// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A set of Rust codecs generated as a build generates one, for the tests of
//! the bodies a set shares (docs/adr/0225, D4 to D6): each document written to
//! a scratch folder, its sites counted as one set
//! (`body_reads::of_documents`), each generated with its view and the
//! set's count, and the module of the set's shared bodies made of the items
//! the outputs hand up ([`sce_build::compile_rust_shared_bodies`]). It holds
//! what the tests compile the set with as well: a crate of the shared module
//! and some of the codecs, which a build that gates a codec's module under a
//! feature of its own compiles.
#![allow(dead_code)]

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use sce_build::forge::body_reads::BodyReadSites;
use sce_build::forge::shared_bodies;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// A generated set: the Rust of each document, by its codec's name, and the
/// text of the module of its shared bodies, empty where its codecs share none.
pub struct GeneratedSet {
    pub codes: Vec<(String, String)>,
    pub shared: String,
}

impl GeneratedSet {
    /// The code of the document named `name`.
    pub fn code(&self, name: &str) -> &str {
        &self
            .codes
            .iter()
            .find(|(document, _)| document == name)
            .unwrap_or_else(|| panic!("the set holds {name}"))
            .1
    }

    /// The module of the set's shared bodies up to its one function that names
    /// the codecs of the set, which answers the names its chains' sites stand
    /// for (docs/adr/0225, D7, sixteenth amendment) and is printed last: what a
    /// test that holds the bodies to name none of their callers reads.
    pub fn shared_without_names(&self) -> &str {
        match self.shared.split_once("pub fn chain_site_name(") {
            Some((bodies, names)) => {
                assert!(
                    !names.contains("\npub") && !names.contains("\nimpl"),
                    "the module prints an item after the names of its chains:\n{names}"
                );
                bodies
            }
            None => &self.shared,
        }
    }

    /// Every module of the set, by its name: each codec's, then the module of
    /// the shared bodies where the set has one.
    pub fn modules(&self) -> Vec<(&str, &str)> {
        let mut modules: Vec<(&str, &str)> = self
            .codes
            .iter()
            .map(|(name, code)| (name.as_str(), code.as_str()))
            .collect();
        if !self.shared.is_empty() {
            modules.push((shared_bodies::MODULE, self.shared.as_str()));
        }
        modules
    }
}

/// The Rust of each document of `set`, each by its codec's name and its text,
/// each generated with its view, the set written to `dir` and its sites
/// counted as one set where `as_a_set`, and as a document generated alone
/// where not; and the module of the set's shared bodies.
pub fn generated(dir: &Path, set: &[(String, String)], as_a_set: bool) -> GeneratedSet {
    generated_with(dir, set, |sites| ForgeCompileOptions {
        views: true,
        body_reads: if as_a_set {
            sites
        } else {
            BodyReadSites::default()
        },
        ..ForgeCompileOptions::default()
    })
}

/// [`generated`], the set's sites counted as one set and each document
/// generated with the options `options` makes of them: a build's lists of hot
/// and cold codecs among them.
pub fn generated_with(
    dir: &Path,
    set: &[(String, String)],
    options: impl FnOnce(BodyReadSites) -> ForgeCompileOptions,
) -> GeneratedSet {
    let paths: Vec<String> = set
        .iter()
        .map(|(name, text)| {
            let path = dir.join(format!("{name}.scxml"));
            std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
            path.display().to_string()
        })
        .collect();
    let options = options(sce_build::forge::body_reads::of_documents(
        &paths,
        &[],
        |_| true,
    ));
    let mut items = Vec::new();
    let codes = set
        .iter()
        .map(|(name, text)| {
            let output = sce_build::compile_forge_with_imports(
                text,
                DocumentLabel::symmetric(name),
                Language::Rust,
                dir,
                &options,
            )
            .unwrap_or_else(|e| panic!("{name} generates for Rust: {e:?}"));
            let code: String = output
                .files
                .iter()
                .filter(|(file, _)| file.ends_with(".rs"))
                .map(|(_, code)| code.as_str())
                .collect();
            items.extend(output.shared);
            (name.clone(), code)
        })
        .collect();
    let module = sce_build::compile_rust_shared_bodies(&items, &options)
        .unwrap_or_else(|e| panic!("the set's shared bodies print: {e:?}"));
    let shared = module
        .files
        .iter()
        .find(|(file, _)| *file == shared_bodies::file_name())
        .map(|(_, text)| text.clone())
        .unwrap_or_default();
    assert_eq!(
        module.files.len(),
        usize::from(!shared.is_empty()),
        "the module of shared bodies is one file, written where the set shares a body"
    );
    GeneratedSet { codes, shared }
}

/// `code` with its whitespace read as one space.
pub fn flat(code: &str) -> String {
    code.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The name of every function `code` declares, a comment's words aside.
pub fn function_names(code: &str) -> Vec<String> {
    code.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| line.split("fn ").skip(1))
        .map(|after| {
            after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// Whether `rustc` is here to compile a set with; where it is not, the check
/// is given up through [`sce_build::toolchain::require_or_skip`], which fails
/// it in a run that requires its tools.
pub fn rustc_present() -> bool {
    sce_build::toolchain::require_or_skip("rustc", "compile the generated set").is_some()
}

/// Compile, as a library crate that denies every warning, the module of the
/// set's shared bodies and the codecs of `set` named `modules`, each module
/// public, as a crate that gates every other codec of the set under a feature
/// it does not enable compiles it. Answers the compiler's refusal where it
/// refuses the crate. `dir` is a scratch folder of the caller's own.
pub fn compile_alone(dir: &Path, set: &GeneratedSet, modules: &[&str]) -> Result<(), String> {
    compile_alone_with(dir, set, modules, &[])
}

/// [`compile_alone`], the crate built with the features `features` on, as
/// Cargo hands `rustc` a package's features (`--cfg feature="..."`).
pub fn compile_alone_with(
    dir: &Path,
    set: &GeneratedSet,
    modules: &[&str],
    features: &[&str],
) -> Result<(), String> {
    let mut crate_text = String::new();
    for (name, code) in set.modules() {
        if name == shared_bodies::MODULE || modules.contains(&name) {
            writeln!(crate_text, "pub mod {name} {{\n{code}\n}}").expect("write a module");
        }
    }
    std::fs::create_dir_all(dir).expect("a build folder");
    std::fs::write(dir.join("lib.rs"), crate_text).expect("write the crate");
    let compiled = Command::new("rustc")
        .args([
            "--edition",
            "2021",
            "--crate-type",
            "lib",
            "--emit",
            "metadata",
            "-D",
            "warnings",
            "lib.rs",
        ])
        .args(super::rust_runtime::rustc_flags(&dir.join("runtime")))
        .args(
            features
                .iter()
                .flat_map(|feature| ["--cfg".to_string(), format!("feature=\"{feature}\"")]),
        )
        .current_dir(dir)
        .output()
        .expect("run rustc");
    if compiled.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&compiled.stderr).into_owned())
    }
}
