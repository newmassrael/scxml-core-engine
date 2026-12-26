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
//   * a skip leaves its reason for the runner, which counts the gate apart from
//     the ones that passed, and what a gate starts leaves none in its name;
//   * a run of one module's tests that left one of them out is red, whatever the
//     run itself ended with, and one that ran them all is not, however many the
//     module has come to hold;
//   * a suite that passed with checks its tests gave up is such a skip, counted
//     by the line each test says it in;
//   * `web-vendor-licenses`, which passed where nothing is vendored without
//     reading the registry or the pages, reads both;
//   * `codegen-build`, in a unit that is given the generator, builds none and
//     passes only where the given one was built from the tree.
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
        "SCE_GATE_SKIP_NOTE",
        "SCE_GATE_USES",
        "GITHUB_STEP_SUMMARY",
    ] {
        command.env_remove(name);
    }
    command
}

/// Run `body` as the gate `probe`, a script in `dir` that sources the gate
/// library, with `env` set: its status and its stderr.
fn run_probe_gate(dir: &Path, body: &str, env: &[(&str, &str)]) -> (Option<i32>, String) {
    let (code, _, stderr) = run_probe_gate_whole(dir, body, env);
    (code, stderr)
}

/// [`run_probe_gate`] with the gate's stdout between the two, where it shows
/// what a suite prints.
fn run_probe_gate_whole(
    dir: &Path,
    body: &str,
    env: &[(&str, &str)],
) -> (Option<i32>, String, String) {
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
        String::from_utf8_lossy(&out.stdout).into_owned(),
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

/// A skip leaves its reason in the note the runner hands the gate, and a pass
/// leaves none. What the gate starts is not handed the note, so a test of the
/// library that skips on purpose is no skip of the gate that runs it, unless
/// the gate hands it on; and a landing's skip, which is red, is noted nowhere.
#[test]
fn a_skip_leaves_its_reason_for_the_runner() {
    let dir = tempfile::tempdir().expect("tempdir");
    let child = dir.path().join("child.sh");
    std::fs::write(
        &child,
        format!(
            "source '{}/scripts/gates/lib.sh'\nsce_gate_skip \"the child's reason.\"\n",
            repo_root().display()
        ),
    )
    .expect("write the child");
    let starts_it = format!("bash '{}'\n", child.display());
    let hands_it_on = format!("SCE_GATE_SKIP_NOTE=\"$SCE_GATE_SKIP_NOTE_FILE\" {starts_it}");
    let landing = ("SCE_GATE_LANDING", "1");
    for (what, body, env, wanted_code, wanted_note) in [
        (
            "a skip",
            "sce_gate_skip \"the probe's reason.\"\n",
            None,
            0,
            "the probe's reason.\n",
        ),
        (
            "a skip in a landing",
            "sce_gate_skip \"the probe's reason.\"\n",
            Some(landing),
            3,
            "",
        ),
        (
            "an answer about the tree",
            "sce_gate_judged \"the shard holds no test\"\n",
            None,
            0,
            "",
        ),
        ("a child that skips", starts_it.as_str(), None, 0, ""),
        (
            "a child handed the note",
            hands_it_on.as_str(),
            None,
            0,
            "the child's reason.\n",
        ),
    ] {
        let note = dir.path().join("probe.skip");
        std::fs::write(&note, "").expect("empty the note");
        let named = note.display().to_string();
        let mut set = vec![("SCE_GATE_SKIP_NOTE", named.as_str())];
        set.extend(env);
        let (code, stderr) = run_probe_gate(dir.path(), body, &set);
        assert_eq!(code, Some(wanted_code), "{what} ended otherwise:\n{stderr}");
        assert_eq!(
            std::fs::read_to_string(&note).expect("read the note"),
            wanted_note,
            "{what} left another note:\n{stderr}"
        );
    }
}

/// `sce_gate_module_tests_passed` (scripts/lib/module_tests.sh) reads the tests
/// a run must have passed from the module that declares them, so a module that
/// gains a test needs no edit of the gate, and a run whose filter reached fewer
/// than the module holds is refused, naming the ones it left out.
#[test]
fn a_run_that_left_out_a_test_of_its_module_is_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let source = dir.path().join("pool.rs");
    std::fs::write(
        &source,
        "mod tests {\n\
         \x20   #[test]\n    fn a_test_beside_the_module() {}\n\n\
         \x20   mod models {\n\
         \x20       fn helper() {}\n\n\
         \x20       #[test]\n        fn a_post_races_a_stop() {\n            helper();\n        }\n\n\
         \x20       /// Documented, and built under a flag of its own.\n\
         \x20       #[test]\n        #[cfg(loom)]\n        fn a_wake_races_a_stop() {}\n\
         \x20   }\n\n\
         \x20   mod other {\n        #[test]\n        fn a_test_of_another_module() {}\n    }\n\
         }\n",
    )
    .expect("write the source");
    let log = dir.path().join("run.log");
    let ran = |name: &str, how: &str| format!("test pool::tests::models::{name} ... {how}\n");
    let post = ran("a_post_races_a_stop", "ok");
    let wake = ran("a_wake_races_a_stop", "ok");
    let probe = |module: &str| {
        format!(
            "source '{}/scripts/lib/module_tests.sh'\n\
             sce_gate_module_tests_passed '{}' '{}' pool::tests::{module}\n\
             exit {WENT_ON}\n",
            repo_root().display(),
            log.display(),
            source.display()
        )
    };
    for (what, module, output, wanted, said) in [
        (
            "every test of the module ran",
            "models",
            format!("{wake}{post}"),
            WENT_ON,
            "the 2 test(s) of pool::tests::models ran and passed",
        ),
        (
            "one was filtered away",
            "models",
            post.clone(),
            1,
            "did not run and pass: a_wake_races_a_stop\n",
        ),
        (
            "one was ignored",
            "models",
            format!("{post}{}", ran("a_wake_races_a_stop", "ignored")),
            1,
            "did not run and pass: a_wake_races_a_stop\n",
        ),
        (
            "a test of a longer name ran in place of one",
            "models",
            format!("{post}{}", ran("a_wake_races_a_stop_twice", "ok")),
            1,
            "did not run and pass: a_wake_races_a_stop\n",
        ),
        (
            "nothing ran",
            "models",
            "running 0 tests\n".to_string(),
            1,
            "did not run and pass: a_post_races_a_stop a_wake_races_a_stop\n",
        ),
        (
            "the module is gone from the source",
            "loom_models",
            format!("{wake}{post}"),
            1,
            "declares no test in a module loom_models",
        ),
    ] {
        std::fs::write(&log, output).expect("write the run's output");
        let (code, stderr) = run_probe_gate(dir.path(), &probe(module), &[]);
        assert_eq!(
            code,
            Some(wanted),
            "{what}, and the gate ended otherwise:\n{stderr}"
        );
        assert!(
            stderr.contains(said),
            "{what}, and the end does not say {said:?}:\n{stderr}"
        );
    }
}

/// How many checks the test below gives up when this binary is run again by a
/// probe gate.
const GIVES_UP: &str = "SCE_A_SUITE_GIVES_UP_THIS_MANY_CHECKS";

/// A suite that passed with checks its tests gave up is a skip of the gate that
/// ran it: the reason counts them, and the lines they are said in are shown,
/// also where the suite's output is not. One that gave none up is a pass, and
/// in a landing, whichever way the gate runs its suites, a check given up is no
/// verdict.
///
/// The suite is this test alone, run again by the gate, so the line the gate
/// counts is the one `toolchain::skipped` writes.
#[test]
fn a_suite_whose_tests_gave_checks_up_is_a_skip_of_its_gate() {
    const THIS: &str = "a_suite_whose_tests_gave_checks_up_is_a_skip_of_its_gate";
    if let Ok(many) = std::env::var(GIVES_UP) {
        for check in 0..many.parse::<usize>().expect("a number of checks") {
            sce_build::toolchain::skipped(&format!("check {check}: no such tool"));
        }
        return;
    }

    let dir = tempfile::tempdir().expect("tempdir");
    let binary = std::env::current_exe().expect("this test binary");
    let suite = format!("'{}' --exact {THIS}", binary.display());
    let shown = format!("sce_gate_tested -- {suite}\n");
    let quiet = format!("sce_gate_tested --quiet -- {suite}\n");
    let by_name = format!("sce_gate_run_suite \"the suite\" {suite}\n");
    let counted = "2 check(s) were given up by tests that passed, each in a line \
                   `SKIP <n> <test>: <reason>` above.";
    let landing = Some(("SCE_GATE_LANDING", "1"));
    for (what, body, many, env, wanted_code, wanted_note, said) in [
        ("a suite", &shown, "2", None, 0, counted, counted),
        ("a suite not shown", &quiet, "2", None, 0, counted, counted),
        (
            "a suite by its label",
            &by_name,
            "2",
            None,
            0,
            counted,
            counted,
        ),
        ("a suite that gave none up", &shown, "0", None, 0, "", ""),
        (
            "a suite in a landing",
            &shown,
            "2",
            landing,
            3,
            "",
            "where a skip is not a pass",
        ),
        (
            "a suite by its label in a landing",
            &by_name,
            "2",
            landing,
            3,
            "",
            "its message names SCE_REQUIRE_TOOLS",
        ),
        (
            "a suite that gave none up in a landing",
            &by_name,
            "0",
            landing,
            0,
            "",
            "",
        ),
    ] {
        let note = dir.path().join("probe.skip");
        std::fs::write(&note, "").expect("empty the note");
        let named = note.display().to_string();
        let mut set = vec![("SCE_GATE_SKIP_NOTE", named.as_str()), (GIVES_UP, many)];
        set.extend(env);
        let (code, stdout, stderr) = run_probe_gate_whole(dir.path(), body, &set);
        assert_eq!(
            code,
            Some(wanted_code),
            "{what} ended otherwise:\n{stdout}\n{stderr}"
        );
        assert_eq!(
            std::fs::read_to_string(&note)
                .expect("read the note")
                .trim_end(),
            wanted_note,
            "{what} left another note:\n{stdout}\n{stderr}"
        );
        assert!(
            stderr.contains(said),
            "{what} does not say {said:?}:\n{stdout}\n{stderr}"
        );
        // A suite run by its label in a landing requires its tools, and there
        // the test fails instead of giving its check up.
        assert_eq!(
            stdout.contains("SKIP 2 ") || stderr.contains("SKIP 2 "),
            many == "2" && !said.contains("SCE_REQUIRE_TOOLS"),
            "{what} shows other lines of checks given up:\n{stdout}\n{stderr}"
        );
    }
}

/// The runner's account of a run whose gates all ended 0 names each gate that
/// skipped, with its reasons, and counts it apart from the ones that passed.
#[test]
fn the_account_of_a_run_counts_a_skip_apart_from_a_pass() {
    let dir = tempfile::tempdir().expect("tempdir");
    for (slug, note) in [
        ("first", ""),
        ("second", "no emcmake.\nno node.\n"),
        ("third", ""),
    ] {
        std::fs::write(dir.path().join(format!("{slug}.skip")), note).expect("write a note");
    }
    let account = |words: &str, slugs: &[&str]| {
        let out = bash()
            .arg("-c")
            .arg("set -euo pipefail; source scripts/lib/gate_end.sh; gate_run_account \"$@\"")
            .arg("bash")
            .arg(dir.path())
            .arg(words)
            .args(slugs)
            .current_dir(repo_root())
            .output()
            .expect("run the account");
        assert!(
            out.status.success(),
            "the account of {slugs:?} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    assert_eq!(
        account("", &["first", "third"]),
        "\ngate: 2 gate(s) passed.\n"
    );
    assert_eq!(
        account(", but late", &["first", "second", "third"]),
        "\ngate: SKIPPED, which is no pass, for what this machine or this run lacks:\n    \
         second: no emcmake.\n    second: no node.\n\n\
         gate: 2 gate(s) passed, but late, and 1 skipped.\n"
    );
    assert!(
        account("", &["second"]).ends_with("gate: 0 gate(s) passed, and 1 skipped.\n"),
        "a run whose one gate skipped is said to have passed"
    );
}

/// The runner hands each gate a note of its own, reads back the one a run in an
/// image fills, and makes its account, its measurements and its comparison of
/// costs without the gates that skipped.
#[test]
fn the_runner_makes_its_account_from_the_notes() {
    let runner =
        std::fs::read_to_string(repo_root().join("scripts/gate")).expect("read scripts/gate");
    for (wanted, times, why) in [
        (
            "SCE_GATE_SKIP_NOTE=\"$(gate_skip_note \"$GATE_REPRO_DIR\" \"$slug\")\"\n    export SCE_GATE_SKIP_NOTE\n",
            1,
            "a gate is not handed a note of its own",
        ),
        (
            "-e SCE_GATE_SKIP_NOTE_HANDOFF=/sce-cache/skip-note",
            1,
            "a run in an image is not told where to hand its skips out",
        ),
        (
            "cat \"$SCE_GATE_SKIP_NOTE\" >>\"$SKIP_NOTE_HANDOFF\"",
            1,
            "a run in an image does not hand its skips out",
        ),
        (
            "cat \"$cache/skip-note\" >\"$SCE_GATE_SKIP_NOTE\" || return 2",
            1,
            "the runner outside an image does not read the skips back",
        ),
        (
            "gate_skipped \"$GATE_REPRO_DIR\" \"$slug\"",
            2,
            "a skipped gate's time is taken for its cost, by --measure or the drift report",
        ),
        (
            "gate_run_account \"$GATE_REPRO_DIR\" ",
            2,
            "a run's last word does not count the gates that skipped",
        ),
        (
            "gate(s) passed",
            0,
            "the runner counts what passed itself, beside gate_run_account",
        ),
    ] {
        assert_eq!(
            runner.matches(wanted).count(),
            times,
            "scripts/gate: {why}: {wanted:?}"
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

/// A unit that is given the generator (`uses` of its gate's entry) builds none:
/// `codegen-build` asks the given one whether it was built from the tree. One
/// that was passes. One that was not, or that is not there, is no verdict (3)
/// and starts no build, since the unit was placed for the memory of one that
/// does not compile. In any other run the gate builds what it always did,
/// whatever lies in the given place.
#[test]
fn a_unit_that_is_given_the_generator_builds_none() {
    use std::os::unix::fs::PermissionsExt;

    let root = repo_root();
    let program = |path: &Path, body: &str| {
        std::fs::create_dir_all(path.parent().expect("a program has a directory"))
            .expect("make the program's directory");
        std::fs::write(path, format!("#!/usr/bin/env bash\n{body}\n")).expect("write the program");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .expect("make the program run");
    };
    let run = |uses: &str, given: Option<&str>| {
        let dir = tempfile::tempdir().expect("tempdir");
        let status = Command::new("git")
            .args(["init", "-q"])
            .current_dir(dir.path())
            .status()
            .expect("git runs");
        assert!(status.success(), "git init failed");
        std::os::unix::fs::symlink(root.join("scripts"), dir.path().join("scripts"))
            .expect("link the scripts");
        if let Some(body) = given {
            program(&dir.path().join("bin/sce-codegen"), body);
        }
        // A cargo that says it was started and builds nothing.
        let tools = dir.path().join("stand-ins");
        program(&tools.join("cargo"), "echo 'cargo was started' >&2; exit 7");
        let path = format!(
            "{}:{}",
            tools.display(),
            std::env::var("PATH").expect("PATH is set")
        );
        let out = bash()
            .arg("scripts/gates/codegen-build.sh")
            .current_dir(dir.path())
            .env("PATH", path)
            .env("SCE_GATE_USES", uses)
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
    let current = "[[ \"$1\" == verify-generator ]]";
    let other = "echo 'built from other sources'; exit 20";

    let (code, said) = run("sce-codegen", Some(current));
    assert_eq!(code, Some(0), "a generator of this tree was given:\n{said}");
    assert!(
        said.contains("(bin/sce-codegen) was built from this tree")
            && !said.contains("cargo was started"),
        "the pass does not say what it judged, or built one:\n{said}"
    );
    for (given, reason) in [
        (Some(other), "built from other sources"),
        (None, "there is none there that was built from this tree"),
    ] {
        let (code, said) = run("sce-codegen", given);
        assert_eq!(
            code,
            Some(3),
            "with {given:?} given, the gate ended otherwise:\n{said}"
        );
        assert!(
            said.contains(reason) && !said.contains("cargo was started"),
            "with {given:?} given, the end does not say {reason:?}, or it built one:\n{said}"
        );
    }
    // Given nothing, or something else, it builds: a file in the given place
    // is no reason to leave the build out.
    for uses in ["", "sce-codegen-build", "another"] {
        let (code, said) = run(uses, Some(current));
        assert!(
            code != Some(0) && said.contains("cargo was started"),
            "a run given {uses:?} did not build the generator (status {code:?}):\n{said}"
        );
    }
}
