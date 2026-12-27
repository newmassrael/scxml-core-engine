// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a line of commits owes before it is submitted is read of what it changes, by
// `scripts/lib/owed_checks.py`. While the list was kept by hand, unit tests that no run had ever
// started and crates that no lint had read were handed on as judged.
//
// The program's own cases hold both of its halves: what a changed source, test file, shared module,
// fixture and vanished file owes, and which run answers a check. A run answers only for content it
// was shown to have judged, only where it asked for at least the check, and only where the check
// ran: a filter that matched nothing, a program that never ended, an edit beside the commit and a
// change of what the check reads each leave it without an answer.

use sce_repository_tests as common;

use std::process::Command;

use common::repository;

const PROGRAM: &str = "scripts/lib/owed_checks.py";

#[test]
fn the_program_passes_its_own_cases() {
    let out = Command::new("python3")
        .args(["-I", "-B", PROGRAM, "--self-test"])
        .current_dir(repository::root())
        .output()
        .expect("python3 runs the program");
    assert!(
        out.status.success(),
        "{PROGRAM} --self-test failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("self-test passed"),
        "{PROGRAM} --self-test says nothing of its cases"
    );
}
