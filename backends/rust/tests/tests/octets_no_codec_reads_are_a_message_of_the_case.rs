// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Octets of the system under test that no codec reads, in the test cases of a
// generated suite (docs/adr/0102, amendment of 2026-12-26). The suite is
// `sce-build/tests/fixtures/test_profile/unreadable_octets/`: its system port
// takes in the message of a stream, a length of two octets and the message
// behind it. The listener waits for a sign of life and steps over whatever else
// comes, by a receive any after its template; the reader has one branch, whose
// template matches every value of the message, and a timer. Three messages of
// two octets of length and what follows them are the inputs: a greeting whose
// header announces an extension that is not there; a carry of its head and its
// sequence number alone, which reads; and a carry whose one entry is cut short.
// The suite's own test cases replay the three from their traces, held to their
// expected logs by `the_corpus_replays_to_its_expected_logs.rs`; here each is
// handed to a case as a system adapter hands it. The suite and its
// configurations are what sce-codegen writes into
// the module `static_datamodel` (the build script of `sce-rust-scenarios`, tree
// `rust-static-datamodel`); only the system adapter, which plays the system
// under test, is written here.

use std::sync::PoisonError;

use sce_rust_runtime::test::{
    run_suite, run_suite_with_traces, CaseResult, Clock, Crossing, Duration, Features, GivenValues,
    Instant, LogKind, Recorded, RecordingAdapter, SystemAdapter, TestBed, TestCaseResult,
    TestSystemFailure, Verdict,
};
use sce_rust_scenarios::integration::static_datamodel::{
    unreadable_octets_listener_configuration, unreadable_octets_suite,
};

/// A test case of the listener, which steps over what is no sign of life.
const LISTENS: &str = "hears_the_sign_behind_a_cut_carry";

/// The test case of the reader, which takes any message that reads and no other.
const READS: &str = "leaves_a_cut_carry_at_the_head";

/// The name of the message's type in the test log: the codec's unit name.
const FRAME: &str = "unreadable_octets_frame";

/// How long each tester waits.
const PATIENCE: Duration = 1_000_000;

/// A greeting of twenty-three octets whose header sets the flag of a chain of
/// extensions, and whose octets end where the chain begins.
const GREETING_CUT: [u8; 25] = [
    0x17, 0x00, 0xE1, 0x09, 0xF1, 0xB9, 0xB3, 0x0A, 0xE4, 0xA0, 0x1F, 0x91, 0xC8, 0xDB, 0xC7, 0x27,
    0x19, 0x90, 0x51, 0xBB, 0xEC, 0x0A, 0x00, 0x08, 0x00,
];

/// [`GREETING_CUT`] as the test log writes octets.
const GREETING_CUT_HEX: &str = "1700E109F1B9B30AE4A01F91C8DBC727199051BBEC0A000800";

/// A carry of the sequence number 1 and no entry, which reads.
const CARRY_ALONE: [u8; 4] = [0x02, 0x00, 0x25, 0x01];

/// A carry of the sequence number 1 and an entry of its tag alone, cut short.
const CARRY_CUT: [u8; 5] = [0x03, 0x00, 0x25, 0x01, 0x04];

/// [`CARRY_CUT`] as the test log writes octets.
const CARRY_CUT_HEX: &str = "0300250104";

/// A sign of life.
const ALIVE: [u8; 3] = [0x01, 0x00, 0x04];

/// The system under test on the system port `sut`: it hands the run its frames
/// at the start, in their order, and is sent nothing.
struct Stream {
    frames: Vec<Vec<u8>>,
}

impl SystemAdapter for Stream {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        Ok(Clock::Virtual)
    }

    fn send(
        &mut self,
        system_port: &str,
        crossing: &Crossing,
        _now: Instant,
    ) -> Result<(), TestSystemFailure> {
        panic!("a tester sends nothing, and sent {crossing:?} to {system_port}");
    }

    fn next_input(
        &mut self,
        _until: Option<Instant>,
    ) -> Result<Option<Instant>, TestSystemFailure> {
        Ok((!self.frames.is_empty()).then_some(0))
    }

    fn take_inputs_due(
        &mut self,
        _now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
        Ok(self
            .frames
            .drain(..)
            .map(|octets| {
                (
                    "sut".to_string(),
                    Crossing::Octets {
                        type_name: FRAME.to_string(),
                        octets,
                    },
                )
            })
            .collect())
    }

    fn close(self: Box<Self>) -> Result<(), TestSystemFailure> {
        Ok(())
    }
}

/// The run of the test case `name` of the suite, whose system under test hands
/// it `frames`, through a recorder, with what the recorder saw cross.
fn run(name: &str, frames: &[&[u8]]) -> (CaseResult, Recorded) {
    let mut record = None;
    let results = run_suite(
        &unreadable_octets_suite::suite(),
        &Features::default(),
        |bed: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
            let handed = if bed.test_case == name { frames } else { &[] };
            let recorder = RecordingAdapter::wrapping(
                Box::new(Stream {
                    frames: handed.iter().map(|frame| frame.to_vec()).collect(),
                }),
                unreadable_octets_listener_configuration::CODECS,
            );
            if bed.test_case == name {
                record = Some(recorder.record());
            }
            Ok(Box::new(recorder))
        },
        &GivenValues::default(),
    )
    .expect("the suite declares no module parameter");
    let recorded = record
        .expect("the case was given its adapter")
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    (case_of(results, name), recorded)
}

/// The result of the test case `name` among `results`, the suite's.
fn case_of(results: Vec<CaseResult>, name: &str) -> CaseResult {
    results
        .into_iter()
        .find(|result| result.test_case == name)
        .unwrap_or_else(|| panic!("the suite executes {name}"))
}

/// The result of `case`, whose test case ended.
fn ended(case: &CaseResult) -> &TestCaseResult {
    case.end
        .result()
        .unwrap_or_else(|| panic!("the test case did not end: {:?}", case.end))
}

/// The canonical log of `case`, whose test case ended.
fn log_of(case: &CaseResult) -> String {
    ended(case).canonical_log(&unreadable_octets_suite::suite().name, &case.test_case)
}

/// The tail of a record of `kind` of octets `octets` that no codec read.
fn of_octets(kind: &str, octets: &str) -> String {
    format!("\"kind\":\"{kind}\",\"octets\":\"{octets}\",\"port\":\"sut\",\"type\":\"{FRAME}\"}}")
}

/// How many records of `kind` of the log `log` hold a value.
fn of_values(log: &str, kind: &str) -> usize {
    log.matches(&format!(
        "\"kind\":\"{kind}\",\"port\":\"sut\",\"type\":\"{FRAME}\",\"value\":"
    ))
    .count()
}

/// The lines of the run of `case` that say why octets could not be read.
fn reasons(case: &CaseResult) -> Vec<&str> {
    ended(case)
        .log
        .iter()
        .filter(|line| line.kind == LogKind::Unreadable)
        .map(|line| line.detail.as_str())
        .collect()
}

/// docs/adr/0102, amendment of 2026-12-26: a greeting whose header announces an
/// extension and holds none is octets the codec does not read. The receive any
/// takes it, so the tester goes on, and its verdict is the one it sets when
/// nothing else came.
#[test]
fn a_message_that_announces_what_it_does_not_hold_is_stepped_over() {
    let (case, _) = run(LISTENS, &[&GREETING_CUT]);
    assert_eq!(
        ended(&case).verdict,
        Verdict::Inconclusive,
        "{:?}",
        ended(&case).log
    );
    assert_eq!(ended(&case).ended_at, PATIENCE);
    let log = log_of(&case);
    for kind in ["message-detected", "message-received"] {
        let record = of_octets(kind, GREETING_CUT_HEX);
        assert_eq!(log.matches(&record).count(), 1, "{record} in {log}");
        assert_eq!(of_values(&log, kind), 0, "{log}");
    }
    let reasons = reasons(&case);
    assert_eq!(reasons.len(), 1, "{reasons:?}");
    assert!(
        reasons[0].starts_with(&format!("sut octets of '{FRAME}' that could not be read: ")),
        "{reasons:?}"
    );
}

/// docs/adr/0102, section 2.2: a carry of its head and its sequence number alone
/// holds a list of no entry, which its codec reads: it is a message, recorded by
/// its value, and the receive any takes it as it takes any other.
#[test]
fn a_message_of_its_head_alone_that_reads_is_a_value() {
    let (case, _) = run(LISTENS, &[&CARRY_ALONE]);
    assert_eq!(
        ended(&case).verdict,
        Verdict::Inconclusive,
        "{:?}",
        ended(&case).log
    );
    let log = log_of(&case);
    for kind in ["message-detected", "message-received"] {
        assert_eq!(of_values(&log, kind), 1, "{log}");
    }
    assert!(!log.contains("\"octets\""), "{log}");
    assert!(reasons(&case).is_empty(), "{:?}", reasons(&case));
    let (read, _) = run(READS, &[&CARRY_ALONE]);
    assert_eq!(
        ended(&read).verdict,
        Verdict::Pass,
        "{:?}",
        ended(&read).log
    );
}

/// docs/adr/0102, amendment of 2026-12-26: a carry whose entry is cut short is
/// taken by the receive any, and the sign of life behind it is matched by its
/// template: the case passes at the instant both came.
#[test]
fn the_message_behind_octets_no_codec_reads_is_matched() {
    let (case, _) = run(LISTENS, &[&CARRY_CUT, &ALIVE]);
    assert_eq!(
        ended(&case).verdict,
        Verdict::Pass,
        "{:?}",
        ended(&case).log
    );
    assert_eq!(ended(&case).ended_at, 0);
    let log = log_of(&case);
    for kind in ["message-detected", "message-received"] {
        let octets = log
            .find(&of_octets(kind, CARRY_CUT_HEX))
            .unwrap_or_else(|| panic!("the octets are recorded: {log}"));
        let alive = log
            .rfind(&format!("\"kind\":\"{kind}\",\"port\""))
            .unwrap_or_else(|| panic!("the sign of life is recorded: {log}"));
        assert!(octets < alive, "{log}");
        assert_eq!(of_values(&log, kind), 1, "{log}");
    }
}

/// docs/adr/0102, amendment of 2026-12-26: a template that matches every value
/// of the message (`<sce:any-value/>`) matches no octets that are none. A
/// component with no receive any leaves them at the head of its port, what comes
/// behind them waits, and its timer ends the wait.
#[test]
fn a_template_of_any_value_does_not_match_octets_no_codec_reads() {
    for (octets, hex) in [
        (&GREETING_CUT[..], GREETING_CUT_HEX),
        (&CARRY_CUT[..], CARRY_CUT_HEX),
    ] {
        let (case, _) = run(READS, &[octets, &ALIVE]);
        assert_eq!(
            ended(&case).verdict,
            Verdict::Fail,
            "{:?}",
            ended(&case).log
        );
        assert_eq!(ended(&case).ended_at, PATIENCE);
        let log = log_of(&case);
        assert!(log.contains(&of_octets("message-detected", hex)), "{log}");
        assert_eq!(of_values(&log, "message-detected"), 1, "{log}");
        assert!(!log.contains("message-received"), "{log}");
    }
    let (case, _) = run(READS, &[&ALIVE]);
    assert_eq!(
        ended(&case).verdict,
        Verdict::Pass,
        "{:?}",
        ended(&case).log
    );
}

/// docs/adr/0102, section 3 and the amendment of 2026-12-26: a recorder records
/// octets no codec reads as it records any others, and the record replays to
/// the run it records.
#[test]
fn a_record_of_octets_no_codec_reads_replays_to_its_run() {
    let suite = unreadable_octets_suite::suite();
    let (case, recorded) = run(LISTENS, &[&GREETING_CUT, &CARRY_CUT, &ALIVE]);
    assert_eq!(
        ended(&case).verdict,
        Verdict::Pass,
        "{:?}",
        ended(&case).log
    );
    assert_eq!(recorded.inputs.len(), 3);
    let trace = recorded.trace(&suite.name, LISTENS);
    let replayed = run_suite_with_traces(
        &suite,
        &Features::default(),
        |test_case: &str| {
            let mut trace = trace.clone();
            if test_case != LISTENS {
                trace.test_case = test_case.to_string();
                trace.inputs.clear();
            }
            Ok(trace)
        },
        &GivenValues::default(),
    )
    .expect("the suite declares no module parameter");
    assert_eq!(log_of(&case_of(replayed, LISTENS)), log_of(&case));
}
