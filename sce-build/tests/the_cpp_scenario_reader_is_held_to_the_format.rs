// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C++ reader of a replay scenario (`sce/include/scenario/Format.h`, docs/adr/0254,
//! D4) is a second reader of the format [`sce_build::scenario_replay`] defines. The
//! members and codes it restates are read from its text and held to this crate's, and
//! the cases both readers answer are answered here by this one, as
//! `tests/integration/AScenarioFormatIsReadAsTheProductReadsItTest.cpp` answers them by
//! that one.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sce_build::scenario_replay::{
    problems, AFTER_END, CHILD_HOST, EXPECT, HOST_CALL, PROBLEM_CODES, SENT, STEP, TOP,
};
use serde_json::Value;

/// The codes only a reader that holds the machine's document raises, which a replay
/// does not: its caller runs `sce-codegen scenarios --machine` for them.
const NEEDS_THE_MACHINE: &[&str] = &[
    "machine-mismatch",
    "event-unmatched",
    "dropped-event-matches",
    "unknown-state",
    "unknown-variable",
    "unknown-input",
    "null-not-optional",
    "bytes-not-hex",
    "hex-not-bytes",
    "no-deployment",
    "deployment-not-read",
    "unknown-deployment-value",
    "missing-deployment-value",
    "deployment-value-type",
    "no-open",
    "open-not-read",
    "unknown-open-value",
    "missing-open-value",
    "open-value-range",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn header() -> String {
    std::fs::read_to_string(repo_root().join("sce/include/scenario/Format.h"))
        .expect("the C++ reader is readable")
}

/// The strings of the array `name` the header initialises.
fn list(header: &str, name: &str) -> Vec<String> {
    let opening = format!("{name}[] = {{");
    let (_, after) = header
        .split_once(&opening)
        .unwrap_or_else(|| panic!("Format.h declares `{name}`"));
    let (entries, _) = after
        .split_once("};")
        .unwrap_or_else(|| panic!("the initialiser of `{name}` ends"));
    entries
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

fn corpus() -> Value {
    let path = repo_root().join("sce-build/tests/fixtures/scenario_format/cases.json");
    let text = std::fs::read_to_string(path).expect("the cases are readable");
    sce_build::strict_json::from_str(&text).expect("the cases are JSON with no key twice")
}

fn cases(corpus: &Value) -> &[Value] {
    corpus["cases"].as_array().expect("cases")
}

/// Red if a member is added to the format, or one of its lists reordered or renamed, and
/// the C++ reader is not changed with it.
#[test]
fn the_cpp_reader_takes_the_members_the_format_takes() {
    let header = header();
    for (name, members) in [
        ("kTopMembers", TOP),
        ("kStepMembers", STEP),
        ("kExpectMembers", EXPECT),
        ("kAfterEndMembers", AFTER_END),
        ("kHostCallMembers", HOST_CALL),
        ("kChildHostMembers", CHILD_HOST),
        ("kSentMembers", SENT),
    ] {
        assert_eq!(list(&header, name), members, "Format.h's {name}");
    }
}

/// Every code of the format is raised by the C++ reader or named as one it cannot raise.
/// Red if a code is added and neither.
#[test]
fn every_code_is_raised_by_both_readers_or_needs_the_machine() {
    let raised: BTreeSet<String> = list(&header(), "kProblemCodes").into_iter().collect();
    let needs: BTreeSet<String> = NEEDS_THE_MACHINE.iter().map(|c| c.to_string()).collect();
    assert!(raised.is_disjoint(&needs), "a code is listed both ways");
    let all: BTreeSet<String> = PROBLEM_CODES.iter().map(|c| c.to_string()).collect();
    assert_eq!(
        raised.union(&needs).cloned().collect::<BTreeSet<_>>(),
        all,
        "the codes of the format"
    );
    let corpus = corpus();
    let cased: BTreeSet<String> = cases(&corpus)
        .iter()
        .flat_map(|case| case["problems"].as_array().expect("problems"))
        .map(|problem| problem[1].as_str().expect("a code").to_string())
        .collect();
    assert_eq!(cased, raised, "each code the C++ reader raises has a case");
}

/// The answers the shared cases state are the product's. Red if a rule of the format
/// changes and the cases, which the C++ reader is held to, do not.
#[test]
fn the_shared_cases_are_answered_as_they_state() {
    let corpus = corpus();
    for case in cases(&corpus) {
        let mut got: Vec<(String, String)> = problems(&case["scenario"])
            .into_iter()
            .map(|problem| (problem.path, problem.code.to_string()))
            .collect();
        let mut want: Vec<(String, String)> = case["problems"]
            .as_array()
            .expect("problems")
            .iter()
            .map(|problem| {
                (
                    problem[0].as_str().expect("a pointer").to_string(),
                    problem[1].as_str().expect("a code").to_string(),
                )
            })
            .collect();
        got.sort();
        want.sort();
        assert_eq!(got, want, "{}", case["name"]);
    }
    for refused in corpus["refused_texts"].as_array().expect("refused_texts") {
        let text = refused["text"].as_str().expect("a text");
        assert!(
            sce_build::strict_json::from_str::<Value>(text).is_err(),
            "{}",
            refused["name"]
        );
    }
}
