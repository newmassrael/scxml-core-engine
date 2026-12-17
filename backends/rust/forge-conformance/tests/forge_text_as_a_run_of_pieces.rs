// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// A text field gathered from pieces, as the parts hold it (docs/adr/0180,
// amendment of 2026-12-17): the parts hold a text as the run of the texts a
// sender gathers it from, as they hold a byte string as a run of slices
// (docs/adr/0171, decision 7). A key a sender holds as a prefix and the rest of
// it is written from where each piece lies: the length the encode derives is the
// bytes of the pieces together, the pieces are written in order, the field's
// bound holds the text by that sum, and the frame decodes back to the one text
// of their bytes. A text of one piece is the run of one, written by the same
// code.
//
// What is written: the suffix of a key expression (`codec_zenoh_wireexpr`), a
// gated text of at most 65535 bytes after its length, a vle the encode derives.
//
// Gated on `alloc` like the other round-trip tests.
#![cfg(feature = "alloc")]

use sce_forge_runtime::codec::{
    Bounded, CodecError, FrameText, FrameTextRun, Maybe, SceCursor, VecSink,
};

// The catalog's codecs, as `forge_source_round_trip` includes them, with no
// sweep: this file reads one of them.
macro_rules! sweep_codec {
    ($($sweep:tt)*) => {};
}

include!(concat!(env!("OUT_DIR"), "/source_sweeps.rs"));

use codecs::codec_zenoh_wireexpr::{
    CodecZenohWireexpr, CodecZenohWireexprParts, CodecZenohWireexprWire,
};

/// The suffix as the parts hold it: a run of texts, held to the field's bound
/// of 65535 bytes by the bytes of its pieces together.
type Suffix<'a> = Bounded<FrameTextRun<'a>, 65535>;

/// The key expression of the id 7 whose suffix is `suffix`.
fn wireexpr(suffix: Suffix<'_>) -> CodecZenohWireexprParts<'_> {
    CodecZenohWireexprParts {
        id: 7,
        suffix: Maybe::some(suffix),
    }
}

/// The bytes the parts `parts` encode to.
fn encoded(parts: &CodecZenohWireexprParts<'_>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let Ok(()) = parts.encode(&mut VecSink::new(&mut bytes));
    bytes
}

/// The suffix the frame `frame` decodes to, the flag that announces it set.
fn decoded_suffix(frame: &[u8]) -> String {
    let decoded = CodecZenohWireexpr::decode(&mut SceCursor::new(frame), 1)
        .unwrap_or_else(|e| panic!("the key expression refuses its own frame {frame:02x?}: {e:?}"));
    decoded
        .suffix
        .as_option()
        .map(|suffix| suffix.as_str().to_string())
        .expect("the frame holds a suffix")
}

#[test]
fn a_suffix_in_pieces_is_written_as_its_one_text_with_their_length_together() {
    let pieces = [FrameText::new("ns/"), FrameText::new("key")];
    let whole = Bounded::new(FrameText::new("ns/key")).expect("six bytes lie inside 65535");
    let gathered =
        wireexpr(Suffix::try_from(FrameTextRun::new(&pieces)).expect("six bytes lie inside 65535"));
    // The one text a value holds, lent to the parts as the run of one piece.
    let one = wireexpr(Suffix::lent(&whole));
    let by_pieces = encoded(&gathered);
    let by_one = encoded(&one);
    // The id, the length the encode derived from the bytes of both pieces (six,
    // not the three of either), then the pieces in order.
    assert_eq!(by_pieces, [7, 6, b'n', b's', b'/', b'k', b'e', b'y']);
    assert_eq!(
        by_pieces, by_one,
        "the suffix in pieces is written otherwise than its one text"
    );
    assert_eq!(
        CodecZenohWireexprWire::measure(&gathered).len(),
        by_pieces.len()
    );
    assert_eq!(CodecZenohWireexprWire::measure(&one).len(), by_one.len());
    // The frame reads back as the one text: the read side holds one piece.
    assert_eq!(decoded_suffix(&by_pieces), "ns/key");
}

/// The pieces are written in the order they are given: the same pieces in the
/// other order are the other text.
#[test]
fn the_pieces_of_a_suffix_are_written_in_their_order() {
    let pieces = [FrameText::new("key"), FrameText::new("ns/")];
    let swapped = encoded(&wireexpr(
        Suffix::try_from(FrameTextRun::new(&pieces)).expect("six bytes lie inside 65535"),
    ));
    assert_eq!(swapped, [7, 6, b'k', b'e', b'y', b'n', b's', b'/']);
    assert_eq!(decoded_suffix(&swapped), "keyns/");
}

/// Every cut of a text into three pieces, an empty one anywhere among them,
/// writes the frame of the one text, multi-byte characters kept whole by each
/// piece.
#[test]
fn every_cut_of_a_suffix_writes_the_frame_of_its_one_text() {
    let text = "ns/\u{e9}t\u{e9}";
    let whole = Bounded::new(FrameText::new(text)).expect("within 65535 bytes");
    let expected = encoded(&wireexpr(Suffix::lent(&whole)));
    for (first, _) in text.char_indices().chain([(text.len(), ' ')]) {
        for (second, _) in text.char_indices().chain([(text.len(), ' ')]) {
            if second < first {
                continue;
            }
            let pieces = [
                FrameText::new(&text[..first]),
                FrameText::new(&text[first..second]),
                FrameText::new(&text[second..]),
            ];
            let cut =
                wireexpr(Suffix::try_from(FrameTextRun::new(&pieces)).expect("within 65535 bytes"));
            assert_eq!(
                encoded(&cut),
                expected,
                "the suffix cut at {first} and {second} is written otherwise"
            );
        }
    }
    assert_eq!(decoded_suffix(&expected), text);
}

/// The field's bound holds the bytes of the pieces together, once: two pieces
/// that each lie inside 65535 bytes but hold more together are refused with the
/// error a text of one piece past the bound is refused with, and pieces that hold
/// exactly 65535 together are written with that length.
#[test]
fn a_suffix_in_pieces_is_held_to_its_bound_by_their_sum() {
    let first = "a".repeat(40_000);
    let past = "b".repeat(30_000);
    let pieces = [FrameText::new(&first), FrameText::new(&past)];
    assert_eq!(
        Suffix::try_from(FrameTextRun::new(&pieces)).err(),
        Some(CodecError::LengthOutOfRange),
        "70000 bytes in two pieces are held to a bound of 65535"
    );
    let joined = [first.as_str(), past.as_str()].concat();
    assert_eq!(
        Bounded::<FrameText<'_>, 65535>::try_from(joined.as_str()).err(),
        Some(CodecError::LengthOutOfRange),
        "the one text of the same bytes is refused with the same error"
    );
    let rest = "c".repeat(25_535);
    let at_most = [FrameText::new(&first), FrameText::new(&rest)];
    let held = Suffix::try_from(FrameTextRun::new(&at_most)).expect("65535 bytes lie inside 65535");
    assert_eq!(held.len(), 65_535);
    let frame = encoded(&wireexpr(held));
    // The id, the length 65535 as a vle of three bytes, then the bytes.
    assert_eq!(frame.get(..4), Some(&[7u8, 0xFF, 0xFF, 0x03][..]));
    assert_eq!(frame.len(), 4 + 65_535);
    assert_eq!(
        decoded_suffix(&frame),
        [first.as_str(), rest.as_str()].concat()
    );
}
