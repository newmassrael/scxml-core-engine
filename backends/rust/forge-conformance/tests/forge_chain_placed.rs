// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Gated on `alloc` like the other generated-codec tests of this crate.
#![cfg(feature = "alloc")]

//! A chain whose parts are placed by identity is written from its places
//! (docs/adr/0199, D7).
//!
//! `fixtures/codec_chain_placed.scxml` knows the identities 0x3, 0x1 and 0x2
//! of its entries, in that order, and places each in a member of its parts
//! named by its `keep`; the sender forwards at most one entry more. The
//! encode writes the placed entries in the document's order, then the
//! forwarded one, sets the flag that another entry follows on each but the
//! last, and sets the header's `Z` where the parts place an entry. The frame
//! it writes reads back to the entries it placed, each kept by the view in the
//! field of its identity.

mod codecs {
    pub mod codec_chain_admit_entry {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_admit_entry.rs"));
    }
    pub mod codec_chain_placed {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_placed.rs"));
    }
}

use codecs::codec_chain_admit_entry::{CodecChainAdmitEntryParts, CodecChainAdmitEntryView};
use codecs::codec_chain_placed::{
    CodecChainPlacedExtensionsPlaced, CodecChainPlacedParts, CodecChainPlacedView,
};
use sce_forge_runtime::codec::{Maybe, SceCursor, VecSink};

/// An entry of the identity `id` holding `value`, not marked mandatory; the
/// flag that another entry follows is the encode's to set.
fn entry(id: u8, value: u8) -> CodecChainAdmitEntryParts {
    CodecChainAdmitEntryParts { header: id, value }
}

/// The message of the header 0x03 (`Z` left to the encode), `extensions` and
/// the trailer 9.
fn message(extensions: CodecChainPlacedExtensionsPlaced<'_>) -> CodecChainPlacedParts<'_> {
    CodecChainPlacedParts {
        header: 0x03,
        extensions,
        trailer: 9,
    }
}

/// The identity and the value of the entry the view keeps in `place`, the
/// flag Z of its header left out and the mark M among its bits, as the
/// chain's admission reads it (docs/adr/0199, amendment of 2026-12-10).
fn kept(place: &Maybe<CodecChainAdmitEntryView>) -> Option<(u8, u8)> {
    place.as_option().map(|e| (e.header & 0x7f, e.value))
}

/// The bytes the parts `parts` encode to.
fn encoded(parts: &CodecChainPlacedParts<'_>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let Ok(()) = parts.encode(&mut VecSink::new(&mut bytes));
    bytes
}

/// The places are written in the order the document states the identities,
/// not the order of the identities' values, and the flag that another entry
/// follows is set by each entry's place.
///
/// Turns red where `placed_definitions` of `rust_source.rs` walks the places
/// in another order, or `PlacedEntries::next` of the runtime skips a place.
#[test]
fn the_places_are_written_in_the_order_the_document_knows_the_identities() {
    let parts = message(CodecChainPlacedExtensionsPlaced {
        ext_two: Maybe::some(entry(0x02, 2)),
        ext_one: Maybe::some(entry(0x01, 1)),
        ext_three: Maybe::some(entry(0x03, 3)),
        ..Default::default()
    });
    assert_eq!(
        encoded(&parts),
        [0x83, 0x83, 3, 0x81, 1, 0x02, 2, 0x09],
        "the header's Z, then 0x3, 0x1 and 0x2, the last with no Z"
    );
}

/// The forwarded entries are written after the placed ones, and an empty place
/// writes nothing.
///
/// Turns red where `PlacedEntries::next` reads the forwarded entries first.
#[test]
fn the_forwarded_entries_follow_the_placed_ones() {
    let forwarded = [entry(0x05, 5)];
    let parts = message(CodecChainPlacedExtensionsPlaced {
        ext_one: Maybe::some(entry(0x01, 1)),
        forwarded: (&forwarded).into(),
        ..Default::default()
    });
    assert_eq!(encoded(&parts), [0x83, 0x81, 1, 0x05, 5, 0x09]);
    let alone = message(CodecChainPlacedExtensionsPlaced {
        forwarded: (&forwarded).into(),
        ..Default::default()
    });
    assert_eq!(encoded(&alone), [0x83, 0x05, 5, 0x09]);
}

/// Parts that place no entry write no chain, and the header's `Z` is clear
/// whatever the header the sender gave.
///
/// Turns red where `parts_read` of `rust_source.rs` presents a placed value
/// of no entry as a chain that is there.
#[test]
fn parts_that_place_no_entry_write_no_chain() {
    let none = message(CodecChainPlacedExtensionsPlaced::default());
    assert_eq!(encoded(&none), [0x03, 0x09]);
    let said = CodecChainPlacedParts {
        header: 0x83,
        ..none
    };
    assert_eq!(encoded(&said), [0x03, 0x09]);
}

/// The frame the parts write reads back: the view's list holds every entry in
/// the order written, and keeps each placed entry in the field of its
/// identity, as it keeps an entry of any chain that names one (docs/adr/0180,
/// D6).
#[test]
fn the_frame_written_from_the_places_reads_back_to_them() {
    let forwarded = [entry(0x05, 5)];
    let parts = message(CodecChainPlacedExtensionsPlaced {
        ext_three: Maybe::some(entry(0x03, 3)),
        ext_two: Maybe::some(entry(0x02, 2)),
        forwarded: (&forwarded).into(),
        ..Default::default()
    });
    let frame = encoded(&parts);
    let mut cursor = SceCursor::new(&frame);
    let view = CodecChainPlacedView::decode(&mut cursor)
        .unwrap_or_else(|e| panic!("the frame the parts wrote is refused: {e:?}"));
    assert_eq!(cursor.remaining(), 0);
    let read: Vec<u8> = view
        .extensions
        .as_option()
        .expect("the chain is there")
        .iter()
        .map(|e| e.header & 0x7f)
        .collect();
    assert_eq!(read, [0x03, 0x02, 0x05]);
    assert_eq!(kept(&view.ext_three), Some((0x03, 3)));
    assert_eq!(kept(&view.ext_two), Some((0x02, 2)));
    assert_eq!(kept(&view.ext_one), None);
    assert_eq!(view.trailer, 9);
}
