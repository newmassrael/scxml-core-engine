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
// sce-codegen writes into `src/integration/static_datamodel/` (the crate's
// build script, tree `rust-static-datamodel`); only the system adapter, which
// plays the system under test, is written here.

use sce_rust_runtime::portable::Inline;
use sce_rust_runtime::test::{
    run_suite, CaseResult, Crossing, Features, Instant, LogKind, Message, ModuleParameters,
    SystemAdapter, Verdict,
};
use sce_rust_tests::integration::static_datamodel::{
    codec_message_configuration, codec_message_frame_arm, codec_message_frame_message,
    codec_message_mood, codec_message_suite,
};

type Frame = codec_message_frame_message::CodecMessageFrameMessagePayload<Inline>;
type Arm = codec_message_frame_arm::CodecMessageFrameArm<Inline>;
type Mood = codec_message_mood::CodecMessageMood;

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

/// The system under test on the system port `sut`: it hands the run its
/// octets at the start, as a frame, and is sent nothing.
struct Sender {
    octets: Option<Vec<u8>>,
}

impl SystemAdapter for Sender {
    fn send(&mut self, system_port: &str, crossing: &Crossing, _now: Instant) {
        panic!("the tester sends nothing, and sent {crossing:?} to {system_port}");
    }

    fn next_input(&self) -> Option<Instant> {
        self.octets.as_ref().map(|_| 0)
    }

    fn take_inputs_due(&mut self, _now: Instant) -> Vec<(String, Crossing)> {
        self.octets
            .take()
            .map(|octets| {
                (
                    "sut".to_string(),
                    Crossing::Octets {
                        type_name: FRAME.to_string(),
                        octets,
                    },
                )
            })
            .into_iter()
            .collect()
    }
}

/// The suite's run, its system under test handing each case `octets`.
fn run(octets: &[u8]) -> Vec<CaseResult> {
    let octets = octets.to_vec();
    run_suite(
        &codec_message_suite::suite(),
        &Features::default(),
        move |_: &str| -> Option<Box<dyn SystemAdapter>> {
            Some(Box::new(Sender {
                octets: Some(octets.clone()),
            }))
        },
        &ModuleParameters::default(),
    )
    .expect("the suite declares no module parameter")
}

/// The message the configuration's door decodes `octets` of the frame to.
fn decoded(octets: &[u8]) -> Message {
    (codec_message_configuration::CODECS.decode)(FRAME, octets)
        .expect("the frame is a codec type of the configuration")
        .unwrap_or_else(|refusal| panic!("the frame decodes: {refusal}"))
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
    let outcome = &results[0].result;
    assert_eq!(outcome.verdict, Verdict::Pass, "{:?}", outcome.log);
}

/// docs/adr/0102, section 2.3: octets the codec's own decode refuses are a
/// codec failure, which ends the case with `error`.
#[test]
fn octets_the_codec_refuses_end_the_case_with_error() {
    let results = run(&PING[..3]);
    let outcome = &results[0].result;
    assert_eq!(outcome.verdict, Verdict::Error, "{:?}", outcome.log);
    assert!(
        outcome
            .log
            .iter()
            .any(|record| record.kind == LogKind::Error),
        "{:?}",
        outcome.log
    );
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
/// an octet past a frame of a fixed length, the catch-all arm's, is refused,
/// as a codec failure. (The chain of a ping reads to the end of the octets, so
/// an octet past it is read as the start of one more option.)
#[test]
fn an_octet_past_the_frame_is_refused() {
    let mut octets = OTHER.to_vec();
    octets.push(0x00);
    let refusal = (codec_message_configuration::CODECS.decode)(FRAME, &octets)
        .expect("the frame is a codec type of the configuration")
        .expect_err("an octet past the frame is refused");
    assert!(refusal.contains("1 octets follow"), "{refusal}");
}
