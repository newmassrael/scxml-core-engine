// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A Go parent hands a `sce-static` child each value its `<invoke>` names
//! through the child's `InvokeParams`, whose slot of a variable of `T` is a `*T`
//! and whose slot of a variable of `optional<T>` is `optional.Of[T]` itself. The
//! parent declares each value of the type of the variable it lands in
//! (`Param::native_seed_type`), so a literal is a constant of that type and its
//! address is a `*T`.
//!
//! # What was wrong
//!
//! Measured in the Go W3C lane on 2026-12-11: `static_invoke_channels` hands each
//! of its four children `camera`, a `uint8`, as a literal from `0` to `3`. The
//! parent declared the value by `sceValue := 0`, which Go makes an `int`, and the
//! package did not compile: `cannot use &sceValue (value of type *int) as *uint8
//! value in assignment`.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/static_datamodel")
}

/// The text of every file `sce-codegen generate -l go` writes for `machine`, a
/// document of the fixture directory, which is copied whole so that the children
/// and the schemas it names are beside it.
fn written_for(machine: &str) -> String {
    let dir = tempdir().expect("tempdir");
    for entry in std::fs::read_dir(fixtures()).expect("the fixture directory") {
        let path = entry.expect("an entry").path();
        if path.is_file() {
            let name = path.file_name().expect("a file name").to_owned();
            std::fs::copy(&path, dir.path().join(name)).expect("copy a fixture");
        }
    }
    let out_dir = tempdir().expect("tempdir");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["generate", "-l", "go"])
        .args(["--go-module-prefix", "example.test/generated"])
        .arg(dir.path().join(machine))
        .arg("-o")
        .arg(out_dir.path())
        .output()
        .expect("invoke sce-codegen");
    assert!(
        out.status.success(),
        "Go lowers {machine}:\n{}{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let mut written = String::new();
    let mut pending = vec![out_dir.path().to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next).expect("an output directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                written.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
                written.push('\n');
            }
        }
    }
    written
}

/// The declaration of the value each `seed.V<name> = ...` hands a child: the
/// nearest line before it that declares `sceValue`, trimmed.
fn seed_declarations(written: &str) -> Vec<String> {
    let lines: Vec<&str> = written.lines().map(str::trim).collect();
    let mut declarations = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if !(line.starts_with("seed.V") && line.contains("sceValue")) {
            continue;
        }
        let declaration = lines[..at]
            .iter()
            .rev()
            .find(|l| l.starts_with("sceValue :=") || l.starts_with("var sceValue "))
            .unwrap_or_else(|| panic!("no declaration of the value `{line}` hands:\n{written}"));
        declarations.push((*declaration).to_string());
    }
    declarations
}

/// A literal handed to a child's `uint8` is declared a `uint8`, one for each of
/// the four children, and no value handed to a child is declared by `:=`.
#[test]
fn a_literal_handed_to_a_uint8_is_declared_a_uint8() {
    let written = written_for("static_invoke_channels.scxml");
    let declarations = seed_declarations(&written);
    for camera in 0..4 {
        let expected = format!("var sceValue uint8 = {camera}");
        assert!(
            declarations.contains(&expected),
            "`{expected}` hands camera {camera} its number:\n{declarations:#?}"
        );
    }
    assert!(
        declarations.iter().all(|d| d.starts_with("var sceValue ")),
        "each value handed is declared of its variable's type:\n{declarations:#?}"
    );
}

/// A value handed to a child's `optional<T>` is declared of the optional type
/// itself, which is the slot's own type.
#[test]
fn a_value_handed_to_an_optional_variable_is_declared_of_the_optional_type() {
    let written = written_for("static_invoke_optional.scxml");
    let declarations = seed_declarations(&written);
    assert!(
        declarations.contains(&"var sceValue optional.Of[int32] = p.vSize".to_string()),
        "the optional value is declared of its slot's type:\n{declarations:#?}"
    );
    assert!(
        declarations.iter().all(|d| d.starts_with("var sceValue ")),
        "each value handed is declared of its variable's type:\n{declarations:#?}"
    );
}
