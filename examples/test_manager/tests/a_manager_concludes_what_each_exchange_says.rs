// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reader of the example of a test manager (docs/adr/0247, D7), given what a
//! program writes in each exchange of
//! `sce-build/tests/fixtures/test_run_exchanges/`, and streams made of them that no
//! exchange shows. It names no crate of SCE, so it is one more reader of the wire
//! documents and holds them as a consumer's would.

#![cfg(unix)]

use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;

use serde_json::{json, Value};

use test_manager::documents::{Documents, LOG, TRACE};
use test_manager::reader::{self, Asked, Conclusion, Left, Outcome, Reader};

/// An exchange, as its files hold it.
struct Exchange {
    index: Value,
    asked: Asked,
    /// The whole of what the program writes, a last line cut short among it.
    output: String,
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sce-build/tests/fixtures")
}

fn exchanges() -> BTreeMap<String, Exchange> {
    let dir = fixtures().join("test_run_exchanges");
    std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| {
            let dir = entry.expect("an entry").path();
            let read = |file: &str| {
                std::fs::read_to_string(dir.join(file))
                    .unwrap_or_else(|e| panic!("{}/{file}: {e}", dir.display()))
            };
            let index: Value = serde_json::from_str(&read("exchange.json")).expect("JSON");
            // Where the manager asks nothing it would have asked for a run.
            let request = read("stdin.jsonl").lines().next().map(|line| {
                let request: Value = serde_json::from_str(line).expect("a request is JSON");
                request["request"].clone()
            });
            let asked = match request.as_ref().and_then(Value::as_str) {
                Some("describe") => Asked::Describe,
                Some("check") => Asked::Check,
                Some("run") | None => Asked::Run,
                Some(other) => panic!("{}: a request `{other}`", dir.display()),
            };
            let name = dir.file_name().expect("a name").to_string_lossy();
            let output = read("stdout.jsonl");
            (
                name.into_owned(),
                Exchange {
                    index,
                    asked,
                    output,
                },
            )
        })
        .collect()
}

/// How the process of an exchange ends, by what its `exit` says.
fn left(exit: &Value) -> Left {
    Left::Ended(match (exit["status"].as_i64(), exit["signal"].as_str()) {
        (Some(status), None) => {
            let status = i32::try_from(status).expect("a status");
            // The status stands in the second byte of what `wait` answers.
            ExitStatus::from_raw(status << 8)
        }
        (None, Some("SIGKILL")) => ExitStatus::from_raw(9),
        (None, Some("SIGSEGV")) => ExitStatus::from_raw(11),
        _ => panic!("an end no process has: {exit}"),
    })
}

/// What a manager concludes of `output`, the answer to `asked`, and the frames it
/// takes from it.
fn read(asked: Asked, output: &str, left: Left) -> (Conclusion, Vec<Value>) {
    let mut reader = Reader::new(asked);
    let mut frames = Vec::new();
    for line in output.split_inclusive('\n') {
        match line.strip_suffix('\n') {
            Some(line) => frames.extend(reader.line(line.as_bytes())),
            None => reader.tail(line.as_bytes()),
        }
    }
    (reader.conclude(left), frames)
}

/// `conclusion` as an exchange says one.
fn as_an_exchange_says(conclusion: &Conclusion) -> Value {
    match &conclusion.outcome {
        Outcome::Described(_) => json!({ "outcome": "described" }),
        Outcome::Accepted => json!({ "outcome": "accepted" }),
        Outcome::Refused(_) => json!({ "outcome": "refused" }),
        Outcome::Verdict { verdict, .. } => json!({ "outcome": "verdict", "verdict": verdict }),
        Outcome::Stopped { .. } => json!({ "outcome": "stopped" }),
        Outcome::Failed(failure) => json!({ "outcome": "failed", "failure": failure.name }),
    }
}

/// The manager concludes of every exchange, those of a stand-in included, what the
/// exchange says it does.
#[test]
fn a_manager_concludes_of_each_exchange_what_it_says() {
    let exchanges = exchanges();
    assert!(exchanges.len() > 30, "{} exchanges", exchanges.len());
    let mut names = BTreeSet::new();
    for (name, exchange) in &exchanges {
        let left = left(&exchange.index["exit"]);
        let (conclusion, _) = read(exchange.asked, &exchange.output, left);
        assert_eq!(
            as_an_exchange_says(&conclusion),
            exchange.index["concludes"],
            "{name}: {conclusion:?}"
        );
        if let Outcome::Failed(failure) = conclusion.outcome {
            assert!(!failure.detail.is_empty(), "{name}: a person is told why");
            names.insert(failure.name);
        }
    }
    for only_a_reader_says in [
        reader::NO_HELLO,
        reader::OTHER_PROTOCOL,
        reader::STREAM_BROKEN,
        reader::NO_END_FRAME,
        reader::EXIT_DISAGREES,
    ] {
        assert!(names.contains(only_a_reader_says), "{names:?}");
    }
}

/// The table of D7, whole: of its fifteen places one holds a verdict.
#[test]
fn one_place_of_fifteen_holds_a_verdict() {
    let exchanges = exchanges();
    let output = |name: &str| exchanges[name].output.as_str();
    let ends: [fn() -> Left; 3] = [
        || Left::Ended(ExitStatus::from_raw(0)),
        || Left::Ended(ExitStatus::from_raw(11)),
        || Left::Killed,
    ];
    for (name, concludes) in [
        ("is_no_suite", [reader::NO_HELLO; 3]),
        ("speaks_another_protocol", [reader::OTHER_PROTOCOL; 3]),
        ("writes_a_kind_of_no_frame", [reader::STREAM_BROKEN; 3]),
        ("ends_without_an_end_frame", [reader::NO_END_FRAME; 3]),
        (
            "passes",
            ["pass", reader::EXIT_DISAGREES, reader::EXIT_DISAGREES],
        ),
    ] {
        for (end, expected) in ends.iter().zip(concludes) {
            let (conclusion, _) = read(Asked::Run, output(name), end());
            assert_eq!(conclusion.passed(), expected == "pass", "{name}");
            let said = match &conclusion.outcome {
                Outcome::Verdict { verdict, .. } => verdict,
                Outcome::Failed(failure) => &failure.name,
                other => panic!("{name}: {other:?}"),
            };
            assert_eq!(said, expected, "{name}: {conclusion:?}");
            // What the program said is shown beside what is concluded.
            assert_eq!(
                conclusion.unbelieved.is_some(),
                expected == reader::EXIT_DISAGREES,
                "{name}"
            );
        }
    }
}

/// A frame of the schema in a place its kind does not have breaks the stream, and so
/// does an end that is not one of what was asked, that does not count what the
/// stream holds or that says a verdict over a message nobody took. What is no
/// `hello` is none however good a frame it is.
#[test]
fn a_frame_out_of_its_place_breaks_the_stream() {
    let exchanges = exchanges();
    let lines = |name: &str| -> Vec<String> {
        let output = &exchanges[name].output;
        output.lines().map(str::to_string).collect()
    };
    let passes = lines("passes");
    let failed = lines("cannot_send_in_the_middle_of_a_run");
    let stopped = lines("is_stopped_by_a_request");
    let accepted = lines("accepts_a_campaign");
    let described = lines("describes_the_suite");
    let unsent = failed
        .iter()
        .find(|line| line.contains("\"kind\":\"unsent\""))
        .expect("a message nobody took");
    let last = |of: &[String]| of.last().expect("a last line").clone();
    let with = |of: &[String], place: usize, line: &str| {
        let mut of = of.to_vec();
        of.insert(place, line.to_string());
        of
    };
    let without = |of: &[String], place: usize| {
        let mut of = of.to_vec();
        of.remove(place);
        of
    };
    let changed = |of: &[String], from: &str, to: &str| {
        let mut of = of.to_vec();
        let end = of.pop().expect("a last line");
        assert!(end.contains(from), "{end}");
        of.push(end.replace(from, to));
        of
    };
    let broken = reader::STREAM_BROKEN;
    for (what, asked, lines, expected) in [
        (
            "a second hello",
            Asked::Run,
            with(&passes, 1, &passes[0]),
            broken,
        ),
        (
            "a second start",
            Asked::Run,
            with(&passes, 3, &passes[1]),
            broken,
        ),
        (
            "a record before the start",
            Asked::Run,
            with(&passes, 1, &passes[2]),
            broken,
        ),
        (
            "a suite in a run",
            Asked::Run,
            with(&passes, 1, &described[1]),
            broken,
        ),
        (
            "no suite in a describe",
            Asked::Describe,
            without(&described, 1),
            broken,
        ),
        (
            "a second suite",
            Asked::Describe,
            with(&described, 1, &described[1]),
            broken,
        ),
        ("a run in a check", Asked::Check, passes.clone(), broken),
        (
            "a check in a describe",
            Asked::Describe,
            accepted.clone(),
            broken,
        ),
        (
            "a verdict with no start",
            Asked::Run,
            vec![passes[0].clone(), last(&passes)],
            broken,
        ),
        (
            "a refusal of a run that started",
            Asked::Run,
            vec![
                passes[0].clone(),
                passes[1].clone(),
                last(&lines("refuses_two_values")),
            ],
            broken,
        ),
        (
            "a crossing that is missing",
            Asked::Run,
            without(&passes, 5),
            broken,
        ),
        (
            "a verdict over a message nobody took",
            Asked::Run,
            with(&passes, passes.len() - 1, unsent),
            broken,
        ),
        (
            "a stop that is nowhere",
            Asked::Run,
            changed(&stopped, "\"at\":\"0\",", ""),
            broken,
        ),
        (
            "a start with no hello",
            Asked::Run,
            without(&passes, 0),
            reader::NO_HELLO,
        ),
    ] {
        let output: String = lines.iter().map(|line| format!("{line}\n")).collect();
        let (conclusion, _) = read(asked, &output, Left::Ended(ExitStatus::from_raw(0)));
        assert_eq!(
            as_an_exchange_says(&conclusion),
            json!({ "outcome": "failed", "failure": expected }),
            "{what}: {conclusion:?}"
        );
    }
}

/// The log of each run with a verdict and its trace, put together from the frames,
/// are the bytes the corpus holds of the same test case; a run with no verdict has a
/// trace of what crossed and no log, one that never started has neither, and a
/// member no version knows is in neither (docs/adr/0247, D8).
#[test]
fn the_log_and_the_trace_are_put_together_from_the_frames() {
    let corpus = fixtures().join("test_profile");
    let mut held = 0;
    for (name, exchange) in exchanges() {
        if exchange.asked != Asked::Run {
            continue;
        }
        let directory = tempfile::tempdir().expect("a directory");
        // What an earlier run left is not this run's.
        for file in [LOG, TRACE] {
            std::fs::write(directory.path().join(file), "stale").expect("it is written");
        }
        let left = left(&exchange.index["exit"]);
        let (conclusion, frames) = read(exchange.asked, &exchange.output, left);
        let mut documents = Documents::in_directory(directory.path()).expect("it is there");
        for frame in &frames {
            documents.take(frame);
        }
        documents.end(&conclusion).expect("they are written");

        let written = |file: &str| std::fs::read_to_string(directory.path().join(file)).ok();
        let started = frames.iter().find(|frame| frame["kind"] == "started");
        let is_a_verdict = matches!(conclusion.outcome, Outcome::Verdict { .. });
        assert_eq!(written(TRACE).is_some(), started.is_some(), "{name}");
        assert_eq!(written(LOG).is_some(), is_a_verdict, "{name}");
        let documents = usize::from(started.is_some()) + usize::from(is_a_verdict);
        let files = std::fs::read_dir(directory.path()).expect("it is there");
        assert_eq!(files.count(), documents, "{name}: nothing else is left");
        if let Some(trace) = written(TRACE) {
            let trace: Value = serde_json::from_str(&trace).expect("a trace is JSON");
            let crossed = |direction: &str| -> Vec<&Value> {
                let crossed = frames
                    .iter()
                    .filter(|frame| frame["direction"] == direction);
                crossed.map(|frame| &frame["crossing"]).collect()
            };
            assert_eq!(trace["inputs"], json!(crossed("input")), "{name}");
            assert_eq!(trace["outputs"], json!(crossed("output")), "{name}");
        }
        if !is_a_verdict || exchange.index["writer"] != "suite" {
            continue;
        }
        let suite = exchange.index["suite"]
            .as_str()
            .expect("a suite has a name");
        let runs = match suite {
            "runtime_suite" => corpus.join("runtime"),
            other => corpus.join("runs").join(other),
        };
        let test_case = started.expect("it started")["test_case"].as_str();
        let test_case = test_case.expect("a test case has a name");
        for (kept, file) in [("expected_logs", LOG), ("expected_records", TRACE)] {
            let path = runs.join(kept).join(format!("{test_case}.json"));
            let expected = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{name}: {}: {e}", path.display()));
            assert_eq!(
                written(file).as_deref(),
                Some(expected.trim_end_matches('\n')),
                "{name}: {file}"
            );
            held += 1;
        }
    }
    assert!(held > 0, "no exchange of a suite ends with a verdict");
}

/// The manager takes nothing of SCE but the text of its wire schemas, so what it
/// reads is what they say. No dependency of it stands in this repository.
#[test]
fn a_manager_takes_no_crate_of_sce() {
    let manifest = include_str!("../Cargo.toml");
    let manifest: toml::Table = manifest.parse().expect("a manifest is TOML");
    let mut tables = vec![&manifest];
    let targets = manifest.get("target").and_then(toml::Value::as_table);
    let targets = targets.into_iter().flat_map(toml::Table::values);
    tables.extend(targets.filter_map(toml::Value::as_table));
    let mut taken = BTreeSet::new();
    for table in tables {
        for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
            let of_kind = table.get(kind).and_then(toml::Value::as_table);
            for (name, dependency) in of_kind.into_iter().flatten() {
                assert!(dependency.get("path").is_none(), "{name} is of this tree");
                assert!(dependency.get("workspace").is_none(), "{name}: said here");
                taken.insert(name.as_str());
            }
        }
    }
    assert!(taken.contains("jsonschema"), "{taken:?}");
}
