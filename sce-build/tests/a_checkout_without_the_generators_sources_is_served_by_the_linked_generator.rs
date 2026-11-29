// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A checkout that holds none of the generator's sources materializes its trees
//! through the generator it links, and the keys of its actions do not depend on
//! where the generator's own sources are (ADR 0097, amendment of 2026-11-29).
//!
//! A package outside this repository takes `sce-build` as a build-dependency
//! pinned to a commit, declares its trees in its own `tools/codegen/trees`, and
//! materializes them from its build script. Its checkout holds no
//! `sce-build/Cargo.toml`, no template tree and no schemas. The generator used
//! to name itself by the digest of the checkout's witness and to point every
//! run at the checkout's template tree, so the build failed with `cannot read
//! witness member <checkout>/sce-build/Cargo.toml`. It is named by what it
//! carries now, and its runs read the templates and schemas compiled into it.
//!
//! `sce-codegen materialize` runs the same code a build script does
//! (`Generator::for_checkout`), so the checkout here is materialized by the
//! suite's `sce-codegen`: once where Cargo built it, inside this repository,
//! and once from a link to it in a directory no SCE tree is above, on a copy of
//! the checkout at another path, from an empty cache each time.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::action::provenance::{ActionProvenance, GeneratedProvenance};

/// The tree the checkout declares: one Rust machine.
const TREE: &str = "[tree]
name = \"probe\"
roots = [\"gen\"]

[[generation]]
arguments = [\"generate\", \"machines/lamp.scxml\", \"-l\", \"rust\", \"-o\", \"{out}\"]
place = \"gen\"
keep = [\"*.rs\"]
";

/// The one document of the checkout.
const DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       initial="off" version="1.0" datamodel="ecmascript" name="lamp">
  <state id="off"><transition event="on" target="lit"/></state>
  <state id="lit"><transition event="off" target="off"/></state>
</scxml>
"#;

/// A checkout of a package outside this repository at `root`: its tree
/// manifest and its document, and nothing of the generator.
fn consumer_checkout(root: &Path) {
    let manifest = root.join("tools/codegen/trees/probe.toml");
    fs::create_dir_all(manifest.parent().expect("a directory")).expect("the manifests");
    fs::write(&manifest, TREE).expect("the tree manifest");
    let document = root.join("machines/lamp.scxml");
    fs::create_dir_all(document.parent().expect("a directory")).expect("the machines");
    fs::write(&document, DOCUMENT).expect("the document");
    assert!(
        !sce_build::generator_witness::holds_generator_sources(root),
        "the checkout must hold none of the generator's sources, or it tests nothing"
    );
}

/// What one materialization recorded and wrote.
struct Materialized {
    provenance: GeneratedProvenance,
    files: BTreeMap<PathBuf, Vec<u8>>,
}

/// `materialize probe` of the checkout at `root` by the generator at
/// `codegen`, into `root/out`, through an empty cache of its own, with no
/// variable that names an SCE tree.
fn materialize(codegen: &Path, root: &Path) -> Materialized {
    let cache = tempfile::tempdir().expect("an action cache");
    let into = root.join("out");
    let record = root.join("generated-provenance.json");
    let run = Command::new(codegen)
        .args(["materialize", "probe", "--into"])
        .arg(&into)
        .arg("--provenance")
        .arg(&record)
        .current_dir(root)
        .env("SCE_ACTION_CACHE", cache.path())
        .env_remove("SCE_WORKSPACE_ROOT")
        .env_remove("SCE_TEMPLATE_DIR")
        .env_remove("SCE_SCHEMAS_DIR")
        .env_remove(sce_build::run_time_files::VARIABLE)
        .env_remove("CARGO_MANIFEST_DIR")
        .output()
        .unwrap_or_else(|e| panic!("run {}: {e}", codegen.display()));
    assert!(
        run.status.success(),
        "a checkout without the generator's sources was not materialized:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let mut files = BTreeMap::new();
    files_under(&into, &into, &mut files);
    Materialized {
        provenance: GeneratedProvenance::read(&record).expect("the provenance record"),
        files,
    }
}

/// Every file under `dir`, by its path relative to `root`.
fn files_under(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            files_under(root, &path, out);
        } else {
            let relative = path
                .strip_prefix(root)
                .expect("under the root")
                .to_path_buf();
            out.insert(relative, fs::read(&path).expect("a written file"));
        }
    }
}

/// The key of every action a record names, in its order.
fn keys(provenance: &GeneratedProvenance) -> Vec<String> {
    provenance
        .trees
        .iter()
        .flat_map(|tree| &tree.actions)
        .map(|action| match action {
            ActionProvenance::Generation { key, .. } | ActionProvenance::Format { key, .. } => {
                key.clone()
            }
        })
        .collect()
}

/// The generator at `binary`, reachable from `dir`, which no SCE tree is
/// above: a hard link where the file system allows one, else a copy.
fn generator_in(dir: &Path, binary: &Path) -> PathBuf {
    let placed = dir.join("sce-codegen");
    if fs::hard_link(binary, &placed).is_err() {
        fs::copy(binary, &placed).expect("a copy of the generator");
    }
    placed
}

#[test]
fn a_checkout_without_the_generators_sources_is_served_by_the_linked_generator() {
    let built = PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"));
    let first = tempfile::tempdir().expect("a checkout");
    consumer_checkout(first.path());
    let here = materialize(&built, first.path());

    // Named by what the generator carries: its sources' digest and the digest
    // of the run-time files compiled into it.
    assert_eq!(
        here.provenance.generator.source,
        sce_build::GENERATOR_SOURCE_DIGEST
    );
    assert_eq!(
        here.provenance.generator.run_time.as_deref(),
        Some(sce_build::GENERATOR_RUN_TIME_DIGEST),
        "a serving generator's record does not name the run-time files it carries"
    );
    // Its runs read the checkout and nothing of an SCE tree: no template is an
    // input of the generation, since the generator's name holds them.
    let inputs: Vec<&String> = here
        .provenance
        .trees
        .iter()
        .flat_map(|tree| tree.inputs.keys())
        .collect();
    assert!(
        inputs
            .iter()
            .any(|path| path.as_str() == "machines/lamp.scxml"),
        "the document is no input of its generation: {inputs:?}"
    );
    assert!(
        inputs
            .iter()
            .all(|path| !path.starts_with("tools/codegen/templates")),
        "a serving run read templates from the checkout: {inputs:?}"
    );
    assert!(
        here.files
            .keys()
            .any(|path| path.starts_with("gen") && path.extension().is_some_and(|e| e == "rs")),
        "the tree holds no machine: {:?}",
        here.files.keys().collect::<Vec<_>>()
    );

    // The same checkout at another path, served by the same generator from a
    // directory no SCE tree is above, so a run that looked for the
    // generator's sources from where it runs would find none.
    let elsewhere = tempfile::tempdir().expect("a directory for the generator");
    let linked = generator_in(elsewhere.path(), &built);
    let second = tempfile::tempdir().expect("another checkout");
    consumer_checkout(second.path());
    let there = materialize(&linked, second.path());

    assert!(!keys(&here.provenance).is_empty(), "no action was recorded");
    assert_eq!(
        keys(&here.provenance),
        keys(&there.provenance),
        "the keys of a serving generator's actions depend on where its sources \
         or the checkout are"
    );
    assert_eq!(
        here.files, there.files,
        "one checkout materialized two trees"
    );
}
