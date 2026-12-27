// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The generated trees Bazel builds (docs/adr/0237, step b), held to the repository
// without running Bazel. Each file of tools/bazel/trees declares one tree, and
// `sce_trees` of tools/bazel/sce_tree.bzl turns each of its generations into one
// action per document with declared outputs, and writes its index. What the
// actions do is `bazel test //:every_tree_is_the_committed_tree`'s to judge; what
// is judged here is that a declaration says what the tree's manifest and the
// generator say:
//
// - it declares the generations and the indexes its manifest declares
//   (`each_tree_declares_what_its_manifest_declares`);
// - each generation, run as the Bazel action runs it, writes the files it
//   declares and the committed bytes, and reads nothing it does not give
//   (`each_generation_writes_what_it_declares_and_reads_only_what_it_is_given`);
// - the root package declares every tree, and the lane of the gate runs where a
//   file of one moves (`every_declared_tree_is_built_and_judged`);
// - the module pins what the repository pins
//   (`the_module_pins_the_releases_the_repository_pins`);
// - crate_universe is given every member of the Cargo workspace by a label of
//   the package that holds it
//   (`crate_universe_is_given_every_member_of_the_cargo_workspace`);
// - the generator's build script is given every member of its witness
//   (`the_build_script_is_given_every_member_of_the_witness`), and the core's,
//   the emitter's and the judges' everything their libraries compile in from a
//   copy (`each_build_script_is_given_every_file_it_copies`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::action::generation::{OUTPUT_PLACEHOLDER, READS_FLAG};
use sce_build::action::tree::{tree, PlacedGeneration};
use sce_build::generator_witness::{
    Library, RUN_TIME_SCHEMAS, RUN_TIME_TREE, WITNESS_FILES, WITNESS_TREES,
};
use sce_build::run_time_files::{COMPILED_IN, VARIABLE};
use serde::Deserialize;

/// Where the trees are declared, one a file.
const TREES: &str = "tools/bazel/trees";

/// What opens and closes the JSON text a declaration decodes: a raw string of
/// Starlark, so that JSON's own escapes reach the decoder.
const JSON_OPENS: &str = " = json.decode(r\"\"\"";
const JSON_CLOSES: &str = "\"\"\")";

/// The argument the document's path is given as, and the parts of an output's name
/// and of a place its document's name is given as: as it is, and in Pascal case
/// (tools/bazel/sce_tree.bzl).
const SOURCE: &str = "{src}";
const STEM: &str = "{stem}";
const PASCAL: &str = "{pascal}";

/// The lane that runs the gate of the trees.
const LANE: &str = ".github/workflows/bazel-trees.yml";

/// The root package of the module, the package of the generator, and those of
/// its core, its emitter and its judges.
const ROOT_BUILD: &str = "BUILD.bazel";
const GENERATOR_BUILD: &str = "sce-build/BUILD.bazel";
const CORE_BUILD: &str = "sce-build/src/BUILD.bazel";
const EMITTER_BUILD: &str = "sce-build/crates/emit/BUILD.bazel";
const JUDGES_BUILD: &str = "sce-build/crates/formal/BUILD.bazel";

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn read(relative: &str) -> String {
    let path = repo_root().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// A tree as tools/bazel/trees declares it for `sce_trees`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    tree: String,
    committed: bool,
    generations: Vec<DeclaredGeneration>,
    #[serde(default)]
    indexes: Vec<DeclaredIndex>,
}

/// An index of a declaration: the file of a directory that holds `header` and
/// nothing of the modules beside it.
#[derive(Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
struct DeclaredIndex {
    directory: String,
    file: String,
    header: String,
}

/// A declaration, the file it is in and the name that file gives it.
struct Declared {
    path: String,
    constant: String,
    declaration: Declaration,
}

/// A generation of a declaration: its documents by glob patterns, the
/// generator's arguments, where its files are placed and their names.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclaredGeneration {
    documents: Vec<String>,
    arguments: Vec<String>,
    place: String,
    outputs: Vec<String>,
    #[serde(default)]
    environment: BTreeMap<String, String>,
    #[serde(default)]
    inputs: Vec<String>,
}

/// One action `sce_trees` declares: a generation on one document.
#[derive(Debug)]
struct Action {
    document: String,
    arguments: Vec<String>,
    environment: BTreeMap<String, String>,
    place: String,
    outputs: BTreeSet<String>,
    inputs: BTreeSet<String>,
}

/// Every declaration of [`TREES`], by the name of its file.
fn declarations() -> Vec<Declared> {
    let directory = repo_root().join(TREES);
    let mut files: Vec<String> = fs::read_dir(&directory)
        .unwrap_or_else(|e| panic!("read {}: {e}", directory.display()))
        .filter_map(|entry| {
            let name = entry.expect("an entry").file_name();
            name.to_str().map(str::to_string)
        })
        .filter(|name| name.ends_with(".bzl"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "{TREES} declares no tree");
    files
        .iter()
        .map(|name| {
            let path = format!("{TREES}/{name}");
            let text = read(&path);
            let at = text
                .find(JSON_OPENS)
                .unwrap_or_else(|| panic!("{path} decodes no JSON text"));
            let start = at + JSON_OPENS.len();
            let end = start
                + text[start..]
                    .find(JSON_CLOSES)
                    .unwrap_or_else(|| panic!("{path} does not close its JSON text"));
            Declared {
                constant: text[..at]
                    .rsplit('\n')
                    .next()
                    .unwrap_or_default()
                    .to_string(),
                declaration: serde_json::from_str(&text[start..end])
                    .unwrap_or_else(|e| panic!("{path} holds no declaration of a tree: {e}")),
                path,
            }
        })
        .collect()
}

/// The files `pattern` matches from the root, as Bazel's `glob` matches the
/// patterns a declaration writes: a path, or a path whose last component holds
/// one `*`. Any other pattern is refused rather than matched in a way `glob`
/// might not match it.
fn matched(root: &Path, declared_in: &str, pattern: &str) -> Vec<String> {
    let (directory, name) = pattern.rsplit_once('/').unwrap_or(("", pattern));
    assert!(
        !directory.contains('*') && name.matches('*').count() <= 1,
        "{declared_in}: the pattern {pattern} is not one this test reads as glob does"
    );
    let Some((prefix, suffix)) = name.split_once('*') else {
        assert!(
            root.join(pattern).is_file(),
            "{declared_in}: {pattern} names no file"
        );
        return vec![pattern.to_string()];
    };
    let listed = root.join(directory);
    let mut found: Vec<String> = fs::read_dir(&listed)
        .unwrap_or_else(|e| panic!("read {}: {e}", listed.display()))
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.is_file())
        .filter_map(|path| path.file_name()?.to_str().map(str::to_string))
        .filter(|file| {
            file.len() >= prefix.len() + suffix.len()
                && file.starts_with(prefix)
                && file.ends_with(suffix)
        })
        .map(|file| {
            if directory.is_empty() {
                file
            } else {
                format!("{directory}/{file}")
            }
        })
        .collect();
    found.sort();
    assert!(
        !found.is_empty(),
        "{declared_in}: {pattern} matches no file, which glob refuses"
    );
    found
}

/// `text` with the name of `document` filled in, as `sce_trees` fills it: the
/// document's name without `.scxml`, and each word of that name capitalized and
/// joined.
fn named(text: &str, document: &str) -> String {
    let name = document.rsplit('/').next().unwrap_or(document);
    let stem = name
        .strip_suffix(".scxml")
        .unwrap_or_else(|| panic!("{document} is not an .scxml document"));
    let pascal: String = stem
        .split('_')
        .map(|word| {
            let (first, rest) = word.split_at(word.len().min(1));
            first.to_uppercase() + rest
        })
        .collect();
    text.replace(STEM, stem).replace(PASCAL, &pascal)
}

/// Every action the declaration makes `sce_trees` declare.
fn actions(root: &Path, declared: &Declared) -> Vec<Action> {
    let mut actions = Vec::new();
    for generation in &declared.declaration.generations {
        for pattern in &generation.documents {
            for document in matched(root, &declared.path, pattern) {
                actions.push(Action {
                    arguments: generation
                        .arguments
                        .iter()
                        .map(|argument| argument.replace(SOURCE, &document))
                        .collect(),
                    environment: generation.environment.clone(),
                    place: named(&generation.place, &document),
                    outputs: generation
                        .outputs
                        .iter()
                        .map(|output| named(output, &document))
                        .collect(),
                    inputs: generation.inputs.iter().cloned().collect(),
                    document,
                });
            }
        }
    }
    actions
}

/// How a generation is told apart from another: what it runs and where its
/// files go.
type Shape = (Vec<String>, BTreeMap<String, String>, String);

fn shape_of_placed(placed: &PlacedGeneration) -> Shape {
    (
        placed.generation.arguments.clone(),
        placed.generation.environment.clone(),
        placed.place.clone(),
    )
}

fn shape_of_action(action: &Action) -> Shape {
    (
        action.arguments.clone(),
        action.environment.clone(),
        action.place.clone(),
    )
}

/// Whether `text` matches `pattern`, in which `*` stands for any run of
/// characters.
fn wildcard(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((head, rest)) => {
            let Some(tail) = text.strip_prefix(head) else {
                return false;
            };
            (0..=tail.len())
                .filter(|&at| tail.is_char_boundary(at))
                .any(|at| wildcard(rest, &tail[at..]))
        }
    }
}

/// Whether a manifest's `keep` keeps the file at `relative` of a
/// generation's output: every file when it is empty, else one some pattern
/// matches component by component (as `materialize` keeps).
fn kept(keep: &[String], relative: &str) -> bool {
    keep.is_empty()
        || keep.iter().any(|pattern| {
            let p: Vec<&str> = pattern.split('/').collect();
            let r: Vec<&str> = relative.split('/').collect();
            p.len() == r.len() && p.iter().zip(&r).all(|(p, r)| wildcard(p, r))
        })
}

/// Every file under `dir`, by its path from it.
fn files_under(dir: &Path) -> BTreeSet<String> {
    let mut files = BTreeSet::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(&current).expect("read an output directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(dir).expect("under the directory");
                files.insert(
                    relative
                        .to_str()
                        .expect("a path of text")
                        .replace(std::path::MAIN_SEPARATOR, "/"),
                );
            }
        }
    }
    files
}

#[test]
fn each_tree_declares_what_its_manifest_declares() {
    let root = repo_root();
    for declared in &declarations() {
        let Declared {
            path, declaration, ..
        } = declared;
        let name = &declaration.tree;
        let manifest =
            tree(&root, name).unwrap_or_else(|e| panic!("{path} names the tree {name}: {e}"));
        assert_eq!(
            declaration.committed, manifest.tree.committed,
            "{path} and the manifest of {name} disagree on whether the checkout commits it"
        );
        let expanded = manifest.expand(&root).expect("the manifest expands");
        // A step the declaration does not state would stand between the generator
        // and the committed file: `sce_trees` runs generations, writes indexes that
        // name no module, and does nothing else.
        assert!(
            expanded.formats.is_empty(),
            "the manifest of {name} formats its files, which {path} does not declare"
        );
        let skipping: Vec<&Vec<String>> = expanded
            .generations
            .iter()
            .filter(|placed| placed.skip_unsupported)
            .map(|placed| &placed.generation.arguments)
            .collect();
        assert!(
            skipping.is_empty(),
            "the manifest of {name} lets a generation be refused, which an action of {path} cannot be: {skipping:?}"
        );

        let actions = actions(&root, declared);
        let of_manifest: BTreeSet<Shape> =
            expanded.generations.iter().map(shape_of_placed).collect();
        let of_bazel: BTreeSet<Shape> = actions.iter().map(shape_of_action).collect();
        let missing: Vec<&Shape> = of_manifest.difference(&of_bazel).collect();
        let extra: Vec<&Shape> = of_bazel.difference(&of_manifest).collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "{path} does not declare the generations of the manifest of {name}:\n\
             only the manifest: {missing:#?}\nonly {path}: {extra:#?}"
        );
        assert_eq!(
            actions.len(),
            expanded.generations.len(),
            "{path} declares a generation of the manifest of {name} more than once"
        );

        let indexes: Vec<DeclaredIndex> = expanded
            .indexes
            .iter()
            .map(|index| {
                assert!(
                    index.entries.is_empty()
                        && index.except.is_empty()
                        && !index.directories.contains('*')
                        && !index.file.contains("{dir}"),
                    "the manifest of {name} writes an index of a form {path} does not declare: {index:?}"
                );
                DeclaredIndex {
                    directory: index.directories.clone(),
                    file: index.file.clone(),
                    header: index.header.clone(),
                }
            })
            .collect();
        assert_eq!(
            declaration.indexes, indexes,
            "{path} does not declare the indexes of the manifest of {name}"
        );
    }
}

#[test]
fn each_generation_writes_what_it_declares_and_reads_only_what_it_is_given() {
    let report: Vec<String> = declarations()
        .iter()
        .flat_map(|declared| {
            let found = findings_of_the_actions(declared);
            found
                .into_iter()
                .map(|finding| format!("{}: {finding}", declared.path))
        })
        .collect();
    assert!(
        report.is_empty(),
        "the declared actions are not what the generator does ({} finding(s)):\n{}",
        report.len(),
        report.join("\n")
    );
}

/// What the actions `declared` makes `sce_trees` declare do that it does not say,
/// each run as Bazel runs it.
fn findings_of_the_actions(declared: &Declared) -> Vec<String> {
    let root = repo_root();
    let canonical_root = root.canonicalize().expect("the root resolves");
    let binary = sce_codegen_bin()
        .canonicalize()
        .expect("the generator resolves");
    let declaration = &declared.declaration;
    let manifest = tree(&root, &declaration.tree).expect("the declaration names a tree");
    let expanded = manifest.expand(&root).expect("the manifest expands");
    let keep_of: BTreeMap<Shape, &Vec<String>> = expanded
        .generations
        .iter()
        .map(|placed| (shape_of_placed(placed), &placed.keep))
        .collect();

    let mut report = Vec::new();
    for action in actions(&root, declared) {
        let shown = action.arguments.join(" ");
        let Some(keep) = keep_of.get(&shape_of_action(&action)) else {
            report.push(format!(
                "{shown}: no generation of the manifest is this one"
            ));
            continue;
        };
        let out = tempfile::tempdir().expect("an output directory");
        let scratch = tempfile::tempdir().expect("a directory for the read set");
        let reads_file = scratch.path().join("reads");
        let out_text = out.path().display().to_string();
        // The run the Bazel action makes: from the root, given the base
        // environment of a generator that reads the run-time files it carries
        // and the generation's own, and nothing of this process's.
        let run = Command::new(&binary)
            .arg(READS_FLAG)
            .arg(&reads_file)
            .args(
                action
                    .arguments
                    .iter()
                    .map(|argument| argument.replace(OUTPUT_PLACEHOLDER, &out_text)),
            )
            .current_dir(&root)
            .env_clear()
            .envs(std::env::var_os("PATH").map(|path| ("PATH", path)))
            .env(VARIABLE, COMPILED_IN)
            .env("SCE_WORKSPACE_ROOT", ".")
            .envs(&action.environment)
            .output()
            .expect("sce-codegen runs");
        if !run.status.success() {
            report.push(format!(
                "{shown}: refused:\n{}",
                String::from_utf8_lossy(&run.stderr)
            ));
            continue;
        }

        let written: BTreeSet<String> = files_under(out.path())
            .into_iter()
            .filter(|file| kept(keep, file))
            .collect();
        if written != action.outputs {
            report.push(format!(
                "{shown}: declares {:?} and the generator writes {written:?}",
                action.outputs
            ));
        }
        if declaration.committed {
            for output in action.outputs.intersection(&written) {
                let committed = format!("{}/{output}", action.place);
                let generated = fs::read(out.path().join(output)).expect("read a generated file");
                if fs::read(root.join(&committed)).ok() != Some(generated) {
                    report.push(format!(
                        "{shown}: writes {output} other than the committed {committed}"
                    ));
                }
            }
        }

        let given: BTreeSet<&str> = std::iter::once(action.document.as_str())
            .chain(action.inputs.iter().map(String::as_str))
            .collect();
        let canonical_out = out
            .path()
            .canonicalize()
            .expect("the output directory resolves");
        let listed = fs::read_to_string(&reads_file)
            .unwrap_or_else(|e| panic!("{shown}: no read set ({e})"));
        for line in listed.lines().filter(|line| !line.is_empty()) {
            if let Some(tool) = line.strip_prefix('!') {
                report.push(format!(
                    "{shown}: runs the tool {tool}, which no action is given"
                ));
                continue;
            }
            // A file the run found absent is absent in the action's sandbox too.
            if line.starts_with('?') {
                continue;
            }
            let path = Path::new(line);
            let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            if resolved == binary || resolved.starts_with(&canonical_out) {
                continue;
            }
            match resolved.strip_prefix(&canonical_root) {
                Ok(relative) => {
                    let relative = relative
                        .to_str()
                        .expect("a path of text")
                        .replace(std::path::MAIN_SEPARATOR, "/");
                    if !given.contains(relative.as_str()) {
                        report.push(format!(
                            "{shown}: reads {relative}, which its action is not given"
                        ));
                    }
                }
                Err(_) => report.push(format!(
                    "{shown}: reads {line}, outside the checkout, which no action is given"
                )),
            }
        }
    }
    if declaration.committed {
        for index in &declaration.indexes {
            let committed = format!("{}/{}", index.directory, index.file);
            if fs::read(root.join(&committed)).ok().as_deref() != Some(index.header.as_bytes()) {
                report.push(format!(
                    "the committed {committed} is not the index declared"
                ));
            }
        }
    }
    report
}

/// A tree declared in a file no package calls would be built by nothing, and one
/// whose committed files the gate's lane does not watch could be edited by hand
/// without a run of the gate.
#[test]
fn every_declared_tree_is_built_and_judged() {
    let root = repo_root();
    let build = read(ROOT_BUILD);
    let called = build
        .find("sce_trees([")
        .unwrap_or_else(|| panic!("{ROOT_BUILD} calls sce_trees"));
    let called = &build[called..];
    let called = &called[..called.find("])").expect("the list of trees is closed")];
    let lane = read(LANE);
    let mut report = Vec::new();
    for declared in &declarations() {
        let Declared {
            path,
            constant,
            declaration,
        } = declared;
        let name = path.rsplit('/').next().unwrap_or(path);
        let load = format!("load(\"//{TREES}:{name}\", \"{constant}\")");
        if !build.contains(&load) || !called.contains(&format!("    {constant},\n")) {
            report.push(format!(
                "{ROOT_BUILD} does not give sce_trees {constant} of {path}"
            ));
        }
        if !declaration.committed {
            continue;
        }
        let manifest = tree(&root, &declaration.tree).expect("the declaration names a tree");
        for committed in &manifest.tree.roots {
            if !lane.contains(&format!("- '{committed}/**'\n")) {
                report.push(format!(
                    "{LANE} is not started by {committed}, which {path} writes"
                ));
            }
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// The value of the shell assignment `NAME="value"` in `text`.
fn assigned(text: &str, name: &str, file: &str) -> String {
    let pattern =
        regex::Regex::new(&format!(r#"(?m)^{name}\s*=\s*"([^"]+)"\s*$"#)).expect("a pattern");
    pattern
        .captures(text)
        .unwrap_or_else(|| panic!("{file} assigns no {name}"))[1]
        .to_string()
}

#[test]
fn the_module_pins_the_releases_the_repository_pins() {
    let module = read("MODULE.bazel");
    let pins = read("scripts/lib/bazel_pins.sh");

    let bazel = assigned(&pins, "SCE_BAZEL_VERSION", "scripts/lib/bazel_pins.sh");
    assert_eq!(
        read(".bazelversion").trim(),
        bazel,
        ".bazelversion is not SCE_BAZEL_VERSION of scripts/lib/bazel_pins.sh"
    );

    let rules_cc = assigned(
        &pins,
        "SCE_BAZEL_RULES_CC_VERSION",
        "scripts/lib/bazel_pins.sh",
    );
    let rules_cc_dep = regex::Regex::new(r#"bazel_dep\(name = "rules_cc", version = "([^"]+)"\)"#)
        .expect("a pattern");
    let in_module = rules_cc_dep
        .captures(&module)
        .expect("MODULE.bazel depends on rules_cc")[1]
        .to_string();
    assert_eq!(
        in_module, rules_cc,
        "MODULE.bazel's rules_cc is not SCE_BAZEL_RULES_CC_VERSION of scripts/lib/bazel_pins.sh"
    );

    let toolchain: toml::Value =
        toml::from_str(&read("rust-toolchain.toml")).expect("rust-toolchain.toml is TOML");
    let channel = toolchain["toolchain"]["channel"]
        .as_str()
        .expect("rust-toolchain.toml names a channel");
    let release = assigned(&module, "RUST_RELEASE", "MODULE.bazel");
    assert_eq!(
        release, channel,
        "MODULE.bazel's RUST_RELEASE is not rust-toolchain.toml's channel"
    );

    // Every archive digest is one of that release's, so a release moved without
    // its digests leaves an archive unchecked and is refused here.
    let block_start = module
        .find("RUST_ARCHIVE_SHA256S = {")
        .expect("MODULE.bazel lists the digests of the release's archives");
    let block = &module[block_start..];
    let block = &block[..block.find("\n}").expect("the digests are closed")];
    let entry = regex::Regex::new(r#""([^"]+)": "([^"]+)""#).expect("a pattern");
    let entries: Vec<(String, String)> = entry
        .captures_iter(block)
        .map(|c| (c[1].to_string(), c[2].to_string()))
        .collect();
    assert!(!entries.is_empty(), "MODULE.bazel lists no archive digest");
    let release_part = format!("-{release}");
    for (archive, digest) in &entries {
        assert!(
            archive.contains(&release_part) && archive.ends_with(".tar.xz"),
            "MODULE.bazel lists the digest of {archive}, which is no archive of Rust {release}"
        );
        assert!(
            digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
            "MODULE.bazel's digest of {archive} is no SHA-256: {digest}"
        );
    }
}

/// The path a label of a file of this module names, and the package it is in.
fn labelled_path(label: &str) -> (String, String) {
    let rest = label
        .strip_prefix("//")
        .unwrap_or_else(|| panic!("{label} is no label of this module"));
    let (package, name) = rest
        .split_once(':')
        .unwrap_or_else(|| panic!("{label} names no file"));
    let path = if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}/{name}")
    };
    (package.to_string(), path)
}

#[test]
fn crate_universe_is_given_every_member_of_the_cargo_workspace() {
    let root = repo_root();
    let workspace: toml::Value = toml::from_str(&read("Cargo.toml")).expect("Cargo.toml is TOML");
    let mut expected: BTreeSet<String> = workspace["workspace"]["members"]
        .as_array()
        .expect("the workspace lists its members")
        .iter()
        .map(|member| {
            format!(
                "{}/Cargo.toml",
                member.as_str().expect("a member is a path")
            )
        })
        .collect();
    expected.insert("Cargo.toml".to_string());

    let module = read("MODULE.bazel");
    let start = module
        .find("manifests = [")
        .expect("MODULE.bazel gives crate_universe its manifests");
    let list = &module[start..];
    let list = &list[..list.find(']').expect("the manifests are closed")];
    let label = regex::Regex::new(r#""(//[^"]*)""#).expect("a pattern");
    let mut given = BTreeSet::new();
    let mut report = Vec::new();
    for found in label.captures_iter(list) {
        let (package, path) = labelled_path(&found[1]);
        // A label is of the package that holds the file: one whose directory
        // has a BUILD file, and no package below it.
        if !package.is_empty() && !root.join(&package).join("BUILD.bazel").is_file() {
            report.push(format!("{}: {package} is no package", &found[1]));
        }
        let mut directory = Path::new(&path).parent();
        while let Some(dir) = directory {
            if dir.as_os_str().is_empty() || dir == Path::new(&package) {
                break;
            }
            if root.join(dir).join("BUILD.bazel").is_file() {
                report.push(format!(
                    "{}: {} is a package, which holds the file",
                    &found[1],
                    dir.display()
                ));
                break;
            }
            directory = dir.parent();
        }
        given.insert(path);
    }
    let missing: Vec<&String> = expected.difference(&given).collect();
    let extra: Vec<&String> = given.difference(&expected).collect();
    if !missing.is_empty() || !extra.is_empty() {
        report.push(format!(
            "MODULE.bazel's manifests are not the workspace's: missing {missing:?}, not members {extra:?}"
        ));
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// The package that holds `path`: the nearest directory above it, or it
/// itself for a directory, that has a BUILD file, the root when none has.
fn package_of(root: &Path, path: &str) -> String {
    let mut directory = Some(Path::new(path));
    while let Some(dir) = directory {
        if dir.as_os_str().is_empty() {
            break;
        }
        if root.join(dir).join("BUILD.bazel").is_file() {
            return dir.to_str().expect("a path of text").to_string();
        }
        directory = dir.parent();
    }
    String::new()
}

/// The label the package that holds `member` gives it by as a member of the
/// generator's witness, and a finding when it gives none.
fn witness_label(root: &Path, member: &str, report: &mut Vec<String>) -> String {
    let package = package_of(root, member);
    let build = if package.is_empty() {
        ROOT_BUILD.to_string()
    } else {
        format!("{package}/BUILD.bazel")
    };
    let text = read(&build);
    // From the package's directory, which a tree may be itself.
    let relative = Path::new(member)
        .strip_prefix(&package)
        .expect("a member is in its package")
        .to_str()
        .expect("a path of text");
    let whole = format!("\"{}/**\"", relative.split('/').next().unwrap_or(relative));
    let named = ["\"**\"".to_string(), format!("\"{relative}\""), whole]
        .iter()
        .any(|given| text.contains(given));
    if !text.contains("name = \"witness\"") || !named {
        report.push(format!(
            "{member}: the filegroup witness of {build} does not give it"
        ));
    }
    format!("//{package}:witness")
}

/// The `data` of the build script of the BUILD file `build`, each label as it
/// reads from anywhere and a file of the package by its path.
fn given_to_the_build_script(build: &str) -> BTreeSet<String> {
    let text = read(build);
    let package = build
        .strip_suffix("/BUILD.bazel")
        .expect("the package has a directory");
    let script = &text[text
        .find("cargo_build_script(")
        .unwrap_or_else(|| panic!("{build} declares a build script"))..];
    // With the space before it, which the name `compile_data` has not.
    let data = &script[script
        .find(" data = [")
        .unwrap_or_else(|| panic!("{build}: the build script is given data"))..];
    let data = &data[..data.find(']').expect("the data is closed")];
    regex::Regex::new(r#""([^"]+)""#)
        .expect("a pattern")
        .captures_iter(data)
        .map(|found| match (&found[1], found[1].strip_prefix(':')) {
            (_, Some(name)) => format!("//{package}:{name}"),
            (label, None) if label.starts_with("//") => label.to_string(),
            (path, None) => format!("{package}/{path}"),
        })
        .collect()
}

/// The packages below the directory `tree`, each by its path from the root: a
/// filegroup gives no file of a package below its own, whatever its glob says.
fn packages_below(root: &Path, tree: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![tree.to_string()];
    while let Some(directory) = pending.pop() {
        let entries = fs::read_dir(root.join(&directory))
            .unwrap_or_else(|e| panic!("read the directory {directory}: {e}"));
        for entry in entries {
            let entry = entry.expect("a directory entry");
            if !entry.file_type().expect("the entry's type").is_dir() {
                continue;
            }
            let name = entry.file_name();
            let path = format!("{directory}/{}", name.to_str().expect("a name of text"));
            if root.join(&path).join("BUILD.bazel").is_file() {
                found.push(path.clone());
            }
            pending.push(path);
        }
    }
    found.sort();
    found
}

#[test]
fn the_build_script_is_given_every_member_of_the_witness() {
    let root = repo_root();
    let given = given_to_the_build_script(GENERATOR_BUILD);
    let mut report = Vec::new();
    let below: Vec<String> = WITNESS_TREES
        .iter()
        .flat_map(|tree| packages_below(&root, tree))
        .collect();
    let members = WITNESS_FILES.iter().chain(WITNESS_TREES).copied();
    for member in members.chain(below.iter().map(String::as_str)) {
        let label = witness_label(&root, member, &mut report);
        if !given.contains(&label) {
            report.push(format!(
                "{member}: the build script of {GENERATOR_BUILD} is not given {label}"
            ));
        }
    }
    assert!(
        below.contains(&package_of(&root, "sce-build/crates/formal")),
        "the judges are a package of their own below a tree of the witness: {below:?}"
    );
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// The scripts of the core, of the emitter and of the judges copy what their
/// libraries compile in from outside their sources, and a file one is not given is
/// one its library cannot find. The run-time files are given to two of them: the
/// core reads them and compiles the schemas in, the emitter the templates.
#[test]
fn each_build_script_is_given_every_file_it_copies() {
    let root = repo_root();
    let mut report = Vec::new();
    for library in [Library::Core, Library::Emitter, Library::Judges] {
        let (build, tree) = match library {
            Library::Core => (CORE_BUILD, Some("stdlib")),
            Library::Emitter => (EMITTER_BUILD, None),
            Library::Judges => (JUDGES_BUILD, None),
        };
        let given = given_to_the_build_script(build);
        for file in library.files().chain(tree) {
            if given.contains(file) {
                continue;
            }
            let label = witness_label(&root, file, &mut report);
            if !given.contains(&label) {
                report.push(format!(
                    "{file}: the build script of {build} is not given {label}"
                ));
            }
        }
    }
    // The kind examples and the run-time files, each by a filegroup of its own.
    let run_time = RUN_TIME_SCHEMAS
        .iter()
        .map(|schema| format!("\"{schema}\""))
        .chain(std::iter::once(format!("\"{RUN_TIME_TREE}/**")))
        .map(|needed| {
            (
                "//:run_time",
                ROOT_BUILD,
                needed,
                vec![CORE_BUILD, EMITTER_BUILD],
            )
        });
    let examples = (
        "//sce-build:kind_examples",
        GENERATOR_BUILD,
        "\"kind-examples/**\"".to_string(),
        vec![CORE_BUILD],
    );
    for (label, build, needed, scripts) in run_time.chain(std::iter::once(examples)) {
        for script in scripts {
            if !given_to_the_build_script(script).contains(label) {
                report.push(format!("the build script of {script} is not given {label}"));
            }
        }
        if !read(build).contains(&needed) {
            report.push(format!("{build} does not give {needed} as {label}"));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}
