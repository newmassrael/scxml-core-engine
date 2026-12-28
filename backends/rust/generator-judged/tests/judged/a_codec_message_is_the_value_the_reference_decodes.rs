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
//! generated with every document it reaches by this package's build script and by
//! no other. The reference is read as `sce-build/tests/a_codec_is_a_message_type.rs`
//! reads it, which holds each value to the record view: by the view the generator
//! derives, so the test stands where the generator is linked.

use std::path::Path;

use sce_rust_runtime::json::write_canonical;
use serde_json::Value;

#[path = "../../../../../sce-build/tests/common/message_codec.rs"]
mod message_codec;

use codec_reference::codec_reference_configuration;
use message_codec::{reference_cases, view_of};

/// The configuration and every unit it is generated with, which `build.rs`
/// writes. They are the generator's, and the test calls the codec door alone.
#[allow(clippy::all)]
mod codec_reference {
    include!(concat!(env!("OUT_DIR"), "/codec_reference.rs"));
}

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

/// Two values of the reference that other octets follow, each with those octets:
/// the line that ends the calendar an event stands in, and the lines of the event
/// after it. Values the reference reshapes at random are followed as well.
const FOLLOWED: [(&str, &str); 2] = [
    ("codec_content_line_event value 16", "END:VCALENDAR\r\n"),
    (
        "codec_content_line_event value 26",
        "BEGIN:VEVENT\r\nUID:next\r\n",
    ),
];

/// How many octets follow the value of `codec`, where that is why the door
/// refused the octets.
fn octets_after(refusal: &str, codec: &str) -> Option<usize> {
    let follow = format!(" octets follow the value of '{codec}'");
    refusal.strip_suffix(&follow)?.parse().ok()
}

#[test]
fn the_door_reads_and_writes_each_value_the_reference_states() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the crate stands three directories below the checkout");
    let door = codec_reference_configuration::CODECS;
    let mut followed = Vec::new();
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
            let message = decode(&case.octets).unwrap_or_else(|refusal| {
                let rest = octets_after(&refusal, codec)
                    .unwrap_or_else(|| panic!("{label} decodes: {refusal}"));
                assert!(!case.written, "{label} is written whole: {refusal}");
                let (value, rest) = case.octets.split_at(case.octets.len() - rest);
                followed.push((label.clone(), rest.to_vec()));
                decode(value).unwrap_or_else(|refusal| panic!("{label} decodes: {refusal}"))
            });
            let text = write_canonical(&message.canonical_value())
                .unwrap_or_else(|e| panic!("{label} has a canonical form: {e:?}"));
            let read: Value = serde_json::from_str(&text).expect("the canonical form is JSON");
            assert_eq!(read, case.value, "{label}");
            if case.written {
                assert_eq!((door.encode)(&message), Some(Ok(case.octets)), "{label}");
            }
        }
    }
    for (label, rest) in FOLLOWED {
        let stated = (label.to_string(), rest.as_bytes().to_vec());
        assert!(followed.contains(&stated), "{stated:?}: {followed:?}");
    }
}
