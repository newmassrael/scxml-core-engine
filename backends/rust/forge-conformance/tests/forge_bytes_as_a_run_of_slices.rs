// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// A bytes field held as a run of slices (docs/adr/0171, decision 7), as the parts
// hold it (docs/adr/0180, D5): parts whose field lies in several slices, an empty
// one among them, are written to the bytes, and counted to the length, of parts
// whose field is one slice of their concatenation, and the frame decodes back to
// it; and the field's bound holds a run by its bytes, so a run past it cannot be
// held. A run its sender walks, as it walks a chain of chunks, is written as the
// same slices laid out are (docs/adr/0204).
//
// What is written: the query's parameters, a gated byte string after its length
// (a vle the encode derives from the run), and the gated payload of
// `codec_present_if_length_ref`, at most 32 bytes after its length, which a gate
// group holds, presented by a consumer's type through the codec's source and
// read into the parts.
//
// Gated on `alloc` like the other round-trip tests.
#![cfg(feature = "alloc")]

use sce_forge_runtime::codec::{Bounded, FrameBytes, FrameRun, Maybe, RunWalk, SceCursor, VecSink};

// The catalog's codecs, as `forge_source_round_trip` includes them, with no
// sweep: this file reads two of them.
macro_rules! sweep_codec {
    ($($sweep:tt)*) => {};
}

include!(concat!(env!("OUT_DIR"), "/source_sweeps.rs"));

use codecs::codec_present_if_length_ref::{
    CodecPresentIfLengthRefFlagsHasPayload, CodecPresentIfLengthRefParts,
    CodecPresentIfLengthRefSource, CodecPresentIfLengthRefWire,
};
use codecs::codec_zenoh_query::{CodecZenohQueryParts, CodecZenohQueryView, CodecZenohQueryWire};

/// The query whose parameters are `parameters`, its consolidation 1 and no
/// extension.
fn query(parameters: Bounded<FrameRun<'_>, { usize::MAX }>) -> CodecZenohQueryParts<'_> {
    CodecZenohQueryParts {
        header: 0x03,
        consolidation: Maybe::some(1),
        parameters: Maybe::some(parameters),
        extensions: Maybe::none(),
    }
}

/// The bytes the parts `parts` encode to.
fn encoded(parts: &CodecZenohQueryParts<'_>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let Ok(()) = parts.encode(&mut VecSink::new(&mut bytes));
    bytes
}

#[test]
fn parameters_in_slices_are_written_and_counted_as_their_concatenation() {
    let pieces = [
        FrameBytes::new(b"a=1"),
        FrameBytes::new(b""),
        FrameBytes::new(b";b=2"),
    ];
    let whole: &[u8] = b"a=1;b=2";
    let one = FrameBytes::new(whole);
    let gathered =
        query(Bounded::new(FrameRun::new(&pieces)).expect("a field of no bound holds any run"));
    let rest = query(Bounded::new(FrameRun::one(&one)).expect("a field of no bound holds any run"));
    let by_slices = encoded(&gathered);
    let by_whole = encoded(&rest);
    // The header with its C and P flags set, the consolidation, the length the
    // encode derived from the run's bytes, then the bytes.
    assert_eq!(
        by_whole,
        [0x63, 1, 7, b'a', b'=', b'1', b';', b'b', b'=', b'2']
    );
    assert_eq!(
        by_slices, by_whole,
        "the run is written otherwise than its concatenation"
    );
    assert_eq!(
        CodecZenohQueryWire::measure(&gathered).len(),
        by_slices.len()
    );
    assert_eq!(CodecZenohQueryWire::measure(&rest).len(), by_whole.len());
    let view = CodecZenohQueryView::decode(&mut SceCursor::new(&by_slices))
        .unwrap_or_else(|e| panic!("the query refuses its own frame {by_slices:02x?}: {e:?}"));
    assert_eq!(
        view.parameters.as_option().map(|p| p.as_slice()),
        Some(whole)
    );
}

/// Several slices and the one slice of their bytes write the same frame,
/// however the bytes are cut, an empty slice anywhere among them included.
#[test]
fn every_cut_of_the_parameters_writes_the_frame_of_their_one_slice() {
    let whole: &[u8] = b"a=1;b=2";
    let one = FrameBytes::new(whole);
    let expected = encoded(&query(
        Bounded::new(FrameRun::one(&one)).expect("a field of no bound holds any run"),
    ));
    for first in 0..=whole.len() {
        for second in first..=whole.len() {
            let pieces = [
                FrameBytes::new(&whole[..first]),
                FrameBytes::new(&whole[first..second]),
                FrameBytes::new(&whole[second..]),
            ];
            let cut = query(
                Bounded::new(FrameRun::new(&pieces)).expect("a field of no bound holds any run"),
            );
            assert_eq!(
                encoded(&cut),
                expected,
                "the parameters cut at {first} and {second} are written otherwise"
            );
        }
    }
}

/// Parameters a sender lends by walking the slices they lie in, as it walks the
/// links of a chain of chunks (docs/adr/0204).
struct Walked<'s>(&'s [&'s [u8]]);

impl RunWalk for Walked<'_> {
    fn len(&self) -> usize {
        self.0.iter().map(|slice| slice.len()).sum()
    }

    fn each(&self, f: &mut dyn FnMut(&[u8])) {
        for slice in self.0 {
            f(slice);
        }
    }
}

#[test]
fn parameters_a_sender_walks_are_written_as_the_same_slices_laid_out() {
    let slices: [&[u8]; 3] = [b"a=1", b"", b";b=2"];
    let walk = Walked(&slices);
    let walked =
        query(Bounded::new(FrameRun::walked(&walk)).expect("a field of no bound holds any run"));
    let pieces = slices.map(FrameBytes::new);
    let laid =
        query(Bounded::new(FrameRun::new(&pieces)).expect("a field of no bound holds any run"));
    let by_walk = encoded(&walked);
    assert_eq!(
        by_walk,
        [0x63, 1, 7, b'a', b'=', b'1', b';', b'b', b'=', b'2']
    );
    assert_eq!(
        by_walk,
        encoded(&laid),
        "a walked run is written otherwise than the same slices laid out"
    );
    assert_eq!(CodecZenohQueryWire::measure(&walked).len(), by_walk.len());
}

/// The payload of `codec_present_if_length_ref` as a run: the field holds at most
/// 32 bytes, and the source's accessor takes no run of another bound.
type Payload<'a> = Bounded<FrameRun<'a>, 32>;

/// A value of `codec_present_if_length_ref` whose payload lies in slices,
/// presented through the codec's source.
struct GatheredPayload<'a> {
    payload: Payload<'a>,
}

impl CodecPresentIfLengthRefSource for GatheredPayload<'_> {
    fn flags(&self) -> u8 {
        0
    }

    fn flags_has_payload(&self) -> CodecPresentIfLengthRefFlagsHasPayload<Payload<'_>> {
        CodecPresentIfLengthRefFlagsHasPayload::HasPayload {
            payload: self.payload,
        }
    }
}

#[test]
fn a_payload_in_slices_is_written_as_one_and_held_to_its_bound_by_its_bytes() {
    let pieces = [
        FrameBytes::new(&[1, 2, 3]),
        FrameBytes::new(&[]),
        FrameBytes::new(&[4, 5]),
    ];
    let whole: &[u8] = &[1, 2, 3, 4, 5];
    let one = FrameBytes::new(whole);
    let gathered = GatheredPayload {
        payload: Payload::new(FrameRun::new(&pieces)).expect("five bytes lie inside 32"),
    };
    // A consumer's value reaches the encode through the parts it fills.
    let by_source = CodecPresentIfLengthRefParts::of(&gathered);
    let parts = CodecPresentIfLengthRefParts {
        flags: 0,
        flags_has_payload: CodecPresentIfLengthRefFlagsHasPayload::HasPayload {
            payload: Payload::new(FrameRun::one(&one)).expect("five bytes lie inside 32"),
        },
    };
    let mut by_slices = Vec::new();
    let Ok(()) = by_source.encode(&mut VecSink::new(&mut by_slices));
    let mut by_whole = Vec::new();
    let Ok(()) = parts.encode(&mut VecSink::new(&mut by_whole));
    // The flag the payload's presence derives, the length derived from the
    // run's bytes, then the bytes.
    assert_eq!(by_whole, [0x01, 5, 1, 2, 3, 4, 5]);
    assert_eq!(
        by_slices, by_whole,
        "the run is written otherwise than its concatenation"
    );
    assert_eq!(
        CodecPresentIfLengthRefWire::measure(&by_source).len(),
        by_slices.len()
    );
    // The bound counts bytes, not slices: 32 bytes in two slices are held, and
    // 33 in two are not, so no source of the codec presents them.
    let bytes = [7u8; 33];
    let at_most = [
        FrameBytes::new(&bytes[..20]),
        FrameBytes::new(&bytes[20..32]),
    ];
    let at_most = Payload::new(FrameRun::new(&at_most)).expect("32 bytes lie inside 32");
    assert_eq!(at_most.len(), 32);
    let past = [FrameBytes::new(&bytes[..20]), FrameBytes::new(&bytes[20..])];
    assert!(
        Payload::new(FrameRun::new(&past)).is_none(),
        "a run of 33 bytes is held to a bound of 32"
    );
}
