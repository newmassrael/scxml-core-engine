// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The round trip reaches `encode_to_vec`, which is gated on `alloc`, as the
// other generated-codec tests of this crate are.
#![cfg(feature = "alloc")]

//! An arm a build without its feature crosses (docs/adr/0072, amendment of
//! 2026-12-15), compiled and run in both builds.
//!
//! `fixtures/codec_crossed_request.scxml` peeks the low five bits of the next
//! byte: 0x01 to the put arm every build reads, 0x03 to the query arm, its
//! default, and any other tag to its catch-all, whose body is the query too.
//! The query arm and the catch-all name the feature `crossed-arm` with
//! `unbuilt="cross"`, which this crate declares and turns on by default.
//!
//! `cargo test -p sce-forge-conformance --no-default-features --features alloc
//! --test forge_crossed_arm` builds the request without them. The modules of
//! the query and of every codec only it imports are not compiled in that
//! build: it compiles only if the request names the query's code nowhere
//! outside the items the feature gates, so no code of the query's read or
//! write is in it. There, a frame of the query or of the catch-all is read
//! past by its framing alone, held as its tag and its bytes, and written back
//! as it was read.

mod crossed_codecs {
    pub mod codec_crossed_put {
        include!(concat!(env!("OUT_DIR"), "/codec_crossed_put.rs"));
    }
    pub mod codec_crossed_request {
        include!(concat!(env!("OUT_DIR"), "/codec_crossed_request.rs"));
    }
    // The query and the codecs only it imports are compiled only where the
    // arm is read: a build without the feature that still named them anywhere
    // would not compile.
    #[cfg(feature = "crossed-arm")]
    pub mod codec_crossed_query {
        include!(concat!(env!("OUT_DIR"), "/codec_crossed_query.rs"));
    }
    #[cfg(feature = "crossed-arm")]
    pub mod codec_zenoh_ext_entry {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_entry.rs"));
    }
    #[cfg(feature = "crossed-arm")]
    pub mod codec_zenoh_ext_unit {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_unit.rs"));
    }
    #[cfg(feature = "crossed-arm")]
    pub mod codec_zenoh_ext_zint {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_zint.rs"));
    }
    #[cfg(feature = "crossed-arm")]
    pub mod codec_zenoh_ext_zbuf {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_zbuf.rs"));
    }
}

#[cfg(not(feature = "crossed-arm"))]
use crossed_codecs::codec_crossed_request::CodecCrossedRequestViewVariant;
use crossed_codecs::codec_crossed_request::{
    CodecCrossedRequest, CodecCrossedRequestRecord, CodecCrossedRequestRecords,
    CodecCrossedRequestVariant, CodecCrossedRequestView,
};
use sce_forge_runtime::codec::{CodecError, SceCursor};

/// A query: its header (tag 0x03, P and Z set), a length of two and its two
/// bytes, then two extension entries, a ZInt one whose Z says another follows
/// and a ZBuf one of two bytes whose Z is clear.
const QUERY: [u8; 10] = [0xC3, 0x02, 0x61, 0x62, 0xB1, 0x2A, 0x52, 0x02, 0xAB, 0xCD];

/// A put: its header (tag 0x01), a length of two and its two bytes.
const PUT: [u8; 4] = [0x01, 0x02, 0xAA, 0xBB];

/// A frame of the catch-all: its header (tag 0x05, which no arm names, and C
/// set), then the byte C gates.
const OTHER: [u8; 2] = [0x25, 0x07];

/// The query, then the put, one after the other.
fn batch() -> Vec<u8> {
    QUERY.iter().chain(PUT.iter()).copied().collect()
}

/// A batch of a query and a put is read one record at a time in each build:
/// the put is handed out whole after the query, whose bytes are the query's
/// ten where the build crosses it.
#[test]
fn a_batch_hands_out_the_put_after_the_query() {
    let bytes = batch();
    let mut records = CodecCrossedRequestRecords::new(&bytes);
    match records.next() {
        #[cfg(feature = "crossed-arm")]
        Some(CodecCrossedRequestRecord::CodecCrossedQuery(record)) => {
            let query = record.read();
            assert_eq!(query.header, 0xC3);
        }
        #[cfg(not(feature = "crossed-arm"))]
        Some(CodecCrossedRequestRecord::Crossed(crossed)) => {
            assert_eq!(crossed.tag(), 0x03);
            assert_eq!(crossed.body().as_slice(), &QUERY[..]);
        }
        _ => panic!("the first record is the query"),
    }
    match records.next() {
        Some(CodecCrossedRequestRecord::CodecCrossedPut(record)) => {
            let put = record.read();
            assert_eq!(put.header, 0x01);
            assert_eq!(put.payload.as_slice(), &[0xAA, 0xBB]);
        }
        _ => panic!("the second record is the put"),
    }
    assert!(records.next().is_none());
    assert_eq!(records.consumed(), QUERY.len() + PUT.len());
    assert_eq!(records.verdict(), Ok(()));
}

/// Each frame decodes, and the decoded value writes the frame back byte for
/// byte, in each build: a crossed arm is written as the bytes it was read as.
#[test]
fn every_frame_is_written_back_as_it_was_read() {
    for frame in [&QUERY[..], &PUT[..], &OTHER[..]] {
        let mut cursor = SceCursor::new(frame);
        let decoded = CodecCrossedRequest::decode(&mut cursor).expect("the frame decodes");
        assert_eq!(cursor.remaining(), 0, "the frame is read whole");
        assert_eq!(decoded.encode_to_vec(), frame);
        let view = CodecCrossedRequestView::decode(&mut SceCursor::new(frame))
            .expect("the frame's view decodes");
        assert_eq!(view.encode_to_vec(), frame);
    }
}

/// Where the build crosses the query, its frame decodes into the alternative
/// that holds its tag and its bytes, in the value and in the view, and so does
/// a frame of the catch-all, its tag the one the frame names.
#[cfg(not(feature = "crossed-arm"))]
#[test]
fn where_the_feature_is_off_the_query_is_held_as_its_bytes() {
    for (frame, tag) in [(&QUERY[..], 0x03), (&OTHER[..], 0x05)] {
        let decoded = CodecCrossedRequest::decode(&mut SceCursor::new(frame)).expect("decodes");
        match &decoded.body {
            CodecCrossedRequestVariant::Crossed(crossed) => {
                assert_eq!(crossed.tag(), tag);
                assert_eq!(crossed.bytes(), frame);
            }
            other => panic!("tag {tag:#x} is crossed where `crossed-arm` is off; got {other:?}"),
        }
        let view = CodecCrossedRequestView::decode(&mut SceCursor::new(frame)).expect("decodes");
        match &view.body {
            CodecCrossedRequestViewVariant::Crossed(crossed) => {
                assert_eq!(crossed.tag(), tag);
                assert_eq!(crossed.body().as_slice(), frame);
            }
            other => panic!("tag {tag:#x} is crossed where `crossed-arm` is off; got {other:?}"),
        }
    }
}

/// Where the build reads the query, its frame decodes into the query's arm and
/// a frame of the catch-all into the catch-all.
#[cfg(feature = "crossed-arm")]
#[test]
fn where_the_feature_is_on_the_query_is_read() {
    let decoded = CodecCrossedRequest::decode(&mut SceCursor::new(&QUERY)).expect("decodes");
    match &decoded.body {
        CodecCrossedRequestVariant::CodecCrossedQuery(query) => {
            assert_eq!(query.header, 0xC3);
            assert_eq!(
                query.parameters.as_option().map(|p| p.as_slice()),
                Some(&b"ab"[..])
            );
        }
        other => panic!("tag 0x03 decodes into the query; got {other:?}"),
    }
    let decoded = CodecCrossedRequest::decode(&mut SceCursor::new(&OTHER)).expect("decodes");
    match &decoded.body {
        CodecCrossedRequestVariant::Default { tag, body } => {
            assert_eq!(tag.get(), 0x05);
            assert_eq!(body.header, 0x25);
        }
        other => panic!("tag 0x05 reaches the catch-all; got {other:?}"),
    }
}

/// A query cut short is refused as a frame shorter than it says, in each
/// build: the crossing reads the body by the same framing the full read does,
/// the length the frame states and the end of its chain among it.
#[test]
fn a_query_cut_short_is_refused_in_each_build() {
    // P set, a length of five, two bytes.
    let short_parameters = [0x43, 0x05, 0x61, 0x62];
    // Z set, a ZInt entry whose value is missing.
    let short_chain = [0x83, 0xB1];
    // Z set, a unit entry whose Z says another follows, and none does.
    let unended_chain = [0x83, 0x80];
    for frame in [&short_parameters[..], &short_chain[..], &unended_chain[..]] {
        assert_eq!(
            CodecCrossedRequest::decode(&mut SceCursor::new(frame)).map(|_| ()),
            Err(CodecError::NeedMoreBytes),
            "{frame:02X?}"
        );
        assert_eq!(
            CodecCrossedRequestView::decode(&mut SceCursor::new(frame)).map(|_| ()),
            Err(CodecError::NeedMoreBytes),
            "{frame:02X?}"
        );
        let mut records = CodecCrossedRequestRecords::new(frame);
        while records.next().is_some() {}
        assert_eq!(
            records.verdict(),
            Err(CodecError::NeedMoreBytes),
            "{frame:02X?}"
        );
        assert_eq!(records.consumed(), 0);
    }
}

/// The value made by default starts at the query, the arm the document marks
/// as its default, in each build: where the build crosses it, as the least
/// frame of the query, its header alone, which the read of the query takes.
#[test]
fn the_value_made_by_default_starts_at_the_query_in_each_build() {
    let bytes = CodecCrossedRequest::default().encode_to_vec();
    assert_eq!(bytes, vec![0x03]);
    let view = CodecCrossedRequestView::default();
    assert_eq!(view.encode_to_vec(), vec![0x03]);
}

/// The owned value holds a crossed arm's bytes as the profile holds them, and
/// is written back as it was read.
#[test]
fn the_owned_value_holds_the_crossed_bytes() {
    use sce_forge_runtime::codec::Heap;
    for frame in [&QUERY[..], &PUT[..], &OTHER[..]] {
        let owned = CodecCrossedRequest::decode(&mut SceCursor::new(frame))
            .expect("decodes")
            .try_into_owned_in::<Heap>()
            .expect("a growable profile holds it");
        assert_eq!(owned.encode_to_vec(), frame);
    }
}

/// The read of a frame as its dispatch (docs/adr/0202): a frame of the query
/// is handed to the query's method where the build reads it, and to
/// `crossed`, as its tag and its bytes, where it crosses it.
mod dispatch {
    use super::crossed_codecs::codec_crossed_put::CodecCrossedPutView;
    #[cfg(feature = "crossed-arm")]
    use super::crossed_codecs::codec_crossed_query::CodecCrossedQueryView;
    #[cfg(feature = "crossed-arm")]
    use super::crossed_codecs::codec_crossed_request::CodecCrossedRequestUnknownTag;
    use super::crossed_codecs::codec_crossed_request::{
        CodecCrossedRequestView, CodecCrossedRequestVisitor,
    };
    #[cfg(not(feature = "crossed-arm"))]
    use super::QUERY;
    use super::{batch, PUT};
    use sce_forge_runtime::codec::SceCursor;
    use sce_forge_runtime::cross::Crossed;

    /// What a visitor was handed.
    #[derive(Debug, PartialEq)]
    enum Handed {
        Put(usize),
        #[cfg(feature = "crossed-arm")]
        Query(u8),
        #[cfg(feature = "crossed-arm")]
        Other(u8),
        Crossed(u8, usize),
    }

    struct Named;

    impl<'f, H> CodecCrossedRequestVisitor<'f, H> for Named {
        type Out = Handed;

        fn visit_codec_crossed_put(
            &mut self,
            view: CodecCrossedPutView<'f>,
            _hook: &mut H,
        ) -> Handed {
            Handed::Put(view.payload.as_slice().len())
        }

        #[cfg(feature = "crossed-arm")]
        fn visit_codec_crossed_query(
            &mut self,
            view: CodecCrossedQueryView<'f>,
            _hook: &mut H,
        ) -> Handed {
            Handed::Query(view.header)
        }

        #[cfg(feature = "crossed-arm")]
        fn other(
            &mut self,
            tag: CodecCrossedRequestUnknownTag,
            _view: CodecCrossedQueryView<'f>,
            _hook: &mut H,
        ) -> Handed {
            Handed::Other(tag.get())
        }

        fn crossed(
            &mut self,
            arm: Crossed<u8, sce_forge_runtime::codec::Bytes<'f, { usize::MAX }>>,
        ) -> Handed {
            Handed::Crossed(arm.tag(), arm.body().as_slice().len())
        }
    }

    #[test]
    fn the_query_is_handed_to_its_method_or_to_crossed() {
        let bytes = batch();
        let mut cursor = SceCursor::new(&bytes);
        let first = CodecCrossedRequestView::dispatch(&mut cursor, &mut Named);
        #[cfg(feature = "crossed-arm")]
        assert_eq!(first, Ok(Handed::Query(0xC3)));
        #[cfg(not(feature = "crossed-arm"))]
        assert_eq!(first, Ok(Handed::Crossed(0x03, QUERY.len())));
        assert_eq!(cursor.remaining(), PUT.len());
        assert_eq!(
            CodecCrossedRequestView::dispatch(&mut cursor, &mut Named),
            Ok(Handed::Put(2))
        );
        assert_eq!(cursor.remaining(), 0);
        let other = [0x25, 0x07];
        let handed = CodecCrossedRequestView::dispatch(&mut SceCursor::new(&other), &mut Named);
        #[cfg(feature = "crossed-arm")]
        assert_eq!(handed, Ok(Handed::Other(0x05)));
        #[cfg(not(feature = "crossed-arm"))]
        assert_eq!(handed, Ok(Handed::Crossed(0x05, other.len())));
    }
}
