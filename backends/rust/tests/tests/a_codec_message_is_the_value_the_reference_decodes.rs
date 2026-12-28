// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0102, C-2 on Rust: the value a generated codec decodes, read into
//! the codec's record view by the codec door of a configuration, is the value
//! the numerical reference decodes the same octets to
//! (`tests/forge/conformance/numerical_reference.json`), in the canonical form
//! of the test log, and the door writes it back to those octets where they are
//! the ones the encoding writes. Where the reference states a value that other
//! octets follow, which the codec alone leaves unread, the door refuses the
//! whole, since a message is every octet of its frame, and reads the value's own.
//!
//! The configuration is
//! `sce-build/tests/fixtures/test_profile/codec_reference/codec_reference_configuration.scxml`,
//! generated into the module `static_datamodel` (the build script of
//! `sce-rust-scenarios`, tree `rust-static-datamodel`). The reference is read as
//! `sce-build/tests/a_codec_is_a_message_type.rs` reads it, which holds each
//! value to the record view.

use std::path::Path;

use sce_rust_runtime::json::write_canonical;
use sce_rust_scenarios::integration::static_datamodel::codec_reference_configuration;
use serde_json::Value;

#[path = "../../../../sce-build/tests/common/message_codec.rs"]
mod message_codec;

use message_codec::{reference_cases, view_of};

/// The codecs the reference states values of, each with the directory its
/// document stands in and how many values are stated: the flat CBOR map, the
/// codecs of the two records signed by name, whose one entry is a record, and
/// the content-line codecs.
const REFERENCE_CODECS: [(&str, &str, usize); 7] = [
    ("codec_cbor_map", "tests/forge/resources", 4),
    (
        "codec_cbor_payload_note",
        "tests/forge/conformance/codec_cbor_composed",
        3,
    ),
    (
        "codec_cbor_payload_leaves",
        "tests/forge/conformance/codec_cbor_composed",
        3,
    ),
    ("codec_content_line_event", "tests/forge/resources", 98),
    ("codec_content_line_records", "tests/forge/resources", 95),
    (
        "codec_content_line_required_lists",
        "tests/forge/resources",
        54,
    ),
    ("codec_content_line_enums", "tests/forge/resources", 96),
];

/// The values of the reference that octets of no value follow, each with those
/// octets: the line that ends the calendar an event stands in, and the lines of
/// the event after it.
const FOLLOWED: [(&str, &str); 2] = [
    ("codec_content_line_event value 16", "END:VCALENDAR\r\n"),
    (
        "codec_content_line_event value 26",
        "BEGIN:VEVENT\r\nUID:next\r\n",
    ),
];

#[test]
fn the_door_reads_and_writes_each_value_the_reference_states() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the crate stands three directories below the checkout");
    let door = codec_reference_configuration::CODECS;
    let mut followed = 0;
    for (codec, dir, stated) in REFERENCE_CODECS {
        let view = view_of(&repo.join(dir), &format!("{codec}.scxml"))
            .unwrap_or_else(|e| panic!("{codec} has a record view: {e:?}"));
        let cases = reference_cases(repo, codec, &view.record);
        assert!(cases.len() >= stated, "{codec}: {} value(s)", cases.len());
        for case in cases {
            let label = &case.label;
            let decode = |octets: &[u8]| {
                (door.decode)(codec, octets)
                    .unwrap_or_else(|| panic!("{codec} is a codec type of the configuration"))
            };
            let mut octets = case.octets.as_slice();
            if let Some((_, rest)) = FOLLOWED.iter().find(|(name, _)| name == label) {
                assert_eq!(
                    decode(octets).expect_err("octets follow the value"),
                    format!("{} octets follow the value of '{codec}'", rest.len()),
                    "{label}"
                );
                octets = octets
                    .strip_suffix(rest.as_bytes())
                    .unwrap_or_else(|| panic!("{label} ends with {rest:?}"));
                followed += 1;
            }
            let message =
                decode(octets).unwrap_or_else(|refusal| panic!("{label} decodes: {refusal}"));
            let text = write_canonical(&message.canonical_value())
                .unwrap_or_else(|e| panic!("{label} has a canonical form: {e:?}"));
            let read: Value = serde_json::from_str(&text).expect("the canonical form is JSON");
            assert_eq!(read, case.value, "{label}");
            if case.written {
                assert_eq!((door.encode)(&message), Some(Ok(case.octets)), "{label}");
            }
        }
    }
    assert_eq!(followed, FOLLOWED.len(), "each followed value is stated");
}
