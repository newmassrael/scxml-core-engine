// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The gate `bazel-trees` (scripts/gates/bazel-trees.sh) judges two things, the trees
// Bazel generates and a consumer that takes this checkout as its module, and a run of it
// is a quarter of an hour on a hosted machine: one that ends at the first that is red
// leaves the other for the next. What is held here is what the gate does with what Bazel
// says of each, run whole over a Bazel that builds nothing and answers as it is told:
//   * where its lane asks for every failure a red tree does not keep the consumer, nor
//     what Bazel has to refuse it, from being judged, and the end names each red part;
//   * where none asks it ends at the red tree;
//   * a Bazel that ended before it judged is told from a tree that is red;
//   * the crates' lock is asked first, and a stale one ends the gate.
//
// A Linux host alone, where the consumer is built: SCE's module pins its Rust for no
// other (scripts/smoke_bazel_consumer.sh).
#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;

use sce_repository_tests::executable::install_executable;
use sce_repository_tests::{probe_gate, repository};

/// The Bazel of these runs. It writes down each command but `shutdown`, ends `fetch`,
/// `test` and `run` as the variable of each says, and refuses to build any target in the
/// words the smoke looks for, all of which stand in the smoke's own text.
const BAZEL: &str = r#"#!/bin/sh
[ "$1" = shutdown ] || echo "$*" >>"$STUB_ASKED"
case "$1" in
    fetch) echo "$STUB_FETCH_SAYS"; [ -z "$STUB_FETCH_SAYS" ] ;;
    test) exit "$STUB_TEST_ENDS" ;;
    run) exit "$STUB_RUN_ENDS" ;;
    build) cat "$STUB_REFUSES"; exit 1 ;;
esac
"#;

/// What crate_universe says of a lock that is not of its inputs.
const STALE: &str = "the lockfile is out of date for 'sce_crates'";

/// How a run of the gate went.
struct Ran {
    code: Option<i32>,
    stderr: String,
    /// The first word and the last of each command Bazel was given, in order.
    asked: Vec<(String, String)>,
    kept_going: bool,
}

/// Run the gate over the Bazel in `home`, with what `fetch` says of the lock (nothing of
/// a good one) and the status `test` and `run` end with, and with `all` where the lane
/// asks for every failure.
fn gate(home: &Path, fetch_says: &str, test_ends: i32, run_ends: i32, all: bool) -> Ran {
    let root = repository::root();
    let asked = home.join("asked");
    fs::write(&asked, "").expect("empty what was asked");
    let mut command = probe_gate::bash();
    command
        .arg("scripts/gates/bazel-trees.sh")
        .current_dir(&root)
        .env("BAZEL_ROOT", home)
        .env("STUB_ASKED", &asked)
        .env("STUB_REFUSES", root.join("scripts/smoke_bazel_consumer.sh"))
        .env("STUB_FETCH_SAYS", fetch_says)
        .env("STUB_TEST_ENDS", test_ends.to_string())
        .env("STUB_RUN_ENDS", run_ends.to_string());
    if all {
        command.env("SCE_GATE_NO_FAIL_FAST", "1");
    }
    let out = command.output().expect("run the gate");
    let lines = fs::read_to_string(&asked).expect("read what was asked");
    Ran {
        code: out.status.code(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        asked: lines
            .lines()
            .map(|line| {
                let first = line.split(' ').next().unwrap_or_default();
                let last = line.rsplit(' ').next().unwrap_or_default();
                (first.to_string(), last.to_string())
            })
            .collect(),
        kept_going: lines
            .lines()
            .any(|line| line.starts_with("test ") && line.contains(" --keep_going ")),
    }
}

/// A directory with the Bazel of these runs, as BAZEL_ROOT names one.
fn home() -> tempfile::TempDir {
    let home = tempfile::tempdir().expect("tempdir");
    fs::create_dir(home.path().join("bin")).expect("a directory for the Bazel");
    install_executable(&home.path().join("bin/bazel"), BAZEL).expect("install the Bazel");
    home
}

/// Commands as [`Ran::asked`] holds them.
fn said(commands: &[(&str, &str)]) -> Vec<(String, String)> {
    commands
        .iter()
        .map(|(first, last)| (first.to_string(), last.to_string()))
        .collect()
}

/// What the gate asks of Bazel before anything else.
const LOCK: (&str, &str) = ("fetch", "--repo=@crates");

#[test]
fn a_red_tree_does_not_hide_the_bazel_consumer() {
    let home = home();
    let trees = [("test", "//:every_tree_is_the_committed_tree")];
    let consumer = [
        ("run", "//kiosk:serve"),
        ("build", "//kiosk:machine_by_hand"),
        ("build", "//kiosk:unit_by_hand"),
        ("build", "//kiosk:body_by_hand"),
        ("build", "//kiosk:seam_undeclared"),
    ];
    let whole = said(&[&[LOCK][..], &trees[..], &consumer[..]].concat());
    let to_the_trees = said(&[&[LOCK][..], &trees[..]].concat());

    let red = |names: &[&str]| {
        format!(
            "ERROR gate[bazel-trees]: {} part(s) of it are red, each for the reason it gave above:\n{}",
            names.len(),
            names
                .iter()
                .map(|name| format!("    {name}\n"))
                .collect::<String>()
        )
    };
    let unjudged = "ERROR gate[bazel-trees]: 1 part(s) of it could not run, each for the \
                    reason it gave above:\n    trees\n";

    // Bazel's 1 is a target that did not build, 3 a test that failed, and 37 its own.
    for (what, test_ends, run_ends, all, code, ends_with, asked) in [
        ("both hold", 0, 0, true, 0, None, &whole),
        (
            "a tree does not build",
            1,
            0,
            true,
            1,
            Some(red(&["trees"])),
            &whole,
        ),
        (
            "a tree is another",
            3,
            0,
            true,
            1,
            Some(red(&["trees"])),
            &whole,
        ),
        (
            "the consumer is red",
            0,
            1,
            true,
            1,
            Some(red(&["consumer"])),
            &whole,
        ),
        (
            "both are red",
            1,
            1,
            true,
            1,
            Some(red(&["trees", "consumer"])),
            &whole,
        ),
        (
            "the trees are not judged",
            37,
            0,
            true,
            3,
            Some(unjudged.to_string()),
            &whole,
        ),
        (
            "a tree does not build, and none asks",
            1,
            0,
            false,
            1,
            None,
            &to_the_trees,
        ),
    ] {
        let ran = gate(home.path(), "", test_ends, run_ends, all);
        assert_eq!(ran.code, Some(code), "{what}: {}", ran.stderr);
        assert_eq!(&ran.asked, asked, "{what}: {}", ran.stderr);
        assert!(ran.kept_going, "{what}: Bazel ends at the first target");
        match ends_with {
            Some(end) => assert!(
                ran.stderr.contains(&end),
                "{what}, and its end does not say {end:?}:\n{}",
                ran.stderr
            ),
            None => assert!(
                !ran.stderr.contains("part(s) of it"),
                "{what}, and it names parts:\n{}",
                ran.stderr
            ),
        }
    }
}

/// Bazel builds nothing from a lock that is not of its inputs, so the gate ends there and
/// says which file it is and what writes it, neither of which crate_universe does.
#[test]
fn a_stale_lock_of_the_bazel_crates_ends_the_gate_by_its_name() {
    let home = home();
    let ran = gate(home.path(), STALE, 0, 0, true);
    assert_eq!(ran.code, Some(1), "{}", ran.stderr);
    assert_eq!(ran.asked, said(&[LOCK]), "{}", ran.stderr);
    assert!(
        ran.stderr.contains("cargo-bazel-lock.json is stale")
            && ran.stderr.contains("bx --action regen-bazel-crates"),
        "a stale lock is not said to be one, with what writes it:\n{}",
        ran.stderr
    );
}
