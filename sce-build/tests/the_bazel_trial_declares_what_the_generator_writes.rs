// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The Bazel trial of docs/adr/0237 (step b), held to the repository without
// running Bazel. The trial declares one tree, runtime-c, in
// tools/bazel/trees/runtime_c.bzl, and `sce_tree` of tools/bazel/sce_tree.bzl
// turns each of its generations into one action per document with declared
// outputs. What the actions do is `bazel test //:runtime_c_is_the_committed_tree`'s
// to judge; what is judged here is that the declaration says what the tree's
// manifest and the generator say:
//
// - it declares the generations the manifest declares
//   (`the_trial_declares_the_generations_its_manifest_declares`);
// - each generation, run as the Bazel action runs it, writes the files it
//   declares and the committed bytes, and reads nothing it does not give
//   (`each_generation_writes_what_it_declares_and_reads_only_what_it_is_given`);
// - the module pins what the repository pins
//   (`the_module_pins_the_releases_the_repository_pins`);
// - crate_universe is given every member of the Cargo workspace by a label of
//   the package that holds it
//   (`crate_universe_is_given_every_member_of_the_cargo_workspace`);
// - the generator's build script is given every member of its witness
//   (`the_build_script_is_given_every_member_of_the_witness`), and the core's
//   and the judges' everything their libraries compile in from a copy
//   (`each_build_script_is_given_every_file_it_copies`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::action::generation::{OUTPUT_PLACEHOLDER, READS_FLAG};
use sce_build::action::tree::{tree, PlacedGeneration};
use sce_build::generator_witness::{
    compiled_in_by_the_judges, compiled_in_files, RUN_TIME_SCHEMAS, RUN_TIME_TREE, WITNESS_FILES,
    WITNESS_TREES,
};
use sce_build::run_time_files::{COMPILED_IN, VARIABLE};
use serde::Deserialize;

/// The trial tree's declaration.
const TRIAL: &str = "tools/bazel/trees/runtime_c.bzl";

/// What opens and closes the JSON text the declaration decodes.
const JSON_OPENS: &str = "json.decode(\"\"\"";
const JSON_CLOSES: &str = "\"\"\"";

/// The argument the document's path is given as, and the part of an output's
/// name its document's name is given as (tools/bazel/sce_tree.bzl).
const SOURCE: &str = "{src}";
const STEM: &str = "{stem}";

/// The root package of the module, the package of the generator, that of its
/// core and that of its judges.
const ROOT_BUILD: &str = "BUILD.bazel";
const GENERATOR_BUILD: &str = "sce-build/BUILD.bazel";
const CORE_BUILD: &str = "sce-build/src/BUILD.bazel";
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

/// A tree as tools/bazel/trees declares it for `sce_tree`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    tree: String,
    committed: bool,
    generations: Vec<DeclaredGeneration>,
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

/// One action `sce_tree` declares: a generation on one document.
#[derive(Debug)]
struct Action {
    document: String,
    arguments: Vec<String>,
    environment: BTreeMap<String, String>,
    place: String,
    outputs: BTreeSet<String>,
    inputs: BTreeSet<String>,
}

fn declaration() -> Declaration {
    let text = read(TRIAL);
    let start = text
        .find(JSON_OPENS)
        .unwrap_or_else(|| panic!("{TRIAL} decodes no JSON text"))
        + JSON_OPENS.len();
    let end = start
        + text[start..]
            .find(JSON_CLOSES)
            .unwrap_or_else(|| panic!("{TRIAL} does not close its JSON text"));
    serde_json::from_str(&text[start..end])
        .unwrap_or_else(|e| panic!("{TRIAL} holds no declaration of a tree: {e}"))
}

/// The files `pattern` matches from the root, as Bazel's `glob` matches the
/// patterns a declaration writes: a path, or a path whose last component holds
/// one `*`. Any other pattern is refused rather than matched in a way `glob`
/// might not match it.
fn matched(root: &Path, pattern: &str) -> Vec<String> {
    let (directory, name) = pattern.rsplit_once('/').unwrap_or(("", pattern));
    assert!(
        !directory.contains('*') && name.matches('*').count() <= 1,
        "{TRIAL}: the pattern {pattern} is not one this test reads as glob does"
    );
    let Some((prefix, suffix)) = name.split_once('*') else {
        assert!(
            root.join(pattern).is_file(),
            "{TRIAL}: {pattern} names no file"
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
        "{TRIAL}: {pattern} matches no file, which glob refuses"
    );
    found
}

/// The name of `document` without `.scxml`, as `sce_tree` takes it.
fn stem(document: &str) -> &str {
    let name = document.rsplit('/').next().unwrap_or(document);
    name.strip_suffix(".scxml")
        .unwrap_or_else(|| panic!("{TRIAL}: {document} is not an .scxml document"))
}

/// Every action the declaration makes `sce_tree` declare.
fn actions(root: &Path, declared: &Declaration) -> Vec<Action> {
    let mut actions = Vec::new();
    for generation in &declared.generations {
        for pattern in &generation.documents {
            for document in matched(root, pattern) {
                let name = stem(&document);
                actions.push(Action {
                    arguments: generation
                        .arguments
                        .iter()
                        .map(|argument| argument.replace(SOURCE, &document))
                        .collect(),
                    environment: generation.environment.clone(),
                    place: generation.place.clone(),
                    outputs: generation
                        .outputs
                        .iter()
                        .map(|output| output.replace(STEM, name))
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
fn the_trial_declares_the_generations_its_manifest_declares() {
    let root = repo_root();
    let declared = declaration();
    let manifest = tree(&root, &declared.tree)
        .unwrap_or_else(|e| panic!("{TRIAL} names the tree {}: {e}", declared.tree));
    assert_eq!(
        declared.committed, manifest.tree.committed,
        "{TRIAL} and the manifest of {} disagree on whether the checkout commits it",
        declared.tree
    );
    let expanded = manifest.expand(&root).expect("the manifest expands");
    // A step the trial does not declare would stand between the generator and
    // the committed file: `sce_tree` runs generations and nothing else.
    assert!(
        expanded.indexes.is_empty() && expanded.formats.is_empty(),
        "the manifest of {} writes an index or formats its files, which {TRIAL} does not declare",
        declared.tree
    );
    let skipping: Vec<&Vec<String>> = expanded
        .generations
        .iter()
        .filter(|placed| placed.skip_unsupported)
        .map(|placed| &placed.generation.arguments)
        .collect();
    assert!(
        skipping.is_empty(),
        "the manifest of {} lets a generation be refused, which an action of {TRIAL} cannot be: {skipping:?}",
        declared.tree
    );

    let actions = actions(&root, &declared);
    let of_manifest: BTreeSet<Shape> = expanded.generations.iter().map(shape_of_placed).collect();
    let of_bazel: BTreeSet<Shape> = actions.iter().map(shape_of_action).collect();
    let missing: Vec<&Shape> = of_manifest.difference(&of_bazel).collect();
    let extra: Vec<&Shape> = of_bazel.difference(&of_manifest).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "{TRIAL} does not declare the generations of the manifest of {}:\n\
         only the manifest: {missing:#?}\nonly the trial: {extra:#?}",
        declared.tree
    );
    assert_eq!(
        actions.len(),
        expanded.generations.len(),
        "{TRIAL} declares a generation of the manifest of {} more than once",
        declared.tree
    );
}

#[test]
fn each_generation_writes_what_it_declares_and_reads_only_what_it_is_given() {
    let root = repo_root();
    let canonical_root = root.canonicalize().expect("the root resolves");
    let binary = sce_codegen_bin()
        .canonicalize()
        .expect("the generator resolves");
    let declared = declaration();
    let manifest = tree(&root, &declared.tree).expect("the trial names a tree");
    let expanded = manifest.expand(&root).expect("the manifest expands");
    let keep_of: BTreeMap<Shape, &Vec<String>> = expanded
        .generations
        .iter()
        .map(|placed| (shape_of_placed(placed), &placed.keep))
        .collect();

    let mut report = Vec::new();
    for action in actions(&root, &declared) {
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
        if declared.committed {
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
                    "{shown}: runs the tool {tool}, which no action of {TRIAL} is given"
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
    assert!(
        report.is_empty(),
        "the actions of {TRIAL} are not what the generator does ({} finding(s)):\n{}",
        report.len(),
        report.join("\n")
    );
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

/// The scripts of the core and of the judges copy what their libraries compile
/// in from outside their sources, and a file one is not given is one its
/// library cannot find.
#[test]
fn each_build_script_is_given_every_file_it_copies() {
    let root = repo_root();
    let given = given_to_the_build_script(CORE_BUILD);
    let to_the_judges = given_to_the_build_script(JUDGES_BUILD);
    let mut report = Vec::new();
    for file in compiled_in_files().chain(std::iter::once("stdlib")) {
        let (build, given) = if compiled_in_by_the_judges(file) {
            (JUDGES_BUILD, &to_the_judges)
        } else {
            (CORE_BUILD, &given)
        };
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
    // The kind examples and the run-time files, each by a filegroup of its own.
    for (label, build, needed) in [(
        "//sce-build:kind_examples",
        GENERATOR_BUILD,
        "kind-examples",
    )]
    .into_iter()
    .map(|(label, build, tree)| (label, build, format!("\"{tree}/**\"")))
    .chain(
        RUN_TIME_SCHEMAS
            .iter()
            .map(|schema| format!("\"{schema}\""))
            .chain(std::iter::once(format!("\"{RUN_TIME_TREE}/**")))
            .map(|needed| ("//:run_time", ROOT_BUILD, needed)),
    ) {
        if !given.contains(label) {
            report.push(format!(
                "the build script of {CORE_BUILD} is not given {label}"
            ));
        }
        if !read(build).contains(&needed) {
            report.push(format!("{build} does not give {needed} as {label}"));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}
