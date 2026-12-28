// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The generated trees Bazel builds (docs/adr/0237, step b), held to the repository
// without running Bazel. Each file of tools/bazel/trees declares one tree, and
// `sce_trees` of tools/bazel/sce_tree.bzl turns each of its generations into one
// action per document with declared outputs, writes its index and formats what the
// tree formats, or materializes the tree whole in one action. What the actions do is
// `bazel test //:every_tree_is_the_committed_tree`'s to judge; what is judged here
// is that a declaration says what the tree's manifest and the generator say:
//
// - it declares the generations, the indexes and the formatters its manifest
//   declares, and the packages its committed files are in
//   (`each_tree_declares_what_its_manifest_declares`,
//   `each_committed_tree_names_the_packages_that_export_it`);
// - each generation, run as the Bazel action runs it and formatted as the tree
//   is, writes the files it declares and the committed bytes, and reads nothing
//   it does not give
//   (`each_generation_writes_what_it_declares_and_reads_only_what_it_is_given`);
// - each row of what the documents import is of a document a tree is generated from
//   (`each_row_of_the_imports_is_of_a_document_a_tree_is_generated_from`);
// - a tree declared as one directory, since its documents decide its files, is given
//   every file its manifest lists, and the small ones are run from what they are
//   given and are the checkout's, as a harness of the conformance catalog is written
//   (`a_materialized_tree_is_given_what_its_manifest_lists`,
//   `a_materialized_tree_is_the_checkouts_from_what_it_is_given`,
//   `a_document_leads_to_what_the_generator_reads_by_a_rule`,
//   `a_harness_is_written_from_what_its_tree_is_given`);
// - the root package declares every tree, and the lane of the gate runs where a
//   file of one moves (`every_declared_tree_is_built_and_judged`);
// - the module pins what the repository pins
//   (`the_module_pins_the_releases_the_repository_pins`,
//   `the_module_pins_the_clang_format_the_repository_pins`);
// - crate_universe is given every member of the Cargo workspace by a label of
//   the package that holds it
//   (`crate_universe_is_given_every_member_of_the_cargo_workspace`);
// - the generator's build script is given every member of its witness
//   (`the_build_script_is_given_every_member_of_the_witness`), its commands' the
//   members that generate and no other
//   (`the_script_of_the_commands_is_given_what_generates_and_no_judge`), and the core's,
//   the emitter's and the judges' everything their libraries compile in from a
//   copy (`each_build_script_is_given_every_file_it_copies`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::available_parallelism;

use sce_build::action::generation::{OUTPUT_PLACEHOLDER, READS_FLAG};
use sce_build::action::tree::{tree, FormatTool, PlacedGeneration, MANIFEST_DIRECTORY};
use sce_build::formatter::{CLANG_FORMAT, CLANG_FORMAT_MAJOR};
use sce_build::generator_witness::{
    witness_paths, Library, Scope, RUN_TIME_SCHEMAS, RUN_TIME_TREE, WITNESS_FILES, WITNESS_TREES,
};
use sce_build::import_closure::{self, WalkOptions};
use sce_build::run_time_files::{COMPILED_IN, VARIABLE};
use sce_build::toolchain::{override_var_for, require_or_skip};
use serde::Deserialize;

/// Where the trees are declared, one a file.
const TREES: &str = "tools/bazel/trees";

/// What the documents of the trees import, for every tree.
const DOCUMENT_IMPORTS: &str = "tools/bazel/document_imports.bzl";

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

/// The part of an index's line the name of a module is given as.
const MODULE: &str = "{module}";

/// The lane that runs the gate of the trees.
const LANE: &str = ".github/workflows/bazel-trees.yml";

/// The root package of the module, the package of the generator, and those of
/// its core, its commands, its emitter and its judges.
const ROOT_BUILD: &str = "BUILD.bazel";
const GENERATOR_BUILD: &str = "sce-build/BUILD.bazel";
const CORE_BUILD: &str = "sce-build/src/BUILD.bazel";
const COMMANDS_BUILD: &str = "sce-build/crates/commands/BUILD.bazel";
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
    /// The packages below the root that hold the committed files.
    #[serde(default)]
    packages: Vec<String>,
    /// What a tree is materialized from whole, by patterns: its files are then one
    /// directory's, and nothing else of it is declared.
    #[serde(default)]
    given: Vec<String>,
    #[serde(default)]
    generations: Vec<DeclaredGeneration>,
    #[serde(default)]
    indexes: Vec<DeclaredIndex>,
    #[serde(default)]
    formats: Vec<DeclaredFormat>,
}

/// An index of a declaration: the file of a directory that holds `header` and the
/// lines of the modules beside it.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DeclaredIndex {
    directory: String,
    file: String,
    header: String,
    #[serde(default)]
    entries: Vec<DeclaredEntry>,
}

/// The modules of one kind an index names: the pattern of their files, and the line
/// written for each.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DeclaredEntry {
    files: String,
    line: String,
}

/// A formatter of a declaration, and the directories whose files it formats.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct DeclaredFormat {
    tool: String,
    directories: Vec<String>,
}

/// A declaration, the file it is in and the name that file gives it.
struct Declared {
    path: String,
    constant: String,
    declaration: Declaration,
}

/// The documents each document imports, as [`DOCUMENT_IMPORTS`] gives them: glob
/// patterns by the path of the document.
type Imports = BTreeMap<String, Vec<String>>;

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
    /// What the arguments name beside the document.
    #[serde(default)]
    inputs: Vec<String>,
    /// The tools the generator runs, by the names it runs them by.
    #[serde(default)]
    tools: Vec<String>,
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
    tools: BTreeSet<String>,
}

/// The name the file at `path` gives the JSON text it decodes, and that text.
fn decoded(path: &str) -> (String, String) {
    let text = read(path);
    let at = text
        .find(JSON_OPENS)
        .unwrap_or_else(|| panic!("{path} decodes no JSON text"));
    let start = at + JSON_OPENS.len();
    let end = start
        + text[start..]
            .find(JSON_CLOSES)
            .unwrap_or_else(|| panic!("{path} does not close its JSON text"));
    let name = text[..at].rsplit('\n').next().unwrap_or_default();
    (name.to_string(), text[start..end].to_string())
}

/// What the documents of the trees import.
fn document_imports() -> Imports {
    let (_, text) = decoded(DOCUMENT_IMPORTS);
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("{DOCUMENT_IMPORTS} holds no table of imports: {e}"))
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
            let (constant, text) = decoded(&path);
            Declared {
                constant,
                declaration: serde_json::from_str(&text)
                    .unwrap_or_else(|e| panic!("{path} holds no declaration of a tree: {e}")),
                path,
            }
        })
        .collect()
}

/// The files `pattern` matches from the root, as Bazel's `glob` matches the
/// patterns a declaration writes: a path, a path whose last component holds one
/// `*`, or every file below a directory (`<directory>/**`). Any other pattern is refused rather than matched in a way `glob`
/// might not match it.
fn matched(root: &Path, declared_in: &str, pattern: &str) -> Vec<String> {
    let (directory, name) = pattern.rsplit_once('/').unwrap_or(("", pattern));
    if name == "**" && !directory.contains('*') {
        let listed = root.join(directory);
        assert!(
            listed.is_dir(),
            "{declared_in}: {pattern} names no directory"
        );
        return files_under(&listed)
            .into_iter()
            .map(|file| format!("{directory}/{file}"))
            .collect();
    }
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
    let imports = document_imports();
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
                    inputs: generation
                        .inputs
                        .iter()
                        .chain(imports.get(&document).into_iter().flatten())
                        .flat_map(|pattern| matched(root, &declared.path, pattern))
                        .collect(),
                    tools: generation.tools.iter().cloned().collect(),
                    document,
                });
            }
        }
    }
    actions
}

/// Every file a tree materialized whole is given (`_given` of
/// tools/bazel/sce_tree.bzl): its manifest, and what each pattern of `given`
/// names. Empty for a tree of declared generations.
fn given_files(root: &Path, declared: &Declared) -> BTreeSet<String> {
    let declaration = &declared.declaration;
    if declaration.given.is_empty() {
        return BTreeSet::new();
    }
    declaration
        .given
        .iter()
        .flat_map(|pattern| matched(root, &declared.path, pattern))
        .chain([format!("{MANIFEST_DIRECTORY}/{}.toml", declaration.tree)])
        .collect()
}

/// A root that holds the files `given` of the checkout and no other, as the action
/// of a tree materialized whole lays them out.
fn laid_out(root: &Path, given: &BTreeSet<String>) -> tempfile::TempDir {
    let laid = tempfile::tempdir().expect("a root for what is given");
    for file in given {
        let to = laid.path().join(file);
        fs::create_dir_all(to.parent().expect("a file of a directory")).expect("its directory");
        fs::copy(root.join(file), &to).unwrap_or_else(|e| panic!("copy {file}: {e}"));
    }
    laid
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
        || keep
            .iter()
            .any(|pattern| matches_by_component(pattern, relative))
}

/// Whether `path` matches `pattern` component by component.
fn matches_by_component(pattern: &str, path: &str) -> bool {
    let patterns: Vec<&str> = pattern.split('/').collect();
    let names: Vec<&str> = path.split('/').collect();
    patterns.len() == names.len()
        && patterns
            .iter()
            .zip(&names)
            .all(|(pattern, name)| wildcard(pattern, name))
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
        if !declaration.given.is_empty() {
            assert!(
                !declaration.committed
                    && declaration.packages.is_empty()
                    && declaration.generations.is_empty()
                    && declaration.indexes.is_empty()
                    && declaration.formats.is_empty(),
                "{path} declares {name} as one directory, whose content is `materialize`'s, \
                 and says more of it than what it is given"
            );
            assert!(
                expanded.formats.is_empty(),
                "the manifest of {name} runs a formatter, which the action of {path} is given none of"
            );
            continue;
        }
        let formats: Vec<DeclaredFormat> = expanded
            .formats
            .iter()
            .map(|format| DeclaredFormat {
                tool: match format.tool {
                    FormatTool::Rustfmt => "rustfmt".to_string(),
                },
                directories: format.directories.clone(),
            })
            .collect();
        assert_eq!(
            declaration.formats, formats,
            "{path} does not declare the formatters of the manifest of {name}"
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
                    index.except.is_empty()
                        && index
                            .entries
                            .iter()
                            .all(|entry| entry.files.matches('*').count() <= 1)
                        && !index.directories.contains('*')
                        && !index.file.contains("{dir}"),
                    "the manifest of {name} writes an index of a form {path} does not declare: {index:?}"
                );
                DeclaredIndex {
                    directory: index.directories.clone(),
                    file: index.file.clone(),
                    header: index.header.clone(),
                    entries: index
                        .entries
                        .iter()
                        .map(|entry| DeclaredEntry {
                            files: entry.files.clone(),
                            line: entry.line.clone(),
                        })
                        .collect(),
                }
            })
            .collect();
        assert_eq!(
            declaration.indexes, indexes,
            "{path} does not declare the indexes of the manifest of {name}"
        );
    }
}

/// A committed file is a file of the package that holds it, and only that package
/// can give it to the test that compares it.
#[test]
fn each_committed_tree_names_the_packages_that_export_it() {
    let root = repo_root();
    let mut report = Vec::new();
    for declared in &declarations() {
        let Declared {
            path, declaration, ..
        } = declared;
        if !declaration.committed {
            continue;
        }
        let manifest = tree(&root, &declaration.tree).expect("the declaration names a tree");
        let mut holding = BTreeSet::new();
        for committed in &manifest.tree.roots {
            let below = packages_below(&root, committed);
            if !below.is_empty() {
                report.push(format!(
                    "{path}: {committed} holds the packages {below:?}, whose files it cannot give"
                ));
            }
            let package = package_of(&root, committed);
            if package.is_empty() {
                continue;
            }
            let build = format!("{package}/BUILD.bazel");
            let relative = committed
                .strip_prefix(&format!("{package}/"))
                .expect("the tree is below its package");
            let exported = regex::Regex::new(&format!(
                r#"exports_files\(\s*glob\(\["{}/\*\*"\]\)"#,
                regex::escape(relative)
            ))
            .expect("a pattern");
            if !exported.is_match(&read(&build)) {
                report.push(format!(
                    "{build} does not export {relative}, which {path} holds"
                ));
            }
            holding.insert(package);
        }
        let named: BTreeSet<String> = declaration.packages.iter().cloned().collect();
        if named != holding {
            report.push(format!(
                "{path} says its committed files are of {named:?}, and they are of {holding:?}"
            ));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// The files of the checkout `file` leads to: what its text names from the directory it is
/// in, the values of a document's attributes or the words of a deployment, and of a
/// document each file the generator reads for it, some by a rule and not by their paths
/// (the element type `T` of a collection is of `T.scxml`, each entry of
/// `sce:candidates` is a document).
fn named_files(root: &Path, file: &str) -> Vec<String> {
    let mut found = Vec::new();
    let words = if file.ends_with(".scxml") {
        found.extend(
            import_closure::reads(&[root.join(file)], WalkOptions::default())
                .iter()
                .filter_map(|read| read.strip_prefix(root).ok()?.to_str())
                .map(str::to_string),
        );
        r#"="([^"{}<>]+)""#
    } else if file.ends_with(".yaml") {
        r"([\w./-]+)"
    } else {
        return found;
    };
    let directory = file.rsplit_once('/').map_or("", |(directory, _)| directory);
    let text = read(file);
    let pattern = regex::Regex::new(words).expect("a pattern");
    let named = pattern.captures_iter(&text).filter_map(|word| {
        let mut parts: Vec<&str> = directory
            .split('/')
            .filter(|part| !part.is_empty())
            .collect();
        for part in word[1].split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop()?;
                }
                name => parts.push(name),
            }
        }
        Some(parts.join("/"))
    });
    found.extend(named.filter(|named| root.join(named).is_file()));
    found
}

/// The candidates of a dynamic invoke stand in one attribute, so no value of the document
/// is the path of one: they are followed because the generator reads them. Turns red if
/// `named_files` answers from a document's text alone.
#[test]
fn a_document_leads_to_what_the_generator_reads_by_a_rule() {
    let of = "sce-build/tests/fixtures/static_datamodel";
    let led = named_files(&repo_root(), &format!("{of}/static_invoke_hybrid.scxml"));
    for candidate in ["static_hybrid_first", "static_hybrid_second"] {
        let file = format!("{of}/{candidate}.scxml");
        assert!(led.contains(&file), "it does not lead to {file}: {led:?}");
    }
}

/// A tree materialized whole is given a root that holds nothing else. A directory the
/// declaration leaves out is one the manifest then lists empty, so the tree would lack
/// files and no run would be refused: the manifest expands there to what it expands to
/// in the checkout. A document or an import left out is refused by the run, and is
/// found here without one. A file no argument and no document names is not found here:
/// `a_harness_is_written_from_what_its_tree_is_given` runs what reads one.
#[test]
fn a_materialized_tree_is_given_what_its_manifest_lists() {
    let root = repo_root();
    let mut report = Vec::new();
    for declared in &declarations() {
        let Declared {
            path, declaration, ..
        } = declared;
        for pattern in declaration
            .given
            .iter()
            .filter(|pattern| pattern.starts_with("sce-build/"))
        {
            let fixtures = pattern
                .strip_prefix("sce-build/tests/fixtures/")
                .and_then(|directory| directory.strip_suffix("/**"))
                .is_some_and(|directory| !directory.contains('/'));
            if !fixtures && pattern != "sce-build/kind-examples/**" {
                report.push(format!(
                    "{path} is given {pattern}, which {GENERATOR_BUILD} gives as no directory"
                ));
            }
        }
        let given = given_files(&root, declared);
        if given.is_empty() {
            continue;
        }
        let name = &declaration.tree;
        let in_the_checkout = tree(&root, name)
            .and_then(|manifest| manifest.expand(&root))
            .unwrap_or_else(|e| panic!("{path}: {name} in the checkout: {e}"));
        let laid = laid_out(&root, &given);
        match tree(laid.path(), name).and_then(|manifest| manifest.expand(laid.path())) {
            Err(e) => report.push(format!("{path}: {name} from what it is given: {e}")),
            Ok(expanded) if expanded.generations != in_the_checkout.generations => {
                report.push(format!(
                    "{path}: {name} is {} generation(s) from what it is given and {} in the checkout",
                    expanded.generations.len(),
                    in_the_checkout.generations.len()
                ));
            }
            Ok(_) => {}
        }
        let mut pending: Vec<String> = in_the_checkout
            .generations
            .iter()
            .flat_map(|placed| &placed.generation.arguments)
            .filter(|argument| root.join(argument).is_file())
            .cloned()
            .collect();
        let mut seen = BTreeSet::new();
        while let Some(file) = pending.pop() {
            if !seen.insert(file.clone()) {
                continue;
            }
            if !given.contains(&file) {
                report.push(format!(
                    "{path}: {name} reads {file}, which it is not given"
                ));
            }
            pending.extend(named_files(&root, &file));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// The trees materialized whole that are a few generations each. A run of the others
/// is minutes, and the gate's lane makes it.
const SMALL_TREES: [&str; 4] = [
    "browser-node-kit",
    "rust-server-suite",
    "swift-ecmascript",
    "swift-statecharts",
];

/// The files `materialize` writes of `name` from the checkout at `root`, run on a cache
/// of its own as the Bazel action runs it.
fn materialized(root: &Path, name: &str) -> BTreeMap<String, Vec<u8>> {
    let scratch = tempfile::tempdir().expect("a directory for the tree");
    let into = scratch.path().join("tree");
    let jobs = available_parallelism().map_or(1, usize::from);
    let run = Command::new(sce_codegen_bin())
        .args(["materialize", name, "--into"])
        .arg(&into)
        .args(["--jobs", &jobs.to_string()])
        .current_dir(root)
        .env("SCE_WORKSPACE_ROOT", root)
        .env("SCE_ACTION_CACHE", scratch.path().join("cache"))
        .env(VARIABLE, COMPILED_IN)
        .output()
        .expect("sce-codegen runs");
    assert!(
        run.status.success(),
        "materialize {name} from {}:\n{}",
        root.display(),
        String::from_utf8_lossy(&run.stderr)
    );
    files_under(&into)
        .into_iter()
        .map(|file| {
            let bytes = fs::read(into.join(&file)).expect("read a file of the tree");
            (file, bytes)
        })
        .collect()
}

#[test]
fn a_materialized_tree_is_the_checkouts_from_what_it_is_given() {
    let root = repo_root();
    let declarations = declarations();
    for name in SMALL_TREES {
        let declared = declarations
            .iter()
            .find(|declared| declared.declaration.tree == name)
            .unwrap_or_else(|| panic!("{TREES} declares no {name}"));
        let laid = laid_out(&root, &given_files(&root, declared));
        let of_the_action = materialized(laid.path(), name);
        assert!(!of_the_action.is_empty(), "{name} is a tree of no file");
        let of_the_checkout = materialized(&root, name);
        let differing: Vec<&String> = of_the_action
            .keys()
            .chain(of_the_checkout.keys())
            .filter(|file| of_the_action.get(*file) != of_the_checkout.get(*file))
            .collect();
        assert!(
            differing.is_empty(),
            "{name} from what {} gives it is not the checkout's: {differing:?}",
            declared.path
        );
    }
}

/// The commands that read the documents they are given and what those import, each named
/// in an argument or in a document's text. Any other reads files of its own choosing.
const READ_THEIR_DOCUMENTS: [&str; 2] = ["generate", "orchestrate"];

/// The files `placed` keeps of what the generator writes, run from `root` as the Bazel
/// action runs it: given the generation's environment and nothing of this process's, so
/// no variable of its caller answers for a file that is not there. What the generation
/// writes and does not keep is no file of the tree: a suite written into a directory of
/// its own names the checkout it was written from in the build file it brings.
fn kept_of_a_run(
    root: &Path,
    placed: &PlacedGeneration,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let out = tempfile::tempdir().expect("a directory for what it writes");
    let out_text = out.path().display().to_string();
    let run = Command::new(sce_codegen_bin())
        .args(
            placed
                .generation
                .arguments
                .iter()
                .map(|argument| argument.replace(OUTPUT_PLACEHOLDER, &out_text)),
        )
        .current_dir(root)
        .env_clear()
        .envs(std::env::var_os("PATH").map(|path| ("PATH", path)))
        .env(VARIABLE, COMPILED_IN)
        .env("SCE_WORKSPACE_ROOT", root)
        .envs(&placed.generation.environment)
        .output()
        .expect("sce-codegen runs");
    if !run.status.success() {
        return Err(String::from_utf8_lossy(&run.stderr).into_owned());
    }
    Ok(files_under(out.path())
        .into_iter()
        .filter(|file| kept(&placed.keep, file))
        .map(|file| {
            let bytes = fs::read(out.path().join(&file)).expect("read what it wrote");
            (file, bytes)
        })
        .collect())
}

/// The harness of the conformance catalog is held to an oracle that stands beside the
/// catalog, and no argument and no document names it. So a generation of a command that
/// is not of `READ_THEIR_DOCUMENTS` is run, from what its tree is given and nothing else,
/// and writes the files of the tree it writes in the checkout.
#[test]
fn a_harness_is_written_from_what_its_tree_is_given() {
    let root = repo_root();
    let mut commands = BTreeSet::new();
    let mut report = Vec::new();
    for declared in &declarations() {
        let given = given_files(&root, declared);
        if given.is_empty() {
            continue;
        }
        let path = &declared.path;
        let expanded = tree(&root, &declared.declaration.tree)
            .and_then(|manifest| manifest.expand(&root))
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        let laid = laid_out(&root, &given);
        for placed in &expanded.generations {
            let arguments = &placed.generation.arguments;
            if READ_THEIR_DOCUMENTS.contains(&arguments[0].as_str()) {
                continue;
            }
            commands.insert(arguments[0].clone());
            let shown = arguments.join(" ");
            let of_the_checkout = kept_of_a_run(&root, placed)
                .unwrap_or_else(|e| panic!("{path}: {shown}, in the checkout: {e}"));
            assert!(
                !of_the_checkout.is_empty(),
                "{path}: {shown} writes no file of the tree"
            );
            let of_the_given = match kept_of_a_run(laid.path(), placed) {
                Ok(files) => files,
                Err(e) => {
                    report.push(format!("{path}: {shown}, from what the tree is given: {e}"));
                    continue;
                }
            };
            let differing: BTreeSet<&String> = of_the_given
                .keys()
                .chain(of_the_checkout.keys())
                .filter(|file| of_the_given.get(*file) != of_the_checkout.get(*file))
                .collect();
            if !differing.is_empty() {
                report.push(format!(
                    "{path}: {shown}, from what the tree is given, writes {} file(s) other than \
                     in the checkout: {:?}",
                    differing.len(),
                    differing.iter().take(10).collect::<Vec<_>>()
                ));
            }
        }
    }
    assert!(
        !commands.is_empty(),
        "no tree writes a harness, so this test holds nothing"
    );
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// The formatter the file at `path` is kept in, by its name in the declaration.
fn formatter_of<'a>(declaration: &'a Declaration, path: &str) -> Option<&'a str> {
    let directory = path.rsplit_once('/').map_or("", |(directory, _)| directory);
    declaration
        .formats
        .iter()
        .filter(|format| {
            format
                .directories
                .iter()
                .any(|pattern| matches_by_component(pattern, directory))
        })
        .map(|format| format.tool.as_str())
        .find(|tool| match *tool {
            "rustfmt" => path.ends_with(".rs"),
            other => panic!("the declaration names the formatter {other}, which is none"),
        })
}

/// `text` as the Bazel action formats it (`_RUSTFMT` of tools/bazel/sce_tree.bzl):
/// from its standard input, with no configuration of the machine's. `None` where
/// there is no rustfmt to run.
fn rustfmt(text: &[u8]) -> Option<Vec<u8>> {
    let formatter = require_or_skip(
        "rustfmt",
        "hold a formatted file of a tree to the committed one",
    )?;
    let mut child = Command::new(formatter)
        .args(["--edition", &workspace_edition(), "--quiet"])
        .args(["--config-path", "/dev/null"])
        .current_dir(repo_root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("rustfmt starts");
    let mut input = child.stdin.take().expect("its standard input");
    let text = text.to_vec();
    let writer = std::thread::spawn(move || input.write_all(&text));
    let output = child.wait_with_output().expect("rustfmt ends");
    writer
        .join()
        .expect("the writer ends")
        .expect("rustfmt reads what it is given");
    assert!(
        output.status.success(),
        "rustfmt: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Some(output.stdout)
}

/// The edition of the Cargo workspace, which every Rust file of a tree is formatted
/// by.
fn workspace_edition() -> String {
    let workspace: toml::Value = toml::from_str(&read("Cargo.toml")).expect("Cargo.toml is TOML");
    workspace["workspace"]["package"]["edition"]
        .as_str()
        .expect("the workspace names an edition")
        .to_string()
}

/// Whether `written`, the file at `path` of the tree as what writes it leaves it, is
/// the committed file once the tree's formatter has run over it. A file whose
/// formatter is not there is not judged, which `rustfmt` says.
fn is_the_committed_file(declaration: &Declaration, path: &str, written: Vec<u8>) -> bool {
    let finished = match formatter_of(declaration, path) {
        None => written,
        Some(_) => match rustfmt(&written) {
            Some(formatted) => formatted,
            None => return true,
        },
    };
    fs::read(repo_root().join(path)).ok() == Some(finished)
}

/// The text of `index` beside the modules `files`: its header, and the lines of each
/// entry's modules in byte order.
fn index_text(index: &DeclaredIndex, files: &BTreeSet<String>) -> String {
    let mut text = index.header.clone();
    for entry in &index.entries {
        for file in files.iter().filter(|file| **file != index.file) {
            if wildcard(&entry.files, file) {
                let module = file
                    .rsplit_once('.')
                    .map_or(file.as_str(), |(stem, _)| stem);
                text.push_str(&entry.line.replace(MODULE, module));
            }
        }
    }
    text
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
    // The files the actions place, by directory, which an index names.
    let mut files_in: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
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
        for output in action.outputs.intersection(&written) {
            let placed = format!("{}/{output}", action.place);
            let generated = fs::read(out.path().join(output)).expect("read a generated file");
            if declaration.committed && !is_the_committed_file(declaration, &placed, generated) {
                report.push(format!(
                    "{shown}: writes {output} other than the committed {placed}"
                ));
            }
            if let Some((directory, file)) = placed.rsplit_once('/') {
                files_in
                    .entry(directory.to_string())
                    .or_default()
                    .insert(file.to_string());
            }
        }

        let given: BTreeSet<&str> = std::iter::once(action.document.as_str())
            .chain(action.inputs.iter().map(String::as_str))
            .collect();
        let mut unread = action.inputs.clone();
        let canonical_out = out
            .path()
            .canonicalize()
            .expect("the output directory resolves");
        let listed = fs::read_to_string(&reads_file)
            .unwrap_or_else(|e| panic!("{shown}: no read set ({e})"));
        let ran: BTreeSet<String> = listed
            .lines()
            .filter_map(|line| line.strip_prefix('!'))
            .map(str::to_string)
            .collect();
        if ran != action.tools {
            report.push(format!(
                "{shown}: is given the tools {:?} and runs {ran:?}",
                action.tools
            ));
        }
        for line in listed
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('!'))
        {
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
                    unread.remove(&relative);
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
        if !unread.is_empty() {
            report.push(format!(
                "{shown}: is given {unread:?}, which it does not read"
            ));
        }
    }
    if declaration.committed {
        for index in &declaration.indexes {
            let committed = format!("{}/{}", index.directory, index.file);
            let text = files_in
                .get(&index.directory)
                .map(|files| index_text(index, files).into_bytes());
            if !text.is_some_and(|text| is_the_committed_file(declaration, &committed, text)) {
                report.push(format!(
                    "the committed {committed} is not the index declared"
                ));
            }
        }
    }
    report
}

/// A row of a document no tree is generated from is given to no action, so nothing
/// holds it to what the generator reads.
#[test]
fn each_row_of_the_imports_is_of_a_document_a_tree_is_generated_from() {
    let root = repo_root();
    let generated: BTreeSet<String> = declarations()
        .iter()
        .flat_map(|declared| actions(&root, declared))
        .map(|action| action.document)
        .collect();
    let unused: Vec<String> = document_imports()
        .into_keys()
        .filter(|document| !generated.contains(document))
        .collect();
    assert!(
        unused.is_empty(),
        "{DOCUMENT_IMPORTS} says what documents import that no tree is generated from: {unused:?}"
    );
}

/// Whether a file moved below `directory` starts the lane `lane`, which then lists
/// that directory or one above it.
fn is_started_below(lane: &str, directory: &str) -> bool {
    Path::new(directory)
        .ancestors()
        .filter_map(Path::to_str)
        .filter(|above| !above.is_empty())
        .any(|above| lane.contains(&format!("- '{above}/**'\n")))
}

/// A tree declared in a file no package calls would be built by nothing, and one
/// whose documents or committed files the gate's lane does not watch could be moved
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
        let read: BTreeSet<String> = actions(&root, declared)
            .into_iter()
            .flat_map(|action| std::iter::once(action.document).chain(action.inputs))
            .collect();
        // The root package's `glob` reaches no file of a package below it.
        for file in &read {
            let package = package_of(&root, file);
            if !package.is_empty() {
                report.push(format!(
                    "{path} reads {file}, which is a file of the package {package}"
                ));
            }
        }
        let unwatched: Vec<String> = read
            .into_iter()
            .chain(given_files(&root, declared))
            .filter(|file| {
                let (directory, _) = file.rsplit_once('/').unwrap_or(("", file));
                let extension = file.rsplit_once('.').map_or("", |(_, extension)| extension);
                !lane.contains(&format!("- '{file}'\n"))
                    && !lane.contains(&format!("- '{directory}/*.{extension}'\n"))
                    && !is_started_below(&lane, directory)
            })
            .collect();
        if !unwatched.is_empty() {
            report.push(format!(
                "{LANE} is not started by {unwatched:?}, which {path} reads"
            ));
        }
        if !declaration.committed {
            continue;
        }
        let manifest = tree(&root, &declaration.tree).expect("the declaration names a tree");
        for committed in &manifest.tree.roots {
            if !is_started_below(&lane, committed) {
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

    // The edition the module's Rust toolchain names is what `sce_rustfmt` formats by.
    let toolchain_call = &module[module
        .find("rust.toolchain(")
        .expect("MODULE.bazel names a Rust toolchain")..];
    let edition = regex::Regex::new(r#"^rust\.toolchain\(\s*edition = "([^"]+)","#)
        .expect("a pattern")
        .captures(toolchain_call)
        .expect("the Rust toolchain of MODULE.bazel names its edition first")[1]
        .to_string();
    assert_eq!(
        edition,
        workspace_edition(),
        "the edition of MODULE.bazel's Rust toolchain is not the Cargo workspace's"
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

/// The clang-format an action is given is of the major the generator formats with, and
/// the release the repository installs elsewhere: the program of one wheel of PyPI's,
/// whose digest tools/interface-standard pins for the machine its image runs on. The
/// variable the action names it by is the one the generator looks the tool up by.
#[test]
fn the_module_pins_the_clang_format_the_repository_pins() {
    const REQUIREMENTS: &str = "tools/interface-standard/python-requirements.txt";
    let requirements = read(REQUIREMENTS);
    let pinned =
        regex::Regex::new(r"(?m)^clang-format==(\S+) \\\n\s*--hash=sha256:([0-9a-f]{64})$")
            .expect("a pattern")
            .captures(&requirements)
            .unwrap_or_else(|| panic!("{REQUIREMENTS} pins no clang-format"));
    let release = pinned[1].to_string();
    assert_eq!(
        release.split('.').next(),
        Some(CLANG_FORMAT_MAJOR.to_string().as_str()),
        "{REQUIREMENTS} pins a clang-format of another major than the generator formats with"
    );

    let module = read("MODULE.bazel");
    let archive = regex::Regex::new(
        r#"name = "clang_format_(\w+)",\n\s*build_file_content = CLANG_FORMAT_PROGRAM,\n\s*sha256 = "([0-9a-f]{64})",\n\s*type = "zip",\n\s*url = "([^"]+)""#,
    )
    .expect("a pattern");
    let archives: BTreeMap<String, (String, String)> = archive
        .captures_iter(&module)
        .map(|found| {
            (
                found[1].to_string(),
                (found[2].to_string(), found[3].to_string()),
            )
        })
        .collect();
    assert_eq!(
        archives.keys().collect::<Vec<_>>(),
        ["aarch64", "x86_64"],
        "MODULE.bazel fetches a clang-format for each host a build machine is"
    );
    for (machine, (_, url)) in &archives {
        let wheel = url.rsplit('/').next().unwrap_or(url);
        assert!(
            wheel.starts_with(&format!("clang_format-{release}-"))
                && wheel.ends_with(&format!("_{machine}.whl")),
            "MODULE.bazel fetches {wheel} as the clang-format {release} of {machine}"
        );
    }
    assert_eq!(
        archives["x86_64"].0, pinned[2],
        "MODULE.bazel's digest of the wheel for x86_64 is not the one {REQUIREMENTS} pins"
    );

    let rule = read("tools/bazel/sce_tree.bzl");
    let named = format!(
        "\"{CLANG_FORMAT}\": struct(program = \"//tools/bazel:clang_format\", variable = \"{}\"),",
        override_var_for(CLANG_FORMAT)
    );
    assert!(
        rule.contains(&named),
        "tools/bazel/sce_tree.bzl does not give a generation the tool as {named}"
    );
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

/// The script of the commands digests the sources that generate: it is given the
/// witness of each package that holds one, and the kind examples by the filegroup
/// that holds them alone, so a change of a judge runs it again nowhere.
#[test]
fn the_script_of_the_commands_is_given_what_generates_and_no_judge() {
    let root = repo_root();
    let mut report = Vec::new();
    let needed: BTreeSet<String> = witness_paths(&root, Scope::Generation)
        .expect("the witness set of this checkout is readable")
        .iter()
        .map(|path| {
            let member = path
                .strip_prefix(&root)
                .expect("a witness member is under the checkout")
                .to_str()
                .expect("a path of text");
            if member.starts_with("sce-build/kind-examples/") {
                "//sce-build:kind_examples".to_string()
            } else {
                witness_label(&root, member, &mut report)
            }
        })
        .collect();
    assert!(report.is_empty(), "{}", report.join("\n"));
    assert_eq!(given_to_the_build_script(COMMANDS_BUILD), needed);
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
