// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Where a translation unit finds the headers the generated C++ engine
//! includes.
//!
//! A CMake consumer never names these: it links `SCE::sce_core`, whose
//! interface carries them (`sce/CMakeLists.txt`: its own include root, the
//! JSON and XML readers, and `sce_forge_runtime` linked INTERFACE). The suites
//! that compile generated C++ with `g++` directly have no target to link, so
//! they ask here, and this list is that interface written once.
//!
//! Each suite used to write the list itself. When the engine's own header
//! started including the forge runtime (`core/EngineInbox.h` holds the
//! inbox on the forge LSCQ, docs/adr/0084), six of them stopped compiling
//! every generated machine at once, while the CMake build — which reads the
//! interface — was green. A dependency of the engine is added here and in
//! `sce_core`'s interface, nowhere else.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

/// The include directories of `SCE::sce_core`'s interface, in the build tree:
/// what a unit including a generated `<machine>_sm.h` compiles against.
pub fn engine_include_dirs() -> Vec<PathBuf> {
    let root = repo_root();
    vec![
        root.join("sce/include"),
        sce_repository_tests::third_party::third_party_dir("nlohmann_json").join("single_include"),
        sce_repository_tests::third_party::third_party_dir("pugixml").join("src"),
        root.join("backends/cpp/forge-runtime/include"),
        // docs/adr/0064, decision 8: the policy holds the one engine's rows,
        // declared by the C runtime's `sce/engine/tables.h`.
        root.join("backends/c/runtime/include"),
    ]
}

/// The headers `sce_base` includes in every unit it compiles
/// (`sce/CMakeLists.txt`), each under `sce/include`.
const BASE_FORCED: &[&str] = &["common/ExternTemplates.h", "common/DisableStdOut.h"];

/// The sources of the engine's compiled base: `SCE_BASE_SOURCES` of
/// `sce/sce_base_sources.cmake`, the one list every build of it reads, each a
/// path under `sce/`.
fn base_sources() -> Vec<PathBuf> {
    let list = std::fs::read_to_string(repo_root().join("sce/sce_base_sources.cmake"))
        .expect("read the list of the compiled base");
    let code = super::cmake_text::cmake_code(&list);
    let (_, set) = code
        .split_once("set(SCE_BASE_SOURCES")
        .expect("sce/sce_base_sources.cmake sets SCE_BASE_SOURCES");
    let (entries, _) = set
        .split_once(')')
        .expect("the set of SCE_BASE_SOURCES ends");
    let sources: Vec<PathBuf> = entries
        .split_whitespace()
        .map(|entry| repo_root().join("sce").join(entry))
        .collect();
    assert!(
        !sources.is_empty(),
        "sce/sce_base_sources.cmake lists no source in SCE_BASE_SOURCES"
    );
    sources
}

/// The engine's compiled base as a deployment links it (docs/adr/0233, D1):
/// every source of [`base_sources`] and the XML reader `sce_base` compiles
/// in, each compiled by `compiler` with `flags`, the include directories of
/// `sce_base` and the headers it includes in every unit ([`BASE_FORCED`]), and
/// archived by `ar` into `into`, so a link takes the members its machine
/// calls, as it takes them from `sce_base`: the archive's path. Panics, naming
/// each, when a source does not compile.
pub fn compiled_base(compiler: &Path, ar: &Path, flags: &[String], into: &Path) -> PathBuf {
    let root = repo_root();
    let mut sources = base_sources();
    sources.push(super::third_party::third_party_dir("pugixml").join("src/pugixml.cpp"));
    let includes: Vec<PathBuf> = engine_include_dirs()
        .into_iter()
        .chain([
            root.join("sce/include/common"),
            root.join("sce/include/scripting"),
        ])
        .collect();
    let mut objects = Vec::new();
    let mut refused = Vec::new();
    for (at, source) in sources.iter().enumerate() {
        let object = into.join(format!("base_{at}.o"));
        let mut command = Command::new(compiler);
        command.args(flags);
        for include in &includes {
            command.arg("-I").arg(include);
        }
        for forced in BASE_FORCED {
            command
                .arg("-include")
                .arg(root.join("sce/include").join(forced));
        }
        let output = command
            .arg(source)
            .args(["-c", "-o"])
            .arg(&object)
            .output()
            .expect("run the compiler");
        if output.status.success() {
            objects.push(object);
        } else {
            refused.push(format!(
                "{}:\n{}",
                source.display(),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    assert!(
        refused.is_empty(),
        "a source of the engine's compiled base does not compile:\n{}",
        refused.join("\n")
    );
    let archive = into.join("libsce_base.a");
    let output = Command::new(ar)
        .arg("rcs")
        .arg(&archive)
        .args(&objects)
        .output()
        .expect("run ar");
    assert!(
        output.status.success(),
        "ar does not archive the compiled base:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    archive
}
