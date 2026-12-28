// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A CBOR codec that is a message type, generated in Rust (docs/adr/0102,
// section 2.2 and the amendment of 2026-12-27): the note and the batch of
// `sce-build/tests/fixtures/test_profile/cbor_message/` cross the system
// adapter as their octets. The codec door of the test case's configuration
// reads each with the codec's own generated decode into its record view, an
// entry a field, the records, the union and the lists of its entries whole,
// and writes a value of the view back with the codec's own encode. The suite,
// its configuration, the codecs and the units of the documents they name are
// what sce-codegen writes into the module `static_datamodel` (the build script
// of `sce-rust-scenarios`, tree `rust-static-datamodel`); only the system
// adapter, which plays the system under test, is written here.

use std::sync::PoisonError;

use sce_rust_runtime::portable::{BoundedList, Inline, SceBytes, SceString};
use sce_rust_runtime::test::{
    run_suite, CaseResult, Clock, Crossing, Features, GivenValues, Instant, Message,
    RecordingAdapter, SystemAdapter, TestBed, TestCaseResult, TestSystemFailure, TraceMessage,
    TracePayload, Verdict,
};
use sce_rust_scenarios::integration::static_datamodel::{
    cbor_message_batch_message, cbor_message_configuration, cbor_message_level, cbor_message_mark,
    cbor_message_note_message, cbor_message_spot, cbor_message_suite, cbor_message_trail,
};

type Note = cbor_message_note_message::CborMessageNoteMessagePayload<Inline>;
type Batch = cbor_message_batch_message::CborMessageBatchMessagePayload<Inline>;
type Trail = cbor_message_trail::CborMessageTrailPayload<Inline>;
use cbor_message_level::CborMessageLevel as Level;
use cbor_message_mark::CborMessageMark as Mark;
use cbor_message_spot::CborMessageSpotPayload as Spot;

/// The name of the note's type in the test log: the codec's unit name.
const NOTE: &str = "cbor_message_note";

/// The name of the batch's type in the test log.
const BATCH: &str = "cbor_message_batch";

/// The note the system under test answers with, every entry of its map held: a
/// map of eleven entries, each its key in one octet and then its value, in
/// ascending order of the keys. A record is a map of its fields, and a union a
/// map of one entry under the name of its case (docs/adr/0101, section 2).
const NOTE_FULL: &[&[u8]] = &[
    &[0xAB],
    // The token, four octets; the serial 300; the level `high`; the title "hi".
    &[0x00, 0x44, 0x01, 0x02, 0x03, 0x04],
    &[0x01, 0x19, 0x01, 0x2C],
    &[0x02, 0x01],
    &[0x03, 0x62, b'h', b'i'],
    // The offset -5; the memo "ok"; the seal, two octets.
    &[0x04, 0x24],
    &[0x05, 0x62, b'o', b'k'],
    &[0x06, 0x42, 0xAA, 0xBB],
    // The place: its mark, a spot at (3, -2); its page "p1"; its height 1000.
    &[0x07, 0xA3],
    b"\x64mark\xA1\x64spot\xA2\x61x\x03\x61y\x21",
    b"\x64page\x62p1",
    b"\x66height\x19\x03\xE8",
    // The mark: a trail of the tone `high`, labelled "walk", of two spots.
    b"\x08\xA1\x65trail\xA3",
    b"\x64tone\x01",
    b"\x65label\x64walk",
    b"\x65spots\x82\xA2\x61x\x01\x61y\x02\xA2\x61x\x03\x61y\x04",
    // The marks: a bare one, and a spot at (7, 8).
    b"\x09\x82\xA1\x64bare\xA0\xA1\x64spot\xA2\x61x\x07\x61y\x08",
    // The gaps: 1, none, 256.
    &[0x0A, 0x83, 0x01, 0xF6, 0x19, 0x01, 0x00],
];

/// The note the tester answers with (`cbor_message_reply.scxml`), its offset and
/// its seal absent: a map of nine entries.
const NOTE_REPLY: &[&[u8]] = &[
    &[0xA9],
    &[0x00, 0x44, 0x0A, 0x0B, 0x0C, 0x0D],
    &[0x01, 0x07],
    &[0x02, 0x00],
    &[0x03, 0x62, b'o', b'k'],
    &[0x05, 0x62, b'h', b'i'],
    b"\x07\xA2\x64mark\xA1\x64bare\xA0\x64page\x62p1",
    b"\x08\xA1\x65trail\xA3\x64tone\x00\x65label\x63run\x65spots\x81\xA2\x61x\x01\x61y\x20",
    b"\x09\x81\xA1\x64bare\xA0",
    &[0x0A, 0x81, 0x05],
];

/// The batch the tester sends (`cbor_message_ask.scxml`): the counts 1 and 255,
/// and a place whose mark is a spot at (1, 2), its page "a", its height 5.
const BATCH_ASKED: &[&[u8]] = &[
    &[0xA2, 0x00, 0x82, 0x01, 0x18, 0xFF],
    b"\x01\xA3\x64mark\xA1\x64spot\xA2\x61x\x01\x61y\x02",
    b"\x64page\x61a\x66height\x05",
];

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
                    type_name: NOTE.to_string(),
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
        &cbor_message_suite::suite(),
        &Features::default(),
        |_: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
            let answerer = Answerer {
                answer: Some(octets.clone()),
                due: None,
            };
            let recorder =
                RecordingAdapter::wrapping(Box::new(answerer), cbor_message_configuration::CODECS);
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

/// The message the configuration's door decodes `octets` of the codec type
/// `type_name` to.
fn decoded(type_name: &str, octets: &[u8]) -> Message {
    (cbor_message_configuration::CODECS.decode)(type_name, octets)
        .unwrap_or_else(|| panic!("{type_name} is a codec type of the configuration"))
        .unwrap_or_else(|refusal| panic!("the octets of {type_name} decode: {refusal}"))
}

/// The octets the configuration's door encodes the value `value` of the codec
/// type `type_name` to, or why it refuses it.
fn encoded<V: std::any::Any + Send + Sync>(
    type_name: &'static str,
    value: V,
) -> Result<Vec<u8>, String> {
    let message = Message::new(type_name, value, type_name, |_: &V| {
        sce_rust_runtime::json::Value::Null
    });
    (cbor_message_configuration::CODECS.encode)(&message)
        .unwrap_or_else(|| panic!("{type_name} is a codec type of the configuration"))
}

/// docs/adr/0102, section 2.2 and the amendment of 2026-12-27: the tester's
/// batch crosses as the octets its codec writes, the note that answers it as
/// the octets its codec reads, and the parts the tester stores of the note, in
/// records and a union the codec's entries name, hold what the octets say, so
/// the tester answers and passes.
#[test]
fn a_note_crosses_as_its_octets_and_its_parts_are_read_at_any_depth() {
    let (results, sent) = run(NOTE_FULL.concat());
    assert_eq!(results.len(), 1);
    let outcome = ended(&results[0]);
    assert_eq!(outcome.verdict, Verdict::Pass, "{:?}", outcome.log);
    let sent: Vec<(&str, &TracePayload)> = sent
        .iter()
        .map(|message| (message.message_type.as_str(), &message.payload))
        .collect();
    assert_eq!(
        sent,
        [
            (BATCH, &TracePayload::Octets(BATCH_ASKED.concat())),
            (NOTE, &TracePayload::Octets(NOTE_REPLY.concat())),
        ]
    );
}

/// docs/adr/0102, section 4.3: each field of the record view holds the entry of
/// its id, a list the absence of an element in its place, and the view is
/// written back to the octets it was read from.
#[test]
fn each_field_of_the_view_holds_its_entry() {
    let message = decoded(NOTE, &NOTE_FULL.concat());
    assert_eq!(message.event, cbor_message_note_message::EVENT_NAME);
    assert_eq!(message.type_name(), NOTE);
    let note = message
        .value_as::<Note>()
        .expect("the message holds the note's record view");
    assert_eq!(note.token.as_slice(), [1, 2, 3, 4]);
    assert_eq!((note.serial, note.level), (300, Level::High));
    assert_eq!(note.title.as_str(), "hi");
    assert_eq!(note.offset, Some(-5));
    assert_eq!(
        note.short_memo.as_ref().map(|text| text.as_str()),
        Some("ok")
    );
    assert_eq!(
        note.seal.as_ref().map(|octets| octets.as_slice()),
        Some([0xAA, 0xBB].as_slice())
    );
    let place = note.place.as_ref().expect("the place is held");
    assert_eq!((place.page.as_str(), place.height), ("p1", Some(1000)));
    assert_eq!(place.mark, Mark::Spot(Spot { x: 3, y: -2 }));
    let Mark::Trail(trail) = &note.mark else {
        panic!("the mark is a trail");
    };
    assert_eq!((trail.label.as_str(), trail.tone), ("walk", Level::High));
    assert_eq!(
        trail.spots.as_slice(),
        [Spot { x: 1, y: 2 }, Spot { x: 3, y: 4 }]
    );
    assert_eq!(
        note.marks.as_slice(),
        [Mark::Bare, Mark::Spot(Spot { x: 7, y: 8 })]
    );
    assert_eq!(note.gaps.as_slice(), [Some(1), None, Some(256)]);
    assert_eq!(encoded(NOTE, note.clone()), Ok(NOTE_FULL.concat()));

    let message = decoded(BATCH, &BATCH_ASKED.concat());
    let batch = message
        .value_as::<Batch>()
        .expect("the message holds the batch's record view");
    assert_eq!(batch.counts.as_slice(), [1, 255]);
    assert_eq!(batch.place.mark, Mark::Spot(Spot { x: 1, y: 2 }));
    assert_eq!(encoded(BATCH, batch.clone()), Ok(BATCH_ASKED.concat()));
}

/// docs/adr/0102, amendment of 2026-12-27: an entry the map leaves out is no
/// value of its field, and a field of no value leaves its entry out.
#[test]
fn an_absent_entry_is_an_absent_field_both_ways() {
    let message = decoded(NOTE, &NOTE_REPLY.concat());
    let note = message.value_as::<Note>().expect("the note's record view");
    assert!(note.offset.is_none() && note.seal.is_none());
    let place = note.place.as_ref().expect("the place is held");
    assert_eq!((&place.mark, place.height), (&Mark::Bare, None));

    let mut bare = note.clone();
    bare.place = None;
    bare.short_memo = None;
    let mut octets = NOTE_REPLY.to_vec();
    octets[0] = &[0xA7];
    octets.remove(6);
    octets.remove(5);
    assert_eq!(encoded(NOTE, bare), Ok(octets.concat()));
}

/// docs/adr/0102, section 2.3: a value of the view its codec carries no octets
/// for is refused, by the door where the codec's value holds none, a byte string
/// of another length than its entry's, and by the codec's own encode where it
/// does, a list below its lower count.
#[test]
fn a_value_its_codec_does_not_carry_is_refused() {
    let message = decoded(NOTE, &NOTE_FULL.concat());
    let mut note = message.value_as::<Note>().expect("the view").clone();
    note.token = SceBytes::from_slice(&[1, 2, 3]).expect("within the bound of the view");
    let why = encoded(NOTE, note).expect_err("a token of three octets is refused");
    assert!(why.contains("is outside its codec's bounds"), "{why}");

    let message = decoded(BATCH, &BATCH_ASKED.concat());
    let mut batch = message.value_as::<Batch>().expect("the view").clone();
    batch.counts = BoundedList::from_slice(&[]).expect("within the bound of the view");
    let why = encoded(BATCH, batch).expect_err("a batch of no count is refused");
    assert!(why.contains("does not encode"), "{why}");
}

/// docs/adr/0102, amendment of 2026-12-26: octets the codec's own decode
/// refuses, a token of three octets, a trail past its bound and a map cut short,
/// and octets after the map, are each a message no template matches and the
/// tester's receive any takes, which says `fail`; the log holds each octet.
#[test]
fn octets_the_codec_refuses_are_taken_by_a_receive_any_alone() {
    let full = NOTE_FULL.concat();
    let changed = |at: usize, part: &'static [u8]| {
        let mut octets = NOTE_FULL.to_vec();
        octets[at] = part;
        octets.concat()
    };
    for (octets, why) in [
        (
            changed(1, &[0x00, 0x43, 0x01, 0x02, 0x03]),
            "CborWrongLength",
        ),
        (changed(14, b"\x65label\x69too long!"), "CborOutOfRange"),
        (full[..full.len() - 1].to_vec(), "do not decode"),
        ([full.as_slice(), &[0x00]].concat(), "1 octets follow"),
    ] {
        let refusal = (cbor_message_configuration::CODECS.decode)(NOTE, &octets)
            .expect("the note is a codec type of the configuration")
            .expect_err("the octets are refused");
        assert!(refusal.contains(why), "{why}: {refusal}");
        let held: String = octets.iter().map(|octet| format!("{octet:02x}")).collect();
        let (results, _) = run(octets);
        let outcome = ended(&results[0]);
        assert_eq!(outcome.verdict, Verdict::Fail, "{why}");
        let log = outcome.canonical_log(&cbor_message_suite::suite().name, &results[0].test_case);
        let detected = format!(
            "\"kind\":\"message-detected\",\"octets\":\"{held}\",\"port\":\"sut\",\"type\":\"{NOTE}\"}}"
        );
        assert!(log.contains(&detected), "{detected} in {log}");
    }
}

/// A text of the view is held to the bound of its entry on the way to the
/// codec, which is the view's own, so a trail built in the runtime's types is
/// the one the octets hold.
#[test]
fn a_trail_built_of_the_runtimes_types_is_written_as_the_tester_s() {
    let message = decoded(NOTE, &NOTE_REPLY.concat());
    let mut note = message.value_as::<Note>().expect("the view").clone();
    note.mark = Mark::Trail(Trail {
        label: SceString::from_text("run").expect("within the bound"),
        spots: BoundedList::from_slice(&[Spot { x: 1, y: -1 }]).expect("within the bound"),
        tone: Level::Low,
    });
    assert_eq!(encoded(NOTE, note), Ok(NOTE_REPLY.concat()));
}
