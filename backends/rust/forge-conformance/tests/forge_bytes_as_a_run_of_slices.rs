// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// A bytes field presented as a run of slices (docs/adr/0171, decision 7): a
// source whose field lies in several slices, an empty one among them, is written
// to the bytes, and counted to the length, of a source whose field is their
// concatenation, and the frame decodes back to it; and the field's bound holds a
// run by its bytes, so a run past it cannot be presented.
//
// What is written: the query's parameters, a gated byte string after its length
// (a vle the encode derives from the run), and the gated payload of
// `codec_present_if_length_ref`, at most 32 bytes after its length, which a gate
// group holds.
//
// Gated on `alloc` like the other round-trip tests.
#![cfg(feature = "alloc")]

use sce_forge_runtime::codec::{
    Bounded, BoundedIter, ByteRun, Bytes, Gathered, SceCursor, VecSink,
};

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
use codecs::codec_zenoh_ext_entry::CodecZenohExtEntrySource;
use codecs::codec_zenoh_query::{
    CodecZenohQueryParts, CodecZenohQuerySource, CodecZenohQueryView, CodecZenohQueryWire,
};

/// The query `rest` holds, but for its parameters, which lie in `pieces`.
struct GatheredParameters<'a> {
    rest: CodecZenohQueryParts<'a>,
    pieces: &'a [&'a [u8]],
}

impl CodecZenohQuerySource for GatheredParameters<'_> {
    fn header(&self) -> u8 {
        self.rest.header()
    }

    fn consolidation(&self) -> Option<u8> {
        self.rest.consolidation()
    }

    fn parameters(&self) -> Option<Bounded<impl ByteRun, { usize::MAX }>> {
        Some(Bounded::new(Gathered::new(self.pieces)).expect("a field of no bound holds any run"))
    }

    fn extensions(
        &self,
    ) -> Option<
        BoundedIter<impl Iterator<Item = impl CodecZenohExtEntrySource> + Clone, { usize::MAX }>,
    > {
        self.rest.extensions()
    }
}

#[test]
fn parameters_in_slices_are_written_and_counted_as_their_concatenation() {
    let pieces: [&[u8]; 3] = [b"a=1", b"", b";b=2"];
    let whole: &[u8] = b"a=1;b=2";
    let rest = CodecZenohQueryParts {
        header: 0x03,
        consolidation: Some(1),
        parameters: Some(Bytes::try_from(whole).expect("a field of no bound holds any bytes")),
        extensions: None,
    };
    let gathered = GatheredParameters {
        rest,
        pieces: &pieces,
    };
    let mut by_slices = Vec::new();
    let Ok(()) = CodecZenohQueryWire::encode_source(&gathered, &mut VecSink::new(&mut by_slices));
    let mut by_whole = Vec::new();
    let Ok(()) = CodecZenohQueryWire::encode_source(&rest, &mut VecSink::new(&mut by_whole));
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
        CodecZenohQueryWire::count_source(&gathered),
        by_slices.len()
    );
    assert_eq!(CodecZenohQueryWire::count_source(&rest), by_whole.len());
    let view = CodecZenohQueryView::decode(&mut SceCursor::new(&by_slices))
        .unwrap_or_else(|e| panic!("the query refuses its own frame {by_slices:02x?}: {e:?}"));
    assert_eq!(
        view.parameters.as_option().map(|p| p.as_slice()),
        Some(whole)
    );
}

/// The payload of `codec_present_if_length_ref` as a run: the field holds at most
/// 32 bytes, and the source's accessor takes no run of another bound.
type Payload<'a> = Bounded<Gathered<'a>, 32>;

/// A value of `codec_present_if_length_ref` whose payload lies in slices.
struct GatheredPayload<'a> {
    payload: Payload<'a>,
}

impl CodecPresentIfLengthRefSource for GatheredPayload<'_> {
    fn flags(&self) -> u8 {
        0
    }

    fn flags_has_payload(
        &self,
    ) -> CodecPresentIfLengthRefFlagsHasPayload<Bounded<impl ByteRun, 32>> {
        CodecPresentIfLengthRefFlagsHasPayload::HasPayload {
            payload: self.payload,
        }
    }
}

#[test]
fn a_payload_in_slices_is_written_as_one_and_held_to_its_bound_by_its_bytes() {
    let pieces: [&[u8]; 3] = [&[1, 2, 3], &[], &[4, 5]];
    let whole: &[u8] = &[1, 2, 3, 4, 5];
    let gathered = GatheredPayload {
        payload: Payload::new(Gathered::new(&pieces)).expect("five bytes lie inside 32"),
    };
    let parts = CodecPresentIfLengthRefParts {
        flags: 0,
        flags_has_payload: CodecPresentIfLengthRefFlagsHasPayload::HasPayload {
            payload: Bytes::try_from(whole).expect("five bytes lie inside 32"),
        },
    };
    let mut by_slices = Vec::new();
    let Ok(()) =
        CodecPresentIfLengthRefWire::encode_source(&gathered, &mut VecSink::new(&mut by_slices));
    let mut by_whole = Vec::new();
    let Ok(()) =
        CodecPresentIfLengthRefWire::encode_source(&parts, &mut VecSink::new(&mut by_whole));
    // The flag the payload's presence derives, the length derived from the
    // run's bytes, then the bytes.
    assert_eq!(by_whole, [0x01, 5, 1, 2, 3, 4, 5]);
    assert_eq!(
        by_slices, by_whole,
        "the run is written otherwise than its concatenation"
    );
    assert_eq!(
        CodecPresentIfLengthRefWire::count_source(&gathered),
        by_slices.len()
    );
    // The bound counts bytes, not slices: 32 bytes in two slices are held, and
    // 33 in two are not, so no source of the codec presents them.
    let bytes = [7u8; 33];
    let at_most: [&[u8]; 2] = [&bytes[..20], &bytes[20..32]];
    let at_most = Payload::new(Gathered::new(&at_most)).expect("32 bytes lie inside 32");
    assert_eq!(at_most.len(), 32);
    let past: [&[u8]; 2] = [&bytes[..20], &bytes[20..]];
    assert!(
        Payload::new(Gathered::new(&past)).is_none(),
        "a run of 33 bytes is held to a bound of 32"
    );
}
