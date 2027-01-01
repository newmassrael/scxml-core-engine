// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0242, D10: the corpus holds a run in which an input arrives at the
//! instant a timer expires, so that two runtimes that order the two differently
//! disagree on a log. A corpus that lost every such run would still be held log
//! for log and would tell nothing of that order.

use std::collections::BTreeSet;
use std::path::Path;

use sce_repository_tests::lane_corpus::{CorpusSuite, CORPUS};
use serde_json::Value;

/// The JSON of the file at `path`.
fn json(path: &Path) -> Value {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{} is read: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{} is JSON: {e}", path.display()))
}

/// The instants, as a trace and a log write them, of the entries of the array
/// `array` of `document` that `keeps` keeps.
fn instants(document: &Value, array: &str, keeps: impl Fn(&Value) -> bool) -> BTreeSet<String> {
    document[array]
        .as_array()
        .unwrap_or_else(|| panic!("{array} is an array of {document}"))
        .iter()
        .filter(|entry| keeps(entry))
        .map(|entry| {
            entry["at"]
                .as_str()
                .unwrap_or_else(|| panic!("{entry} names its instant"))
                .to_string()
        })
        .collect()
}

/// Whether some trace under `traces` has an input at an instant at which a timer
/// expires in the expected log of its test case, under `logs`.
fn meets_an_expiry(traces: &Path, logs: &Path) -> bool {
    std::fs::read_dir(traces)
        .unwrap_or_else(|e| panic!("{} is a directory: {e}", traces.display()))
        .map(|entry| entry.expect("an entry of the traces").file_name())
        .any(|name| {
            let log = logs.join(&name);
            if !log.is_file() {
                return false;
            }
            let inputs = instants(&json(&traces.join(&name)), "inputs", |_| true);
            let expiries = instants(&json(&log), "records", |record| {
                record["kind"] == "timer-timed-out"
            });
            !inputs.is_disjoint(&expiries)
        })
}

#[test]
fn a_trace_of_the_corpus_has_an_input_at_an_instant_a_timer_expires() {
    assert!(
        CORPUS
            .iter()
            .any(|suite: &CorpusSuite| meets_an_expiry(&suite.traces(), &suite.expected_logs())),
        "no committed trace has an input at an instant a timer expires in its expected log"
    );
}

#[test]
fn a_corpus_whose_inputs_meet_no_expiry_is_told_from_one_that_does() {
    let dir = tempfile::tempdir().expect("a directory of its own");
    let traces = dir.path().join("traces");
    let logs = dir.path().join("logs");
    std::fs::create_dir_all(&traces).expect("the traces");
    std::fs::create_dir_all(&logs).expect("the logs");
    let write = |dir: &Path, text: &str| {
        std::fs::write(dir.join("case.json"), text).expect("a file of the corpus");
    };
    write(&traces, r#"{"inputs":[{"at":"500"}]}"#);
    write(
        &logs,
        r#"{"records":[{"at":"500","kind":"message-detected"},{"at":"1000","kind":"timer-timed-out"}]}"#,
    );
    assert!(!meets_an_expiry(&traces, &logs));
    write(&traces, r#"{"inputs":[{"at":"1000"}]}"#);
    assert!(meets_an_expiry(&traces, &logs));
}
