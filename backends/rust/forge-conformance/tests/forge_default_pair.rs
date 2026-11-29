// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The default arm of a variant whose body is handed bits of the tag
// (docs/adr/0100 §1.2): its value is the pair of the tag and the body, built
// by one checked constructor that refuses a body whose arm the tag's bits do
// not name, and a decode builds the pair it reads.
//
// What is asserted, on `codec_variant_tag_except` (the encoding is bits 5 and
// 6 of the tag): `new` takes a body that holds the arm the encoding names and
// refuses one that holds another; the unknown tag refuses a tag with Z set; a
// frame of the default arm decodes to a pair whose body holds the arm its tag
// names, and encodes back to the frame. The known arm 0x04 uses the same import,
// and its tag fixes the encoding at 0, so it holds the body's unit arm itself.
//
// Gated on `alloc` like the other round-trip tests.
#![cfg(feature = "alloc")]

use sce_forge_runtime::codec::SceCursor;

// The catalog's codecs, as `forge_source_round_trip` includes them, with no
// sweep: this file reads three of them.
macro_rules! sweep_codec {
    ($($sweep:tt)*) => {};
}

include!(concat!(env!("OUT_DIR"), "/source_sweeps.rs"));

use codecs::codec_variant_tag_except::{
    CodecVariantTagExceptDefaultArm, CodecVariantTagExceptUnknownTag, CodecVariantTagExceptView,
    CodecVariantTagExceptViewVariant,
};
use codecs::codec_variant_tag_except_by_enc::{
    CodecVariantTagExceptByEncParts, CodecVariantTagExceptByEncPartsBody,
    CodecVariantTagExceptByEncWire,
};
use codecs::codec_variant_tag_except_qos::CodecVariantTagExceptQosParts;

#[test]
fn a_default_arm_is_built_only_with_the_body_its_tag_names() {
    let qos = CodecVariantTagExceptQosParts { value: 9 };
    let body = CodecVariantTagExceptByEncParts {
        body: CodecVariantTagExceptByEncPartsBody::CodecVariantTagExceptQos(&qos),
    };
    // 0x25: encoding 1, which names the z64 arm the body holds.
    let z64 = CodecVariantTagExceptUnknownTag::new(0x25).expect("no arm names 0x25");
    let pair = CodecVariantTagExceptDefaultArm::new(z64, &body).expect("the body holds arm 1");
    assert_eq!(pair.tag().get(), 0x25);
    // 0x45: encoding 2, which names the zbuf arm, not the one the body holds.
    let zbuf = CodecVariantTagExceptUnknownTag::new(0x45).expect("no arm names 0x45");
    assert!(CodecVariantTagExceptDefaultArm::new(zbuf, &body).is_none());
    // Z is no bit of the tag, and 0x21 is an arm's.
    assert!(CodecVariantTagExceptUnknownTag::new(0xA5).is_none());
    assert!(CodecVariantTagExceptUnknownTag::new(0x21).is_none());
}

#[test]
fn a_decoded_default_arm_holds_the_body_its_tag_names() {
    // Z set and the tag 0x45 (encoding 2): a zbuf body of one byte.
    let frame = [0xC5, 0x01, 0x07];
    let view = CodecVariantTagExceptView::decode(&mut SceCursor::new(&frame))
        .expect("a frame of the default arm");
    match &view.body {
        CodecVariantTagExceptViewVariant::Default(pair) => {
            assert_eq!(pair.tag().get(), 0x45);
            assert_eq!(CodecVariantTagExceptByEncWire::tag_of(pair.body()), 2);
        }
        _ => panic!("0x45 names no arm of the entry"),
    }
    assert_eq!(view.header, 0xC5);
    assert_eq!(view.encode_to_vec(), frame);
}

#[test]
fn a_known_arm_whose_body_tag_is_its_own_holds_the_one_arm_it_names() {
    // The arm 0x04 with Z set: encoding 0, the unit arm, which writes nothing.
    let frame = [0x84];
    let view = CodecVariantTagExceptView::decode(&mut SceCursor::new(&frame))
        .expect("a frame of the arm 0x04");
    match &view.body {
        CodecVariantTagExceptViewVariant::CodecVariantTagExceptByEnc(unit) => {
            // The arm holds the unit arm's view, not the body's whole variant.
            let _: &codecs::codec_variant_tag_except_unit::CodecVariantTagExceptUnitView = unit;
        }
        _ => panic!("0x04 names the arm that holds the body"),
    }
    assert_eq!(view.encode_to_vec(), frame);
}
