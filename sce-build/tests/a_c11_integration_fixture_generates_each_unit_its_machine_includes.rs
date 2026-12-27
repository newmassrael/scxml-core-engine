// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A C11 integration fixture's machine includes the header of each unit it
//! holds a value in the type of (a record a map holds is of the type its unit
//! declares, docs/adr/0108, D6 item 4), and the generation of the machine
//! writes the machine alone: the unit is a document of its own, generated once
//! beside the machines that include it (`sce_c_integration_generation`,
//! `backends/c/tests/CMakeLists.txt`), as a called algorithm's header is. So
//! the registration of such a fixture generates each unit its machine includes
//! and hands the unit's headers to the fixture's program; one that does not
//! leaves the machine's header naming a file the build never writes.
//!
//! This reads the CMake text, and generates each fixture as its registration
//! does, so it runs on a host with no C toolchain.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::cmake_text::cmake_code;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The C11 integration fixtures, each a directory of
/// `backends/c/tests/integration_resources` that holds the machine of its name
/// beside the units it imports, and the program `sce_c_integration_<fixture>`
/// that runs it.
const FIXTURES: &[&str] = &["a_wide_record_crosses_into_a_map_where_it_is_held"];

/// The directories a C11 integration program's include path holds beside the
/// directory the generations write into: the runtime's and the forge runtime's.
fn runtime_include_dirs() -> [PathBuf; 2] {
    [
        repo_root().join("backends/c/runtime/include"),
        repo_root().join("backends/c/forge-runtime/include"),
    ]
}

/// Every header a quoted `#include` of `source` names.
fn quoted_includes(source: &str) -> BTreeSet<String> {
    source
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("#include \""))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect()
}

/// The headers the machine of `fixture`, generated as its registration
/// generates it, includes and neither its generation writes nor the runtime
/// holds: those of the units it imports.
fn units_included(fixture: &str) -> BTreeSet<String> {
    let root = repo_root()
        .join("backends/c/tests/integration_resources")
        .join(fixture);
    let out = tempfile::tempdir().expect("an output directory");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("generate")
        .arg(root.join(format!("{fixture}.scxml")))
        .args(["-l", "c11", "-o"])
        .arg(out.path())
        .arg("--input-root")
        .arg(&root)
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "{fixture} generates for C11:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let mut included = BTreeSet::new();
    for entry in std::fs::read_dir(out.path()).expect("read the output") {
        let path = entry.expect("an output file").path();
        if !path
            .extension()
            .is_some_and(|extension| extension == "h" || extension == "c")
        {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("read a generated file");
        included.extend(quoted_includes(&source));
    }
    included
        .into_iter()
        .filter(|header| {
            !out.path().join(header).exists()
                && !runtime_include_dirs()
                    .iter()
                    .any(|dir| dir.join(header).exists())
        })
        .collect()
}

/// The text of each call of `command` in `code`, from its name to the first
/// `)` after it: the arguments of a call that holds no parenthesis.
fn calls<'c>(code: &'c str, command: &str) -> Vec<&'c str> {
    let head = format!("{command}(");
    let mut found = Vec::new();
    let mut rest = code;
    while let Some(at) = rest.find(&head) {
        let call = &rest[at + head.len()..];
        let end = call.find(')').unwrap_or(call.len());
        found.push(&call[..end]);
        rest = &call[end..];
    }
    found
}

/// The prefix of each `sce_c_integration_generation` that generates the
/// document `unit` of the fixture directory `fixture`.
fn generations_of(code: &str, fixture: &str, unit: &str) -> Vec<String> {
    let document = format!("integration_resources/{fixture}/{unit}.scxml\"");
    calls(code, "sce_c_integration_generation")
        .into_iter()
        .filter_map(|arguments| {
            let mut words = arguments.split_whitespace();
            let prefix = words.next()?;
            words
                .next()
                .is_some_and(|named| named.ends_with(&document))
                .then(|| prefix.to_string())
        })
        .collect()
}

/// Each unit header a fixture's machine includes is written by a generation
/// the C11 integration build registers of the unit's document beside the
/// fixture, and its headers are among the sources of the fixture's program, so
/// the generation runs before the program compiles. Red if a fixture's machine
/// includes a unit whose document no registration generates, or whose headers
/// its program does not name.
#[test]
fn each_unit_a_c11_integration_machine_includes_is_generated_beside_it() {
    let cmake = std::fs::read_to_string(repo_root().join("backends/c/tests/CMakeLists.txt"))
        .expect("read the C11 tests' CMake file");
    let code = cmake_code(&cmake);
    let mut missing = Vec::new();
    for fixture in FIXTURES {
        let root = repo_root()
            .join("backends/c/tests/integration_resources")
            .join(fixture);
        let program = format!("sce_c_integration_{fixture}");
        let sources = calls(&code, "add_executable")
            .into_iter()
            .find(|arguments| arguments.split_whitespace().next() == Some(program.as_str()))
            .unwrap_or_else(|| panic!("the C11 tests build the program {program}"));
        let units = units_included(fixture);
        assert!(
            !units.is_empty(),
            "the machine of {fixture} includes the header of a unit it imports, or this \
             test holds nothing of it"
        );
        for header in units {
            let unit = header.trim_end_matches(".h");
            assert!(
                root.join(format!("{unit}.scxml")).exists(),
                "{fixture}'s machine includes {header}, the header of no document beside it"
            );
            let generations = generations_of(&code, fixture, unit);
            if generations.is_empty() {
                missing.push(format!(
                    "{fixture}: no generation of {unit}.scxml writes {header}"
                ));
            } else if !generations
                .iter()
                .any(|prefix| sources.contains(&format!("${{{prefix}_HEADERS}}")))
            {
                missing.push(format!(
                    "{fixture}: {program} names the headers of no generation of {unit}.scxml"
                ));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
