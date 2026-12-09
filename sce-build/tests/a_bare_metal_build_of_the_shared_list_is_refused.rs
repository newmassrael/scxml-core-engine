// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The standard shared list is not built for bare metal (docs/adr/0076, the
//! amendment of 2026-12-09, sixth; docs/adr/0046, section 6). A bare-metal
//! Rust machine's internal queue holds only the depth its generator proves, and
//! the list's is not proven: a close queues a take for each operation of the
//! change, and each take can lead to the telling of every register the change
//! moved, a message to the parent for each value, so what one close leads to
//! multiplies past the 65535 events such a queue counts. The command that
//! generates the list with `--no-std` refuses it by the code of an internal
//! queue with no depth, naming that count, and writes no machine. Its hosted
//! build, whose queue grows, is generated as every standard statechart is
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

/// Refused under `--no-std` for its internal queue, with the count past what a
/// queue counts as the reason, and no machine written. Turns red when the
/// generator builds a bare-metal machine whose internal queue it proved no
/// depth for (`sce-build/src/generator.rs`, the refusal after
/// `InternalQueueBound::of`), and when the list's queue is bounded: generate
/// it for bare metal then, and say so in docs/adr/0076.
#[test]
fn a_bare_metal_build_of_the_shared_list_is_refused_for_its_internal_queue() {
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
        said.contains("\"code\":\"codegen/no-std-internal-queue-unbounded\""),
        "the refusal is the code of an internal queue with no depth:\n{said}"
    );
    assert!(
        said.contains("more than a queue counts (65535)"),
        "the refusal names the count past what a queue counts:\n{said}"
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
