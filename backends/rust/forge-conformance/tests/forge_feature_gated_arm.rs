// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The round trip reaches `encode_to_vec`, which is gated on `alloc`, as the
// other generated-codec tests of this crate are.
#![cfg(feature = "alloc")]

//! An arm compiled under a build feature (docs/adr/0072), compiled and run in
//! both builds.
//!
//! `fixtures/codec_feature_gated_arm.scxml` dispatches on the low two bits of
//! the next byte: 0x01 to arm A (the default arm), 0x02 to arm B, which names
//! the feature `gated-arm`, and anything else to the catch-all, whose body is
//! arm A's codec. `fixtures/codec_feature_gated_arm_no_catch_all.scxml`
//! dispatches on one bit: 0x00 to its arm A, 0x01 to its arm B under the same
//! feature, and has no catch-all. This crate declares `gated-arm` and turns it
//! on by default.
//!
//! The default build holds both arms B. `cargo test -p sce-forge-conformance
//! --no-default-features --features alloc --test forge_feature_gated_arm`
//! builds the codecs without them: the modules of the arm B codecs are not
//! compiled either, so that build also shows the generated codecs name arm B
//! nowhere outside the items its feature gates. There, a frame of arm B is
//! refused with `CodecError::VariantArmNotBuilt`: the tag is one the document
//! names, so the catch-all does not read it as its own.

mod gated_arm_codecs {
    pub mod codec_default_marker_arm_a {
        include!(concat!(env!("OUT_DIR"), "/codec_default_marker_arm_a.rs"));
    }
    // An arm B's own codec is compiled only where the arm is: a build without
    // the feature that still named it anywhere would not compile.
    #[cfg(feature = "gated-arm")]
    pub mod codec_default_marker_arm_b {
        include!(concat!(env!("OUT_DIR"), "/codec_default_marker_arm_b.rs"));
    }
    pub mod codec_feature_gated_arm {
        include!(concat!(env!("OUT_DIR"), "/codec_feature_gated_arm.rs"));
    }
    pub mod codec_peek_arm_a {
        include!(concat!(env!("OUT_DIR"), "/codec_peek_arm_a.rs"));
    }
    #[cfg(feature = "gated-arm")]
    pub mod codec_peek_arm_b {
        include!(concat!(env!("OUT_DIR"), "/codec_peek_arm_b.rs"));
    }
    pub mod codec_feature_gated_arm_no_catch_all {
        include!(concat!(
            env!("OUT_DIR"),
            "/codec_feature_gated_arm_no_catch_all.rs"
        ));
    }
    pub mod codec_gated_held_a {
        include!(concat!(env!("OUT_DIR"), "/codec_gated_held_a.rs"));
    }
    #[cfg(feature = "gated-arm")]
    pub mod codec_gated_held_b {
        include!(concat!(env!("OUT_DIR"), "/codec_gated_held_b.rs"));
    }
    pub mod codec_feature_gated_arm_held {
        include!(concat!(env!("OUT_DIR"), "/codec_feature_gated_arm_held.rs"));
    }
}

use gated_arm_codecs::codec_feature_gated_arm::{
    CodecFeatureGatedArm, CodecFeatureGatedArmVariant,
};
use gated_arm_codecs::codec_feature_gated_arm_no_catch_all::{
    CodecFeatureGatedArmNoCatchAll, CodecFeatureGatedArmNoCatchAllVariant,
};
use sce_forge_runtime::codec::SceCursor;

/// A frame arm B's codec writes: the header byte with tag 0x02, then a
/// two-byte payload.
const ARM_B_FRAME: [u8; 3] = [0x02, 0x12, 0x34];

/// A frame the peek-byte arm B writes: the header byte with tag 0x01, then a
/// two-byte payload.
const PEEK_ARM_B_FRAME: [u8; 3] = [0x01, 0x12, 0x34];

/// The owned form of a variant whose arms hold bytes, in each profile: the
/// codec's storage trait asks for what a gated arm asks only where the arm is
/// compiled, so both builds generate one that `Inline` and `Heap` satisfy
/// (docs/adr/0077 §7).
#[test]
fn a_variant_of_a_gated_arm_has_an_owned_form_in_every_profile() {
    use gated_arm_codecs::codec_feature_gated_arm_held::CodecFeatureGatedArmHeld;
    use sce_forge_runtime::codec::{Heap, Inline};

    let frame = [0x00, 0x02, 0xAA, 0xBB];
    let mut cursor = SceCursor::new(&frame);
    let held = CodecFeatureGatedArmHeld::decode(&mut cursor)
        .expect("the arm every build holds decodes")
        .try_into_owned_in::<Inline>()
        .expect("two bytes fit its bound");
    assert_eq!(held.encode_to_vec(), frame);

    let mut cursor = SceCursor::new(&frame);
    let grown = CodecFeatureGatedArmHeld::decode(&mut cursor)
        .expect("the arm every build holds decodes")
        .try_into_owned_in::<Heap>()
        .expect("a growable profile holds it");
    assert_eq!(grown.encode_to_vec(), frame);
}

/// Arm A is the default arm in every build: the default value is arm A's, and
/// it decodes back into arm A.
#[test]
fn the_default_arm_is_held_by_every_build() {
    let bytes = CodecFeatureGatedArm::default().encode_to_vec();
    assert_eq!(
        bytes,
        vec![0x01, 0x00],
        "the default value is arm A's (header 0x01, one payload byte)"
    );
    let mut cursor = SceCursor::new(&bytes);
    let decoded = CodecFeatureGatedArm::decode(&mut cursor).expect("arm A's frame decodes");
    assert_eq!(cursor.remaining(), 0);
    match decoded.body {
        CodecFeatureGatedArmVariant::CodecDefaultMarkerArmA(a) => {
            assert_eq!((a.header, a.payload), (0x01, 0x00));
        }
        other => panic!("tag 0x01 must decode into arm A; got {other:?}"),
    }
}

/// A tag no arm names reaches the catch-all in every build.
#[test]
fn a_tag_the_document_does_not_name_reaches_the_catch_all() {
    let frame = [0x03, 0x07];
    let mut cursor = SceCursor::new(&frame);
    let decoded = CodecFeatureGatedArm::decode(&mut cursor).expect("the catch-all decodes");
    match &decoded.body {
        CodecFeatureGatedArmVariant::Default { tag, body } => {
            assert_eq!(tag.get(), 0x03);
            assert_eq!((body.header, body.payload), (0x03, 0x07));
        }
        other => panic!("tag 0x03 must reach the catch-all; got {other:?}"),
    }
}

/// With the feature on, tag 0x02 decodes into arm B, which reads its
/// two-byte payload, and the frame re-encodes byte for byte.
#[cfg(feature = "gated-arm")]
#[test]
fn where_the_feature_is_on_its_tag_decodes_into_its_arm() {
    let mut cursor = SceCursor::new(&ARM_B_FRAME);
    let decoded = CodecFeatureGatedArm::decode(&mut cursor).expect("arm B's frame decodes");
    assert_eq!(cursor.remaining(), 0, "arm B reads the whole frame");
    match &decoded.body {
        CodecFeatureGatedArmVariant::CodecDefaultMarkerArmB(b) => {
            assert_eq!((b.header, b.payload), (0x02, 0x1234));
        }
        other => panic!("tag 0x02 must decode into arm B where `gated-arm` is on; got {other:?}"),
    }
    assert_eq!(decoded.encode_to_vec(), ARM_B_FRAME.to_vec());
}

/// With the feature off, arm B does not exist, and tag 0x02 is refused: it is
/// a tag the document names, and reading the frame with the catch-all's body
/// (arm A's codec) would take a frame of arm B for one of arm A.
#[cfg(not(feature = "gated-arm"))]
#[test]
fn where_the_feature_is_off_its_tag_is_refused() {
    let mut cursor = SceCursor::new(&ARM_B_FRAME);
    match CodecFeatureGatedArm::decode(&mut cursor) {
        Err(e) => assert_eq!(e, sce_forge_runtime::codec::CodecError::VariantArmNotBuilt),
        Ok(decoded) => panic!(
            "tag 0x02 must be refused where `gated-arm` is off; got {:?}",
            decoded.body
        ),
    }
}

/// Without a catch-all, the feature on: tag 0x01 decodes into arm B.
#[cfg(feature = "gated-arm")]
#[test]
fn without_a_catch_all_the_feature_on_decodes_the_gated_arm() {
    let mut cursor = SceCursor::new(&PEEK_ARM_B_FRAME);
    let decoded = CodecFeatureGatedArmNoCatchAll::decode(&mut cursor)
        .expect("the peek-byte arm B's frame decodes");
    assert_eq!(cursor.remaining(), 0, "arm B reads the whole frame");
    match &decoded.body {
        CodecFeatureGatedArmNoCatchAllVariant::CodecPeekArmB(b) => {
            assert_eq!((b.header, b.payload), (0x01, 0x1234));
        }
        other => panic!("tag 0x01 must decode into arm B; got {other:?}"),
    }
}

/// Without a catch-all, the feature off: tag 0x01 is refused, and the decode
/// reaches no branch the build-time proof of the arms called unreachable.
#[cfg(not(feature = "gated-arm"))]
#[test]
fn without_a_catch_all_the_feature_off_refuses_the_gated_arms_tag() {
    let mut cursor = SceCursor::new(&PEEK_ARM_B_FRAME);
    match CodecFeatureGatedArmNoCatchAll::decode(&mut cursor) {
        Err(e) => assert_eq!(e, sce_forge_runtime::codec::CodecError::VariantArmNotBuilt),
        Ok(decoded) => panic!(
            "tag 0x01 must be refused where `gated-arm` is off; got {:?}",
            decoded.body
        ),
    }
}

/// Without a catch-all, the arm every build holds decodes in every build. The
/// comparison is by value because a build without the feature has arm A alone,
/// where a `match` with a second branch would not compile under the crate's
/// lints.
#[test]
fn without_a_catch_all_the_ungated_arm_decodes_in_every_build() {
    let frame = [0x00, 0x07];
    let mut cursor = SceCursor::new(&frame);
    let decoded = CodecFeatureGatedArmNoCatchAll::decode(&mut cursor).expect("arm A decodes");
    assert_eq!(
        decoded.body,
        CodecFeatureGatedArmNoCatchAllVariant::CodecPeekArmA(
            gated_arm_codecs::codec_peek_arm_a::CodecPeekArmA {
                header: 0x00,
                payload: 0x07,
            }
        )
    );
}

/// The read of a frame as its dispatch (docs/adr/0202): the frame is handed to
/// the visitor's method of the arm its tag names, in each build. A frame of the
/// arm a build leaves out is handed to `unbuilt` with its first byte, nothing
/// of it read: refused with `VariantArmNotBuilt` as the decode refuses it,
/// unless the visitor answers for it.
mod dispatch {
    use super::gated_arm_codecs::codec_default_marker_arm_a::CodecDefaultMarkerArmAView;
    #[cfg(feature = "gated-arm")]
    use super::gated_arm_codecs::codec_default_marker_arm_b::CodecDefaultMarkerArmBView;
    use super::gated_arm_codecs::codec_feature_gated_arm::{
        CodecFeatureGatedArmUnknownTag, CodecFeatureGatedArmView, CodecFeatureGatedArmVisitor,
    };
    use super::ARM_B_FRAME;
    use sce_forge_runtime::codec::{CodecError, SceCursor};

    /// What a visitor was handed: the arm, and what its view read.
    #[derive(Debug, PartialEq)]
    enum Handed {
        A {
            header: u8,
            payload: u8,
        },
        #[cfg(feature = "gated-arm")]
        B {
            header: u8,
            payload: u16,
        },
        Other {
            tag: u8,
            payload: u8,
        },
        Unbuilt {
            head: u8,
        },
    }

    /// A visitor that names the arm it is handed, and leaves a frame of an arm
    /// the build leaves out to `unbuilt` as the codec gives it.
    struct Named;

    impl<'f, H> CodecFeatureGatedArmVisitor<'f, H> for Named {
        type Out = Handed;

        fn visit_codec_default_marker_arm_a(
            &mut self,
            view: CodecDefaultMarkerArmAView,
            _hook: &mut H,
        ) -> Handed {
            Handed::A {
                header: view.header,
                payload: view.payload,
            }
        }

        #[cfg(feature = "gated-arm")]
        fn visit_codec_default_marker_arm_b(
            &mut self,
            view: CodecDefaultMarkerArmBView,
            _hook: &mut H,
        ) -> Handed {
            Handed::B {
                header: view.header,
                payload: view.payload,
            }
        }

        fn other(
            &mut self,
            tag: CodecFeatureGatedArmUnknownTag,
            view: CodecDefaultMarkerArmAView,
            _hook: &mut H,
        ) -> Handed {
            Handed::Other {
                tag: tag.get(),
                payload: view.payload,
            }
        }
    }

    /// A visitor that answers for a frame of an arm the build leaves out with
    /// the byte it starts with, as a consumer that skips such a frame does,
    /// and is otherwise [`Named`].
    struct Skipping(Named);

    impl<'f, H> CodecFeatureGatedArmVisitor<'f, H> for Skipping {
        type Out = Handed;

        fn visit_codec_default_marker_arm_a(
            &mut self,
            view: CodecDefaultMarkerArmAView,
            hook: &mut H,
        ) -> Handed {
            self.0.visit_codec_default_marker_arm_a(view, hook)
        }

        #[cfg(feature = "gated-arm")]
        fn visit_codec_default_marker_arm_b(
            &mut self,
            view: CodecDefaultMarkerArmBView,
            hook: &mut H,
        ) -> Handed {
            self.0.visit_codec_default_marker_arm_b(view, hook)
        }

        fn other(
            &mut self,
            tag: CodecFeatureGatedArmUnknownTag,
            view: CodecDefaultMarkerArmAView,
            hook: &mut H,
        ) -> Handed {
            self.0.other(tag, view, hook)
        }

        fn unbuilt(&mut self, head: u8) -> Result<Handed, CodecError> {
            Ok(Handed::Unbuilt { head })
        }
    }

    /// The arm every build holds, and the catch-all, are handed over in every
    /// build, each frame read whole.
    #[test]
    fn the_arm_every_build_holds_and_the_catch_all_are_handed_over() {
        let frames = [0x01, 0x05, 0x03, 0x07];
        let mut cursor = SceCursor::new(&frames);
        assert_eq!(
            CodecFeatureGatedArmView::dispatch(&mut cursor, &mut Named),
            Ok(Handed::A {
                header: 0x01,
                payload: 0x05
            })
        );
        assert_eq!(cursor.remaining(), 2);
        assert_eq!(
            CodecFeatureGatedArmView::dispatch(&mut cursor, &mut Named),
            Ok(Handed::Other {
                tag: 0x03,
                payload: 0x07
            })
        );
        assert_eq!(cursor.remaining(), 0);
    }

    /// A frame cut short is refused as the arm's read refuses it, no method is
    /// handed it, and the cursor stays where the frame starts.
    #[test]
    fn a_short_frame_is_refused_and_the_cursor_does_not_move() {
        let mut cursor = SceCursor::new(&[0x01]);
        assert_eq!(
            CodecFeatureGatedArmView::dispatch(&mut cursor, &mut Named),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(cursor.remaining(), 1);
        let mut empty = SceCursor::new(&[]);
        assert_eq!(
            CodecFeatureGatedArmView::dispatch(&mut empty, &mut Named),
            Err(CodecError::NeedMoreBytes)
        );
    }

    /// With the feature on, a frame of arm B is handed to arm B's method, and
    /// `unbuilt` is never asked, whatever the visitor answers there.
    #[cfg(feature = "gated-arm")]
    #[test]
    fn where_the_feature_is_on_its_frame_is_handed_to_its_arm() {
        let expected = Ok(Handed::B {
            header: 0x02,
            payload: 0x1234,
        });
        let mut cursor = SceCursor::new(&ARM_B_FRAME);
        assert_eq!(
            CodecFeatureGatedArmView::dispatch(&mut cursor, &mut Named),
            expected
        );
        assert_eq!(cursor.remaining(), 0);
        let mut cursor = SceCursor::new(&ARM_B_FRAME);
        assert_eq!(
            CodecFeatureGatedArmView::dispatch(&mut cursor, &mut Skipping(Named)),
            expected
        );
    }

    /// With the feature off, a frame of arm B is refused by the `unbuilt` the
    /// codec gives and is the frame's first byte to a visitor that answers for
    /// it; either way nothing of it is read.
    #[cfg(not(feature = "gated-arm"))]
    #[test]
    fn where_the_feature_is_off_its_frame_is_handed_to_unbuilt() {
        let mut cursor = SceCursor::new(&ARM_B_FRAME);
        assert_eq!(
            CodecFeatureGatedArmView::dispatch(&mut cursor, &mut Named),
            Err(CodecError::VariantArmNotBuilt)
        );
        assert_eq!(cursor.remaining(), ARM_B_FRAME.len());
        assert_eq!(
            CodecFeatureGatedArmView::dispatch(&mut cursor, &mut Skipping(Named)),
            Ok(Handed::Unbuilt { head: 0x02 })
        );
        assert_eq!(cursor.remaining(), ARM_B_FRAME.len());
    }
}
