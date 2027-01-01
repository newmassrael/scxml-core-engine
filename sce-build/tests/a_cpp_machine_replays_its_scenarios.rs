// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A generated C++ machine replays its scenarios with SCE's headers alone
//! (docs/adr/0254, D8): the consumer under `tests/scenario_replay` is compiled against
//! the machines this generates, linked with the engine's compiled base built by the
//! same compiler, and run over the committed scenarios.
//!
//! The compiler is `g++` as the toolchain module finds it (`SCE_TOOL_GXX` names another)
//! and the flags are `SCE_CXXFLAGS` where it is set and C++17 with every warning an
//! error otherwise. The gate `cpp-link-toolchains` runs this test once on each
//! toolchain of docs/adr/0233, D3.

mod common;

use sce_build::toolchain;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The machines the consumer names, each a fixture of `static_datamodel`.
const MACHINES: [&str; 3] = ["static_counter", "static_deployment", "static_lease"];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repository().join("sce-build/tests/fixtures/static_datamodel")
}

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

/// `machine` generated in C++ into `out`.
fn generate(machine: &str, out: &Path) {
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .current_dir(repository())
        .arg("--workspace-root")
        .arg(repository())
        .args([
            "generate",
            "-l",
            "cpp",
            "--with-imports",
            "--no-format",
            "--input-root",
        ])
        .arg(fixtures())
        .arg("--output-dir")
        .arg(out)
        .arg(fixtures().join(format!("{machine}.scxml")))
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "{machine} generates for cpp:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Red if a header of the replay library does not compile at C++17 on the compiler,
/// reaches a symbol the engine's compiled base does not define, or the consumer's
/// replays of the committed scenarios differ, or a scenario that differs passes.
#[test]
fn a_consumer_replays_the_committed_scenarios() {
    let (Some(compiler), Some(ar)) = (toolchain::locate("g++"), toolchain::locate("ar")) else {
        toolchain::skipped("a_consumer_replays_the_committed_scenarios: g++ or ar not on PATH");
        return;
    };
    let built = tempfile::tempdir().expect("a directory to build into");
    let mut flags = flags();
    flags.push("-O1".to_string());
    let base = common::cpp_engine::compiled_base(&compiler, &ar, &flags, built.path());

    let program = built.path().join("replays");
    let mut compile = Command::new(&compiler);
    compile.args(&flags);
    let root = repository();
    // A library a header of SCE's uses is held to its own rules, not to the consumer's.
    for include in common::cpp_engine::engine_include_dirs() {
        let flag = if include.starts_with(root.join("third_party")) {
            "-isystem"
        } else {
            "-I"
        };
        compile.arg(flag).arg(include);
    }
    compile
        .arg("-I")
        .arg(root.join("backends/c/forge-runtime/include"));
    for machine in MACHINES {
        let out = built.path().join(machine);
        generate(machine, &out);
        compile.arg("-I").arg(out);
    }
    let output = compile
        .arg(root.join("tests/scenario_replay/a_machine_replays_its_scenarios.cpp"))
        .arg(&base)
        .arg("-pthread")
        .arg("-o")
        .arg(&program)
        .output()
        .expect("run the compiler");
    assert!(
        output.status.success(),
        "the consumer does not compile and link:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let ran = Command::new(&program)
        .arg(fixtures().join("scenarios"))
        .output()
        .expect("run the consumer");
    assert!(
        ran.status.success(),
        "the consumer ends {}:\n{}{}",
        ran.status,
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
}
