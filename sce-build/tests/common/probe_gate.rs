// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A gate a test writes for itself, run as a gate runs with no runner around it.
//!
//! What the gate library (`scripts/gates/lib.sh`) does with a script's end is
//! seen where a script ends, so several suites write one of a few lines and run
//! it. The suites are run inside gates themselves, whose runner and lane say by
//! variables where a red one leaves its rerun, whether it is a landing and
//! whether it goes on past a failure. A probe that was handed those would answer
//! for the gate it runs in, so they are taken out here, in one place.

// Compiled into every suite that declares `common`, and used by a few.
#![allow(dead_code)]

use std::path::Path;
use std::process::Command;

/// The variables by which the runner or the lane of a gate tells the gate how it
/// is run.
const HANDED_TO_A_GATE: [&str; 8] = [
    "SCE_GATE_LANDING",
    "SCE_REQUIRE_TOOLS",
    "SCE_GATE_NO_FAIL_FAST",
    "SCE_GATE_REPRO_FILE",
    "SCE_GATE_BUILD_NOTE",
    "SCE_GATE_SKIP_NOTE",
    "SCE_GATE_USES",
    "GITHUB_STEP_SUMMARY",
];

/// What a probe gate ended with, and what it said.
pub struct Ended {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// A `bash` that is handed nothing of the gate this suite runs in.
pub fn bash() -> Command {
    let mut command = Command::new("bash");
    for name in HANDED_TO_A_GATE {
        command.env_remove(name);
    }
    command
}

/// Run `body` as the gate `probe`, with `env` set: a script `probe.sh` in `dir`
/// that sources the gate library on its line 2, so that the body starts on line
/// 3, run from the repository root.
pub fn run(dir: &Path, body: &str, env: &[(&str, &str)]) -> Ended {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory");
    let script = dir.join("probe.sh");
    std::fs::write(
        &script,
        format!(
            "#!/usr/bin/env bash\nsource '{}/scripts/gates/lib.sh'\n{body}",
            root.display()
        ),
    )
    .expect("write the probe gate");
    let out = bash()
        .arg(&script)
        .current_dir(root)
        .envs(env.iter().copied())
        .output()
        .expect("run the probe gate");
    Ended {
        code: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}
