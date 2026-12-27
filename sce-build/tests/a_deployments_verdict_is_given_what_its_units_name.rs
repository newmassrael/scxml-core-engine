// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The fixture deployment whose Bazel build holds the verdict of its seams
// (tests/seam_deployment, docs/adr/0238, order step 4), held to the judge without
// running Bazel. Its actions are given the files its seams.bzl names, over a tree that
// holds what the build writes too, as the build makes it. What is judged here:
//
// - an action is given each file its unit names and no other
//   (`each_action_is_given_the_files_its_unit_names`): one it lacks stops the build,
//   and one too many costs a proof that was not needed;
// - the run of the declaration holds over its own files, and refuses a premise the
//   manifest does not name (`the_declaration_holds_over_its_own_files`);
// - the entry a proof reads is moved by an edit of that entry alone
//   (`an_edit_of_one_entry_moves_the_text_of_no_other`);
// - the module takes the fixture as a development dependency, at the releases it names
//   itself (`the_module_takes_the_fixture_at_its_own_releases`).
//
// That a body which breaks its contract stops the build, and that a build repeated
// proves nothing, is the gate `formal-seams`'s to judge.
#![cfg(target_os = "linux")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use serde_json::Value;

/// The fixture, and the file of it that declares what its actions read.
const FIXTURE: &str = "tests/seam_deployment";
const DECLARATION: &str = "tests/seam_deployment/seams.bzl";

/// What opens and closes the JSON text the declaration decodes.
const JSON_OPENS: &str = "SEAMS = json.decode(r\"\"\"";
const JSON_CLOSES: &str = "\"\"\")";

/// The target of the headers of the C runtime, and the directory it is of, as the root
/// package declares them.
const C_HEADERS: &str = "@sce//:c_seam_headers";
const C_HEADERS_DECLARED: &str =
    "    name = \"c_seam_headers\",\n    srcs = glob([\"backends/c/runtime/include/**\"]),\n";
const C_HEADERS_DIRECTORY: &str = "backends/c/runtime/include";

/// What the actions of the verdict read.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Declared {
    manifest: String,
    declaration: BTreeSet<String>,
    bodies: BTreeMap<String, Body>,
}

/// What the action that proves a body reads: its unit, the files of the deployment, and
/// the targets of this repository's module.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    unit: String,
    files: BTreeSet<String>,
    of_sce: Vec<String>,
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn read(relative: &str) -> String {
    let path = repo_root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn declared() -> Declared {
    let text = read(DECLARATION);
    let start = text
        .find(JSON_OPENS)
        .unwrap_or_else(|| panic!("{DECLARATION} decodes no JSON text"))
        + JSON_OPENS.len();
    let end = start
        + text[start..]
            .find(JSON_CLOSES)
            .unwrap_or_else(|| panic!("{DECLARATION} does not close its JSON text"));
    serde_json::from_str(&text[start..end])
        .unwrap_or_else(|e| panic!("{DECLARATION} says nothing of what the actions read: {e}"))
}

/// Every file under `dir`, by its path from `root`.
fn files_under(root: &Path, dir: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut waiting = vec![root.join(dir)];
    while let Some(dir) = waiting.pop() {
        for entry in std::fs::read_dir(&dir).expect("a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                waiting.push(path);
            } else {
                let named = path.strip_prefix(root).expect("under the root");
                found.insert(named.to_str().expect("a text").to_string());
            }
        }
    }
    found
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.parent().expect("a directory")).expect("made");
    std::fs::copy(from, to).unwrap_or_else(|e| panic!("copy {}: {e}", from.display()));
}

/// Runs the generator with `arguments`, and answers its status and what it wrote.
fn sce_codegen(arguments: &[&str]) -> (Option<i32>, String, String) {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--error-format=json")
        .args(arguments)
        .output()
        .expect("sce-codegen runs");
    (
        ran.status.code(),
        String::from_utf8(ran.stdout).expect("text"),
        String::from_utf8(ran.stderr).expect("text"),
    )
}

/// The one diagnostic record `stderr` holds.
fn record(stderr: &str) -> Value {
    stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| value.get("code").is_some())
        .unwrap_or_else(|| panic!("no diagnostic record: {stderr}"))
}

/// The root a judgement of the whole manifest is given: the fixture, the headers of this
/// repository at their path in it, and the two interfaces its build generates.
fn a_root(dir: &Path) {
    let root = repo_root();
    let fixture = root.join(FIXTURE);
    for file in files_under(&fixture, "") {
        copy(&fixture.join(&file), &dir.join(&file));
    }
    for file in files_under(&root, C_HEADERS_DIRECTORY) {
        copy(&root.join(&file), &dir.join(&file));
    }
    for (document, language, place) in [
        ("documents/till.scxml", "rust", "till/src/generated"),
        ("documents/counter.scxml", "c", "counter/generated"),
    ] {
        let place = dir.join(place);
        std::fs::create_dir_all(&place).expect("made");
        let (status, _, stderr) = sce_codegen(&[
            "generate",
            dir.join(document).to_str().expect("a text"),
            "--language",
            language,
            "--output-dir",
            place.to_str().expect("a text"),
        ]);
        assert_eq!(status, Some(0), "{document}: {stderr}");
    }
}

/// Runs `formal seams` over the manifest at `manifest` and the tree at `root`.
fn seams(manifest: &Path, root: &Path, more: &[&str]) -> (Option<i32>, String, String) {
    let mut arguments = vec![
        "formal",
        "seams",
        "--manifest",
        manifest.to_str().expect("a text"),
        "--root",
        root.to_str().expect("a text"),
    ];
    arguments.extend(more);
    sce_codegen(&arguments)
}

/// Turns red if an action of the fixture is given a file its unit does not name or is
/// not given one it does, if a body of the manifest has no action, or if the headers of
/// this repository are no longer the directory the manifest includes.
#[test]
fn each_action_is_given_the_files_its_unit_names() {
    let declared = declared();
    assert!(
        read("BUILD.bazel").contains(C_HEADERS_DECLARED),
        "the root package declares {C_HEADERS} otherwise than as every file of {C_HEADERS_DIRECTORY}"
    );
    let dir = tempfile::tempdir().expect("a directory");
    let dir = dir.path();
    a_root(dir);
    let (status, stdout, stderr) = seams(&dir.join(&declared.manifest), dir, &["--list-units"]);
    assert_eq!(status, Some(0), "{stderr}");
    let units: BTreeMap<String, BTreeSet<String>> = stdout
        .lines()
        .map(|line| {
            let unit: Value = serde_json::from_str(line).expect("a unit");
            let files = unit["inputs"]
                .as_array()
                .unwrap_or_else(|| panic!("a unit names its files: {unit}"))
                .iter()
                .map(|file| file["path"].as_str().expect("a path").to_string())
                .collect();
            (unit["unit"].as_str().expect("a name").to_string(), files)
        })
        .collect();

    let mut given = BTreeMap::new();
    // The manifest is an attribute of its own of the rule.
    let mut declaration = declared.declaration.clone();
    declaration.insert(declared.manifest.clone());
    given.insert(format!("{}/declaration", declared.manifest), declaration);
    for body in declared.bodies.values() {
        let mut files = body.files.clone();
        for target in &body.of_sce {
            assert_eq!(target, C_HEADERS, "a target this test does not read");
            files.extend(files_under(&repo_root(), C_HEADERS_DIRECTORY));
        }
        given.insert(body.unit.clone(), files);
    }
    assert_eq!(given, units);
}

/// The run of the declaration as the rule makes it, over the files it is given alone.
/// Turns red if the fixture's manifest does not hold, if the run needs a file the action
/// lacks, or if a premise the manifest's `assumed` no longer names is let through or not
/// named.
#[test]
fn the_declaration_holds_over_its_own_files() {
    let declared = declared();
    let whole = tempfile::tempdir().expect("a directory");
    a_root(whole.path());
    let own = tempfile::tempdir().expect("a directory");
    for file in &declared.declaration {
        copy(&whole.path().join(file), &own.path().join(file));
    }
    let mut arguments = vec!["--refuse-premises"];
    for body in declared.bodies.values() {
        arguments.extend(["--apart", body.unit.as_str()]);
    }
    let manifest = repo_root().join(FIXTURE).join(&declared.manifest);
    let (status, stdout, stderr) = seams(&manifest, own.path(), &arguments);
    assert_eq!(status, Some(0), "{stdout}{stderr}");

    let mut value: Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest).expect("read")).expect("JSON");
    let taken = value.as_object_mut().expect("an object").remove("assumed");
    assert!(taken.is_some(), "the fixture takes a premise on trust");
    let unnamed = whole.path().join("unnamed.json");
    std::fs::write(&unnamed, value.to_string()).expect("written");
    let (status, stdout, stderr) = seams(&unnamed, own.path(), &arguments);
    assert_eq!(status, Some(1), "{stdout}{stderr}");
    let record = record(&stderr);
    assert_eq!(record["code"], "formal/premise-unjudged", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|message| message.contains("counter/counter.c")),
        "{record}"
    );
}

/// Turns red if the text the proof of a body reads moves with the entry of another body,
/// which would prove it again, or does not move with its own.
#[test]
fn an_edit_of_one_entry_moves_the_text_of_no_other() {
    let declared = declared();
    let dir = tempfile::tempdir().expect("a directory");
    let text = read(&format!("{FIXTURE}/{}", declared.manifest));
    let breaks = "the display is handed the count held before, not the one given";
    assert_eq!(text.matches(breaks).count(), 1, "one mutant is named so");
    let (written, edited) = (dir.path().join("a.json"), dir.path().join("b.json"));
    std::fs::write(&written, &text).expect("written");
    std::fs::write(&edited, text.replace(breaks, "the display lags")).expect("written");
    let alone = |manifest: &Path, body: &str| {
        let unit = &declared.bodies[body].unit;
        let (status, stdout, stderr) = seams(manifest, dir.path(), &["--alone", unit]);
        assert_eq!(status, Some(0), "{unit}: {stderr}");
        stdout
    };
    assert_eq!(alone(&written, "till"), alone(&edited, "till"));
    assert_ne!(alone(&written, "counter"), alone(&edited, "counter"));
}

/// Turns red if a module that takes this one would need the fixture, if the fixture is
/// not the one of this tree, or if it asks for another release of the rules it builds
/// its program with than this module does.
#[test]
fn the_module_takes_the_fixture_at_its_own_releases() {
    let module = read("MODULE.bazel");
    for expected in [
        "bazel_dep(name = \"sce_seam_deployment\", dev_dependency = True)\n",
        "    module_name = \"sce_seam_deployment\",\n    path = \"tests/seam_deployment\",\n",
    ] {
        assert!(
            module.contains(expected),
            "MODULE.bazel holds no {expected}"
        );
    }
    let rules = |text: &str| -> BTreeSet<String> {
        text.lines()
            .filter(|line| line.starts_with("bazel_dep(") && line.contains("version"))
            .map(str::to_string)
            .collect()
    };
    let of_the_fixture = rules(&read(&format!("{FIXTURE}/MODULE.bazel")));
    assert!(!of_the_fixture.is_empty(), "the fixture builds a program");
    let missing: Vec<_> = of_the_fixture
        .difference(&rules(&module))
        .cloned()
        .collect();
    assert_eq!(
        missing,
        Vec::<String>::new(),
        "not the releases of MODULE.bazel"
    );
}
