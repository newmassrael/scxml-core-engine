// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The files of `sce-build/tests` are the modules of a few programs (docs/adr/0245, the
// amendment of 2026-12-27 on the groups), and this holds what that arrangement rests on.
//
// While each file was a target of its own, cargo found it by its place in the directory, gave it a
// process of its own, and refused a name nobody had. A module has none of the three. A file no
// root names is compiled by nothing, so its tests stop running and no run is red. A file that
// changes the environment of its process changes it for every other file of its program. And a
// command that still names the file as a target ends on an error that does not say where the
// tests went. So:
//
//   - every file is in one target, and a root names its files and nothing else;
//   - a file that changes its process, or judges it as a whole, is a target alone. It is found by
//     what it calls and not by a list;
//   - two files of one program write in no directory both of them name;
//   - no command of the tree names a file that has no target of its own.

use sce_repository_tests as common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::repository;
use common::rust_source::{code_mask, code_only, continues_ident};
use common::test_groups::{self, TestFile};

/// The package whose files of tests are grouped.
const PACKAGE: &str = "sce-build";

/// What a file calls to change the process it runs in, or to judge the process as a whole: the
/// environment, the working directory and the panic hook are one of each to a process, an allocator
/// and a program started again from its own path are the whole program, and a duration a test reads
/// of the clock is that of its neighbours too.
const IS_ITS_PROCESS: &[&str] = &[
    "set_var(",
    "remove_var(",
    "set_current_dir(",
    "set_hook(",
    "take_hook(",
    "global_allocator",
    "current_exe(",
    "Instant::now(",
];

/// What makes a name of its own below the scratch directory it is handed.
const NAMES_ITS_OWN: &[&str] = &["tempdir_in(", "forge_runtime_jar("];

fn text(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The files of the package's tests that share a program with others.
fn grouped() -> Vec<&'static TestFile> {
    let files: Vec<&TestFile> = test_groups::files()
        .iter()
        .filter(|file| file.package == PACKAGE && file.is_grouped())
        .collect();
    assert!(
        files.len() > 500,
        "{} file(s) of {PACKAGE} are in a group, where hundreds are: the reading broke",
        files.len()
    );
    files
}

#[test]
fn the_reader_of_the_groups_passes_its_own_cases() {
    let out = Command::new("python3")
        .args(["-I", "scripts/lib/test_groups.py", "--self-test"])
        .current_dir(repository::root())
        .output()
        .expect("python3 runs scripts/lib/test_groups.py");
    assert!(
        out.status.success(),
        "scripts/lib/test_groups.py --self-test failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn each_test_file_stands_in_one_target_and_no_other() {
    let directory = format!("{PACKAGE}/tests");
    let written: BTreeSet<PathBuf> = repository::paths_git_holds(&[&format!("{directory}/*.rs")])
        .iter()
        .map(PathBuf::from)
        .filter(|path| path.parent() == Some(Path::new(&directory)))
        .map(|path| repository::root().join(path))
        .collect();
    let mut targets: BTreeMap<&Path, Vec<&str>> = BTreeMap::new();
    for file in test_groups::files() {
        if file.package == PACKAGE {
            targets.entry(&file.path).or_default().push(&file.target);
        }
    }
    let nowhere: Vec<&PathBuf> = written
        .iter()
        .filter(|path| !targets.contains_key(path.as_path()))
        .collect();
    assert!(
        nowhere.is_empty(),
        "no target runs the tests of {nowhere:#?}\n\
         Name each in the root of the group of its subject ({directory}/groups), or give it a \
         `[[test]]` of its own in {PACKAGE}/Cargo.toml ({directory}/README.md)."
    );
    let several: Vec<(&&Path, &Vec<&str>)> = targets
        .iter()
        .filter(|(_, targets)| targets.len() > 1)
        .collect();
    assert!(
        several.is_empty(),
        "more than one target runs the tests of a file: {several:#?}"
    );
    let gone: Vec<&&Path> = targets
        .keys()
        .filter(|path| !written.contains(**path))
        .collect();
    assert!(
        gone.is_empty(),
        "a target runs a file that is not directly under {directory}: {gone:#?}"
    );
}

/// What is wrong with the root of a group: anything beside its documentation, the module the files
/// share and the files, in order, or a file whose name another's ends in.
///
/// libtest finds a filter anywhere in a name, so the tests of `diagnostics` could not be asked for
/// alone beside a `mesh_diagnostics`.
fn faults_of_a_root(source: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    let mut lines = source
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with("//"));
    while let Some(line) = lines.next() {
        let path = line
            .strip_prefix("#[path = \"../")
            .and_then(|rest| rest.strip_suffix(".rs\"]"));
        let module = lines
            .next()
            .and_then(|next| next.strip_prefix("mod "))
            .and_then(|rest| rest.strip_suffix(';'));
        match (path, module) {
            (Some("common/mod"), Some("common")) if names.is_empty() => {}
            (Some(path), Some(module)) if path == module => names.push(module),
            _ => {
                faults.push(format!(
                    "`{line}` and the line after it name no file of the group"
                ));
                return faults;
            }
        }
    }
    if names.is_empty() {
        faults.push("it names no file".to_string());
    }
    for pair in names.windows(2) {
        if pair[0] >= pair[1] {
            faults.push(format!("{} stands after {}", pair[1], pair[0]));
        }
    }
    for name in &names {
        for other in &names {
            if name != other && other.ends_with(name) {
                faults.push(format!(
                    "the filter `{name}::` also takes the tests of {other}: put one of them in \
                     another group"
                ));
            }
        }
    }
    faults
}

#[test]
fn a_root_names_its_files_and_nothing_else() {
    let roots = repository::paths_git_holds(&[&format!("{PACKAGE}/tests/groups/*.rs")]);
    assert!(
        roots.len() > 10,
        "{} root(s): the reading broke",
        roots.len()
    );
    let groups: BTreeSet<&str> = grouped().iter().map(|file| file.target.as_str()).collect();
    let mut faults = Vec::new();
    for root in &roots {
        let path = repository::root().join(root);
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("");
        if !groups.contains(stem) {
            faults.push(format!("{root}: no target of its name compiles it"));
        }
        for fault in faults_of_a_root(&text(&path)) {
            faults.push(format!("{root}: {fault}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_root_that_holds_more_than_its_files_is_refused() {
    let common = "#[path = \"../common/mod.rs\"]\nmod common;\n";
    let module = |name: &str| format!("#[path = \"../{name}.rs\"]\nmod {name};\n");
    let root = |body: String| format!("//! A subject.\n\n{body}");
    assert_eq!(
        faults_of_a_root(&root(format!("{common}\n{}{}", module("a"), module("b")))),
        Vec::<String>::new()
    );
    assert_eq!(
        faults_of_a_root(&root(module("a"))),
        Vec::<String>::new(),
        "files that share nothing need no shared module"
    );
    for (body, said) in [
        (common.to_string(), "names no file"),
        (
            format!("{}{}", module("b"), module("a")),
            "a stands after b",
        ),
        (
            format!("{}{}", module("a"), module("a")),
            "a stands after a",
        ),
        (
            format!("{}{}", module("a_depth"), module("depth")),
            "also takes the tests of a_depth",
        ),
        (
            format!("{}#[test]\nfn holds() {{}}\n", module("a")),
            "name no file of the group",
        ),
        (
            "#[path = \"../a.rs\"]\nmod b;\n".to_string(),
            "name no file of the group",
        ),
    ] {
        let faults = faults_of_a_root(&root(body.clone()));
        assert!(
            faults.iter().any(|fault| fault.contains(said)),
            "{body}\nwas to be refused with `{said}`: {faults:?}"
        );
    }
}

/// The calls of [`IS_ITS_PROCESS`] in a source, its prose and its literals left out.
fn process_calls(source: &str) -> Vec<&'static str> {
    let code = code_mask(source);
    IS_ITS_PROCESS
        .iter()
        .filter(|call| {
            code.match_indices(**call)
                .any(|(at, _)| !code[..at].chars().next_back().is_some_and(continues_ident))
        })
        .copied()
        .collect()
}

#[test]
fn a_file_that_changes_its_process_shares_it_with_no_other() {
    let mut faults = Vec::new();
    for file in grouped() {
        let calls = process_calls(&text(&file.path));
        if !calls.is_empty() {
            faults.push(format!(
                "{} calls {calls:?}, and the other files of {} run in its process: give it a \
                 `[[test]]` of its own in {PACKAGE}/Cargo.toml",
                file.name, file.target
            ));
        }
    }
    // What every group compiles, so what it called would be in every program.
    for shared in repository::paths_git_holds(&[
        &format!("{PACKAGE}/tests/common/*.rs"),
        "sce-repository-tests/src/*.rs",
    ]) {
        let calls = process_calls(&text(&repository::root().join(&shared)));
        if !calls.is_empty() {
            faults.push(format!(
                "{shared} calls {calls:?}, and every group compiles it: hand the child it starts \
                 its environment instead"
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_call_in_prose_or_in_a_literal_changes_no_process() {
    assert_eq!(
        process_calls("fn f() { std::env::set_var(\"A\", \"b\"); }"),
        ["set_var("]
    );
    assert_eq!(
        process_calls("#[global_allocator]\nstatic A: Counting = Counting;"),
        ["global_allocator"]
    );
    assert!(
        process_calls("// std::env::set_var(\nfn f() { let s = \"set_var(\"; reset_var(s); }")
            .is_empty()
    );
}

/// The directories a source names below the scratch directory of the machine or of cargo: of each,
/// what its name begins with before the first value written into it. `None` is one named by
/// nothing, so any other file of the program may have it too.
fn scratch_names(source: &str) -> Vec<Option<String>> {
    let code = code_only(source);
    let mut found = Vec::new();
    for word in ["temp_dir()", "env!(\"CARGO_TARGET_TMPDIR\")"] {
        for (at, _) in code.match_indices(word) {
            let start = code[..at].rfind([';', '{', '}']).map_or(0, |at| at + 1);
            let rest = &code[at + word.len()..];
            let rest = &rest[..rest.find(';').unwrap_or(rest.len())];
            if NAMES_ITS_OWN
                .iter()
                .any(|call| code[start..at].contains(call))
            {
                continue;
            }
            let name = rest
                .split('"')
                .nth(1)
                .map(|name| name.split('{').next().unwrap_or(name).to_string())
                .filter(|name| !name.is_empty());
            found.push(name);
        }
    }
    found
}

#[test]
fn two_files_of_one_program_name_no_scratch_directory_alike() {
    let mut faults = Vec::new();
    let mut named: BTreeMap<(&str, String), BTreeSet<&str>> = BTreeMap::new();
    for file in grouped() {
        for name in scratch_names(&text(&file.path)) {
            match name {
                Some(name) => {
                    named
                        .entry((&file.target, name))
                        .or_default()
                        .insert(&file.name);
                }
                None => faults.push(format!(
                    "{} writes in a scratch directory it does not name",
                    file.name
                )),
            }
        }
    }
    assert!(
        named.len() > 50,
        "{} scratch directories: the reading broke",
        named.len()
    );
    for ((target, name), files) in &named {
        if files.len() > 1 {
            faults.push(format!(
                "`{name}` begins the scratch directory of {files:?}, which run in one process \
                 ({target})"
            ));
        }
    }
    assert!(
        faults.is_empty(),
        "{}\n`common::scratch::directory` gives each caller a directory of its own.",
        faults.join("\n")
    );
}

#[test]
fn a_scratch_directory_is_known_by_what_its_name_begins_with() {
    let of = |source: &str| scratch_names(source);
    assert_eq!(
        of("fn f() { let d = std::env::temp_dir().join(format!(\"sce-a-{}\", id())); }"),
        [Some("sce-a-".to_string())]
    );
    assert_eq!(
        of("fn f() { let d = Path::new(env!(\"CARGO_TARGET_TMPDIR\")).join(\"whole\"); }"),
        [Some("whole".to_string())]
    );
    assert_eq!(of("fn f() { let d = std::env::temp_dir(); }"), [None]);
    assert_eq!(
        of("fn f() { std::env::temp_dir().join(format!(\"{label}\")); }"),
        [None]
    );
    assert!(
        of("fn f() { let d = tempfile::tempdir_in(env!(\"CARGO_TARGET_TMPDIR\")); }").is_empty()
    );
}

/// Every `--test <name>` of a text that cargo is given and that names a file of a group, as the
/// line it stands in and the name.
///
/// The word may stand in a message or in the arguments of a started program, so what lies between
/// the option and the name is anything that is no letter, and the program is the nearest word
/// before it. `scripts/mutate` takes the file's name itself.
fn commands_that_name_a_file(source: &str, grouped: &BTreeSet<&str>) -> Vec<(usize, String)> {
    const OPTION: &str = "--test";
    let mut found = Vec::new();
    for (at, _) in source.match_indices(OPTION) {
        let after = &source[at + OPTION.len()..];
        let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
        if after.starts_with(is_part) {
            continue;
        }
        let name: String = after
            .trim_start_matches(|c| !is_part(c))
            .chars()
            .take_while(|c| is_part(*c))
            .collect();
        if !grouped.contains(name.as_str()) {
            continue;
        }
        let near = source[..at]
            .char_indices()
            .rev()
            .take(300)
            .last()
            .map_or(0, |(start, _)| start);
        let before = &source[near..at];
        if before.rfind("cargo") > before.rfind("mutate") {
            found.push((source[..at].matches('\n').count() + 1, name));
        }
    }
    found
}

#[test]
fn no_command_names_a_file_that_is_no_target() {
    let targets: BTreeSet<&str> = test_groups::files()
        .iter()
        .map(|file| file.target.as_str())
        .collect();
    let names: BTreeSet<&str> = grouped()
        .iter()
        .map(|file| file.name.as_str())
        .filter(|name| !targets.contains(name))
        .collect();
    // A record says what was run at its date, and a case is run by the runner that knows the files.
    let judged = |path: &str| {
        !path.starts_with("docs/")
            && !path.starts_with("sce-build/tests/mutations/")
            && path != "sce-repository-tests/tests/each_test_file_stands_in_one_target.rs"
    };
    let mut faults = Vec::new();
    let mut read = 0;
    for path in repository::paths_git_tracks(&[]) {
        if !judged(&path) {
            continue;
        }
        // A link, a file the working tree has deleted and a file that is no text say no command.
        let Ok(source) = fs::read_to_string(repository::root().join(&path)) else {
            continue;
        };
        read += 1;
        for (line, name) in commands_that_name_a_file(&source, &names) {
            faults.push(format!(
                "{path}:{line} names `--test {name}`, which is a file and no target: \
                 `python3 scripts/lib/test_groups.py command {name}` prints the command \
                 (sce-build/tests/README.md)"
            ));
        }
    }
    assert!(read > 1000, "{read} file(s) were read: the sweep broke");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_command_is_read_in_a_script_a_message_and_a_started_program() {
    let grouped = BTreeSet::from(["depth"]);
    for refused in [
        "cargo test -p sce-build --test depth",
        "cargo test -p sce-build --features cli --test=depth -- full",
        "cargo test -p sce-build \\\n    --test other \\\n    --test depth",
        "/// `cargo test -p sce-build --test\n/// depth` prints it.",
        "Command::new(\"cargo\").args([\"test\", \"--test\", \"depth\"])",
        "# scripts/mutate runs these; by hand:\n# cargo test --test depth",
    ] {
        assert_eq!(
            commands_that_name_a_file(refused, &grouped).len(),
            1,
            "{refused}"
        );
    }
    for taken in [
        "cargo test -p sce-build --test queues -- depth::",
        "cargo test -p sce-build --test depth_of_queues",
        "cargo test -p sce-build --tests depth",
        "scripts/mutate -p sce-build --test depth full",
        "a casefile's selector is `--test depth`",
    ] {
        assert!(
            commands_that_name_a_file(taken, &grouped).is_empty(),
            "{taken}"
        );
    }
}
