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

use std::ffi::OsStr;

use sce_repository_tests::mutation_probe::{verdict_of, Probe};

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
