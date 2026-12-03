// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The rules of the freshness step ([`super::fresh_step`]) and the reading of a value's step
//! ([`super::freshness::step_of`]) over a bounded domain, as `tests/mesh_corpora/https_fresh_step_corpus.json`
//! holds them for the C++ restatement (`SCE::Mesh::Https::FreshStep`,
//! `tests/mesh/HttpsFreshStepTest.cpp`; docs/adr/0181, D6). The rules are proved by Verus and the
//! restatement is not: it is held to them by this file, which is exhaustive below its bounds, so a
//! C++ rule that differs anywhere in the domain is red there.
//!
//! Under `UPDATE_GOLDEN` the test writes the file; otherwise it fails when the file holds other
//! than what the rules answer, so a change of a rule writes the file again in the same commit and
//! turns the C++ replay red until C++ follows.

use std::path::PathBuf;

use serde_json::{json, Value};

use super::fresh_step::{admitted, Held};
use super::freshness::step_of;

/// The numbers every pair of which [`admitted`] answers: each below 6, and the two at the top of
/// the range, where `present - 1` and the step after are at their edge.
const NUMBERS: [u64; 8] = [0, 1, 2, 3, 4, 5, u64::MAX - 1, u64::MAX];

/// The held steps (none among them, as `None` below), the generations and the given steps every
/// combination of which [`Held::give`] answers, each with a value other than the one held and
/// with the same one.
const HELD_STEPS: [u64; 5] = [0, 1, 2, 3, u64::MAX];
const GENERATIONS: [u64; 5] = [0, 1, 2, u64::MAX - 1, u64::MAX];
const GIVEN_STEPS: [u64; 5] = [0, 1, 2, 3, u64::MAX];

/// Every sequence of [`Held::give`] from [`Held::new`] of at most this many gives, each of a step
/// below [`SEQUENCE_STEPS`], other or not.
const SEQUENCE_LENGTH: usize = 3;
const SEQUENCE_STEPS: u64 = 3;

/// The generations, and the generations a refused request signed, every pair of which
/// [`Held::again_at_once`] answers.
const AGAIN: [u64; 5] = [0, 1, 2, 3, u64::MAX];

/// What the file says of itself.
const ABOUT: [&str; 8] = [
    "The rules of the freshness step over numbers (docs/adr/0117, D4), as",
    "backends/rust/mesh/src/https/fresh_step.rs answers them, over a bounded",
    "domain, and the step that the text of a value names, as",
    "freshness::step_of reads it. Written by the Rust test",
    "https::fresh_step_corpus under UPDATE_GOLDEN, which otherwise fails when",
    "this file differs from what the rules answer; replayed by the C++",
    "restatement's test (tests/mesh/HttpsFreshStepTest.cpp; docs/adr/0181, D6).",
    "Every number is a u64.",
];

/// The texts whose step [`step_of`] reads: values of the profile, and texts that are not one by
/// each of its rules (no `.`, a step empty, signed, too long or past the range, a tag of another
/// length, of another alphabet, or whose last character leaves bits set).
fn texts() -> Vec<String> {
    let tag = "A".repeat(43);
    let short = "A".repeat(42);
    vec![
        format!("5.{tag}"),
        format!("0.{tag}"),
        format!("18446744073709551615.{tag}"),
        format!("18446744073709551616.{tag}"),
        format!("00000000000000000007.{tag}"),
        format!("000000000000000000007.{tag}"),
        format!(".{tag}"),
        "5".to_string(),
        "5.".to_string(),
        format!("5.{short}"),
        format!("5.{}", "A".repeat(44)),
        format!("5.{short}B"),
        format!("5.{short}E"),
        format!("5.{short}w"),
        format!(" 5.{tag} "),
        format!("+5.{tag}"),
        format!("-5.{tag}"),
        format!("5.{short}="),
        format!("5.{}+/", "A".repeat(41)),
        format!("5.-_{}", "A".repeat(41)),
        format!("5.1.{}", "A".repeat(41)),
        String::new(),
        format!("a.{tag}"),
    ]
}

fn held_value(held: &Held) -> Value {
    json!({ "step": held.step, "generation": held.generation })
}

/// What the rules answer over the domain, in the file's form.
fn corpus() -> Value {
    let mut admitted_cases = Vec::new();
    for present in NUMBERS {
        for step in NUMBERS {
            admitted_cases.push(json!({
                "present": present,
                "step": step,
                "taken": admitted(present, step),
            }));
        }
    }

    let held_steps = core::iter::once(None).chain(HELD_STEPS.into_iter().map(Some));
    let mut give_cases = Vec::new();
    for step in held_steps {
        for generation in GENERATIONS {
            for given in GIVEN_STEPS {
                for other in [false, true] {
                    let before = Held { step, generation };
                    let mut after = before;
                    let replaced = after.give(given, other);
                    give_cases.push(json!({
                        "held": held_value(&before),
                        "step": given,
                        "other": other,
                        "replaced": replaced,
                        "after": held_value(&after),
                    }));
                }
            }
        }
    }

    let moves: Vec<(u64, bool)> = (0..SEQUENCE_STEPS)
        .flat_map(|step| [(step, false), (step, true)])
        .collect();
    let mut sequences = Vec::new();
    let mut runs: Vec<Vec<(u64, bool)>> = vec![Vec::new()];
    for length in 0..=SEQUENCE_LENGTH {
        let mut longer = Vec::new();
        for run in &runs {
            let mut held = Held::new();
            let answers: Vec<bool> = run
                .iter()
                .map(|&(step, other)| held.give(step, other))
                .collect();
            let gives: Vec<Value> = run
                .iter()
                .map(|&(step, other)| json!([step, other]))
                .collect();
            sequences.push(json!({
                "gives": gives,
                "answers": answers,
                "held": held_value(&held),
            }));
            if length < SEQUENCE_LENGTH {
                for &next in &moves {
                    let mut run = run.clone();
                    run.push(next);
                    longer.push(run);
                }
            }
        }
        runs = longer;
    }

    let mut again_cases = Vec::new();
    for generation in AGAIN {
        for sent in AGAIN {
            let held = Held {
                step: Some(0),
                generation,
            };
            again_cases.push(json!({
                "generation": generation,
                "sent": sent,
                "again": held.again_at_once(sent),
            }));
        }
    }

    let values: Vec<Value> = texts()
        .into_iter()
        .map(|text| {
            let step = step_of(&text);
            json!({ "text": text, "step": step })
        })
        .collect();

    json!({
        "about": ABOUT,
        "new": held_value(&Held::new()),
        "admitted": admitted_cases,
        "give": give_cases,
        "sequences": sequences,
        "again_at_once": again_cases,
        "values": values,
    })
}

/// The file the corpus is kept in.
fn corpus_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/mesh_corpora/https_fresh_step_corpus.json")
}

/// The file holds what the rules answer, section by section. Red when a rule of
/// `fresh_step.rs` or `step_of` changes and the file is not written again.
#[test]
fn the_fresh_step_corpus_is_what_the_rules_answer() {
    let path = corpus_path();
    let expected = corpus();
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        let text = serde_json::to_string_pretty(&expected).expect("the corpus is JSON") + "\n";
        std::fs::write(&path, text)
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
        return;
    }
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let on_disk: Value = serde_json::from_str(&text).expect("the corpus on disk is JSON");
    let sections = expected.as_object().expect("the corpus is an object");
    for (section, answers) in sections {
        assert_eq!(
            &on_disk[section.as_str()],
            answers,
            "{} section {section} is not what the rules answer: run this test with \
             UPDATE_GOLDEN=1 and read the diff",
            path.display()
        );
    }
    assert_eq!(
        on_disk.as_object().map(|object| object.len()),
        Some(sections.len()),
        "{} holds a section the rules do not write",
        path.display()
    );
}
