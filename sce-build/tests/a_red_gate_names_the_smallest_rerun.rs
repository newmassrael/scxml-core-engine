// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A red gate ends with the smallest command that reproduces each thing it
// found, under one heading, and a hosted lane's step summary carries the same.
//
// Until 2026-11-25 a red gate said "run just this one with: scripts/gate
// <slug>", which builds and runs the whole gate or shard again: job
// 138951650414 failed one test of the workspace suite and was told to run 1363
// seconds of it. `scripts/lib/repro.py` reads what failed from each runner's
// own report, and `sce_gate_tested` in scripts/gates/lib.sh hands it the report
// when a command a gate runs fails.
//
// What is held here:
//   * the reader's own cases, on output recorded from real red jobs
//     (`sce-build/tests/fixtures/gate_repro/`), one runner each;
//   * a gate that fails ends with the heading and the one test, through the
//     library a gate sources, with a stand-in cargo printing a recorded log;
//   * the runner prints the heading on a red gate and writes the step summary
//     where a hosted lane names one;
//   * the mutation harness runs the one case it is asked for;
//   * a gate that ends red with no verdict of its own is not silent: the gate
//     library says the command it ended on, the runner says the status, the
//     signal and the build that was running, and the start of a
//     ThreadSanitizer program says why it cannot run where it cannot read the
//     kernel's randomisation (the five silent jobs of 2026-12-20).

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

const READER: &str = "scripts/lib/repro.py";
const FIXTURES: &str = "sce-build/tests/fixtures/gate_repro";
const HEADING_OF_PROBE: &str = "==> reproduce gate[probe]";

/// The reader's cases: cargo's libtest list and its selector, a build that did
/// not compile, ctest's record of what failed and its closure, ninja's failed
/// edge, go's events, pytest's and Gradle's and swift's reports, the W3C
/// runner's report, the mutation harness's verdicts and a regeneration's
/// changed files.
#[test]
fn the_rerun_reader_passes_its_own_cases() {
    let out = Command::new("python3")
        .arg(READER)
        .arg("--self-test")
        .arg(FIXTURES)
        .current_dir(repo_root())
        .output()
        .expect("python3 runs the reader");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{READER} --self-test failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains("checks passed"),
        "{READER} --self-test said nothing about its checks, so it may have run none:\n{stdout}"
    );
}

/// A gate that fails ends with the heading and the command that runs the one
/// test that failed, and the command keeps the run's features and drops the
/// selection that ran the rest.
///
/// The library a gate sources is sourced as a gate does, with no runner around
/// it, so it keeps the commands itself and prints them as the script ends red.
/// A stand-in cargo prints the log of job 138951650414 (one shard of the
/// workspace suite, one failing test) and fails as cargo did, and answers no
/// metadata, so the run's features are kept as given.
#[test]
fn a_failing_gate_ends_with_the_heading_and_the_one_test() {
    let root = repo_root();
    let dir = tempfile::tempdir().expect("tempdir");
    let stub = dir.path().join("cargo");
    let fixture = root.join(FIXTURES).join("cargo_test_workspace_shard.txt");
    let body = format!(
        "#!/usr/bin/env bash\n\
         if [ \"$1\" = metadata ]; then exit 1; fi\n\
         sed -E 's/^[0-9]{{4}}-[0-9]{{2}}-[0-9]{{2}}T[0-9:.]+Z ?//' '{}'\n\
         exit 101\n",
        fixture.display()
    );
    common::executable::install_executable(&stub, body).expect("install stub cargo");

    // `lib.sh` turns on `set -e` and names the slug after the script that
    // sourced it, so the slug is set after the source; the gate's verdict is
    // the `sce_gate_fail` a gate writes after the command.
    let script = format!(
        "source '{}/scripts/gates/lib.sh'\n\
         SCE_GATE_SLUG=probe\n\
         PATH='{}':$PATH\n\
         sce_gate_tested -- cargo test --workspace --features cli --no-fail-fast \\\n\
             || sce_gate_fail \"the workspace suite\"\n",
        root.display(),
        dir.path().display()
    );
    let out = Command::new("bash")
        .arg("-c")
        .arg(&script)
        .current_dir(&root)
        .env_remove("SCE_GATE_REPRO_FILE")
        .env_remove("GITHUB_STEP_SUMMARY")
        .output()
        .expect("run a failing gate under a stub cargo");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert!(
        !out.status.success(),
        "the gate passed over a cargo that failed:\n{stdout}\n{stderr}"
    );
    assert!(
        stdout.contains("every_ledger_binding_names_what_its_file_holds ... FAILED"),
        "the suite's own output no longer reaches the gate's log as it runs:\n{stdout}"
    );
    let heading = stderr
        .find(HEADING_OF_PROBE)
        .unwrap_or_else(|| panic!("a red gate did not end with the heading:\n{stderr}"));
    let after = &stderr[heading..];
    let command = "cargo test --features cli -p sce-build --test \
                   every_ledger_binding_names_what_its_file_holds -- \
                   every_ledger_binding_names_what_its_file_holds --exact";
    assert!(
        after.contains(command),
        "the heading does not name the one test that failed with the run's features:\n{after}"
    );
    assert!(
        !after.contains("--workspace"),
        "the command still runs the whole workspace suite:\n{after}"
    );
}

/// The runner prints the heading for a red gate, hands it the whole gate (the
/// shard a lane ran by its variable included), writes the step summary when a
/// hosted lane names one, and prints nothing for a gate that could not run.
#[test]
fn the_runner_ends_a_red_gate_with_the_heading_and_the_summary() {
    let root = repo_root();
    let runner = std::fs::read_to_string(root.join("scripts/gate")).expect("read scripts/gate");
    let code: String = runner
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        code.contains("if (( rc != 3 )); then\n            gate_repro_report \"$slug\""),
        "scripts/gate no longer reports the commands that reproduce a red gate, \
         or reports them for a gate that could not run"
    );
    assert!(
        code.contains("export SCE_GATE_REPRO_FILE=\"$GATE_REPRO_DIR/$slug.jsonl\""),
        "scripts/gate no longer hands each gate a file of its own for its commands"
    );
    assert!(
        code.contains("args+=(--summary \"$GITHUB_STEP_SUMMARY\")"),
        "scripts/gate no longer adds the commands to a hosted lane's step summary"
    );

    let dir = tempfile::tempdir().expect("tempdir");
    let recorded = dir.path().join("probe.jsonl");
    std::fs::write(
        &recorded,
        "{\"builds\": \"b\", \"command\": \"cargo test -p x --test y -- z --exact\", \"what\": \"z\"}\n",
    )
    .expect("write a recorded command");
    let summary = dir.path().join("summary.md");
    let out = Command::new("python3")
        .arg(READER)
        .args(["report", "--slug", "probe", "--file"])
        .arg(recorded.as_os_str())
        .args(["--fallback", "scripts/gate --shard 2/4 probe", "--summary"])
        .arg(&summary)
        .current_dir(&root)
        .output()
        .expect("python3 runs the reader");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the report failed:\n{stderr}");
    assert!(
        stderr.contains(HEADING_OF_PROBE)
            && stderr.contains("cargo test -p x --test y -- z --exact")
            && stderr
                .trim_end()
                .ends_with("scripts/gate --shard 2/4 probe"),
        "the report is not the heading, the command and the whole gate last:\n{stderr}"
    );
    let written = std::fs::read_to_string(summary.as_path()).expect("the step summary was written");
    assert!(
        written.contains("cargo test -p x --test y -- z --exact")
            && written.contains("scripts/gate --shard 2/4 probe"),
        "the step summary does not carry the command and the whole gate:\n{written}"
    );
}

/// `scripts/mutate --case` runs one case, named by its label or its place, and
/// refuses a case the casefile does not hold and a case inside a shard.
/// `--check` builds nothing and edits copies, so this asks no build.
#[test]
fn the_mutation_harness_runs_the_one_case_it_is_asked_for() {
    let root = repo_root();
    let casefile = "sce-build/tests/mutations/an_unknown_gate_slug_is_not_a_pass.cases";
    let second = "the resolver refuses without saying which slug it did not know";
    let first = "the resolver's refusal is swallowed and the empty order exits 0";
    let run = |args: &[&str]| {
        Command::new(root.join("scripts/mutate"))
            .args(args)
            .current_dir(&root)
            .output()
            .expect("scripts/mutate runs")
    };
    for selector in ["2", second] {
        let out = run(&["--check", "--case", selector, casefile]);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "--case {selector} did not check its case:\n{stdout}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let applied: Vec<&str> = stdout
            .lines()
            .filter(|l| l.starts_with("applies"))
            .collect();
        assert_eq!(
            applied.len(),
            1,
            "--case {selector} checked {} case(s), not the one it named:\n{stdout}",
            applied.len()
        );
        assert!(
            applied[0].contains(second) && !stdout.contains(first),
            "--case {selector} checked another case than the second:\n{stdout}"
        );
    }
    for args in [
        ["--check", "--case", "3", casefile],
        ["--check", "--case", "a label no case carries", casefile],
    ] {
        let out = run(&args);
        assert_eq!(
            out.status.code(),
            Some(2),
            "scripts/mutate {args:?} was not refused as a caller's error:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let out = run(&["--check", "--case", "1", "--shard", "1/2", casefile]);
    assert_eq!(
        out.status.code(),
        Some(2),
        "--case inside a shard was not refused:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Run `body` as the gate `probe`: a script `probe.sh` in `dir` that sources
/// the gate library on its line 2, so the body starts on line 3, run from the
/// repository root with no runner around it. Its status and its stderr.
fn run_probe_gate(dir: &Path, body: &str) -> (Option<i32>, String) {
    let root = repo_root();
    let script = dir.join("probe.sh");
    let text = format!(
        "#!/usr/bin/env bash\nsource '{}/scripts/gates/lib.sh'\n{body}",
        root.display()
    );
    std::fs::write(&script, text).expect("write the probe gate");
    let out = Command::new("bash")
        .arg(&script)
        .current_dir(&root)
        .env_remove("SCE_GATE_REPRO_FILE")
        .env_remove("SCE_GATE_BUILD_NOTE")
        .env_remove("GITHUB_STEP_SUMMARY")
        .output()
        .expect("run the probe gate");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

const UNCHECKED_END: &str = "ERROR gate[probe]: ended with status 1 on a command no check of the gate reads, not on a verdict of its own";

/// A gate that `set -e` ends on a command it does not check says the command,
/// the function it was in and where that was called from, or the script when
/// it was at the top level. Five jobs of `cpp-thread-safe` and
/// `cpp-thread-safe-suites` on 2026-12-20 ended so with no word at all.
#[test]
fn a_gate_ended_on_a_command_it_does_not_check_names_the_command() {
    let dir = tempfile::tempdir().expect("tempdir");
    let missing = dir.path().join("missing");
    let in_a_function = format!(
        "probe_reads() {{\n\
         \x20   local value\n\
         \x20   value=\"$(cat '{}')\"\n\
         \x20   printf 'read %s\\n' \"$value\"\n\
         }}\n\
         probe_reads\n\
         printf 'the gate went on past the failed read\\n' >&2\n",
        missing.display()
    );
    let (code, stderr) = run_probe_gate(dir.path(), &in_a_function);
    assert_eq!(code, Some(1), "the probe did not end 1:\n{stderr}");
    assert!(
        !stderr.contains("the gate went on"),
        "set -e did not end the probe at the failed read:\n{stderr}"
    );
    assert!(
        stderr.contains(UNCHECKED_END),
        "the probe ended on a command it does not check and said nothing of it:\n{stderr}"
    );
    assert!(
        stderr.contains("value=\"$(cat"),
        "the report does not name the command the probe ended on:\n{stderr}"
    );
    assert!(
        stderr.contains("in probe_reads (") && stderr.contains("probe.sh:8"),
        "the report does not name the function and the line that called it:\n{stderr}"
    );

    let at_the_top = format!("cat '{}' >/dev/null\n", missing.display());
    let (code, stderr) = run_probe_gate(dir.path(), &at_the_top);
    assert_eq!(code, Some(1), "the probe did not end 1:\n{stderr}");
    assert!(
        stderr.contains(UNCHECKED_END)
            && stderr.contains("at the top level of ")
            && stderr.contains("probe.sh"),
        "an end at the top level of the gate does not name the gate's script:\n{stderr}"
    );
}

/// A gate that ends through its own verdict says that verdict, and the library
/// does not call it an end with none.
#[test]
fn a_gate_that_gives_its_verdict_is_not_reported_as_ending_without_one() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (code, stderr) = run_probe_gate(dir.path(), "sce_gate_fail \"the probe's own verdict\"\n");
    assert_eq!(code, Some(1), "the probe did not end 1:\n{stderr}");
    assert!(
        stderr.contains("ERROR gate[probe]: the probe's own verdict"),
        "the probe's verdict is not in its output:\n{stderr}"
    );
    assert!(
        !stderr.contains("not on a verdict of its own"),
        "a gate that gave its verdict was reported as ending without one:\n{stderr}"
    );
}

/// The build a gate runs is noted in the file the runner hands it, by the
/// absolute path of the build's log, while it runs (a tree named from the root
/// and one named from where the gate stands), and the note is empty once the
/// build has ended.
#[test]
fn a_gate_notes_the_build_it_runs_for_the_runner() {
    let dir = tempfile::tempdir().expect("tempdir");
    let stubs = dir.path().join("stubs");
    std::fs::create_dir(&stubs).expect("stub directory");
    common::executable::install_executable(
        &stubs.join("cmake"),
        "#!/usr/bin/env bash\nprintf 'note during the build: [%s]\\n' \"$(cat \"$SCE_GATE_BUILD_NOTE\")\"\n",
    )
    .expect("install stub cmake");
    let note = dir.path().join("note");
    let body = format!(
        "PATH='{stubs}':$PATH\n\
         export SCE_GATE_BUILD_NOTE='{note}'\n\
         mkdir -p '{dir}/absolute' '{dir}/relative'\n\
         sce_gate_build '{dir}/absolute' || sce_gate_fail \"the absolute probe build\"\n\
         cd '{dir}'\n\
         sce_gate_build relative || sce_gate_fail \"the relative probe build\"\n\
         printf 'note after the builds: [%s]\\n' \"$(cat '{note}')\" >&2\n",
        stubs = stubs.display(),
        note = note.display(),
        dir = dir.path().display()
    );
    let (code, stderr) = run_probe_gate(dir.path(), &body);
    assert_eq!(code, Some(0), "the probe builds failed:\n{stderr}");
    for tree in ["absolute", "relative"] {
        let log = dir.path().join(tree).join("sce_gate_build.probe.log");
        let written = std::fs::read_to_string(&log)
            .unwrap_or_else(|e| panic!("the {tree} build wrote no log at {}: {e}", log.display()));
        assert!(
            written.contains(&format!("note during the build: [{}]", log.display())),
            "the {tree} build was not noted by its log's absolute path while it ran:\n{written}"
        );
    }
    assert!(
        stderr.contains("note after the builds: []"),
        "the note still names a build after the builds ended:\n{stderr}"
    );
}

/// The runner says how every red gate ended: its status, the signal a status
/// above 128 names, and the last lines of the build the gate noted and had not
/// ended, once; and it hands a gate in an image a note it reads back.
#[test]
fn the_runner_says_how_a_red_gate_ended() {
    let root = repo_root();
    let runner = std::fs::read_to_string(root.join("scripts/gate")).expect("read scripts/gate");
    for (wanted, why) in [
        (
            "source \"$REPO_ROOT/scripts/lib/gate_end.sh\"",
            "scripts/gate no longer sources what says how a gate ended",
        ),
        (
            "gate_end_report \"$slug\" \"$rc\" \"$SCE_GATE_BUILD_NOTE\" >&2",
            "scripts/gate no longer says how a red gate ended",
        ),
        (
            "export SCE_GATE_BUILD_NOTE=",
            "scripts/gate no longer hands each gate a note of the build it runs",
        ),
        (
            "-e SCE_GATE_BUILD_NOTE_HANDOFF=/sce-cache/build-note",
            "a gate in an image no longer hands its build note back out",
        ),
        (
            "cat \"$cache/build-note\" >\"$SCE_GATE_BUILD_NOTE\"",
            "the runner outside an image no longer reads the note back",
        ),
    ] {
        assert!(runner.contains(wanted), "{why}: {wanted:?} is gone");
    }

    let dir = tempfile::tempdir().expect("tempdir");
    let log = dir.path().join("build.log");
    let lines: String = (1..=50).map(|n| format!("line {n}\n")).collect();
    std::fs::write(&log, lines).expect("write a build log");
    let note = dir.path().join("note");
    std::fs::write(&note, format!("{}\n", log.display())).expect("write a build note");
    let report = |status: &str| {
        Command::new("bash")
            .arg("-c")
            .arg("set -euo pipefail; source scripts/lib/gate_end.sh; gate_end_report probe \"$1\" \"$2\"")
            .arg("bash")
            .arg(status)
            .arg(&note)
            .current_dir(&root)
            .output()
            .expect("run the end report")
    };

    let out = report("137");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "the end report failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        stdout.contains(
            "gate: probe ended with status 137 (128 + 9: a process ended by signal 9, SIGKILL)"
        ),
        "a status of 128 + 9 is not said as SIGKILL:\n{stdout}"
    );
    let shown: Vec<&str> = stdout.lines().filter(|l| l.starts_with("line ")).collect();
    let last: Vec<String> = (11..=50).map(|n| format!("line {n}")).collect();
    assert_eq!(
        shown, last,
        "the report does not show the last 40 lines of the running build's log:\n{stdout}"
    );
    assert_eq!(
        std::fs::read_to_string(&note).expect("the note is still there"),
        "",
        "the note was not emptied once its log was shown"
    );

    let out = report("1");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        stdout, "gate: probe ended with status 1\n",
        "a plain status with no build running is not said alone, or the log was shown twice"
    );
}

/// Where `setarch -R` is refused, the start of a ThreadSanitizer program reads
/// how many bits the kernel randomises mmap with, and says why it cannot run
/// when the answer is unread or too many. The file is root's alone, and the
/// unguarded read of it ended five jobs of 2026-12-20 under `set -e` with no
/// word. What is expected is decided from the same file, as this test reads it.
#[test]
fn a_thread_sanitizer_start_that_cannot_turn_randomisation_off_says_why() {
    let dir = tempfile::tempdir().expect("tempdir");
    let stubs = dir.path().join("stubs");
    std::fs::create_dir(&stubs).expect("stub directory");
    for (name, body) in [
        (
            "nm",
            "#!/usr/bin/env bash\nprintf '0000000000000000 T __tsan_init\\n'\n",
        ),
        (
            "setarch",
            "#!/usr/bin/env bash\nprintf 'setarch: failed to set personality: Operation not permitted\\n' >&2\nexit 1\n",
        ),
        (
            "program",
            "#!/usr/bin/env bash\nprintf 'Probe.\\n  Case\\n'\n",
        ),
    ] {
        common::executable::install_executable(&stubs.join(name), body)
            .unwrap_or_else(|e| panic!("install stub {name}: {e}"));
    }
    let body = format!(
        "PATH='{stubs}':$PATH\n\
         sce_gate_tsan_start '{stubs}/program' '{list}'\n\
         printf 'the program listed its cases\\n' >&2\n",
        stubs = stubs.display(),
        list = dir.path().join("list.txt").display()
    );
    let (code, stderr) = run_probe_gate(dir.path(), &body);
    assert!(
        !stderr.contains("not on a verdict of its own"),
        "the start ended on a command it does not check:\n{stderr}"
    );
    let bits = std::fs::read_to_string("/proc/sys/vm/mmap_rnd_bits")
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok());
    match bits {
        None => {
            assert_eq!(
                code,
                Some(3),
                "an unread randomisation did not end the gate 3:\n{stderr}"
            );
            assert!(
                stderr.contains("cannot be read here (vm.mmap_rnd_bits")
                    && stderr.contains("Operation not permitted"),
                "the gate does not say it cannot read the randomisation, with setarch's refusal:\n{stderr}"
            );
        }
        Some(n) if n > 28 => {
            assert_eq!(code, Some(3), "{n} bits did not end the gate 3:\n{stderr}");
            assert!(
                stderr.contains(&format!("randomises mmap with {n} bits")),
                "the gate does not say how many bits it read:\n{stderr}"
            );
        }
        Some(n) => {
            assert_eq!(code, Some(0), "{n} bits ended the gate:\n{stderr}");
            assert!(
                stderr.contains("the program listed its cases"),
                "the start did not go on to list the program's cases at {n} bits:\n{stderr}"
            );
        }
    }
}
