// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The integer arithmetic contract's runtime half — SCE_FORGE.md §3.4.1.
//!
//! An algorithm that declares `<sce:return may-fail="true">` returns
//! `Result<T, AlgorithmError>`, and the generator lowers each of its integer
//! `+ - * / %` and unary `-`, and each store of an integer into a narrower
//! integer type, to one of the helpers here, followed by `?`. A
//! helper computes the operation at the declared width or reports why it
//! has no value there: an overflow (a signed `MIN / -1` or `MIN % -1`
//! included, which is one), or a division by zero, which is refused before
//! it is attempted. A shift by a count it cannot prove at least 0 is lowered
//! to `shl`, `shr` or `ushr`, which fail `out-of-range` for a count below 0,
//! where a shift has no exact result, and answer the exact result reduced to
//! the width for every other count, one at or past the width included.
//!
//! An algorithm that calls the decode or the encode of a codec it imports
//! (docs/adr/0205) reads a whole byte string through [`decode_whole`] and
//! writes a frame into its byte buffer through [`BufferSink`], into the room
//! the buffer's destination has left (docs/adr/0210, D8); a failure of either
//! is the algorithm's own, [`AlgorithmError::Codec`].
//!
//! `no_std` and allocation-free, like the rest of the crate's default
//! surface: an algorithm is a pure function an ECU may call.

use crate::codec::{CodecError, SceCursor, SceSink};
use sce_portable_bytes::{CapacityExceeded, Destination, ListStorage};

pub mod decimal;

/// Why a `may-fail` algorithm has no value to return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlgorithmError {
    /// An integer result outside its declared width.
    Overflow,
    /// An integer `/` or `%` by zero.
    DivideByZero,
    /// A buffer append past the buffer's declared capacity.
    CapacityExceeded,
    /// A `<sce:require>` precondition that does not hold: an input outside
    /// the algorithm's domain.
    Precondition,
    /// An index below 0 or not below its collection's length.
    OutOfRange,
    /// A call of the decode or the encode of a codec the algorithm imports
    /// failed (docs/adr/0205, D3), with the codec's own failure: a frame that
    /// ends early, octets a decode left unread, a value an encode refuses.
    Codec(CodecError),
    /// A text made a regular expression (`regexp(t)`, docs/adr/0149, D3) that
    /// is no I-Regexp: RFC 9485's grammar stops in it.
    InvalidRegexp,
    /// A text made a regular expression that is an I-Regexp whose Thompson
    /// automaton has more states than the build's `regexp_nfa_states`
    /// (docs/adr/0149, D3).
    RegexpTooLarge,
}

impl AlgorithmError {
    /// The failure's name in the contract — the spelling every backend's
    /// failure shares, and what a conformance case's `"fails"` names.
    pub fn contract_name(self) -> &'static str {
        match self {
            AlgorithmError::Overflow => "overflow",
            AlgorithmError::DivideByZero => "divide-by-zero",
            AlgorithmError::CapacityExceeded => "capacity-exceeded",
            AlgorithmError::Precondition => "precondition",
            AlgorithmError::OutOfRange => "out-of-range",
            AlgorithmError::Codec(_) => "codec",
            AlgorithmError::InvalidRegexp => "invalid-regexp",
            AlgorithmError::RegexpTooLarge => "regexp-too-large",
        }
    }
}

/// A buffer append inside a `may-fail` algorithm threads the same `?` as
/// its arithmetic.
impl From<CapacityExceeded> for AlgorithmError {
    fn from(_: CapacityExceeded) -> Self {
        AlgorithmError::CapacityExceeded
    }
}

/// A call of a codec inside a `may-fail` algorithm threads the same `?` as its
/// arithmetic, and the algorithm's failure keeps the codec's own
/// (docs/adr/0205, D3).
impl From<CodecError> for AlgorithmError {
    fn from(failure: CodecError) -> Self {
        AlgorithmError::Codec(failure)
    }
}

/// The value `decode` reads from the whole of `bytes` (docs/adr/0205, D2):
/// what a generated codec's `decode` answers for a cursor over `bytes`, or the
/// algorithm's failure `codec` with the decode's own failure, and with
/// [`CodecError::UnreadBytes`] where the decode read a frame and left octets
/// of `bytes` after it. A generated `decode` reads one frame off the front of
/// a cursor and leaves the rest to its caller; a byte string an algorithm
/// holds is one frame, so here the rest is a failure of the codec
/// (docs/adr/0102, section 2.3).
pub fn decode_whole<'a, T>(
    bytes: &'a [u8],
    decode: impl FnOnce(&mut SceCursor<'a>) -> Result<T, CodecError>,
) -> Result<T, AlgorithmError> {
    let mut cursor = SceCursor::new(bytes);
    let value = decode(&mut cursor)?;
    if cursor.remaining() != 0 {
        return Err(AlgorithmError::Codec(CodecError::UnreadBytes));
    }
    Ok(value)
}

/// The byte buffer of an algorithm as the sink a codec's encode writes into
/// (docs/adr/0205, D4): each write is appended to the buffer, and a write past
/// the buffer's bound is refused as every append past it is, with
/// [`CapacityExceeded`]. The sink's bound is the buffer's and it has none of
/// its own.
///
/// A byte buffer is the byte string its algorithm returns, and the body
/// writes that into a [`Destination`], a part of a collection its caller
/// holds (docs/adr/0210, D8). The frame is one value written after what the
/// buffer holds, so the sink is the room that destination has left
/// ([`Destination::tail`]): what the buffer held, and what the collection
/// held before it, is neither read nor written through the sink.
///
/// [`SceSink::position`] counts from where the sink wrapped the buffer, so a
/// frame appended after other bytes is written as it is written at the start.
/// A refused write leaves in the buffer what the encode wrote before it: the
/// algorithm fails there, and the buffer of a failed algorithm is not its
/// answer.
pub struct BufferSink<'b, const N: usize, S: ListStorage> {
    /// The room the buffer had left where the sink wrapped it: its value is
    /// the frame, so far.
    room: Destination<'b, u8, N, S>,
    refused: bool,
}

impl<'b, const N: usize, S: ListStorage> BufferSink<'b, N, S> {
    /// The sink that appends to `buffer`, after what it holds, up to what it
    /// may hold.
    pub fn new(buffer: &'b mut Destination<'_, u8, N, S>) -> Self {
        Self {
            room: buffer.tail(usize::MAX),
            refused: false,
        }
    }

    /// `appended`, remembered when it is the buffer's refusal: what tells a
    /// write the buffer had no room for from a value the codec itself
    /// refuses, once a `may-fail` encode has folded both into its
    /// [`CodecError`] ([`append_encoded`]).
    fn held(&mut self, appended: Result<(), CapacityExceeded>) -> Result<(), CapacityExceeded> {
        self.refused |= appended.is_err();
        appended
    }
}

impl<const N: usize, S: ListStorage> SceSink for BufferSink<'_, N, S> {
    type Error = CapacityExceeded;

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        let appended = self.room.extend_from_slice(bytes);
        self.held(appended)
    }

    fn position(&self) -> usize {
        self.room.as_slice().len()
    }

    fn write_u8(&mut self, b: u8) -> Result<(), Self::Error> {
        let appended = self.room.push(b);
        self.held(appended)
    }
}

/// The frame `encode` writes, appended to `buffer`, for the encode of a codec
/// that declares `sce:encode-may-fail` (docs/adr/0205, D3 and D4). Such an
/// encode answers one [`CodecError`] for a value it refuses and for a write
/// its sink refused, and the two are two failures of the algorithm: a write
/// past the buffer's bound is `capacity-exceeded`, as every append past it is,
/// and anything else is `codec` with the codec's own failure. The encode of a
/// codec whose every value has a frame answers its sink's refusal alone, and
/// is written through a [`BufferSink`] with `?`.
pub fn append_encoded<const N: usize, S: ListStorage>(
    buffer: &mut Destination<'_, u8, N, S>,
    encode: impl FnOnce(&mut BufferSink<'_, N, S>) -> Result<(), CodecError>,
) -> Result<(), AlgorithmError> {
    let mut sink = BufferSink::new(buffer);
    match encode(&mut sink) {
        Ok(()) => Ok(()),
        Err(_) if sink.refused => Err(AlgorithmError::CapacityExceeded),
        Err(failure) => Err(AlgorithmError::Codec(failure)),
    }
}

// Each operation of the contract is defined once, as a `const fn` at each width
// the SCE integer types have (docs/adr/0231, D2): the run-time call of a
// generated function and the evaluation of one in a constant run the same body,
// so the two answer alike by construction. A `const fn` calls no trait method on
// the MSRV, so each width is a module of its own functions, written once by the
// macros below, and no generic over a trait stands between a body and its
// operation.

/// A shift's count `n`, read at the 128 bits every count fits, as the number of
/// places it shifts, or an out-of-range failure when it is below 0, where a
/// shift has no exact result. A count past `u32` is past every width, and shifts
/// as `u32::MAX` does.
const fn places(n: i128) -> Result<u32, AlgorithmError> {
    if n < 0 {
        Err(AlgorithmError::OutOfRange)
    } else if n > u32::MAX as i128 {
        Ok(u32::MAX)
    } else {
        Ok(n as u32)
    }
}

/// The index `i`, read at the 128 bits every index fits, as a `usize`, or
/// `usize::MAX` for one below 0 or past what a `usize` holds. No slice holds an
/// element at `usize::MAX`: an element's index is below its slice's length, and
/// no length is past `usize::MAX`. So an index no `usize` holds is read as one past
/// the end, and the read answers what it answers there.
const fn position(i: i128) -> usize {
    if i >= 0 && i <= usize::MAX as i128 {
        i as usize
    } else {
        usize::MAX
    }
}

/// The element of `xs` at `i`, or none where `i` is not below the length: the
/// one read of an element of the contract, checked and proven alike. A split
/// and a slice pattern, so the read holds no index and no panic of its own.
#[inline(always)]
const fn element<T>(xs: &[T], i: usize) -> Option<&T> {
    match xs.split_at_checked(i) {
        Some((_, [element, ..])) => Some(element),
        _ => None,
    }
}

/// The checked operations of one width, `$t`: each computes the operation at
/// the width or answers why it has no value there. A signed width names the
/// unsigned type of its bits and its last bit, which its shifts read.
macro_rules! checked_width {
    ($t:ident) => {
        checked_width!(@ops $t);
        /// The logical shift `>>>` of an unsigned value is its `>>`.
        pub const fn ushr(a: $t, n: i128) -> Result<$t, AlgorithmError> {
            shr(a, n)
        }
        /// `a >> n`, the floor of `a / 2^n`: 0 for a count at or past the
        /// width, and an out-of-range failure for one below 0.
        pub const fn shr(a: $t, n: i128) -> Result<$t, AlgorithmError> {
            match crate::algorithm::places(n) {
                Ok(n) => Ok(match a.checked_shr(n) {
                    Some(shifted) => shifted,
                    None => 0,
                }),
                Err(failure) => Err(failure),
            }
        }
    };
    ($t:ident, signed $unsigned:ident, $last:literal) => {
        checked_width!(@ops $t);
        /// `a >> n`, the floor of `a / 2^n`: 0 or -1 for a count at or past
        /// the width, which `wrapping_shr` by the last bit leaves, and an
        /// out-of-range failure for one below 0.
        pub const fn shr(a: $t, n: i128) -> Result<$t, AlgorithmError> {
            match crate::algorithm::places(n) {
                Ok(n) => Ok(a.wrapping_shr(if n < $last { n } else { $last })),
                Err(failure) => Err(failure),
            }
        }
        /// `a >>> n`, the logical shift of the width's bits of `a`, made in
        /// the unsigned type of the width: 0 for a count at or past the width,
        /// and an out-of-range failure for one below 0.
        pub const fn ushr(a: $t, n: i128) -> Result<$t, AlgorithmError> {
            match crate::algorithm::places(n) {
                Ok(n) => Ok(match (a as $unsigned).checked_shr(n) {
                    Some(shifted) => shifted as $t,
                    None => 0,
                }),
                Err(failure) => Err(failure),
            }
        }
    };
    (@ops $t:ident) => {
        /// `a + b`, or an overflow where the width does not hold it.
        pub const fn add(a: $t, b: $t) -> Result<$t, AlgorithmError> {
            match a.checked_add(b) {
                Some(sum) => Ok(sum),
                None => Err(AlgorithmError::Overflow),
            }
        }

        /// `a - b`, or an overflow where the width does not hold it.
        pub const fn sub(a: $t, b: $t) -> Result<$t, AlgorithmError> {
            match a.checked_sub(b) {
                Some(difference) => Ok(difference),
                None => Err(AlgorithmError::Overflow),
            }
        }

        /// `a * b`, or an overflow where the width does not hold it.
        pub const fn mul(a: $t, b: $t) -> Result<$t, AlgorithmError> {
            match a.checked_mul(b) {
                Some(product) => Ok(product),
                None => Err(AlgorithmError::Overflow),
            }
        }

        /// `a / b`, truncated toward zero, as every backend divides
        /// (SCE_FORGE.md §3.4.1): a division by zero refused before it is
        /// attempted, and the one quotient past a signed width (`MIN / -1`) an
        /// overflow.
        pub const fn div(a: $t, b: $t) -> Result<$t, AlgorithmError> {
            if b == 0 {
                return Err(AlgorithmError::DivideByZero);
            }
            match a.checked_div(b) {
                Some(quotient) => Ok(quotient),
                None => Err(AlgorithmError::Overflow),
            }
        }

        /// `a % b`, of the dividend's sign, as every backend's remainder has it,
        /// refused as [`div`] is.
        pub const fn rem(a: $t, b: $t) -> Result<$t, AlgorithmError> {
            if b == 0 {
                return Err(AlgorithmError::DivideByZero);
            }
            match a.checked_rem(b) {
                Some(remainder) => Ok(remainder),
                None => Err(AlgorithmError::Overflow),
            }
        }

        /// `-a`, or an overflow where the width does not hold it: every
        /// unsigned value but 0, and a signed width's `MIN`.
        pub const fn neg(a: $t) -> Result<$t, AlgorithmError> {
            match a.checked_neg() {
                Some(negated) => Ok(negated),
                None => Err(AlgorithmError::Overflow),
            }
        }

        /// The value `v`, read at the 128 bits every SCE integer fits, stored
        /// where this width is declared: the same value, or an overflow where
        /// the width cannot hold it, never a wrapped one.
        pub const fn narrow(v: i128) -> Result<$t, AlgorithmError> {
            if v >= $t::MIN as i128 && v <= $t::MAX as i128 {
                Ok(v as $t)
            } else {
                Err(AlgorithmError::Overflow)
            }
        }

        /// `a << n` at the width, the count read at the 128 bits every count
        /// fits: 0 for a count at or past the width, and an out-of-range failure
        /// for one below 0.
        pub const fn shl(a: $t, n: i128) -> Result<$t, AlgorithmError> {
            match crate::algorithm::places(n) {
                Ok(n) => Ok(match a.checked_shl(n) {
                    Some(shifted) => shifted,
                    None => 0,
                }),
                Err(failure) => Err(failure),
            }
        }
    };
}

/// The operations of an algorithm that declares `may-fail` (SCE_FORGE.md
/// §3.4.1), which the interval analysis did not prove: each computes the
/// operation or answers the failure the algorithm hands its caller, and the
/// generator prints each followed by `?`, or, in a body evaluated where it is
/// built, by the `match` `?` stands for (docs/adr/0231, D4). The operations of a
/// width are its module (`checked::u8::add`, `checked::i64::narrow`); an index
/// read is the same at every width of its index, which the call reads at the
/// 128 bits every index fits.
pub mod checked {
    use super::AlgorithmError;

    /// The element of `xs` at `i`, or an out-of-range failure when `i` is below
    /// 0 or not below `xs`'s length: never a read past the end, and never a
    /// panic.
    pub const fn at<T: Copy>(xs: &[T], i: i128) -> Result<T, AlgorithmError> {
        match super::element(xs, super::position(i)) {
            Some(element) => Ok(*element),
            None => Err(AlgorithmError::OutOfRange),
        }
    }

    /// [`at`] for an element that is not `Copy`, handed back by reference: a
    /// record that owns text, a field of which an expression reads through the
    /// reference and never moves out of the list.
    pub const fn at_ref<T>(xs: &[T], i: i128) -> Result<&T, AlgorithmError> {
        match super::element(xs, super::position(i)) {
            Some(element) => Ok(element),
            None => Err(AlgorithmError::OutOfRange),
        }
    }

    /// The checked operations of `u8`.
    pub mod u8 {
        use crate::algorithm::AlgorithmError;
        checked_width!(u8);
    }
    /// The checked operations of `u16`.
    pub mod u16 {
        use crate::algorithm::AlgorithmError;
        checked_width!(u16);
    }
    /// The checked operations of `u32`.
    pub mod u32 {
        use crate::algorithm::AlgorithmError;
        checked_width!(u32);
    }
    /// The checked operations of `u64`.
    pub mod u64 {
        use crate::algorithm::AlgorithmError;
        checked_width!(u64);
    }
    /// The checked operations of `i8`.
    pub mod i8 {
        use crate::algorithm::AlgorithmError;
        checked_width!(i8, signed u8, 7);
    }
    /// The checked operations of `i16`.
    pub mod i16 {
        use crate::algorithm::AlgorithmError;
        checked_width!(i16, signed u16, 15);
    }
    /// The checked operations of `i32`.
    pub mod i32 {
        use crate::algorithm::AlgorithmError;
        checked_width!(i32, signed u32, 31);
    }
    /// The checked operations of `i64`.
    pub mod i64 {
        use crate::algorithm::AlgorithmError;
        checked_width!(i64, signed u64, 63);
    }
}

/// A checked index read whose index's width the code that prints it does not
/// know: a statechart's read of a list element, lowered from the text of its
/// index (SCE Accepted Subset §2.15). The index is read at its own type and
/// handed to [`checked::at`], which answers it; an index no `i128` holds is
/// past every length.
pub fn at<T: Copy, I: TryInto<i128>>(xs: &[T], i: I) -> Result<T, AlgorithmError> {
    checked::at(xs, i.try_into().unwrap_or(i128::MAX))
}

/// [`at`] by reference, through [`checked::at_ref`].
pub fn at_ref<T, I: TryInto<i128>>(xs: &[T], i: I) -> Result<&T, AlgorithmError> {
    checked::at_ref(xs, i.try_into().unwrap_or(i128::MAX))
}

// A generated Rust body compares an unsigned index of at most 32 bits with the
// length of the collection it reads in `usize`, `(i as usize) < xs.len()`, so
// that the comparison that guards a read and the read's own test are one
// comparison the optimizer removes the second of (docs/adr/0219, D7). The
// widening is exact where a `usize` holds every `u32`, as on every target
// the generated Rust is built for; a target whose `usize` is narrower is
// refused here, where the guard would otherwise drop an index's high bits.
const _: () = assert!(usize::BITS >= u32::BITS);

/// The proven operations of one width, `$t`: see [`proven`].
macro_rules! proven_width {
    ($t:ident) => {
        proven_width!(@ops $t);
    };
    ($t:ident, signed) => {
        proven_width!(@ops $t);
        /// `-a`, proven in range.
        #[inline(always)]
        pub const fn neg(a: $t) -> $t {
            -a
        }
    };
    (@ops $t:ident) => {
        /// `a + b`, proven in range.
        #[inline(always)]
        pub const fn add(a: $t, b: $t) -> $t {
            a + b
        }

        /// `a - b`, proven in range.
        #[inline(always)]
        pub const fn sub(a: $t, b: $t) -> $t {
            a - b
        }

        /// `a * b`, proven in range.
        #[inline(always)]
        pub const fn mul(a: $t, b: $t) -> $t {
            a * b
        }

        /// `a / b`, truncated toward zero, `b` proven not zero and the quotient
        /// proven in range. The operator itself panics on a zero divisor and on
        /// the one quotient past a signed width (`MIN / -1`) whatever the build
        /// checks, so the quotient is the checked one, which tests what `/` tests,
        /// and a broken proof takes the runtime's stop.
        #[inline(always)]
        pub const fn div(a: $t, b: $t) -> $t {
            match a.checked_div(b) {
                Some(quotient) => quotient,
                None => crate::stop::broken(
                    "a division SCE's interval analysis proved defined was not (SCE_FORGE.md §3.4.1)",
                ),
            }
        }

        /// `a % b`, of the dividend's sign, `b` proven not zero: checked as
        /// [`div`] is, for the same reason.
        #[inline(always)]
        pub const fn rem(a: $t, b: $t) -> $t {
            match a.checked_rem(b) {
                Some(remainder) => remainder,
                None => crate::stop::broken(
                    "a remainder SCE's interval analysis proved defined was not (SCE_FORGE.md §3.4.1)",
                ),
            }
        }

        /// `a << n`, the count proven at least 0 and below the width
        /// (SCE_FORGE.md §3.4.1, "The width of a shift"), as the `u32` number of
        /// places, which holds every such count.
        #[inline(always)]
        pub const fn shl(a: $t, n: u32) -> $t {
            a << n
        }

        /// `a >> n`, the count proven at least 0 and below the width:
        /// arithmetic for a signed width, and the logical shift `>>>` is for an
        /// unsigned one.
        #[inline(always)]
        pub const fn shr(a: $t, n: u32) -> $t {
            a >> n
        }
    };
}

/// The operations of an algorithm that does not declare `may-fail`, whose
/// interval analysis proved, while the document was built, that none of them
/// reaches a failure of the integer arithmetic contract (SCE_FORGE.md §3.4.1):
/// no integer `+ - * / %` or unary `-` leaves its width or divides by zero,
/// and no index is below 0 or not below its collection's length. The
/// operations of a width are its module (`proven::u32::add`); an index read is
/// the same at every width of its index, which the call reads at the 128 bits
/// every index fits.
///
/// The generator lowers each such operation of a Rust body to a function here
/// rather than to the operator or the index it stands for, so that the crate
/// a generated file is compiled in holds no arithmetic operator and no index
/// of its own: a crate that denies `clippy::arithmetic_side_effects` and
/// `clippy::indexing_slicing` compiles the file as it is, with no `allow`.
/// What is left of each operation's failure is the proof's, and it is here,
/// once, in the runtime that owns the proof.
///
/// Each function computes what the operator computes. An addition, a
/// subtraction, a multiplication, a negation and a shift are the operator
/// itself, so a build that checks overflow (`overflow-checks`) asserts the
/// proof as it asserted it at the operator, and one that does not computes
/// what it computed there; nothing changes meaning. A division, a remainder
/// and an index read test the proof where the operator would have tested
/// it, and stop the program where it is broken through the runtime's one
/// stop (docs/adr/0219, D2, as docs/adr/0231, D3 amends it). A broken proof
/// stops the program and never reads past the end.
///
/// Each is a `const fn` (docs/adr/0231): a constant that calls a generated
/// function evaluated at build runs the same body, and a proof broken there is
/// a compile error, as the stop is one where a constant is evaluated.
///
/// ```
/// use sce_forge_runtime::algorithm::proven;
/// const QUOTIENT: u8 = proven::u8::div(7, 2);
/// const ELEMENT: u8 = proven::at(&[3, 5, 7], 2);
/// fn main() {
///     assert_eq!((QUOTIENT, ELEMENT), (3, 7));
/// }
/// ```
///
/// ```compile_fail
/// use sce_forge_runtime::algorithm::proven;
/// const QUOTIENT: u8 = proven::u8::div(7, 0);
/// fn main() {
///     assert_eq!(QUOTIENT, 0);
/// }
/// ```
///
/// ```compile_fail
/// use sce_forge_runtime::algorithm::proven;
/// const ELEMENT: u8 = proven::at(&[3, 5, 7], 3);
/// fn main() {
///     assert_eq!(ELEMENT, 0);
/// }
/// ```
///
/// No attribute here forces an index read out of line: whether its body is
/// copied where it is read is the build's optimization level's to decide, as
/// for any small function (docs/adr/0219, D4 as amended, and D7). The
/// generated Rust compares the index with the collection's own `usize` length
/// where it guards the read, so the optimizer that copies the read sees the
/// guard beside the test and removes the test. The arithmetic is one
/// instruction and inlined.
///
/// That stop is the answer of a body that has no failure to return. A body
/// that declares `may-fail` has one, so the generator reads each index there,
/// proven or not, through the checked [`checked::at`] and
/// [`checked::at_ref`], whose out-of-range failure the body hands on: a
/// program whose every algorithm that reads an index declares `may-fail` holds no
/// stop for a read.
pub mod proven {
    pub mod decimal;

    /// The element of `xs` at `i`, `i` proven at least 0 and below the
    /// length, and read by `value_at`.
    #[inline(always)]
    pub const fn at<T: Copy>(xs: &[T], i: i128) -> T {
        value_at(xs, super::position(i))
    }

    /// [`at`] for an element that is not `Copy`, handed back by reference,
    /// read by `element_at`.
    #[inline(always)]
    pub const fn at_ref<T>(xs: &[T], i: i128) -> &T {
        element_at(xs, super::position(i))
    }

    /// The read of [`at`]: one body for each element type, generic over
    /// nothing else, which the build copies where it is read or calls as its
    /// optimization level decides (docs/adr/0219, D4 as amended). Copied
    /// under a guard that compares the same `usize` index with the same
    /// length, its test is the guard's and the optimizer removes it (D7).
    #[inline]
    const fn value_at<T: Copy>(xs: &[T], i: usize) -> T {
        *element_at(xs, i)
    }

    /// The read of [`at_ref`], left to the build as [`value_at`] is: the element
    /// of `xs` at `i`, or the runtime's stop where the proof that `i` is below
    /// the length was broken, so no read past the end.
    #[inline]
    const fn element_at<T>(xs: &[T], i: usize) -> &T {
        match super::element(xs, i) {
            Some(element) => element,
            None => crate::stop::broken(
                "an index SCE's interval analysis proved in range was not (SCE_FORGE.md §3.4.1)",
            ),
        }
    }

    /// The appends to a buffer, `written` their answer, that the interval
    /// analysis proved keep the buffer within its capacity (SCE_FORGE.md
    /// §4.12): what an algorithm that returns a byte string and declares no
    /// `may-fail` reads, of its body written over the whole of its caller's
    /// destination (docs/adr/0210), in place of the failure it has no channel
    /// for. Each append is made whole; a refused one stops the program, through
    /// the runtime's one stop, as a broken index proof does, and never drops in
    /// silence what it appends.
    #[inline(always)]
    pub fn appended<E>(written: Result<(), E>) {
        if written.is_err() {
            crate::stop::broken(
                "an append SCE's interval analysis proved within its buffer's capacity was not (SCE_FORGE.md §4.12)",
            );
        }
    }

    /// The proven operations of `u8`.
    pub mod u8 {
        proven_width!(u8);
    }
    /// The proven operations of `u16`.
    pub mod u16 {
        proven_width!(u16);
    }
    /// The proven operations of `u32`.
    pub mod u32 {
        proven_width!(u32);
    }
    /// The proven operations of `u64`.
    pub mod u64 {
        proven_width!(u64);
    }
    /// The proven operations of `i8`.
    pub mod i8 {
        proven_width!(i8, signed);
    }
    /// The proven operations of `i16`.
    pub mod i16 {
        proven_width!(i16, signed);
    }
    /// The proven operations of `i32`.
    pub mod i32 {
        proven_width!(i32, signed);
    }
    /// The proven operations of `i64`.
    pub mod i64 {
        proven_width!(i64, signed);
    }
}

/// The value a reading found, or an out-of-range failure when it found none:
/// the variant an enum's `from_underlying` found for a number, which is what
/// `<alias>.fromNumber(n)` answers (SCE_FORGE.md §4.12, "An enum value in a
/// body"), and the value a lookup whose miss is an error found for a key. A
/// number outside the enum and a key outside the table fail as an index
/// outside a collection does.
pub fn found<T>(value: Option<T>) -> Result<T, AlgorithmError> {
    value.ok_or(AlgorithmError::OutOfRange)
}

/// `regexp(t)` (docs/adr/0149, D3): `text`, a text of at most `N` bytes, made a
/// value of `regexp[N]` held to `states`, the build's `regexp_nfa_states`, in
/// the storage `S`; or why it is none. A text that is no I-Regexp fails
/// `invalid-regexp`, and one whose Thompson automaton has more states than
/// `states` fails `regexp-too-large`, by the check every decode of a field of
/// the type runs (`sce_rust_regexp::check_value`), so a value is made exactly
/// where a delivery of the same text is read. The check reads no Unicode data.
///
/// The build proves the text at most `N` bytes, its operand's bound; a longer
/// one breaks that proof and fails `capacity-exceeded`, as the store of a text
/// past its place's bound does, and is never cut.
#[cfg(feature = "regexp")]
pub fn regexp<const N: usize, S: ListStorage>(
    text: &str,
    states: usize,
) -> Result<sce_portable_bytes::SceString<N, S>, AlgorithmError> {
    if text.len() > N {
        return Err(AlgorithmError::CapacityExceeded);
    }
    sce_rust_regexp::check_value::<N>(text, states).map_err(no_regexp)?;
    sce_portable_bytes::SceString::from_text(text).map_err(|_| AlgorithmError::CapacityExceeded)
}

/// The failure of a text that is no value of `regexp[N]` (docs/adr/0149, D3):
/// what [`regexp`] answers of it, and a test of a text against it.
#[cfg(feature = "regexp")]
fn no_regexp(refused: sce_rust_regexp::Error) -> AlgorithmError {
    match refused {
        sce_rust_regexp::Error::Invalid { .. } => AlgorithmError::InvalidRegexp,
        sce_rust_regexp::Error::TooLarge { .. } => AlgorithmError::RegexpTooLarge,
        sce_rust_regexp::Error::Storage(_) => AlgorithmError::CapacityExceeded,
    }
}

/// `matches(t, r)` of `regexp`, a value of `regexp[TEXT]` (docs/adr/0149, D1 and
/// D3): whether the whole of `text` is in its language, read by the automaton
/// built of it in inline storage of `STATES` states, the build's
/// `regexp_nfa_states`, and `TEXT` bytes, on the stack of this call.
///
/// A value made by [`regexp`] or a decode always builds. A text no check made,
/// handed by a host to an algorithm it calls, fails as [`regexp`] of it would,
/// and nothing is tested against it.
#[cfg(feature = "regexp")]
pub fn matches_value<const STATES: usize, const TEXT: usize>(
    text: &[u8],
    regexp: &str,
) -> Result<bool, AlgorithmError> {
    sce_rust_regexp::Space::<STATES, TEXT>::new()
        .matches_value(regexp, text)
        .map_err(no_regexp)
}

/// `search(t, r)` of `regexp`, a value of `regexp[TEXT]`: whether some part of
/// `text` is in its language, read and refused as [`matches_value`] reads and
/// refuses it.
#[cfg(feature = "regexp")]
pub fn search_value<const STATES: usize, const TEXT: usize>(
    text: &[u8],
    regexp: &str,
) -> Result<bool, AlgorithmError> {
    sce_rust_regexp::Space::<STATES, TEXT>::new()
        .search_value(regexp, text)
        .map_err(no_regexp)
}

/// Whether a list a statechart filled by appends holds the lower count of the
/// field a `<send>` writes it into (docs/adr/0086, section 15.6): `held` its
/// elements, `least` the field's count. A variable states no lower count, so
/// the send holds it here, before it writes the list, and a list short of it
/// fails the param with `precondition`, the event refused whole.
pub fn holds_at_least(held: usize, least: u32) -> Result<(), AlgorithmError> {
    if (held as u64) < u64::from(least) {
        Err(AlgorithmError::Precondition)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proven_operation_is_the_operation_it_stands_for() {
        assert_eq!(proven::u32::add(u32::MAX - 1, 1), u32::MAX);
        assert_eq!(proven::i8::sub(0, i8::MAX), -i8::MAX);
        assert_eq!(proven::u8::mul(16, 15), 240);
        assert_eq!(proven::i32::div(-7, 2), -3);
        assert_eq!(proven::i32::rem(-7, 3), -1);
        assert_eq!(proven::i64::neg(5), -5);
        let bytes = [3u8, 5, 7];
        for (i, b) in bytes.iter().enumerate() {
            assert_eq!(proven::at(&bytes, i as i128), *b);
            assert_eq!(proven::at_ref(&bytes, i as i128), b);
        }
    }

    #[test]
    fn a_proven_shift_is_the_operator() {
        assert_eq!(proven::u32::shl(1, 31), 1u32 << 31);
        assert_eq!(proven::i16::shl(-1, 15), i16::MIN);
        assert_eq!(proven::i8::shr(-128, 7), -1);
        assert_eq!(proven::u8::shr(0x80, 7), 1);
    }

    /// A constant evaluated where the crate is built reads what a call at run
    /// time reads (docs/adr/0231, D2): one body serves both, checked and proven
    /// alike, a failure included.
    #[test]
    fn a_constant_reads_what_the_call_at_run_time_reads() {
        use core::hint::black_box;
        const SUM: u32 = proven::u32::add(40, 2);
        const SHIFTED: i16 = proven::i16::shr(-64, 3);
        const ELEMENT: u16 = proven::at(&[3, 5, 7], 1);
        const OVERFLOW: Result<u8, AlgorithmError> = checked::u8::add(250, 6);
        const NARROWED: Result<i8, AlgorithmError> = checked::i8::narrow(-129);
        const LOGICAL: Result<i32, AlgorithmError> = checked::i32::ushr(-1, 28);
        const PAST: Result<u16, AlgorithmError> = checked::at(&[3, 5, 7], 3);
        assert_eq!(SUM, proven::u32::add(black_box(40), black_box(2)));
        assert_eq!(SHIFTED, proven::i16::shr(black_box(-64), black_box(3)));
        assert_eq!(ELEMENT, proven::at(black_box(&[3u16, 5, 7]), black_box(1)));
        assert_eq!(OVERFLOW, checked::u8::add(black_box(250), black_box(6)));
        assert_eq!(OVERFLOW, Err(AlgorithmError::Overflow));
        assert_eq!(NARROWED, checked::i8::narrow(black_box(-129)));
        assert_eq!(NARROWED, Err(AlgorithmError::Overflow));
        assert_eq!(LOGICAL, Ok(0xF));
        assert_eq!(PAST, checked::at(black_box(&[3u16, 5, 7]), black_box(3)));
        assert_eq!(PAST, Err(AlgorithmError::OutOfRange));
    }

    /// SCE_FORGE.md §3.4.1, "The width of a shift": the exact result reduced
    /// to the width for every count at least 0, and no value below 0.
    #[test]
    fn a_shift_past_its_width_is_its_reduced_exact_result() {
        assert_eq!(checked::u8::shl(0xFF, 7), Ok(0x80));
        assert_eq!(checked::u8::shl(0xFF, 8), Ok(0));
        assert_eq!(checked::i64::shl(1, 200), Ok(0));
        assert_eq!(checked::u32::shl(1, u64::MAX as i128), Ok(0));
        assert_eq!(checked::i32::shr(-5, 1), Ok(-3));
        assert_eq!(checked::i64::shr(i64::MIN, 64), Ok(-1));
        assert_eq!(checked::i16::shr(i16::MAX, 300), Ok(0));
        assert_eq!(checked::u64::shr(u64::MAX, 64), Ok(0));
        assert_eq!(checked::i32::ushr(-1, 28), Ok(0xF));
        assert_eq!(checked::i8::ushr(-1, 8), Ok(0));
        assert_eq!(checked::u16::ushr(0x8000, 15), Ok(1));
        assert_eq!(checked::u8::shl(1, -1), Err(AlgorithmError::OutOfRange));
        assert_eq!(
            checked::i64::shr(-1, i128::from(i64::MIN)),
            Err(AlgorithmError::OutOfRange)
        );
        assert_eq!(checked::u16::ushr(1, -8), Err(AlgorithmError::OutOfRange));
    }

    /// A proven read reads the element at an index of any integer type.
    #[test]
    fn a_proven_index_reads_the_element_where_it_is() {
        assert_eq!(proven::at(&[3u8, 5, 7], 2), 7);
        assert_eq!(proven::at(&[3u8, 5, 7], 0), 3);
        assert_eq!(proven::at_ref(&["a", "b"], 1), &"b");
    }

    // A broken proof stops the program through the runtime's one stop, which
    // panics where debug assertions are on (docs/adr/0219, D2); a release
    // build halts, which no test in the process can observe, and the probe of
    // `scripts/codec_frame_probe.sh` reads that build instead.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "proved in range was not")]
    fn a_proven_index_at_the_length_panics() {
        let _ = proven::at(&[3u8, 5, 7], 3);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "proved in range was not")]
    fn a_proven_index_below_zero_panics_and_reads_nothing_from_the_end() {
        let _ = proven::at_ref(&[3u8, 5, 7], -1);
    }

    /// The attributes on the lines above the declaration of the function
    /// `name` in `source`, among the comments written there, nearest
    /// first. The crate is `no_std` and its tests allocate nothing, so the
    /// lines are walked in place.
    fn attributes_of<'s>(source: &'s str, name: &str) -> impl Iterator<Item = &'s str> {
        let declares = |line: &str| {
            let line = line.trim_start();
            let line = line.strip_prefix("pub ").unwrap_or(line);
            line.strip_prefix("const ")
                .unwrap_or(line)
                .strip_prefix("fn ")
                .and_then(|rest| rest.strip_prefix(name))
                .is_some_and(|rest| rest.starts_with('<'))
        };
        let at = source
            .lines()
            .position(declares)
            .unwrap_or_else(|| panic!("`fn {name}` is declared"));
        let before = source.lines().count() - at;
        source
            .lines()
            .rev()
            .skip(before)
            .map(str::trim)
            .take_while(|line| line.starts_with("#[") || line.starts_with("//"))
            .filter(|line| line.starts_with("#["))
    }

    /// No attribute forces a proven read out of line or into its caller:
    /// whether its body is copied where it is read is the build's
    /// optimization level's to decide (docs/adr/0219, D4 as amended), and a
    /// copy is what lets the optimizer see the guard the generated code
    /// writes beside the read's own test, and remove the test (D7).
    #[test]
    fn no_attribute_forces_where_a_proven_read_is_made() {
        let source = include_str!("algorithm.rs");
        let built = source
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .unwrap_or(source);
        for name in ["value_at", "element_at"] {
            let mut attributes = attributes_of(built, name);
            assert_eq!(
                attributes.next(),
                Some("#[inline]"),
                "`{name}` is a hint and no more"
            );
            assert_eq!(attributes.next(), None, "`{name}` carries one attribute");
        }
    }

    /// A proven division and remainder compute what the operators compute.
    #[test]
    fn a_proven_division_is_the_operators_quotient_and_remainder() {
        assert_eq!(proven::i32::div(-7, 2), -3);
        assert_eq!(proven::i32::rem(-7, 3), -1);
        assert_eq!(proven::u8::div(200, 7), 28);
        assert_eq!(proven::u8::rem(200, 7), 4);
    }

    /// A division whose proof was broken takes the runtime's stop, not the
    /// operator's panic, which a release build would keep.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a division SCE's interval analysis proved defined was not")]
    fn a_proven_division_by_zero_stops_the_program() {
        let _ = proven::u32::div(1, 0);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "a remainder SCE's interval analysis proved defined was not")]
    fn a_proven_remainder_of_the_one_quotient_past_its_width_stops_the_program() {
        let _ = proven::i8::rem(i8::MIN, -1);
    }

    /// SCE_FORGE.md §4.12: each append a body makes under the proof (a byte,
    /// a byte string, a text and a code point) is made whole, up to the
    /// buffer's bound itself, and answers nothing.
    #[test]
    fn a_proven_append_is_made_whole_up_to_the_bound() {
        use sce_portable_bytes::{Inline, SceBytes, SceString};
        let mut bytes = SceBytes::<4, Inline>::new();
        proven::appended(bytes.push(1));
        proven::appended(bytes.extend_from_slice(&[2, 3, 4]));
        assert_eq!(bytes.as_slice(), &[1, 2, 3, 4]);
        let mut text = SceString::<4, Inline>::new();
        proven::appended(text.try_push_str("a"));
        proven::appended(text.try_push_char('\u{e9}'));
        proven::appended(text.try_push_str("b"));
        assert_eq!(text.as_str(), "a\u{e9}b");
    }

    /// ... and each one that breaks the proof stops the program: a byte, a
    /// byte string and a code point past the bound are never cut or dropped.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "proved within its buffer's capacity was not")]
    fn a_proven_push_past_the_bound_stops_the_program() {
        let mut bytes = sce_portable_bytes::SceBytes::<1, sce_portable_bytes::Inline>::new();
        proven::appended(bytes.push(1));
        proven::appended(bytes.push(2));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "proved within its buffer's capacity was not")]
    fn a_proven_extension_past_the_bound_stops_the_program() {
        let mut bytes = sce_portable_bytes::SceBytes::<2, sce_portable_bytes::Inline>::new();
        proven::appended(bytes.extend_from_slice(&[1, 2, 3]));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "proved within its buffer's capacity was not")]
    fn a_proven_code_point_past_the_bound_stops_the_program() {
        let mut text = sce_portable_bytes::SceString::<2, sce_portable_bytes::Inline>::new();
        proven::appended(text.try_push_str("a"));
        proven::appended(text.try_push_char('\u{e9}'));
    }

    #[test]
    fn a_list_sent_short_of_its_fields_lower_count_fails_as_a_precondition() {
        assert_eq!(holds_at_least(0, 0), Ok(()));
        assert_eq!(holds_at_least(1, 1), Ok(()));
        assert_eq!(holds_at_least(5, 2), Ok(()));
        assert_eq!(holds_at_least(0, 1), Err(AlgorithmError::Precondition));
        assert_eq!(holds_at_least(2, 3), Err(AlgorithmError::Precondition));
    }

    #[test]
    fn each_failure_is_named_and_every_value_passes() {
        assert_eq!(checked::u32::add(u32::MAX - 1, 1), Ok(u32::MAX));
        assert_eq!(
            checked::u32::add(u32::MAX, 1),
            Err(AlgorithmError::Overflow)
        );
        assert_eq!(checked::u8::sub(0, 1), Err(AlgorithmError::Overflow));
        assert_eq!(checked::i16::mul(256, 128), Err(AlgorithmError::Overflow));
        assert_eq!(checked::i32::div(-7, 2), Ok(-3));
        assert_eq!(checked::i32::rem(-7, 3), Ok(-1));
        assert_eq!(checked::u8::div(1, 0), Err(AlgorithmError::DivideByZero));
        assert_eq!(checked::i64::rem(1, 0), Err(AlgorithmError::DivideByZero));
        assert_eq!(checked::i8::div(i8::MIN, -1), Err(AlgorithmError::Overflow));
        assert_eq!(checked::i8::rem(i8::MIN, -1), Err(AlgorithmError::Overflow));
        assert_eq!(checked::i32::neg(i32::MIN), Err(AlgorithmError::Overflow));
        assert_eq!(checked::i32::neg(5), Ok(-5));
        assert_eq!(checked::u16::neg(0), Ok(0));
        assert_eq!(checked::u16::neg(1), Err(AlgorithmError::Overflow));
        assert_eq!(found(Some(7u8)), Ok(7u8));
        assert_eq!(found::<u8>(None), Err(AlgorithmError::OutOfRange));
        assert_eq!(checked::i32::narrow(i128::from(i32::MAX)), Ok(i32::MAX));
        assert_eq!(
            checked::i32::narrow(i128::from(i32::MAX) + 1),
            Err(AlgorithmError::Overflow)
        );
        assert_eq!(checked::u8::narrow(-1), Err(AlgorithmError::Overflow));
        assert_eq!(
            checked::i8::narrow(i128::from(u64::MAX)),
            Err(AlgorithmError::Overflow)
        );
        assert_eq!(checked::u64::narrow(-1), Err(AlgorithmError::Overflow));
        assert_eq!(checked::i64::narrow(200), Ok(200));
        assert_eq!(checked::at(&[1u8, 2, 3], 2), Ok(3));
        assert_eq!(
            checked::at(&[1u8, 2, 3], 3),
            Err(AlgorithmError::OutOfRange)
        );
        assert_eq!(
            checked::at(&[1u8, 2, 3], -1),
            Err(AlgorithmError::OutOfRange)
        );
        assert_eq!(checked::at::<u8>(&[], 0), Err(AlgorithmError::OutOfRange));
        assert_eq!(checked::at(&[7u16; 256], 255), Ok(7));
        assert_eq!(
            checked::at_ref(&["a", "b"], i128::MAX),
            Err(AlgorithmError::OutOfRange)
        );
    }

    /// A read whose index's width its printer does not know takes the index at
    /// its own type, a `usize` among them, and answers what the checked read
    /// of the same index answers.
    #[test]
    fn a_read_of_an_index_at_its_own_type_is_the_checked_read() {
        assert_eq!(at(&[1u8, 2, 3], 2u32), Ok(3));
        assert_eq!(at(&[1u8, 2, 3], 3usize), Err(AlgorithmError::OutOfRange));
        assert_eq!(at(&[1u8, 2, 3], -1i32), Err(AlgorithmError::OutOfRange));
        assert_eq!(at::<u8, u8>(&[], 0), Err(AlgorithmError::OutOfRange));
        assert_eq!(at_ref(&["a", "b"], 1u64), Ok(&"b"));
    }

    // A machine's text is held to its bytes, not its characters, by the type it
    // is copied into, and the refusal threads the same `?` as an overflow.
    #[test]
    fn a_text_past_its_bound_in_bytes_fails_as_capacity() {
        fn held<const N: usize>(text: &str) -> Result<(), AlgorithmError> {
            sce_portable_bytes::SceString::<N, sce_portable_bytes::Inline>::from_text(text)?;
            Ok(())
        }
        assert_eq!(held::<4>("\u{e9}\u{e9}"), Ok(()));
        // Two characters, five bytes: a count of characters would let it pass.
        assert_eq!(
            held::<4>("\u{e9}\u{20ac}"),
            Err(AlgorithmError::CapacityExceeded)
        );
    }

    #[test]
    fn a_capacity_failure_threads_the_same_question_mark() {
        fn append() -> Result<(), AlgorithmError> {
            Err(CapacityExceeded)?
        }
        assert_eq!(append(), Err(AlgorithmError::CapacityExceeded));
    }

    /// A frame of two octets, a kind and a count, read and written as a
    /// generated codec reads and writes one: the decode off the front of a
    /// cursor, the encode into any sink.
    #[derive(Debug, PartialEq)]
    struct Pair {
        kind: u8,
        count: u8,
    }

    impl Pair {
        fn decode(cursor: &mut SceCursor<'_>) -> Result<Self, CodecError> {
            let raw = cursor.peek_array::<2>()?;
            let value = Pair {
                kind: raw[0],
                count: raw[1],
            };
            cursor.advance(2)?;
            Ok(value)
        }

        fn encode<K: SceSink>(&self, w: &mut K) -> Result<(), K::Error> {
            w.write_u8(self.kind)?;
            w.write_bytes(&[self.count])
        }

        /// The encode of a codec that declares `sce:encode-may-fail`: a count
        /// past 9 has no frame.
        fn encode_checked<K: SceSink>(&self, w: &mut K) -> Result<(), CodecError>
        where
            CodecError: From<K::Error>,
        {
            if self.count > 9 {
                return Err(CodecError::LengthOutOfRange);
            }
            self.encode(w).map_err(CodecError::from)
        }
    }

    type Bytes<const N: usize> = sce_portable_bytes::SceBytes<N, sce_portable_bytes::Inline>;

    /// docs/adr/0205, D3: the failure of a codec's call is the algorithm's
    /// failure `codec`, and it keeps the codec's own.
    #[test]
    fn a_codec_failure_is_the_algorithms_failure_codec() {
        fn call() -> Result<(), AlgorithmError> {
            Err(CodecError::NeedMoreBytes)?
        }
        assert_eq!(
            call(),
            Err(AlgorithmError::Codec(CodecError::NeedMoreBytes))
        );
        assert_eq!(
            AlgorithmError::Codec(CodecError::NeedMoreBytes).contract_name(),
            "codec"
        );
        assert_eq!(
            AlgorithmError::Codec(CodecError::UnreadBytes).contract_name(),
            "codec"
        );
    }

    /// docs/adr/0205, D2: a decode reads the whole of the byte string, a
    /// frame that ends early fails as the codec says, and octets after the
    /// frame are a failure of the codec.
    #[test]
    fn a_decode_reads_the_whole_of_its_byte_string() {
        assert_eq!(
            decode_whole(&[7, 3], Pair::decode),
            Ok(Pair { kind: 7, count: 3 })
        );
        assert_eq!(
            decode_whole(&[7], Pair::decode),
            Err(AlgorithmError::Codec(CodecError::NeedMoreBytes))
        );
        assert_eq!(
            decode_whole(&[], Pair::decode),
            Err(AlgorithmError::Codec(CodecError::NeedMoreBytes))
        );
        assert_eq!(
            decode_whole(&[7, 3, 0], Pair::decode),
            Err(AlgorithmError::Codec(CodecError::UnreadBytes))
        );
    }

    /// The statement a generated algorithm writes an encode as
    /// (`rust_codec_call::encoded` of the generator), in a body of the shape
    /// docs/adr/0210, D8 gives one that returns a byte string: `out` is the
    /// destination its caller hands it.
    fn append<const N: usize, S: ListStorage>(
        out: &mut Destination<'_, u8, N, S>,
        value: &Pair,
    ) -> Result<(), AlgorithmError> {
        value.encode(&mut BufferSink::new(&mut *out))?;
        Ok(())
    }

    /// docs/adr/0205, D4: the encode of a codec whose every value has a frame
    /// is appended to the buffer after what it holds, and a write past the
    /// buffer's bound is the buffer's refusal.
    #[test]
    fn an_encode_is_appended_to_the_byte_buffer() {
        let value = Pair { kind: 7, count: 3 };
        let mut buffer = Bytes::<5>::new();
        buffer.push(0xAA).expect("the buffer holds five");
        assert_eq!(append(&mut buffer.destination(), &value), Ok(()));
        assert_eq!(buffer.as_slice(), &[0xAA, 7, 3]);
        assert_eq!(append(&mut buffer.destination(), &value), Ok(()));
        assert_eq!(buffer.as_slice(), &[0xAA, 7, 3, 7, 3]);
        assert_eq!(
            append(&mut buffer.destination(), &value),
            Err(AlgorithmError::CapacityExceeded)
        );
        // One octet of room: the first write lands and the second is refused.
        let mut short = Bytes::<1>::new();
        assert_eq!(
            append(&mut short.destination(), &value),
            Err(AlgorithmError::CapacityExceeded)
        );
        assert_eq!(short.as_slice(), &[7]);
    }

    /// docs/adr/0210, D8: the buffer an encode is appended to is a part of a
    /// collection the algorithm's caller holds, the room another buffer had
    /// left when the algorithm was called. The frame follows what the buffer
    /// holds, is refused at the bound of that part though the collection has
    /// room past it, and what the collection held before the part is kept.
    #[test]
    fn an_encode_is_appended_within_the_part_of_a_collection_its_buffer_is() {
        let value = Pair { kind: 7, count: 3 };
        let mut held = Bytes::<8>::new();
        held.extend_from_slice(&[1, 2])
            .expect("the collection holds eight");
        let mut out = held.tail(5);
        out.push(0xAA).expect("the part holds five");
        assert_eq!(append(&mut out, &value), Ok(()));
        assert_eq!(out.as_slice(), &[0xAA, 7, 3]);
        assert_eq!(append(&mut out, &value), Ok(()));
        assert_eq!(out.as_slice(), &[0xAA, 7, 3, 7, 3]);
        assert_eq!(
            append(&mut out, &value),
            Err(AlgorithmError::CapacityExceeded)
        );
        assert_eq!(held.as_slice(), &[1, 2, 0xAA, 7, 3, 7, 3]);
    }

    /// The position a codec's encode reads is counted from where the sink
    /// wrapped the buffer, not from the buffer's start.
    #[test]
    fn a_buffer_sink_counts_from_where_it_wrapped_the_buffer() {
        let mut buffer = Bytes::<4>::new();
        buffer
            .extend_from_slice(&[1, 2])
            .expect("the buffer holds four");
        let mut out = buffer.destination();
        let mut sink = BufferSink::new(&mut out);
        assert_eq!(sink.position(), 0);
        assert_eq!(sink.write_u8(3), Ok(()));
        assert_eq!(sink.position(), 1);
        assert_eq!(sink.write_bytes(&[4, 5]), Err(CapacityExceeded));
        assert_eq!(sink.position(), 1);
        assert_eq!(sink.write_bytes(&[4]), Ok(()));
        assert_eq!(sink.position(), 2);
        assert_eq!(sink.write_u8(5), Err(CapacityExceeded));
        assert_eq!(buffer.as_slice(), &[1, 2, 3, 4]);
    }

    /// docs/adr/0205, D3 and D4: of the encode of a codec that declares
    /// `sce:encode-may-fail`, a value the codec refuses is the failure
    /// `codec` with the codec's own, and a write past the buffer's bound is
    /// `capacity-exceeded`, though the encode answers both as a `CodecError`.
    #[test]
    fn a_refusing_encode_fails_as_the_codec_and_a_full_buffer_as_capacity() {
        let value = Pair { kind: 7, count: 3 };
        let refused = Pair { kind: 7, count: 10 };
        let mut buffer = Bytes::<3>::new();
        assert_eq!(
            append_encoded(&mut buffer.destination(), |sink| value.encode_checked(sink)),
            Ok(())
        );
        assert_eq!(buffer.as_slice(), &[7, 3]);
        assert_eq!(
            append_encoded(&mut buffer.destination(), |sink| refused
                .encode_checked(sink)),
            Err(AlgorithmError::Codec(CodecError::LengthOutOfRange))
        );
        assert_eq!(buffer.as_slice(), &[7, 3]);
        assert_eq!(
            append_encoded(&mut buffer.destination(), |sink| value.encode_checked(sink)),
            Err(AlgorithmError::CapacityExceeded)
        );
        // A codec's own failure of the name the buffer's refusal folds into
        // is still the codec's: the sink refused nothing.
        assert_eq!(
            append_encoded(&mut buffer.destination(), |_| Err(
                CodecError::CapacityExceeded
            )),
            Err(AlgorithmError::Codec(CodecError::CapacityExceeded))
        );
    }
    // docs/adr/0149, D3: a text is made a regular expression where it is one within the bound
    // of states, and fails by the name of why it is none; a text past the bound its operand
    // was proven to is refused as a store past a bound is, never cut.
    #[cfg(feature = "regexp")]
    #[test]
    fn a_text_is_made_a_regexp_only_where_it_is_one() {
        use sce_portable_bytes::Inline;
        let made = regexp::<16, Inline>("a+(b|c)", 1024).expect("an I-Regexp of six states");
        assert_eq!(made.as_str(), "a+(b|c)");
        assert_eq!(
            regexp::<16, Inline>("(a", 1024).map(|_| ()),
            Err(AlgorithmError::InvalidRegexp)
        );
        assert_eq!(
            regexp::<16, Inline>("(a{9}){9}", 16).map(|_| ()),
            Err(AlgorithmError::RegexpTooLarge)
        );
        assert_eq!(
            regexp::<2, Inline>("abc", 1024).map(|_| ()),
            Err(AlgorithmError::CapacityExceeded)
        );
        assert_eq!(
            AlgorithmError::InvalidRegexp.contract_name(),
            "invalid-regexp"
        );
        assert_eq!(
            AlgorithmError::RegexpTooLarge.contract_name(),
            "regexp-too-large"
        );
    }

    // docs/adr/0149, D1 and D3: `matches` reads the whole text and `search` a
    // part of it against a value of `regexp[N]`, and a text no check made fails
    // as `regexp(t)` of it would, never a panic and never an answer.
    #[cfg(feature = "regexp")]
    #[test]
    fn a_text_is_tested_against_a_regexp_held_as_a_value() {
        assert_eq!(matches_value::<64, 16>(b"aab", "a+(b|c)"), Ok(true));
        assert_eq!(matches_value::<64, 16>(b"xaab", "a+(b|c)"), Ok(false));
        assert_eq!(search_value::<64, 16>(b"xaab", "a+(b|c)"), Ok(true));
        assert_eq!(search_value::<64, 16>(b"xbba", "a+(b|c)"), Ok(false));
        for (regexp, failure) in [
            ("(a", AlgorithmError::InvalidRegexp),
            ("(a{9}){9}", AlgorithmError::RegexpTooLarge),
        ] {
            assert_eq!(matches_value::<16, 16>(b"a", regexp), Err(failure));
            assert_eq!(search_value::<16, 16>(b"a", regexp), Err(failure));
        }
    }
}
