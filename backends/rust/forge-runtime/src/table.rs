// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A codec read and written by one interpreter over the table of its value's
//! layout (docs/adr/0180).
//!
//! A [`CodecTable`] states where each field is in the value and how it is on
//! the wire, one row per field, and one decoder and one encoder, generic over
//! nothing, read and write every table, reaching each field by its offset
//! through a place whose layout the runtime states ([`Maybe`],
//! [`FrameBytes`], [`FrameText`], [`FrameSlice`], the containers of
//! `sce-portable-bytes`). A type is read and written through the safe entry
//! points ([`read`], [`read_hooked`], [`read_in_place`], [`write()`],
//! [`measure`]) over its [`TableType`], and a read over its [`TableLayout`]
//! too, which generated code alone implements.
//!
//! [`Bits`], [`Gate`] and [`Source`] are the vocabulary of a row: a
//! [`Source::Row`] names the slot of the walker's frame a row keeps its number
//! at ([`CodecRow::keep`]). A chain's rule is data, a [`ChainTable`]: how the
//! chain ends, its depth and the bits of an entry's carrier ([`Span`]) that say
//! another entry follows, which a chain's row and a view's scan of the chain
//! ([`crate::chain::ChainScanTable`]) read.
//!
//! Every read goes through the frame's reader (docs/adr/0128): it is total, the
//! first refusal recorded is the frame's verdict, and no read returns early.

mod entry;
mod layout;
mod rows;
mod walker;
#[cfg(test)]
mod walker_tests;

pub(crate) use self::entry::ErasedSink;
pub use self::entry::{
    measure, measure_setting, read, read_handed, read_hooked, read_in_place, read_in_place_handed,
    write, write_setting, write_total, write_total_setting, ChainHookOf, NoHook, ShownEntry,
    TableHook,
};
pub(crate) use self::layout::RunForm;
pub use self::layout::{
    place_is, FrameBytes, FrameRun, FrameSlice, FrameText, FrameTextRun, LendsFor, Maybe, OnBytes,
    RunWalk, StatedContainer, StatedProfile, StatedScalar, StatedString, StatesBytes, StatesList,
    StatesStr, TableLayout, TableType,
};
pub(crate) use self::rows::{headed_layout, headed_rest_at, span_layout};
pub use self::rows::{
    ArmBody, ArmRow, Bound, BuiltArm, CodecRow, CodecTable, Count, Derivation, DerivedFrom, Form,
    Held, Order, Otherwise, Presence, Scalar, StringHeld, TableForm, TableKey, VariantRows,
    KEPT_NUMBERS, SHOWN_ENTRY_ALIGN, SHOWN_ENTRY_BYTES, SPAN_ARGS_AT, SPAN_COUNT_AT,
};
pub use self::walker::SetFlag;

use crate::chain::ChainEnd;

/// The most inputs a row hands the body it reads ([`Form::Nested`] and
/// [`Form::List`] of a [`CodecTable`]).
pub const ROW_INPUTS: usize = 4;

/// Where the number a [`Bits`] reads is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The number kept at this slot of the walker's frame
    /// ([`CodecRow::keep`]) by a row before the one that reads it, which
    /// [`CodecTable::new`] checks.
    Row(u8),
    /// The input at this index the codec is handed (a `<sce:flag-input>`), zero
    /// where the codec is handed fewer.
    Input(u8),
}

/// A bit range of a number: `(number >> shift) & mask`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bits {
    /// Where the number is.
    pub from: Source,
    /// The lowest bit of the range.
    pub shift: u8,
    /// The range's bits once shifted down.
    pub mask: u64,
}

impl Bits {
    /// The whole number at `from`: a length, a count.
    pub const fn whole(from: Source) -> Self {
        Self {
            from,
            shift: 0,
            mask: u64::MAX,
        }
    }

    /// The `width` bits of the number at `from` from its bit `shift`: a flag
    /// of a carrier, a tag.
    pub const fn range(from: Source, shift: u8, width: u8) -> Self {
        let mask = if width >= 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        };
        Self { from, shift, mask }
    }
}

/// Whether a row is read (`sce:present-if` on a flag).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Always read.
    Always,
    /// Read where the range is not zero.
    Set(Bits),
    /// Read where the range is zero.
    Clear(Bits),
    /// Read where any of the clauses is open: `sce:present-if` of `a || b`,
    /// each clause a [`Gate::Set`] or a [`Gate::Clear`].
    Any(&'static [Gate]),
}

/// A bit range of an entry's identifier carrier: `(carrier >> shift) & mask`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// The lowest bit of the range.
    pub shift: u8,
    /// The range's bits once shifted down.
    pub mask: u64,
}

impl Span {
    /// The `width` bits of a carrier from its bit `shift`.
    pub const fn range(shift: u8, width: u8) -> Self {
        let mask = if width >= 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        };
        Self { shift, mask }
    }

    /// The range's value in `carrier`.
    pub(crate) fn of(self, carrier: u64) -> u64 {
        carrier.checked_shr(u32::from(self.shift)).unwrap_or(0) & self.mask
    }

    /// The range's bits where they lie in a carrier: a carrier's range is not
    /// zero exactly where the carrier and these share a bit, so a flag is
    /// tested by a mask and no shift, which on a 32-bit core is a sequence of
    /// its own for a 64-bit carrier. A range past the carrier's 64 bits is
    /// none of them, as [`Self::of`] reads it as zero.
    pub(crate) const fn in_place(self) -> u64 {
        if self.shift >= 64 {
            0
        } else {
            self.mask << self.shift
        }
    }
}

/// What a chain carries from one entry to the next (`<sce:entry-flag-bind>`): the
/// input `arg` of the next entry is the range `span` of this entry's carrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carry {
    /// The index of the input the next entry is handed.
    pub arg: u8,
    /// The range of this entry's carrier it is.
    pub span: Span,
}

/// The rule of a chain as data (docs/adr/0180, D4): what
/// [`crate::chain::ChainRule`] says of a chain by a type, read by a chain's row
/// of a [`CodecTable`] and by a view's scan of the chain
/// ([`crate::chain::ChainScanTable`]). Made by [`ChainTable::new`] only, which
/// checks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainTable {
    /// How the chain ends.
    pub(crate) end: ChainEnd,
    /// The most entries the chain holds, `None` where the protocol states no
    /// depth (docs/adr/0077 §7).
    pub(crate) depth: Option<u32>,
    /// The bits of an entry's carrier, where they lie in it, that say another
    /// entry follows, read where the chain ends on a flag ([`ChainEnd::Flag`]).
    follows: u64,
    /// What the chain carries from each entry to the next.
    carry: &'static [Carry],
    /// How many inputs an entry is handed.
    pub(crate) args: u8,
}

impl ChainTable {
    /// The rule of a chain whose entries are handed `args` inputs, checked:
    /// each carry writes an input an entry is handed, and a range that fits the
    /// input's byte. Made in the `static` that holds it, so a rule that breaks
    /// one of these does not compile.
    pub const fn new(
        end: ChainEnd,
        depth: Option<u32>,
        follows: Span,
        carry: &'static [Carry],
        args: u8,
    ) -> Self {
        let mut c = 0;
        while c < carry.len() {
            assert!(
                carry[c].arg < args,
                "a chain carries into an input its entries are handed"
            );
            assert!(
                carry[c].span.mask <= u8::MAX as u64,
                "a chain carries a range an input's byte holds"
            );
            c += 1;
        }
        Self {
            end,
            depth,
            follows: follows.in_place(),
            carry,
            args,
        }
    }

    /// Whether the chain carries nothing from one entry to the next.
    pub(crate) const fn carries_nothing(&self) -> bool {
        self.carry.is_empty()
    }

    /// Whether the entry whose identifier carrier is `carrier` declares an
    /// entry after it: the chain's range that says so is not zero in it. Read
    /// where the chain ends on a flag; a chain that ends with its frame asks it
    /// of no entry.
    pub(crate) fn follows_after(&self, carrier: u64) -> bool {
        carrier & self.follows != 0
    }

    /// The bits of an entry's carrier, where they lie in it, that a chain
    /// ending on a flag sets on each entry it writes but the last, and clears
    /// on the last; none for a chain that ends with its frame.
    pub(crate) const fn continues(&self) -> u64 {
        if self.end.with_frame() {
            0
        } else {
            self.follows
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "a chain carries into an input its entries are handed")]
    fn a_chain_that_carries_into_no_input_is_refused() {
        const PAST: &[Carry] = &[Carry {
            arg: 1,
            span: Span::range(1, 1),
        }];
        let _ = ChainTable::new(ChainEnd::Frame, None, Span::range(7, 1), PAST, 1);
    }

    #[test]
    #[should_panic(expected = "a chain carries a range an input's byte holds")]
    fn a_chain_that_carries_a_range_wider_than_a_byte_is_refused() {
        const WIDE: &[Carry] = &[Carry {
            arg: 0,
            span: Span::range(0, 9),
        }];
        let _ = ChainTable::new(ChainEnd::Frame, None, Span::range(7, 1), WIDE, 1);
    }

    #[test]
    fn a_range_tested_where_it_lies_is_set_exactly_where_its_value_is_not_zero() {
        // A flag's bit, an identity's bits, a range at the top of the carrier,
        // the whole carrier, and ranges past its 64 bits, which hold nothing.
        let ranges = [
            Span::range(7, 1),
            Span::range(0, 1),
            Span::range(2, 2),
            Span::range(4, 4),
            Span::range(60, 8),
            Span::range(63, 1),
            Span::range(0, 64),
            Span::range(0, 0),
            Span::range(64, 1),
            Span::range(200, 3),
        ];
        let mut state = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..256 {
            let carrier = next(&mut state);
            for span in ranges {
                assert_eq!(
                    carrier & span.in_place() != 0,
                    span.of(carrier) != 0,
                    "{span:?} of {carrier:#x}"
                );
            }
        }
        assert_eq!(Span::range(7, 1).in_place(), 0x80);
        assert_eq!(Span::range(2, 2).in_place(), 0x0C);
        assert_eq!(Span::range(64, 1).in_place(), 0);
    }

    /// The next number of a sequence that covers every `u64` (xorshift), so a
    /// test reads many values and the same ones every run.
    fn next(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }
}
