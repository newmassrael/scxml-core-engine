// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The engine's procedures are one body, which C and C++ both compile
//! (docs/adr/0242, the amendment of 2026-12-21): the C library `sce_c_engine`
//! compiles each part in a unit of its own, and C++ reads every part from
//! `sce/engine/procedures.h`, in the namespace `SCE::Engine`.
//!
//! Each reading is held here to what its language's consumers hold it to:
//! the C units to C11 with the library's warnings, every one an error; the
//! C++ reading to the flags of the rule set's gate (docs/adr/0236, D6). And
//! the hand-written cases of the C engine's unit test
//! (`backends/c/tests/unit/engine_test.c`) run on both: once compiled as C
//! against the library's units, once compiled as C++ against the C++ reading,
//! so one text of cases holds the two readings of one text of procedures.

use sce_repository_tests as common;

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent directory")
        .to_path_buf()
}

/// The include root of the C runtime, where the body's headers are.
fn include_dir() -> PathBuf {
    repo_root().join("backends/c/runtime/include")
}

/// The engine's unit test, whose cases run on both readings.
fn engine_test() -> PathBuf {
    repo_root().join("backends/c/tests/unit/engine_test.c")
}

/// What the C library is compiled with (backends/c/runtime/CMakeLists.txt,
/// `sce_c_engine`), every warning an error.
const LIBRARY_C11: [&str; 7] = [
    "-std=c11",
    "-Wall",
    "-Wextra",
    "-Wpedantic",
    "-Wconversion",
    "-Wsign-conversion",
    "-Werror",
];

/// The flags of the rule set's gate (docs/adr/0236, D6), every warning an
/// error; the standard first.
const RULE_SET_CPP17: [&str; 11] = [
    "-std=c++17",
    "-Wall",
    "-Wextra",
    "-Wpedantic",
    "-Werror",
    "-Wconversion",
    "-Wsign-conversion",
    "-Wold-style-cast",
    "-Wshadow",
    "-Wcast-qual",
    "-Wundef",
];

/// A driver for `language`, which must be there: a skip would read as a
/// pass, and this repository is built with both compilers.
fn compiler(candidates: &[&str], language: &str) -> String {
    for name in candidates {
        if Command::new(name)
            .arg("--version")
            .output()
            .is_ok_and(|out| out.status.success())
        {
            return (*name).to_string();
        }
    }
    panic!("no {language} compiler found (tried {candidates:?}); the engine's body cannot be checked without one");
}

fn c_compiler() -> String {
    compiler(&["cc", "gcc", "clang"], "C")
}

fn cpp_compiler() -> String {
    compiler(&["c++", "g++", "clang++"], "C++")
}

/// Run `command`, and fail with its output when it fails.
fn run(command: &mut Command, what: &str) -> String {
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("{what}: spawn: {e}"));
    assert!(
        out.status.success(),
        "{what} failed\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Turns red where a part of the body is written in C that is not C++ (a
/// C-style cast, a `NULL`, a `_Noreturn`), where a procedure's name is
/// declared twice in the C++ reading, or where a conversion narrows without
/// `sce_u8`, `sce_u16` or `sce_u32`.
#[test]
fn the_cpp_reading_compiles_under_the_flags_of_the_rule_set() {
    let dir = tempfile::tempdir().expect("tempdir");
    let unit = dir.path().join("reading.cpp");
    std::fs::write(
        &unit,
        "#include <sce/engine/procedures.h>\nint main() { return 0; }\n",
    )
    .expect("write the unit");
    // At the standard of the rule set, and at C++20, where arithmetic that
    // mixes two enumerations is deprecated, as a consumer compiles at either.
    for standard in ["-std=c++17", "-std=c++20"] {
        run(
            Command::new(cpp_compiler())
                .args(&RULE_SET_CPP17[1..])
                .arg(standard)
                .arg("-fsyntax-only")
                .arg(format!("-I{}", include_dir().display()))
                .arg(&unit),
            &format!("the C++ reading under the rule set's flags at {standard}"),
        );
    }
}

/// Turns red where a part of the body stops being C11, or warns under the
/// library's flags.
#[test]
fn each_unit_of_the_library_compiles_as_c11_with_every_warning_an_error() {
    let sources = common::c_engine::engine_sources();
    for source in &sources {
        run(
            Command::new(c_compiler())
                .args(LIBRARY_C11)
                .arg("-fsyntax-only")
                .arg(format!("-I{}", include_dir().display()))
                .arg(source),
            &format!("{} as C11", source.display()),
        );
    }
}

/// Turns red where the two readings of one body part ways: where a case of
/// the engine's unit test fails on the C library or on the C++ reading.
#[test]
fn the_engines_cases_pass_on_the_c_library_and_on_the_cpp_reading() {
    let dir = tempfile::tempdir().expect("tempdir");
    let include = format!("-I{}", include_dir().display());

    let c_program = dir.path().join("engine_c");
    run(
        Command::new(c_compiler())
            .arg("-std=c11")
            .arg(&include)
            .arg(engine_test())
            .args(common::c_engine::engine_sources())
            .arg("-o")
            .arg(&c_program),
        "the engine's cases built on the C library",
    );
    let c_out = run(
        &mut Command::new(&c_program),
        "the engine's cases on the C library",
    );
    assert!(
        c_out.contains("engine: all cases pass"),
        "the C program ran no case: {c_out}"
    );

    // The cold texts are no part of the body: the C++ program links their
    // unit as the library compiles it.
    let texts = dir.path().join("texts.o");
    run(
        Command::new(c_compiler())
            .arg("-std=c11")
            .arg(&include)
            .arg("-c")
            .arg(repo_root().join("backends/c/runtime/engine/texts.c"))
            .arg("-o")
            .arg(&texts),
        "the cold texts' unit",
    );
    let cpp_program = dir.path().join("engine_cpp");
    run(
        Command::new(cpp_compiler())
            .args(["-std=c++20", "-Wall", "-Wextra", "-Werror"])
            .arg(&include)
            .args(["-x", "c++"])
            .arg(engine_test())
            .args(["-x", "none"])
            .arg(&texts)
            .arg("-o")
            .arg(&cpp_program),
        "the engine's cases built on the C++ reading",
    );
    let cpp_out = run(
        &mut Command::new(&cpp_program),
        "the engine's cases on the C++ reading",
    );
    assert!(
        cpp_out.contains("engine: all cases pass"),
        "the C++ program ran no case: {cpp_out}"
    );
}

/// The headers of the C runtime the embed package carries as C11's alone, as
/// `scripts/embed_manifest.py` declares them to its scan.
fn c11_headers() -> Vec<String> {
    let script = repo_root().join("scripts/embed_manifest.py");
    let text = std::fs::read_to_string(&script)
        .unwrap_or_else(|e| panic!("read {}: {e}", script.display()));
    let declared = text
        .split_once("\nC11_HEADERS = (")
        .and_then(|(_, rest)| rest.split_once(')'))
        .unwrap_or_else(|| panic!("{} declares no C11_HEADERS", script.display()))
        .0;
    declared
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// The embed manifest is read off each header of the package parsed alone
/// (`scripts/emit_embed_manifest.sh`), in the language the package declares
/// it written for. Turns red where a header of the engine does not compile
/// alone as C++ and is not declared C11's, where one declared so does not
/// compile alone as C11, or where C++ takes one.
#[test]
fn each_engine_header_compiles_alone_in_the_language_it_is_declared_in() {
    let include = include_dir();
    let mut headers: Vec<String> = std::fs::read_dir(include.join("sce/engine"))
        .expect("the directory of the engine's headers")
        .map(|entry| {
            let name = entry.expect("an entry of the directory").file_name();
            format!("sce/engine/{}", name.to_string_lossy())
        })
        .filter(|name| name.ends_with(".h"))
        .collect();
    headers.push("sce/portability.h".to_string());
    headers.sort();
    let c11_alone = c11_headers();
    for declared in &c11_alone {
        assert!(
            headers.contains(declared),
            "{declared} is declared C11's and is no header of the engine"
        );
    }

    // The scan is clang's, so clang reads them too where it is installed.
    let clang = ["clang++-19", "clang++"].into_iter().find(|name| {
        Command::new(name)
            .arg("--version")
            .output()
            .is_ok_and(|out| out.status.success())
    });
    let mut compilers = vec![cpp_compiler()];
    compilers.extend(clang.map(str::to_string));
    for compiler in &compilers {
        for header in &headers {
            let parse = |standard: &str, language: &str| {
                let mut command = Command::new(compiler);
                command
                    .args([standard, "-fsyntax-only"])
                    .arg(format!("-I{}", include.display()))
                    .args(["-x", language])
                    .arg(include.join(header));
                command
            };
            if c11_alone.contains(header) {
                run(
                    &mut parse("-std=c11", "c"),
                    &format!("{header} alone as C11 by {compiler}"),
                );
                let as_cpp = parse("-std=c++17", "c++")
                    .output()
                    .unwrap_or_else(|e| panic!("{header} as C++: spawn: {e}"));
                assert!(
                    !as_cpp.status.success(),
                    "{header} is declared C11's and {compiler} reads it as C++"
                );
            } else {
                run(
                    &mut parse("-std=c++17", "c++"),
                    &format!("{header} alone as C++17 by {compiler}"),
                );
            }
        }
    }
}
