// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A content-line codec that is a message type, generated in Rust
// (docs/adr/0102, sections 2.2 and 4.1 and the amendment of 2026-12-27): the
// task of `sce-build/tests/fixtures/test_profile/line_message/` crosses the
// system adapter as its octets. The codec door of the test case's
// configuration reads it with the codec's own generated decode into its record
// view, the values of a line and the lines of a property each a list, a line of
// parameters a record that holds its value under the property's id, and writes
// a value of the view back with the codec's own encode. The suite, its
// configuration, the codec and the units of its view are what sce-codegen
// writes into the module `static_datamodel` (the build script of
// `sce-rust-scenarios`, tree `rust-static-datamodel`); only the system adapter,
// which plays the system under test, is written here.

use std::sync::PoisonError;

use sce_rust_runtime::portable::{BoundedList, Inline, SceString};
use sce_rust_runtime::test::{
    run_suite, CaseResult, Clock, Crossing, Features, GivenValues, Instant, Message,
    RecordingAdapter, SystemAdapter, TestBed, TestCaseResult, TestSystemFailure, TraceMessage,
    TracePayload, Verdict,
};
use sce_rust_scenarios::integration::static_datamodel::{
    line_message_configuration, line_message_state, line_message_suite, line_message_task_message,
};

type Task = line_message_task_message::LineMessageTaskMessagePayload<Inline>;
use line_message_state::LineMessageState as State;

/// The name of the task's type in the test log: the codec's unit name.
const TASK: &str = "line_message_task";

/// The task the system under test answers with, every property of it present.
const TASK_FULL: &str = "BEGIN:VTODO\r\n\
    UID:task-1\r\n\
    PERCENT-COMPLETE:40\r\n\
    STATUS:IN-PROCESS\r\n\
    SUMMARY:walk\\; then run\r\n\
    ORGANIZER;CN=\"Kim, A\":mailto:kim\r\n\
    CATEGORIES:a\\,b,c\r\n\
    X-HISTORY:NEEDS-ACTION\r\n\
    X-HISTORY:IN-PROCESS\r\n\
    COMMENT:first\r\n\
    COMMENT:second\r\n\
    ATTENDEE;PARTSTAT=done:mailto:a\r\n\
    ATTENDEE;CN=Lee;PARTSTAT=IN-PROCESS:mailto:b\r\n\
    DUE;TZID=Asia/Seoul:20260101,20260102\r\n\
    DUE:20260103\r\n\
    END:VTODO\r\n";

/// The task the tester sends first (`line_message_ask.scxml`): the comma of its
/// text and of its second tag escaped, and no line of an empty list.
const TASK_ASKED: &str = "BEGIN:VTODO\r\n\
    UID:ask-1\r\n\
    PERCENT-COMPLETE:0\r\n\
    SUMMARY:walk\\, then run\r\n\
    CATEGORIES:a,b\\,c\r\n\
    X-HISTORY:NEEDS-ACTION\r\n\
    ATTENDEE;PARTSTAT=NEEDS-ACTION:mailto:a\r\n\
    END:VTODO\r\n";

/// The task the tester answers with (`line_message_reply.scxml`).
const TASK_REPLY: &str = "BEGIN:VTODO\r\n\
    UID:reply\r\n\
    PERCENT-COMPLETE:100\r\n\
    STATUS:done\r\n\
    ORGANIZER:mailto:kim\r\n\
    X-HISTORY:IN-PROCESS\r\n\
    X-HISTORY:done\r\n\
    COMMENT:ok\r\n\
    DUE;TZID=Asia/Seoul:20260103,20260104\r\n\
    END:VTODO\r\n";

/// The system under test on the system port `sut`: it answers the first
/// message it is sent with the octets it holds, and takes every later one.
struct Answerer {
    answer: Option<Vec<u8>>,
    due: Option<Instant>,
}

impl SystemAdapter for Answerer {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        Ok(Clock::Virtual)
    }

    fn send(
        &mut self,
        _system_port: &str,
        _crossing: &Crossing,
        now: Instant,
    ) -> Result<(), TestSystemFailure> {
        if self.answer.is_some() {
            self.due = Some(now);
        }
        Ok(())
    }

    fn next_input(
        &mut self,
        _until: Option<Instant>,
    ) -> Result<Option<Instant>, TestSystemFailure> {
        Ok(self.due)
    }

    fn take_inputs_due(
        &mut self,
        _now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
        if self.due.take().is_none() {
            return Ok(Vec::new());
        }
        Ok(self
            .answer
            .take()
            .map(|octets| {
                let answer = Crossing::Octets {
                    type_name: TASK.to_string(),
                    octets,
                };
                ("sut".to_string(), answer)
            })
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

/// The suite's run, its system under test answering `octets`, with the messages
/// a recorder saw the tester send.
fn run(octets: Vec<u8>) -> (Vec<CaseResult>, Vec<TraceMessage>) {
    let mut record = None;
    let results = run_suite(
        &line_message_suite::suite(),
        &Features::default(),
        |_: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
            let answerer = Answerer {
                answer: Some(octets.clone()),
                due: None,
            };
            let recorder =
                RecordingAdapter::wrapping(Box::new(answerer), line_message_configuration::CODECS);
            record = Some(recorder.record());
            Ok(Box::new(recorder))
        },
        &GivenValues::default(),
    )
    .expect("the suite declares no module parameter");
    let record = record.expect("the case was given its adapter");
    let sent = record
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .outputs
        .clone();
    (results, sent)
}

/// The task the configuration's door decodes `octets` to.
fn decoded(octets: &str) -> Task {
    let message = (line_message_configuration::CODECS.decode)(TASK, octets.as_bytes())
        .expect("the task is a codec type of the configuration")
        .unwrap_or_else(|refusal| panic!("the octets decode: {refusal}"));
    assert_eq!(message.event, line_message_task_message::EVENT_NAME);
    assert_eq!(message.type_name(), TASK);
    message
        .value_as::<Task>()
        .expect("the message holds the task's record view")
        .clone()
}

/// The octets the configuration's door encodes `task` to, as the text they are,
/// or why it refuses it.
fn encoded(task: Task) -> Result<String, String> {
    let message = Message::new(TASK, task, TASK, |_: &Task| {
        sce_rust_runtime::json::Value::Null
    });
    (line_message_configuration::CODECS.encode)(&message)
        .expect("the task is a codec type of the configuration")
        .map(|octets| String::from_utf8(octets).expect("content lines are UTF-8"))
}

/// The octets of the full task with the line `line` as `other`.
fn changed(line: &str, other: &str) -> String {
    assert_eq!(TASK_FULL.matches(line).count(), 1, "{line}");
    TASK_FULL.replace(line, other)
}

/// docs/adr/0102, section 2.2 and the amendment of 2026-12-27: each task the
/// tester sends crosses as the lines its codec writes, the task that answers it
/// as the lines its codec reads, and the parts the tester stores of it, in line
/// records of the view, hold what the lines say, so the tester answers and
/// passes.
#[test]
fn a_task_crosses_as_its_lines_and_its_line_records_are_read_by_the_tester() {
    let (results, sent) = run(TASK_FULL.as_bytes().to_vec());
    assert_eq!(results.len(), 1);
    let outcome = ended(&results[0]);
    assert_eq!(outcome.verdict, Verdict::Pass, "{:?}", outcome.log);
    let sent: Vec<(&str, String)> = sent
        .iter()
        .map(|message| {
            let TracePayload::Octets(octets) = &message.payload else {
                panic!("a codec's message is recorded as its octets");
            };
            let text = String::from_utf8(octets.clone()).expect("content lines are UTF-8");
            (message.message_type.as_str(), text)
        })
        .collect();
    assert_eq!(
        sent,
        [
            (TASK, TASK_ASKED.to_string()),
            (TASK, TASK_REPLY.to_string())
        ]
    );
}

/// docs/adr/0102, section 4.1: each field of the record view holds what the
/// table says of its entry, and the view is written back to the lines it was
/// read from.
#[test]
fn each_field_of_the_view_holds_what_its_lines_say() {
    let task = decoded(TASK_FULL);
    assert_eq!((task.uid.as_str(), task.percent_done), ("task-1", 40));
    assert_eq!(task.state, Some(State::Doing));
    assert_eq!(
        task.summary.as_ref().map(|held| held.as_str()),
        Some("walk; then run")
    );
    assert_eq!(
        task.organizer.as_ref().map(|held| held.as_str()),
        Some("mailto:kim")
    );
    assert_eq!(
        task.organizer_cn.as_ref().map(|held| held.as_str()),
        Some("Kim, A")
    );
    let tags: Vec<&str> = task
        .tags
        .as_slice()
        .iter()
        .map(|tag| tag.as_str())
        .collect();
    assert_eq!(tags, ["a,b", "c"]);
    assert_eq!(task.history.as_slice(), [State::Todo, State::Doing]);
    let notes: Vec<&str> = task
        .note
        .as_slice()
        .iter()
        .map(|held| held.as_str())
        .collect();
    assert_eq!(notes, ["first", "second"]);
    let attendees: Vec<(Option<&str>, State, &str)> = task
        .attendee
        .as_slice()
        .iter()
        .map(|line| {
            let name = line.attendee_cn.as_ref().map(|held| held.as_str());
            (name, line.attendee_state, line.attendee.as_str())
        })
        .collect();
    assert_eq!(
        attendees,
        [
            (None, State::Done, "mailto:a"),
            (Some("Lee"), State::Doing, "mailto:b")
        ]
    );
    let dues: Vec<(Option<&str>, Vec<&str>)> = task
        .due
        .as_slice()
        .iter()
        .map(|line| {
            let zone = line.due_zone.as_ref().map(|held| held.as_str());
            let days = line.due.as_slice().iter().map(|day| day.as_str()).collect();
            (zone, days)
        })
        .collect();
    assert_eq!(
        dues,
        [
            (Some("Asia/Seoul"), vec!["20260101", "20260102"]),
            (None, vec!["20260103"])
        ]
    );
    assert_eq!(encoded(task), Ok(TASK_FULL.to_string()));
}

/// docs/adr/0102, section 4.1: a property that may be absent is a field of no
/// value, and one that is a list is an empty list, both ways: the codec has one
/// form for no line.
#[test]
fn an_absent_line_is_no_value_or_an_empty_list_both_ways() {
    let least = "BEGIN:VTODO\r\nUID:u\r\nPERCENT-COMPLETE:0\r\nEND:VTODO\r\n";
    let task = decoded(least);
    assert!(task.state.is_none() && task.summary.is_none());
    assert!(task.organizer.is_none() && task.organizer_cn.is_none());
    assert_eq!((task.tags.len(), task.history.len()), (0, 0));
    assert_eq!(
        (task.note.len(), task.attendee.len(), task.due.len()),
        (0, 0, 0)
    );
    assert_eq!(encoded(task), Ok(least.to_string()));

    let mut task = decoded(TASK_FULL);
    task.history = BoundedList::new();
    assert_eq!(
        encoded(task),
        Ok(changed(
            "X-HISTORY:NEEDS-ACTION\r\nX-HISTORY:IN-PROCESS\r\n",
            ""
        ))
    );
}

/// docs/adr/0102, section 2.3: a value of the view its codec writes no lines of
/// is refused by the codec's own encode: a parameter of a property that is
/// absent, a line of no value, and a text that holds a control character where
/// its line has no escape.
#[test]
fn a_value_its_codec_writes_no_line_of_is_refused() {
    let refused = |change: fn(&mut Task), why: &str| {
        let mut task = decoded(TASK_FULL);
        change(&mut task);
        let refusal = encoded(task).expect_err(why);
        assert!(refusal.contains("does not encode"), "{why}: {refusal}");
    };
    refused(|task| task.organizer = None, "a parameter of no property");
    refused(
        |task| task.uid = SceString::from_text("a\nb").expect("within the bound"),
        "a line feed in a text of no escape",
    );
    refused(
        |task| {
            let mut lines: Vec<_> = task.due.as_slice().to_vec();
            lines[0].due = BoundedList::new();
            task.due = BoundedList::from_slice(&lines).expect("within the bound");
        },
        "a line of no value",
    );
}

/// docs/adr/0102, amendment of 2026-12-26: lines the codec's own decode refuses,
/// one text past its bound, a line too many, a required property and a required
/// parameter that are missing, a text no variant has, and a component cut
/// short, and octets after the component, are each a message no template
/// matches and the tester's receive any takes, which says `fail`; the log holds
/// each octet.
#[test]
fn lines_the_codec_refuses_are_taken_by_a_receive_any_alone() {
    for (octets, why) in [
        (
            changed("UID:task-1\r\n", "UID:a text past its bound\r\n"),
            "LineTooLong",
        ),
        (
            changed("COMMENT:first\r\n", "COMMENT:1\r\nCOMMENT:2\r\n"),
            "LineTooMany",
        ),
        (changed("UID:task-1\r\n", ""), "LineRequiredMissing"),
        (
            changed("ATTENDEE;PARTSTAT=done:", "ATTENDEE:"),
            "LineRequiredMissing",
        ),
        (changed("STATUS:IN-PROCESS", "STATUS:LATE"), "LineBadValue"),
        (
            TASK_FULL[..TASK_FULL.len() - 1].to_string(),
            "do not decode",
        ),
        (format!("{TASK_FULL}X"), "1 octets follow"),
    ] {
        let refusal = (line_message_configuration::CODECS.decode)(TASK, octets.as_bytes())
            .expect("the task is a codec type of the configuration")
            .expect_err("the octets are refused");
        assert!(refusal.contains(why), "{why}: {refusal}");
        let held: String = octets.bytes().map(|octet| format!("{octet:02x}")).collect();
        let (results, _) = run(octets.into_bytes());
        let outcome = ended(&results[0]);
        assert_eq!(outcome.verdict, Verdict::Fail, "{why}");
        let log = outcome.canonical_log(&line_message_suite::suite().name, &results[0].test_case);
        let detected = format!(
            "\"kind\":\"message-detected\",\"octets\":\"{held}\",\"port\":\"sut\",\"type\":\"{TASK}\"}}"
        );
        assert!(log.contains(&detected), "{detected} in {log}");
    }
}
