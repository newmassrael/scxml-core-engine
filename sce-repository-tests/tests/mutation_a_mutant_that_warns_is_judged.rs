// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A round of `scripts/mutate` refuses no warning.
//
// A round asks whether a test notices a mutation. Until 2026-12-27 it built with
// every rustc warning denied, so a mutant that left a binding unused was refused
// by a lint and no test was asked: about 25 casefiles read INCONCLUSIVE for it.
// The gate that runs the rounds hands its refusal down in the environment
// (scripts/lib/rust_warnings.sh), so the round here is started the way the gate
// starts it, over a crate that warns before anything is mutated and warns once
// more in the mutant.
//
// C and C++ refuse a warning by an argument of the compiler, and there the
// launcher of a round's tree takes it away (scripts/lib/compile_showing_warnings.sh).

use std::ffi::OsStr;
use std::process::Command;

use sce_repository_tests::executable::install_executable;
use sce_repository_tests::mutation_probe::{verdict_of, Probe};
use sce_repository_tests::repository::root;

const MANIFEST: &str = "[package]\n\
     name = \"warnprobe\"\n\
     version = \"0.0.0\"\n\
     edition = \"2021\"\n\n\
     [workspace]\n";

/// A library that warns as it stands (`unused`), and whose `value` leaves its
/// parameter unread once `given + 1` is a constant.
const LIB: &str = "pub fn value(given: u32) -> u32 {\n    given + 1\n}\n\nfn unused() {}\n";

/// The second test is one that starts cargo itself, as many of this repository's
/// do: what it starts is told to refuse nothing.
const ORACLE: &str = "#[test]\n\
     fn the_value_is_one_more() {\n    assert_eq!(warnprobe::value(1), 2);\n}\n\n\
     #[test]\n\
     fn a_cargo_started_here_refuses_no_warning() {\n    \
     assert_eq!(std::env::var_os(\"CARGO_BUILD_WARNINGS\"), None);\n}\n";

#[test]
fn a_mutant_that_leaves_a_binding_unused_is_judged_by_the_tests() {
    let p = Probe::new(
        "warning-mutant",
        &[
            ("Cargo.toml", MANIFEST),
            ("src/lib.rs", LIB),
            ("tests/oracle.rs", ORACLE),
        ],
    );
    let noticed = "the value reads nothing it is given";
    let casefile = format!(
        "mutation_tests --manifest-path {} --test oracle\n\
         mutation_targets {}\n\
         mutation_oracles {}\n\n{}",
        p.path("Cargo.toml"),
        p.path("src/lib.rs"),
        p.path("tests/oracle.rs"),
        p.case(noticed, "src/lib.rs", "    given + 1\n", "    3\n"),
    );
    let round = p.round_given(&casefile, &[("CARGO_BUILD_WARNINGS", OsStr::new("deny"))]);

    assert!(
        round.contains("baseline: 2 tests, 0 failing"),
        "a crate that warns has a baseline, and what a test starts is told to refuse \
         nothing:\n{round}"
    );
    assert!(
        verdict_of(&round, noticed).starts_with("CAUGHT"),
        "a lint and not the test judged this mutant:\n{round}"
    );
}

/// A compiler that writes down what it is asked and knows two sources: one that
/// warns, refused under `-Werror` in the words of GCC, and one that is wrong.
const COMPILER: &str = r#"#!/bin/sh
echo "$*" >> "$COMPILED"
case "$*" in
    *unread.c*)
        case "$*" in
            *-Werror*)
                echo "unread.c:1:9: error: unused variable 'a' [-Werror=unused-variable]" >&2
                exit 1 ;;
        esac
        echo "unread.c:1:9: warning: unused variable 'a' [-Wunused-variable]" >&2 ;;
    *wrong.c*)
        echo "wrong.c:1:1: error: expected ';' before '}' token" >&2
        exit 3 ;;
esac
"#;

/// The launcher in front of the C and C++ compilers of a round's tree. It tries
/// each compile as the gates write it, so a compile cache answers for it, and
/// takes the refusal of a warning away only where one refused and the round
/// asked for that. Everywhere else it is the compiler and nothing more.
#[test]
fn a_compile_is_tried_as_it_stands_and_again_only_where_a_warning_refused_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    let compiler = dir.path().join("cc");
    install_executable(&compiler, COMPILER).expect("install the compiler");
    let refusing = |source: &str| format!("-Wall -Werror -Werror=vla -c {source}");
    let shown = |source: &str| format!("-Wall -c {source}");

    for (source, asked, ends, says, compiled) in [
        ("right.c", Some("shown"), 0, "", vec![refusing("right.c")]),
        (
            "unread.c",
            Some("shown"),
            0,
            "warning: unused variable",
            vec![refusing("unread.c"), shown("unread.c")],
        ),
        (
            "unread.c",
            None,
            1,
            "error: unused variable",
            vec![refusing("unread.c")],
        ),
        (
            "wrong.c",
            Some("shown"),
            3,
            "error: expected ';'",
            vec![refusing("wrong.c")],
        ),
    ] {
        let log = dir.path().join("compiled");
        let _ = std::fs::remove_file(&log);
        let mut command = Command::new(root().join("scripts/lib/compile_showing_warnings.sh"));
        command
            .arg(&compiler)
            .args(refusing(source).split(' '))
            .env("COMPILED", &log)
            .env_remove("SCE_COMPILER_WARNINGS");
        if let Some(asked) = asked {
            command.env("SCE_COMPILER_WARNINGS", asked);
        }
        let out = command.output().expect("run the launcher");
        let said = String::from_utf8_lossy(&out.stderr);
        let ran = std::fs::read_to_string(&log).expect("the compiler ran");
        let case = format!("{source}, SCE_COMPILER_WARNINGS={asked:?}");

        assert_eq!(
            ran.lines().collect::<Vec<_>>(),
            compiled,
            "{case}: what was compiled"
        );
        assert_eq!(
            out.status.code(),
            Some(ends),
            "{case}: how it ended\n{said}"
        );
        assert!(said.contains(says), "{case}: what it said:\n{said}");
    }
}
