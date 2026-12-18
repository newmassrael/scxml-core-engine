// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The generated views, run against the eager codecs they sit beside (ADR 0049).
//!
//! `tests/forge/expected/views/` holds the codecs the generator writes with
//! `--views`, and the conformance test holds their text to what it generates. That
//! text compiles, but says nothing of what a view DOES with a frame. A view claims
//! to refuse exactly the frames the eager decode refuses, with the same error, to
//! consume the same bytes, and to hold the same list as the eager decode does; the
//! lists are read again by a walk (`crate::view::ListWalk`) that rebuilds, per
//! entry, the values the scan saw. This module is that claim asked of the real
//! output, over a few tens of thousands of frames drawn from a fixed seed: for
//! every codec with a list of each kind (a repeat to a count, to the end of the
//! frame, a repeat with a flag carried to its entries, a chain that ends on a flag,
//! a chain that carries the previous entry's flag), the view and the eager decode
//! must answer alike, and the builder a view fills must equal what the eager decode
//! returned. A variant's view read into a destination it holds is asked one more
//! thing: that it reads each frame as a fresh read does, whatever arm the
//! destination held (docs/adr/0227).
//!
//! The goldens are compiled as modules of this crate, from where they are, so what
//! is run is what is committed. Each is `#[rustfmt::skip]`: a golden is the
//! generator's text to the byte, which the conformance test compares, and a crate
//! that names a file as a module is a crate `cargo fmt` rewrites.

// `into_builder(&self, ..)` fills a builder the caller owns, and is public in the
// codecs a consumer compiles, where clippy leaves a public method's name alone
// (`avoid-breaking-exported-api`). Here the goldens are private modules of a test
// build, which that exemption does not reach; the clippy gate over the goldens
// themselves (`scripts/check_clippy_codec.sh`) holds them to everything else.
#![allow(clippy::wrong_self_convention)]

use crate::codec::SceCursor;

#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_chain_flag_entry.rs"]
mod codec_chain_flag_entry;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_chain_prev_carrier.rs"]
mod codec_chain_prev_carrier;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_chain_prev_entry.rs"]
mod codec_chain_prev_entry;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_chain_prev_gated.rs"]
mod codec_chain_prev_gated;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_repeat_basic.rs"]
mod codec_repeat_basic;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_repeat_elem.rs"]
mod codec_repeat_elem;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_repeat_flag_carrier.rs"]
mod codec_repeat_flag_carrier;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_tlv_chain_basic.rs"]
mod codec_tlv_chain_basic;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_tlv_entry.rs"]
mod codec_tlv_entry;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_until_eof_basic.rs"]
mod codec_until_eof_basic;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_variant_dispatch.rs"]
mod codec_variant_dispatch;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_variant_session_close.rs"]
mod codec_variant_session_close;
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/codec_variant_session_open.rs"]
mod codec_variant_session_open;
// The bodies the codecs of the directory share, a module of its own beside
// them, as every crate that compiles a set declares it (docs/adr/0225, D6).
#[rustfmt::skip]
#[path = "../../../../tests/forge/expected/views/shared_bodies.rs"]
mod shared_bodies;

use codec_chain_prev_carrier::{CodecChainPrevCarrier, CodecChainPrevCarrierView};
use codec_chain_prev_gated::{CodecChainPrevGated, CodecChainPrevGatedView};
use codec_repeat_basic::{CodecRepeatBasic, CodecRepeatBasicView};
use codec_repeat_flag_carrier::{CodecRepeatFlagCarrier, CodecRepeatFlagCarrierView};
use codec_tlv_chain_basic::{CodecTlvChainBasic, CodecTlvChainBasicView};
use codec_until_eof_basic::{CodecUntilEofBasic, CodecUntilEofBasicView};
use codec_variant_dispatch::CodecVariantDispatchView;

/// A small xorshift generator: the frames are a function of the seed alone.
struct Rng(u64);

impl Rng {
    fn draw(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.draw() % n as u64) as usize
    }
}

/// Fill `buf` with a frame of up to forty bytes and return its length. Three
/// distributions, so that the frames a codec accepts are not only the rare ones
/// whose every byte happens to be small: any byte, a byte below eight, and a byte
/// below three (the values flags and short counts are made of).
fn frame(rng: &mut Rng, buf: &mut [u8; 64]) -> usize {
    let len = rng.below(41);
    let mode = rng.below(3);
    for byte in buf[..len].iter_mut() {
        *byte = match mode {
            0 => rng.draw() as u8,
            1 => (rng.draw() % 8) as u8,
            _ => (rng.draw() % 3) as u8,
        };
    }
    len
}

/// Ask the eager decode and the view of `bytes`, and require the same answer: the
/// same error, or the same value, the same bytes consumed and, from the view, a
/// builder equal to the eager value. Returns 1 for a frame both accept.
macro_rules! agree {
    ($eager:ty, $view:ty, $bytes:expr) => {{
        let bytes: &[u8] = $bytes;
        let mut eager_cursor = SceCursor::new(bytes);
        let eager = <$eager>::decode(&mut eager_cursor);
        let mut view_cursor = SceCursor::new(bytes);
        let view = <$view>::decode(&mut view_cursor);
        match (eager, view) {
            (Ok(eager), Ok(view)) => {
                let mut built = <$eager>::new();
                view.into_builder(&mut built)
                    .expect("a view that decoded fills a builder of the same bounds");
                assert_eq!(built, eager, "the view's builder, for the frame {bytes:?}");
                assert_eq!(
                    view_cursor.remaining(),
                    eager_cursor.remaining(),
                    "the bytes left, for the frame {bytes:?}"
                );
                1u32
            }
            (Err(a), Err(b)) => {
                assert_eq!(a, b, "the error, for the frame {bytes:?}");
                0u32
            }
            (eager, view) => panic!(
                "the eager decode and the view disagree on the frame {bytes:?}: eager {} and view {}",
                if eager.is_ok() { "accepts" } else { "refuses" },
                if view.is_ok() { "accepts" } else { "refuses" },
            ),
        }
    }};
}

#[test]
fn a_view_answers_as_the_eager_decode_does_for_every_kind_of_list() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut buf = [0u8; 64];
    // One count of accepted frames for each codec, in the order below.
    let mut accepted = [0u32; 6];
    for _ in 0..40_000 {
        let len = frame(&mut rng, &mut buf);
        let bytes = &buf[..len];
        accepted[0] += agree!(CodecRepeatBasic, CodecRepeatBasicView, bytes);
        accepted[1] += agree!(CodecUntilEofBasic, CodecUntilEofBasicView, bytes);
        accepted[2] += agree!(CodecRepeatFlagCarrier, CodecRepeatFlagCarrierView, bytes);
        accepted[3] += agree!(CodecTlvChainBasic, CodecTlvChainBasicView, bytes);
        accepted[4] += agree!(CodecChainPrevCarrier, CodecChainPrevCarrierView, bytes);
        accepted[5] += agree!(CodecChainPrevGated, CodecChainPrevGatedView, bytes);
    }
    // A comparison that only ever saw refusals would pass for any view at all.
    for (codec, count) in accepted.iter().enumerate() {
        assert!(
            *count >= 25,
            "codec {codec} accepted {count} frames: too few for the comparison to say anything"
        );
    }
}

/// The frames of `codec_variant_dispatch` its test reads: the session open
/// (tag 1, a version of two bytes), the session close (tag 2, a reason byte),
/// and a tag no arm names, which the default arm holds beside the body of a
/// session close.
const DISPATCH_FRAMES: [&[u8]; 3] = [&[0x01, 0x12, 0x34], &[0x02, 0x07], &[0x09, 0x05]];

/// The view `bytes` decodes to, read as a fresh value.
fn dispatch_of(bytes: &[u8]) -> CodecVariantDispatchView {
    CodecVariantDispatchView::decode(&mut SceCursor::new(bytes))
        .unwrap_or_else(|e| panic!("the frame {bytes:?} decodes: {e:?}"))
}

/// Read `bytes` into `place`, which the frame `held` was read into last, and
/// require what a fresh read of it gives: the same view and every byte of the
/// frame consumed.
fn read_into_as_fresh(place: &mut CodecVariantDispatchView, bytes: &[u8], held: &[u8]) {
    let mut cursor = SceCursor::new(bytes);
    CodecVariantDispatchView::decode_into(&mut cursor, place).unwrap_or_else(|e| {
        panic!("the frame {bytes:?} read into a place that held {held:?} decodes: {e:?}")
    });
    assert_eq!(
        *place,
        dispatch_of(bytes),
        "the frame {bytes:?} read into a place that held {held:?} is not what a fresh read of it is"
    );
    assert_eq!(
        cursor.remaining(),
        0,
        "the frame {bytes:?} read into a place that held {held:?} is not read whole"
    );
}

/// A view read into a place reads as a fresh read does, whatever arm the place
/// held: a frame of another arm, of the same arm and of the default arm, each
/// read into a place that holds each of them. Every field of the arm the frame
/// names is written where the place stands, the tag of the default arm among
/// them (docs/adr/0227, amendments of 2026-12-13 and 2026-12-18). A frame the
/// view refuses is refused into a place as a fresh read refuses it, the cursor
/// left where it was; the place it leaves is not to be read, and the next
/// frame read into it reads as a fresh read does.
#[test]
fn a_view_read_into_a_place_that_holds_another_arm_reads_as_a_fresh_read() {
    for held in DISPATCH_FRAMES {
        for read in DISPATCH_FRAMES {
            let mut place = dispatch_of(held);
            read_into_as_fresh(&mut place, read, held);
        }
    }
    // The session open's version cut short.
    let refused: &[u8] = &[0x01, 0x12];
    for held in DISPATCH_FRAMES {
        let fresh = CodecVariantDispatchView::decode(&mut SceCursor::new(refused)).map(|_| ());
        assert!(fresh.is_err(), "the cut frame {refused:?} decodes");
        let mut place = dispatch_of(held);
        let mut cursor = SceCursor::new(refused);
        let into = CodecVariantDispatchView::decode_into(&mut cursor, &mut place);
        assert_eq!(
            into, fresh,
            "the cut frame read into a place that held {held:?} is refused otherwise"
        );
        assert_eq!(
            cursor.remaining(),
            refused.len(),
            "the cut frame read into a place that held {held:?} moves the cursor"
        );
        for read in DISPATCH_FRAMES {
            read_into_as_fresh(&mut place, read, refused);
        }
    }
}
