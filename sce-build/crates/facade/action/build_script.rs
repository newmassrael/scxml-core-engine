// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A package's generated trees, written into its `OUT_DIR` by its build
//! script (ADR 0097, section 4).
//!
//! # The build script is its own generator
//!
//! The checkout is the package's own: this repository, or a package outside
//! it that takes `sce-build` as a build-dependency pinned to a commit and
//! declares its trees in its own `tools/codegen/trees`. Such a checkout holds
//! none of the generator's sources, so the generator is named by what it
//! carries and its runs read the templates and schemas compiled into it
//! ([`Generator::for_checkout`], `crate::run_time_files`).
//!
//! Cargo builds no binary of another package for a build script, and a
//! nested `cargo build` would wait on the lock of the build that runs it. So
//! the build script links this library, which carries every command of
//! `sce-codegen` ([`crate::cli`]), and is the program each generation runs:
//! the action is run as REAPI runs one and as [`Generator`] runs every
//! generation, a command in the checkout with the environment the action
//! declares and nothing else, in a process of its own. Its read set, its exit
//! status and its output are those of `sce-codegen` run on the same
//! arguments, since the same code reads the same arguments.
//!
//! A run is told apart from the build by its first argument, [`READS_FLAG`]:
//! the generator is always started with it, and Cargo starts a build script
//! with none.
//!
//! # What the build watches
//!
//! A build script runs again when a file it names changes. It names the
//! manifests of its trees, every file a generation read, the nearest
//! directory of every file a generation looked for and did not find, and the
//! directories whose listing decided a tree's members
//! ([`ExpandedTree::listed`]), so that a document added to a set reaches the
//! build that compiles the set.
//!
//! # How the crate declares what was placed
//!
//! `#[path]` cannot take `env!("OUT_DIR")`, so the build script writes the
//! declarations of the modules it placed (`#[path = "<absolute path>"] pub mod
//! <name>;`) into `OUT_DIR` ([`write_module_declarations`]), and the crate
//! `include!`s them where it would declare the modules by hand. The modules
//! are what was placed ([`Materialized::modules_in`]), not what a directory
//! holds, so a file the tree no longer writes is no module of the crate.
//!
//! # The steps are the build-script crate's
//!
//! Reading Cargo's variables, telling Cargo what to watch, choosing the
//! modules a build placed and writing their declarations are the steps of
//! `sce-codegen-build` (docs/adr/0111, D6), the crate a build outside this
//! repository runs the `sce-codegen` program through. This module takes the
//! same steps rather than a copy of them, so the two flows cannot drift; what
//! is its own is the trees, their actions and the cache they are answered
//! from.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use sce_codegen_build::{build_variable, modules_in, nearest_directory, rerun_if_changed};
pub use sce_codegen_build::{write_module_declarations, ModuleDeclaration};

use super::generation::{GenerationError, Generator, READS_FLAG};
use super::jobs::Jobs;
use super::materialize::{obtain_all, place, remove_unproduced, MaterializeError};
use super::provenance::{
    self, tree_provenance, GeneratedProvenance, GeneratorRecord, ProvenanceError, PROVENANCE_FILE,
};
use super::store::LocalStore;
use super::tree::{self, ExpandedTree, ManifestError, MANIFEST_DIRECTORY};

/// The directory of `OUT_DIR` the trees are written into, each file at the
/// path it has under the checkout's root.
pub const TREES_DIRECTORY: &str = "sce-trees";

/// What a build script materialized.
#[derive(Clone, Debug)]
pub struct Materialized {
    /// The directory the trees were written into.
    pub into: PathBuf,
    /// Every file written, relative to [`Materialized::into`].
    pub files: BTreeSet<String>,
}

impl Materialized {
    /// The modules of what the trees placed directly in `dir`, a directory
    /// named by its path under the checkout's root, in the order of their
    /// names ([`sce_codegen_build::modules_in`]): a file `<name>.rs` is the
    /// module `name`, and a directory that holds a placed `mod.rs` is the
    /// module of its name, read from that file. The `mod.rs` of `dir` itself
    /// is no module of it, and neither is a file of any other kind, a
    /// directory without a placed `mod.rs`, or a name no module can have.
    pub fn modules_in(&self, dir: &str) -> Vec<ModuleDeclaration> {
        modules_in(&self.into, self.files.iter().map(String::as_str), dir)
    }
}

/// Why a build script wrote no trees.
#[derive(Debug, thiserror::Error)]
pub enum BuildScriptError {
    /// A step of the build-script crate did not happen: a variable Cargo
    /// gives a build script is not set.
    #[error("{0}")]
    Build(#[from] sce_codegen_build::Error),
    #[error(
        "no checkout above {0} declares its trees in {MANIFEST_DIRECTORY}: a package that \
         materializes trees builds from the checkout that declares them"
    )]
    NoCheckout(PathBuf),
    #[error("no action cache: none of SCE_ACTION_CACHE, XDG_CACHE_HOME and HOME is set")]
    NoStore,
    #[error("the build script cannot name its own executable, which is the generator: {0}")]
    NoExecutable(io::Error),
    #[error("{0}")]
    Generation(#[from] GenerationError),
    #[error("{0}")]
    Manifest(#[from] ManifestError),
    #[error("{0}")]
    Materialize(#[from] MaterializeError),
    #[error("{0}")]
    Provenance(#[from] ProvenanceError),
}

/// When this process was started as the generator of a run, run that
/// command and end the process with its status; otherwise return.
///
/// [`materialize_trees`] calls this first. A build script that does work
/// before it materializes calls it at the top of `main`, so that a run does
/// not repeat that work.
pub fn serve_generator_runs() {
    if std::env::args_os().nth(1).as_deref() == Some(OsStr::new(READS_FLAG)) {
        crate::cli::main();
        std::process::exit(0);
    }
}

/// Write the trees named `trees` into `OUT_DIR` from their actions, through
/// this machine's action cache, and tell Cargo what to watch.
///
/// Each tree is written at the paths it has under the checkout's root,
/// beneath `OUT_DIR/`[`TREES_DIRECTORY`]; a file an earlier build wrote that
/// the tree no longer produces is removed. Nothing is formatted but by the
/// tree's own `[[format]]` rules. What the trees were made from is recorded
/// beside them, in [`PROVENANCE_FILE`] of that directory.
///
/// The actions of all of them run side by side on the slots of the jobserver
/// Cargo hands every build script, so they and what Cargo compiles beside this
/// script share the machine as Cargo's own jobs do. They are started in the
/// order of `trees`, so the tree with the longest action is named first.
///
/// Both what the script does itself and each run it serves are done on the
/// stack the generator states ([`crate::stack`]), which the thread of a
/// script's `main` need not have.
pub fn materialize_trees(trees: &[&str]) -> Result<Materialized, BuildScriptError> {
    serve_generator_runs();
    crate::stack::run(|| write_trees(trees))
}

/// What [`materialize_trees`] does once this process is known to be the build
/// and no run of the generator.
fn write_trees(trees: &[&str]) -> Result<Materialized, BuildScriptError> {
    let jobs = Jobs::of_environment(NonZeroUsize::MIN);
    let manifest_dir = build_variable("CARGO_MANIFEST_DIR")?;
    let out_dir = build_variable("OUT_DIR")?;
    let root = checkout_of(&manifest_dir).ok_or(BuildScriptError::NoCheckout(manifest_dir))?;
    let binary = std::env::current_exe().map_err(BuildScriptError::NoExecutable)?;
    let generator = Generator::for_checkout(&root, &binary)?;
    let store = LocalStore::for_this_machine().ok_or(BuildScriptError::NoStore)?;
    // The checkout as the generator resolved it, so that every watched path
    // is spelled under the same root as the files the runs read.
    let root = generator.root().to_path_buf();
    let into = out_dir.join(TREES_DIRECTORY);
    let expanded = trees
        .iter()
        .map(|name| tree::tree(&root, name)?.expand(&root))
        .collect::<Result<Vec<ExpandedTree>, ManifestError>>()?;
    let obtained = obtain_all(&generator, &store, &jobs, &expanded)?;

    let mut files = BTreeSet::new();
    let mut watched = BTreeSet::new();
    let mut made = GeneratedProvenance::new(GeneratorRecord::of(generator.identity()));
    // A tree is placed and cleared of what it no longer writes before the next
    // is placed: the directories one clears may hold the next one's.
    for ((name, tree), obtained) in trees.iter().zip(&expanded).zip(obtained) {
        watched.insert(root.join(MANIFEST_DIRECTORY).join(format!("{name}.toml")));
        let report = place(&generator, &store, tree, obtained, &into)?;
        remove_unproduced(tree, &into, &report)?;
        made.record(tree_provenance(name, None, &report, &into)?);
        watched.extend(watched_paths(&root, tree, &report.reads, &report.absent));
        files.extend(report.files);
    }
    // The trees of this build and no other: written whole, so a tree the
    // package no longer compiles leaves the record with it.
    provenance::write(&into.join(PROVENANCE_FILE), &made)?;
    rerun_if_changed(&watched);
    Ok(Materialized { into, files })
}

/// The nearest directory at or above `dir` that declares trees: the checkout
/// the package belongs to.
fn checkout_of(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|candidate| candidate.join(MANIFEST_DIRECTORY).is_dir())
        .map(Path::to_path_buf)
}

/// What a build of `tree` watches, as paths under `root`: each file its
/// generations read; for each file one looked for and did not find, the
/// nearest directory above it that exists, strictly below the root
/// ([`nearest_directory`]); and each directory its expansion listed. The
/// root itself is never watched, since Cargo would read a watched directory
/// whole, the build's own output among it.
fn watched_paths(
    root: &Path,
    tree: &ExpandedTree,
    reads: &BTreeSet<String>,
    absent: &BTreeSet<String>,
) -> BTreeSet<PathBuf> {
    let mut watched: BTreeSet<PathBuf> = reads.iter().map(|path| root.join(path)).collect();
    watched.extend(
        absent
            .iter()
            .filter_map(|path| nearest_directory(&root.join(path), Some(root))),
    );
    watched.extend(
        tree.listed
            .iter()
            .filter(|path| !path.is_empty())
            .map(|path| root.join(path)),
    );
    watched
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expanded(listed: &[&str]) -> ExpandedTree {
        ExpandedTree {
            name: "t".to_string(),
            roots: Vec::new(),
            except: Vec::new(),
            committed: false,
            generations: Vec::new(),
            indexes: Vec::new(),
            formats: Vec::new(),
            listed: listed.iter().map(|p| p.to_string()).collect(),
        }
    }

    /// A build watches each file read, the nearest existing directory of a
    /// file found absent, and each listed directory, and never the root.
    #[test]
    fn a_build_watches_what_its_generations_read_and_what_decided_its_members() {
        let root = tempfile::tempdir().expect("a checkout");
        std::fs::create_dir_all(root.path().join("docs/a")).expect("a directory");
        let reads: BTreeSet<String> = ["docs/a/x.scxml".to_string()].into_iter().collect();
        let absent: BTreeSet<String> = [
            "docs/a/deploy.yaml".to_string(),
            "docs/b/c/deploy.yaml".to_string(),
            "nowhere.yaml".to_string(),
        ]
        .into_iter()
        .collect();
        let watched = watched_paths(root.path(), &expanded(&["docs", ""]), &reads, &absent);
        let expected: BTreeSet<PathBuf> = ["docs/a/x.scxml", "docs/a", "docs"]
            .iter()
            .map(|p| root.path().join(p))
            .collect();
        assert_eq!(watched, expected);
    }

    fn placed(files: &[&str]) -> Materialized {
        Materialized {
            into: PathBuf::from("/out/sce-trees"),
            files: files.iter().map(|f| f.to_string()).collect(),
        }
    }

    /// The modules of a directory are its placed `.rs` files and its
    /// directories with a placed `mod.rs`, by name; its own `mod.rs`, a file
    /// of another kind, a file deeper down, a directory without one and a
    /// file beside it whose name it begins are none of them.
    #[test]
    fn the_modules_of_a_directory_are_what_was_placed_in_it() {
        let materialized = placed(&[
            "crate/src/generated/mod.rs",
            "crate/src/generated/test144/mod.rs",
            "crate/src/generated/test144/test144_sm.rs",
            "crate/src/generated/test144/sce_sourcemap.json",
            "crate/src/integration/b_stem/mod.rs",
            "crate/src/integration/a_stem/mod.rs",
            "crate/src/integration/a_stem/a_stem_sm.rs",
            "crate/src/integration/no_index/x_sm.rs",
            "crate/tests_more.rs",
            "crate/tests/test_150.rs",
            "crate/tests/test_144.rs",
            "crate/tests/notes.txt",
        ]);
        let named = |dir: &str| -> Vec<(String, PathBuf)> {
            materialized
                .modules_in(dir)
                .into_iter()
                .map(|m| (m.name, m.path))
                .collect()
        };
        let at = |file: &str| Path::new("/out/sce-trees").join(file);
        assert_eq!(
            named("crate/src"),
            [("generated".to_string(), at("crate/src/generated/mod.rs"))]
        );
        assert_eq!(
            named("crate/src/generated"),
            [(
                "test144".to_string(),
                at("crate/src/generated/test144/mod.rs")
            )]
        );
        assert_eq!(
            named("crate/src/integration/"),
            [
                (
                    "a_stem".to_string(),
                    at("crate/src/integration/a_stem/mod.rs")
                ),
                (
                    "b_stem".to_string(),
                    at("crate/src/integration/b_stem/mod.rs")
                ),
            ]
        );
        assert_eq!(
            named("crate/tests"),
            [
                ("test_144".to_string(), at("crate/tests/test_144.rs")),
                ("test_150".to_string(), at("crate/tests/test_150.rs")),
            ]
        );
        assert!(named("crate/missing").is_empty());
    }

    /// The checkout of a package is the nearest directory above it that
    /// declares trees.
    #[test]
    fn the_checkout_of_a_package_is_the_nearest_that_declares_trees() {
        let root = tempfile::tempdir().expect("a checkout");
        std::fs::create_dir_all(root.path().join(MANIFEST_DIRECTORY)).expect("the manifests");
        let package = root.path().join("backends/rust/tests");
        std::fs::create_dir_all(&package).expect("a package");
        assert_eq!(checkout_of(&package).as_deref(), Some(root.path()));
    }
}
