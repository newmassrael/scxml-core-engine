// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// docs/adr/0055 and docs/adr/0101, section 2.1 — a record whose byte string and
// whose record may each be absent, the unit of
// `sce-build/tests/fixtures/cbor_codec/cbor_sealed_entry.scxml` generated for
// Rust beside the CBOR codec `codec_cbor_sealed` that writes it. The unit holds
// the byte string in the `Option` of the bytes of its bound and the record in
// the `Option` of the record's own unit, so an absent byte string and an empty
// one are two values; the codec leaves an absent field out of the map and its
// count and writes an empty byte string as one of no byte, so they are two on
// the wire too, and each is read back to the value written. A present byte
// string past its bound is refused on the read and cannot be made.
#![cfg(feature = "alloc")]

// Each generated unit is a sibling module, as the codec names it
// (`use super::<module>;`). A unit's API is offered whether or not this test
// reads it.
#[allow(dead_code)]
mod cbor_sealed_spot {
    include!(concat!(env!("OUT_DIR"), "/cbor_sealed_spot.rs"));
}

#[allow(dead_code)]
mod cbor_sealed_entry {
    include!(concat!(env!("OUT_DIR"), "/cbor_sealed_entry.rs"));
}

#[allow(dead_code)]
mod codec_cbor_sealed {
    include!(concat!(env!("OUT_DIR"), "/codec_cbor_sealed.rs"));
}

// The record holds a byte string, so it is generic over the storage of what it
// holds, and the codec holds it `Inline` (docs/adr/0086, section 16.3). The
// record it may hold holds two numbers, and is plain data.
type Entry = cbor_sealed_entry::CborSealedEntryPayload<Inline>;
type Spot = cbor_sealed_spot::CborSealedSpotPayload;
use codec_cbor_sealed::CodecCborSealed;
use sce_forge_runtime::codec::{BoundedList, CodecError, SceCursor};
use sce_forge_runtime::portable::Inline;

/// The record's `id`, written first: its key is the shortest.
const ID_ENTRY: [u8; 4] = [0x62, b'i', b'd', 0x07];
/// The key of `seal`, four bytes of text.
const SEAL_KEY: [u8; 5] = [0x64, b's', b'e', b'a', b'l'];
/// The key of `origin`, six bytes of text, so it follows `seal`.
const ORIGIN_KEY: [u8; 7] = [0x66, b'o', b'r', b'i', b'g', b'i', b'n'];
/// `{"x": 1, "y": 300}`, the spot every present `origin` here holds.
const SPOT: [u8; 9] = [0xa2, 0x61, b'x', 0x01, 0x61, b'y', 0x19, 0x01, 0x2c];

/// The record of id 7 holding `seal` and `origin`.
fn entry(seal: Option<&[u8]>, origin: Option<Spot>) -> Entry {
    Entry {
        id: 7,
        seal: seal.map(|bytes| BoundedList::from_slice(bytes).expect("within bytes[4]")),
        origin,
    }
}

fn spot() -> Spot {
    Spot { x: 1, y: 300 }
}

/// The codec's map, `{0: record}`, around the record's own map `record`.
fn framed(record: &[&[u8]]) -> Vec<u8> {
    let mut bytes = vec![0xa1, 0x00];
    for part in record {
        bytes.extend_from_slice(part);
    }
    bytes
}

fn encoded(entry: Entry) -> Vec<u8> {
    CodecCborSealed { entry }
        .encode_to_vec()
        .expect("every field is within its bound")
}

fn decoded(bytes: &[u8]) -> Result<Entry, CodecError> {
    CodecCborSealed::decode(&mut SceCursor::new(bytes)).map(|codec| codec.entry)
}

#[test]
fn an_absent_byte_string_and_an_absent_record_are_left_out_of_the_map() {
    let absent = entry(None, None);
    let want = framed(&[&[0xa1], &ID_ENTRY]);
    assert_eq!(encoded(absent.clone()), want);
    assert_eq!(decoded(&want), Ok(absent));
}

#[test]
fn an_empty_byte_string_is_written_and_read_as_present() {
    let empty = entry(Some(&[]), None);
    // One field more in the count, and a byte string of no byte.
    let want = framed(&[&[0xa2], &ID_ENTRY, &SEAL_KEY, &[0x40]]);
    assert_eq!(encoded(empty.clone()), want);
    let read = decoded(&want).expect("an empty byte string is a value");
    assert_eq!(read, empty);
    assert_eq!(read.seal.as_deref(), Some(&[][..]));
    // Absent and empty are two values, and two encodings.
    assert_ne!(empty, entry(None, None));
    assert_ne!(encoded(empty), encoded(entry(None, None)));
}

#[test]
fn a_present_byte_string_and_record_are_written_in_the_order_of_their_keys() {
    let full = entry(Some(&[1, 2, 3, 4]), Some(spot()));
    let want = framed(&[
        &[0xa3],
        &ID_ENTRY,
        &SEAL_KEY,
        &[0x44, 1, 2, 3, 4],
        &ORIGIN_KEY,
        &SPOT,
    ]);
    assert_eq!(encoded(full.clone()), want);
    assert_eq!(decoded(&want), Ok(full));
}

#[test]
fn a_record_without_its_byte_string_holds_the_other_field_that_may_be_absent() {
    let placed = entry(None, Some(spot()));
    let want = framed(&[&[0xa2], &ID_ENTRY, &ORIGIN_KEY, &SPOT]);
    assert_eq!(encoded(placed.clone()), want);
    assert_eq!(decoded(&want), Ok(placed));
}

#[test]
fn a_record_is_read_with_its_keys_in_any_order() {
    // `origin` before `seal` before `id`.
    let bytes = framed(&[
        &[0xa3],
        &ORIGIN_KEY,
        &SPOT,
        &SEAL_KEY,
        &[0x42, 9, 8],
        &ID_ENTRY,
    ]);
    assert_eq!(decoded(&bytes), Ok(entry(Some(&[9, 8]), Some(spot()))));
}

#[test]
fn a_byte_string_past_its_bound_is_refused_and_cannot_be_made() {
    let bytes = framed(&[&[0xa2], &ID_ENTRY, &SEAL_KEY, &[0x45, 1, 2, 3, 4, 5]]);
    let mut cursor = SceCursor::new(&bytes);
    assert_eq!(
        CodecCborSealed::decode(&mut cursor).map(|codec| codec.entry),
        Err(CodecError::CborOutOfRange)
    );
    assert_eq!(cursor.remaining(), bytes.len(), "the cursor moved");
    assert!(BoundedList::<u8, 4, Inline>::from_slice(&[0; 5]).is_err());
    assert!(BoundedList::<u8, 4, Inline>::from_slice(&[0; 4]).is_ok());
}
