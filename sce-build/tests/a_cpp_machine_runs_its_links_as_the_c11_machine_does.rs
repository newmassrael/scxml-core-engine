// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A C++ machine runs its links as the C11 machine does (docs/adr/0233), and
//! what it compiles is SCE's headers and the C++17 standard library's alone.
//!
//! Each machine of the link fixtures (`tests/forge/conformance/link_events`) is
//! generated in C++ with every document it imports, as the build generates it.
//! The include closure of every header the generation wrote is read from the
//! compiler (`-M`), compiled with SCE's include directories alone, and each
//! header of it outside them is held to the compiler's own search directories,
//! where the standard library is (D2). The C++ driver of the machine, which the
//! ctest of `tests/CMakeLists.txt` links and runs and which holds the machine to
//! what the C11 lane's test of the same document holds, is compiled against the
//! generation, so a name the driver reaches that the generation does not
//! declare is found here.
//!
//! The compiler is `g++` as the toolchain module finds it (its override,
//! `SCE_TOOL_GXX`, names another), and its flags are `SCE_CXXFLAGS` where it is
//! set, the flags the toolchain gates of D3 run it with, and C++17 with every
//! warning otherwise.

use sce_build::toolchain;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn fixtures() -> PathBuf {
    repository().join("tests/forge/conformance/link_events")
}

/// The flags every compile here is given: `SCE_CXXFLAGS`, split at whitespace,
/// where it is set, and otherwise C++17 with every warning an error, as the
/// GCC gates of docs/adr/0233, D3 compile.
fn flags() -> Vec<String> {
    match std::env::var("SCE_CXXFLAGS") {
        Ok(given) if !given.trim().is_empty() => {
            given.split_whitespace().map(str::to_string).collect()
        }
        _ => ["-std=c++17", "-Wall", "-Wextra", "-Wpedantic", "-Werror"]
            .iter()
            .map(|flag| flag.to_string())
            .collect(),
    }
}

/// The directories of SCE's headers a generated machine that imports a link
/// compiles against (docs/adr/0233, D1): the engine's and the C++ forge
/// runtime's, and the C runtime's link family, which is header-only. No
/// third-party directory is among them.
fn sce_include_dirs() -> Vec<PathBuf> {
    let root = repository();
    vec![
        root.join("sce/include"),
        root.join("backends/cpp/forge-runtime/include"),
        root.join("backends/c/runtime/include"),
        root.join("backends/c/forge-runtime/include"),
    ]
}

/// `document` of the link fixtures generated in C++ with every document it
/// imports, into a fresh directory, which is answered.
fn generate(document: &str) -> tempfile::TempDir {
    let out = tempfile::tempdir().expect("a directory to generate into");
    let output = Command::new(sce_codegen_bin())
        .current_dir(repository())
        .arg("--workspace-root")
        .arg(repository())
        .arg("generate")
        .args(["-l", "cpp", "--with-imports", "--no-format", "--input-root"])
        .arg(fixtures())
        .arg("--output-dir")
        .arg(out.path())
        .arg(fixtures().join(document))
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "{document} generates for C++:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    out
}

/// Every header the generation in `out` wrote, by name, in order.
fn headers(out: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(out)
        .expect("read what the generator wrote")
        .map(|entry| {
            entry
                .expect("an entry of what the generator wrote")
                .file_name()
                .into_string()
                .expect("a generated file's name is UTF-8")
        })
        .filter(|name| name.ends_with(".h"))
        .collect();
    names.sort();
    names
}

/// A command of the compiler over `unit` with SCE's include directories and
/// `out`'s, and the flags.
fn compile(compiler: &Path, out: &Path, unit: &Path) -> Command {
    let mut command = Command::new(compiler);
    command.args(flags());
    for include in sce_include_dirs() {
        command.arg("-I").arg(include);
    }
    command.arg("-I").arg(out).arg(unit);
    command
}

/// The directories the compiler searches for `#include <...>` of its own, which
/// hold its standard library: what `-v` lists between the start of the search
/// list and its end.
fn compiler_search_dirs(compiler: &Path) -> Vec<PathBuf> {
    let output = Command::new(compiler)
        .args(flags())
        .args(["-x", "c++", "-E", "-v", "/dev/null"])
        .output()
        .expect("run the compiler");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let dirs: Vec<PathBuf> = said
        .lines()
        .skip_while(|line| !line.starts_with("#include <...> search starts here:"))
        .skip(1)
        .take_while(|line| !line.starts_with("End of search list."))
        .map(|line| {
            // A framework directory of an Apple toolchain is marked so.
            let dir = line.trim().trim_end_matches(" (framework directory)");
            std::fs::canonicalize(dir).unwrap_or_else(|_| PathBuf::from(dir))
        })
        .collect();
    assert!(
        !dirs.is_empty(),
        "the compiler lists no search directory of its own:\n{said}"
    );
    dirs
}

/// The headers the closure of `unit` reaches, as the compiler reads it
/// (`-M`), each canonical.
fn include_closure(compiler: &Path, out: &Path, unit: &Path) -> Vec<PathBuf> {
    let output = compile(compiler, out, unit)
        .arg("-M")
        .output()
        .expect("run the compiler");
    assert!(
        output.status.success(),
        "the closure of the generated headers is not read with SCE's include directories \
         alone:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rule = String::from_utf8_lossy(&output.stdout).replace("\\\n", " ");
    let (_, prerequisites) = rule
        .split_once(':')
        .expect("the compiler writes a rule of the unit's prerequisites");
    prerequisites
        .split_whitespace()
        .map(|path| std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path)))
        .filter(|path| path != unit)
        .collect()
}

/// The headers of the closure of every header the generation of `document`
/// wrote that lie outside SCE's include directories, the generation's own
/// and the compiler's search directories: none, where all the machine
/// compiles is SCE's and the standard library's.
fn reached_beyond(compiler: &Path, document: &str) -> Vec<PathBuf> {
    let out = generate(document);
    let unit = out.path().join("closure.cpp");
    let includes: String = headers(out.path())
        .iter()
        .map(|header| format!("#include \"{header}\"\n"))
        .collect();
    std::fs::write(&unit, includes).expect("write the unit");
    let unit = std::fs::canonicalize(&unit).expect("the unit's path");
    let allowed: Vec<PathBuf> = sce_include_dirs()
        .into_iter()
        .map(|dir| std::fs::canonicalize(&dir).expect("an include directory of SCE"))
        .chain([std::fs::canonicalize(out.path()).expect("the generation's directory")])
        .chain(compiler_search_dirs(compiler))
        .collect();
    include_closure(compiler, out.path(), &unit)
        .into_iter()
        .filter(|header| !allowed.iter().any(|dir| header.starts_with(dir)))
        .collect()
}

/// Each machine of the link fixtures the C++ lane prints, with its driver
/// under `tests/link_cpp`, which holds it to the C11 lane's test of the same
/// document and which the ctest of `tests/CMakeLists.txt` links and runs.
const DRIVEN: &[(&str, &str)] = &[
    (
        "link_events_keepalive.scxml",
        "a_machine_keeps_each_instance_of_its_link_alive.cpp",
    ),
    (
        "link_events_reader.scxml",
        "a_machine_receives_the_rows_of_a_framed_stream.cpp",
    ),
];

/// D1 and D2: every header the closure of a generated link machine reaches is
/// SCE's or the compiler's own. Red if a header the machine includes reaches a
/// third-party header (the JSON or XML readers), or an SCE header outside the
/// directories D1 names.
#[test]
fn a_generated_link_machine_reaches_sce_s_headers_and_the_standard_library_s_alone() {
    let Some(compiler) = toolchain::locate("g++") else {
        toolchain::skipped(
            "a_generated_link_machine_reaches_sce_s_headers_and_the_standard_library_s_alone: \
             g++ not on PATH",
        );
        return;
    };
    for (document, _) in DRIVEN {
        let beyond = reached_beyond(&compiler, document);
        assert!(
            beyond.is_empty(),
            "the C++ generation of {document} reaches headers outside SCE's and the \
             compiler's own: {beyond:#?}"
        );
    }
}

/// Each C++ driver compiles against the generation of its machine: each member
/// of the machine, of its link and of the C link family it calls is the one
/// the generation declares, and the generation compiles under the flags. Red
/// if the template spells a member a driver reaches (`openLinkKept`,
/// `receiveStream`, `postKept`, the sender's signature, the link's `pump`)
/// another way, or a line of the generation warns.
#[test]
fn each_cpp_link_driver_compiles_against_its_generated_machine() {
    let Some(compiler) = toolchain::locate("g++") else {
        toolchain::skipped(
            "each_cpp_link_driver_compiles_against_its_generated_machine: g++ not on PATH",
        );
        return;
    };
    let mut refused = Vec::new();
    for (document, driver) in DRIVEN {
        let out = generate(document);
        let driver = repository().join("tests/link_cpp").join(driver);
        let output = compile(&compiler, out.path(), &driver)
            .arg("-fsyntax-only")
            .output()
            .expect("run the compiler");
        if !output.status.success() {
            refused.push(format!(
                "{}:\n{}",
                driver.display(),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    assert!(
        refused.is_empty(),
        "a C++ link driver does not compile against its generation:\n{}",
        refused.join("\n")
    );
}
