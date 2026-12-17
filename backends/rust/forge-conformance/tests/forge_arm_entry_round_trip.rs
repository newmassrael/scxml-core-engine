// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The entry of each arm of a codec's variant (docs/adr/0171): `encode_{arm}`
// writes a value whose arm the sender knows, from a source of its envelope and
// a source of that arm's body, here the parts of each, and `count_{arm}` counts
// what it writes.
//
// What is asserted, for every arm of the network push, request and response, and
// of the push body a reply embeds and the declaration a declare embeds: the parts
// of a value of that arm are written by the arm's entry to the bytes the encode
// of the whole value's parts writes, with the same verdict, and those are the
// frame, which decodes to that arm; the arm's count is that many bytes. The
// frames are the catalog's byte cases of each codec
// (`tests/forge/conformance/numerical_reference.json`), and one frame for each
// declaration whose arm no case holds.
//
// Gated on `alloc` like the other round-trip tests.
#![cfg(feature = "alloc")]

use sce_forge_runtime::codec::{
    Bounded, CodecError, FrameBytes, FrameRun, FrameText, FrameTextRun, Maybe, SceCursor, VecSink,
};

// The catalog's codecs, as `forge_source_round_trip` includes them, with no
// sweep: this file reads the codecs of five variants and their arms.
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

/// What a write answered and the bytes it wrote into a fresh sink, the sink
/// named `$w` in `$write`.
macro_rules! written {
    (|$w:ident| $write:expr) => {{
        let mut bytes = Vec::new();
        let verdict = {
            let $w = &mut VecSink::new(&mut bytes);
            $write
        }
        .answer();
        (verdict, bytes)
    }};
}

/// The entry of the arm `arm` writes what the encode of the whole value
/// writes, `whole`, and both are `frame`; the entry's count is its length.
fn agree(
    frame: &[u8],
    arm: &str,
    whole: (Result<(), CodecError>, Vec<u8>),
    entry: (Result<(), CodecError>, Vec<u8>),
    counted: Result<usize, CodecError>,
) {
    assert_eq!(
        whole,
        (Ok(()), frame.to_vec()),
        "the encode of the parts of {arm} does not write the frame {frame:02x?}"
    );
    assert_eq!(
        entry, whole,
        "the entry of {arm} writes otherwise than the encode for the frame {frame:02x?}"
    );
    assert_eq!(
        counted,
        Ok(frame.len()),
        "the count of {arm} is another length for the frame {frame:02x?}"
    );
}

/// The bytes of `piece` as a run of the one slice, as the parts hold a byte
/// string, within the bound of the field it is handed to.
fn run<'a, const MAX: usize, const MIN: usize>(
    piece: &'a FrameBytes<'a>,
) -> Bounded<FrameRun<'a>, MAX, MIN> {
    Bounded::new(FrameRun::one(piece)).expect("within the field's bound")
}

/// The text `piece` as a text run of the one text, as the parts hold a text,
/// within the bound of the field it is handed to.
fn text<'a, const MAX: usize, const MIN: usize>(
    piece: &'a FrameText<'a>,
) -> Bounded<FrameTextRun<'a>, MAX, MIN> {
    Bounded::new(FrameTextRun::one(piece)).expect("within the field's bound")
}

/// The suffix `a` of a key expression, as a text the parts are lent.
static SUFFIX_A: FrameText<'static> = FrameText::new("a");

/// The parts of a key expression of the id `id` and the suffix `suffix`.
fn wireexpr<'a>(
    id: u64,
    suffix: Option<&'a FrameText<'a>>,
) -> codecs::codec_zenoh_wireexpr::CodecZenohWireexprParts<'a> {
    codecs::codec_zenoh_wireexpr::CodecZenohWireexprParts {
        id,
        suffix: suffix.map(text).into(),
    }
}

/// The parts of a push body whose header is `header` and whose arm is a put
/// of `payload`, or a delete where `payload` is none.
fn push_body(
    header: u8,
    payload: Option<u8>,
) -> codecs::codec_zenoh_push_body::CodecZenohPushBodyParts {
    use codecs::codec_zenoh_del::CodecZenohDelParts;
    use codecs::codec_zenoh_push_body::{CodecZenohPushBodyParts, CodecZenohPushBodyPartsBody};
    use codecs::codec_zenoh_put::CodecZenohPutParts;
    CodecZenohPushBodyParts {
        header,
        body: match payload {
            Some(payload) => {
                CodecZenohPushBodyPartsBody::CodecZenohPut(CodecZenohPutParts { payload })
            }
            None => CodecZenohPushBodyPartsBody::CodecZenohDel(CodecZenohDelParts {}),
        },
    }
}

/// The frame decodes, as the view `$view`, to a value whose arm is matched by
/// `$arm`.
macro_rules! decodes_to {
    ($view:ty, $frame:expr, $arm:pat) => {{
        let frame: &[u8] = $frame;
        let view = <$view>::decode(&mut SceCursor::new(frame)).unwrap_or_else(|e| {
            panic!(
                "{} refuses the frame {frame:02x?}: {e:?}",
                stringify!($view)
            )
        });
        assert!(
            matches!(view.body, $arm),
            "the frame {frame:02x?} of {} decodes to another arm",
            stringify!($view)
        );
    }};
}

#[test]
fn every_arm_of_the_push_is_written_by_its_entry() {
    use codecs::codec_zenoh_push::{
        CodecZenohPushEnvelopeParts as Envelope, CodecZenohPushParts as Parts,
        CodecZenohPushPartsBody as Body, CodecZenohPushUnknownTag as Tag,
        CodecZenohPushView as View, CodecZenohPushViewVariant as Arm, CodecZenohPushWire as Wire,
    };
    let frame: &[u8] = &[29, 1, 7];
    let (envelope, body) = (Envelope { header: 29 }, push_body(1, Some(7)));
    let parts = Parts {
        header: 29,
        body: Body::CodecZenohPushBody(body.clone()),
    };
    agree(
        frame,
        "CodecZenohPushBody",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_codec_zenoh_push_body(&envelope, &body, w)),
        Wire::count_codec_zenoh_push_body(&envelope, &body).counted(),
    );
    decodes_to!(View, frame, Arm::CodecZenohPushBody(_));

    // A tag no arm names: the default arm keeps it, with a delete for its body.
    let frame: &[u8] = &[62, 2];
    let tag = Tag::new(30).expect("no arm names 30");
    let (envelope, body) = (Envelope { header: 62 }, push_body(2, None));
    let parts = Parts {
        header: 62,
        body: Body::Default {
            tag,
            body: body.clone(),
        },
    };
    agree(
        frame,
        "Default",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_default(&envelope, tag, &body, w)),
        Wire::count_default(&envelope, tag, &body).counted(),
    );
    decodes_to!(View, frame, Arm::Default { .. });
}

#[test]
fn every_arm_of_the_push_body_is_written_by_its_entry() {
    use codecs::codec_zenoh_del::CodecZenohDelParts;
    use codecs::codec_zenoh_push_body::{
        CodecZenohPushBodyEnvelopeParts as Envelope, CodecZenohPushBodyUnknownTag as Tag,
        CodecZenohPushBodyView as View, CodecZenohPushBodyViewVariant as Arm,
        CodecZenohPushBodyWire as Wire,
    };
    use codecs::codec_zenoh_put::CodecZenohPutParts;

    let frame: &[u8] = &[1, 7];
    let (envelope, body) = (Envelope { header: 1 }, CodecZenohPutParts { payload: 7 });
    agree(
        frame,
        "CodecZenohPut",
        written!(|w| push_body(1, Some(7)).encode(w)),
        written!(|w| Wire::encode_codec_zenoh_put(&envelope, &body, w)),
        Wire::count_codec_zenoh_put(&envelope, &body).counted(),
    );
    decodes_to!(View, frame, Arm::CodecZenohPut(_));

    let frame: &[u8] = &[34];
    let (envelope, body) = (Envelope { header: 34 }, CodecZenohDelParts {});
    agree(
        frame,
        "CodecZenohDel",
        written!(|w| push_body(34, None).encode(w)),
        written!(|w| Wire::encode_codec_zenoh_del(&envelope, &body, w)),
        Wire::count_codec_zenoh_del(&envelope, &body).counted(),
    );
    decodes_to!(View, frame, Arm::CodecZenohDel(_));

    let frame: &[u8] = &[240, 1];
    let tag = Tag::new(16).expect("no arm names 16");
    let (envelope, body) = (Envelope { header: 240 }, CodecZenohPutParts { payload: 1 });
    let parts = codecs::codec_zenoh_push_body::CodecZenohPushBodyParts {
        header: 240,
        body: codecs::codec_zenoh_push_body::CodecZenohPushBodyPartsBody::Default {
            tag,
            body: body.clone(),
        },
    };
    agree(
        frame,
        "Default",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_default(&envelope, tag, &body, w)),
        Wire::count_default(&envelope, tag, &body).counted(),
    );
    decodes_to!(View, frame, Arm::Default { .. });
}

#[test]
fn every_arm_of_the_request_is_written_by_its_entry() {
    use codecs::codec_zenoh_msg_del::CodecZenohMsgDelParts;
    use codecs::codec_zenoh_msg_put::CodecZenohMsgPutParts;
    use codecs::codec_zenoh_query::CodecZenohQueryParts;
    use codecs::codec_zenoh_request::{
        CodecZenohRequestEnvelopeParts as Envelope, CodecZenohRequestPartsBody as Body,
        CodecZenohRequestUnknownTag as Tag, CodecZenohRequestView as View,
        CodecZenohRequestViewVariant as Arm, CodecZenohRequestWire as Wire,
    };
    let envelope = |header, rid, keyexpr| Envelope {
        header,
        rid,
        keyexpr,
        extensions: Maybe::none(),
    };
    /// The parts of the request whose envelope is `envelope` and whose arm
    /// is `body`.
    fn whole<'a>(
        envelope: &codecs::codec_zenoh_request::CodecZenohRequestEnvelopeParts<'a>,
        body: codecs::codec_zenoh_request::CodecZenohRequestPartsBody<'a>,
    ) -> codecs::codec_zenoh_request::CodecZenohRequestParts<'a> {
        codecs::codec_zenoh_request::CodecZenohRequestParts {
            header: envelope.header,
            rid: envelope.rid,
            keyexpr: envelope.keyexpr.clone(),
            extensions: Maybe::none(),
            body,
        }
    }
    let query = |header| CodecZenohQueryParts {
        header,
        consolidation: Maybe::none(),
        parameters: Maybe::none(),
        extensions: Maybe::none(),
    };

    let frame: &[u8] = &[28, 1, 5, 1, 1, 170];
    let payload = FrameBytes::new(&[170]);
    let (head, body) = (
        envelope(28, 1, wireexpr(5, None)),
        CodecZenohMsgPutParts {
            header: 1,
            timestamp: Maybe::none(),
            encoding: Maybe::none(),
            extensions: Maybe::none(),
            payload: run(&payload),
        },
    );
    let parts = whole(&head, Body::CodecZenohMsgPut(body.clone()));
    agree(
        frame,
        "CodecZenohMsgPut",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_codec_zenoh_msg_put(&head, &body, w)),
        Wire::count_codec_zenoh_msg_put(&head, &body).counted(),
    );
    decodes_to!(View<'_>, frame, Arm::CodecZenohMsgPut(_));

    let frame: &[u8] = &[60, 128, 1, 5, 1, 97, 2];
    let (head, body) = (
        envelope(60, 128, wireexpr(5, Some(&SUFFIX_A))),
        CodecZenohMsgDelParts {
            header: 2,
            timestamp: Maybe::none(),
            extensions: Maybe::none(),
        },
    );
    let parts = whole(&head, Body::CodecZenohMsgDel(body.clone()));
    agree(
        frame,
        "CodecZenohMsgDel",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_codec_zenoh_msg_del(&head, &body, w)),
        Wire::count_codec_zenoh_msg_del(&head, &body).counted(),
    );
    decodes_to!(View<'_>, frame, Arm::CodecZenohMsgDel(_));

    let frame: &[u8] = &[28, 2, 0, 3];
    let (head, body) = (envelope(28, 2, wireexpr(0, None)), query(3));
    let parts = whole(&head, Body::CodecZenohQuery(body.clone()));
    agree(
        frame,
        "CodecZenohQuery",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_codec_zenoh_query(&head, &body, w)),
        Wire::count_codec_zenoh_query(&head, &body).counted(),
    );
    decodes_to!(View<'_>, frame, Arm::CodecZenohQuery(_));

    // The body's header is the tag the variant peeks, here one no arm names.
    let frame: &[u8] = &[28, 3, 0, 7];
    let tag = Tag::new(7).expect("no arm names 7");
    let (head, body) = (envelope(28, 3, wireexpr(0, None)), query(7));
    let parts = whole(
        &head,
        Body::Default {
            tag,
            body: body.clone(),
        },
    );
    agree(
        frame,
        "Default",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_default(&head, tag, &body, w)),
        Wire::count_default(&head, tag, &body).counted(),
    );
    decodes_to!(View<'_>, frame, Arm::Default { .. });
}

#[test]
fn every_arm_of_the_response_is_written_by_its_entry() {
    use codecs::codec_zenoh_err::CodecZenohErrParts;
    use codecs::codec_zenoh_reply::CodecZenohReplyParts;
    use codecs::codec_zenoh_response::{
        CodecZenohResponseEnvelopeParts as Envelope, CodecZenohResponsePartsBody as Body,
        CodecZenohResponseUnknownTag as Tag, CodecZenohResponseView as View,
        CodecZenohResponseViewVariant as Arm, CodecZenohResponseWire as Wire,
    };
    /// The suffix `x` of the response's key expression.
    static SUFFIX_X: FrameText<'static> = FrameText::new("x");
    let envelope =
        |header, request_id, key_id, suffix: Option<&'static FrameText<'static>>| Envelope {
            header,
            request_id,
            key_id,
            suffix: suffix.map(text).into(),
            extensions: Maybe::none(),
        };
    /// The parts of the response whose envelope is `envelope` and whose arm
    /// is `body`.
    fn whole<'a>(
        envelope: &codecs::codec_zenoh_response::CodecZenohResponseEnvelopeParts<'a>,
        body: codecs::codec_zenoh_response::CodecZenohResponsePartsBody<'a>,
    ) -> codecs::codec_zenoh_response::CodecZenohResponseParts<'a> {
        codecs::codec_zenoh_response::CodecZenohResponseParts {
            header: envelope.header,
            request_id: envelope.request_id,
            key_id: envelope.key_id,
            suffix: envelope.suffix.clone(),
            extensions: Maybe::none(),
            body,
        }
    }
    let reply = |header, body| CodecZenohReplyParts {
        header,
        consolidation: Maybe::none(),
        extensions: Maybe::none(),
        body,
    };

    let frame: &[u8] = &[27, 1, 2, 4, 1, 3];
    let (head, body) = (envelope(27, 1, 2, None), reply(4, push_body(1, Some(3))));
    let parts = whole(&head, Body::CodecZenohReply(body.clone()));
    agree(
        frame,
        "CodecZenohReply",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_codec_zenoh_reply(&head, &body, w)),
        Wire::count_codec_zenoh_reply(&head, &body).counted(),
    );
    decodes_to!(View<'_>, frame, Arm::CodecZenohReply(_));

    let frame: &[u8] = &[59, 1, 2, 1, 120, 5, 1, 1];
    let payload = FrameBytes::new(&[1]);
    let (head, body) = (
        envelope(59, 1, 2, Some(&SUFFIX_X)),
        CodecZenohErrParts {
            header: 5,
            encoding: Maybe::none(),
            extensions: Maybe::none(),
            payload: run(&payload),
        },
    );
    let parts = whole(&head, Body::CodecZenohErr(body.clone()));
    agree(
        frame,
        "CodecZenohErr",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_codec_zenoh_err(&head, &body, w)),
        Wire::count_codec_zenoh_err(&head, &body).counted(),
    );
    decodes_to!(View<'_>, frame, Arm::CodecZenohErr(_));

    // The body's header is the tag the variant peeks, here one no arm names.
    let frame: &[u8] = &[27, 0, 0, 6, 2];
    let tag = Tag::new(6).expect("no arm names 6");
    let (head, body) = (envelope(27, 0, 0, None), reply(6, push_body(2, None)));
    let parts = whole(
        &head,
        Body::Default {
            tag,
            body: body.clone(),
        },
    );
    agree(
        frame,
        "Default",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_default(&head, tag, &body, w)),
        Wire::count_default(&head, tag, &body).counted(),
    );
    decodes_to!(View<'_>, frame, Arm::Default { .. });
}

/// One arm of the declaration: the frame, the header the envelope holds, the
/// arm's body as `$body`, and the arm's variant, entry and count.
macro_rules! declaration_arm {
    ($frame:expr, $header:expr, $body:expr, $arm:ident => $entry:ident, $count:ident) => {{
        use codecs::codec_zenoh_declaration::{
            CodecZenohDeclarationEnvelopeParts as Envelope, CodecZenohDeclarationParts as Parts,
            CodecZenohDeclarationPartsBody as Body, CodecZenohDeclarationView as View,
            CodecZenohDeclarationViewVariant as Arm, CodecZenohDeclarationWire as Wire,
        };
        let frame: &[u8] = $frame;
        let (envelope, body) = (Envelope { header: $header }, $body);
        let parts = Parts {
            header: $header,
            body: Body::$arm(body.clone()),
        };
        agree(
            frame,
            stringify!($arm),
            written!(|w| parts.encode(w)),
            written!(|w| Wire::$entry(&envelope, &body, w)),
            Wire::$count(&envelope, &body).counted(),
        );
        decodes_to!(View<'_>, frame, Arm::$arm(_));
    }};
}

#[test]
fn every_arm_of_the_declaration_is_written_by_its_entry() {
    use codecs::codec_zenoh_decl_final::CodecZenohDeclFinalParts;
    use codecs::codec_zenoh_decl_kexpr::CodecZenohDeclKexprParts;
    use codecs::codec_zenoh_decl_queryable::{
        CodecZenohDeclQueryableParts, CodecZenohDeclQueryableZ,
    };
    use codecs::codec_zenoh_decl_subscriber::CodecZenohDeclSubscriberParts;
    use codecs::codec_zenoh_decl_token::CodecZenohDeclTokenParts;
    use codecs::codec_zenoh_undecl_kexpr::CodecZenohUndeclKexprParts;
    use codecs::codec_zenoh_undecl_queryable::CodecZenohUndeclQueryableParts;
    use codecs::codec_zenoh_undecl_subscriber::CodecZenohUndeclSubscriberParts;
    use codecs::codec_zenoh_undecl_token::CodecZenohUndeclTokenParts;

    // A key expression whose suffix says N: mid 0 and N set.
    declaration_arm!(
        &[32, 3, 7, 1, 97],
        32,
        CodecZenohDeclKexprParts {
            id: 3,
            wireexpr: wireexpr(7, Some(&SUFFIX_A)),
        },
        CodecZenohDeclKexpr => encode_codec_zenoh_decl_kexpr, count_codec_zenoh_decl_kexpr
    );
    // N and M are the value's own: the arm binds neither.
    declaration_arm!(
        &[97, 0],
        97,
        CodecZenohUndeclKexprParts { id: 0 },
        CodecZenohUndeclKexpr => encode_codec_zenoh_undecl_kexpr, count_codec_zenoh_undecl_kexpr
    );
    declaration_arm!(
        &[2, 1, 5],
        2,
        CodecZenohDeclSubscriberParts {
            id: 1,
            wireexpr: wireexpr(5, None),
        },
        CodecZenohDeclSubscriber => encode_codec_zenoh_decl_subscriber, count_codec_zenoh_decl_subscriber
    );
    declaration_arm!(
        &[3, 2],
        3,
        CodecZenohUndeclSubscriberParts {
            id: 2,
            ext_keyexpr: Maybe::none(),
        },
        CodecZenohUndeclSubscriber => encode_codec_zenoh_undecl_subscriber, count_codec_zenoh_undecl_subscriber
    );
    // Z said by the extension, N clear by the key expression.
    declaration_arm!(
        &[132, 1, 5, 33, 1],
        132,
        CodecZenohDeclQueryableParts {
            id: 1,
            wireexpr: wireexpr(5, None),
            z: Some(CodecZenohDeclQueryableZ {
                ext_type: 33,
                ext_value: 1,
            }),
        },
        CodecZenohDeclQueryable => encode_codec_zenoh_decl_queryable, count_codec_zenoh_decl_queryable
    );
    declaration_arm!(
        &[5, 2],
        5,
        CodecZenohUndeclQueryableParts {
            id: 2,
            ext_keyexpr: Maybe::none(),
        },
        CodecZenohUndeclQueryable => encode_codec_zenoh_undecl_queryable, count_codec_zenoh_undecl_queryable
    );
    declaration_arm!(
        &[6, 9, 4],
        6,
        CodecZenohDeclTokenParts {
            id: 9,
            wireexpr: wireexpr(4, None),
        },
        CodecZenohDeclToken => encode_codec_zenoh_decl_token, count_codec_zenoh_decl_token
    );
    declaration_arm!(
        &[7, 2],
        7,
        CodecZenohUndeclTokenParts {
            id: 2,
            ext_keyexpr: Maybe::none(),
        },
        CodecZenohUndeclToken => encode_codec_zenoh_undecl_token, count_codec_zenoh_undecl_token
    );
    declaration_arm!(
        &[26],
        26,
        CodecZenohDeclFinalParts {},
        CodecZenohDeclFinal => encode_codec_zenoh_decl_final, count_codec_zenoh_decl_final
    );

    // A tag no arm names: the default arm keeps it.
    use codecs::codec_zenoh_declaration::{
        CodecZenohDeclarationEnvelopeParts as Envelope, CodecZenohDeclarationParts as Parts,
        CodecZenohDeclarationPartsBody as Body, CodecZenohDeclarationUnknownTag as Tag,
        CodecZenohDeclarationView as View, CodecZenohDeclarationViewVariant as Arm,
        CodecZenohDeclarationWire as Wire,
    };
    let frame: &[u8] = &[27];
    let tag = Tag::new(27).expect("no arm names 27");
    let (envelope, body) = (Envelope { header: 27 }, CodecZenohDeclFinalParts {});
    let parts = Parts {
        header: 27,
        body: Body::Default {
            tag,
            body: body.clone(),
        },
    };
    agree(
        frame,
        "Default",
        written!(|w| parts.encode(w)),
        written!(|w| Wire::encode_default(&envelope, tag, &body, w)),
        Wire::count_default(&envelope, tag, &body).counted(),
    );
    decodes_to!(View<'_>, frame, Arm::Default { .. });
}
