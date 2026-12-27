// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The standard shared list is not built for bare metal (docs/adr/0076, the
//! amendment of 2026-12-09, sixth; docs/adr/0046, section 6). The list tells
//! its parent through `<send targetexpr>` chosen among a declared set
//! (docs/adr/0005, decision 3), which the no_std runtime has no routing for, so
//! the command that generates it with `--no-std` refuses it there, at the
//! document's first computed target, before the generator reads its internal
//! queue, and writes no machine. That queue has no proven depth either: what
//! one close leads to is past the 65535 events a bare-metal queue counts
//! (`a_peer_macrostep_is_held_to_a_budget_of_its_limits.rs`). The refusal of a
//! queue with no depth is held on a document that has no other bare-metal
//! fault (`a_bare_metal_build_with_no_proven_queue_depth_is_refused.rs`). The
//! list's hosted build is generated as every standard statechart is
//! (`a_standard_document_is_imported_by_name.rs`,
//! `every_standard_statechart_generates_by_its_name_on_every_backend`).

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Refused under `--no-std` for its computed target, by the code of a
/// construct with no lowering there and a message that names the
/// `targetexpr`, and no machine written. Turns red when the no_std check of
/// the command stops refusing a `<send>` with a declared target set
/// (`validate_no_std_compatibility` in `sce-build/crates/emit/src/lib.rs`, docs/adr/0005,
/// decision 3), and when the list stops writing one: the list is then refused
/// for its internal queue, which docs/adr/0076 and this test say then.
#[test]
fn a_bare_metal_build_of_the_shared_list_is_refused_for_its_computed_target() {
    let out = tempfile::tempdir().expect("tempdir");
    let run = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--error-format=json")
        .args([
            "generate",
            "sce:std/shared/record_list.scxml",
            "-l",
            "rust",
            "--no-std",
            "-o",
        ])
        .arg(out.path())
        .arg("--no-format")
        .current_dir(repo_root())
        .output()
        .expect("sce-codegen runs");
    let said =
        String::from_utf8_lossy(&run.stderr).into_owned() + &String::from_utf8_lossy(&run.stdout);
    assert!(
        !run.status.success(),
        "a bare-metal build of the list is refused:\n{said}"
    );
    assert!(
        said.contains("\"code\":\"generate/unsupported-feature\""),
        "the refusal is the code of a construct with no no_std lowering:\n{said}"
    );
    assert!(
        said.contains("with a targetexpr has no Rust no_std lowering"),
        "the refusal names the computed target:\n{said}"
    );
    assert!(
        !said.contains("codegen/no-std-internal-queue-unbounded"),
        "the computed target is refused before the internal queue is read:\n{said}"
    );
    let written: Vec<String> = std::fs::read_dir(out.path())
        .expect("output dir")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !written.iter().any(|name| name.ends_with(".rs")),
        "a refused build writes no machine: {written:?}"
    );
}
