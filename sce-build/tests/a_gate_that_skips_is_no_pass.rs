// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A gate that ends 0 before its last line has judged what it was asked for, or
// was kept from it by a tool, a host or a variable, and only the first is a
// pass. `scripts/gates/lib.sh` has one function for each ("A gate that ends
// early says which of two ends it is"), and the self-test of
// tools/git-hooks/gate_registry.py holds every gate script to them by reading
// it. What is held here is what the two do when they run:
//   * a missing tool ends the gate itself, with the status its run asks for,
//     so no caller writes an end of its own after it;
//   * what the tree answers is a pass in a landing too;
//   * `web-vendor-licenses`, which passed where nothing is vendored without
//     reading the registry or the pages, reads both.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

/// A command run with none of the variables by which a run of this suite inside
/// a gate would answer for the gate it probes.
fn bash() -> Command {
    let mut command = Command::new("bash");
    for name in [
        "SCE_GATE_LANDING",
        "SCE_REQUIRE_TOOLS",
        "SCE_GATE_REPRO_FILE",
        "SCE_GATE_BUILD_NOTE",
        "GITHUB_STEP_SUMMARY",
    ] {
        command.env_remove(name);
    }
    command
}

/// Run `body` as the gate `probe`, a script in `dir` that sources the gate
/// library, with `env` set: its status and its stderr.
fn run_probe_gate(dir: &Path, body: &str, env: &[(&str, &str)]) -> (Option<i32>, String) {
    let root = repo_root();
    let script = dir.join("probe.sh");
    std::fs::write(
        &script,
        format!("source '{}/scripts/gates/lib.sh'\n{body}", root.display()),
    )
    .expect("write the probe gate");
    let out = bash()
        .arg(&script)
        .current_dir(&root)
        .envs(env.iter().copied())
        .output()
        .expect("run the probe gate");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The status a probe ends with when the library let it go on.
const WENT_ON: i32 = 9;

/// A tool that is not here ends the gate where it is asked for: 0 with the
/// reason said, 3 in a landing, 1 where the lane says the tool is there. A tool
/// that is here ends nothing.
#[test]
fn a_missing_tool_ends_the_gate_itself() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = format!("sce_gate_requires_tool no-such-tool-qq some-package\nexit {WENT_ON}\n");
    for (env, wanted, said) in [
        (
            &[][..],
            0,
            "SKIP gate[probe]: no-such-tool-qq is not on PATH",
        ),
        (
            &[("SCE_GATE_LANDING", "1")][..],
            3,
            "where a skip is not a pass",
        ),
        (
            &[("SCE_REQUIRE_TOOLS", "1")][..],
            1,
            "SCE_REQUIRE_TOOLS is set",
        ),
        // The landing first: a machine without the tool is not the tree's fault.
        (
            &[("SCE_GATE_LANDING", "1"), ("SCE_REQUIRE_TOOLS", "1")][..],
            3,
            "where a skip is not a pass",
        ),
    ] {
        let (code, stderr) = run_probe_gate(dir.path(), &missing, env);
        assert_eq!(
            code,
            Some(wanted),
            "a missing tool ended the gate otherwise with {env:?}:\n{stderr}"
        );
        assert!(
            stderr.contains(said) && stderr.contains("some-package"),
            "with {env:?} the end does not say {said:?} and what to install:\n{stderr}"
        );
    }
    let here = format!("sce_gate_requires_tool bash some-package\nexit {WENT_ON}\n");
    let (code, stderr) = run_probe_gate(dir.path(), &here, &[]);
    assert_eq!(
        code,
        Some(WENT_ON),
        "a tool that is here ended the gate:\n{stderr}"
    );
}

/// What the tree answers ends a gate 0, said, in a landing as anywhere.
#[test]
fn what_the_tree_answers_is_a_pass_in_a_landing_too() {
    let dir = tempfile::tempdir().expect("tempdir");
    let body = format!("sce_gate_judged \"the shard holds no test\"\nexit {WENT_ON}\n");
    for env in [&[][..], &[("SCE_GATE_LANDING", "1")][..]] {
        let (code, stderr) = run_probe_gate(dir.path(), &body, env);
        assert_eq!(code, Some(0), "it did not end 0 with {env:?}:\n{stderr}");
        assert!(
            stderr.contains("the shard holds no test") && !stderr.contains("SKIP"),
            "the end is not said, or is said as a skip:\n{stderr}"
        );
    }
}

/// `web-vendor-licenses` over a checkout that vendors nothing still holds the
/// registry and the pages to it: a registry that names a library which is gone
/// is refused, a page that loads a script from another origin is refused, and
/// neither passes.
#[test]
fn the_vendor_gate_judges_a_tree_that_vendors_nothing() {
    let root = repo_root();
    let run = |registry: &str, page: &str, vendor: bool| {
        let dir = tempfile::tempdir().expect("tempdir");
        let status = Command::new("git")
            .args(["init", "-q"])
            .current_dir(dir.path())
            .status()
            .expect("git runs");
        assert!(status.success(), "git init failed");
        std::os::unix::fs::symlink(root.join("scripts"), dir.path().join("scripts"))
            .expect("link the scripts");
        std::fs::write(dir.path().join("LICENSE-THIRD-PARTY.md"), registry)
            .expect("write the registry");
        let web = dir.path().join("web/visualizer");
        std::fs::create_dir_all(&web).expect("make the page's directory");
        std::fs::write(web.join("index.html"), page).expect("write the page");
        if vendor {
            std::fs::create_dir(web.join("vendor")).expect("make the vendor directory");
        }
        let out = bash()
            .arg("scripts/gates/web-vendor-licenses.sh")
            .current_dir(dir.path())
            .output()
            .expect("run the gate");
        (
            out.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };
    let plain = "<script src=\"app.js\"></script>\n";

    let (code, said) = run("nothing is vendored\n", plain, false);
    assert_eq!(code, Some(0), "a tree with nothing to register:\n{said}");
    assert!(
        said.contains("OK") && said.contains("0 vendored libraries"),
        "the pass does not say it found nothing vendored:\n{said}"
    );

    let (code, said) = run("web/visualizer/vendor/gone/ is ISC\n", plain, false);
    assert_eq!(
        code,
        Some(1),
        "a registry of a library that is gone:\n{said}"
    );
    assert!(
        said.contains("points at web/visualizer/vendor/gone"),
        "the refusal does not name the library:\n{said}"
    );

    let remote = "<script src=\"https://cdn.example/x.js\"></script>\n";
    let (code, said) = run("nothing is vendored\n", remote, false);
    assert_eq!(code, Some(1), "a page that loads another origin's:\n{said}");
    assert!(
        said.contains("https://cdn.example/x.js"),
        "the refusal does not name the script:\n{said}"
    );

    let (code, said) = run("nothing is vendored\n", plain, true);
    assert_eq!(code, Some(1), "an empty vendor directory:\n{said}");
    assert!(
        said.contains("holds no library directory"),
        "the refusal does not say the directory is empty:\n{said}"
    );
}
