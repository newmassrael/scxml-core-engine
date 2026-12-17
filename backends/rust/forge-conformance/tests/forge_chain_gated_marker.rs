// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The round trip reaches `encode_to_vec`, which is gated on `alloc`, as the
// other generated-codec tests of this crate are.
#![cfg(feature = "alloc")]

//! A payload laid out by a marker entry is read in the shape the frame was
//! written in, whether or not the build knows the marker (docs/adr/0229, D8,
//! amendment of 2026-12-17).
//!
//! `fixtures/codec_chain_has_gated_marker.scxml` holds a chain that states
//! which entries it admits, knows the marker 0x12 under the feature
//! `gated-known`, and a payload after it laid out by whether the chain carries
//! the marker. Its view's scan notes the marker by the rank its admission
//! reads, which is one number in every build, so both builds read the frames
//! below in one shape; what the build decides is who is shown the marker and
//! whether a participant is refused it. The default build knows it;
//! `cargo test -p sce-forge-conformance --no-default-features --features alloc
//! --test forge_chain_gated_marker` builds the codec without it.

mod codecs {
    pub mod codec_zenoh_ext_unit {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_unit.rs"));
    }
    pub mod codec_zenoh_ext_zint {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_zint.rs"));
    }
    pub mod codec_zenoh_ext_zbuf {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_zbuf.rs"));
    }
    pub mod codec_zenoh_ext_entry {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_entry.rs"));
    }
    pub mod codec_chain_has_marker_slice {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_has_marker_slice.rs"));
    }
    pub mod codec_chain_has_gated_marker {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_has_gated_marker.rs"));
    }
}

use codecs::codec_chain_has_gated_marker::{
    CodecChainHasGatedMarker, CodecChainHasGatedMarkerExtensionsHas0x12 as Has0x12,
    CodecChainHasGatedMarkerView, ADMISSION_LENIENT, CODEC_CHAIN_HAS_GATED_MARKER_EXTENSIONS_SITE,
};
use codecs::codec_zenoh_ext_entry::CodecZenohExtEntryView;
use sce_forge_runtime::codec::{
    ChainHook, ChainSite, CodecError, EntryRefused, Refusal, RefusedEntry, SceCursor,
};

/// The marker, another entry after it, then the last, 0x03; no slices.
const MARKED: [u8; 4] = [0x80, 0x92, 0x03, 0x00];

/// The entry 0x03 alone, and a payload of one byte.
const PLAIN: [u8; 4] = [0x80, 0x03, 0x01, 0xAA];

/// Whether this build knows the marker.
const KNOWS: bool = cfg!(feature = "gated-known");

/// The header of each entry it is shown.
#[derive(Default)]
struct Shown {
    headers: Vec<u8>,
}

impl<'f> ChainHook<'f, CodecZenohExtEntryView<'f>> for Shown {
    fn entry(
        &mut self,
        _site: ChainSite,
        entry: &CodecZenohExtEntryView<'f>,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.headers.push(entry.header);
        Ok(())
    }
}

/// The marker's frame holds slices and the other's a payload in every build,
/// read by a participant that reads past what its build does not know and by an
/// observer alike, and each is written back as it was read.
///
/// Turns red where `ChainAdmit::judge` of the runtime's `chain.rs` answers no
/// rank of an identity the build leaves out, where `ChainAdmit::by_rank` leaves
/// it out of the kinds, or where `chain_admit_new` of
/// `forge_rust_table.jinja2` states it under a `cfg`.
#[test]
fn every_build_reads_the_payload_in_the_shape_its_marker_says() {
    for observer in [false, true] {
        for (frame, marked) in [(&MARKED, true), (&PLAIN, false)] {
            let mut cursor = SceCursor::new(frame).admitting(&ADMISSION_LENIENT);
            if observer {
                cursor = cursor.observing();
            }
            let mut shown = Shown::default();
            let mut view = CodecChainHasGatedMarkerView::default();
            assert_eq!(
                CodecChainHasGatedMarkerView::decode_with(&mut cursor, &mut view, &mut shown),
                Ok(()),
                "observer {observer}: {frame:02x?}"
            );
            assert_eq!(cursor.remaining(), 0, "observer {observer}: {frame:02x?}");
            assert_eq!(
                matches!(view.extensions_has_0x12, Has0x12::Has0x12 { .. }),
                marked,
                "observer {observer}: {frame:02x?}"
            );
            assert_eq!(
                view.third.as_option().map(|entry| entry.header),
                Some(0x03),
                "observer {observer}: {frame:02x?}"
            );
            // A participant is shown the marker where its build knows it.
            let mut expected = vec![0x03];
            if marked && (observer || KNOWS) {
                expected.insert(0, 0x92);
            }
            assert_eq!(shown.headers, expected, "observer {observer}: {frame:02x?}");
            assert_eq!(view.encode_to_vec(), frame.to_vec());
        }
    }
}

/// By the document's own rules a participant is refused the marker exactly
/// where its build does not know it, as an unknown mandatory entry, and the
/// eager decode, an observer's, reads the frame in every build.
///
/// Turns red where `ChainAdmit::judge` judges an identity the build leaves out
/// as one it knows.
#[test]
fn a_build_that_does_not_know_the_marker_is_refused_it_by_the_documents_rules() {
    let mut cursor = SceCursor::new(&MARKED);
    let read = CodecChainHasGatedMarkerView::decode(&mut cursor).map(|_| ());
    if KNOWS {
        assert_eq!((read, cursor.refused()), (Ok(()), None));
    } else {
        assert_eq!(
            (read, cursor.refused()),
            (
                Err(CodecError::ChainEntryRefused),
                Some((
                    CODEC_CHAIN_HAS_GATED_MARKER_EXTENSIONS_SITE,
                    RefusedEntry {
                        identity: 0x12,
                        mandatory: true,
                        why: Refusal::UnknownMandatory,
                    }
                ))
            )
        );
    }
    let mut cursor = SceCursor::new(&MARKED);
    let value = CodecChainHasGatedMarker::decode(&mut cursor).expect("an observer reads it");
    assert_eq!(cursor.remaining(), 0);
    assert!(matches!(value.extensions_has_0x12, Has0x12::Has0x12 { .. }));
}
