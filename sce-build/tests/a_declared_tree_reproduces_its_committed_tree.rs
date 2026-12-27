// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The bridge of ADR 0097, landing 0: every tree a manifest of
// `tools/codegen/trees/` declares, materialized from its actions, is byte for
// byte the tree committed in this checkout, in both directions.
//
// It is `regen-reproduces` expressed through the actions. While a tree is
// still committed, it proves the manifest declares what the regeneration
// scripts do; once the tree leaves version control, it proves the removal
// lost nothing, because the commit that removes it is judged by a tree this
// test proved equal to the one removed.
//
// A tree whose manifest says the checkout does not commit it (`committed =
// false`, a build output ignored by version control) has nothing committed to
// be compared with, and is held by the determinism test alone.
//
// The binary is driven as a build hook drives it (`sce-codegen materialize`),
// with an action cache of the test's own, so that a result kept by an earlier
// run on this machine cannot stand in for one this generator produces.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::action::generation::{GenerationError, Generator, Produced, ProducedFile};
use sce_build::action::jobs::Jobs;
use sce_build::action::materialize::{compare, Difference};
use sce_build::action::store::LocalStore;
use sce_build::action::tree::{trees, PlacedGeneration};

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `sce-codegen materialize <tree> --into <into>` with the action cache at
/// `cache`; the last line it wrote on stderr, which reports the run.
fn materialize(tree: &str, into: &Path, cache: &Path) -> String {
    let out = Command::new(sce_codegen_bin())
        .arg("materialize")
        .arg(tree)
        .arg("--into")
        .arg(into)
        .arg("--jobs")
        .arg(common::materialized::jobs())
        .current_dir(repo_root())
        .env("SCE_ACTION_CACHE", cache)
        .output()
        .expect("sce-codegen runs");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "materialize {tree} failed:\n{stderr}");
    stderr.lines().last().unwrap_or_default().to_string()
}

#[test]
fn every_declared_tree_is_the_committed_tree() {
    let root = repo_root();
    let manifests = trees(&root).expect("the tree manifests read");
    assert!(!manifests.is_empty(), "no tree is declared");
    let cache = tempfile::tempdir().expect("a cache directory");
    let mut report = Vec::new();
    for manifest in &manifests {
        let name = &manifest.tree.name;
        // A tree the checkout does not commit has no copy here to be equal
        // to; `every_declared_tree_is_the_same_from_two_runs` holds it.
        if !manifest.tree.committed {
            continue;
        }
        let into = tempfile::tempdir().expect("a directory to materialize into");
        materialize(name, into.path(), cache.path());
        let expanded = manifest.expand(&root).expect("the manifest expands");
        let differences = compare(&expanded, &root, into.path()).expect("the trees compare");
        for difference in differences {
            report.push(format!("{name}: {difference}"));
        }
    }
    assert!(
        report.is_empty(),
        "the declared trees are not the committed ones ({} difference(s)):\n{}",
        report.len(),
        report.join("\n")
    );
}

/// Every file under `dir`, relative to it, with its bytes.
fn files_of(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut files = std::collections::BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in std::fs::read_dir(&current).expect("read a materialized directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let bytes = std::fs::read(&path).expect("read a materialized file");
                files.insert(
                    path.strip_prefix(dir)
                        .expect("under the tree")
                        .to_path_buf(),
                    bytes,
                );
            }
        }
    }
    files
}

/// The files of `produced` that the tree of `action` keeps, by their paths: a
/// suite's run also writes the project of a suite that stands alone, whose files
/// say where the checkout is, and no tree places or compares those.
fn kept<'a>(
    action: &PlacedGeneration,
    produced: &'a Produced,
) -> std::collections::BTreeMap<&'a str, &'a ProducedFile> {
    produced
        .files
        .iter()
        .map(|(path, file)| (path.as_str(), file))
        .filter(|(path, _)| action.keeps(path))
        .collect()
}

/// The files `generator` wrote for `action` on the checkout, held to what it
/// writes in a directory that holds the files its key names and no other: what
/// is wrong, or nothing.
///
/// A key that leaves out a file the run read is a cache that answers a changed
/// checkout with what the old one gave. There the file is missing: the run
/// fails, or writes other bytes, or reads less and has another key. The
/// `binary` it runs lies outside the checkout as the directory does, so that
/// a run that searches above either for what it was not told of finds none.
/// What a run looked for and did not find has to be in its key by its own word
/// (`Produced::absent`), which no run in a smaller directory can hold it to.
fn differs_on_the_files_of_its_key(
    generator: &Generator,
    binary: &Path,
    (cache, alone): (&LocalStore, &LocalStore),
    action: &PlacedGeneration,
) -> std::io::Result<Option<String>> {
    let shown = action.generation.arguments.join(" ");
    let first = match generator.produce(cache, &action.generation) {
        Ok(first) => first,
        // A member its backend declines by name is no file of the tree.
        Err(GenerationError::Refused { .. }) if action.skip_unsupported => return Ok(None),
        Err(e) => return Ok(Some(format!("{shown}: {e}"))),
    };
    let checkout = tempfile::tempdir()?;
    for file in first.inputs.keys() {
        let to = checkout.path().join(file);
        std::fs::create_dir_all(to.parent().expect("a file under the directory"))?;
        std::fs::copy(generator.root().join(file), to)?;
    }
    let again = Generator::new(
        checkout.path(),
        binary,
        sce_build::GENERATOR_SOURCE_DIGEST,
        generator.identity().clone(),
    )
    .and_then(|generator| generator.produce(alone, &action.generation));
    Ok(match again {
        Err(e) => Some(format!(
            "{shown}: it does not run on the files its key names: {e}"
        )),
        Ok(again) if kept(action, &again) != kept(action, &first) => {
            let (a, b) = (kept(action, &first), kept(action, &again));
            let differing: std::collections::BTreeSet<&str> = a
                .keys()
                .chain(b.keys())
                .copied()
                .filter(|path| a.get(path) != b.get(path))
                .collect();
            Some(format!(
                "{shown}: it writes other files where only the files its key names are: \
                 {differing:?}"
            ))
        }
        Ok(again) if again.key != first.key => Some(format!(
            "{shown}: it reads other files where only the files its key names are: {:?} for {:?}",
            again.reads, first.reads
        )),
        Ok(_) => None,
    })
}

/// What makes a cache sound (ADR 0097, section 5): an action is a function of
/// what it declares, so two runs of it give the same bytes. Each tree is
/// materialized from an empty cache, so every action runs. Then each action
/// runs again, on the files its key names and nothing else
/// ([`differs_on_the_files_of_its_key`]), and the tree is materialized from what
/// that gave, into a directory at another path, so an output that carried where
/// it was written would differ; every file of the one is the other's.
#[test]
fn every_declared_tree_is_the_same_from_two_runs() {
    let root = repo_root();
    let manifests = trees(&root).expect("the tree manifests read");
    let generator = Generator::for_checkout(&root, &sce_codegen_bin()).expect("the generator");
    let elsewhere = tempfile::tempdir().expect("a directory for the generator");
    let binary = elsewhere.path().join("sce-codegen");
    common::executable::install_executable(
        &binary,
        std::fs::read(sce_codegen_bin()).expect("read the generator"),
    )
    .expect("install the generator outside the checkout");
    let jobs = Jobs::count(common::materialized::jobs().parse().expect("a count"));
    let mut report = Vec::new();
    for manifest in &manifests {
        let name = &manifest.tree.name;
        let (cache_a, cache_b) = (
            tempfile::tempdir().expect("a cache"),
            tempfile::tempdir().expect("a cache"),
        );
        let into_a = tempfile::tempdir().expect("a directory");
        let into_b = tempfile::tempdir().expect("a directory");
        let deeper = into_b.path().join("a/longer/path");
        materialize(name, into_a.path(), cache_a.path());
        let stores = (
            &LocalStore::at(cache_a.path()),
            &LocalStore::at(cache_b.path()),
        );
        let expanded = manifest.expand(&root).expect("the manifest expands");
        let differing = jobs
            .in_order(&expanded.generations, |action| {
                differs_on_the_files_of_its_key(&generator, &binary, stores, action)
            })
            .expect("a directory for each action");
        report.extend(
            differing
                .into_iter()
                .flatten()
                .map(|differing| format!("{name}: {differing}")),
        );
        materialize(name, &deeper, cache_b.path());
        let (a, b) = (files_of(into_a.path()), files_of(&deeper));
        for path in a
            .keys()
            .chain(b.keys())
            .collect::<std::collections::BTreeSet<_>>()
        {
            if a.get(path) != b.get(path) {
                report.push(format!("{name}: {}", path.display()));
            }
        }
    }
    assert!(
        report.is_empty(),
        "two runs of the same actions differ ({}):\n{}",
        report.len(),
        report.join("\n")
    );
}

/// The cache, end to end: a tree materialized a second time through the same
/// cache runs nothing, and writes the same bytes.
#[test]
fn a_tree_materialized_again_is_answered_by_the_cache() {
    let root = repo_root();
    let manifests = trees(&root).expect("the tree manifests read");
    let manifest = manifests.first().expect("a tree is declared");
    let name = &manifest.tree.name;
    let cache = tempfile::tempdir().expect("a cache directory");
    let first = tempfile::tempdir().expect("a directory");
    let second = tempfile::tempdir().expect("a directory");

    let ran = materialize(name, first.path(), cache.path());
    assert!(
        !ran.ends_with(" 0 run"),
        "a cold cache answered every action of {name}: {ran}"
    );
    let reused = materialize(name, second.path(), cache.path());
    assert!(
        reused.ends_with(" 0 run"),
        "a warm cache left actions of {name} to run: {reused}"
    );

    let expanded = manifest.expand(&root).expect("the manifest expands");
    let a = compare(&expanded, first.path(), second.path()).expect("compare");
    // `compare` reads its first tree as a checkout, where only files that say
    // they are generated count; a materialized tree holds nothing else.
    let unexpected: Vec<&Difference> = a.iter().collect();
    assert!(
        unexpected.is_empty(),
        "a tree read from the cache differs from the one that ran: {unexpected:?}"
    );
}
