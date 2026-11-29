// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The entry of each arm of a codec's variant (docs/adr/0171): `encode_{arm}`
// writes a value whose arm the sender knows, from what its envelope presents and
// that arm's body, and `count_{arm}` counts what it writes.
//
// What is asserted, for every arm of the network push, request and response, and
// of the push body a reply embeds and the declaration a declare embeds: a frame
// of that arm, decoded to a view, is written by the arm's entry (the view as the
// envelope, its arm's body as the body) to the bytes `encode_source` writes for
// the same view, with the same verdict, and those are the frame; the arm's count
// is that many bytes. The frames are the catalog's byte cases of each codec
// (`tests/forge/conformance/numerical_reference.json`), and one frame for each
// declaration whose arm no case holds.
//
// Gated on `alloc` like the other round-trip tests.
#![cfg(feature = "alloc")]

use sce_forge_runtime::codec::{CodecError, SceCursor, VecSink};

// The catalog's codecs, as `forge_source_round_trip` includes them, with no
// sweep: this file reads five of them.
macro_rules! sweep_codec {
    ($($sweep:tt)*) => {};
}

include!(concat!(env!("OUT_DIR"), "/source_sweeps.rs"));

/// What an encode answered, as one type whichever codec gave it: a codec whose
/// encode is total answers with the sink's error, uninhabited over a
/// `VecSink`, and one that can refuse with a `CodecError` (docs/adr/0065).
trait Answer {
    fn answer(self) -> Result<(), CodecError>;
}

impl Answer for Result<(), CodecError> {
    fn answer(self) -> Result<(), CodecError> {
        self
    }
}

impl Answer for Result<(), core::convert::Infallible> {
    fn answer(self) -> Result<(), CodecError> {
        self.map_err(CodecError::from)
    }
}

/// What a count answered: a number for a codec whose encode is total, and the
/// refusal or the number for one that can refuse.
trait Counted {
    fn counted(self) -> Result<usize, CodecError>;
}

impl Counted for usize {
    fn counted(self) -> Result<usize, CodecError> {
        Ok(self)
    }
}

impl Counted for Result<usize, CodecError> {
    fn counted(self) -> Result<usize, CodecError> {
        self
    }
}

/// For each `(frame, arm)` of `$frames`: decode the frame to the view
/// `$view`, write it by `encode_source` and by the entry of the arm it holds,
/// and hold the two to the same verdict and the same bytes, the frame, and the
/// arm's count to their length. Each arm of `$variant` is named with its
/// entry and its count; the default arm's are `encode_default` and
/// `count_default`. Every arm is reached by some frame.
macro_rules! entries_agree {
    ($view:ident, $wire:ident, $variant:ident,
     [$($arm:ident => $entry:ident, $count:ident;)*],
     $frames:expr) => {{
        let frames: &[(&[u8], &str)] = $frames;
        let mut reached: Vec<&str> = Vec::new();
        for &(frame, expected) in frames {
            let view = $view::decode(&mut SceCursor::new(frame)).unwrap_or_else(|e| {
                panic!("{} refuses the frame {frame:02x?}: {e:?}", stringify!($view))
            });
            let mut by_source = Vec::new();
            let verdict = $wire::encode_source(&view, &mut VecSink::new(&mut by_source)).answer();
            let mut by_entry = Vec::new();
            let (arm, entered, counted) = match &view.body {
                $(
                    $variant::$arm(body) => (
                        stringify!($arm),
                        $wire::$entry(&view, body, &mut VecSink::new(&mut by_entry)).answer(),
                        $wire::$count(&view, body).counted(),
                    ),
                )*
                $variant::Default { tag, body } => (
                    "Default",
                    $wire::encode_default(&view, *tag, body, &mut VecSink::new(&mut by_entry))
                        .answer(),
                    $wire::count_default(&view, *tag, body).counted(),
                ),
            };
            assert_eq!(
                arm, expected,
                "the frame {frame:02x?} of {} decodes to another arm",
                stringify!($view)
            );
            assert_eq!(
                entered, verdict,
                "the entry of {arm} answers another verdict for the frame {frame:02x?}"
            );
            assert_eq!(
                by_entry, by_source,
                "the entry of {arm} writes other bytes for the frame {frame:02x?}"
            );
            assert_eq!(
                by_source, frame,
                "the encode does not write the frame {frame:02x?} back"
            );
            assert_eq!(
                counted,
                Ok(by_entry.len()),
                "the count of {arm} is another length for the frame {frame:02x?}"
            );
            reached.push(arm);
        }
        for arm in [$(stringify!($arm),)* "Default"] {
            assert!(
                reached.contains(&arm),
                "no frame of {} holds the arm {arm}",
                stringify!($view)
            );
        }
    }};
}

#[test]
fn every_arm_of_the_push_is_written_by_its_entry() {
    use codecs::codec_zenoh_push::{
        CodecZenohPushView, CodecZenohPushViewVariant, CodecZenohPushWire,
    };
    entries_agree!(
        CodecZenohPushView,
        CodecZenohPushWire,
        CodecZenohPushViewVariant,
        [CodecZenohPushBody => encode_codec_zenoh_push_body, count_codec_zenoh_push_body;],
        &[(&[29, 1, 7], "CodecZenohPushBody"), (&[62, 2], "Default")]
    );
}

#[test]
fn every_arm_of_the_push_body_is_written_by_its_entry() {
    use codecs::codec_zenoh_push_body::{
        CodecZenohPushBodyView, CodecZenohPushBodyViewVariant, CodecZenohPushBodyWire,
    };
    entries_agree!(
        CodecZenohPushBodyView,
        CodecZenohPushBodyWire,
        CodecZenohPushBodyViewVariant,
        [
            CodecZenohPut => encode_codec_zenoh_put, count_codec_zenoh_put;
            CodecZenohDel => encode_codec_zenoh_del, count_codec_zenoh_del;
        ],
        &[
            (&[1, 7], "CodecZenohPut"),
            (&[34], "CodecZenohDel"),
            (&[240, 1], "Default"),
        ]
    );
}

#[test]
fn every_arm_of_the_request_is_written_by_its_entry() {
    use codecs::codec_zenoh_request::{
        CodecZenohRequestView, CodecZenohRequestViewVariant, CodecZenohRequestWire,
    };
    entries_agree!(
        CodecZenohRequestView,
        CodecZenohRequestWire,
        CodecZenohRequestViewVariant,
        [
            CodecZenohMsgPut => encode_codec_zenoh_msg_put, count_codec_zenoh_msg_put;
            CodecZenohMsgDel => encode_codec_zenoh_msg_del, count_codec_zenoh_msg_del;
            CodecZenohQuery => encode_codec_zenoh_query, count_codec_zenoh_query;
        ],
        &[
            (&[28, 1, 5, 1, 1, 170], "CodecZenohMsgPut"),
            (&[60, 128, 1, 5, 1, 97, 2], "CodecZenohMsgDel"),
            (&[28, 2, 0, 3], "CodecZenohQuery"),
            (&[28, 3, 0, 7], "Default"),
        ]
    );
}

#[test]
fn every_arm_of_the_response_is_written_by_its_entry() {
    use codecs::codec_zenoh_response::{
        CodecZenohResponseView, CodecZenohResponseViewVariant, CodecZenohResponseWire,
    };
    entries_agree!(
        CodecZenohResponseView,
        CodecZenohResponseWire,
        CodecZenohResponseViewVariant,
        [
            CodecZenohReply => encode_codec_zenoh_reply, count_codec_zenoh_reply;
            CodecZenohErr => encode_codec_zenoh_err, count_codec_zenoh_err;
        ],
        &[
            (&[27, 1, 2, 4, 1, 3], "CodecZenohReply"),
            (&[59, 1, 2, 1, 120, 5, 1, 1], "CodecZenohErr"),
            (&[27, 0, 0, 6, 2], "Default"),
        ]
    );
}

#[test]
fn every_arm_of_the_declaration_is_written_by_its_entry() {
    use codecs::codec_zenoh_declaration::{
        CodecZenohDeclarationView, CodecZenohDeclarationViewVariant, CodecZenohDeclarationWire,
    };
    entries_agree!(
        CodecZenohDeclarationView,
        CodecZenohDeclarationWire,
        CodecZenohDeclarationViewVariant,
        [
            CodecZenohDeclKexpr => encode_codec_zenoh_decl_kexpr, count_codec_zenoh_decl_kexpr;
            CodecZenohUndeclKexpr => encode_codec_zenoh_undecl_kexpr, count_codec_zenoh_undecl_kexpr;
            CodecZenohDeclSubscriber => encode_codec_zenoh_decl_subscriber, count_codec_zenoh_decl_subscriber;
            CodecZenohUndeclSubscriber => encode_codec_zenoh_undecl_subscriber, count_codec_zenoh_undecl_subscriber;
            CodecZenohDeclQueryable => encode_codec_zenoh_decl_queryable, count_codec_zenoh_decl_queryable;
            CodecZenohUndeclQueryable => encode_codec_zenoh_undecl_queryable, count_codec_zenoh_undecl_queryable;
            CodecZenohDeclToken => encode_codec_zenoh_decl_token, count_codec_zenoh_decl_token;
            CodecZenohUndeclToken => encode_codec_zenoh_undecl_token, count_codec_zenoh_undecl_token;
            CodecZenohDeclFinal => encode_codec_zenoh_decl_final, count_codec_zenoh_decl_final;
        ],
        &[
            // A key expression whose suffix says N: mid 0 and N set.
            (&[32, 3, 7, 1, 97], "CodecZenohDeclKexpr"),
            // N and M are the value's own: the arm binds neither.
            (&[97, 0], "CodecZenohUndeclKexpr"),
            (&[2, 1, 5], "CodecZenohDeclSubscriber"),
            (&[3, 2], "CodecZenohUndeclSubscriber"),
            // Z said by the extension, N clear by the key expression.
            (&[132, 1, 5, 33, 1], "CodecZenohDeclQueryable"),
            (&[5, 2], "CodecZenohUndeclQueryable"),
            (&[6, 9, 4], "CodecZenohDeclToken"),
            (&[7, 2], "CodecZenohUndeclToken"),
            (&[26], "CodecZenohDeclFinal"),
            // A tag no arm names: the default arm keeps it.
            (&[27], "Default"),
        ]
    );
}
