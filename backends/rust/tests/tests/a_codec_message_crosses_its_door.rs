// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A codec message type generated in Rust (docs/adr/0102, sections 1.1 and
// 2.2): the frame of `sce-build/tests/fixtures/test_profile/codec_message/`, a
// binary codec with a variable-length integer, an enum, a variant and a chain
// of entries, crosses the system adapter as its octets. The codec door of the
// test case's configuration decodes them with the codec's own generated decode
// into the frame's record view, which the tester's template matches, and
// encodes a value of the view back with the codec's own encode. The suite, its
// configuration, the codecs and the units of their record views are what
// sce-codegen writes into the module `static_datamodel` (the build script of
// `sce-rust-scenarios`, tree `rust-static-datamodel`); only the system
// adapter, which plays the system under test, is written here.

use std::sync::PoisonError;

use sce_rust_runtime::portable::Inline;
use sce_rust_runtime::test::{
    run_suite, run_suite_with_traces, CaseResult, Clock, Crossing, Features, GivenValues, Instant,
    LogKind, Message, Recorded, RecordingAdapter, SystemAdapter, TestBed, TestCaseResult,
    TestSystemFailure, TraceMessage, TracePayload, Verdict,
};
use sce_rust_scenarios::integration::static_datamodel::{
    codec_message_attr_arm, codec_message_attr_body_arm, codec_message_batch_message,
    codec_message_bundle_message, codec_message_configuration, codec_message_envelope_arm,
    codec_message_envelope_message, codec_message_ext_arm, codec_message_frame_arm,
    codec_message_frame_message, codec_message_mood, codec_message_packed_message,
    codec_message_parcel_message, codec_message_suite, codec_message_unit_arm,
};

type Frame = codec_message_frame_message::CodecMessageFrameMessagePayload<Inline>;
type Arm = codec_message_frame_arm::CodecMessageFrameArm<Inline>;
type Mood = codec_message_mood::CodecMessageMood;
type Envelope = codec_message_envelope_message::CodecMessageEnvelopeMessagePayload<Inline>;
type Batch = codec_message_batch_message::CodecMessageBatchMessagePayload<Inline>;
type Bundle = codec_message_bundle_message::CodecMessageBundleMessagePayload<Inline>;
type Packed = codec_message_packed_message::CodecMessagePackedMessagePayload<Inline>;
type Parcel = codec_message_parcel_message::CodecMessageParcelMessagePayload<Inline>;
use codec_message_attr_arm::CodecMessageAttrArm as AttrArm;
use codec_message_attr_body_arm::CodecMessageAttrBodyArm as AttrBodyArm;
use codec_message_envelope_arm::CodecMessageEnvelopeArm as EnvelopeArm;
use codec_message_ext_arm::CodecMessageExtArm as ExtArm;
use codec_message_unit_arm::CodecMessageUnitArm as UnitArm;

/// The name of the frame's type in the test log: the codec's unit name.
const FRAME: &str = "codec_message_frame";

/// A frame of the ping arm: the stamp 5, one octet of its variable-length
/// integer; the mood `loud`; the tag 0x01 of the ping; the serial 7; and a
/// chain of one option, of the code 1 and the two octets 0xAA 0xBB, its length
/// the encoding's.
const PING: [u8; 8] = [0x05, 0x01, 0x01, 0x07, 0x01, 0x02, 0xAA, 0xBB];

/// A frame of the tag 0x09, which no arm names, read by the catch-all arm as a
/// pong: the stamp 5, the mood `calm` and the echo 0x1234.
const OTHER: [u8; 5] = [0x05, 0x00, 0x09, 0x12, 0x34];

/// The name of the envelope's type in the test log.
const ENVELOPE: &str = "codec_message_envelope";

/// The name of the batch's type in the test log.
const BATCH: &str = "codec_message_batch";

/// The name of the bundle's type in the test log.
const BUNDLE: &str = "codec_message_bundle";

/// The name of the packed message's type in the test log.
const PACKED: &str = "codec_message_packed";

/// The name of the parcel's type in the test log.
const PARCEL: &str = "codec_message_parcel";

/// An envelope of a call: the header 0xE1, the identifier 0x01 with A, S and Z
/// set, each derived; the sequence 3; the key's scope 5 and its name "hi" of
/// two octets, which A and S announce; and a chain of one extension, Z clear
/// as the last entry's, of the identifier 3, M set and the tag 1 of a number,
/// the number 7.
const CALL: [u8; 8] = [0xE1, 0x03, 0x05, 0x02, 0x68, 0x69, 0x33, 0x07];

/// An envelope of a call whose header announces nothing: the sequence 9, a
/// key of no field and no extension.
const CALL_BARE: [u8; 2] = [0x01, 0x09];

/// An envelope of a cast: the header 0xA2, the identifier 0x02 with P and Z
/// set and R clear; the count 42; and two extensions, the first of the
/// identifier 1 and of the bare arm, Z set as the chain writes it, the second
/// of the identifier 2 and of the tag 3, which no arm names, Z clear.
const CAST: [u8; 4] = [0xA2, 0x2A, 0x81, 0x62];

/// An envelope of the identifier 0x09, which no arm names, read by the
/// catch-all arm as a stray: the kind 5 in the same byte, then the word 0x1234.
const STRAY: [u8; 3] = [0xA9, 0x12, 0x34];

/// A batch of two units: a beat, the identifier 0x01 with R set and the
/// priority 2, of the lease 16; then a carry, the identifier 0x02, of the
/// sequence 5 and the envelopes read to the end of the frame, the bare call and
/// the stray.
const BATCH_FRAME: [u8; 9] = [0xA1, 0x10, 0x02, 0x05, 0x01, 0x09, 0xA9, 0x12, 0x34];

/// A batch of one unit of the identifier 0x07, which no arm names, read by the
/// catch-all arm as a beat: the priority 1, R clear, the lease 2.
const BATCH_OTHER: [u8; 2] = [0x47, 0x02];

/// A bundle of two items. The first, the identifier 1 with Z set, holds a
/// chain of four attributes, Z set on each but the last as the chain writes
/// it, each read by its header but Z: the tag 0x21 of the number arm, the
/// number 5; then three tags no arm names, read by the catch-all arm, whose
/// body is the arm the two bits of the encoding at bit 5 name: 0x23, the
/// encoding 1 of a number, the number 7; 0x15, the encoding 0 of nothing;
/// and 0x54, the encoding 2 of a blob, the two octets 0xAA 0xBB. The second
/// item, the identifier 2, holds no chain.
const BUNDLE_FRAME: [u8; 11] = [
    0x81, 0xA1, 0x05, 0xA3, 0x07, 0x95, 0x54, 0x02, 0xAA, 0xBB, 0x02,
];

/// The identifier of a packed message, and the octets of its first number, a
/// variable-length integer of the identifier above has_schema: with has_schema
/// clear, then with it set. Each is the last or the first identifier of a
/// length: of one octet and of two, the last of four and the first of five, and
/// the largest of thirty-one bits.
const PACKED_IDS: [(u32, &[u8], &[u8]); 7] = [
    (63, &[0x7E], &[0x7F]),
    (64, &[0x80, 0x01], &[0x81, 0x01]),
    (8191, &[0xFE, 0x7F], &[0xFF, 0x7F]),
    (8192, &[0x80, 0x80, 0x01], &[0x81, 0x80, 0x01]),
    (
        (1 << 27) - 1,
        &[0xFE, 0xFF, 0xFF, 0x7F],
        &[0xFF, 0xFF, 0xFF, 0x7F],
    ),
    (
        1 << 27,
        &[0x80, 0x80, 0x80, 0x80, 0x01],
        &[0x81, 0x80, 0x80, 0x80, 0x01],
    ),
    (
        (1 << 31) - 1,
        &[0xFE, 0xFF, 0xFF, 0xFF, 0x0F],
        &[0xFF, 0xFF, 0xFF, 0xFF, 0x0F],
    ),
];

/// The schema "hi" of a packed message: its length of one octet, then its two.
const SCHEMA: [u8; 3] = [0x02, 0x68, 0x69];

/// The serial of a tally that holds no mark, and the octets of its first number,
/// a QUIC variable-length integer whose highest bit but the two of its length is
/// Z, clear: the last serial of each length and the first of the next, and the
/// largest of sixty-one bits.
const TALLY_SERIALS: [(u64, &[u8]); 7] = [
    (63, &[0x3F]),
    (64, &[0x40, 0x40]),
    (16383, &[0x7F, 0xFF]),
    (16384, &[0x80, 0x00, 0x40, 0x00]),
    ((1 << 30) - 1, &[0xBF, 0xFF, 0xFF, 0xFF]),
    (1 << 30, &[0xC0, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00]),
    (
        (1 << 61) - 1,
        &[0xDF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF],
    ),
];

/// A parcel of the trailer 9 whose tally holds the serial 5 and two marks, the
/// codes 5 and 6 of the rank 0. The length says eleven octets: the tally's first
/// number takes eight, since Z, which the marks set, is its sixty-second bit,
/// where the serial alone would take one; the first mark takes two, since the
/// chain sets its Z, the eighth bit, and the last, whose Z is clear, takes one.
const PARCEL_MARKED: [u8; 13] = [
    0x0B, 0xE0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x85, 0x01, 0x06, 0x09,
];

/// The system under test on the system port `sut`: it hands the run its
/// input at the start, a frame, and is sent nothing.
struct Sender {
    input: Option<Crossing>,
}

impl Sender {
    /// The system under test that hands the run the frame `octets`.
    fn of_octets(octets: &[u8]) -> Self {
        Sender {
            input: Some(Crossing::Octets {
                type_name: FRAME.to_string(),
                octets: octets.to_vec(),
            }),
        }
    }
}

impl SystemAdapter for Sender {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        Ok(Clock::Virtual)
    }

    fn send(
        &mut self,
        system_port: &str,
        crossing: &Crossing,
        _now: Instant,
    ) -> Result<(), TestSystemFailure> {
        panic!("the tester sends nothing, and sent {crossing:?} to {system_port}");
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

/// The suite's run, its system under test handing each case `octets`.
fn run(octets: &[u8]) -> Vec<CaseResult> {
    let octets = octets.to_vec();
    run_suite(
        &codec_message_suite::suite(),
        &Features::default(),
        move |_: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
            Ok(Box::new(Sender::of_octets(&octets)))
        },
        &GivenValues::default(),
    )
    .expect("the suite declares no module parameter")
}

/// The message the configuration's door decodes `octets` of the frame to.
fn decoded(octets: &[u8]) -> Message {
    decoded_as(FRAME, octets)
}

/// The message the configuration's door decodes `octets` of the codec type
/// `type_name` to.
fn decoded_as(type_name: &str, octets: &[u8]) -> Message {
    (codec_message_configuration::CODECS.decode)(type_name, octets)
        .unwrap_or_else(|| panic!("{type_name} is a codec type of the configuration"))
        .unwrap_or_else(|refusal| panic!("the octets of {type_name} decode: {refusal}"))
}

/// The octets the configuration's door encodes `message` to.
fn encoded(message: &Message) -> Vec<u8> {
    (codec_message_configuration::CODECS.encode)(message)
        .expect("the frame is a codec type of the configuration")
        .unwrap_or_else(|refusal| panic!("the frame encodes: {refusal}"))
}

/// docs/adr/0102, sections 1.1 and 2.2: the octets of a ping frame cross the
/// system adapter, the door decodes them into the frame's record view, and the
/// tester's template, which matches the stamp, the mood by its name and the
/// ping's serial and chain, passes the case.
#[test]
fn a_frame_crosses_as_its_octets_and_its_template_matches_its_record_view() {
    let results = run(&PING);
    assert_eq!(results.len(), 1);
    let outcome = ended(&results[0]);
    assert_eq!(outcome.verdict, Verdict::Pass, "{:?}", outcome.log);
}

/// docs/adr/0102, amendment of 2026-12-26: octets the codec's own decode
/// refuses stand at the head of the port, which no template matches. The tester
/// has no receive any and no timer, so once no input is left its case can never
/// end, which is the `error` (P13), and not the octets: they were detected, and
/// their record holds each of them.
#[test]
fn octets_the_codec_refuses_stand_at_the_head_of_the_port() {
    let results = run(&PING[..3]);
    let outcome = ended(&results[0]);
    assert_eq!(outcome.verdict, Verdict::Error, "{:?}", outcome.log);
    let errors: Vec<&str> = outcome
        .log
        .iter()
        .filter(|record| record.kind == LogKind::Error)
        .map(|record| record.detail.as_str())
        .collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("can never end"), "{errors:?}");
    assert!(
        outcome
            .log
            .iter()
            .any(|record| record.kind == LogKind::Unreadable
                && record
                    .detail
                    .starts_with("sut octets of 'codec_message_frame' that could not be read: ")),
        "{:?}",
        outcome.log
    );
    let log = outcome.canonical_log(&codec_message_suite::suite().name, &results[0].test_case);
    let detected = format!(
        "\"kind\":\"message-detected\",\"octets\":\"050101\",\"port\":\"sut\",\"type\":\"{FRAME}\"}}"
    );
    assert!(log.contains(&detected), "{detected} in {log}");
    assert!(!log.contains("message-received"), "{log}");
}

/// docs/adr/0102, section 2.2: the door reads the ping frame into the record
/// view, every field the frame says and none the encoding derives, and writes
/// the view back to the same octets, the tag of the arm and the length of the
/// option derived by the codec's encode.
#[test]
fn the_door_reads_a_frame_into_its_record_view_and_writes_it_back() {
    let message = decoded(&PING);
    assert_eq!(message.event, codec_message_frame_message::EVENT_NAME);
    assert_eq!(message.type_name(), FRAME);
    let frame = message
        .value_as::<Frame>()
        .expect("the message holds the frame's record view");
    assert_eq!(frame.stamp, 5);
    assert_eq!(frame.mood, Mood::Loud);
    let Arm::Ping(ping) = &frame.arm else {
        panic!("the frame is of the ping arm");
    };
    assert_eq!(ping.serial, 7);
    let options = ping.options.as_slice();
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].code, 1);
    assert_eq!(options[0].data.as_slice(), [0xAA, 0xBB]);
    assert_eq!(encoded(&message), PING);
}

/// docs/adr/0102, section 1.1: a tag no arm names is read by the catch-all
/// arm, whose case `other` holds the tag it read and then its body's fields,
/// and the door writes the tag it holds back.
#[test]
fn the_catch_all_arm_holds_its_tag_and_its_body_and_writes_them_back() {
    let message = decoded(&OTHER);
    let frame = message
        .value_as::<Frame>()
        .expect("the message holds the frame's record view");
    assert_eq!(frame.mood, Mood::Calm);
    let Arm::Other(other) = &frame.arm else {
        panic!("the frame is of the catch-all arm");
    };
    assert_eq!(other.kind, 0x09);
    assert_eq!(other.echo, 0x1234);
    assert_eq!(encoded(&message), OTHER);
}

/// docs/adr/0102, section 2.2: a frame is every octet the door is handed, so
/// an octet past a frame of a fixed length, the catch-all arm's, is refused.
/// (The chain of a ping reads to the end of the octets, so an octet past it is
/// read as the start of one more option.)
#[test]
fn an_octet_past_the_frame_is_refused() {
    let mut octets = OTHER.to_vec();
    octets.push(0x00);
    let refusal = (codec_message_configuration::CODECS.decode)(FRAME, &octets)
        .expect("the frame is a codec type of the configuration")
        .expect_err("an octet past the frame is refused");
    assert!(refusal.contains("1 octets follow"), "{refusal}");
}

/// The suite's run, its system under test handing the case `input`, through
/// a recorder (docs/adr/0102, section 3), with what the recorder saw cross.
fn recorded(input: Crossing) -> (Vec<CaseResult>, Recorded) {
    let mut record = None;
    let results = run_suite(
        &codec_message_suite::suite(),
        &Features::default(),
        |_: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
            let sender = Sender {
                input: Some(input.clone()),
            };
            let recorder =
                RecordingAdapter::wrapping(Box::new(sender), codec_message_configuration::CODECS);
            record = Some(recorder.record());
            Ok(Box::new(recorder))
        },
        &GivenValues::default(),
    )
    .expect("the suite declares no module parameter");
    let record = record.expect("the case was given its adapter");
    let recorded = record
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    (results, recorded)
}

/// docs/adr/0102, section 3: a recorder records a frame as the octets it
/// crossed as, whether the system under test handed the run its octets or
/// its value, which the configuration's door encodes, at the instant the run
/// took it; the tester sends nothing, so the record's outputs are empty. The
/// record replays to the run it records.
#[test]
fn a_frame_is_recorded_as_its_octets_and_its_record_replays_to_its_run() {
    for input in [
        Crossing::Octets {
            type_name: FRAME.to_string(),
            octets: PING.to_vec(),
        },
        Crossing::Value(decoded(&PING)),
    ] {
        let (results, crossed) = recorded(input);
        assert_eq!(results.len(), 1);
        let test_case = &results[0].test_case;
        let outcome = ended(&results[0]);
        assert_eq!(outcome.verdict, Verdict::Pass, "{:?}", outcome.log);
        assert_eq!(
            crossed.inputs,
            [TraceMessage {
                at: 0,
                port: "sut".to_string(),
                message_type: FRAME.to_string(),
                payload: TracePayload::Octets(PING.to_vec()),
            }]
        );
        assert!(crossed.outputs.is_empty(), "{:?}", crossed.outputs);
        let suite = codec_message_suite::suite();
        let trace = crossed.trace(&suite.name, test_case);
        let replayed = run_suite_with_traces(
            &suite,
            &Features::default(),
            |_: &str| Ok(trace.clone()),
            &GivenValues::default(),
        )
        .expect("the suite declares no module parameter");
        assert_eq!(
            ended(&replayed[0]).canonical_log(&suite.name, test_case),
            outcome.canonical_log(&suite.name, test_case),
            "the record replays to the run it records"
        );
    }
}

/// The message of the codec type `type_name` that holds `value`, of the
/// view `V`, as a sender hands one: its canonical form is no part of what
/// the door encodes.
fn message_of<V: std::any::Any + Send + Sync>(type_name: &'static str, value: V) -> Message {
    Message::new(type_name, value, type_name, |_: &V| {
        sce_rust_runtime::json::Value::Null
    })
}

/// Why the configuration's door refuses to encode `message`.
fn refused(message: &Message) -> String {
    (codec_message_configuration::CODECS.encode)(message)
        .expect("the message is of a codec type of the configuration")
        .expect_err("the door refuses the value")
}

/// docs/adr/0102, amendment of 2026-12-22: each frame whose headers hold flags
/// the encoding derives beside flags the value says, a chain ended by the flag
/// of its entries, a body its header's flags announce, a catch-all arm of a
/// part of a byte, a batch read to the end of the frame whose last unit
/// reads its envelopes to the end, and a bundle whose attributes read their
/// tags from a header but the flag their chain writes, is decoded into its
/// record view and the view is encoded back to the same octets: the codec's
/// own encode writes every derived bit. The amendment of 2026-12-25 adds the
/// frame whose headers are variable-length integers.
#[test]
fn a_frame_of_derived_flags_round_trips_through_its_record_view() {
    for (type_name, octets) in [
        (ENVELOPE, CALL.as_slice()),
        (ENVELOPE, CALL_BARE.as_slice()),
        (ENVELOPE, CAST.as_slice()),
        (ENVELOPE, STRAY.as_slice()),
        (BATCH, BATCH_FRAME.as_slice()),
        (BATCH, BATCH_OTHER.as_slice()),
        (BUNDLE, BUNDLE_FRAME.as_slice()),
        (PARCEL, PARCEL_MARKED.as_slice()),
    ] {
        let message = decoded_as(type_name, octets);
        assert_eq!(message.type_name(), type_name);
        let written = (codec_message_configuration::CODECS.encode)(&message)
            .expect("a codec type of the configuration")
            .unwrap_or_else(|refusal| panic!("{octets:02X?} encodes back: {refusal}"));
        assert_eq!(written, octets, "{type_name}");
    }
}

/// docs/adr/0102, amendment of 2026-12-22: the view of a call holds no bit of
/// its header, every one derived; the key holds the fields A and S announce;
/// the chain is a list of extensions, each holding its identifier and M and no
/// Z, which the chain writes.
#[test]
fn a_call_s_view_holds_no_bit_its_encoding_derives() {
    let message = decoded_as(ENVELOPE, &CALL);
    let envelope = message.value_as::<Envelope>().expect("the envelope's view");
    let EnvelopeArm::Request(call) = &envelope.arm else {
        panic!("the envelope is of the request arm");
    };
    assert_eq!(call.serial, 3);
    assert_eq!(call.key.scope, Some(5));
    let name = call.key.name.as_ref().expect("S announces the name");
    assert_eq!(name.as_str(), "hi");
    let exts = call
        .exts
        .as_ref()
        .expect("Z announces the chain")
        .as_slice();
    assert_eq!(exts.len(), 1);
    assert_eq!(exts[0].header_id, 3);
    assert!(exts[0].header_m);
    let ExtArm::Number(number) = &exts[0].arm else {
        panic!("the extension is of the number arm");
    };
    assert_eq!(number.amount, 7);

    let bare = decoded_as(ENVELOPE, &CALL_BARE);
    let EnvelopeArm::Request(call) = &bare.value_as::<Envelope>().expect("a view").arm else {
        panic!("the envelope is of the request arm");
    };
    assert_eq!(
        (call.serial, call.key.scope, call.exts.is_none()),
        (9, None, true)
    );
    assert!(call.key.name.is_none());
}

/// docs/adr/0102, amendment of 2026-12-22: a cast's view holds the flags P and
/// R its header holds beside the derived ones, each a `bool`; an extension
/// of a two-bit tag no arm names holds the tag in the record of the catch-all
/// arm.
#[test]
fn a_cast_s_view_holds_its_flags_and_the_tag_of_its_catch_all_extension() {
    let message = decoded_as(ENVELOPE, &CAST);
    let EnvelopeArm::Cast(cast) = &message.value_as::<Envelope>().expect("a view").arm else {
        panic!("the envelope is of the cast arm");
    };
    assert_eq!(
        (cast.header_p, cast.header_r, cast.count),
        (true, false, 42)
    );
    let exts = cast
        .exts
        .as_ref()
        .expect("Z announces the chain")
        .as_slice();
    assert_eq!(exts.len(), 2);
    assert_eq!((exts[0].header_id, exts[0].header_m), (1, false));
    assert!(matches!(exts[0].arm, ExtArm::Bare));
    let ExtArm::Other(other) = &exts[1].arm else {
        panic!("the second extension is of the catch-all arm");
    };
    assert_eq!((exts[1].header_id, other.enc), (2, 3));
}

/// docs/adr/0102, amendment of 2026-12-22: the catch-all arm of a variant that
/// reads its tag from its arm's first byte holds the five bits of the tag and
/// the body's other fields; a batch holds its units, a carry last, whose
/// envelopes are read to the end of the frame.
#[test]
fn a_stray_and_a_batch_hold_their_tags_and_their_units() {
    let message = decoded_as(ENVELOPE, &STRAY);
    let EnvelopeArm::Other(other) = &message.value_as::<Envelope>().expect("a view").arm else {
        panic!("the envelope is of the catch-all arm");
    };
    assert_eq!((other.mid, other.header_kind, other.word), (9, 5, 0x1234));

    let message = decoded_as(BATCH, &BATCH_FRAME);
    let units = message
        .value_as::<Batch>()
        .expect("a view")
        .units
        .as_slice();
    assert_eq!(units.len(), 2);
    assert_eq!((units[0].header_r, units[0].header_pri), (true, 2));
    let UnitArm::Beat(beat) = &units[0].arm else {
        panic!("the first unit is a beat");
    };
    assert_eq!(beat.lease, 16);
    let UnitArm::Carry(carry) = &units[1].arm else {
        panic!("the last unit is a carry");
    };
    assert_eq!(carry.sn, 5);
    let envelopes = carry.envelopes.as_slice();
    assert_eq!(envelopes.len(), 2);
    assert!(matches!(envelopes[0].arm, EnvelopeArm::Request(_)));
    assert!(matches!(envelopes[1].arm, EnvelopeArm::Other(_)));

    let message = decoded_as(BATCH, &BATCH_OTHER);
    let units = message
        .value_as::<Batch>()
        .expect("a view")
        .units
        .as_slice();
    let UnitArm::Other(other) = &units[0].arm else {
        panic!("the unit is of the catch-all arm");
    };
    assert_eq!((other.mid, other.lease, units[0].header_pri), (7, 2, 1));
}

/// docs/adr/0102, amendment of 2026-12-22: the door refuses a value its codec
/// cannot carry: a tag of a catch-all arm that names a declared arm's tag, or
/// that is past its bits, and a flag of more than one bit past its bits.
#[test]
fn a_tag_or_a_flag_the_bits_cannot_carry_is_refused() {
    let stray = decoded_as(ENVELOPE, &STRAY)
        .value_as::<Envelope>()
        .expect("a view")
        .clone();
    for change in [
        (|value: &mut Envelope| {
            if let EnvelopeArm::Other(other) = &mut value.arm {
                other.mid = 0x01;
            }
        }) as fn(&mut Envelope),
        |value: &mut Envelope| {
            if let EnvelopeArm::Other(other) = &mut value.arm {
                other.mid = 0x20;
            }
        },
        |value: &mut Envelope| {
            if let EnvelopeArm::Other(other) = &mut value.arm {
                other.header_kind = 8;
            }
        },
    ] {
        let mut value = stray.clone();
        change(&mut value);
        let why = refused(&message_of(ENVELOPE, value));
        assert!(why.contains("holds more than its codec's bounds"), "{why}");
    }

    let cast = decoded_as(ENVELOPE, &CAST)
        .value_as::<Envelope>()
        .expect("a view")
        .clone();
    for enc in [1, 4] {
        let mut value = cast.clone();
        if let EnvelopeArm::Cast(cast) = &mut value.arm {
            let exts = cast.exts.as_mut().expect("the chain").as_mut_slice();
            if let ExtArm::Other(other) = &mut exts[1].arm {
                other.enc = enc;
            }
        }
        let why = refused(&message_of(ENVELOPE, value));
        assert!(
            why.contains("holds more than its codec's bounds"),
            "{enc}: {why}"
        );
    }

    let mut batch = decoded_as(BATCH, &BATCH_OTHER)
        .value_as::<Batch>()
        .expect("a view")
        .clone();
    if let UnitArm::Other(other) = &mut batch.units.as_mut_slice()[0].arm {
        other.mid = 0x02;
    }
    let why = refused(&message_of(BATCH, batch));
    assert!(why.contains("holds more than its codec's bounds"), "{why}");
}

/// docs/adr/0102, amendment of 2026-12-22: an attribute reads its tag from its
/// whole header but Z, which its chain writes. The record of the catch-all arm
/// holds the tag as one number of the header's type, Z clear, beside the arm
/// of its body, which the two bits of the encoding inside the tag choose; an
/// item whose Z is clear holds no chain.
#[test]
fn a_catch_all_attribute_holds_its_tag_without_the_flag_its_chain_writes() {
    let message = decoded_as(BUNDLE, &BUNDLE_FRAME);
    let items = message
        .value_as::<Bundle>()
        .expect("a view")
        .items
        .as_slice();
    assert_eq!(items.len(), 2);
    assert_eq!((items[0].header_id, items[1].header_id), (1, 2));
    assert!(items[1].attrs.is_none());
    let attrs = items[0]
        .attrs
        .as_ref()
        .expect("Z announces the chain")
        .as_slice();
    assert_eq!(attrs.len(), 4);
    let AttrArm::Number(number) = &attrs[0].arm else {
        panic!("the first attribute is of the number arm");
    };
    assert_eq!(number.amount, 5);
    let AttrArm::Other(other) = &attrs[1].arm else {
        panic!("the second attribute is of the catch-all arm");
    };
    assert_eq!(other.header, 0x23);
    let AttrBodyArm::Number(number) = &other.arm else {
        panic!("the encoding 1 is a number");
    };
    assert_eq!(number.amount, 7);
    let AttrArm::Other(other) = &attrs[2].arm else {
        panic!("the third attribute is of the catch-all arm");
    };
    assert_eq!(other.header, 0x15);
    assert!(matches!(other.arm, AttrBodyArm::Bare));
    let AttrArm::Other(other) = &attrs[3].arm else {
        panic!("the last attribute is of the catch-all arm");
    };
    assert_eq!(other.header, 0x54);
    let AttrBodyArm::Blob(blob) = &other.arm else {
        panic!("the encoding 2 is a blob");
    };
    assert_eq!(blob.octets.as_slice(), [0xAA, 0xBB]);
}

/// docs/adr/0102, amendment of 2026-12-22: the door refuses a tag of the
/// catch-all arm of an attribute that sets Z, which the chain writes, or that
/// names the declared arm's tag, and one whose bits of the encoding name
/// another arm than the one its body holds, the reserved encoding among them.
#[test]
fn a_catch_all_attribute_s_tag_its_codec_cannot_carry_is_refused() {
    let bundle = decoded_as(BUNDLE, &BUNDLE_FRAME)
        .value_as::<Bundle>()
        .expect("a view")
        .clone();
    for header in [0xA3, 0x21, 0x43, 0x63] {
        let mut value = bundle.clone();
        let attrs = value.items.as_mut_slice()[0]
            .attrs
            .as_mut()
            .expect("the chain")
            .as_mut_slice();
        if let AttrArm::Other(other) = &mut attrs[1].arm {
            other.header = header;
        }
        let why = refused(&message_of(BUNDLE, value));
        assert!(
            why.contains("holds more than its codec's bounds"),
            "{header:#04x}: {why}"
        );
    }
}

/// docs/adr/0102, amendment of 2026-12-22: the door refuses a batch whose
/// carry, whose envelopes are read to the end of the frame, comes before
/// another unit: the decode of its octets would read the unit after it as an
/// envelope of the carry, so no frame says the value.
#[test]
fn a_batch_whose_carry_is_not_its_last_unit_is_refused() {
    let mut batch = decoded_as(BATCH, &BATCH_FRAME)
        .value_as::<Batch>()
        .expect("a view")
        .clone();
    batch.units.as_mut_slice().swap(0, 1);
    let why = refused(&message_of(BATCH, batch));
    assert!(why.contains("ReadToEndNotLast"), "{why}");
}

/// docs/adr/0102, amendment of 2026-12-25: a carrier of thirty-two bits
/// written as a variable-length integer is held by the thirty-one its
/// encoding leaves. At the edge of each length of the integer, with has_schema
/// clear and set, the octets are read into the identifier and the schema, and
/// the two the other way: the identifier is written into the carrier with
/// has_schema clear, and the encode derives has_schema and the length from the
/// schema.
#[test]
fn a_packed_identifier_round_trips_at_the_edge_of_each_length() {
    for (id, clear, set) in PACKED_IDS {
        for (octets, schema) in [
            (clear.to_vec(), None),
            ([set, SCHEMA.as_slice()].concat(), Some("hi")),
        ] {
            let message = decoded_as(PACKED, &octets);
            let packed = message.value_as::<Packed>().expect("the packed view");
            assert_eq!(packed.packed_id_id, id, "{octets:02X?}");
            assert_eq!(
                packed.schema.as_ref().map(|text| text.as_str()),
                schema,
                "{octets:02X?}"
            );
            assert_eq!(encoded(&message), octets, "{id}");

            // The value alone, of another frame's schema or none.
            let mut value = decoded_as(PACKED, &[0x03, 0x02, 0x68, 0x69])
                .value_as::<Packed>()
                .expect("the packed view")
                .clone();
            value.packed_id_id = id;
            if schema.is_none() {
                value.schema = None;
            }
            assert_eq!(encoded(&message_of(PACKED, value)), octets, "{id}");
        }
    }
}

/// docs/adr/0102, amendment of 2026-12-25: the door refuses an identifier past
/// the thirty-one bits of its flag, which the type of the view's field admits,
/// and the codec's decode refuses a first number past the thirty-two bits of
/// its type, so no bit of a frame is one the view does not hold.
#[test]
fn a_packed_identifier_past_its_bits_is_refused_both_ways() {
    let mut value = decoded_as(PACKED, &[0x7E])
        .value_as::<Packed>()
        .expect("the packed view")
        .clone();
    value.packed_id_id = 1 << 31;
    let why = refused(&message_of(PACKED, value));
    assert!(why.contains("holds more than its codec's bounds"), "{why}");

    let refusal =
        (codec_message_configuration::CODECS.decode)(PACKED, &[0x80, 0x80, 0x80, 0x80, 0x10])
            .expect("the packed message is a codec type of the configuration")
            .expect_err("a number of thirty-three bits is refused");
    assert!(refusal.contains("VleWidthOverflow"), "{refusal}");
}

/// docs/adr/0102, amendment of 2026-12-25: a tally's serial is written in the
/// length its own bits take while Z is clear, and the parcel's length says that
/// length, at the edge of each length of a QUIC variable-length integer.
#[test]
fn a_tally_with_no_mark_round_trips_at_the_edge_of_each_length() {
    for (serial, number) in TALLY_SERIALS {
        let length = u8::try_from(number.len()).expect("a length of one octet");
        let octets = [&[length][..], number, &[0x09]].concat();
        let message = decoded_as(PARCEL, &octets);
        let parcel = message.value_as::<Parcel>().expect("the parcel's view");
        assert_eq!(parcel.tally.header_serial, serial, "{octets:02X?}");
        assert!(parcel.tally.marks.is_none(), "{octets:02X?}");
        assert_eq!(parcel.trailer, 9, "{octets:02X?}");
        assert_eq!(encoded(&message), octets, "{serial}");
    }
}

/// docs/adr/0102, amendment of 2026-12-25: the length of a number that holds a
/// derived flag is the length it takes once the flag is set. The value of the
/// view holds no Z; the encode sets the tally's, its sixty-second bit, and with
/// it the eight octets the parcel's length counts, and the chain sets the first
/// mark's, its eighth bit, and with it the mark's second octet.
#[test]
fn a_number_is_measured_with_the_flags_its_encoding_derives() {
    let message = decoded_as(PARCEL, &PARCEL_MARKED);
    let marked = message
        .value_as::<Parcel>()
        .expect("the parcel's view")
        .clone();
    assert_eq!(marked.tally.header_serial, 5);
    let marks = marked
        .tally
        .marks
        .as_ref()
        .expect("Z announces the chain")
        .as_slice();
    let held: Vec<(u8, u8)> = marks
        .iter()
        .map(|mark| (mark.header_code, mark.header_rank))
        .collect();
    assert_eq!(held, [(5, 0), (6, 0)]);

    // Without its marks the serial takes one octet; each mark swapped, the
    // one the chain sets Z of is the other.
    let mut bare = marked.clone();
    bare.tally.marks = None;
    assert_eq!(encoded(&message_of(PARCEL, bare)), [0x01, 0x05, 0x09]);
    let mut swapped = marked.clone();
    swapped
        .tally
        .marks
        .as_mut()
        .expect("the chain")
        .as_mut_slice()
        .swap(0, 1);
    assert_eq!(
        encoded(&message_of(PARCEL, swapped)),
        [0x0B, 0xE0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x86, 0x01, 0x05, 0x09]
    );

    // Every bit of each number: the largest serial with Z set, and the largest
    // mark with Z set and clear, of three octets either way.
    let mut full = marked;
    full.tally.header_serial = (1 << 61) - 1;
    for mark in full.tally.marks.as_mut().expect("the chain").as_mut_slice() {
        mark.header_code = 0x7F;
        mark.header_rank = 0xFF;
    }
    let octets = [
        0x0E, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x03, 0xFF, 0xFE, 0x03,
        0x09,
    ];
    let full = message_of(PARCEL, full);
    assert_eq!(encoded(&full), octets);
    let read = decoded_as(PARCEL, &octets);
    let read = read.value_as::<Parcel>().expect("the parcel's view");
    assert_eq!(read.tally.header_serial, (1 << 61) - 1);
}

/// docs/adr/0102, amendment of 2026-12-25: the door refuses a serial past the
/// sixty-one bits of its flag, whose sixty-second bit is Z and whose next two
/// no QUIC variable-length integer carries, and a code of a mark past seven.
#[test]
fn a_serial_or_a_code_past_its_bits_is_refused() {
    let marked = decoded_as(PARCEL, &PARCEL_MARKED)
        .value_as::<Parcel>()
        .expect("the parcel's view")
        .clone();
    for serial in [1 << 61, 1 << 62, 1 << 63] {
        let mut value = marked.clone();
        value.tally.header_serial = serial;
        let why = refused(&message_of(PARCEL, value));
        assert!(
            why.contains("holds more than its codec's bounds"),
            "{serial:#x}: {why}"
        );
    }
    let mut value = marked;
    let marks = value.tally.marks.as_mut().expect("the chain");
    marks.as_mut_slice()[0].header_code = 0x80;
    let why = refused(&message_of(PARCEL, value));
    assert!(why.contains("holds more than its codec's bounds"), "{why}");
}
