// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A recorded input trace replayed by the test profile's runtime
// (docs/SCE_TTCN3_LANE.md §10; docs/SCE_TEST_PROFILE.md §3.2, §3.3, §12.4):
// the trace is read from its canonical text, each value by the reader of its
// configuration, written here by hand as the unit of a test configuration
// generates it (`input`, over `sce_rust_runtime::test::from_canonical`); the
// player delivers each input at its instant, in the trace's order, and the run
// writes the one test log the trace and the document determine. A trace that
// does not fit the configuration is a failure of the test system, which leaves
// the test case with no verdict and no log, naming why. A message of a codec type crosses as its octets, which
// the run decodes and encodes through the configuration's codec door, written
// here by hand as a codec of one octet (docs/adr/0102, sections 2.2 and 2.3).
// Octets the codec does not read stand in the queue of their port as they came,
// matched by no template and taken by a receive any (amendment of 2026-12-26).

// The test profile's runtime is the `std` profile's.
#![cfg(feature = "std")]

use std::sync::{Arc, Mutex, PoisonError};

use sce_rust_runtime::json::Value;
use sce_rust_runtime::test::{
    canonical, from_canonical, receives, run_suite_with_traces, CaseResult, CodecRefusal, Codecs,
    ComponentContext, ComponentMachine, Configuration, Crossing, Endpoint, Execute, FailedRun,
    FailureClass, Features, GivenValues, LogKind, MachineFactory, Message, MessageContent,
    ModuleParameters, RecordingAdapter, RunFailure, Suite, TestCase, TestCaseEnd, TestCaseResult,
    TestCaseRun, TestLogEvent, TestLogRecord, Trace, TraceAdapter, TracePayload, TraceRefusal,
    Verdict,
};

/// The deadline the asker waits for its last reply within.
const DEADLINE: i64 = 1000;

/// What a component does when it starts, or on a snapshot; true when it ends
/// it, as entering a top-level final does.
type Step = fn(&ComponentContext) -> bool;

/// A component written by hand, as the runtime's own tests write one.
struct Scripted {
    on_start: Step,
    on_snapshot: Step,
    context: Option<ComponentContext>,
    ended: bool,
}

impl ComponentMachine for Scripted {
    fn start(&mut self, context: ComponentContext) {
        self.ended = (self.on_start)(&context);
        self.context = Some(context);
    }

    fn deliver_snapshot(&mut self) {
        let context = self
            .context
            .clone()
            .expect("a snapshot is delivered only to a started machine");
        self.ended = (self.on_snapshot)(&context);
    }

    fn terminated(&self) -> bool {
        self.ended
    }
}

/// The request the asker sends, a record of no field.
fn request() -> Message {
    Message::new("request", (), "request", |_: &()| Value::Object(Vec::new()))
}

/// A reply, a record of one number, `n`, in the canonical form of the test log.
fn reply_canonical(n: &u32) -> Value {
    canonical::record([("n", Some(canonical::integer(*n)))])
}

/// The reader of the inputs of the asker's configuration, as the unit of a
/// test configuration generates it: the system port `sut` takes the record
/// `reply`, read from its canonical form.
fn read_input(
    system_port: &str,
    type_name: &str,
    payload: &TracePayload,
) -> Result<Crossing, TraceRefusal> {
    match (system_port, type_name) {
        ("sut", "reply") => {
            let n = read_n(payload.value_of(type_name)?, "reply")?;
            Ok(Crossing::Value(Message::new(
                "reply",
                n,
                "reply",
                reply_canonical,
            )))
        }
        _ => Err(TraceRefusal::not_an_input(system_port, type_name, &["sut"])),
    }
}

/// The number `n` of a record of the type `what`, read from its canonical
/// form.
fn read_n(value: &Value, what: &str) -> Result<u32, TraceRefusal> {
    let record = from_canonical::record(value, &["n"], what)?;
    let at = format!("{what}.n");
    from_canonical::integer(from_canonical::field(record, "n", &at)?, &at)
}

/// A frame of `n`, the message of the codec type `frame`: its record view is
/// the record of one number, as a reply's is.
fn frame(n: u32) -> Message {
    Message::new("frame", n, "frame", reply_canonical)
}

/// The reader of the inputs of the configuration whose system port `sut`
/// carries the codec type `frame`: a value read from its canonical form, or
/// the octets as the trace gives them, which the run decodes.
fn read_frame_input(
    system_port: &str,
    type_name: &str,
    payload: &TracePayload,
) -> Result<Crossing, TraceRefusal> {
    match (system_port, type_name) {
        ("sut", "frame") => Ok(match payload {
            TracePayload::Value(value) => Crossing::Value(frame(read_n(value, "frame")?)),
            TracePayload::Octets(octets) => Crossing::Octets {
                type_name: type_name.to_string(),
                octets: octets.clone(),
            },
        }),
        _ => Err(TraceRefusal::not_an_input(system_port, type_name, &["sut"])),
    }
}

/// The decode of a frame: one octet, its number; 0xFF is no frame. Fewer
/// octets are a frame cut short, and more leave an octet unread.
fn decode_frame(type_name: &str, octets: &[u8]) -> Option<Result<Message, CodecRefusal>> {
    (type_name == "frame").then(|| match octets {
        [] => Err("the frame is cut short".to_string()),
        [0xff] => Err("0xFF is no frame".to_string()),
        [n] => Ok(frame(u32::from(*n))),
        _ => Err("an octet is left over".to_string()),
    })
}

/// The encode of a frame: its number as one octet, below 0xFF.
fn encode_frame(message: &Message) -> Option<Result<Vec<u8>, CodecRefusal>> {
    (message.type_name() == "frame").then(|| {
        let n = *message.value_as::<u32>().expect("a frame holds its number");
        u8::try_from(n)
            .ok()
            .filter(|octet| *octet != 0xff)
            .map(|octet| vec![octet])
            .ok_or_else(|| format!("{n} is past the octets of a frame"))
    })
}

/// The codec door of the configuration that carries frames.
const FRAMES: Codecs = Codecs {
    decode: decode_frame,
    encode: encode_frame,
};

/// The asker sends its request and waits for the reply of 8 within its
/// deadline, taking each reply as it comes: the reply of 8 passes, the
/// deadline fails.
fn asks(context: &ComponentContext) -> bool {
    context.send("p", request());
    context.start_timer("deadline", DEADLINE);
    false
}

fn waits(context: &ComponentContext) -> bool {
    if context.snapshot_present("p") {
        let reply = context.receive("p");
        if reply.value_as::<u32>() != Some(&8) {
            return false;
        }
        context.stop_timer("deadline");
        context.setverdict(Verdict::Pass, "");
        return true;
    }
    if context.timed_out("deadline") {
        context.timeout("deadline");
        context.setverdict(Verdict::Fail, "no reply in time");
        return true;
    }
    false
}

fn machine_of(component_type: &str) -> Option<Box<dyn ComponentMachine>> {
    (component_type == "Asker").then(|| {
        Box::new(Scripted {
            on_start: asks,
            on_snapshot: waits,
            context: None,
            ended: false,
        }) as Box<dyn ComponentMachine>
    })
}

/// The asker alone, its port `p` mapped to the system port `sut`.
fn configuration() -> Configuration {
    Configuration {
        mtc_type: "Asker".to_string(),
        ports_of_type: [("Asker".to_string(), vec!["p".to_string()])].into(),
        timers_of_type: [("Asker".to_string(), vec!["deadline".to_string()])].into(),
        capacities_of_type: Default::default(),
        mappings: vec![(Endpoint::new("mtc", "p"), "sut".to_string())],
        ..Configuration::default()
    }
}

fn factory() -> MachineFactory {
    Arc::new(machine_of)
}

/// The suite of the one test case `asks_twice`.
fn suite() -> Suite {
    Suite {
        name: "traced_suite".to_string(),
        version: None,
        source_hash: None,
        features: Vec::new(),
        module_parameters: Vec::new(),
        executes: vec![Execute {
            test_case: TestCase {
                name: "asks_twice".to_string(),
                description: None,
                configuration: configuration(),
                machines: factory(),
                module_parameters: Vec::new(),
                system_ports: Vec::new(),
                inputs: read_input,
                codecs: Codecs::NONE,
            },
            guard: None,
            max_rounds: None,
            selection: None,
        }],
    }
}

/// The trace of `asks_twice` whose inputs are `inputs`, each written as the
/// trace writes an input.
fn trace_of(inputs: &[&str]) -> String {
    format!(
        "{{\"inputs\":[{}],\"schema\":\"sce-test-trace.v1\",\"suite\":\"traced_suite\",\
         \"test_case\":\"asks_twice\"}}\n",
        inputs.join(",")
    )
}

/// An input of a reply of `n`, at `at`, on `port`.
fn reply_at(at: &str, port: &str, n: &str) -> String {
    format!(
        "{{\"at\":\"{at}\",\"port\":\"{port}\",\"type\":\"reply\",\"value\":{{\"n\":\"{n}\"}}}}"
    )
}

/// The suite's run of its one test case against `trace`.
fn replayed(trace: &str) -> CaseResult {
    run_suite_with_traces(
        &suite(),
        &Features::default(),
        |_: &str| Trace::parse(trace),
        &GivenValues::default(),
    )
    .expect("nothing is asked that does not fit")
    .remove(0)
}

/// Why `case` failed before it started, with no verdict, no record and no test
/// log, for a trace that does not fit it.
fn unfit(case: CaseResult) -> String {
    assert_eq!(case.verdict(), None);
    assert_eq!(case.canonical_log("traced_suite"), None);
    let TestCaseEnd::Failed(run) = case.end else {
        panic!("the test case was run: {:?}", case.end);
    };
    let detail = run.failure.detail.clone();
    assert_eq!(
        run,
        FailedRun {
            failed_at: 0,
            log: Vec::new(),
            records: Vec::new(),
            failure: RunFailure {
                class: FailureClass::TraceUnfit,
                system_port: None,
                detail: detail.clone(),
            },
            close_failure: None,
        }
    );
    detail
}

/// The result of `case`, whose test case ended.
fn ended(case: CaseResult) -> TestCaseResult {
    match case.end {
        TestCaseEnd::Ended(result) => result,
        end @ (TestCaseEnd::Stopped(_) | TestCaseEnd::Failed(_)) => {
            panic!("the test case did not end: {end:?}")
        }
    }
}

/// The test log of a run of `asks_twice`.
fn log_of(result: &TestCaseResult) -> String {
    result.canonical_log("traced_suite", "asks_twice")
}

/// §3.2 step 2, §3.3, §12.4, §12.5: the whole log of a replay. Time advances
/// to the trace's instant, 300, before the deadline; both replies of that
/// instant are queued in the trace's order, each recorded as it is queued
/// (docs/adr/0102, section 2.4), and taken in two rounds at 300, the first of
/// 7, which the asker takes and goes on waiting, then of 8, which passes.
#[test]
fn a_replayed_trace_writes_the_log_its_inputs_determine() {
    let trace = trace_of(&[&reply_at("300", "sut", "7"), &reply_at("300", "sut", "8")]);
    let case = replayed(&trace);
    assert_eq!(case.test_case, "asks_twice");
    assert_eq!(
        log_of(&ended(case)),
        concat!(
            "{\"records\":[",
            "{\"at\":\"0\",\"kind\":\"test-case-started\"},",
            "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"component-created\",\"type\":\"Asker\"},",
            "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"message-sent\",\"port\":\"p\",",
            "\"type\":\"request\",\"value\":{}},",
            "{\"at\":\"0\",\"component\":\"mtc\",\"duration_us\":\"1000\",\"kind\":\"timer-started\",",
            "\"timer\":\"deadline\"},",
            "{\"at\":\"300\",\"component\":\"mtc\",\"kind\":\"message-detected\",\"port\":\"p\",",
            "\"type\":\"reply\",\"value\":{\"n\":\"7\"}},",
            "{\"at\":\"300\",\"component\":\"mtc\",\"kind\":\"message-detected\",\"port\":\"p\",",
            "\"type\":\"reply\",\"value\":{\"n\":\"8\"}},",
            "{\"at\":\"300\",\"component\":\"mtc\",\"kind\":\"message-received\",\"port\":\"p\",",
            "\"type\":\"reply\",\"value\":{\"n\":\"7\"}},",
            "{\"at\":\"300\",\"component\":\"mtc\",\"kind\":\"message-received\",\"port\":\"p\",",
            "\"type\":\"reply\",\"value\":{\"n\":\"8\"}},",
            "{\"at\":\"300\",\"component\":\"mtc\",\"kind\":\"timer-stopped\",\"timer\":\"deadline\"},",
            "{\"at\":\"300\",\"component\":\"mtc\",\"kind\":\"verdict-set\",\"verdict\":\"pass\"},",
            "{\"at\":\"300\",\"component\":\"mtc\",\"kind\":\"component-done\",\"verdict\":\"pass\"},",
            "{\"at\":\"300\",\"kind\":\"test-case-ended\",\"verdict\":\"pass\"}",
            "],\"schema\":\"sce-test-log.v1\",\"suite\":\"traced_suite\",",
            "\"test_case\":\"asks_twice\",\"verdict\":\"pass\"}",
        )
    );
}

/// §3.3: when no branch can fire the clock advances to the earlier of the
/// trace's next instant and the next timer expiry, so a reply due after the
/// deadline is never delivered; the player records what the asker sent to the
/// system port, at its instant.
#[test]
fn the_clock_advances_to_the_earlier_of_the_next_input_and_the_next_expiry() {
    let trace = Trace::parse(&trace_of(&[&reply_at("2000", "sut", "8")])).expect("a trace");
    let adapter = TraceAdapter::replaying(&trace, read_input).expect("the trace fits");
    let sent = adapter.sent();
    let result = TestCaseRun::new(
        configuration(),
        factory(),
        Box::new(adapter),
        None,
        ModuleParameters::default(),
    )
    .run()
    .expect("a player never fails");
    assert_eq!(result.verdict, Verdict::Fail, "{:?}", result.log);
    assert_eq!(result.ended_at, DEADLINE);
    assert!(result.log.iter().all(|line| line.kind != LogKind::Receive));
    let sent = sent.lock().expect("the record of what was sent");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].at, 0);
    assert_eq!(sent[0].system_port, "sut");
    assert_eq!(sent[0].crossing.type_name(), "request");
    assert!(matches!(&sent[0].crossing, Crossing::Value(_)));
}

/// docs/SCE_TTCN3_LANE.md §10.2, docs/SCE_TEST_PROFILE.md §12.4: a trace whose
/// value does not belong to its type is refused before the run, naming the
/// input and the field, and the test case has no verdict and no test log.
#[test]
fn a_value_that_does_not_belong_to_its_type_is_refused_by_name() {
    assert_eq!(
        unfit(replayed(&trace_of(&[&reply_at("300", "sut", "seven")]))),
        "the trace is refused: input 0, at 300: reply.n: 'seven' is not the text of an \
         integer's decimal digits"
    );
}

/// docs/SCE_TTCN3_LANE.md §10.2: an input on a port the configuration does not
/// have, or of a type its port does not take, a field the record does not
/// declare, a trace of another test case and a trace not given each leave the
/// test case with no verdict, naming why.
#[test]
fn a_trace_that_does_not_fit_the_test_case_is_refused_by_name() {
    let refused = |trace: String| unfit(replayed(&trace));
    assert!(refused(trace_of(&[&reply_at("0", "oracle", "8")]))
        .ends_with("'oracle' is not a system port of the test case's configuration"));
    assert!(refused(trace_of(&[
        &reply_at("0", "sut", "8").replace("reply", "request")
    ]))
    .ends_with("'request' is not on the `in` list of the type of the system port 'sut'"));
    assert!(refused(trace_of(&[
        &reply_at("0", "sut", "8").replace("\"n\"", "\"m\"")
    ]))
    .ends_with("reply: 'm' is no field of its record"));
    assert_eq!(
        refused(trace_of(&[]).replace("asks_twice", "asks_once")),
        "the trace is of the test case 'asks_once' of the suite 'traced_suite'"
    );

    let unread = run_suite_with_traces(
        &suite(),
        &Features::default(),
        |test_case: &str| Err(TraceRefusal::new(format!("no trace of {test_case}"))),
        &GivenValues::default(),
    )
    .expect("nothing is asked that does not fit")
    .remove(0);
    assert_eq!(
        unfit(unread),
        "the trace is refused: no trace of asks_twice"
    );
}

/// docs/adr/0102, section 2.1: only a message of a codec type is given as its
/// octets; an input of an event schema that holds octets is refused before the
/// run, naming its type.
#[test]
fn the_octets_of_an_event_schema_are_refused_by_name() {
    assert_eq!(
        unfit(replayed(&trace_of(&[
            "{\"at\":\"0\",\"octets\":\"08\",\"port\":\"sut\",\"type\":\"reply\"}",
        ]))),
        "the trace is refused: input 0, at 0: 'reply' is no codec type, and only a message of a \
         codec type is given as its octets"
    );
}

/// A component of the type `Asker` that starts with `on_start` and does
/// `on_snapshot` on each snapshot.
fn framing(on_start: Step, on_snapshot: Step) -> MachineFactory {
    Arc::new(move |component_type: &str| {
        (component_type == "Asker").then(|| {
            Box::new(Scripted {
                on_start,
                on_snapshot,
                context: None,
                ended: false,
            }) as Box<dyn ComponentMachine>
        })
    })
}

/// The suite of the one test case `asks_twice`, whose system port carries the
/// codec type `frame`, its component started with `on_start` and doing
/// `on_snapshot` on each snapshot.
fn frame_suite(on_start: Step, on_snapshot: Step) -> Suite {
    Suite {
        name: "traced_suite".to_string(),
        version: None,
        source_hash: None,
        features: Vec::new(),
        module_parameters: Vec::new(),
        executes: vec![Execute {
            test_case: TestCase {
                name: "asks_twice".to_string(),
                description: None,
                configuration: configuration(),
                machines: framing(on_start, on_snapshot),
                module_parameters: Vec::new(),
                system_ports: Vec::new(),
                inputs: read_frame_input,
                codecs: FRAMES,
            },
            guard: None,
            max_rounds: None,
            selection: None,
        }],
    }
}

/// An input of the codec type `frame` at 300 on `sut` that holds `held`, a
/// member of an input as the trace writes it.
fn frame_at_300(held: &str) -> String {
    trace_of(&[&frame_input(held)])
}

/// The one input of [`frame_at_300`].
fn frame_input(held: &str) -> String {
    format!("{{\"at\":\"300\",{held},\"port\":\"sut\",\"type\":\"frame\"}}")
}

/// The run of the frame suite against `trace`, its asker sending its request
/// first and taking each frame as it comes.
fn replayed_frames(trace: &str) -> TestCaseResult {
    replayed_by(waits, trace)
}

/// The run of the frame suite against `trace`, its asker sending its request
/// first and doing `on_snapshot` on each snapshot.
fn replayed_by(on_snapshot: Step, trace: &str) -> TestCaseResult {
    ended(
        run_suite_with_traces(
            &frame_suite(asks, on_snapshot),
            &Features::default(),
            |_: &str| Trace::parse(trace),
            &GivenValues::default(),
        )
        .expect("nothing is asked that does not fit")
        .remove(0),
    )
}

/// docs/adr/0102, sections 2.2 and 2.4 (C-6): an input of a codec type given
/// as its octets is decoded at its instant and replays to the log the same
/// input given as its value writes, which the run encodes and decodes; both
/// are recorded as they are queued and as they are received.
#[test]
fn an_octets_input_replays_to_the_log_its_value_writes() {
    let by_octets = replayed_frames(&frame_at_300("\"octets\":\"08\""));
    assert_eq!(by_octets.verdict, Verdict::Pass, "{:?}", by_octets.log);
    let by_value = replayed_frames(&trace_of(&[
        "{\"at\":\"300\",\"port\":\"sut\",\"type\":\"frame\",\"value\":{\"n\":\"8\"}}",
    ]));
    let log = log_of(&by_octets);
    assert_eq!(log, log_of(&by_value));
    for kind in ["message-detected", "message-received"] {
        let record = format!(
            "{{\"at\":\"300\",\"component\":\"mtc\",\"kind\":\"{kind}\",\"port\":\"p\",\
             \"type\":\"frame\",\"value\":{{\"n\":\"8\"}}}}"
        );
        assert!(log.contains(&record), "{record} in {log}");
    }
}

/// The asker waits for a frame of 8 within its deadline and steps over
/// whatever else comes: its receive any stands after its template.
fn steps_over(context: &ComponentContext) -> bool {
    if receives::<u32>(context, "p", "frame", |n| *n == 8) {
        context.receive("p");
        context.setverdict(Verdict::Pass, "");
        return true;
    }
    if context.snapshot_present("p") {
        context.receive_any("p");
        return false;
    }
    if context.timed_out("deadline") {
        context.timeout("deadline");
        context.setverdict(Verdict::Fail, "no reply in time");
        return true;
    }
    false
}

/// The asker takes any frame within its deadline: its template matches every
/// value of the type, and it has no receive any.
fn takes_any_frame(context: &ComponentContext) -> bool {
    if receives::<u32>(context, "p", "frame", |_| true) {
        context.receive("p");
        context.setverdict(Verdict::Pass, "");
        return true;
    }
    if context.timed_out("deadline") {
        context.timeout("deadline");
        context.setverdict(Verdict::Fail, "no reply in time");
        return true;
    }
    false
}

/// The octets of the frames no decode reads, as a trace spells them, each with
/// the codec's words for why: refused, cut short, and one octet left over.
const UNREADABLE: [(&str, &str); 3] = [
    ("FF", "0xFF is no frame"),
    ("", "the frame is cut short"),
    ("0809", "an octet is left over"),
];

/// The record of `kind` at 300 of octets `octets` that no codec read.
fn unreadable_record(kind: &str, octets: &str) -> String {
    format!(
        "{{\"at\":\"300\",\"component\":\"mtc\",\"kind\":\"{kind}\",\"octets\":\"{octets}\",\
         \"port\":\"p\",\"type\":\"frame\"}}"
    )
}

/// docs/adr/0102, amendment of 2026-12-26: octets the codec refuses, octets cut
/// short and octets with one left over stand in the queue as they came. No
/// template of the frame matches them, a receive any after it takes them, and
/// the frame of 8 behind them is matched: the test case passes. Both records
/// write the octets and no value, and the reason is in the run's own log and
/// not in the canonical one.
#[test]
fn octets_no_codec_reads_are_taken_by_a_receive_any() {
    for (octets, why) in UNREADABLE {
        let case = replayed_by(
            steps_over,
            &trace_of(&[
                &frame_input(&format!("\"octets\":\"{octets}\"")),
                &frame_input("\"octets\":\"08\""),
            ]),
        );
        assert_eq!(case.verdict, Verdict::Pass, "{octets}: {:?}", case.log);
        assert_eq!(case.ended_at, 300);
        let log = log_of(&case);
        for kind in ["message-detected", "message-received"] {
            let record = unreadable_record(kind, octets);
            assert_eq!(log.matches(&record).count(), 1, "{record} in {log}");
        }
        assert!(
            !log.contains(why),
            "the reason is no part of the log: {log}"
        );
        let lines: Vec<&str> = case
            .log
            .iter()
            .filter(|line| line.kind == LogKind::Unreadable)
            .map(|line| line.detail.as_str())
            .collect();
        assert_eq!(
            lines,
            [format!("p octets of 'frame' that could not be read: {why}")]
        );
        assert!(case.log.iter().all(|line| line.kind != LogKind::Error));
    }
}

/// docs/adr/0102, amendment of 2026-12-26: a template that matches every value
/// of its type matches no octets that are none, so without a receive any they
/// stay at the head of the port, a frame that reads waits behind them, and the
/// deadline ends the wait. No record says they were received.
#[test]
fn a_receive_with_a_template_leaves_octets_no_codec_reads_at_the_head() {
    for (octets, _) in UNREADABLE {
        let case = replayed_by(
            takes_any_frame,
            &trace_of(&[
                &frame_input(&format!("\"octets\":\"{octets}\"")),
                &frame_input("\"octets\":\"08\""),
            ]),
        );
        assert_eq!(case.verdict, Verdict::Fail, "{octets}: {:?}", case.log);
        assert_eq!(case.ended_at, DEADLINE);
        let log = log_of(&case);
        assert!(
            log.contains(&unreadable_record("message-detected", octets)),
            "{log}"
        );
        assert_eq!(log.matches("message-detected").count(), 2, "{log}");
        assert!(!log.contains("message-received"), "{log}");
    }
    let read = replayed_by(takes_any_frame, &frame_at_300("\"octets\":\"08\""));
    assert_eq!(read.verdict, Verdict::Pass, "{:?}", read.log);
}

/// docs/adr/0102, amendment of 2026-12-26: a sink of the run's records is
/// handed the reason with the octets, which the canonical log leaves out, and
/// a recorder that saw the octets cross records a trace that replays to the
/// same log.
#[test]
fn a_sink_is_handed_the_reason_and_a_record_replays_the_octets() {
    let trace = Trace::parse(&trace_of(&[
        &frame_input("\"octets\":\"0809\""),
        &frame_input("\"octets\":\"08\""),
    ]))
    .expect("a trace");
    let player = TraceAdapter::replaying(&trace, read_frame_input).expect("the trace fits");
    let recorder = RecordingAdapter::wrapping(Box::new(player), FRAMES);
    let recorded = recorder.record();
    let handed = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&handed);
    let result = TestCaseRun::new(
        configuration(),
        framing(asks, steps_over),
        Box::new(recorder),
        None,
        ModuleParameters::default(),
    )
    .with_codecs(FRAMES)
    .with_record_sink(Box::new(move |record: &TestLogRecord| {
        kept.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(record.event.clone());
    }))
    .run()
    .expect("a player never fails");
    assert_eq!(result.verdict, Verdict::Pass, "{:?}", result.log);
    let unreadable = MessageContent::Unreadable {
        octets: vec![0x08, 0x09],
        why: "an octet is left over".to_string(),
    };
    let of_octets: Vec<&'static str> = handed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|event| match event {
            TestLogEvent::MessageDetected { content, .. }
            | TestLogEvent::MessageReceived { content, .. } => *content == unreadable,
            _ => false,
        })
        .map(TestLogEvent::kind)
        .collect();
    assert_eq!(of_octets, ["message-detected", "message-received"]);

    let recorded = recorded
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .trace("traced_suite", "asks_twice");
    assert_eq!(recorded.inputs, trace.inputs);
    let of_record = replayed_by(steps_over, &recorded.canonical_text());
    let of_trace = replayed_by(steps_over, &trace.canonical_text());
    assert_eq!(log_of(&of_record), log_of(&of_trace));
}

/// docs/adr/0102, amendment of 2026-12-26: a machine whose branch takes a
/// message a template matched takes a message, so one that takes octets no
/// codec read by that call, as a receive any does by its own, is no machine of
/// the profile: the call panics, naming the component and the port.
#[test]
#[should_panic(expected = "mtc takes octets of 'frame' on 'p' by a receive with a template")]
fn octets_no_codec_reads_are_not_taken_by_a_receive_with_a_template() {
    replayed_frames(&frame_at_300("\"octets\":\"FF\""));
}

/// docs/adr/0102, section 2.3 (C-6), as amended 2026-12-26: a value handed for
/// a codec type that its codec refuses holds no octets of the system under
/// test, and ends the test case with `error` at the input's instant, the error
/// the component's the port is mapped to; nothing of it is delivered.
#[test]
fn an_input_value_its_codec_refuses_ends_the_test_case_with_error() {
    let refused = replayed_frames(&trace_of(&[
        "{\"at\":\"300\",\"port\":\"sut\",\"type\":\"frame\",\"value\":{\"n\":\"300\"}}",
    ]));
    assert_refused_at_300(
        &refused,
        "is a value its codec refuses: 300 is past the octets of a frame",
    );
}

/// The run `refused` ended with `error` at 300, the error written for the MTC
/// with no reason, its log line ending in `why`, and no message delivered.
fn assert_refused_at_300(refused: &TestCaseResult, why: &str) {
    assert_eq!(refused.verdict, Verdict::Error);
    assert_eq!(refused.ended_at, 300);
    let error = refused
        .log
        .iter()
        .find(|line| line.kind == LogKind::Error)
        .expect("the error's line");
    assert_eq!(error.component, "mtc");
    assert!(error.detail.ends_with(why), "{}", error.detail);
    let log = log_of(refused);
    assert!(
        log.contains(
            "{\"at\":\"300\",\"component\":\"mtc\",\"kind\":\"verdict-set\",\"verdict\":\"error\"}"
        ),
        "{log}"
    );
    assert!(!log.contains("message-detected"), "{log}");
    assert!(!log.contains("message-received"), "{log}");
}

/// The asker sends a frame of 7 and waits.
fn sends_seven(context: &ComponentContext) -> bool {
    context.send("p", frame(7));
    context.start_timer("deadline", DEADLINE);
    false
}

/// The asker sends a frame of 300, which no octet holds.
fn sends_three_hundred(context: &ComponentContext) -> bool {
    context.send("p", frame(300));
    false
}

/// docs/adr/0102, sections 2.2 and 2.3 (C-6): a send of a codec type crosses
/// the system adapter as the octets its codec encodes; a send the codec
/// refuses ends the test case with `error` after its `message-sent`.
#[test]
fn a_send_of_a_codec_type_crosses_as_its_octets() {
    let trace = Trace::parse(&trace_of(&[])).expect("a trace");
    let adapter = TraceAdapter::replaying(&trace, read_frame_input).expect("the trace fits");
    let sent = adapter.sent();
    let result = TestCaseRun::new(
        configuration(),
        framing(sends_seven, waits),
        Box::new(adapter),
        None,
        ModuleParameters::default(),
    )
    .with_codecs(FRAMES)
    .run()
    .expect("a player never fails");
    assert_eq!(result.verdict, Verdict::Fail, "{:?}", result.log);
    let sent = sent.lock().expect("the record of what was sent");
    assert_eq!(sent.len(), 1);
    match &sent[0].crossing {
        Crossing::Octets { type_name, octets } => {
            assert_eq!(type_name, "frame");
            assert_eq!(octets, &[7]);
        }
        Crossing::Value(message) => panic!("a frame crossed as its value: {message:?}"),
    }

    let refused = ended(
        run_suite_with_traces(
            &frame_suite(sends_three_hundred, waits),
            &Features::default(),
            |_: &str| Trace::parse(&trace_of(&[])),
            &GivenValues::default(),
        )
        .expect("nothing is asked that does not fit")
        .remove(0),
    );
    assert_eq!(refused.verdict, Verdict::Error);
    let log = log_of(&refused);
    let sent_at = log
        .find(
            "\"kind\":\"message-sent\",\"port\":\"p\",\"type\":\"frame\",\"value\":{\"n\":\"300\"}",
        )
        .expect("the send is written");
    let error_at = log
        .find("{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"verdict-set\",\"verdict\":\"error\"}")
        .expect("the error is written");
    assert!(sent_at < error_at, "{log}");
}
