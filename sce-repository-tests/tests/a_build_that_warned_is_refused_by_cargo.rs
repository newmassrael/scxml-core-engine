// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A check of this repository refuses a build that warned, and no flag of the
// compiler says so (scripts/lib/rust_warnings.sh, docs/adr/0053, the amendment
// of 2026-12-27).
//
// Until that day the checks built with `-D warnings` in cargo's rustflags. A
// flag is part of what cargo and a compile cache know a build by, so a build
// with it and one without it shared nothing. What refuses now is cargo itself,
// after it built: it reads the warnings the compiler printed, or those it kept
// with a build it did not make again. That last half is what these tests are
// for. Under the flag a warning was an error, and nothing was kept of the
// compile; now the compile is kept, and a build answered from what was kept
// must be refused all the same.
//
// The same setting refuses what clippy and rustdoc warn of, which is how one run
// names every crate that has a lint (the amendment of 2026-12-28).
//
// Each case is a crate of its own workspace, built by the cargo that built this
// test, in a shell that sourced the script the gate library sources.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_repository_tests::repository::root;
use tempfile::{tempdir, TempDir};

/// What cargo ends a build with that it refuses for its warnings. The reader of
/// a red gate looks for these words (scripts/lib/repro.py).
const REFUSED: &str = "warnings are denied by `build.warnings` configuration";

/// What cargo says of the probe's library when it warned once and is refused for
/// it, which the same reader takes the crate from, and what it says where nothing
/// is refused.
const WARNED: &str = "error: `probe` (lib) generated 1 warning";
const SHOWN: &str = "warning: `probe` (lib) generated 1 warning";

/// A library with one warning, and one with none.
const WARNS: &str = "pub fn value() -> u32 {\n    1\n}\n\nfn unused() {}\n";
const CLEAN: &str = "pub fn value() -> u32 {\n    1\n}\n";

/// A crate named `probe` with `lib` and what `dependencies` adds to its manifest.
fn probe(lib: &str, dependencies: &str) -> TempDir {
    let dir = tempdir().expect("a directory");
    put(
        dir.path(),
        "Cargo.toml",
        &format!(
            "[package]\nname = \"probe\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
             [workspace]\n\n[dependencies]\n{dependencies}"
        ),
    );
    put(dir.path(), "src/lib.rs", lib);
    dir
}

fn put(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().expect("a file is in a directory")).expect("made");
    fs::write(path, text).expect("written");
}

/// Who builds: a check of this repository, in a shell that sourced what the gate
/// library sources, or anybody else.
#[derive(Clone, Copy, PartialEq)]
enum By {
    ACheck,
    AnybodyElse,
}

struct Ran {
    ok: bool,
    said: String,
}

/// `cargo <words>` in `probe`, building into `target` beside it, with nothing of
/// this run's own rustflags, wrapper or setting, and `given` besides.
fn cargo(by: By, probe: &Path, target: &str, words: &[&str], given: &[(&str, &OsStr)]) -> Ran {
    let cargo = Path::new(env!("CARGO"));
    let mut command = match by {
        By::ACheck => {
            let mut shell = Command::new("bash");
            shell
                .args(["-c", "source \"$1\" && shift && exec \"$@\"", "bash"])
                .arg(root().join("scripts/lib/rust_warnings.sh"))
                .arg(cargo);
            shell
        }
        By::AnybodyElse => Command::new(cargo),
    };
    let (cargos, tools) = words.split_at(
        words
            .iter()
            .position(|word| *word == "--")
            .unwrap_or(words.len()),
    );
    command
        .args(cargos)
        .arg("--target-dir")
        .arg(probe.join(target))
        .args(tools)
        .current_dir(probe);
    of_this_test_alone(&mut command, None);
    for (name, value) in given {
        command.env(name, value);
    }
    let out = command.output().expect("cargo runs");
    Ran {
        ok: out.status.success(),
        said: format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    }
}

/// `command`, whose cargo has the tools of the release that built this test and
/// nothing of this run's own rustflags, wrapper or setting. `found` is a directory
/// whose programs it finds before any other.
fn of_this_test_alone(command: &mut Command, found: Option<&Path>) {
    let cargo = Path::new(env!("CARGO"));
    // Cargo looks for `cargo clippy` and rustdoc on the path, and the ones of
    // another release would lint by other rules.
    let release = cargo.parent().expect("cargo is in a directory");
    let path = std::env::join_paths(
        found
            .into_iter()
            .chain([release])
            .map(Path::to_path_buf)
            .chain(std::env::split_paths(
                &std::env::var_os("PATH").unwrap_or_default(),
            )),
    )
    .expect("a path of directories");
    command
        .env("PATH", path)
        .env(
            "RUSTC",
            cargo.with_file_name(format!("rustc{}", std::env::consts::EXE_SUFFIX)),
        )
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_INCREMENTAL", "0")
        .env("RUSTC_WRAPPER", "")
        .env("RUSTC_WORKSPACE_WRAPPER", "");
    for name in [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_BUILD_RUSTFLAGS",
        "CARGO_BUILD_WARNINGS",
        "CARGO_BUILD_TARGET",
        "RUSTDOC",
        "RUSTDOCFLAGS",
        "CARGO_ENCODED_RUSTDOCFLAGS",
        "CARGO_BUILD_RUSTDOCFLAGS",
        // A compile cache hashes it, so no two directories would share a compile.
        "CARGO_TARGET_DIR",
    ] {
        command.env_remove(name);
    }
    without_the_runs_sccache(command);
}

/// `command` with nothing that names the server, store or mode of a compile cache
/// this run has.
fn without_the_runs_sccache(command: &mut Command) {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("SCCACHE_") {
            command.env_remove(name);
        }
    }
}

#[test]
fn a_warning_of_a_member_is_refused_by_a_check_and_shown_to_anybody_else() {
    let probe = probe(WARNS, "");
    let dir = probe.path();

    let check = cargo(By::ACheck, dir, "target", &["check"], &[]);
    assert!(
        !check.ok,
        "a check took a crate that warns:\n{}",
        check.said
    );
    assert!(check.said.contains(REFUSED), "{}", check.said);
    assert!(check.said.contains(WARNED), "{}", check.said);

    let other = cargo(By::AnybodyElse, dir, "other", &["check"], &[]);
    assert!(
        other.ok && other.said.contains(SHOWN),
        "a build that is no check of this repository is shown the warning and goes on:\n{}",
        other.said
    );

    // The one setting cargo reads before the environment, by which a caller
    // under a check has its warnings shown and nothing refused.
    let said = "build.warnings=\"warn\"";
    let shown = cargo(By::ACheck, dir, "target", &["--config", said, "check"], &[]);
    assert!(
        shown.ok && shown.said.contains(SHOWN),
        "cargo's command line did not win over the script's variable:\n{}",
        shown.said
    );
}

#[test]
fn a_warning_of_a_test_target_is_refused_before_a_test_runs() {
    let probe = probe(CLEAN, "");
    let dir = probe.path();
    put(
        dir,
        "tests/oracle.rs",
        "#[test]\nfn the_value_is_one() {\n    let unused = 0;\n    \
         assert_eq!(probe::value(), 1);\n}\n",
    );
    let words = ["test", "--test", "oracle"];

    let check = cargo(By::ACheck, dir, "target", &words, &[]);
    assert!(
        !check.ok && check.said.contains(REFUSED),
        "a check took a test target that warns:\n{}",
        check.said
    );
    assert!(
        !check.said.contains("running 1 test"),
        "the suite ran though its build was refused:\n{}",
        check.said
    );

    let other = cargo(By::AnybodyElse, dir, "other", &words, &[]);
    assert!(
        other.ok && other.said.contains("1 passed"),
        "the suite is sound, and only its warning is refused:\n{}",
        other.said
    );
}

/// A dependency the crate takes of a registry is another author's: its warnings
/// refuse nothing. One it takes by path is this checkout's, or stands in for it,
/// wherever its workspace is, and is refused like a member.
#[test]
fn a_warning_of_a_registry_dependency_refuses_nothing_and_one_taken_by_path_does() {
    let manifest = "[package]\nname = \"depended\"\nversion = \"1.0.0\"\nedition = \"2021\"\n";
    let calls = "pub fn value() -> u32 {\n    depended::value()\n}\n";

    let of_a_registry = probe(calls, "depended = \"1.0.0\"\n");
    let dir = of_a_registry.path();
    put(
        dir,
        ".cargo/config.toml",
        "[source.crates-io]\nreplace-with = \"kept\"\n\n[source.kept]\ndirectory = \"kept\"\n",
    );
    put(dir, "kept/depended/Cargo.toml", manifest);
    put(dir, "kept/depended/src/lib.rs", WARNS);
    put(dir, "kept/depended/.cargo-checksum.json", "{\"files\":{}}");
    let check = cargo(By::ACheck, dir, "target", &["check"], &[]);
    assert!(
        check.ok,
        "a warning of a registry's crate refused a build:\n{}",
        check.said
    );

    let elsewhere = tempdir().expect("a directory");
    put(elsewhere.path(), "Cargo.toml", manifest);
    put(elsewhere.path(), "src/lib.rs", WARNS);
    let by_path = probe(
        calls,
        &format!("depended = {{ path = {:?} }}\n", elsewhere.path()),
    );
    let check = cargo(By::ACheck, by_path.path(), "target", &["check"], &[]);
    assert!(
        !check.ok && check.said.contains(REFUSED),
        "a crate taken by path warned and the build was taken:\n{}",
        check.said
    );
}

/// The pinned validator is another repository's, and a gate installs it where its
/// image has none. Cargo installs it as a workspace of its own, whose warnings no
/// cap of lints reaches, so the installer has to say that they refuse nothing: here
/// it installs a crate that warns, by the words it gives cargo for the validator.
#[cfg(unix)]
#[test]
fn a_warning_of_the_pinned_validator_refuses_no_install_under_a_check() {
    use std::os::unix::fs::PermissionsExt;

    let pin = |ask: &str| {
        let out = Command::new("bash")
            .args([
                "-c",
                &format!("source scripts/lib/mnemosyne_pin.sh && {ask}"),
            ])
            .current_dir(root())
            .output()
            .expect("bash runs");
        assert!(out.status.success(), "the pin could not be read by `{ask}`");
        String::from_utf8(out.stdout)
            .expect("UTF-8")
            .trim()
            .to_owned()
    };
    let revision = pin("mnemosyne_pin_rev .");
    let binaries = pin("echo \"${MNEMOSYNE_PIN_BINARIES[*]}\"");

    let validator = probe(WARNS, "");
    let dir = validator.path();
    for binary in binaries.split(' ') {
        put(
            dir,
            &format!("src/bin/{binary}.rs"),
            &format!(
                "fn main() {{\n    println!(\"{binary} {}\");\n}}\n",
                &revision[..8]
            ),
        );
    }

    // Cargo as the installer finds it, which is the one that built this test but for
    // where the validator's sources are.
    let cargo = Path::new(env!("CARGO"));
    put(
        dir,
        "found/cargo",
        &format!(
            r#"#!/usr/bin/env bash
words=()
while (( $# > 0 )); do
    case "$1" in
        --git) words+=(--path '{}'); shift 2 ;;
        --config | --root) words+=("$1" "$2"); shift 2 ;;
        --rev) shift 2 ;;
        install) words+=("$1"); shift ;;
        *) shift ;;
    esac
done
exec '{}' "${{words[@]}}"
"#,
            dir.display(),
            cargo.display()
        ),
    );
    fs::set_permissions(dir.join("found/cargo"), fs::Permissions::from_mode(0o755))
        .expect("executable");

    let home = tempdir().expect("a directory");
    let mut command = Command::new("bash");
    command
        .args([
            "-c",
            "source scripts/lib/rust_warnings.sh && exec bash scripts/install_mnemosyne_cli.sh",
        ])
        .current_dir(root())
        .env("HOME", home.path())
        .env("CARGO_HOME", home.path().join("cargo"));
    of_this_test_alone(&mut command, Some(&dir.join("found")));
    let out = command.output().expect("bash runs");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        said.contains(SHOWN),
        "the crate installed was to warn, or this says nothing:\n{said}"
    );
    assert!(
        out.status.success(),
        "a warning of the validator refused its install:\n{said}"
    );
}

/// The compile of a crate that warned is kept, by cargo in its target directory
/// and by a compile cache beside it. A build either of them answers prints the
/// warning that was kept with it, and is refused as the one that compiled.
#[test]
fn a_build_that_is_kept_is_refused_as_the_one_that_made_it() {
    let probe = probe(WARNS, "");
    let dir = probe.path();
    let refused = |ran: &Ran, what: &str| {
        assert!(
            !ran.ok && ran.said.contains(REFUSED) && ran.said.contains(WARNED),
            "{what}:\n{}",
            ran.said
        );
    };

    let first = cargo(By::ACheck, dir, "target", &["check"], &[]);
    refused(&first, "the build that compiled was taken");
    let kept = cargo(By::ACheck, dir, "target", &["check"], &[]);
    refused(&kept, "the build cargo had kept was taken");
    assert!(
        first.said.contains("Checking probe") && !kept.said.contains("Checking probe"),
        "the second build was to be answered by the first:\n{}",
        kept.said
    );
    // The same of a build anybody else made there: no flag tells the two apart.
    let other = cargo(By::AnybodyElse, dir, "other", &["check"], &[]);
    assert!(other.ok, "{}", other.said);
    let after = cargo(By::ACheck, dir, "other", &["check"], &[]);
    refused(&after, "a check took what another build had kept");
    assert!(
        !after.said.contains("Checking probe"),
        "a check compiled again what a build without its setting had compiled:\n{}",
        after.said
    );

    // A compile cache, answering a build in a target directory of its own.
    let cache = StandInCache::new(dir);
    for (target, compiled) in [("cached-a", 1), ("cached-b", 1)] {
        let ran = cargo(
            By::ACheck,
            dir,
            target,
            &["check"],
            &[("RUSTC_WRAPPER", cache.program.as_os_str())],
        );
        refused(&ran, "a build through a compile cache was taken");
        assert_eq!(cache.compiled(), compiled, "{target}: {}", ran.said);
    }
    if let Some(sccache) = Sccache::of_this_run(dir) {
        for target in ["sccache-a", "sccache-b"] {
            let ran = cargo(By::ACheck, dir, target, &["check"], &sccache.given());
            refused(&ran, "a build through sccache was taken");
        }
        assert!(
            sccache.hits() >= 1,
            "sccache answered no compile of the second build, so the case above says nothing \
             of a kept one: {}",
            sccache.stats()
        );
    }
}

/// A crate `lower` with `lower_lib`, and `upper`, which depends on it, with
/// `upper_lib`, in one workspace.
fn two_crates(lower_lib: &str, upper_lib: &str) -> TempDir {
    let dir = tempdir().expect("a directory");
    put(
        dir.path(),
        "Cargo.toml",
        "[workspace]\nmembers = [\"lower\", \"upper\"]\nresolver = \"2\"\n",
    );
    for (name, dependencies, lib) in [
        ("lower", "", lower_lib),
        ("upper", "lower = { path = \"../lower\" }\n", upper_lib),
    ] {
        put(
            dir.path(),
            &format!("{name}/Cargo.toml"),
            &format!(
                "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
                 [dependencies]\n{dependencies}"
            ),
        );
        put(dir.path(), &format!("{name}/src/lib.rs"), lib);
    }
    dir
}

/// A check refuses the run and names what it found in `lower` and in `upper`,
/// each said as `target`, where cargo builds them and where it kept the build.
fn both_are_named(dir: &Path, target: &str, words: &[&str], built: &str) {
    for kept in [false, true] {
        let ran = cargo(By::ACheck, dir, "target", words, &[]);
        assert!(
            !ran.ok && ran.said.contains(REFUSED),
            "a check took what was warned of ({words:?}, kept: {kept}):\n{}",
            ran.said
        );
        for name in ["lower", "upper"] {
            let found = format!("error: `{name}` ({target}) generated 1 warning");
            assert!(
                ran.said.contains(&found),
                "one run did not say \"{found}\" ({words:?}, kept: {kept}):\n{}",
                ran.said
            );
        }
        assert_eq!(
            ran.said.contains(built),
            !kept,
            "the second run was to be answered by the first ({words:?}):\n{}",
            ran.said
        );
    }
}

/// How a check has clippy lint (scripts/lib/rust_warnings.sh).
const LINT: [&str; 6] = [
    "clippy",
    "--workspace",
    "--keep-going",
    "--",
    "--cap-lints",
    "warn",
];

/// A lint of the lower crate leaves the upper one linted. It does not where a
/// check hands clippy `-D warnings`, nor where it lets cargo stop at the first
/// crate it refuses, and both are shown here beside it.
#[test]
fn one_run_of_the_lint_names_every_crate_that_has_one() {
    let returns = "pub fn value() -> u32 {\n    return 1;\n}\n";
    let calls = "pub fn twice() -> u32 {\n    return 2 * lower::value();\n}\n";
    let probe = two_crates(returns, calls);
    both_are_named(probe.path(), "lib", &LINT, "Checking");

    let denied: &[&str] = &[
        "clippy",
        "--workspace",
        "--keep-going",
        "--",
        "-D",
        "warnings",
    ];
    let stopped: &[&str] = &["clippy", "--workspace", "--", "--cap-lints", "warn"];
    for (target, words, refusal) in [
        ("denied", denied, "could not compile `lower`"),
        ("stopped", stopped, REFUSED),
    ] {
        let ran = cargo(By::ACheck, probe.path(), target, words, &[]);
        assert!(
            !ran.ok && ran.said.contains(refusal) && !ran.said.contains("twice"),
            "the lint of the lower crate was to hide the upper one's ({words:?}), or this test \
             shows nothing:\n{}",
            ran.said
        );
    }
}

/// A lint that is an error without being told hides no other either: one of
/// clippy's correctness group, which is by default, and one a crate root denies
/// or forbids.
#[test]
fn a_lint_that_is_an_error_by_itself_hides_no_other() {
    let upper = "pub fn twice() -> u32 {\n    return 2 * lower::value();\n}\n";
    let value = "pub fn value() -> u32 {\n    1\n}\n";
    for lower in [
        format!("{value}pub fn same(x: u32) -> bool {{\n    x == x\n}}\n"),
        format!(
            "#![deny(clippy::needless_return)]\n{value}pub fn one() -> u32 {{\n    return 1;\n}}\n"
        ),
        format!(
            "#![forbid(unsafe_code)]\n{value}pub fn read(x: &u32) -> u32 {{\n    \
             unsafe {{ std::ptr::read(x) }}\n}}\n"
        ),
    ] {
        let probe = two_crates(&lower, upper);
        both_are_named(probe.path(), "lib", &LINT, "Checking");
    }
}

/// What rustdoc warns of is refused by the same setting, with no flag of its own.
#[test]
fn one_run_of_the_documentation_names_every_crate_with_a_broken_link() {
    let lower = "/// Links to [`Nothing`].\npub fn value() -> u32 {\n    1\n}\n";
    let upper = "/// Links to [`Nowhere`].\npub fn twice() -> u32 {\n    2 * lower::value()\n}\n";
    let probe = two_crates(lower, upper);
    let words = ["doc", "--workspace", "--no-deps", "--lib", "--keep-going"];
    both_are_named(probe.path(), "lib doc", &words, "Documenting");
}

/// Cargo warns of a crate among a package's `[dependencies]` that only its tests
/// use, and a check of every target is not told of two of them. It checks the
/// library a second time with its unit tests, and that check counts as one of the
/// library: a crate only the unit tests use is used. That check also stands on the
/// `[dev-dependencies]`, and cargo says nothing of a crate that one of those takes
/// too, for it may be there to turn a feature on. A check of the libraries, the
/// programs and the examples is told of both, and compiles nothing where a check of
/// every target came first.
#[test]
fn a_dependency_only_tests_use_is_named_where_no_test_is_asked_for() {
    let two = "pub fn two() -> u32 {\n    2\n}\n";
    let calls =
        "#[test]\nfn one_and_two() {\n    assert_eq!(lower::value() + 1, upper::two());\n}\n";
    let every = ["check", "--workspace", "--keep-going", "--all-targets"];
    let used = [
        "check",
        "--workspace",
        "--keep-going",
        "--lib",
        "--bins",
        "--examples",
    ];
    let named = |ran: &Ran, what: &str| {
        assert!(
            !ran.ok
                && ran.said.contains(REFUSED)
                && ran.said.contains("cargo::unused_dependencies")
                && ran.said.contains("upper/Cargo.toml"),
            "{what}: a dependency only a test uses was taken:\n{}",
            ran.said
        );
    };

    // One a test target uses, and no crate the tests stand on: a check of every
    // target names it.
    let of_a_test_target = two_crates(CLEAN, two);
    let dir = of_a_test_target.path();
    put(dir, "upper/tests/oracle.rs", calls);
    named(
        &cargo(By::ACheck, dir, "target", &every, &[]),
        "every target of a crate with a test target",
    );

    let of_the_unit_tests = two_crates(
        CLEAN,
        &format!(
            "{two}\n{}",
            calls
                .replace("#[test]", "#[cfg(test)]\n#[test]")
                .replace("upper::", "")
        ),
    );
    let of_a_dev_dependency_too = two_crates(CLEAN, two);
    let dir = of_a_dev_dependency_too.path();
    put(
        dir,
        "Cargo.toml",
        "[workspace]\nmembers = [\"lower\", \"middle\", \"upper\"]\nresolver = \"2\"\n",
    );
    let manifest = |name: &str| {
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nlower = {{ path = \"../lower\" }}\n"
        )
    };
    put(dir, "middle/Cargo.toml", &manifest("middle"));
    put(
        dir,
        "middle/src/lib.rs",
        "pub fn twice() -> u32 {\n    2 * lower::value()\n}\n",
    );
    put(
        dir,
        "upper/Cargo.toml",
        &format!(
            "{}\n[dev-dependencies]\nmiddle = {{ path = \"../middle\" }}\n",
            manifest("upper")
        ),
    );
    put(
        dir,
        "upper/tests/oracle.rs",
        &calls.replace("upper::two()", "middle::twice()"),
    );

    let asked = |dir: &Path, target: &str, given: &[(&str, &OsStr)]| {
        let all = cargo(By::ACheck, dir, target, &every, given);
        assert!(
            all.ok && all.said.contains("Checking upper"),
            "{target}: a check of every target names it now, so the second one has nothing \
             left to say:\n{}",
            all.said
        );
        for time in ["the first time", "the second"] {
            let ran = cargo(By::ACheck, dir, target, &used, given);
            named(&ran, time);
            assert!(
                !ran.said.contains("Checking"),
                "{target}, {time}: what was kept was compiled again:\n{}",
                ran.said
            );
        }
    };
    asked(of_the_unit_tests.path(), "target", &[]);
    asked(dir, "target", &[]);
    if let Some(sccache) = Sccache::of_this_run(dir) {
        for target in ["sccache-a", "sccache-b"] {
            asked(dir, target, &sccache.given());
        }
        assert!(
            sccache.hits() >= 1,
            "sccache answered no compile of the second directory: {}",
            sccache.stats()
        );
    }
}

/// A package of programs and no library, with a crate among its
/// `[dev-dependencies]` that a test target uses. A run of the unit tests that names
/// the libraries and the programs at once is refused for it, since cargo judges the
/// package by the unit tests of its programs. One that names either does not judge
/// it, nor does a check of every target tell of it.
#[test]
fn a_crate_a_test_target_uses_is_unused_only_to_the_unit_tests_of_every_program() {
    let probe = two_crates(CLEAN, CLEAN);
    let dir = probe.path();
    fs::remove_dir_all(dir.join("upper/src")).expect("the library is taken out");
    put(dir, "upper/src/main.rs", "fn main() {}\n");
    put(
        dir,
        "upper/Cargo.toml",
        "[package]\nname = \"upper\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [dev-dependencies]\nlower = { path = \"../lower\" }\n",
    );
    put(
        dir,
        "upper/tests/oracle.rs",
        "#[test]\nfn the_value_is_one() {\n    assert_eq!(lower::value(), 1);\n}\n",
    );

    let together = ["test", "--workspace", "--lib", "--bins"];
    let ran = cargo(By::ACheck, dir, "target", &together, &[]);
    assert!(
        !ran.ok
            && ran.said.contains(REFUSED)
            && ran.said.contains("unused dependency `lower`")
            && ran.said.contains("upper/Cargo.toml"),
        "cargo judges the package by all its targets now, so the commands need no parting:\n{}",
        ran.said
    );
    for words in [
        &["test", "--workspace", "--lib"][..],
        &["test", "--workspace", "--bins"],
        &["test", "--workspace"],
        &["check", "--workspace", "--all-targets"],
        &["check", "--workspace", "--lib", "--bins", "--examples"],
    ] {
        let ran = cargo(By::ACheck, dir, "target", words, &[]);
        assert!(
            ran.ok,
            "{words:?} refused a crate a test target uses:\n{}",
            ran.said
        );
    }
}

/// A compile cache of one crate: it compiles the probe once, keeps what the
/// compiler wrote and printed, and hands both to every later call, as sccache
/// does. Any other call goes to the compiler.
struct StandInCache {
    program: PathBuf,
    kept: PathBuf,
}

impl StandInCache {
    fn new(dir: &Path) -> StandInCache {
        let (program, kept) = (dir.join("cache.sh"), dir.join("cache"));
        put(
            dir,
            "cache.sh",
            &format!(
                r#"#!/bin/sh
case " $* " in *" --crate-name probe "*) ;; *) exec "$@" ;; esac
kept='{}'
out='' before=''
for word in "$@"; do
    [ "$before" = --out-dir ] && out="$word"
    before="$word"
done
if [ ! -d "$kept/out" ]; then
    mkdir -p "$kept"
    "$@" 2>"$kept/stderr" || exit $?
    cp -R "$out" "$kept/out"
    echo compiled >>"$kept/compiles"
fi
cp "$kept/out"/* "$out/"
cat "$kept/stderr" >&2
"#,
                kept.display()
            ),
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("executable");
        }
        StandInCache { program, kept }
    }

    fn compiled(&self) -> usize {
        fs::read_to_string(self.kept.join("compiles")).map_or(0, |text| text.lines().count())
    }
}

/// The compile cache this run itself compiles through, where it is sccache, with
/// a server and a store of its own: the run's are not asked and not filled.
struct Sccache {
    program: PathBuf,
    store: PathBuf,
    settings: PathBuf,
    port: String,
}

impl Sccache {
    fn of_this_run(dir: &Path) -> Option<Sccache> {
        let program = PathBuf::from(std::env::var_os("RUSTC_WRAPPER")?);
        if program.file_stem() != Some(OsStr::new("sccache")) {
            return None;
        }
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))
            .and_then(|listener| listener.local_addr())
            .expect("a port of this machine")
            .port()
            .to_string();
        put(dir, "sccache.toml", "");
        Some(Sccache {
            program,
            store: dir.join("sccache"),
            settings: dir.join("sccache.toml"),
            port,
        })
    }

    /// What a cargo that compiles through it is given.
    fn given(&self) -> Vec<(&str, &OsStr)> {
        vec![
            ("RUSTC_WRAPPER", self.program.as_os_str()),
            ("SCCACHE_DIR", self.store.as_os_str()),
            ("SCCACHE_CONF", self.settings.as_os_str()),
            ("SCCACHE_SERVER_PORT", OsStr::new(&self.port)),
            ("SCCACHE_IDLE_TIMEOUT", OsStr::new("60")),
        ]
    }

    fn asked(&self, word: &str) -> String {
        let mut command = Command::new(&self.program);
        command.arg(word).arg("--stats-format=json");
        without_the_runs_sccache(&mut command);
        for (name, value) in self.given() {
            command.env(name, value);
        }
        let out = command.output().expect("sccache runs");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn stats(&self) -> String {
        self.asked("--show-stats")
    }

    fn hits(&self) -> u64 {
        let stats: serde_json::Value = serde_json::from_str(&self.stats()).expect("JSON");
        stats["stats"]["cache_hits"]["counts"]
            .as_object()
            .map_or(0, |counts| {
                counts.values().filter_map(serde_json::Value::as_u64).sum()
            })
    }
}

impl Drop for Sccache {
    fn drop(&mut self) {
        self.asked("--stop-server");
    }
}
