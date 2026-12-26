// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The coverage-guided fuzzer runs the code the product runs.
//!
//! Its crate (`backends/rust/assurance/fuzz`) is a workspace of its own, for a
//! sanitizer build, so cargo resolves it by itself. A lock file of its own was
//! tracked until 2026-12-25, and by then it had been behind the manifests for a
//! week: no build of the workspace reads it, and cargo mended it without a
//! word, to the versions the registry offered that day. So
//! `scripts/fuzz/run.sh` gives the crate the workspace's lock file and lets
//! cargo add to it, without the network, what only the fuzzer needs.
//!
//! The script is run here in a checkout of its own, with stand-ins for cargo
//! and cargo-fuzz: what is asked is which lock file the fuzzer is built from,
//! what the script does when cargo cannot answer or answers with other
//! versions, and what it makes of the words it is given. It took any word for a
//! target and built before it looked, so a mistyped option was a build of
//! minutes.

use sce_repository_tests as common;

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent")
        .to_path_buf()
}

/// One package of a lock file. A member of the workspace has no source there.
fn locked(name: &str, version: &str, of_the_registry: bool) -> String {
    let source = if of_the_registry {
        "source = \"registry+https://github.com/rust-lang/crates.io-index\"\n"
    } else {
        ""
    };
    format!("\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n{source}")
}

/// The lock file of the checkout's workspace: a member and two crates of the
/// registry, one of them at two versions.
fn workspace_lock() -> String {
    format!(
        "version = 4\n{}{}{}{}",
        locked("sce-rust-assurance", "0.0.0", false),
        locked("serde", "1.0.200", true),
        locked("syn", "1.0.109", true),
        locked("syn", "2.0.100", true),
    )
}

/// The manifest of the checkout's fuzzer: two targets, and names that are none.
const MANIFEST: &str = r#"[package]
name = "no-target-fuzz"

[[bin]]
name = "one_target"
path = "fuzz_targets/one_target.rs"

[[bin]]
name = "another"
path = "fuzz_targets/another.rs"

[[example]]
name = "no_target"
"#;

/// What one run of the script left.
struct FuzzRun {
    code: Option<i32>,
    stdout: String,
    stderr: String,
    /// The lock file the fuzzer's crate held when cargo was asked to resolve it.
    given: String,
    /// The lock file it held when the fuzzer was built, when it was.
    built_with: Option<String>,
    /// Each run of cargo: `CARGO_NET_OFFLINE`, then its words.
    cargo: Vec<String>,
    /// Whether the directory of what the fuzzer keeps was made.
    kept: bool,
}

/// Run the script with `words` on a checkout whose fuzzer holds the lock file
/// of an earlier day. The stand-in for cargo answers the resolution with
/// `status` and leaves `resolved` as the fuzzer's lock file.
fn run_the_fuzzer(words: &[&str], resolved: &str, status: i32) -> FuzzRun {
    let scratch = tempfile::tempdir().expect("scratch dir");
    let scratch = scratch.path();
    let checkout = scratch.join("checkout");
    let fuzz = checkout.join("backends/rust/assurance/fuzz");
    let shims = scratch.join("shims");
    for dir in [
        &checkout.join("scripts/fuzz"),
        &checkout.join("scripts/lib"),
        &fuzz,
        &shims,
    ] {
        std::fs::create_dir_all(dir).expect("create the checkout");
    }
    for file in [
        "rust-toolchain.toml",
        "scripts/fuzz/run.sh",
        "scripts/lib/rust_toolchains.sh",
    ] {
        std::fs::copy(repo_root().join(file), checkout.join(file)).expect("copy the script");
    }
    let lock = fuzz.join("Cargo.lock");
    let answer = scratch.join("resolved");
    for (path, text) in [
        (&checkout.join("Cargo.lock"), workspace_lock().as_str()),
        (&fuzz.join("Cargo.toml"), MANIFEST),
        (&lock, "version = 4\n# of an earlier day\n"),
        (&answer, resolved),
    ] {
        std::fs::write(path, text).expect("write the checkout");
    }
    let given = scratch.join("given");
    let built_with = scratch.join("built-with");
    let record = scratch.join("cargo-ran");
    common::executable::install_executable(&shims.join("cargo-fuzz"), "#!/bin/sh\nexit 0\n")
        .expect("install the stand-in for cargo-fuzz");
    common::executable::install_executable(
        &shims.join("cargo"),
        format!(
            "#!/bin/sh\n\
             echo \"offline=$CARGO_NET_OFFLINE $*\" >> '{record}'\n\
             for last; do :; done\n\
             case \"$*\" in\n\
             *' tree '*) cp '{lock}' '{given}'; cp '{answer}' '{lock}'; exit {status};;\n\
             'run '*) for name in one-target another; do\n\
             mkdir -p \"$last/$name\" && echo seed > \"$last/$name/a\"; done;;\n\
             *' fuzz run '*) cp '{lock}' '{built_with}';;\n\
             *) echo \"the stand-in for cargo does not know: $*\" >&2; exit 64;;\n\
             esac\n",
            record = record.display(),
            lock = lock.display(),
            given = given.display(),
            answer = answer.display(),
            built_with = built_with.display(),
        ),
    )
    .expect("install the stand-in for cargo");

    let kept = scratch.join("kept");
    let out = std::process::Command::new("bash")
        .arg(checkout.join("scripts/fuzz/run.sh"))
        .args(words)
        .env("SCE_FUZZ_HOME", &kept)
        .env_remove("CARGO_NET_OFFLINE")
        .env(
            "PATH",
            format!(
                "{}:{}",
                shims.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .output()
        .expect("bash runs the script");
    FuzzRun {
        code: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        given: std::fs::read_to_string(&given).unwrap_or_default(),
        built_with: std::fs::read_to_string(&built_with).ok(),
        cargo: std::fs::read_to_string(&record)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect(),
        kept: kept.exists(),
    }
}

/// The targets the fuzzer was run on, in order.
fn targets_run(run: &FuzzRun) -> Vec<&str> {
    run.cargo
        .iter()
        .filter_map(|words| words.split_once(" fuzz run "))
        .filter_map(|(_, words)| words.split(' ').next())
        .collect()
}

/// The fuzzer is built from the workspace's lock file and what cargo added to
/// it, whatever lock file the crate held before, and no step of it may ask the
/// registry. The crates that are the fuzzer's alone are named: nothing in the
/// tree pins them.
#[test]
fn the_fuzzer_is_built_from_the_workspaces_lock_file() {
    let resolved = workspace_lock() + &locked("libfuzzer-sys", "0.4.13", true);
    let run = run_the_fuzzer(&["--seconds", "7", "one-target"], &resolved, 0);
    assert_eq!(run.code, Some(0), "the fuzzer did not run:\n{}", run.stderr);
    assert_eq!(
        run.given,
        workspace_lock(),
        "cargo was not given the workspace's lock file to add to"
    );
    assert_eq!(
        run.built_with,
        Some(resolved),
        "the fuzzer was built from another lock file than the one that was compared"
    );
    let [resolution, seeds, fuzz] = run.cargo.as_slice() else {
        panic!("cargo ran other than three times: {:#?}", run.cargo);
    };
    assert!(
        resolution.contains(" tree --offline "),
        "the resolution may ask the registry: {resolution}"
    );
    assert!(
        seeds.contains(" run --locked "),
        "the seeds may move the workspace's lock file: {seeds}"
    );
    assert!(
        fuzz.starts_with("offline=true ") && fuzz.contains(" fuzz run one_target "),
        "the build of the fuzzer may ask the registry: {fuzz}"
    );
    assert!(
        fuzz.contains(" -max_total_time=7 "),
        "the fuzzer was not given its time: {fuzz}"
    );
    assert!(
        run.stdout.contains("  libfuzzer-sys 0.4.13\n") && !run.stdout.contains("  serde "),
        "the crates of the fuzzer alone are not what the run names:\n{}",
        run.stdout
    );
}

/// A fuzzer cargo cannot resolve on this machine, and one that resolves to
/// other versions than the workspace's, end the script with the reason: no
/// other resolution is tried, and nothing is run.
#[test]
fn a_fuzzer_that_does_not_resolve_to_the_workspaces_versions_is_not_run() {
    // The workspace has `syn` at two versions; a fuzzer that reaches one of them
    // has moved nothing.
    let without_syn_1 = locked("serde", "1.0.200", true) + &locked("syn", "2.0.100", true);
    for (case, resolved, status, said) in [
        (
            "the cache cannot answer",
            without_syn_1.clone(),
            101,
            "cannot resolve the fuzzer from the workspace's lock file",
        ),
        (
            "a crate of the workspace moved",
            without_syn_1.replace("1.0.200", "1.0.228"),
            0,
            "  serde 1.0.228\n",
        ),
    ] {
        let run = run_the_fuzzer(&[], &resolved, status);
        assert_eq!(
            run.code,
            Some(2),
            "{case}: the script ended otherwise than with `cannot be run`:\n{}",
            run.stderr
        );
        assert!(
            run.stderr.contains(said) && !run.stderr.contains("  syn "),
            "{case}: the refusal does not say what is wrong and only that:\n{}",
            run.stderr
        );
        assert_eq!(
            run.cargo.len(),
            1,
            "{case}: cargo was run again after the resolution that failed: {:#?}",
            run.cargo
        );
        assert_eq!(run.built_with, None, "{case}: the fuzzer was run");
    }
}

/// The targets are the binaries of the fuzzer's manifest: every one is run when
/// none is named, and one is named as the seeds call it or as its file is.
#[test]
fn the_targets_are_the_binaries_of_the_fuzzers_manifest() {
    let cases: [(&[&str], &[&str]); 4] = [
        (&[], &["one_target", "another"]),
        (&["another"], &["another"]),
        (&["one-target"], &["one_target"]),
        (&["one_target", "another"], &["one_target", "another"]),
    ];
    for (words, expected) in cases {
        let run = run_the_fuzzer(words, &workspace_lock(), 0);
        assert_eq!(run.code, Some(0), "{words:?} did not run:\n{}", run.stderr);
        assert_eq!(targets_run(&run), expected, "what {words:?} runs");
    }
}

/// A word the script does not know ends it before cargo is asked anything and
/// before anything is made, with the word and the targets there are. The word
/// after a good one is read as well, and so is the number `--seconds` takes: 0
/// is a run without an end to libFuzzer.
#[test]
fn a_word_that_is_no_target_is_refused_before_anything_is_built() {
    let cases: [(&[&str], &str); 7] = [
        (&["--help-none"], "'--help-none' is no target"),
        (&["one-targe"], "'one-targe' is no target"),
        (&["no-target"], "'no-target' is no target"),
        (&["another", ""], "'' is no target"),
        (&["--seconds"], "--seconds takes a whole number from 1"),
        (&["--seconds", "0"], "not '0'"),
        (&["--seconds", "another"], "not 'another'"),
    ];
    for (words, said) in cases {
        let run = run_the_fuzzer(words, &workspace_lock(), 0);
        assert_eq!(run.code, Some(2), "{words:?} was taken:\n{}", run.stdout);
        assert!(
            run.stderr.contains(said) && run.stderr.ends_with("  one-target\n  another\n"),
            "the refusal of {words:?} does not say what is wrong and what there is:\n{}",
            run.stderr
        );
        assert!(
            run.cargo.is_empty() && !run.kept,
            "{words:?} was refused after something was built or made: {:#?}",
            run.cargo
        );
    }
}

/// `--help` names the targets and runs nothing.
#[test]
fn the_help_names_the_targets_and_runs_nothing() {
    for word in ["--help", "-h"] {
        let run = run_the_fuzzer(&[word], &workspace_lock(), 0);
        assert_eq!(run.code, Some(0), "{word}:\n{}", run.stderr);
        assert!(
            run.stdout.starts_with("usage: scripts/fuzz/run.sh ")
                && run.stdout.ends_with("  one-target\n  another\n"),
            "{word} answers other than with the usage and the targets:\n{}",
            run.stdout
        );
        assert!(run.cargo.is_empty() && !run.kept, "{word} ran something");
    }
}
