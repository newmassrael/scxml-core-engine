// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The machines of the C11 integration programs compile as those programs
//! compile them (`backends/c/tests/CMakeLists.txt`): C11 at `-O2`, every
//! warning on and each an error. A generated line a compiler refuses, or one
//! only an optimizer's analysis finds read before it is written
//! (`-Wmaybe-uninitialized`), stops the build of every program of the lane,
//! and `sce-codegen` reports success all the same, so the generation is held
//! to the compiler here, where it is generated.
//!
//! Each machine is generated as its registration generates it, into a
//! directory of its own, with the units its machine includes where it includes
//! any, and its translation unit is compiled alone into an object.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The flags a C11 integration program's build compiles its sources with:
/// the standard, the optimization a ctest's build (`RelWithDebInfo`)
/// compiles at, whose analysis alone finds a value read before it is
/// written, and every warning an error.
const FLAGS: &[&str] = &[
    "-std=c11",
    "-O2",
    "-g",
    "-DNDEBUG",
    "-Wall",
    "-Wextra",
    "-pedantic",
    "-Werror",
];

/// `document` generated for C11 into a directory of its own, its imports
/// resolved against `input_root`, and with every document it imports where
/// `with_imports`, as the build generates the units a machine includes beside
/// it: the directory.
fn generate(document: &Path, input_root: &Path, with_imports: bool) -> tempfile::TempDir {
    let out = tempfile::tempdir().expect("an output directory");
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("generate")
        .arg(document)
        .args(["-l", "c11", "-o"])
        .arg(out.path())
        .arg("--input-root")
        .arg(input_root);
    if with_imports {
        command.arg("--with-imports");
    }
    let output = command.output().expect("run sce-codegen");
    assert!(
        output.status.success(),
        "{} generates for C11:\n{}{}",
        document.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    out
}

/// Compile `unit` of the generation in `out` into an object under [`FLAGS`]
/// and `defines`, the definitions its program's build adds: what the
/// compiler said where it refused it, or `None` where it compiled.
fn refused(cc: &Path, out: &Path, unit: &str, defines: &[&str]) -> Option<String> {
    let output = Command::new(cc)
        .args(FLAGS)
        .args(defines.iter().map(|define| format!("-D{define}")))
        .arg("-I")
        .arg(out)
        .arg("-I")
        .arg(repo_root().join("backends/c/forge-runtime/include"))
        .arg("-I")
        .arg(repo_root().join("backends/c/runtime/include"))
        .arg("-c")
        .arg(out.join(unit))
        .arg("-o")
        .arg(out.join(format!("{unit}.o")))
        .output()
        .expect("run the C compiler");
    (!output.status.success()).then(|| String::from_utf8_lossy(&output.stderr).into_owned())
}

/// The C compiler, or `None` once the skip is recorded.
fn compiler(test: &str) -> Option<PathBuf> {
    let cc = sce_build::toolchain::locate_any(&["gcc", "cc"]);
    if cc.is_none() {
        sce_build::toolchain::skipped(&format!("{test}: no C compiler on PATH"));
    }
    cc
}

/// `sheet_peer` (`sce-build/tests/fixtures/static_datamodel`), the copy of a
/// shared sheet of `sce_c_integration_static_scalars`, compiles with the
/// standard merge rules it calls inlined into it. `sheet_settle` keeps the
/// record `sheet_apply` returns in a local the call writes through its
/// address, and the call may fail and write nothing: the local is zeroed where
/// it is declared, so it holds a value on every path the optimizer follows.
/// Red if the local a call writes is declared with no value
/// (`c11_local_a_call_writes`, `sce-build/crates/emit/src/forge/generator.rs`):
/// `applied.fault` and the number read from it, `v`, may be used
/// uninitialized.
#[test]
fn the_sheet_peer_compiles_optimized_with_every_warning_an_error() {
    let Some(cc) = compiler("the_sheet_peer_compiles_optimized_with_every_warning_an_error") else {
        return;
    };
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    let out = generate(&fixtures.join("sheet_peer.scxml"), &fixtures, true);
    if let Some(said) = refused(&cc, out.path(), "sheet_peer_sm.c", &["SCE_MAX_INVOKES=8"]) {
        panic!("sheet_peer_sm.c compiles as sce_c_integration_static_scalars does:\n{said}");
    }
}

/// `link_events_gate` (`tests/forge/conformance/link_events`), the second
/// machine of `sce_c_integration_a_slot_lent_on_reaches_a_second_machine`,
/// compiles: the call of its duty `deliver` hands the host the view of the
/// slot its request lends on as the one argument `const sce_lent_bytes_t *`
/// its actions declare (docs/adr/0111, D7). Red if the call hands the view as
/// a byte string, its pointer and its length (`c11_host_call_arguments`,
/// `sce-build/src/forge/static_lowering.rs`).
#[test]
fn the_link_events_gate_compiles_optimized_with_every_warning_an_error() {
    let Some(cc) = compiler("the_link_events_gate_compiles_optimized_with_every_warning_an_error")
    else {
        return;
    };
    let fixtures = repo_root().join("tests/forge/conformance/link_events");
    let out = generate(&fixtures.join("link_events_gate.scxml"), &fixtures, false);
    if let Some(said) = refused(
        &cc,
        out.path(),
        "link_events_gate_sm.c",
        &["SCE_MAX_INBOX=8", "SCE_INBOX_ATOMIC_RMW_WIDTH=64"],
    ) {
        panic!(
            "link_events_gate_sm.c compiles as \
             sce_c_integration_a_slot_lent_on_reaches_a_second_machine does:\n{said}"
        );
    }
}

/// `param_asker` (`sce-build/tests/fixtures/test_profile/runtime`), the test
/// component of `sce_c_integration_a_test_suite_runs_through_its_runner` that
/// reads the suite's module parameter, compiles: its read of the parameter
/// names it to the saved value reader as the C string `"job"`. Red if the
/// template lexer ends a tag at a `}}` inside a string the tag holds
/// (`end_of_tag`, `sce-build/src/template_lexing.rs`): the quote after the
/// regexp frame's initializer in `_macros/c_saved_value.jinja2` then opens a
/// C string to the end of the macro, and the name is escaped as if it stood in
/// one, `\"job\"`. The program's one definition, `SCE_PROJECT_ROOT`, names a
/// path its runner reads and the machine does not.
#[test]
fn the_param_asker_compiles_optimized_with_every_warning_an_error() {
    let Some(cc) = compiler("the_param_asker_compiles_optimized_with_every_warning_an_error")
    else {
        return;
    };
    let fixtures = repo_root().join("sce-build/tests/fixtures/test_profile/runtime");
    let out = generate(&fixtures.join("param_asker.scxml"), &fixtures, true);
    if let Some(said) = refused(&cc, out.path(), "param_asker_sm.c", &[]) {
        panic!(
            "param_asker_sm.c compiles as \
             sce_c_integration_a_test_suite_runs_through_its_runner does:\n{said}"
        );
    }
}

/// `static_regexp` (`sce-build/tests/fixtures/static_datamodel`), a machine of
/// `sce_c_integration_static_scalars`, compiles: the present value of
/// `former`, an `optional<regexp[16]>`, is written into `rule` as the text
/// of its buffer, as the present value of an optional text is. Red if a place
/// of an optional regular expression is read as the buffer itself, which
/// neither `memmove` nor `sce_text_length` takes.
#[test]
fn the_static_regexp_machine_compiles_optimized_with_every_warning_an_error() {
    let Some(cc) =
        compiler("the_static_regexp_machine_compiles_optimized_with_every_warning_an_error")
    else {
        return;
    };
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    let out = generate(&fixtures.join("static_regexp.scxml"), &fixtures, true);
    if let Some(said) = refused(
        &cc,
        out.path(),
        "static_regexp_sm.c",
        &["SCE_MAX_INVOKES=8"],
    ) {
        panic!("static_regexp_sm.c compiles as sce_c_integration_static_scalars does:\n{said}");
    }
}

/// `static_optional_list_payload` (`sce-build/tests/fixtures/static_datamodel`), a
/// machine of `sce_c_integration_static_scalars`, compiles: a list of the payload that
/// may be absent is a flag and the list beside it, and the loop over it, its length and
/// an element of it read the list, of numbers, of texts and of records alike. Red if a
/// place of an optional list is read as the struct that holds the flag, which has no
/// `len`.
#[test]
fn the_static_optional_list_payload_machine_compiles_optimized_with_every_warning_an_error() {
    let Some(cc) = compiler(
        "the_static_optional_list_payload_machine_compiles_optimized_with_every_warning_an_error",
    ) else {
        return;
    };
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    let out = generate(
        &fixtures.join("static_optional_list_payload.scxml"),
        &fixtures,
        true,
    );
    if let Some(said) = refused(
        &cc,
        out.path(),
        "static_optional_list_payload_sm.c",
        &["SCE_MAX_INVOKES=8"],
    ) {
        panic!(
            "static_optional_list_payload_sm.c compiles as sce_c_integration_static_scalars \
             does:\n{said}"
        );
    }
}
