// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A consumer that keeps its code free of panics denies
// `clippy::indexing_slicing` and `clippy::arithmetic_side_effects` on the crate
// that holds its generated machines, and compiles the files as they are. So the
// Rust the generator prints for a statechart is held to both, over every
// document of tests/integration/static_class: the compiled form and the policy
// over its tables, with the members a `<parallel>` or a `<history>` brings
// (the configuration kept as a set of bits, and the value the machine is put
// down as).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common;

/// The two lints a generated statechart is held to.
const DENIED: [&str; 2] = [
    "clippy::indexing_slicing",
    "clippy::arithmetic_side_effects",
];

/// What the printed code of the documents must hold between them, so that the
/// verdict is of the members that read the state table by a bit's place: the
/// settle of a configured machine and the two doors of its value at rest.
const READ: [&str; 3] = ["fn sce_settle", "fn sce_from_held", "let sce_before"];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent dir")
        .to_path_buf()
}

/// Every document of tests/integration/static_class, in the order of its name.
fn documents() -> Vec<PathBuf> {
    let dir = repo_root().join("tests/integration/static_class");
    let mut documents: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .map(|entry| entry.expect("an entry of the directory").path())
        .filter(|path| path.extension().is_some_and(|x| x == "scxml"))
        .collect();
    documents.sort();
    documents
}

/// The Rust files the generator prints for `document`, in `out`.
fn generate(document: &Path, out: &Path) -> Vec<PathBuf> {
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "rust", "-o"])
        .arg(out)
        .arg(document)
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "generate -l rust of {} failed:\nstdout: {}\nstderr: {}",
        document.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let mut files: Vec<PathBuf> = std::fs::read_dir(out)
        .expect("read the output directory")
        .map(|entry| entry.expect("an entry of the output").path())
        .filter(|path| path.extension().is_some_and(|x| x == "rs"))
        .collect();
    files.sort();
    files
}

#[test]
fn a_generated_statechart_indexes_nothing_and_computes_nothing_that_can_overflow() {
    let Some(clippy) = sce_build::toolchain::locate("clippy-driver") else {
        sce_build::toolchain::skipped(
            "a_generated_statechart_indexes_nothing_and_computes_nothing_that_can_overflow: \
             clippy-driver not on PATH",
        );
        return;
    };
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let runtime = common::rust_runtime::statechart_rustc_flags(scratch.path());
    let lint = |crate_name: &str, source: &Path| {
        let mut command = Command::new(&clippy);
        command
            .args(["--edition", "2021", "--crate-type", "rlib"])
            .args(["--crate-name", crate_name])
            .args(&runtime);
        for name in DENIED {
            command.args(["-D", name]);
        }
        command
            .arg("--out-dir")
            .arg(scratch.path())
            .arg(source)
            .output()
            .expect("run clippy-driver")
    };

    // On a toolchain where the lints judged nothing, every machine would pass.
    let probe = scratch.path().join("probe.rs");
    std::fs::write(
        &probe,
        "pub fn at(table: &[u8; 4], i: usize) -> u8 {\n    table[i + 1]\n}\n",
    )
    .expect("write the probe");
    let refused = lint("probe", &probe);
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        !refused.status.success()
            && DENIED.iter().all(|name| {
                let name = name.trim_start_matches("clippy::");
                said.contains(name) || said.contains(&name.replace('_', "-"))
            }),
        "clippy-driver let an index or a sum through under {DENIED:?}, so a clean \
         machine below would prove nothing.\nstderr:\n{said}",
    );

    // One crate of every machine, each document's files in a module of its own.
    let mut library = String::new();
    let mut printed = String::new();
    for document in documents() {
        let stem = document
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("a document has a name")
            .to_string();
        let out = scratch.path().join(format!("out_{stem}"));
        library.push_str(&format!("pub mod d_{stem} {{\n"));
        for file in generate(&document, &out) {
            let module = file
                .file_stem()
                .and_then(|s| s.to_str())
                .expect("a generated file has a name")
                .to_string();
            printed.push_str(&std::fs::read_to_string(&file).expect("read a generated file"));
            library.push_str(&format!(
                "    #[path = {:?}]\n    pub mod {module};\n",
                file.to_string_lossy()
            ));
        }
        library.push_str("}\n");
    }
    for read in READ {
        assert!(
            printed.contains(read),
            "no document prints `{read}`, so the lints judge nothing of it"
        );
    }
    let source = scratch.path().join("machines.rs");
    std::fs::write(&source, library).expect("write the library");
    let linted = lint("machines", &source);
    assert!(
        linted.status.success(),
        "a generated statechart is not clean under {DENIED:?}.\nstderr:\n{}",
        String::from_utf8_lossy(&linted.stderr),
    );
}
