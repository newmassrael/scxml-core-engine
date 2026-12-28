// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The Rust lane of the Bazel module (tools/bazel/generated_library.bzl, docs/adr/0238,
// order step 5), held to the generator without running Bazel, over the consumer the
// smoke builds with it (tests/bazel_consumer/rust). What the rules rest on is judged here:
//
// - a library's document, generated as the rule generates it and given the documents of
//   the libraries it imports alone, writes the one file the rule names, and that file
//   names no crate but the runtimes the rule gives it and no unit but those its imports
//   compile (`each_library_is_one_unit_that_names_what_the_rule_gives_it`);
// - a statechart whose seam has no library is not generated, though the seam's document
//   stands beside its own (`a_statechart_whose_seam_is_not_declared_is_refused`), and the
//   smoke has Bazel refuse that and a target written by hand over each library no such
//   target may name (`the_smoke_has_refused_what_no_target_may_name`, order step 6);
// - the number of a bound moves the machine that imports the seam too, which is why the
//   rule hands it on (`a_limit_of_a_seam_moves_the_machine_that_imports_it`);
// - the body's crate names every unit of its interfaces where the rule writes them, and
//   the smoke gives the package every file it names
//   (`the_consumers_package_holds_what_its_build_file_names`).
//
// That the crates compile together, and that the program runs, is the gate
// `bazel-trees`'s to judge.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use regex::Regex;

/// The rules, the consumer's package and the smoke that writes the consumer.
const RULES: &str = "tools/bazel/generated_library.bzl";
const PACKAGE: &str = "tests/bazel_consumer/rust";
const SMOKE: &str = "scripts/smoke_bazel_consumer.sh";

/// The targets the smoke adds to the package once its program has run, each of which
/// Bazel has to refuse.
const REFUSED: &str = "tests/bazel_consumer/rust/refused.BUILD";

/// What the generator says of a seam it is given no document of.
const UNDECLARED: &str = "<sce:import src=\"dispenser.scxml\">: file not found";

/// The files the smoke gives the package from the crate that runs the same machine, by
/// the place each has in the package.
const TAKEN: [(&str, &str); 3] = [
    (
        "documents/dispenser.scxml",
        "tests/seam_consumer/documents/dispenser.scxml",
    ),
    (
        "documents/kiosk.scxml",
        "tests/seam_consumer/documents/kiosk.scxml",
    ),
    (
        "cups/src/cup_dispenser.rs",
        "tests/seam_consumer/src/cup_dispenser.rs",
    ),
];

/// One `sce_generated_library` of the package.
#[derive(Debug, Clone)]
struct Library {
    document: String,
    /// The name of the unit's module, and so of its file, as the rule derives it.
    unit: String,
    imports: Vec<String>,
    limits: BTreeMap<String, String>,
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

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("a pattern")
}

/// The texts between quotes of `list`.
fn quoted(list: &str) -> Vec<String> {
    pattern("\"([^\"]*)\"")
        .captures_iter(list)
        .map(|found| found[1].to_string())
        .collect()
}

/// What stands between `opens` and `closes` in `text`, where `opens` stands in it.
fn between<'a>(text: &'a str, opens: &str, closes: &str) -> Option<&'a str> {
    let (_, after) = text.split_once(opens)?;
    let (inside, _) = after
        .split_once(closes)
        .unwrap_or_else(|| panic!("{opens} is not closed by {closes}"));
    Some(inside)
}

/// Each call of `rule` in the package's BUILD file, by the name of its target.
fn targets(rule: &str) -> BTreeMap<String, String> {
    calls(&format!("{PACKAGE}/BUILD.bazel"), rule)
}

/// Each call of `rule` in `file`, by the name of its target.
fn calls(file: &str, rule: &str) -> BTreeMap<String, String> {
    let build = read(file);
    let found: BTreeMap<String, String> = build
        .split(&format!("\n{rule}(\n"))
        .skip(1)
        .map(|after| {
            let (call, _) = after.split_once("\n)\n").expect("the call is closed");
            let name = between(call, "    name = \"", "\"").expect("a target has a name");
            (name.to_string(), format!("{call}\n"))
        })
        .collect();
    assert!(!found.is_empty(), "{file} declares no {rule}");
    found
}

/// The libraries `list` of `call` names, each of this package.
fn named(call: &str, list: &str) -> Vec<String> {
    between(call, &format!("    {list} = ["), "]")
        .map(quoted)
        .unwrap_or_default()
        .iter()
        .map(|label| {
            label
                .strip_prefix(':')
                .unwrap_or_else(|| panic!("{label} is no library of this package"))
                .to_string()
        })
        .collect()
}

/// The libraries of the package, by name, each with the unit the rule gives it.
fn libraries() -> BTreeMap<String, Library> {
    let rules = read(RULES);
    let machine = between(&rules, "\n_MACHINE = \"", "\"").expect("what a machine's file ends in");
    targets("sce_generated_library")
        .into_iter()
        .map(|(name, call)| {
            let statechart = between(&call, "    statechart = \"", "\"");
            let document = statechart
                .or_else(|| between(&call, "    document = \"", "\""))
                .unwrap_or_else(|| panic!("{name} is generated from no document"));
            let stem = document
                .rsplit('/')
                .next()
                .and_then(|file| file.strip_suffix(".scxml"))
                .unwrap_or_else(|| panic!("{document} is no document"));
            let suffix = if statechart.is_some() { machine } else { "" };
            let numbers = between(&call, "    limits = {", "}")
                .map(quoted)
                .unwrap_or_default();
            let library = Library {
                document: document.to_string(),
                unit: format!("{stem}{suffix}"),
                imports: named(&call, "imports"),
                limits: numbers
                    .chunks(2)
                    .map(|entry| (entry[0].clone(), entry[1].clone()))
                    .collect(),
            };
            (name, library)
        })
        .collect()
}

/// `name` and every library it imports, at any distance.
fn closure(libraries: &BTreeMap<String, Library>, name: &str) -> BTreeSet<String> {
    let mut held = BTreeSet::new();
    let mut waiting = vec![name.to_string()];
    while let Some(name) = waiting.pop() {
        let library = libraries
            .get(&name)
            .unwrap_or_else(|| panic!("the package holds no library {name}"));
        if held.insert(name) {
            waiting.extend(library.imports.iter().cloned());
        }
    }
    held
}

/// Generates the document of `library` as the rule does, over `documents` alone and with
/// `limits`. Answers what the run said where it failed, and otherwise what it wrote.
fn generated(
    library: &Library,
    documents: &BTreeSet<String>,
    limits: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let package = tempfile::tempdir().expect("a directory");
    for document in documents {
        let (_, source) = TAKEN
            .iter()
            .find(|(place, _)| place == document)
            .unwrap_or_else(|| panic!("the smoke gives the package no {document}"));
        let place = package.path().join(document);
        std::fs::create_dir_all(place.parent().expect("a directory")).expect("made");
        std::fs::copy(repo_root().join(source), &place).expect("copied");
    }
    run(&package.path().join(&library.document), limits)
}

/// Runs the generator on the document at `document` with the rule's arguments and
/// `limits`. Answers what the run said where it failed, and otherwise what it wrote.
fn run(
    document: &Path,
    limits: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let out = tempfile::tempdir().expect("a directory");
    let rules = read(RULES);
    let arguments = quoted(between(&rules, "\n_ARGUMENTS = [", "]").expect("the arguments"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    for argument in &arguments {
        match argument.as_str() {
            "{src}" => command.arg(document),
            "{out}" => command.arg(out.path()),
            other => command.arg(other),
        };
    }
    for (bound, number) in limits {
        command.args(["--limit", &format!("{bound}={number}")]);
    }
    let ran = command.output().expect("sce-codegen runs");
    if !ran.status.success() {
        return Err(String::from_utf8_lossy(&ran.stderr).into_owned());
    }
    Ok(std::fs::read_dir(out.path())
        .expect("a directory")
        .map(|entry| {
            let path = entry.expect("an entry").path();
            let name = path.file_name().expect("a name").to_string_lossy();
            let text = std::fs::read_to_string(&path).expect("read");
            (name.into_owned(), text)
        })
        .collect())
}

/// The documents and the limits the rule gives the generation of the library `name`.
fn given(
    libraries: &BTreeMap<String, Library>,
    name: &str,
) -> (BTreeSet<String>, BTreeMap<String, String>) {
    let held = closure(libraries, name);
    let documents = held.iter().map(|one| libraries[one].document.clone());
    let limits = held.iter().flat_map(|one| libraries[one].limits.clone());
    (documents.collect(), limits.collect())
}

/// The names `text` writes after `before`, outside its comments.
fn names_after(text: &str, before: &str) -> BTreeSet<String> {
    let name = pattern(&format!("(?:^|[^A-Za-z0-9_>]){before}([a-z_][a-z0-9_]*)"));
    text.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| {
            name.captures_iter(line)
                .map(|found| found[1].to_string())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The crates of the toolchain, which the compiler gives every crate and no rule does.
const TOOLCHAIN: [&str; 3] = ["alloc", "core", "std"];

/// The crates `text` names and a build has to give it: each path that starts at a crate
/// (`::name`), and each that starts with the name alone. A module of the unit starts one so
/// too, so there a crate is what `locked`, the crates of the workspace's lock file, holds.
fn crates_given(text: &str, locked: &BTreeSet<String>) -> BTreeSet<String> {
    let mut crates = names_after(text, "::");
    crates.retain(|name| !TOOLCHAIN.contains(&name.as_str()));
    let leading = pattern("(?:^|[^A-Za-z0-9_:.])([a-z_][a-z0-9_]*)::");
    for line in text.lines() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        crates.extend(
            leading
                .captures_iter(line)
                .map(|found| found[1].to_string())
                .filter(|name| locked.contains(name)),
        );
    }
    crates
}

/// Turns red if the generator writes a unit under another name than the rule declares, if
/// a unit names a crate the rule does not give it or a unit no import of it compiles, or if
/// it needs a document none of its imports is generated from.
#[test]
fn each_library_is_one_unit_that_names_what_the_rule_gives_it() {
    let rules = read(RULES);
    let labels = quoted(between(&rules, "\n_RUNTIMES = [", "]").expect("the runtimes"));
    let runtimes: BTreeSet<String> = labels
        .iter()
        .map(|label| {
            let (package, name) = label
                .strip_prefix("//")
                .and_then(|rest| rest.split_once(':'))
                .unwrap_or_else(|| panic!("{label} is no label of this module"));
            assert!(
                read(&format!("{package}/BUILD.bazel"))
                    .contains(&format!("rust_library(\n    name = \"{name}\",\n")),
                "{package} declares no library {name}"
            );
            name.to_string()
        })
        .collect();

    let locked: BTreeSet<String> = pattern("(?m)^name = \"([^\"]+)\"$")
        .captures_iter(&read("Cargo.lock"))
        .map(|found| found[1].replace('-', "_"))
        .collect();
    assert!(
        runtimes.is_subset(&locked),
        "{runtimes:?} are crates of the workspace"
    );

    let libraries = libraries();
    let mut runtimes_named = BTreeSet::new();
    let mut units_named = BTreeSet::new();
    for (name, library) in &libraries {
        let (documents, limits) = given(&libraries, name);
        let written = generated(library, &documents, &limits)
            .unwrap_or_else(|said| panic!("{name} is not generated: {said}"));
        let file = format!("{}.rs", library.unit);
        let text = written
            .get(&file)
            .unwrap_or_else(|| panic!("{name}: no {file} in {:?}", written.keys()));

        let crates = crates_given(text, &locked);
        let unknown: Vec<_> = crates.difference(&runtimes).collect();
        assert!(unknown.is_empty(), "{file} names the crates {unknown:?}");
        runtimes_named.extend(crates);

        let mut units: BTreeSet<String> = closure(&libraries, name)
            .iter()
            .map(|one| libraries[one].unit.clone())
            .collect();
        units.remove(&library.unit);
        let siblings = names_after(text, "super::");
        let unknown: Vec<_> = siblings.difference(&units).collect();
        assert!(unknown.is_empty(), "{file} names the units {unknown:?}");
        units_named.extend(siblings);
        let own = names_after(text, "crate::");
        assert!(own.is_empty(), "{file} names {own:?} of its own crate");
    }
    // Neither reading passes by finding nothing.
    assert_eq!(runtimes_named, runtimes, "a runtime no unit names");
    assert!(
        units_named.contains("dispenser"),
        "the machine names no seam"
    );
}

/// Turns red if a statechart is generated though the rule gave it no document of the seam
/// it calls, which would leave an undeclared seam for the compiler to find, or for nobody.
/// An action's documents are links to the files of the package, where the seam's stands
/// beside the statechart's, so it turns red as well if an import is read beside the file
/// a link names.
#[test]
fn a_statechart_whose_seam_is_not_declared_is_refused() {
    let library = libraries()["kiosk"].clone();
    let alone = BTreeSet::from([library.document.clone()]);
    let said = generated(&library, &alone, &BTreeMap::new())
        .expect_err("a statechart is generated without its seam");
    assert!(said.contains(UNDECLARED), "{said}");

    #[cfg(unix)]
    {
        let action = tempfile::tempdir().expect("a directory");
        let link = action.path().join("kiosk.scxml");
        let file = repo_root().join("tests/seam_consumer/documents/kiosk.scxml");
        assert!(file.with_file_name("dispenser.scxml").is_file());
        std::os::unix::fs::symlink(&file, &link).expect("linked");
        let said = run(&link, &BTreeMap::new())
            .expect_err("a statechart is generated with a seam its action is not given");
        assert!(said.contains(UNDECLARED), "{said}");
    }
}

/// Turns red if a machine or a body of the program has no target written by hand over it
/// among those the smoke adds, a machine's unit included, if the statechart added without
/// its seam declares one, or if the smoke does not have each refused for its own reason.
#[test]
fn the_smoke_has_refused_what_no_target_may_name() {
    let rules = read(RULES);
    let generation =
        between(&rules, "\n_GENERATION = \"", "\"").expect("what a generation's name ends in");
    let mut hidden = BTreeSet::new();
    for program in targets("sce_program").values() {
        for machine in named(program, "machines") {
            hidden.insert(format!("{machine}{generation}"));
            hidden.insert(machine);
        }
        hidden.extend(named(program, "bodies"));
    }

    let smoke = read(SMOKE);
    let refused = |target: &str, said: &str| {
        let line = format!("    expect_refused consumer_module //kiosk:{target} {said}\n");
        assert!(smoke.contains(&line), "{SMOKE} has no {line}");
    };
    let mut over = BTreeSet::new();
    for (target, call) in calls(REFUSED, "filegroup") {
        for library in named(&call, "srcs") {
            refused(
                &target,
                &format!("\"//kiosk:{library}' is not visible from\""),
            );
            over.insert(library);
        }
    }
    assert_eq!(over, hidden, "{REFUSED}");

    for (target, call) in calls(REFUSED, "sce_generated_library") {
        assert!(
            call.contains("    statechart = \"documents/kiosk.scxml\",\n"),
            "{target} is another statechart than the one that calls the seam"
        );
        assert!(named(&call, "imports").is_empty(), "{target} declares one");
        refused(&target, &format!("'{UNDECLARED}'"));
    }
    let added = smoke
        .find("/tests/bazel_consumer/rust/refused.BUILD\" >> ")
        .expect("the smoke adds them");
    let ran = smoke
        .find("    run_probe consumer_module //kiosk:serve\n")
        .expect("the smoke runs the program");
    assert!(ran < added, "the program is built without them");
}

/// Turns red if the machine's text no longer moves with the number of the seam's bound: the
/// rule would then hand on a number that says nothing.
#[test]
fn a_limit_of_a_seam_moves_the_machine_that_imports_it() {
    let libraries = libraries();
    let library = &libraries["kiosk"];
    assert!(library.limits.is_empty(), "the number is written once");
    let (documents, limits) = given(&libraries, "kiosk");
    assert_eq!(
        limits,
        BTreeMap::from([("label_max".to_string(), "16".to_string())])
    );
    let as_given = generated(library, &documents, &limits).expect("generated");
    let as_written = generated(library, &documents, &BTreeMap::new()).expect("generated");
    // The comments say what each was generated from, which the number is part of.
    let code = |written: &BTreeMap<String, String>| -> Vec<String> {
        written[&format!("{}.rs", library.unit)]
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .map(str::to_string)
            .collect()
    };
    assert_ne!(code(&as_given), code(&as_written));
}

/// Turns red if the package names a source neither it nor the smoke holds, if the smoke
/// gives it a file it does not name, or if the body's crate leaves out a unit of its
/// interfaces or names one the rule does not write.
#[test]
fn the_consumers_package_holds_what_its_build_file_names() {
    let libraries = libraries();
    let mut sources: BTreeSet<String> = libraries
        .values()
        .map(|library| library.document.clone())
        .collect();
    let bodies = targets("sce_body_library");
    for call in bodies.values().chain(targets("sce_program").values()) {
        sources.extend(quoted(
            between(call, "    srcs = [", "]").expect("a crate has sources"),
        ));
    }
    let smoke = read(SMOKE);
    let taken: BTreeSet<String> = TAKEN.iter().map(|(place, _)| place.to_string()).collect();
    for (place, source) in TAKEN {
        assert!(
            smoke.contains(&format!("\"${{SCE_ROOT}}/{source}\"")),
            "{SMOKE} gives the package no {source} for {place}"
        );
    }
    let missing: Vec<_> = sources
        .iter()
        .filter(|source| !taken.contains(*source))
        .filter(|source| !repo_root().join(PACKAGE).join(source).is_file())
        .collect();
    assert!(missing.is_empty(), "{PACKAGE} holds no {missing:?}");
    let unnamed: Vec<_> = taken.difference(&sources).collect();
    assert!(unnamed.is_empty(), "{PACKAGE} names no {unnamed:?}");

    for (name, call) in &bodies {
        let directory = between(call, "    generated = \"", "\"").expect("a directory");
        let root = between(call, "    crate_root = \"", "\"").expect("a root");
        let (source, module) = directory.rsplit_once('/').expect("a module of the crate");
        assert!(
            root.strip_prefix(source)
                .is_some_and(|file| file == "/lib.rs"),
            "{name}: {directory} is no module of {root}"
        );
        let text = read(&format!("{PACKAGE}/{root}"));
        let declared = between(&text, &format!("\npub mod {module} {{\n"), "\n}\n")
            .unwrap_or_else(|| panic!("{root} declares no module {module}"));
        let declared: BTreeSet<String> = pattern("pub mod ([a-z0-9_]+);")
            .captures_iter(declared)
            .map(|found| found[1].to_string())
            .collect();
        let written: BTreeSet<String> = named(call, "interfaces")
            .iter()
            .flat_map(|interface| closure(&libraries, interface))
            .map(|library| libraries[&library].unit.clone())
            .collect();
        assert_eq!(declared, written, "{root}");
    }
}
