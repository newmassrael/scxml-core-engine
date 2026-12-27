// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0174, D1 and D2, for a C++ statechart (docs/adr/0236, order of work step 5): a
//! machine generated with documents it imports named by their headers (`generate --extern`)
//! includes each header in place of a sibling, the run writes no copy of the unit, and the
//! machine's header asserts, after every include, that the header's
//! `SCE_DOCUMENT_DIGEST_<NAME>` is the digest of the document it read. So a deployment that
//! generates its machines apart generates and defines each shared unit once. Where g++ is on
//! the path, the machine compiles against the units generated once elsewhere, and the same
//! machine generated against a changed document does not, the compiler's message naming the
//! document. A statechart on another lane refuses the mapping by name.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_build::forge::document_digest;
use sce_build::toolchain;

/// The machine: a record of an event schema and a value of an enum cross to the algorithms
/// it calls, so its header names the units of both.
const MACHINE: &str = "static_state_algorithm_enum";

/// Every document the machine reaches, copied beside it so one of them can be changed.
const DOCUMENTS: [&str; 7] = [
    MACHINE,
    "schema_item",
    "schema_item_move",
    "enum_item_status",
    "algorithm_item_status_set",
    "algorithm_item_status_count",
    "algorithm_item_status_of",
];

/// The documents the build names by their header, relative to an include directory.
const NAMED: [(&str, &str); 2] = [
    ("schema_item", "units/schema_item.h"),
    ("enum_item_status", "units/enum_item_status.h"),
];

fn codegen() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Scratch directory of one test, emptied first, so a previous run's files are never read
/// as this one's.
fn scratch(scope: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("a_cpp_statechart_names_an_imported_unit_by_its_path")
        .join(scope);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch directory");
    dir
}

/// [`DOCUMENTS`], copied from the fixtures into `dir/docs`.
fn documents(dir: &Path) -> PathBuf {
    let docs = dir.join("docs");
    std::fs::create_dir_all(&docs).expect("create the documents' directory");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel");
    for document in DOCUMENTS {
        let file = format!("{document}.scxml");
        std::fs::copy(fixtures.join(&file), docs.join(&file))
            .unwrap_or_else(|e| panic!("copy {file}: {e}"));
    }
    docs
}

/// `sce-codegen generate <document> -l <language> -o <out>`, plus `extra`.
fn generate(document: &Path, language: &str, out: &Path, extra: &[String]) -> Output {
    Command::new(codegen())
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", language, "-o"])
        .arg(out)
        .args(extra)
        .arg(document)
        .output()
        .expect("run sce-codegen")
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout)
}

fn succeeded(out: &Output, what: &str) {
    assert!(
        out.status.success(),
        "{what} failed (exit {:?}): {}",
        out.status.code(),
        said(out)
    );
}

/// `--extern <document>=<header>` for each of [`NAMED`].
fn naming() -> Vec<String> {
    NAMED
        .iter()
        .flat_map(|(document, header)| ["--extern".to_string(), format!("{document}={header}")])
        .collect()
}

/// The machine of `docs`, generated for C++ with every document it imports but the ones
/// named, into `out`.
fn generate_machine(docs: &Path, out: &Path) {
    let mut extra = vec!["--with-imports".to_string()];
    extra.extend(naming());
    succeeded(
        &generate(&docs.join(format!("{MACHINE}.scxml")), "cpp", out, &extra),
        "the machine's generation with its units named",
    );
}

/// Each unit of [`NAMED`], generated once, alone, under `include` at the path named.
fn generate_units(docs: &Path, include: &Path) {
    for (document, _) in NAMED {
        succeeded(
            &generate(
                &docs.join(format!("{document}.scxml")),
                "cpp",
                &include.join("units"),
                &[],
            ),
            &format!("the generation of {document} alone"),
        );
    }
}

/// Every file under `dir`, at any depth.
fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in std::fs::read_dir(&current)
            .expect("read a directory")
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found
}

/// The file named `name` the run wrote under `out`, read.
fn written(out: &Path, name: &str) -> String {
    let path = files_under(out)
        .into_iter()
        .find(|path| path.file_name().is_some_and(|file| file == name))
        .unwrap_or_else(|| panic!("the run wrote no {name} under {}", out.display()));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn a_machine_includes_each_unit_named_from_its_path_and_the_run_writes_no_copy() {
    let dir = scratch("form");
    let docs = documents(&dir);
    let out = dir.join("out");
    generate_machine(&docs, &out);

    let names: Vec<String> = files_under(&out)
        .iter()
        .filter_map(|path| path.file_name()?.to_str().map(str::to_string))
        .collect();
    for (document, _) in NAMED {
        assert!(
            !names.contains(&format!("{document}.h")),
            "the run wrote a copy of {document}, whose unit the build names: {names:?}"
        );
    }
    // The control: a unit the build does not name is written as before.
    assert!(
        names.contains(&"schema_item_move.h".to_string()),
        "the run wrote no unit of a document it does not name: {names:?}"
    );

    let header = written(&out, &format!("{MACHINE}_sm.h"));
    let lines: Vec<&str> = header.lines().map(str::trim).collect();
    for (document, path) in NAMED {
        assert!(
            lines.contains(&format!("#include \"{path}\"").as_str()),
            "the machine does not include the header the build names for {document}:\n{header}"
        );
        assert!(
            !lines.contains(&format!("#include \"{document}.h\"").as_str()),
            "the machine includes the sibling of {document}:\n{header}"
        );
        let digest = document_digest::literal(
            document_digest::of(&docs.join(format!("{document}.scxml")), &[])
                .expect("the document is read"),
        );
        let check = format!(
            "static_assert(SCE_DOCUMENT_DIGEST_{} == {digest}ULL",
            document.to_uppercase()
        );
        assert!(
            header.contains(&check),
            "the machine does not hold {path} to the digest {digest} of {document}:\n{header}"
        );
    }
    // Each check is a declaration, so it stands after the last include (docs/adr/0236, D1).
    let last_include = lines
        .iter()
        .rposition(|line| line.starts_with("#include"))
        .expect("the header includes");
    let first_check = lines
        .iter()
        .position(|line| line.starts_with("static_assert(SCE_DOCUMENT_DIGEST_"))
        .expect("the header holds a unit to its digest");
    assert!(
        last_include < first_check,
        "an include stands after a check of a unit's digest:\n{header}"
    );
    // An algorithm the run generates names the same units by the same paths.
    let algorithm = written(&out, "item_status_set.h");
    for (document, path) in NAMED {
        assert!(
            algorithm.contains(&format!("#include \"{path}\"")),
            "an algorithm of the run does not include the header named for {document}:\n{algorithm}"
        );
    }
}

/// `g++ -std=c++17 -fsyntax-only` of a unit that includes the machine's header, against the
/// engine's headers, every directory the run wrote into and `include`.
fn compile(gpp: &Path, dir: &Path, out: &Path, include: &Path) -> Output {
    let driver = dir.join("drive.cpp");
    std::fs::write(
        &driver,
        format!("#include \"{MACHINE}_sm.h\"\nint main() {{ return 0; }}\n"),
    )
    .expect("write the driver");
    let mut directories: Vec<PathBuf> = files_under(out)
        .iter()
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    directories.sort();
    directories.dedup();
    let mut command = Command::new(gpp);
    command.args(["-std=c++17", "-fsyntax-only"]);
    for directory in common::cpp_engine::engine_include_dirs()
        .into_iter()
        .chain(directories)
        .chain([include.to_path_buf()])
    {
        command.arg("-I").arg(directory);
    }
    command
        .arg("-isystem")
        .arg(common::third_party::third_party_dir("spdlog").join("include"))
        .arg(&driver)
        .output()
        .expect("run g++")
}

#[test]
fn a_machine_compiles_against_the_units_named_and_not_against_another_revision() {
    let Some(gpp) = toolchain::locate("g++") else {
        toolchain::skipped(
            "a_machine_compiles_against_the_units_named_and_not_against_another_revision: \
             g++ not on PATH",
        );
        return;
    };
    let dir = scratch("compile");
    let docs = documents(&dir);
    let include = dir.join("include");
    generate_units(&docs, &include);
    let out = dir.join("out");
    generate_machine(&docs, &out);
    let built = compile(&gpp, &dir, &out, &include);
    assert!(
        built.status.success(),
        "the machine does not compile against the units named:\n{}",
        said(&built)
    );

    // The enum's document moves on; the units stay as they were generated, and the machine
    // is generated again from the moved document.
    let enum_path = docs.join("enum_item_status.scxml");
    let moved = std::fs::read_to_string(&enum_path)
        .expect("read the enum")
        .replace("value=\"7\"", "value=\"9\"");
    assert!(
        moved.contains("value=\"9\""),
        "the enum's document did not move"
    );
    std::fs::write(&enum_path, moved).expect("write the enum");
    let again = dir.join("again");
    generate_machine(&docs, &again);
    let refused = compile(&gpp, &dir, &again, &include);
    assert!(
        !refused.status.success(),
        "a machine generated against another revision of enum_item_status compiles against \
         the unit of the first"
    );
    assert!(
        said(&refused).contains("is not the unit of enum_item_status"),
        "the compiler's message does not name the document:\n{}",
        said(&refused)
    );
}

#[test]
fn a_statechart_on_another_lane_refuses_the_mapping_by_name() {
    let dir = scratch("refused");
    let docs = documents(&dir);
    let mut extra = vec!["--with-imports".to_string()];
    extra.extend(naming());
    let refused = generate(
        &docs.join(format!("{MACHINE}.scxml")),
        "c11",
        &dir.join("out"),
        &extra,
    );
    assert!(
        !refused.status.success(),
        "a C11 statechart took the mapping: {}",
        said(&refused)
    );
    assert!(
        said(&refused).contains("not yet on the c11 lane"),
        "the refusal does not name its lane: {}",
        said(&refused)
    );
}
