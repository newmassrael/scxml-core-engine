// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A round runs a cargo test where `cargo test` runs it: in the directory of the
// package it tests, with `CARGO_MANIFEST_DIR` naming that directory.
//
// `scripts/mutate` runs the test binaries itself, so that it can count what each
// ran, and until 2026-12-27 it ran them from the repository root. A test that
// opens a file by a path relative to its package was then red in the round's
// baseline while every gate had it green, and the round judged none of its
// cases: eight casefiles had answered "baseline is not green" for it.
//
// The real harness is run over a crate whose only test reads such a file, and
// asks the variable, before it asks the subject.

use sce_repository_tests::mutation_probe::{verdict_of, Probe};

const MANIFEST: &str = "[package]\n\
     name = \"whereprobe\"\n\
     version = \"0.0.0\"\n\
     edition = \"2021\"\n\n\
     [workspace]\n";

const LIB: &str = "pub fn value() -> u32 {\n    1\n}\n";

const ORACLE: &str = "#[test]\n\
     fn the_value_is_the_recorded_one() {\n    \
     let here = std::env::current_dir().unwrap();\n    \
     let told = std::env::var(\"CARGO_MANIFEST_DIR\").unwrap();\n    \
     assert_eq!(here, std::path::Path::new(&told).canonicalize().unwrap());\n    \
     let recorded = std::fs::read_to_string(\"tests/recorded.txt\").unwrap();\n    \
     assert_eq!(recorded.trim(), whereprobe::value().to_string());\n}\n";

#[test]
fn a_test_that_opens_a_file_of_its_package_is_judged_by_a_round() {
    let p = Probe::new(
        "runs-in-its-package",
        &[
            ("Cargo.toml", MANIFEST),
            ("src/lib.rs", LIB),
            ("tests/oracle.rs", ORACLE),
            ("tests/recorded.txt", "1\n"),
        ],
    );
    let label = "the subject answers another value than the recorded one";
    let casefile = format!(
        "mutation_tests --manifest-path {} --test oracle\n\
         mutation_targets {}\n\
         mutation_oracles {}\n\n{}",
        p.path("Cargo.toml"),
        p.path("src/lib.rs"),
        p.path("tests/oracle.rs"),
        p.case(label, "src/lib.rs", "    1\n}", "    2\n}"),
    );

    let round = p.round(&casefile);
    assert!(
        round.contains("baseline: 1 tests, 0 failing"),
        "a test that is green under `cargo test` is not green in the round's baseline:\n{round}"
    );
    assert!(
        verdict_of(&round, label).starts_with("CAUGHT"),
        "the round did not judge the case:\n{round}"
    );
}
