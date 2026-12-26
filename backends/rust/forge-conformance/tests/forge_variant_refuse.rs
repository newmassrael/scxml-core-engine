// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The round trip reaches `encode_to_vec`, which is gated on `alloc`, as the
// other generated-codec tests of this crate are.
#![cfg(feature = "alloc")]

//! A variant that refuses the tags its rules cover (docs/adr/0100 §2), and the
//! element of a list ended by lookahead answering a tag it names nothing for
//! (§5.2), compiled and run in both builds.
//!
//! The catalog's `codec_variant_refuse` dispatches on the low four bits of its
//! header, `kind`: 1 to 3 name an arm, the first refusal covers 12 to 15 in
//! every build, the second covers 8 where this crate's `strict-refusal`
//! feature is on, and the default arm keeps every other kind. The catalog's
//! cases state the default build, the feature on. `cargo test -p
//! sce-forge-conformance --no-default-features --features alloc --test
//! forge_variant_refuse` builds the codecs without it, where the default arm
//! keeps the kind 8, and its unknown tag admits it.

mod codecs {
    pub mod codec_variant_tag_except_unit {
        include!(concat!(
            env!("OUT_DIR"),
            "/codec_variant_tag_except_unit.rs"
        ));
    }
    pub mod codec_variant_tag_except_qos {
        include!(concat!(env!("OUT_DIR"), "/codec_variant_tag_except_qos.rs"));
    }
    pub mod codec_variant_refuse_short {
        include!(concat!(env!("OUT_DIR"), "/codec_variant_refuse_short.rs"));
    }
    pub mod codec_variant_refuse_long {
        include!(concat!(env!("OUT_DIR"), "/codec_variant_refuse_long.rs"));
    }
    pub mod codec_variant_refuse_peeked {
        include!(concat!(env!("OUT_DIR"), "/codec_variant_refuse_peeked.rs"));
    }
    pub mod codec_variant_refuse_by_enc {
        include!(concat!(env!("OUT_DIR"), "/codec_variant_refuse_by_enc.rs"));
    }
    pub mod codec_variant_refuse {
        include!(concat!(env!("OUT_DIR"), "/codec_variant_refuse.rs"));
    }
    pub mod codec_repeat_until_unmatched_push {
        include!(concat!(
            env!("OUT_DIR"),
            "/codec_repeat_until_unmatched_push.rs"
        ));
    }
    pub mod codec_repeat_until_unmatched_declare {
        include!(concat!(
            env!("OUT_DIR"),
            "/codec_repeat_until_unmatched_declare.rs"
        ));
    }
    pub mod codec_repeat_until_unmatched_message {
        include!(concat!(
            env!("OUT_DIR"),
            "/codec_repeat_until_unmatched_message.rs"
        ));
    }
}

use codecs::codec_repeat_until_unmatched_message::CodecRepeatUntilUnmatchedMessage;
use codecs::codec_variant_refuse::{CodecVariantRefuse, CodecVariantRefuseUnknownTag};
use sce_forge_runtime::codec::{CodecError, SceCursor};

/// A frame of the kind 8, which the second refusal covers, then the byte the
/// default arm's body reads as its value, 5.
const KIND_8: [u8; 2] = [0x08, 0x05];

/// The codec states each rule by its ordinal in every build, the one
/// `refused_rule` names beside a `TagRefused`: the rule a build leaves out of
/// force keeps its place.
#[test]
fn the_codec_states_each_rule_by_its_ordinal() {
    assert_eq!(
        CodecVariantRefuse::REFUSALS.to_vec(),
        vec![(0xC_u64, 0xC_u64), (0xF, 0x8)]
    );
}

/// A kind the first refusal covers is refused with its ordinal in every
/// build, before the default arm reads a byte of it.
#[test]
fn a_tag_a_rule_in_force_covers_is_refused_by_its_ordinal() {
    for kind in [0x0C, 0x0D, 0x0E, 0x0F, 0x8F, 0xFF] {
        let frame = [kind, 0x05];
        let mut cursor = SceCursor::new(&frame);
        assert_eq!(
            CodecVariantRefuse::decode(&mut cursor).err(),
            Some(CodecError::TagRefused),
            "the header {kind:#x}"
        );
        assert_eq!(cursor.refused_rule(), Some(0), "the header {kind:#x}");
    }
}

/// The records of a sequence and the dispatch of its next frame, which read a
/// peeked tag apart from any frame's decode, answer the rule that refused it as
/// the decode does, and a frame read whole answers none.
///
/// Turns red where the records or the dispatch leave the ordinal out, or the
/// records' own `refused_rule` answers another reader's.
#[test]
fn the_records_and_the_dispatch_of_a_peeked_tag_answer_the_rule_that_refused_it() {
    use codecs::codec_variant_refuse_long::CodecVariantRefuseLongView;
    use codecs::codec_variant_refuse_peeked::{
        CodecVariantRefusePeekedRecords, CodecVariantRefusePeekedView,
        CodecVariantRefusePeekedVisitor,
    };
    use codecs::codec_variant_refuse_short::CodecVariantRefuseShortView;

    /// A visitor that answers the payload of the arm it is handed.
    struct Payload;

    impl<'f, H> CodecVariantRefusePeekedVisitor<'f, H> for Payload {
        type Out = u16;

        fn visit_codec_variant_refuse_short(
            &mut self,
            view: CodecVariantRefuseShortView,
            _hook: &mut H,
        ) -> u16 {
            u16::from(view.payload)
        }

        fn visit_codec_variant_refuse_long(
            &mut self,
            view: CodecVariantRefuseLongView,
            _hook: &mut H,
        ) -> u16 {
            view.payload
        }
    }

    // A frame of the short arm, one of the long, and one whose op, 2, the rule
    // covers.
    let frames = [0x00, 0x05, 0x01, 0x07, 0x00, 0x02, 0x09];

    let mut records = CodecVariantRefusePeekedRecords::new(&frames);
    assert!(records.next().is_some());
    assert!(records.next().is_some());
    assert_eq!((records.verdict(), records.refused_rule()), (Ok(()), None));
    assert!(records.next().is_none());
    assert_eq!(
        (records.verdict(), records.refused_rule()),
        (Err(CodecError::TagRefused), Some(0))
    );
    assert_eq!(records.consumed(), 5);

    let mut cursor = SceCursor::new(&frames);
    for payload in [5, 7] {
        assert_eq!(
            CodecVariantRefusePeekedView::dispatch(&mut cursor, &mut Payload),
            Ok(payload)
        );
        assert_eq!(cursor.refused_rule(), None);
    }
    assert_eq!(
        CodecVariantRefusePeekedView::dispatch(&mut cursor, &mut Payload),
        Err(CodecError::TagRefused)
    );
    assert_eq!((cursor.refused_rule(), cursor.remaining()), (Some(0), 2));
}

/// No value holds a kind an arm names or a rule in force covers: the default
/// arm's tag is a kind neither does (docs/adr/0100 §2.3).
#[test]
fn the_default_arm_holds_no_tag_a_rule_in_force_covers() {
    for kind in [0x1, 0x2, 0x3, 0xC, 0xD, 0xE, 0xF] {
        assert!(
            CodecVariantRefuseUnknownTag::new(kind).is_none(),
            "the kind {kind:#x} is an arm's or the first rule's"
        );
    }
    for kind in [0x0, 0x4, 0x5, 0x6, 0x7, 0x9, 0xA, 0xB] {
        assert!(
            CodecVariantRefuseUnknownTag::new(kind).is_some(),
            "the kind {kind:#x} is the default arm's"
        );
    }
}

/// With the feature on, the second refusal is in force: the kind 8 is
/// refused with the ordinal 1, and no value holds it.
#[cfg(feature = "strict-refusal")]
#[test]
fn where_the_feature_is_on_its_rule_refuses_the_tag() {
    let mut cursor = SceCursor::new(&KIND_8);
    assert_eq!(
        CodecVariantRefuse::decode(&mut cursor).err(),
        Some(CodecError::TagRefused)
    );
    assert_eq!(cursor.refused_rule(), Some(1));
    assert!(CodecVariantRefuseUnknownTag::new(0x8).is_none());
}

/// With the feature off, the second refusal is not in force: the default arm
/// keeps the kind 8, and the frame re-encodes byte for byte.
#[cfg(not(feature = "strict-refusal"))]
#[test]
fn where_the_feature_is_off_the_default_arm_keeps_the_tag() {
    use codecs::codec_variant_refuse::CodecVariantRefuseVariant;

    let mut cursor = SceCursor::new(&KIND_8);
    let decoded =
        CodecVariantRefuse::decode(&mut cursor).expect("the kind 8 reaches the default arm");
    assert_eq!(
        cursor.remaining(),
        0,
        "the default arm reads the whole frame"
    );
    match &decoded.body {
        CodecVariantRefuseVariant::Default { tag, body } => {
            assert_eq!(tag.get(), 0x8);
            assert_eq!(body.value, 5);
        }
        other => panic!("the kind 8 must reach the default arm; got {other:?}"),
    }
    // The encode refuses a tag of the kind 3's body past `enc`, so it answers.
    assert_eq!(decoded.encode_to_vec(), Ok(KIND_8.to_vec()));
    assert!(CodecVariantRefuseUnknownTag::new(0x8).is_some());
}

/// The element of a list ended by lookahead, read alone, answers an id it
/// names no arm for and no refusal covers with `TagUnmatched`, the byte it
/// peeked left unread for what follows (docs/adr/0100 §5.2).
#[test]
fn a_tag_no_arm_names_is_unmatched_and_left_unread() {
    let frame = [0x04, 0x00];
    let mut cursor = SceCursor::new(&frame);
    assert_eq!(
        CodecRepeatUntilUnmatchedMessage::decode(&mut cursor).err(),
        Some(CodecError::TagUnmatched)
    );
    assert_eq!(
        cursor.remaining(),
        frame.len(),
        "the peeked byte is left unread"
    );
}
