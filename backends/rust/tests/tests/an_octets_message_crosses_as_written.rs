// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The octets message type generated in Rust (docs/adr/0102, amendment of
// 2026-12-23): the tester of `sce-build/tests/fixtures/test_profile/octets_message/`
// sends a specific template of `bytes[16]` on two ports whose types list the
// octets message type of that bound, each mapped to a system port. The codec
// door of the configuration hands the system adapter the octets as they are
// written, with no encode, and the test log writes each `message-sent` of the
// type `octets_16` with the octets in upper-case hex. The listener of the
// suite's second case takes the type in: a frame crosses to it as its octets,
// which no codec reads, the probe's octets are sent back and pass, any others
// fail, one past the bound of the type among them, whose record holds every one
// of its octets (amendment of 2026-12-26). The suite and its configurations are
// what sce-codegen writes into the module `static_datamodel` (the build script of
// `sce-rust-scenarios`, tree `rust-static-datamodel`); only the system adapter,
// which plays the system under test, is written here.

use std::sync::{Arc, Mutex, PoisonError};

use sce_rust_runtime::portable::{Inline, SceBytes};
use sce_rust_runtime::test::{
    run_suite, run_suite_with_traces, CaseResult, Clock, Crossing, Features, GivenValues, Instant,
    LogKind, Message, Recorded, RecordingAdapter, SystemAdapter, TestBed, TestCaseResult,
    TestSystemFailure, TraceMessage, TracePayload, Verdict,
};
use sce_rust_scenarios::integration::static_datamodel::{
    octets_message_configuration, octets_message_echo_configuration, octets_message_suite,
};

/// The test case whose tester sends the probe on two ports.
const SENDS: &str = "octets_message_case";

/// The test case whose listener takes one frame in.
const ECHOES: &str = "octets_message_echo_case";

/// The name of the octets message type of the two port types.
const OCTETS: &str = "octets_16";

/// The octets of the probe the tester sends, as its template writes them.
const PROBE: [u8; 4] = [0x00, 0xFF, 0x10, 0xA0];

/// What the system under test was sent: each system port and the crossing.
type Sent = Arc<Mutex<Vec<(String, Crossing)>>>;

/// The system under test: it hands the run its input at the start on the
/// system port `sut`, where it has one, and keeps what it is sent.
struct Sut {
    input: Option<Crossing>,
    sent: Sent,
}

impl SystemAdapter for Sut {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        Ok(Clock::Virtual)
    }

    fn send(
        &mut self,
        system_port: &str,
        crossing: &Crossing,
        _now: Instant,
    ) -> Result<(), TestSystemFailure> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((system_port.to_string(), crossing.clone()));
        Ok(())
    }

    fn next_input(
        &mut self,
        _until: Option<Instant>,
    ) -> Result<Option<Instant>, TestSystemFailure> {
        Ok(self.input.as_ref().map(|_| 0))
    }

    fn take_inputs_due(
        &mut self,
        _now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
        Ok(self
            .input
            .take()
            .map(|input| ("sut".to_string(), input))
            .into_iter()
            .collect())
    }

    fn close(self: Box<Self>) -> Result<(), TestSystemFailure> {
        Ok(())
    }
}

/// The result of `case`, whose test case ended.
fn ended(case: &CaseResult) -> &TestCaseResult {
    case.end
        .result()
        .unwrap_or_else(|| panic!("the test case did not end: {:?}", case.end))
}

/// The result of the test case `name` among `results`, the suite's two.
fn case_of<'r>(results: &'r [CaseResult], name: &str) -> &'r CaseResult {
    assert_eq!(results.len(), 2, "the suite executes two cases");
    results
        .iter()
        .find(|result| result.test_case == name)
        .unwrap_or_else(|| panic!("the suite executes {name}"))
}

/// The run of the test case `name` of the suite, its system under test handing
/// it `input`, with what the system under test was sent.
fn run(name: &str, input: Option<Crossing>) -> (CaseResult, Vec<(String, Crossing)>) {
    let sent = Sent::default();
    let results = run_suite(
        &octets_message_suite::suite(),
        &Features::default(),
        |bed: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
            Ok(Box::new(if bed.test_case == name {
                Sut {
                    input: input.clone(),
                    sent: sent.clone(),
                }
            } else {
                Sut {
                    input: None,
                    sent: Sent::default(),
                }
            }))
        },
        &GivenValues::default(),
    )
    .expect("the suite declares no module parameter");
    let sent = sent.lock().unwrap_or_else(PoisonError::into_inner).clone();
    (case_of(&results, name).clone(), sent)
}

/// The frame `octets` as the octets it is.
fn frame(octets: &[u8]) -> Crossing {
    Crossing::Octets {
        type_name: OCTETS.to_string(),
        octets: octets.to_vec(),
    }
}

/// The message of the octets message type that holds `octets`, as a sender
/// hands one: its canonical form is no part of what the door encodes.
fn message_of(octets: &[u8]) -> Message {
    let value: SceBytes<16, Inline> =
        SceBytes::from_slice(octets).expect("the octets fit the bound");
    Message::new(OCTETS, value, OCTETS, |_: &SceBytes<16, Inline>| {
        sce_rust_runtime::json::Value::Null
    })
}

/// docs/adr/0102, amendment of 2026-12-23: a message of the octets message
/// type crosses the system adapter as the octets its template writes, on each
/// system port, and the case passes.
#[test]
fn an_octets_message_crosses_as_the_octets_it_holds() {
    let (case, sent) = run(SENDS, None);
    let outcome = ended(&case);
    assert_eq!(outcome.verdict, Verdict::Pass, "{:?}", outcome.log);
    let crossed: Vec<(&str, &str, &[u8])> = sent
        .iter()
        .map(|(port, crossing)| match crossing {
            Crossing::Octets { type_name, octets } => {
                (port.as_str(), type_name.as_str(), octets.as_slice())
            }
            Crossing::Value(message) => panic!("{port} was sent a value: {message:?}"),
        })
        .collect();
    assert_eq!(
        crossed,
        [("sut", OCTETS, &PROBE[..]), ("aux", OCTETS, &PROBE[..])]
    );
}

/// docs/adr/0102, amendment of 2026-12-23: the test log writes each send of
/// the octets message type under its name, the value its octets in upper-case
/// hex, as every byte string of the log is written.
#[test]
fn the_log_writes_an_octets_message_by_its_type_and_its_octets() {
    let (case, _) = run(SENDS, None);
    let suite = octets_message_suite::suite();
    let log = ended(&case).canonical_log(&suite.name, &case.test_case);
    for port in ["sut", "aux"] {
        let sent = format!(
            "\"component\":\"mtc\",\"kind\":\"message-sent\",\"port\":\"{port}\",\"type\":\"{OCTETS}\",\"value\":\"00FF10A0\"}}"
        );
        assert!(log.contains(&sent), "{sent} in {log}");
    }
}

/// docs/adr/0102, amendment of 2026-12-23: the door encodes a message of the
/// octets message type as the octets it holds, of any length up to its bound,
/// the empty one among them.
#[test]
fn the_door_hands_on_the_octets_a_message_holds() {
    for octets in [&[][..], &PROBE[..], &[0x5A; 16][..]] {
        let encoded = (octets_message_configuration::CODECS.encode)(&message_of(octets))
            .expect("the octets message type is carried by the configuration")
            .unwrap_or_else(|refusal| panic!("the octets cross: {refusal}"));
        assert_eq!(encoded, octets);
    }
}

/// docs/adr/0102, amendment of 2026-12-23: a frame of the octets message type
/// is received as the octets it is, whether the system under test hands the
/// run its octets or its value; the listener's template of `bytes[16]` matches
/// it, and the log writes what the port took in under the type's name.
#[test]
fn a_frame_is_received_as_the_octets_it_is() {
    let suite = octets_message_suite::suite();
    for input in [frame(&PROBE), Crossing::Value(message_of(&PROBE))] {
        let (case, sent) = run(ECHOES, Some(input));
        assert_eq!(
            ended(&case).verdict,
            Verdict::Pass,
            "{:?}",
            ended(&case).log
        );
        assert_eq!(sent.len(), 1, "{sent:?}");
        let (port, Crossing::Octets { type_name, octets }) = &sent[0] else {
            panic!("the probe is sent back as its octets: {sent:?}");
        };
        assert_eq!(
            (port.as_str(), type_name.as_str(), octets.as_slice()),
            ("sut", OCTETS, &PROBE[..])
        );
        let log = ended(&case).canonical_log(&suite.name, &case.test_case);
        let taken = format!("\"type\":\"{OCTETS}\",\"value\":\"00FF10A0\"}}");
        assert!(
            log.matches(&taken).count() >= 2,
            "the frame taken in and the frame sent back: {log}"
        );
    }
}

/// docs/adr/0102, amendment of 2026-12-23: a frame of other octets does not
/// match the template of the probe and is taken by the branch that names no
/// template: one octet fewer, the empty frame, and one of the bound's length.
#[test]
fn a_frame_of_other_octets_is_not_the_probe() {
    for octets in [&PROBE[..3], &[][..], &[0x5A; 16][..]] {
        let (case, sent) = run(ECHOES, Some(frame(octets)));
        assert_eq!(
            ended(&case).verdict,
            Verdict::Fail,
            "{octets:02X?}: {:?}",
            ended(&case).log
        );
        assert!(sent.is_empty(), "{sent:?}");
    }
}

/// docs/adr/0102, amendment of 2026-12-26: a frame past the bound of the type is
/// no message of it, and is none cut to its bound either. The branch that names
/// no template takes it, and the case fails as on any other octets; both of its
/// records hold all seventeen octets, whose count is the length the frame came
/// in, and the run's own line names that length and the bound it is past.
#[test]
fn a_frame_past_the_bound_is_received_whole_and_by_no_template() {
    let long = [&PROBE[..], &[0x5A; 13][..]].concat();
    assert_eq!(long.len(), 17);
    let (case, sent) = run(ECHOES, Some(frame(&long)));
    assert_eq!(
        ended(&case).verdict,
        Verdict::Fail,
        "{:?}",
        ended(&case).log
    );
    assert!(sent.is_empty(), "{sent:?}");
    let log = ended(&case).canonical_log(&octets_message_suite::suite().name, &case.test_case);
    for kind in ["message-detected", "message-received"] {
        let record = format!(
            "\"kind\":\"{kind}\",\"octets\":\"00FF10A0{}\",\"port\":\"sut\",\"type\":\"{OCTETS}\"}}",
            "5A".repeat(13)
        );
        assert!(log.contains(&record), "{record} in {log}");
    }
    let lines: Vec<&str> = ended(&case)
        .log
        .iter()
        .filter(|line| line.kind == LogKind::Unreadable)
        .map(|line| line.detail.as_str())
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("a frame of 17 octets is past the 16 'octets_16' holds"),
        "{lines:?}"
    );
}

/// docs/adr/0102, amendment of 2026-12-23: the door decodes a frame into the
/// message that holds its octets, up to the bound of the type; the door of the
/// configuration that only sends the type decodes none.
#[test]
fn the_door_reads_a_frame_as_the_octets_it_is() {
    for octets in [&[][..], &PROBE[..], &[0x5A; 16][..]] {
        let message = (octets_message_echo_configuration::CODECS.decode)(OCTETS, octets)
            .expect("the configuration takes the octets message type in")
            .unwrap_or_else(|refusal| panic!("the octets are read: {refusal}"));
        assert_eq!(message.type_name(), OCTETS);
        let value = message
            .value_as::<SceBytes<16, Inline>>()
            .expect("the message holds the octets");
        assert_eq!(value.as_slice(), octets);
    }
    assert!(
        (octets_message_echo_configuration::CODECS.decode)(OCTETS, &[0; 17])
            .expect("the configuration takes the octets message type in")
            .is_err()
    );
    assert!((octets_message_configuration::CODECS.decode)(OCTETS, &PROBE).is_none());
}

/// docs/adr/0102, section 3 and the amendment of 2026-12-23: a recorder records
/// the frame the listener takes in and the one it sends back as their octets,
/// and the record replays to the run it records; so does a trace that gives
/// the frame as its value, the canonical form of its octets.
#[test]
fn a_recorded_frame_replays_to_its_run() {
    let suite = octets_message_suite::suite();
    let mut record = None;
    let results = run_suite(
        &suite,
        &Features::default(),
        |bed: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
            if bed.test_case != ECHOES {
                return Ok(Box::new(Sut {
                    input: None,
                    sent: Sent::default(),
                }));
            }
            let sut = Sut {
                input: Some(frame(&PROBE)),
                sent: Sent::default(),
            };
            let recorder = RecordingAdapter::wrapping(
                Box::new(sut),
                octets_message_echo_configuration::CODECS,
            );
            record = Some(recorder.record());
            Ok(Box::new(recorder))
        },
        &GivenValues::default(),
    )
    .expect("the suite declares no module parameter");
    let recorded: Recorded = record
        .expect("the case was given its adapter")
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let crossed = [TraceMessage {
        at: 0,
        port: "sut".to_string(),
        message_type: OCTETS.to_string(),
        payload: TracePayload::Octets(PROBE.to_vec()),
    }];
    assert_eq!(recorded.inputs, crossed);
    assert_eq!(recorded.outputs, crossed);

    let run = case_of(&results, ECHOES);
    let of_octets = recorded.trace(&suite.name, ECHOES);
    let mut of_value = of_octets.clone();
    of_value.inputs[0].payload =
        TracePayload::Value(sce_rust_runtime::json::Value::Text("00FF10A0".to_string()));
    for trace in [of_octets, of_value] {
        let replayed = run_suite_with_traces(
            &suite,
            &Features::default(),
            |test_case: &str| {
                let mut trace = trace.clone();
                if test_case != ECHOES {
                    trace.test_case = test_case.to_string();
                    trace.inputs.clear();
                    trace.outputs = None;
                }
                Ok(trace)
            },
            &GivenValues::default(),
        )
        .expect("the suite declares no module parameter");
        assert_eq!(
            ended(case_of(&replayed, ECHOES)).canonical_log(&suite.name, ECHOES),
            ended(run).canonical_log(&suite.name, ECHOES),
            "the trace replays to the run it records"
        );
    }
}
