// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The generator names no path of the machine that built it. Two gates hold the
// program to that with one function of the gate library
// (`sce_gate_generator_names_no_machine`, scripts/gates/lib.sh):
// `codegen-build`, of the program `cargo build` leaves, and `forge-goldens`, of
// the one `cargo test` builds beside its test. What the second rests on is held
// here, by a program built the same way:
//   * `cargo test` leaves the generator in the place the gates look for it;
//   * that program passes the check of the checkout in the profile `test`, whose
//     optimisation is not the one of `cargo build`;
//   * the check refuses what it is there to refuse, and calls a file it cannot
//     read no answer.
// That Cargo's home is in no byte of the program rests on the flags a gate maps
// it with, which this suite is run without, so the gates alone judge it.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

/// What a probe gate ended with.
struct Ended {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Run `body` as a gate that sources the gate library, with Cargo's home mapped
/// from `home`, and with none of the variables by which a run of this suite
/// inside a gate would answer for the gate it probes.
fn run_probe_gate(dir: &Path, home: &Path, body: &str) -> Ended {
    let root = repo_root();
    let script = dir.join("probe.sh");
    std::fs::write(
        &script,
        format!("source '{}/scripts/gates/lib.sh'\n{body}", root.display()),
    )
    .expect("write the probe gate");
    let mut command = Command::new("bash");
    for name in [
        "SCE_GATE_LANDING",
        "SCE_REQUIRE_TOOLS",
        "SCE_GATE_REPRO_FILE",
        "SCE_GATE_BUILD_NOTE",
        "SCE_GATE_SKIP_NOTE",
        "GITHUB_STEP_SUMMARY",
    ] {
        command.env_remove(name);
    }
    let out = command
        .arg(&script)
        .current_dir(&root)
        .env("SCE_CARGO_HOME_MAPPED", home)
        .output()
        .expect("run the probe gate");
    Ended {
        code: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// The status a probe ends with when the check let it go on.
const WENT_ON: i32 = 9;

/// The generator `cargo test` builds for a test is in the place the gates look
/// for the one a build left, so a gate that ran a test finds what it built.
#[test]
fn a_test_build_leaves_the_generator_where_the_gates_look() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ended = run_probe_gate(
        dir.path(),
        dir.path(),
        "source \"$SCE_REPO_ROOT/scripts/lib/sce_codegen.sh\"\n\
         sce_codegen_built \"$SCE_REPO_ROOT\"\n",
    );
    assert_eq!(ended.code, Some(0), "none was found:\n{}", ended.stderr);
    let found = Path::new(ended.stdout.trim());
    let built = Path::new(env!("CARGO_BIN_EXE_sce-codegen"));
    let read = |path: &Path| std::fs::read(path).expect("read the generator");
    assert!(
        read(found) == read(built),
        "the gates look at {}, which is not the generator cargo built for this test, {}",
        found.display(),
        built.display()
    );
}

/// The program of a test build passes the check a gate asks of it.
#[test]
fn the_generator_of_a_test_build_names_no_checkout() {
    let dir = tempfile::tempdir().expect("tempdir");
    let ended = run_probe_gate(
        dir.path(),
        &dir.path().join("cargo-home"),
        &format!("sce_gate_generator_names_no_machine\nexit {WENT_ON}\n"),
    );
    assert_eq!(
        ended.code,
        Some(WENT_ON),
        "the generator of a test build names a path of this machine:\n{}",
        ended.stderr
    );
}

/// `program` with a section `section` that holds `text`, written to `to`.
fn with_section(program: &Path, section: &str, text: &str, to: &Path) {
    let held = to.with_extension("text");
    std::fs::write(&held, text).expect("write the section");
    let status = Command::new("objcopy")
        .arg("--add-section")
        .arg(format!("{section}={}", held.display()))
        .arg(program)
        .arg(to)
        .status()
        .expect("objcopy runs");
    assert!(status.success(), "objcopy added no {section}");
}

/// A program that names Cargo's home anywhere is refused, and one that names
/// the checkout outside its debug info; one that names it there passes. A file
/// the check cannot read, and a build Cargo's home was not mapped for, are told
/// from both.
#[test]
fn the_check_refuses_a_program_that_names_its_machine() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("cargo-home");
    // An ELF file that names neither path: the shell that runs the check.
    let shell = Command::new("bash")
        .args(["-c", "type -P bash"])
        .output()
        .expect("bash says where it is");
    let shell = PathBuf::from(String::from_utf8_lossy(&shell.stdout).trim());
    let crate_source = format!("{}/registry/src/a-1.0.0/src/lib.rs", home.display());
    let own_source = format!("{}/sce-build/src/lib.rs", repo_root().display());
    for (what, section, text, wanted, said) in [
        ("neither", ".probe", "sce-build/src/lib.rs", WENT_ON, ""),
        (
            "the checkout in its debug info",
            ".debug_probe",
            own_source.as_str(),
            WENT_ON,
            "",
        ),
        (
            "the checkout",
            ".probe",
            own_source.as_str(),
            1,
            "names the checkout",
        ),
        (
            "Cargo's home in its debug info",
            ".debug_probe",
            crate_source.as_str(),
            1,
            "names Cargo's home",
        ),
        (
            "Cargo's home",
            ".probe",
            crate_source.as_str(),
            1,
            "names Cargo's home",
        ),
    ] {
        let program = dir.path().join("program");
        with_section(&shell, section, text, &program);
        let ended = run_probe_gate(
            dir.path(),
            &home,
            &format!(
                "sce_gate_generator_names_no_machine '{}'\nexit {WENT_ON}\n",
                program.display()
            ),
        );
        assert_eq!(
            ended.code,
            Some(wanted),
            "a program that names {what} ended the check otherwise:\n{}",
            ended.stderr
        );
        assert!(
            ended.stderr.contains(said),
            "the refusal of a program that names {what} does not say {said:?}:\n{}",
            ended.stderr
        );
    }

    let no_program = dir.path().join("text");
    std::fs::write(&no_program, "no program\n").expect("write a file that is no program");
    let unread = run_probe_gate(
        dir.path(),
        &home,
        &format!(
            "sce_gate_generator_names_no_machine '{}'\nexit {WENT_ON}\n",
            no_program.display()
        ),
    );
    assert_eq!(
        unread.code,
        Some(3),
        "a file that is no program was judged:\n{}",
        unread.stderr
    );

    let unmapped = run_probe_gate(
        dir.path(),
        &home,
        &format!(
            "SCE_CARGO_HOME_MAPPED=\nsce_gate_generator_names_no_machine '{}'\nexit {WENT_ON}\n",
            shell.display()
        ),
    );
    assert!(
        unmapped.code == Some(1) && unmapped.stderr.contains("was not mapped"),
        "a build Cargo's home was not mapped for ended {:?}:\n{}",
        unmapped.code,
        unmapped.stderr
    );
}
