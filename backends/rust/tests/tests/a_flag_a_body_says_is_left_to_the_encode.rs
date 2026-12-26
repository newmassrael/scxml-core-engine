// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A codec message type that reads its body by bits of its own header, generated
// in Rust (docs/adr/0102, amendment of 2026-12-25): the tagged value, the hint,
// the choice and the stamp of
// `sce-build/tests/fixtures/test_profile/codec_message/`. The record view of the
// tagged value holds no field for the two bits, which the arm its body holds
// says and the codec's encode writes; the views of the others hold them where
// nothing else in the value says them. The suite's tester sends a value of each
// arm and receives it back, and this file, which plays the system under test,
// holds the octets each crossed as to octets worked out by hand. The suite, its
// configuration, the codecs and the units of their record views are what
// sce-codegen writes into the module `static_datamodel` (the build script of
// `sce-rust-scenarios`, tree `rust-static-datamodel`).

use std::sync::{Arc, Mutex, PoisonError};

use sce_rust_runtime::portable::Inline;
use sce_rust_runtime::test::{
    run_suite, Clock, Crossing, Features, GivenValues, Instant, Message, SystemAdapter, TestBed,
    TestCaseEnd, TestCaseResult, TestSystemFailure, Verdict,
};
use sce_rust_scenarios::integration::static_datamodel::{
    codec_message_attr_body_arm, codec_message_choice_arm, codec_message_choice_message,
    codec_message_hint_message, codec_message_stamp_message, codec_message_tagged_configuration,
    codec_message_tagged_message, codec_message_tagged_suite,
};

type Tagged = codec_message_tagged_message::CodecMessageTaggedMessagePayload<Inline>;
type Hint = codec_message_hint_message::CodecMessageHintMessagePayload<Inline>;
type Choice = codec_message_choice_message::CodecMessageChoiceMessagePayload<Inline>;
type Stamp = codec_message_stamp_message::CodecMessageStampMessagePayload<Inline>;
use codec_message_attr_body_arm::CodecMessageAttrBodyArm as BodyArm;
use codec_message_choice_arm::CodecMessageChoiceArm as ChoiceArm;

/// The names of the four types in the test log: the codecs' unit names.
const TAGGED: &str = "codec_message_tagged";
const HINT: &str = "codec_message_hint";
const CHOICE: &str = "codec_message_choice";
const STAMP: &str = "codec_message_stamp";

/// The header of a tagged value holds an identifier in the bits 0 to 3, M at 4,
/// the encoding of the body in 5 and 6, and Z at 7. The identifier 1 with M set
/// and a body of nothing, the encoding 0.
const BARE: [u8; 1] = [0x11];

/// The identifier 2 with Z set, 0x82, and a number, the encoding 1, 0x20; the
/// number 300, 0x12C, seven bits an octet from the lowest: 0x2C with the bit of
/// an octet that follows, then 0x02.
const NUMBER: [u8; 3] = [0xA2, 0xAC, 0x02];

/// The identifier 3 with M set, 0x13, and bytes, the encoding 2, 0x40; their
/// length 2 and the bytes.
const BLOB: [u8; 4] = [0x53, 0x02, 0xAA, 0xBB];

/// The identifier 4 with Z set, 0x84, and a body of the reserved encoding 3,
/// 0x60, which holds nothing.
const RESERVED: [u8; 1] = [0xE4];

/// The header of a hint holds an identifier in the bits 0 to 3, B, which
/// announces the body, at 4, the encoding in 5 and 6, and R at 7. The
/// identifier 2 with R set, 0x82, and no body, beside the encoding 2, 0x40.
const ALONE: [u8; 1] = [0xC2];

/// The identifier 1 and B, 0x11, with a number, the encoding 1, 0x20; the
/// number 5.
const FULL: [u8; 2] = [0x31, 0x05];

/// The header of a choice holds the kind in the bits 0 and 1, the encoding in
/// 2 and 3, and an identifier above them. The identifier 5, 0x50, of the kind 0,
/// a plain number, which says nothing of the encoding 2, 0x08; the number 9.
const PLAIN: [u8; 2] = [0x58, 0x09];

/// The identifier 6, 0x60, of the kind 1, 0x01, whose body holds bytes, the
/// encoding 2, 0x08; their length 1 and the byte.
const CODED: [u8; 3] = [0x69, 0x01, 0xCC];

/// The identifier 7, 0x70, of the kind 3, 0x03, which no arm names, read by the
/// catch-all arm, whose body holds a number, the encoding 1, 0x04; the number 1.
const OTHER: [u8; 2] = [0x77, 0x01];

/// The largest serial of a stamp, of fifty-nine bits.
const SERIAL_MAX: u64 = (1 << 59) - 1;

/// The header of a stamp is a QUIC variable-length integer of a serial in the
/// bits 0 to 58, the encoding in 59 and 60 and B, which announces the body, at
/// 61; the two bits above them say how many octets it takes, 0xC0 of the first
/// where it takes eight. A stamp's octets, its serial, and the encoding its view
/// holds, none where the body says it:
/// - the serial 5 alone, one octet, beside the encoding 0;
/// - the serial 5 beside the encoding 2, 0x10 of the first octet, so eight;
/// - the largest serial, 0x07 of the first octet, beside the encoding 0;
/// - B, 0x20 of the first octet, with a body of nothing, the encoding 0;
/// - B with a number, the encoding 1, 0x08, and the number 300;
/// - every bit: the largest serial, the reserved encoding 3, 0x18, and B.
const STAMPS: [(&[u8], u64, Option<u8>); 6] = [
    (&[0x05], 5, Some(0)),
    (
        &[0xD0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05],
        5,
        Some(2),
    ),
    (
        &[0xC7, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF],
        SERIAL_MAX,
        Some(0),
    ),
    (&[0xE0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05], 5, None),
    (&STAMP_NUMBER, 5, None),
    (
        &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF],
        SERIAL_MAX,
        None,
    ),
];

/// The stamp of the serial 5 whose body holds the number 300.
const STAMP_NUMBER: [u8; 10] = [0xE8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0xAC, 0x02];

/// What the system under test was sent, in order: each type and its octets.
type Sent = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// The system under test on the system port `sut`: it keeps the octets of what
/// it is sent and sends back what `answer` makes of them, at the same instant.
struct Echo {
    sent: Sent,
    answer: fn(Vec<u8>) -> Vec<u8>,
    back: Vec<(Instant, Crossing)>,
}

impl SystemAdapter for Echo {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        Ok(Clock::Virtual)
    }

    fn send(
        &mut self,
        system_port: &str,
        crossing: &Crossing,
        now: Instant,
    ) -> Result<(), TestSystemFailure> {
        assert_eq!(system_port, "sut");
        let Crossing::Octets { type_name, octets } = crossing else {
            panic!("a codec message crosses as its octets, and {crossing:?} was sent");
        };
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((type_name.clone(), octets.clone()));
        self.back.push((
            now,
            Crossing::Octets {
                type_name: type_name.clone(),
                octets: (self.answer)(octets.clone()),
            },
        ));
        Ok(())
    }

    fn next_input(
        &mut self,
        _until: Option<Instant>,
    ) -> Result<Option<Instant>, TestSystemFailure> {
        Ok(self.back.first().map(|(at, _)| *at))
    }

    fn take_inputs_due(
        &mut self,
        _now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
        Ok(self
            .back
            .drain(..)
            .map(|(_, crossing)| ("sut".to_string(), crossing))
            .collect())
    }

    fn close(self: Box<Self>) -> Result<(), TestSystemFailure> {
        Ok(())
    }
}

/// The suite's run against a system under test that answers by `answer`, with
/// what it was sent.
fn run(answer: fn(Vec<u8>) -> Vec<u8>) -> (TestCaseResult, Vec<(String, Vec<u8>)>) {
    let sent = Sent::default();
    let mut results = run_suite(
        &codec_message_tagged_suite::suite(),
        &Features::default(),
        |_: &TestBed| -> Result<Box<dyn SystemAdapter>, TestSystemFailure> {
            Ok(Box::new(Echo {
                sent: sent.clone(),
                answer,
                back: Vec::new(),
            }))
        },
        &GivenValues::default(),
    )
    .expect("the suite declares no module parameter");
    assert_eq!(results.len(), 1, "the suite executes one case");
    let sent = sent.lock().unwrap_or_else(PoisonError::into_inner).clone();
    match results.remove(0).end {
        TestCaseEnd::Ended(result) => (result, sent),
        end @ (TestCaseEnd::Stopped(_) | TestCaseEnd::Failed(_)) => {
            panic!("the test case did not end: {end:?}")
        }
    }
}

/// The message the configuration's door decodes `octets` of the codec type
/// `type_name` to.
fn decoded(type_name: &str, octets: &[u8]) -> Message {
    (codec_message_tagged_configuration::CODECS.decode)(type_name, octets)
        .unwrap_or_else(|| panic!("{type_name} is a codec type of the configuration"))
        .unwrap_or_else(|refusal| panic!("{octets:02X?} of {type_name} decode: {refusal}"))
}

/// The value of the record view `V` the door decodes `octets` to.
fn viewed<V: std::any::Any + Clone>(type_name: &str, octets: &[u8]) -> V {
    decoded(type_name, octets)
        .value_as::<V>()
        .unwrap_or_else(|| panic!("a message of {type_name} holds its record view"))
        .clone()
}

/// What the configuration's door makes of `value`, a value of the view of
/// `type_name`: its octets, or why it has none.
fn encoded<V: std::any::Any + Send + Sync>(
    type_name: &'static str,
    value: V,
) -> Result<Vec<u8>, String> {
    let message = Message::new(type_name, value, type_name, |_: &V| {
        sce_rust_runtime::json::Value::Null
    });
    (codec_message_tagged_configuration::CODECS.encode)(&message)
        .unwrap_or_else(|| panic!("{type_name} is a codec type of the configuration"))
}

/// docs/adr/0102, amendment of 2026-12-25: the tester sends a tagged value of
/// each arm of its body and a hint without a body and with one, by templates
/// that name no field of the bits an arm says; the octets are the ones worked
/// out by hand, and the system under test's answer, the same octets, is
/// matched by the same templates.
#[test]
fn a_value_of_each_arm_crosses_as_its_octets_and_is_matched_when_it_comes_back() {
    let (result, sent) = run(|octets| octets);
    assert_eq!(result.verdict, Verdict::Pass, "{:?}", result.log);
    let sent: Vec<(&str, &[u8])> = sent
        .iter()
        .map(|(type_name, octets)| (type_name.as_str(), octets.as_slice()))
        .collect();
    assert_eq!(
        sent,
        [
            (TAGGED, &BARE[..]),
            (TAGGED, &NUMBER[..]),
            (TAGGED, &BLOB[..]),
            (TAGGED, &RESERVED[..]),
            (HINT, &ALONE[..]),
            (HINT, &FULL[..]),
        ]
    );
}

/// docs/adr/0102, amendment of 2026-12-25: a hint that answers another encoding
/// beside no body is another value, which its template does not match: the view
/// holds the bits there, and the frame is told from the one that was sent.
#[test]
fn a_hint_of_another_encoding_is_not_the_one_that_was_sent() {
    let (result, sent) = run(|octets| if octets == ALONE { vec![0xA2] } else { octets });
    assert_eq!(result.verdict, Verdict::Fail, "{:?}", result.log);
    assert_eq!(sent.len(), 5, "the tester ends at the hint: {sent:?}");
}

/// docs/adr/0102, amendment of 2026-12-25: every frame of the three types is
/// decoded into its record view and encoded back to the same octets, one whose
/// header states an encoding nothing else says among them.
#[test]
fn a_frame_round_trips_through_its_record_view_whoever_says_its_encoding() {
    for (type_name, octets) in [
        (TAGGED, &BARE[..]),
        (TAGGED, &NUMBER[..]),
        (TAGGED, &BLOB[..]),
        (TAGGED, &RESERVED[..]),
        (HINT, &ALONE[..]),
        (HINT, &[0x02][..]),
        (HINT, &FULL[..]),
        (CHOICE, &PLAIN[..]),
        (CHOICE, &CODED[..]),
        (CHOICE, &OTHER[..]),
    ] {
        let written =
            (codec_message_tagged_configuration::CODECS.encode)(&decoded(type_name, octets))
                .expect("a codec type of the configuration")
                .unwrap_or_else(|refusal| panic!("{octets:02X?} encodes back: {refusal}"));
        assert_eq!(written, octets, "{type_name}");
    }
}

/// docs/adr/0102, amendment of 2026-12-25: the view holds the bits of the
/// encoding where nothing else in the value says them, a hint of no body and a
/// choice of the arm that reads its body by no encoding, and holds none where
/// the arm of a body does, the catch-all arm's among them.
#[test]
fn the_view_holds_the_encoding_exactly_where_no_arm_says_it() {
    let alone: Hint = viewed(HINT, &ALONE);
    assert_eq!((alone.header_id, alone.header_r), (2, true));
    assert_eq!(alone.header_enc, Some(2));
    assert!(alone.body.is_none());
    let full: Hint = viewed(HINT, &FULL);
    assert_eq!((full.header_id, full.header_r), (1, false));
    assert_eq!(full.header_enc, None);
    let body = full.body.expect("B announces the body");
    assert!(matches!(&body.arm, BodyArm::Number(number) if number.amount == 5));

    let plain: Choice = viewed(CHOICE, &PLAIN);
    assert_eq!((plain.header_id, plain.header_enc), (5, Some(2)));
    assert!(matches!(&plain.arm, ChoiceArm::Plain(number) if number.amount == 9));
    let coded: Choice = viewed(CHOICE, &CODED);
    assert_eq!((coded.header_id, coded.header_enc), (6, None));
    let ChoiceArm::Coded(body) = &coded.arm else {
        panic!("the kind 1 is a coded body");
    };
    assert!(matches!(&body.arm, BodyArm::Blob(blob) if blob.octets.as_slice() == [0xCC]));
    let other: Choice = viewed(CHOICE, &OTHER);
    assert_eq!((other.header_id, other.header_enc), (7, None));
    let ChoiceArm::Other(body) = &other.arm else {
        panic!("the kind 3 is read by the catch-all arm");
    };
    assert_eq!(body.kind, 3);
    assert!(matches!(&body.arm, BodyArm::Number(number) if number.amount == 1));
}

/// docs/adr/0102, amendment of 2026-12-25: the value of a tagged body's arm is
/// all that says the encoding: the same value with another arm is written with
/// the bits of that arm.
#[test]
fn the_encode_writes_the_bits_of_the_arm_the_body_holds() {
    let mut value: Tagged = viewed(TAGGED, &NUMBER);
    value.body.arm = BodyArm::Reserved;
    assert_eq!(encoded(TAGGED, value), Ok(vec![0xE2]));
}

/// docs/adr/0102, amendment of 2026-12-25: a frame has one value. The door
/// refuses a value that states the encoding beside the arm that says it, one
/// that states it nowhere where no arm does, and one past the two bits.
#[test]
fn a_value_that_says_the_encoding_twice_or_not_at_all_is_refused() {
    const RULE: &str = "or a flag beside what says it, or no flag where nothing does";
    let hint = |octets: &[u8], enc: Option<u8>| {
        let mut value: Hint = viewed(HINT, octets);
        value.header_enc = enc;
        encoded(HINT, value)
    };
    let choice = |octets: &[u8], enc: Option<u8>| {
        let mut value: Choice = viewed(CHOICE, octets);
        value.header_enc = enc;
        encoded(CHOICE, value)
    };
    assert_eq!(hint(&ALONE, Some(1)), Ok(vec![0xA2]));
    assert_eq!(choice(&PLAIN, Some(0)), Ok(vec![0x50, 0x09]));
    for refused in [
        hint(&FULL, Some(1)),
        hint(&ALONE, None),
        hint(&ALONE, Some(4)),
        choice(&CODED, Some(2)),
        choice(&OTHER, Some(1)),
        choice(&PLAIN, None),
        choice(&PLAIN, Some(4)),
    ] {
        let why = refused.expect_err("no frame says the value once");
        assert!(why.contains(RULE), "{why}");
    }
}

/// docs/adr/0102, the two amendments of 2026-12-25 together: the bits an arm
/// says lie past the thirty-second of a variable-length integer of sixty-four.
/// The view holds the serial, of every bit no body says, and the encoding where
/// no body is there, and the encode writes the arm's bits into the number
/// before it finds the octets the number takes: a stamp of the serial 5 is one
/// octet without a body and has a header of eight with one.
#[test]
fn a_flag_an_arm_says_is_written_where_a_wide_carrier_holds_it() {
    for (octets, serial, enc) in STAMPS {
        let value: Stamp = viewed(STAMP, octets);
        assert_eq!(
            (value.header_serial, value.header_enc),
            (serial, enc),
            "{octets:02X?}"
        );
        assert_eq!(value.body.is_some(), enc.is_none(), "{octets:02X?}");
        assert_eq!(encoded(STAMP, value), Ok(octets.to_vec()), "{octets:02X?}");
    }

    let number: Stamp = viewed(STAMP, &STAMP_NUMBER);
    // The same body of another arm, and none beside the encoding 0.
    let mut value = number.clone();
    value.body.as_mut().expect("B announces the body").arm = BodyArm::Reserved;
    assert_eq!(
        encoded(STAMP, value),
        Ok(vec![0xF8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05])
    );
    let mut value = number.clone();
    value.body = None;
    value.header_enc = Some(0);
    assert_eq!(encoded(STAMP, value), Ok(vec![0x05]));

    // The encoding beside the arm that says it, one stated nowhere, one past
    // its two bits, and a serial past its fifty-nine, whose next bit is the
    // encoding's.
    let mut twice = number.clone();
    twice.header_enc = Some(1);
    let mut nowhere = number.clone();
    nowhere.body = None;
    let mut wide = nowhere.clone();
    wide.header_enc = Some(4);
    let mut long = number;
    long.header_serial = SERIAL_MAX + 1;
    for refused in [twice, nowhere, wide, long] {
        let why = encoded(STAMP, refused).expect_err("no frame says the value once");
        assert!(why.contains("holds more than its codec's bounds"), "{why}");
    }
}
