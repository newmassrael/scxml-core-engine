// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A miniature of the seam `link_tx` (stdlib/link/link_tx.scxml), a body
//! written against the interface docs/adr/0170 D2 generates, and the
//! harnesses D4 generates for it, written here by hand. It confirms on the
//! pinned Kani each feature D4 and D5 rely on; ../README.md gives the commands
//! and what each must print.

/// The longest frame: a constant, so the copy's loop has a constant bound.
pub const MAX_FRAME: usize = 4;

/// The result of `tx` and of the world's `transmit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum TxResult {
    Sent,
    Dropped,
}

/// A frame buffer the world lends: a handle, a value with no operation of its
/// own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct FrameBuffer(pub u8);

/// The world below the seam.
pub trait LinkWorld {
    /// Send `bytes`, or drop them.
    fn transmit(&mut self, bytes: &[u8; MAX_FRAME]) -> TxResult;

    /// Lend a frame buffer, or none.
    fn borrow(&mut self) -> Option<FrameBuffer>;
}

/// The state of the body.
pub struct Link {
    pub open: bool,
}

/// Copy every byte of `$from` into `$to`: a loop a reader of the source does
/// not see, and the expanded program shows (D5).
macro_rules! copy_each {
    ($to:ident, $from:ident) => {
        for i in 0..MAX_FRAME {
            $to[i] = $from[i];
        }
    };
}

impl Link {
    /// The operation `tx`: stage the frame and hand it to the world.
    pub fn tx<W: LinkWorld>(&mut self, world: &mut W, frame: &[u8; MAX_FRAME]) -> TxResult {
        let mut staged = [0u8; MAX_FRAME];
        copy_each!(staged, frame);
        world.transmit(&staged)
    }

    /// The buffer the world lends, passed on: `?` is a branch on the result
    /// of a world call (D5).
    pub fn lend<W: LinkWorld>(&mut self, world: &mut W) -> Option<FrameBuffer> {
        let buffer = world.borrow()?;
        Some(buffer)
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// The world D4 generates: each call returns any result its postcondition
    /// admits, and keeps the world state.
    struct HavocWorld {
        sent: [u8; MAX_FRAME],
    }

    impl LinkWorld for HavocWorld {
        fn transmit(&mut self, bytes: &[u8; MAX_FRAME]) -> TxResult {
            let result: TxResult = kani::any();
            if result == TxResult::Sent {
                self.sent = *bytes;
            }
            result
        }

        fn borrow(&mut self) -> Option<FrameBuffer> {
            kani::any()
        }
    }

    /// Obligation 2 of D3 for `tx`, as D4 writes it: any state its
    /// precondition admits, any frame, the postcondition asserted, each
    /// outcome covered, and every loop unwound to the copy's bound plus one.
    #[kani::proof]
    #[kani::unwind(5)]
    fn tx_holds_its_postcondition() {
        let mut link = Link { open: kani::any() };
        kani::assume(link.open);
        let mut world = HavocWorld { sent: kani::any() };
        let frame: [u8; MAX_FRAME] = kani::any();
        let before = world.sent;
        let result = link.tx(&mut world, &frame);
        kani::cover!(result == TxResult::Sent);
        kani::cover!(result == TxResult::Dropped);
        for i in 0..MAX_FRAME {
            if result == TxResult::Sent {
                assert!(world.sent[i] == frame[i], "a frame sent is the frame");
            } else {
                assert!(world.sent[i] == before[i], "a frame dropped sends nothing");
            }
        }
    }

    /// The same call unwound to the copy's bound alone: the unwinding
    /// assertion of the copy's loop fails.
    #[kani::proof]
    #[kani::unwind(4)]
    fn an_unwinding_one_short_fails() {
        let mut link = Link { open: true };
        let mut world = HavocWorld {
            sent: [0; MAX_FRAME],
        };
        let frame: [u8; MAX_FRAME] = kani::any();
        let _ = link.tx(&mut world, &frame);
    }

    /// A handle is any value of its type: `kani::Arbitrary`, derived under
    /// `cfg(kani)`, reaches both ends of it.
    #[kani::proof]
    fn a_handle_is_any_value() {
        let handle: FrameBuffer = kani::any();
        kani::cover!(handle == FrameBuffer(0));
        kani::cover!(handle == FrameBuffer(u8::MAX));
    }

    /// `?` branches on the world's answer, and each arm is reached.
    #[kani::proof]
    fn lend_reaches_both_answers_of_the_world() {
        let mut link = Link { open: true };
        let mut world = HavocWorld {
            sent: [0; MAX_FRAME],
        };
        let lent = link.lend(&mut world);
        kani::cover!(lent.is_some());
        kani::cover!(lent.is_none());
    }

    /// A cover no execution reaches is reported unsatisfiable while the
    /// harness is reported successful: what decides that an outcome was never
    /// covered (D4) is each cover's status, not the verdict.
    #[kani::proof]
    fn a_cover_nothing_reaches() {
        let result: TxResult = kani::any();
        kani::assume(result == TxResult::Sent);
        kani::cover!(result == TxResult::Dropped);
    }
}
