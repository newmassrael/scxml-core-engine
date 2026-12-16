// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Every file the generator writes for a C++ statechart and the units it imports
// holds the rule set of docs/adr/0236 (D1) where the printer writes it (D5): the
// rules a reader can see in the text of a file are held here, on the files of a
// corpus of machines that import every kind of unit, so a lane that does not run
// the rule-set gate still holds them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

/// The `sce-static` fixtures the corpus is generated from, each with its
/// imports: records, enums, a union, algorithms over numbers, texts and byte
/// strings, the stateless kinds a machine calls, and a machine that saves.
const CORPUS: [&str; 7] = [
    "static_record",
    "static_enum",
    "static_union",
    "static_deployed_frames",
    "static_state_algorithm",
    "static_forge_calls",
    "static_history",
];

/// Scratch directory of one test, emptied first, so a previous run's files are
/// never read as this one's.
fn scratch(scope: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("a_generated_cpp_file_holds_the_rule_set")
        .join(scope);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch directory");
    dir
}

/// `sce-codegen generate -l cpp --with-imports` of the fixture `stem` into
/// `dir/stem`, each machine into a directory of its own as a build that
/// generates its machines apart writes them.
fn generate(dir: &Path, stem: &str) -> PathBuf {
    let out = dir.join(stem);
    let document = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/static_datamodel")
        .join(format!("{stem}.scxml"));
    let output = Command::new(sce_codegen_bin())
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "cpp", "--with-imports", "-o"])
        .arg(&out)
        .arg(&document)
        .output()
        .expect("spawn sce-codegen");
    assert!(
        output.status.success(),
        "generate -l cpp {stem} failed\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    out
}

/// Every C++ file under `dir`, by its path.
fn cpp_files(dir: &Path) -> Vec<PathBuf> {
    let mut pending = vec![dir.to_path_buf()];
    let mut found = Vec::new();
    while let Some(current) = pending.pop() {
        let entries = std::fs::read_dir(&current)
            .unwrap_or_else(|e| panic!("read {}: {e}", current.display()));
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "h" || extension == "inl")
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The corpus generated into `dir`: each file's path and text.
fn corpus(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    for stem in CORPUS {
        let out = generate(dir, stem);
        for path in cpp_files(&out) {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            files.push((path, text));
        }
    }
    assert!(
        files.len() > CORPUS.len() * 2,
        "the corpus is the machines and their imports, {} files in all",
        files.len()
    );
    files
}

/// Whether `line`, trimmed, is a comment or nothing.
fn is_comment_or_blank(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line.starts_with("//") || line.starts_with("/*") || line.starts_with('*')
}

/// The guard `text` is held by: the macro of its first directive, which is an
/// `#ifndef` the next line defines, and whose `#endif` is the file's last line.
/// `None` when the file is not one guard.
fn guard_of(text: &str) -> Option<String> {
    let mut code = text.lines().skip_while(|line| is_comment_or_blank(line));
    let guard = code
        .next()?
        .trim()
        .strip_prefix("#ifndef ")?
        .trim()
        .to_string();
    if code.next()?.trim() != format!("#define {guard}") {
        return None;
    }
    let last = text.lines().rev().find(|line| !line.trim().is_empty())?;
    last.trim().starts_with("#endif").then_some(guard)
}

#[test]
fn every_header_is_one_include_guard_and_holds_no_pragma() {
    let dir = scratch("guard");
    // The guard of each header by its file name, across the machines' directories:
    // a unit two machines import is written into each, and is one guard in both.
    let mut guards: BTreeMap<String, String> = BTreeMap::new();
    for (path, text) in corpus(&dir) {
        let shown = path.display();
        assert!(
            !text
                .lines()
                .any(|line| line.trim_start().starts_with("#pragma")),
            "{shown} holds a #pragma"
        );
        // A `.inl` is not a header of its own: its text is the policy's body.
        if path.extension().is_some_and(|extension| extension == "inl") {
            continue;
        }
        let guard = guard_of(&text).unwrap_or_else(|| {
            panic!("{shown} is not one include guard from its first directive to its last line")
        });
        let name = path
            .file_name()
            .expect("a file has a name")
            .to_string_lossy()
            .into_owned();
        if let Some(seen) = guards.get(&name) {
            assert_eq!(
                seen, &guard,
                "{shown}: {name} is guarded by another macro in another machine's directory"
            );
        } else {
            guards.insert(name, guard);
        }
    }
    // The machine's header and its saved unit are guarded by the namespace they
    // declare in.
    assert_eq!(
        guards.get("static_record_sm.h").map(String::as_str),
        Some("SCE_GENERATED_STATIC_RECORD_SM_H")
    );
    assert_eq!(
        guards.get("static_record_sm_saved.h").map(String::as_str),
        Some("SCE_GENERATED_STATIC_RECORD_SM_SAVED_H")
    );
}
