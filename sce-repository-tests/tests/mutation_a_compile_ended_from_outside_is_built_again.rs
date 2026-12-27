// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A compile that a signal from outside ended has judged no mutant.
//
// A runner that is short of memory kills the largest process it has, and where
// a round compiles two large crates at once that is a compiler. `scripts/mutate`
// read the build that failed for it as a mutant the compiler refuses:
// "INCONCLUSIVE, mutated tree does not compile", with no line of a compiler to
// say why. Where it happened to the first build the round ended before its
// first case. Between 2026-12-16 and 2026-12-27 the lane said the first of nine
// cases and the second of 17 jobs, and in every one of the 17 the same command
// built on its second run.
//
// A round now makes such a build again with one compile at a time, which is what
// the machine has room for, and a compile that is ended even then is said to be
// that. The real harness is run over a crate whose compiler wrapper ends its own
// compile, as the kernel does.

use std::ffi::OsStr;
use std::process::Command;

use sce_gen_toolchain::toolchain;
use sce_repository_tests::mutation_probe::{account_after, verdict_of, Probe};
use sce_repository_tests::repository::root;

// ── What a build's log says of it ──────────────────────────────────

/// What the harness reads in `log`: the signal that ended a compile, or nothing.
fn killed(log: &str) -> String {
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join("build.log");
    std::fs::write(&path, log).expect("written");
    let out = Command::new("bash")
        .args([
            "-c",
            "source scripts/lib/mutation_build_refusal.sh && mutation_build_killed <\"$1\"",
            "bash",
        ])
        .arg(&path)
        .current_dir(root())
        .output()
        .expect("bash runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn every_program_that_waits_for_a_compiler_is_read_for_the_signal_that_ended_it() {
    for (log, signal) in [
        (
            "error: could not compile `big` (lib)\n\nCaused by:\n  process didn't exit \
             successfully: `rustc --crate-name big` (signal: 9, SIGKILL: kill)\n",
            "signal 9 (KILL)",
        ),
        (
            "sccache: Compiler killed by signal 9\nerror: could not compile `big` (lib)\n",
            "signal 9 (KILL)",
        ),
        (
            "sccache: Compile terminated by signal 15\nerror: could not compile `big` (lib)\n",
            "signal 15 (TERM)",
        ),
        (
            "error: linking with `cc` failed: signal: 9 (SIGKILL)\n",
            "signal 9 (KILL)",
        ),
        (
            "collect2: fatal error: ld terminated with signal 9 [Killed]\n",
            "signal 9 (KILL)",
        ),
        (
            "c++: fatal error: Killed signal terminated program cc1plus\n",
            "signal 9 (KILL)",
        ),
        (
            "clang++: error: unable to execute command: Killed\n",
            "signal 9 (KILL)",
        ),
    ] {
        assert_eq!(killed(log), signal, "{log}");
    }
}

#[test]
fn a_compiler_that_judged_the_code_was_not_ended_from_outside() {
    for log in [
        "",
        "error[E0308]: mismatched types\n --> src/lib.rs:2:5\n\
         error: could not compile `small` (lib) due to 1 previous error\n",
        // A compiler that aborts, and one that reads where it may not, do so for
        // what they compiled.
        "error: could not compile `small` (lib)\n\nCaused by:\n  process didn't exit \
         successfully: `rustc` (signal: 6, SIGABRT: process abort signal)\n",
        "  process didn't exit successfully: `rustc` (signal: 11, SIGSEGV: invalid memory reference)\n",
        // A source the compiler quotes.
        "error: unused variable: `said`\n --> src/lib.rs:12:9\n   |\n\
         12 |     let said = \"(signal: 9, SIGKILL: kill)\";\n   |         ^^^^\n",
    ] {
        assert_eq!(killed(log), "", "{log}");
    }
}

// ── What a round makes of it ───────────────────────────────────────

const MANIFEST: &str = "[package]\n\
     name = \"killprobe\"\n\
     version = \"0.0.0\"\n\
     edition = \"2021\"\n\n\
     [workspace]\n";

const LIB: &str = "pub fn value() -> u32 {\n    1\n}\n";

const ORACLE: &str =
    "#[test]\nfn the_value_is_one() {\n    assert_eq!(killprobe::value(), 1);\n}\n";

/// A compiler wrapper that ends the compile of the probe's library with the
/// signal the kernel sends: wherever cargo was not told to run one job, and
/// whatever it was told where the source says `never`.
const WRAPPER: &str = r#"#!/bin/sh
case " $* " in
    *" --crate-name killprobe "*)
        if [ "${CARGO_BUILD_JOBS:-}" != 1 ] || grep -q never "$(dirname "$0")/src/lib.rs"; then
            kill -9 $$
        fi
        ;;
esac
exec "$@"
"#;

#[test]
fn a_build_that_was_killed_is_made_again_and_judged_by_what_it_built() {
    if toolchain::require_or_skip("kill", "end a compile from outside").is_none() {
        return;
    }
    let p = Probe::new(
        "killed-compile",
        &[
            ("Cargo.toml", MANIFEST),
            ("src/lib.rs", LIB),
            ("tests/oracle.rs", ORACLE),
            ("wrapper.sh", WRAPPER),
        ],
    );
    let wrapper = p.root().join("wrapper.sh");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755))
            .expect("executable");
    }

    let judged = "the subject answers another value";
    let ended = "the subject no machine has room for";
    let casefile = format!(
        "mutation_tests --manifest-path {} --test oracle\n\
         mutation_targets {}\n\
         mutation_oracles {}\n\n{}{}",
        p.path("Cargo.toml"),
        p.path("src/lib.rs"),
        p.path("tests/oracle.rs"),
        p.case(judged, "src/lib.rs", "    1\n}", "    2\n}"),
        p.case(ended, "src/lib.rs", "    1\n}", "    2 // never\n}"),
    );
    let round = p.round_given(
        &casefile,
        &[
            ("RUSTC_WRAPPER", wrapper.as_os_str()),
            ("CARGO_BUILD_JOBS", OsStr::new("4")),
        ],
    );

    assert!(
        round.contains("baseline: 1 tests, 0 failing"),
        "the round did not outlive the first compile that was killed:\n{round}"
    );
    assert_eq!(
        round
            .matches("a compile was ended by signal 9 (KILL) from outside, so the build is made")
            .count(),
        1,
        "the round is to be told once, and to compile one thing at a time from there on:\n{round}"
    );
    assert!(
        verdict_of(&round, judged).starts_with("CAUGHT"),
        "a mutant that compiles was not judged:\n{round}"
    );
    assert!(
        verdict_of(&round, ended).starts_with("INCONCLUSIVE"),
        "nothing judged this mutant:\n{round}"
    );
    let account = account_after(&round, ended);
    assert!(
        account.contains("ended by signal 9 (KILL) from outside, with no other beside it")
            && !account.contains("does not compile"),
        "the verdict says the compiler refused a mutant it never judged:\n{round}"
    );
}
