// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A statechart's list whose element is a record that holds a list
//! (docs/adr/0108, D13 item 1), held to
//! `sce-build/tests/fixtures/static_datamodel/static_record_list_rows.scxml`:
//! `check` accepts it, the Interpreter's lowering lowers it, Rust and C11
//! generate it, each holding the element as the machine's own record and each
//! append a copy of the record named, and every other generated lane refuses
//! it by name, naming the section that lands it lane by lane.
//! `scenarios/static_record_list_rows.json` replays it on each lane that
//! lowers it.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixture() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/static_datamodel/static_record_list_rows.scxml")
}

/// `sce-codegen --error-format=json <args> <path>`: whether it passed, and
/// what it printed.
fn run(args: &[&str], path: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// `generate -l <lane>` of the fixture: whether it passed, what it printed,
/// and every file it wrote, in the order of their names.
fn generate(lane: &str) -> (bool, String, String) {
    let out_dir = tempfile::tempdir().expect("an output directory");
    let out = out_dir.path().to_str().expect("a utf-8 path").to_string();
    let mut args = vec!["generate", "-l", lane, "-o", out.as_str()];
    if lane == "go" {
        args.extend(["--go-module-prefix", "example.test/generated"]);
    }
    let (ok, printed) = run(&args, &fixture());
    let mut files: Vec<PathBuf> = std::fs::read_dir(out_dir.path())
        .expect("read the output")
        .map(|entry| entry.expect("an output file").path())
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    let mut code = String::new();
    for path in files {
        code.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
    }
    (ok, printed, code)
}

/// The checker accepts the document, and the Interpreter's lowering replaces
/// its append by an assignment of the list written again with the record at
/// its end, a value the library never changes in place, so the list holds a
/// copy of what the record was.
#[test]
fn the_interpreter_lowers_a_list_of_records_that_hold_a_list() {
    let (ok, out) = run(&["check"], &fixture());
    assert!(ok, "check accepts the statechart:\n{out}");
    let path = fixture();
    let lowered =
        sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new())
            .unwrap_or_else(|refusal| {
                panic!("the Interpreter lowers a list of records that hold a list: {refusal:?}")
            });
    assert!(
        lowered.contains("$SceStatic.append(rows, 2, "),
        "the append is no assignment of the list written again:\n{lowered}"
    );
    let document = roxmltree::Document::parse(&lowered).expect("the lowered document is XML");
    for element in document.descendants().filter(|node| node.is_element()) {
        let name = element.tag_name();
        assert!(
            !(name.namespace() == Some("http://sce.dev/ext")
                && ["append", "clear"].contains(&name.name())),
            "<sce:{}> is left in the document the Interpreter runs:\n{lowered}",
            name.name()
        );
    }
}

/// Rust holds the list in the `BoundedList` of the machine's own record, and
/// an append pushes a clone of the record named, so the next write of the
/// record leaves the element as it was.
#[test]
fn rust_appends_a_copy_of_a_record_that_holds_a_list() {
    let (ok, out, code) = generate("rust");
    assert!(
        ok,
        "rust generates a list of records that hold a list:\n{out}"
    );
    assert!(
        code.contains("RowRecord, 2, "),
        "the list holds no record of the machine's own:\n{code}"
    );
    assert!(
        code.contains("row.clone()).is_ok()"),
        "the append pushes no copy of the record named:\n{code}"
    );
}

/// C11 holds the list in the machine's list layout over its own record, which
/// a host reads by value, and saves and reads back each element by the
/// functions of that record.
#[test]
fn c11_holds_a_list_of_records_that_hold_a_list_in_its_own_record() {
    let (ok, out, code) = generate("c11");
    assert!(
        ok,
        "c11 generates a list of records that hold a list:\n{out}"
    );
    for part in [
        "static_record_list_rows_record_row_list_2_t",
        "static_record_list_rows_record_row_t_saved_write(w, &",
        "static_record_list_rows_record_row_t_saved_read(item, element_what, at, &element, err)",
    ] {
        assert!(code.contains(part), "no `{part}` in:\n{code}");
    }
}

/// The C11 machine compiles optimized with every warning an error, as the
/// integration build compiles it (`sce_c_integration_static_scalars`). `stray`
/// reads the list of the row at index 2 of a list that holds two, which the
/// checked read refuses when the machine runs; the optimizer follows the
/// constant index into the arm that reads the element, and finds it outside
/// the array only where that arm's test leaves the index unbounded by the
/// capacity (`-Warray-bounds`). Red if the checked read of an element of a
/// list the machine holds tests the index against the length alone, which
/// nothing the compiler sees holds to the capacity.
#[test]
fn c11_machine_compiles_optimized_with_every_warning_an_error() {
    let Some(cc) = sce_build::toolchain::locate("gcc") else {
        sce_build::toolchain::skipped(
            "c11_machine_compiles_optimized_with_every_warning_an_error: gcc not on PATH",
        );
        return;
    };
    let out_dir = tempfile::tempdir().expect("an output directory");
    let out = out_dir.path().to_str().expect("a utf-8 path");
    let (ok, printed) = run(&["generate", "-l", "c11", "-o", out], &fixture());
    assert!(ok, "c11 generates the statechart:\n{printed}");
    let root = repo_root();
    let output = Command::new(&cc)
        .args([
            "-x",
            "c",
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Wpedantic",
            "-Werror",
            "-O2",
        ])
        .arg("-I")
        .arg(out_dir.path())
        .arg("-I")
        .arg(root.join("backends/c/runtime/include"))
        .arg("-I")
        .arg(root.join("backends/c/forge-runtime/include"))
        .arg(out_dir.path().join("static_record_list_rows_sm.c"))
        .args(["-c", "-o", "/dev/null"])
        .output()
        .expect("run the C compiler");
    assert!(
        output.status.success(),
        "the C11 machine does not compile optimized with every warning an error:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Every other generated lane refuses the variable by name, naming the
/// section that lands a list of such records lane by lane.
#[test]
fn every_other_lane_refuses_a_list_of_records_that_hold_a_list_by_name() {
    for &language in sce_build::generator::Language::ALL {
        let lane = language.canonical_name();
        if matches!(lane, "rust" | "c11") {
            continue;
        }
        let (ok, out, _) = generate(lane);
        assert!(
            !ok,
            "{lane} generates no list of records that hold a list yet:\n{out}"
        );
        assert!(
            out.contains("\"code\":\"generate/unsupported-feature\"")
                && out.contains("<data id=\\\"rows\\\">")
                && out.contains(&format!(
                    "has no {lane} lowering of a list of such records yet (docs/adr/0108, D13)"
                )),
            "{lane}:\n{out}"
        );
    }
}
