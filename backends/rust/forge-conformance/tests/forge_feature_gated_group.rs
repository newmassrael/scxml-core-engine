// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The round trip reaches `encode_to_vec`, which is gated on `alloc`, as the
// other generated-codec tests of this crate are.
#![cfg(feature = "alloc")]

//! A gated arm compiled under a build feature (docs/adr/0201), compiled and
//! run in both builds.
//!
//! `fixtures/codec_feature_gated_zbuf.scxml` is a ZBuf body: handed
//! `after_shm` clear, its value is a length and that many bytes; handed it
//! set, an encoding and a list of slices, every field of which names the
//! feature `gated-arm`. This crate declares `gated-arm` and turns it on by
//! default.
//!
//! The default build holds both arms. `cargo test -p sce-forge-conformance
//! --no-default-features --features alloc --test forge_feature_gated_group`
//! builds the codec without the sliced arm: the module of the slice codec is
//! not compiled either, so that build also shows the generated codec names the
//! slices nowhere outside the items its feature gates. There, a frame handed
//! `after_shm` set is refused with `CodecError::VariantArmNotBuilt` rather
//! than read as the inline arm.

mod gated_group_codecs {
    // The slice codec is held only by the arm the feature compiles: a build
    // without the feature that still named it anywhere would not compile.
    #[cfg(feature = "gated-arm")]
    pub mod codec_zenoh_value_slice {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_value_slice.rs"));
    }
    pub mod codec_feature_gated_zbuf {
        include!(concat!(env!("OUT_DIR"), "/codec_feature_gated_zbuf.rs"));
    }
}

use gated_group_codecs::codec_feature_gated_zbuf::{
    CodecFeatureGatedZbufAfterShm as AfterShm, CodecFeatureGatedZbufView, CodecFeatureGatedZbufWire,
};
use sce_forge_runtime::codec::SceCursor;

/// The inline arm: `value_len` 3, then the three bytes of the value.
const INLINE_FRAME: [u8; 4] = [0x03, 1, 2, 3];

/// The sliced arm: `value_len` 1026 (a logical length the wire does not
/// hold), encoding 0 and no slices.
const SLICED_FRAME: [u8; 4] = [0x82, 0x08, 0x00, 0x00];

/// The arm every build holds decodes in every build, says `after_shm` clear,
/// and re-encodes byte for byte. The arm is matched with a guard, so the test
/// reads alike in a build whose group has the one arm.
#[test]
fn the_inline_arm_decodes_in_every_build() {
    let mut cursor = SceCursor::new(&INLINE_FRAME);
    let view = CodecFeatureGatedZbufView::decode(&mut cursor, 0).expect("the inline arm decodes");
    assert_eq!(
        cursor.remaining(),
        0,
        "the inline arm reads the whole frame"
    );
    assert!(
        matches!(view.after_shm, AfterShm::NotAfterShm { .. } if !CodecFeatureGatedZbufWire::input_after_shm(&view)),
        "a frame handed after_shm clear is the inline arm: {:?}",
        view.after_shm
    );
    assert_eq!(view.encode_to_vec(), INLINE_FRAME.to_vec());
}

/// With the feature on, a frame handed `after_shm` set decodes into the
/// sliced arm, says the flag set, and re-encodes byte for byte.
#[cfg(feature = "gated-arm")]
#[test]
fn where_the_feature_is_on_the_sliced_arm_decodes() {
    let mut cursor = SceCursor::new(&SLICED_FRAME);
    let view = CodecFeatureGatedZbufView::decode(&mut cursor, 1).expect("the sliced arm decodes");
    assert_eq!(
        cursor.remaining(),
        0,
        "the sliced arm reads the whole frame"
    );
    assert!(
        matches!(
            view.after_shm,
            AfterShm::AfterShm {
                value_len: 1026,
                encoding: 0,
                ..
            }
        ),
        "a frame handed after_shm set is the sliced arm: {:?}",
        view.after_shm
    );
    assert!(CodecFeatureGatedZbufWire::input_after_shm(&view));
    assert_eq!(view.encode_to_vec(), SLICED_FRAME.to_vec());
}

/// With the feature off, the sliced arm does not exist, and a frame handed
/// `after_shm` set is refused: reading it as the inline arm would take an
/// encoding and slices for the bytes of a value.
#[cfg(not(feature = "gated-arm"))]
#[test]
fn where_the_feature_is_off_a_frame_of_the_sliced_arm_is_refused() {
    let mut cursor = SceCursor::new(&SLICED_FRAME);
    match CodecFeatureGatedZbufView::decode(&mut cursor, 1) {
        Err(e) => assert_eq!(e, sce_forge_runtime::codec::CodecError::VariantArmNotBuilt),
        Ok(view) => panic!(
            "a frame handed after_shm set must be refused where `gated-arm` is off; got {:?}",
            view.after_shm
        ),
    }
}

/// With the feature off, the value never says `after_shm` set: the one arm it
/// may hold is the one the flag holds clear.
#[cfg(not(feature = "gated-arm"))]
#[test]
fn where_the_feature_is_off_the_value_says_the_flag_clear() {
    let mut cursor = SceCursor::new(&INLINE_FRAME);
    let view = CodecFeatureGatedZbufView::decode(&mut cursor, 0).expect("the inline arm decodes");
    assert!(!CodecFeatureGatedZbufWire::input_after_shm(&view));
}
