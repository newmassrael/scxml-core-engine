// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reader a generated decode reads one frame through (docs/adr/0128).
//!
//! Every read of a [`SceReader`] is total: it returns a value, and where the
//! frame cannot give one it returns the zero of the value's type and records
//! the refusal. The first refusal recorded is the frame's; once one is, every
//! later read is a no-op that returns zero and consumes nothing, so a decode
//! reads its frame as one straight line of reads and says its verdict once, at
//! the end ([`SceReader::verdict`]). This is the sticky error of a decoder's
//! state (upb's parse state, Go's `bufio.Scanner`), and it is what removes the
//! branch and the early return each field of a `?`-threaded decode costs.
//!
//! A decode answers exactly what a decode that returns at its first refusal
//! answers: `Ok` for the same frames, the same first error for every other,
//! and the same bytes consumed on success. Two rules keep it so:
//!
//! - A loop tests the failure at its head ([`SceReader::failed`]; a loop to
//!   the end of the frame reads [`SceReader::remaining`], which is zero once
//!   the frame has failed), so a count read before a failure cannot make a
//!   long loop of no-op reads.
//! - A refusal that is not a read (a count past its bound, a value outside its
//!   type, an arm the build leaves out) is recorded through the same reader
//!   ([`SceReader::fail`], [`SceReader::settle`]).
//!
//! A value past what a storage profile holds is not a refusal of the frame
//! (docs/adr/0077 §7): it is noted ([`SceReader::note_capacity`]), the reads
//! go on, and the verdict says `CapacityExceeded` only where the frame is
//! read whole with no refusal of its own.
//!
//! A [`SceCursor`] is the caller's place in its input and is untouched by a
//! frame that fails: [`SceCursor::read_frame`] runs a decode over a reader
//! that starts where the cursor stands and moves the cursor past the frame
//! only when the frame was read whole.
//!
//! A reader carries the admission of its read (docs/adr/0229, D2): the set of
//! rules a participant judges the entries of a chain by, or none for an
//! observer's read. It is named once, on the cursor or the reader the read
//! starts from; the reader of a frame read from a cursor and the reader of the
//! bytes a length names inherit it, and the entry it refused is handed back to
//! the one they were begun from.

use crate::chain::{Admission, JudgedBy};
use crate::codec::{read_zint_short, CodecError, SceCursor, FOR_SIZE};
use crate::records::{AdmissionSet, ChainSite, HeldRefusal, RefusedEntry};

/// `N` zero bytes that live for the whole program: what a read of a fixed
/// count of bytes returns once the frame has failed, so that its length is
/// still `N` and an index of a constant below `N` needs no check.
const fn zeros<const N: usize>() -> &'static [u8; N] {
    const { &[0; N] }
}

/// A length as a codec's field holds it, in the field's own integer type: the
/// count of bytes it names, or `None` where it names none (a negative value).
/// What [`SceReader::within`] takes, so a length reaches the reader whole
/// whatever the field's width and sign, and the reader alone decides what the
/// target can hold.
pub trait WireLength: Copy {
    /// The count of bytes this length names, or `None` for a negative one.
    fn byte_count(self) -> Option<u64>;
}

macro_rules! wire_length_unsigned {
    ($($t:ty),*) => {$(
        impl WireLength for $t {
            #[inline(always)]
            fn byte_count(self) -> Option<u64> {
                Some(u64::from(self))
            }
        }
    )*};
}

macro_rules! wire_length_signed {
    ($($t:ty),*) => {$(
        impl WireLength for $t {
            #[inline(always)]
            fn byte_count(self) -> Option<u64> {
                u64::try_from(self).ok()
            }
        }
    )*};
}

wire_length_unsigned!(u8, u16, u32, u64);
wire_length_signed!(i8, i16, i32, i64);

/// A length a caller already holds as a count of bytes: `usize` is no wider
/// than 64 bits on any target Rust supports, so the count is whole.
impl WireLength for usize {
    #[inline(always)]
    fn byte_count(self) -> Option<u64> {
        u64::try_from(self).ok()
    }
}

/// The reader one frame is decoded through: the bytes the frame is read from,
/// how far the decode has read, the first refusal it recorded and whether a
/// value was past a capacity.
///
/// Built by [`SceCursor::read_frame`] for a frame read from a cursor, or by
/// [`SceReader::new`] over bytes a caller holds (a list's span, the bytes a
/// length says a body occupies). It is not `Copy`: a decode that reads a span
/// twice marks where it stands ([`SceReader::mark`]) and goes back
/// ([`SceReader::rewind`]), and keeps what it recorded.
#[derive(Debug, Clone)]
pub struct SceReader<'a> {
    /// The reader's place in its input: a cursor, so that a read the cursor
    /// and the reader share is one function that takes the place alone
    /// (`SceCursor::read_vle_long`, docs/adr/0138 fifth amendment). It holds
    /// the admission the frame is read by and the entry it refused
    /// (docs/adr/0229, D2).
    place: SceCursor<'a>,
    fault: Option<CodecError>,
    over: bool,
}

impl<'a> SceReader<'a> {
    /// A reader at the start of `buf`, with nothing recorded.
    pub const fn new(buf: &'a [u8]) -> Self {
        Self {
            place: SceCursor::new(buf),
            fault: None,
            over: false,
        }
    }

    /// This reader, the entries of every chain of the frame judged by `set`
    /// where the chain states which entries it admits ([`SceCursor::admitting`]).
    #[must_use]
    pub const fn admitting(self, set: &'static AdmissionSet) -> Self {
        Self {
            place: self.place.admitting(set),
            ..self
        }
    }

    /// This reader, for a read that judges nothing ([`SceCursor::observing`]).
    #[must_use]
    pub const fn observing(self) -> Self {
        Self {
            place: self.place.observing(),
            ..self
        }
    }

    /// The set the entries of a chain of the frame are judged by, `None` for
    /// an observer's read, which judges none.
    pub const fn admission(&self) -> Option<&'static AdmissionSet> {
        self.place.admission()
    }

    /// The entry the admission refused, with the chain it is of, where that is
    /// why the frame was refused (docs/adr/0199, D5).
    pub const fn refused(&self) -> Option<(ChainSite, RefusedEntry)> {
        self.place.refused()
    }

    /// The rule that refused a tag of the frame, or of the body of the entry
    /// [`Self::refused`] answers ([`SceCursor::refused_rule`]).
    pub const fn refused_rule(&self) -> Option<u8> {
        self.place.refused_rule()
    }

    /// What `read` reads with the entries of every chain judged by `set`, the
    /// reads after it by the set the reader held: a part of the input read by
    /// rules of its own.
    pub(crate) fn judged_by<T>(
        &mut self,
        set: &'static AdmissionSet,
        read: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let held = self.place.set.replace(set);
        let value = read(self);
        self.place.set = held;
        value
    }

    /// Refuse the frame for `refused`, the entry of the chain `site` its
    /// admission refused, its verdict `CodecError::ChainEntryRefused`
    /// (docs/adr/0199, D5), with the rule that refused a tag of the entry's
    /// body, where one did. A frame that has failed keeps its refusal.
    #[cold]
    #[inline(never)]
    pub(crate) fn refuse_entry(
        &mut self,
        site: ChainSite,
        refused: RefusedEntry,
        rule: Option<u8>,
    ) {
        if self.fault.is_none() {
            self.place.refused = Some(HeldRefusal::of(site, refused, rule));
        }
        self.fail(CodecError::ChainEntryRefused);
    }

    /// Refuse the frame for its tag, which the `<sce:refuse>` of the ordinal
    /// `rule` covers, its verdict `CodecError::TagRefused` (docs/adr/0100,
    /// §2.2), and keep the ordinal ([`Self::refused_rule`]). A frame that has
    /// failed keeps its refusal. One function, out of line, as [`Self::fail`]
    /// is.
    #[cold]
    #[inline(never)]
    pub fn refuse_tag(&mut self, rule: u8) {
        if self.fault.is_none() {
            self.place.refused = Some(HeldRefusal::Rule(rule));
        }
        self.fail(CodecError::TagRefused);
    }

    /// The bytes from where the reader stands to the end of its input: zero
    /// once the frame has failed, so a loop to the end of the frame stops.
    pub const fn remaining(&self) -> usize {
        self.place.remaining()
    }

    /// How many bytes of its input the reader has consumed.
    pub const fn position(&self) -> usize {
        self.place.position()
    }

    /// Whether a refusal is recorded: the frame does not decode, and every read
    /// from here on is a no-op.
    pub const fn failed(&self) -> bool {
        self.fault.is_some()
    }

    /// Whether a value of the frame was past what its storage profile holds
    /// (docs/adr/0077 §7).
    pub const fn exceeded(&self) -> bool {
        self.over
    }

    /// Whether the frame has been read with no refusal and no value past a
    /// capacity: the values the decode built hold what their types say.
    pub const fn clean(&self) -> bool {
        self.fault.is_none() && !self.over
    }

    /// The frame's verdict: the first refusal recorded, or `CapacityExceeded`
    /// where a value was past a capacity and nothing was refused, or `Ok`.
    pub fn verdict(&self) -> Result<(), CodecError> {
        match self.fault {
            Some(refused) => Err(refused),
            None if self.over => Err(CodecError::CapacityExceeded),
            None => Ok(()),
        }
    }

    /// Record `refusal` as the frame's, unless one is recorded already, and
    /// end the input, so that every later read is a no-op.
    ///
    /// One function, out of line, for every read of every codec: the refusal of
    /// each read is a call, not the record written again at each read
    /// (docs/adr/0137).
    #[cold]
    #[inline(never)]
    pub fn fail(&mut self, refusal: CodecError) {
        if self.fault.is_none() {
            self.fault = Some(refusal);
        }
        self.place.rest = &[];
    }

    /// Note that a value of the frame was past what its profile holds; the
    /// reads go on (docs/adr/0077 §7).
    pub fn note_capacity(&mut self) {
        self.over = true;
    }

    /// The value of `result`, or, where it is a refusal, the zero of its type
    /// with the refusal recorded: a step that can refuse, made total.
    #[inline]
    pub fn settle<T: Default>(&mut self, result: Result<T, CodecError>) -> T {
        match result {
            Ok(value) => value,
            Err(refused) => {
                self.fail(refused);
                T::default()
            }
        }
    }

    /// [`Self::settle`] of what `step` answers, `step` being handed this
    /// reader: a step whose own closures read the frame, which could not borrow
    /// the reader while the call that settles it does.
    #[inline]
    pub fn settle_with<T: Default>(
        &mut self,
        step: impl FnOnce(&mut Self) -> Result<T, CodecError>,
    ) -> T {
        let result = step(self);
        self.settle(result)
    }

    /// `value`, or none with `refused` recorded where there is none: what a
    /// construction that can refuse answers, its refusal said once, in this
    /// reader, and not carried beside its value.
    ///
    /// It is how a read holds a list a view reads in place, and what is made
    /// of one. A list is the address of its bytes, their length and a count,
    /// and a `Result` of one is no larger: it says which it is by the address,
    /// and writes the one byte of a `CodecError` over the length after it. A
    /// compiler that takes such a value apart takes the length apart too, as
    /// the byte and the rest of it, and stores, loads and moves it in pieces
    /// wherever it goes, which a downstream consumer's listing showed of the
    /// chains of its views. An `Option` writes nothing over the value
    /// it does not hold (docs/adr/0128, amendment of 2026-12-26).
    ///
    /// Held in place, so the value is moved nowhere for the test.
    #[inline(always)]
    pub fn require<T>(&mut self, value: Option<T>, refused: CodecError) -> Option<T> {
        if value.is_none() {
            self.fail(refused);
        }
        value
    }

    /// The value of `result` a storing decode holds: past a capacity, the zero
    /// of its type with the capacity noted and the reads going on; any other
    /// refusal recorded as [`Self::settle`] records it.
    #[inline]
    pub fn hold<T: Default>(&mut self, result: Result<T, CodecError>) -> T {
        match result {
            Ok(value) => value,
            Err(refused) => {
                self.refuse_held(refused);
                T::default()
            }
        }
    }

    /// What [`Self::hold`] records of a value it does not hold: a capacity
    /// noted, any other refusal recorded. One function, out of line, for every
    /// held field of every codec, as [`Self::fail`] is (docs/adr/0137).
    #[cold]
    #[inline(never)]
    fn refuse_held(&mut self, refused: CodecError) {
        if matches!(refused, CodecError::CapacityExceeded) {
            self.over = true;
        } else {
            self.fail(refused);
        }
    }

    /// [`Self::hold`] of what `step` answers, `step` being handed this
    /// reader (see [`Self::settle_with`]).
    #[inline]
    pub fn hold_with<T: Default>(
        &mut self,
        step: impl FnOnce(&mut Self) -> Result<T, CodecError>,
    ) -> T {
        let result = step(self);
        self.hold(result)
    }

    /// The next `N` bytes as an array, consumed; `N` zero bytes and
    /// `NeedMoreBytes` recorded where fewer remain.
    ///
    /// The count is in the type, so a read `raw[k]` of a constant `k` below `N`
    /// has no bounds check and no panic path, on the frame's bytes and on the
    /// zeros alike.
    #[inline]
    pub fn take_array<const N: usize>(&mut self) -> &'a [u8; N] {
        match self.place.rest.split_first_chunk::<N>() {
            Some((bytes, after)) => {
                self.place.rest = after;
                bytes
            }
            None => {
                self.fail(CodecError::NeedMoreBytes);
                zeros::<N>()
            }
        }
    }

    /// The next `n` bytes, consumed; no bytes and `NeedMoreBytes` recorded
    /// where fewer remain.
    #[inline]
    pub fn take_slice(&mut self, n: usize) -> &'a [u8] {
        match self.place.rest.split_at_checked(n) {
            Some((bytes, after)) => {
                self.place.rest = after;
                bytes
            }
            None => {
                self.fail(CodecError::NeedMoreBytes);
                &[]
            }
        }
    }

    /// Every byte that remains, consumed: a field that runs to the end of its
    /// frame.
    #[inline]
    pub fn take_rest(&mut self) -> &'a [u8] {
        let rest = self.place.rest;
        self.place.rest = &[];
        rest
    }

    /// Every byte that remains, not consumed: no bytes once the frame has
    /// failed.
    #[inline]
    pub fn rest(&self) -> &'a [u8] {
        self.place.rest
    }

    /// Every byte that remains, not consumed, where at least `N` do; `N` zero
    /// bytes and `NeedMoreBytes` recorded where fewer do. A frame whose fixed
    /// head is `N` bytes reads it by constant indexes below `N`, which hold on
    /// either.
    #[inline]
    pub fn peek_at_least<const N: usize>(&mut self) -> &'a [u8] {
        let rest = self.rest();
        if rest.len() < N {
            self.fail(CodecError::NeedMoreBytes);
            return zeros::<N>();
        }
        rest
    }

    /// The next byte, not consumed; zero and `NeedMoreBytes` recorded at the
    /// end of the input. The byte a variant dispatches on before its arm reads
    /// it as its own header.
    #[inline]
    pub fn peek_u8(&mut self) -> u8 {
        match self.place.rest.first() {
            Some(&byte) => byte,
            None => {
                self.fail(CodecError::NeedMoreBytes);
                0
            }
        }
    }

    /// Consume `n` bytes; `NeedMoreBytes` recorded where fewer remain.
    #[inline]
    pub fn advance(&mut self, n: usize) {
        match self.place.rest.get(n..) {
            Some(after) => self.place.rest = after,
            None => self.fail(CodecError::NeedMoreBytes),
        }
    }

    /// One ZInt held to `max_bits`, consumed, and its refusal recorded: a value
    /// past `2^max_bits - 1` records `VleWidthOverflow` and reads as zero, a
    /// longer encoding of a value the width holds is that value, and a chain the
    /// input ends inside records `NeedMoreBytes` (see
    /// [`SceCursor::read_vle_u64`]).
    ///
    /// The reader's read of a ZInt at every field but those a body on the
    /// build's hot path reads ([`Self::read_vle_held`]): one call, whatever
    /// the ZInt's length, so a field holds no part of the read. In the fast
    /// form it is a call of [`Self::read_vle_shared`], and where the build asks
    /// for size (`codec::FOR_SIZE`) of [`Self::read_vle_long`], whose decode
    /// answers every length (docs/adr/0138, amendments of 2026-12-13 and
    /// 2026-12-26).
    #[inline(always)]
    fn read_vle_inner(&mut self, max_bits: u32) -> u64 {
        if FOR_SIZE {
            self.read_vle_long(max_bits)
        } else {
            self.read_vle_shared(max_bits)
        }
    }

    /// The fast form's read of a ZInt, out of line: [`Self::read_vle_held`]
    /// once for every field no hot body holds, so a ZInt of one or two bytes,
    /// what nearly every field holds, is answered before the decode is called.
    ///
    /// `#[inline(never)]` is load-bearing: the short answer is several times
    /// the size of the call, and held where a field is read it is a copy at
    /// each field of the program, where nobody named the field hot.
    #[inline(never)]
    fn read_vle_shared(&mut self, max_bits: u32) -> u64 {
        #[cfg(test)]
        crate::calls::note(crate::calls::Body::ReaderZintShared);
        self.read_vle_held(max_bits)
    }

    /// The reader's one out-of-line read of a ZInt, for every width: a call of
    /// the cursor's one out-of-line ZInt read over the reader's place in its
    /// input ([`SceCursor::read_vle_long`]), the program's one copy of the
    /// decode, so the two readers of a ZInt run one decode (docs/adr/0130,
    /// docs/adr/0138 fifth amendment), and the record of its refusal. No field
    /// holds the decode's answer or its record.
    #[inline(never)]
    fn read_vle_long(&mut self, max_bits: u32) -> u64 {
        #[cfg(test)]
        crate::calls::note(crate::calls::Body::ReaderZint);
        match self.place.read_vle_long(max_bits) {
            (value, None) => value,
            (_, Some(refused)) => {
                self.fail(refused);
                0
            }
        }
    }

    /// The reader's ZInt read held in place where it is called: the `_inline`
    /// reads, which a body on the build's hot path holds so that a ZInt of one
    /// or two bytes is no call in either form (docs/adr/0140). A longer one is
    /// a call of [`Self::read_vle_long`], so no site holds the decode or the
    /// record of its refusal.
    #[inline(always)]
    fn read_vle_held(&mut self, max_bits: u32) -> u64 {
        match read_zint_short(&mut self.place.rest) {
            Some(value) => value,
            None => self.read_vle_long(max_bits),
        }
    }

    /// A `vle_u16` field: a ZInt whose value is at most `u16::MAX`.
    #[inline]
    pub fn read_vle_u16(&mut self) -> u16 {
        self.read_vle_inner(16) as u16
    }

    /// A `vle_u32` field: a ZInt whose value is at most `u32::MAX`.
    #[inline]
    pub fn read_vle_u32(&mut self) -> u32 {
        self.read_vle_inner(32) as u32
    }

    /// A `vle_u64` field: a ZInt.
    #[inline]
    pub fn read_vle_u64(&mut self) -> u64 {
        self.read_vle_inner(64)
    }

    /// [`Self::read_vle_u16`] held in place: the read a body on the build's
    /// hot path makes, with no call (docs/adr/0140). Every other body calls
    /// [`Self::read_vle_u16`], so its ZInts share one function.
    #[inline(always)]
    pub fn read_vle_u16_inline(&mut self) -> u16 {
        self.read_vle_held(16) as u16
    }

    /// [`Self::read_vle_u32`] held in place (see [`Self::read_vle_u16_inline`]).
    #[inline(always)]
    pub fn read_vle_u32_inline(&mut self) -> u32 {
        self.read_vle_held(32) as u32
    }

    /// [`Self::read_vle_u64`] held in place (see [`Self::read_vle_u16_inline`]).
    #[inline(always)]
    pub fn read_vle_u64_inline(&mut self) -> u64 {
        self.read_vle_held(64)
    }

    /// One QUIC variable-length integer held to `max_bits`, consumed, and its
    /// refusal recorded: a value past `2^max_bits - 1` records
    /// `VleWidthOverflow` and reads as zero, a longer encoding of a value the
    /// width holds is that value, and an integer the input ends inside records
    /// `NeedMoreBytes` (see [`SceCursor::read_quic_varint_u64`],
    /// docs/adr/0198).
    ///
    /// The reader's one read of it, out of line, a call of the cursor's one
    /// read over the reader's place in its input, so the two readers run one
    /// decode, as they do a ZInt (docs/adr/0138).
    #[inline(never)]
    fn read_quic_varint_inner(&mut self, max_bits: u32) -> u64 {
        match self.place.read_quic_varint_inner(max_bits) {
            (value, None) => value,
            (_, Some(refused)) => {
                self.fail(refused);
                0
            }
        }
    }

    /// The reader's read of a QUIC variable-length integer held in place where
    /// it is called: one of a single byte, what a small id or length is, is
    /// answered here, and a longer one is a call of
    /// [`Self::read_quic_varint_inner`] (docs/adr/0140).
    #[inline(always)]
    fn read_quic_varint_held(&mut self, max_bits: u32) -> u64 {
        let rest = self.place.rest;
        match rest.split_first() {
            Some((&first, after)) if first < 0x40 => {
                self.place.rest = after;
                u64::from(first)
            }
            _ => self.read_quic_varint_inner(max_bits),
        }
    }

    /// A `quic-varint` `u8` field: a value of at most `u8::MAX`.
    #[inline]
    pub fn read_quic_varint_u8(&mut self) -> u8 {
        self.read_quic_varint_inner(8) as u8
    }

    /// A `quic-varint` `u16` field: a value of at most `u16::MAX`.
    #[inline]
    pub fn read_quic_varint_u16(&mut self) -> u16 {
        self.read_quic_varint_inner(16) as u16
    }

    /// A `quic-varint` `u32` field: a value of at most `u32::MAX`.
    #[inline]
    pub fn read_quic_varint_u32(&mut self) -> u32 {
        self.read_quic_varint_inner(32) as u32
    }

    /// A `quic-varint` `u64` field: a value of at most sixty-two bits.
    #[inline]
    pub fn read_quic_varint_u64(&mut self) -> u64 {
        self.read_quic_varint_inner(64)
    }

    /// [`Self::read_quic_varint_u8`] held in place (docs/adr/0140).
    #[inline(always)]
    pub fn read_quic_varint_u8_inline(&mut self) -> u8 {
        self.read_quic_varint_held(8) as u8
    }

    /// [`Self::read_quic_varint_u16`] held in place (docs/adr/0140).
    #[inline(always)]
    pub fn read_quic_varint_u16_inline(&mut self) -> u16 {
        self.read_quic_varint_held(16) as u16
    }

    /// [`Self::read_quic_varint_u32`] held in place (docs/adr/0140).
    #[inline(always)]
    pub fn read_quic_varint_u32_inline(&mut self) -> u32 {
        self.read_quic_varint_held(32) as u32
    }

    /// [`Self::read_quic_varint_u64`] held in place (docs/adr/0140).
    #[inline(always)]
    pub fn read_quic_varint_u64_inline(&mut self) -> u64 {
        self.read_quic_varint_held(64)
    }

    /// Where the reader stands, to come back to with [`Self::rewind`]: how a
    /// decode reads a span again.
    pub const fn mark(&self) -> usize {
        self.place.position()
    }

    /// The bytes consumed since `at`, a [`Self::mark`] of this reader: what one
    /// entry occupies (docs/adr/0130). Empty once the frame has failed, whose
    /// bytes from there are not the frame's.
    pub fn since(&self, at: usize) -> &'a [u8] {
        #[cfg(test)]
        crate::calls::note(crate::calls::Body::Since);
        if self.fault.is_some() {
            return &[];
        }
        let buf = self.place.buf;
        buf.get(at..self.place.position()).unwrap_or(&[])
    }

    /// Go back to `at`, a [`Self::mark`] of this reader. What the reader
    /// recorded stays: a failed frame stays failed, and its input ended.
    pub fn rewind(&mut self, at: usize) {
        if self.fault.is_none() {
            if let Some(rest) = self.place.buf.get(at..) {
                self.place.rest = rest;
            }
        }
    }

    /// Read the next `n` bytes as a frame of their own through `read`, and
    /// consume them: the bytes a length says a body occupies. What `read`
    /// records is this frame's, the first refusal of the two counting first;
    /// where fewer than `n` bytes remain, `NeedMoreBytes` is recorded and
    /// `read` reads nothing. `n` is the length as its field holds it, of the
    /// field's own integer type ([`WireLength`]): a negative one, or one past
    /// what the target's `usize` holds, names no bytes the input can hold and
    /// is `LengthOutOfRange` (`Self::begin_within`), never cut to its low
    /// bits.
    ///
    /// It is generic over the read, so each body read within a length has its
    /// own copy, and that copy is the call of the read alone: the start of the
    /// inner frame is `Self::begin_within` and what it recorded is made this
    /// frame's by `Self::end_within`, each one function for every codec of a
    /// program (docs/adr/0138).
    #[inline]
    pub fn within<T>(
        &mut self,
        n: impl WireLength,
        read: impl FnOnce(&mut SceReader<'a>) -> T,
    ) -> T {
        let mut inner = self.begin_within(n.byte_count());
        let value = read(&mut inner);
        self.end_within(&inner);
        value
    }

    /// The reader of the next `n` bytes as a frame of their own, consumed from
    /// this one ([`Self::within`]): it starts with this frame's refusal, its
    /// input ended, where this frame has failed or fewer than `n` bytes remain.
    /// Not generic over anything a decode reads, so it is one function, out of
    /// line, for every codec (docs/adr/0138).
    ///
    /// `n` is the count of bytes the length names, `None` where it names
    /// none (a negative length). A count past what the target's `usize` holds
    /// names more bytes than any input of the target holds; either is refused
    /// as out of range rather than cut to its low bits, which would read a
    /// different, shorter body. Where `usize` is 64 bits wide and the field
    /// unsigned, the test is never true and is no code.
    #[inline(never)]
    fn begin_within(&mut self, n: Option<u64>) -> SceReader<'a> {
        let bytes = match n.and_then(|n| usize::try_from(n).ok()) {
            Some(n) => self.take_slice(n),
            None => {
                self.fail(CodecError::LengthOutOfRange);
                &[]
            }
        };
        let mut inner = SceReader {
            place: self.place.part(bytes),
            fault: self.fault,
            over: false,
        };
        if inner.fault.is_some() {
            inner.place.rest = &[];
        }
        inner
    }

    /// One entry of a list that ends before a byte its element names no arm
    /// for (`<sce:repeat until="unmatched">`, docs/adr/0100 §5.1), read through
    /// `read`, the element's read: `None` where the list ends, which is where
    /// the frame's bytes have ended or the element answers
    /// [`CodecError::TagUnmatched`] having consumed nothing, the byte left for
    /// what follows; `None` with the frame refused where the entry is refused;
    /// and the entry where it is read.
    ///
    /// `past` says the list holds its `max-count` already: an entry whose tag
    /// an arm names is then refused with [`CodecError::TooManyElements`],
    /// before it is held, and one a refusal covers with
    /// [`CodecError::TagRefused`], which a byte the element's grammar refuses
    /// is, whatever the count.
    ///
    /// The element is read over a reader of its own that starts where this one
    /// stands, so its refusal is seen before it is this frame's: that reader is
    /// `Self::begin_entry`, and what it read is made this frame's by
    /// `Self::end_entry`, each one function for every list of a program
    /// (docs/adr/0138).
    #[inline]
    pub fn unmatched_entry<T>(
        &mut self,
        past: bool,
        read: impl FnOnce(&mut SceReader<'a>) -> T,
    ) -> Option<T> {
        if self.remaining() == 0 {
            return None;
        }
        let mut inner = self.begin_entry();
        let value = read(&mut inner);
        self.end_entry(&inner, past).then_some(value)
    }

    /// The reader one entry of [`Self::unmatched_entry`] is read through: the
    /// bytes from where this reader stands, by its admission, nothing recorded.
    #[inline(never)]
    fn begin_entry(&self) -> SceReader<'a> {
        SceReader {
            place: self.place.part(self.place.rest),
            fault: None,
            over: false,
        }
    }

    /// What the entry `inner` read, begun by `Self::begin_entry`, makes of
    /// this frame, and whether it is an entry of the list: the end of the list
    /// where it answered `TagUnmatched`; past the bound, the frame refused, by
    /// `TagRefused` where a refusal covered a tag and by `TooManyElements`
    /// where an arm named it; otherwise its bytes consumed and what it
    /// recorded this frame's, as `Self::end_within` makes it.
    ///
    /// The element is a codec of no field of its own whose variant peeks its
    /// first byte, and every variant on a peeked byte its arms read is
    /// exhaustive where it is used (docs/adr/0100 §5.1, §5.2): so
    /// `TagUnmatched` is the element's own answer, given before it consumed a
    /// byte. A refusal is not told apart so: past the bound, a tag refused
    /// inside an arm's body answers `TagRefused` as the element's own does.
    #[inline(never)]
    fn end_entry(&mut self, inner: &SceReader<'a>, past: bool) -> bool {
        match inner.fault {
            Some(CodecError::TagUnmatched) => false,
            Some(refused @ CodecError::TagRefused) => {
                if self.fault.is_none() {
                    self.place.refused = inner.place.refused;
                }
                self.fail(refused);
                false
            }
            _ if past => {
                self.fail(CodecError::TooManyElements);
                false
            }
            Some(refused) => {
                if self.fault.is_none() {
                    self.place.refused = inner.place.refused;
                }
                self.fail(refused);
                false
            }
            None => {
                self.place.rest = inner.place.rest;
                self.over |= inner.over;
                true
            }
        }
    }

    /// What `inner`, begun by `Self::begin_within`, recorded, made this
    /// frame's: its refusal, the first of the two counting first, with the
    /// entry an admission refused where that is what it is, and a value past a
    /// capacity. One function, out of line, for every codec, as
    /// `Self::begin_within` is (docs/adr/0138).
    #[inline(never)]
    fn end_within(&mut self, inner: &SceReader<'a>) {
        if let Some(refused) = inner.fault {
            if self.fault.is_none() {
                self.place.refused = inner.place.refused;
            }
            self.fail(refused);
        }
        self.over |= inner.over;
    }
}

impl<'a> SceCursor<'a> {
    /// A cursor over `bytes`, a part of this one's input read by itself, by
    /// the admission this one carries (docs/adr/0229, D2), nothing refused.
    const fn part(&self, bytes: &'a [u8]) -> Self {
        Self {
            buf: bytes,
            rest: bytes,
            set: self.set,
            refused: None,
        }
    }

    /// Decode one frame through `read`, over a [`SceReader`] that starts where
    /// this cursor stands, and answer what `read` returns under the reader's
    /// verdict: the value a view's read builds, or `()` for a read into a
    /// destination.
    ///
    /// The cursor moves past the frame where the frame was read whole: on
    /// `Ok`, and on `CapacityExceeded`, whose frame is well formed and read to
    /// its end (docs/adr/0077 §7). On any other refusal it does not move, so a
    /// caller that receives `NeedMoreBytes` reads the frame again from the same
    /// place once more bytes have arrived.
    ///
    /// It is generic over the read, so each decode has its own copy, inlined
    /// where the decode is, and that copy is the call of the read alone: the
    /// reader's start is `Self::begin_frame` (docs/adr/0138), and the verdict
    /// and the move of the cursor are `Self::end_frame` (docs/adr/0137), each
    /// one function for every decode of a program.
    #[inline]
    pub fn read_frame<T>(
        &mut self,
        read: impl FnOnce(&mut SceReader<'a>) -> T,
    ) -> Result<T, CodecError> {
        let mut reader = self.begin_frame();
        let value = read(&mut reader);
        self.end_frame(&reader).map(|()| value)
    }

    /// [`Self::read_frame`] judged by `admission`, a type its caller names
    /// (docs/adr/0225, D7, ninth amendment): the frame's reader judges the
    /// chains by the set `admission` states ([`Admission::set`]), whatever
    /// set this cursor carries, and `read` is handed `hook` as a
    /// [`JudgedBy`] of it, whose walk of each chain is the admission's: the
    /// straight read for [`crate::codec::ByDocument`], and the walker every
    /// site shares for [`crate::codec::BySet`]. A read by the document's own
    /// set is handed no set, so an image that reads only by it holds no
    /// walker and no judgement of a set, and a read of it handed a set does
    /// not compile.
    #[inline]
    pub fn read_frame_by<'h, S: Admission, H: ?Sized, T>(
        &mut self,
        admission: S,
        hook: &'h mut H,
        read: impl FnOnce(&mut SceReader<'a>, &mut JudgedBy<'h, S, H>) -> T,
    ) -> Result<T, CodecError> {
        let mut reader = self.begin_frame();
        reader.place.set = Some(admission.set());
        let mut hook = JudgedBy::of(hook);
        let value = read(&mut reader, &mut hook);
        self.end_frame(&reader).map(|()| value)
    }

    /// What `read` reads from this cursor with the chains of every frame it
    /// reads judged by `admission`, a type its caller names: the read of a
    /// frame by an admission ([`Self::read_frame_by`]) for a read that takes
    /// the cursor and not a reader, which a codec's dispatch is (docs/adr/0202,
    /// amendment of 2026-12-25). The cursor carries the set `admission` states
    /// ([`Admission::set`]) while `read` runs, whatever set it carried, and
    /// the one it carried again after it; `read` is handed `hook` as a
    /// [`JudgedBy`] of the admission, whose walk of each chain is the
    /// admission's. What `read` moved the cursor past, and the entry a frame's
    /// admission refused ([`Self::refused`]), are the cursor's after it.
    #[inline]
    pub fn judged_by<'h, S: Admission, H: ?Sized, T>(
        &mut self,
        admission: S,
        hook: &'h mut H,
        read: impl FnOnce(&mut Self, &mut JudgedBy<'h, S, H>) -> T,
    ) -> T {
        let held = self.set.replace(admission.set());
        let mut hook = JudgedBy::of(hook);
        let value = read(self, &mut hook);
        self.set = held;
        value
    }

    /// A reader over the bytes from where this cursor stands, by the admission
    /// it carries, with nothing recorded: the start of the frame [`Self::read_frame`] reads. Not generic
    /// over anything a decode reads, so it is one function, out of line, for
    /// every codec, as `Self::end_frame` is (docs/adr/0138).
    #[inline(never)]
    fn begin_frame(&self) -> SceReader<'a> {
        SceReader {
            place: self.part(self.rest),
            fault: None,
            over: false,
        }
    }

    /// The verdict of the frame `reader` read from where this cursor stands,
    /// and the cursor moved past it where it was read whole
    /// ([`Self::read_frame`]), holding the entry the frame's admission refused
    /// where it refused one ([`Self::refused`]). Not generic over anything a decode reads, so it
    /// is one function, out of line, for every codec (docs/adr/0137).
    #[inline(never)]
    fn end_frame(&mut self, reader: &SceReader<'a>) -> Result<(), CodecError> {
        self.refused = reader.place.refused;
        if let Some(refused) = reader.fault {
            return Err(refused);
        }
        // The reader was begun over this cursor's unread bytes
        // (`Self::begin_frame`), and a reader that refused nothing holds a
        // suffix of what it was begun over: what it left unread is what this
        // cursor leaves, with no position counted and no length tested again
        // (docs/adr/0143).
        self.rest = reader.place.rest;
        if reader.over {
            Err(CodecError::CapacityExceeded)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_consume_the_bytes_they_return() {
        let bytes = [1u8, 2, 3, 4, 5, 6];
        let mut r = SceReader::new(&bytes);
        assert_eq!(r.take_array::<2>(), &[1, 2]);
        assert_eq!(r.peek_u8(), 3);
        assert_eq!(r.take_slice(3), &[3, 4, 5]);
        assert_eq!(r.position(), 5);
        assert_eq!(r.remaining(), 1);
        assert_eq!(r.rest(), &[6]);
        assert_eq!(r.take_rest(), &[6]);
        assert_eq!(r.remaining(), 0);
        assert!(r.clean());
        assert_eq!(r.verdict(), Ok(()));
    }

    #[test]
    fn a_read_past_the_end_records_need_more_bytes_and_reads_zero() {
        let bytes = [7u8];
        let mut r = SceReader::new(&bytes);
        assert_eq!(r.take_array::<2>(), &[0, 0]);
        assert!(r.failed());
        assert_eq!(r.verdict(), Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn the_first_refusal_is_the_frames() {
        let bytes = [0xFFu8, 0xFF, 0x7F, 9];
        let mut r = SceReader::new(&bytes);
        // A ZInt of 0x1FFFFF is past a 16-bit width.
        assert_eq!(r.read_vle_u16(), 0);
        r.fail(CodecError::TooManyElements);
        r.settle::<u8>(Err(CodecError::InvalidUtf8));
        assert_eq!(r.verdict(), Err(CodecError::VleWidthOverflow));
    }

    #[test]
    fn every_read_after_a_refusal_is_a_no_op_that_reads_zero() {
        let bytes = [1u8, 2, 3, 4];
        let mut r = SceReader::new(&bytes);
        r.fail(CodecError::UndeclaredEnumValue);
        assert_eq!(r.remaining(), 0);
        assert_eq!(r.rest(), &[] as &[u8]);
        assert_eq!(r.take_array::<3>(), &[0, 0, 0]);
        assert_eq!(r.take_slice(1), &[] as &[u8]);
        assert_eq!(r.peek_u8(), 0);
        assert_eq!(r.read_vle_u64(), 0);
        assert_eq!(r.peek_at_least::<2>(), &[0, 0]);
        r.advance(1);
        assert_eq!(r.verdict(), Err(CodecError::UndeclaredEnumValue));
    }

    #[test]
    fn a_rewind_after_a_refusal_does_not_bring_the_bytes_back() {
        let bytes = [1u8, 2, 3];
        let mut r = SceReader::new(&bytes);
        let at = r.mark();
        assert_eq!(r.take_array::<1>(), &[1]);
        r.rewind(at);
        assert_eq!(r.take_array::<1>(), &[1]);
        r.fail(CodecError::NeedMoreBytes);
        r.rewind(at);
        assert_eq!(r.remaining(), 0);
        assert_eq!(r.take_array::<1>(), &[0]);
    }

    #[test]
    fn a_capacity_is_noted_and_answered_only_where_nothing_was_refused() {
        let bytes = [5u8, 6];
        let mut r = SceReader::new(&bytes);
        assert_eq!(r.hold::<u8>(Err(CodecError::CapacityExceeded)), 0);
        assert!(!r.failed());
        assert!(r.exceeded());
        assert!(!r.clean());
        // The reads go on past a capacity.
        assert_eq!(r.take_array::<2>(), &[5, 6]);
        assert_eq!(r.verdict(), Err(CodecError::CapacityExceeded));
        r.fail(CodecError::LengthOutOfRange);
        assert_eq!(r.verdict(), Err(CodecError::LengthOutOfRange));
    }

    /// A required value is itself, and one not there is its refusal recorded in
    /// the reader and nothing in its place, whatever was refused before it
    /// (docs/adr/0128, amendment of 2026-12-26).
    ///
    /// Turns red where `require` records a refusal of a value that is there,
    /// records none of one that is not, or puts a refusal in place of the
    /// frame's first.
    #[test]
    fn a_required_value_is_itself_and_one_not_there_is_the_refusal_recorded() {
        let bytes = [1u8, 2];
        let mut r = SceReader::new(&bytes);
        assert_eq!(
            r.require(Some(&bytes[1..]), CodecError::TooManyElements),
            Some(&[2u8][..])
        );
        assert!(r.clean());
        assert_eq!(r.remaining(), 2);
        assert_eq!(r.require(None::<&[u8]>, CodecError::TooManyElements), None);
        assert_eq!(r.remaining(), 0);
        assert_eq!(r.verdict(), Err(CodecError::TooManyElements));
        assert_eq!(r.require(None::<u8>, CodecError::PresentIfMismatch), None);
        assert_eq!(r.require(Some(7u8), CodecError::PresentIfMismatch), Some(7));
        assert_eq!(r.verdict(), Err(CodecError::TooManyElements));
    }

    #[test]
    fn a_settled_step_is_its_value_or_the_zero_of_its_type() {
        let mut r = SceReader::new(&[]);
        assert_eq!(r.settle(Ok::<u16, CodecError>(9)), 9);
        assert!(r.clean());
        assert_eq!(
            r.settle_with(|_| Err::<u16, CodecError>(CodecError::InvalidUtf8)),
            0
        );
        assert_eq!(r.verdict(), Err(CodecError::InvalidUtf8));
    }

    #[test]
    fn a_frame_within_a_length_reads_its_bytes_and_shares_the_verdict() {
        let bytes = [1u8, 2, 3, 4];
        let mut r = SceReader::new(&bytes);
        let inner = r.within(2, |inner| {
            let head = inner.take_array::<1>()[0];
            (head, inner.remaining())
        });
        assert_eq!(inner, (1, 1));
        assert_eq!(r.position(), 2);
        // A body that reads past its length refuses the frame.
        r.within(1, |inner| {
            inner.take_array::<2>();
        });
        assert_eq!(r.verdict(), Err(CodecError::NeedMoreBytes));
        // A length past the input reads nothing and refuses with the first.
        let mut short = SceReader::new(&bytes);
        let read = short.within(9, |inner| inner.take_array::<1>()[0]);
        assert_eq!(read, 0);
        assert_eq!(short.verdict(), Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn a_frame_within_a_length_shares_its_capacity_and_starts_failed_after_a_refusal() {
        let bytes = [1u8, 2, 3, 4];
        // A value past a capacity inside the length is the outer frame's, and
        // the reads go on.
        let mut r = SceReader::new(&bytes);
        let head = r.within(2, |inner| {
            inner.note_capacity();
            inner.take_array::<1>()[0]
        });
        assert_eq!(head, 1);
        assert_eq!(r.position(), 2);
        assert!(r.exceeded() && !r.failed());
        assert_eq!(r.verdict(), Err(CodecError::CapacityExceeded));
        // After a refusal the inner frame starts with it: it has nothing to
        // read, reads zeros, and the outer verdict stays the first refusal.
        let mut failed = SceReader::new(&bytes);
        failed.fail(CodecError::InvalidUtf8);
        let seen = failed.within(2, |inner| {
            (
                inner.failed(),
                inner.remaining(),
                inner.take_array::<1>()[0],
            )
        });
        assert_eq!(seen, (true, 0, 0));
        assert_eq!(failed.verdict(), Err(CodecError::InvalidUtf8));
    }

    #[test]
    fn a_vle_reads_as_the_cursor_reads_it() {
        let bytes = [0x80u8, 0x01, 0x05];
        let mut r = SceReader::new(&bytes);
        assert_eq!(r.read_vle_u16(), 128);
        assert_eq!(r.read_vle_u32(), 5);
        assert!(r.clean());
        // A chain the input ends inside.
        let mut cut = SceReader::new(&[0x80u8]);
        assert_eq!(cut.read_vle_u64(), 0);
        assert_eq!(cut.verdict(), Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn the_reader_and_the_cursor_read_every_quic_varint_alike() {
        // Each length of RFC 9000 Appendix A.1, a padded one and a value past
        // the narrow widths, cut at every byte, at every width: the reader's
        // value and verdict are the cursor's, held in place or called.
        let integers: [&[u8]; 6] = [
            &[0x25],
            &[0x40, 0x25],
            &[0x7B, 0xBD],
            &[0x9D, 0x7F, 0x3E, 0x7D],
            &[0xC2, 0x19, 0x7C, 0x5E, 0xFF, 0x14, 0xE8, 0x8C],
            &[0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00],
        ];
        for integer in integers {
            for cut in 0..=integer.len() {
                let bytes = &integer[..cut];
                for bits in [8u32, 16, 32, 64] {
                    let mut cursor = SceCursor::new(bytes);
                    let expected = match bits {
                        8 => cursor.read_quic_varint_u8().map(u64::from),
                        16 => cursor.read_quic_varint_u16().map(u64::from),
                        32 => cursor.read_quic_varint_u32().map(u64::from),
                        _ => cursor.read_quic_varint_u64(),
                    };
                    let (mut called, mut held) = (SceReader::new(bytes), SceReader::new(bytes));
                    let (by_call, in_place) = match bits {
                        8 => (
                            u64::from(called.read_quic_varint_u8()),
                            u64::from(held.read_quic_varint_u8_inline()),
                        ),
                        16 => (
                            u64::from(called.read_quic_varint_u16()),
                            u64::from(held.read_quic_varint_u16_inline()),
                        ),
                        32 => (
                            u64::from(called.read_quic_varint_u32()),
                            u64::from(held.read_quic_varint_u32_inline()),
                        ),
                        _ => (
                            called.read_quic_varint_u64(),
                            held.read_quic_varint_u64_inline(),
                        ),
                    };
                    for (value, r) in [(by_call, &called), (in_place, &held)] {
                        match expected {
                            Ok(v) => {
                                assert_eq!(
                                    (value, r.verdict()),
                                    (v, Ok(())),
                                    "{bytes:?} at {bits}"
                                );
                                assert_eq!(r.position(), bytes.len() - cursor.remaining());
                            }
                            Err(e) => {
                                assert_eq!(
                                    (value, r.verdict()),
                                    (0, Err(e)),
                                    "{bytes:?} at {bits}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_reader_and_the_cursor_read_every_zint_alike() {
        // Every length of chain, cut at every byte, at every width: the reader's
        // verdict and value are the cursor's, since both run one body.
        let chains: [&[u8]; 6] = [
            &[0x05],
            &[0x80, 0x01],
            &[0xFF, 0xFF, 0x03],
            &[0xFF, 0xFF, 0xFF, 0x0F],
            &[0xFF; 9],
            &[0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00],
        ];
        for chain in chains {
            for cut in 0..=chain.len() {
                let bytes = &chain[..cut];
                for bits in [16u32, 32, 64] {
                    let mut cursor = SceCursor::new(bytes);
                    let expected = match bits {
                        16 => cursor.read_vle_u16().map(u64::from),
                        32 => cursor.read_vle_u32().map(u64::from),
                        _ => cursor.read_vle_u64(),
                    };
                    let mut r = SceReader::new(bytes);
                    let value = match bits {
                        16 => u64::from(r.read_vle_u16()),
                        32 => u64::from(r.read_vle_u32()),
                        _ => r.read_vle_u64(),
                    };
                    match expected {
                        Ok(v) => {
                            assert_eq!((value, r.verdict()), (v, Ok(())), "{bytes:?} at {bits}");
                            assert_eq!(r.position(), bytes.len() - cursor.remaining());
                        }
                        Err(e) => {
                            assert_eq!((value, r.verdict()), (0, Err(e)), "{bytes:?} at {bits}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_zint_read_in_place_reads_as_its_call_reads_it() {
        // The reads a body on the build's hot path holds in place run the
        // reader's one decode, so they answer what the reads every other body
        // calls answer: the value, the verdict and the bytes consumed, at every
        // length of chain, cut at every byte, at every width (docs/adr/0140).
        let chains: [&[u8]; 6] = [
            &[0x05],
            &[0x80, 0x01],
            &[0xFF, 0xFF, 0x03],
            &[0xFF, 0xFF, 0xFF, 0x0F],
            &[0xFF; 9],
            &[0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00],
        ];
        for chain in chains {
            for cut in 0..=chain.len() {
                let bytes = &chain[..cut];
                for bits in [16u32, 32, 64] {
                    let mut called = SceReader::new(bytes);
                    let mut held = SceReader::new(bytes);
                    let (by_call, in_place) = match bits {
                        16 => (
                            u64::from(called.read_vle_u16()),
                            u64::from(held.read_vle_u16_inline()),
                        ),
                        32 => (
                            u64::from(called.read_vle_u32()),
                            u64::from(held.read_vle_u32_inline()),
                        ),
                        _ => (called.read_vle_u64(), held.read_vle_u64_inline()),
                    };
                    assert_eq!(
                        (in_place, held.verdict(), held.position()),
                        (by_call, called.verdict(), called.position()),
                        "{bytes:?} at {bits}"
                    );
                }
                // The cursor's read held in place answers what its call does,
                // from where it stands: the value or the refusal, and where it
                // is left, a byte after the ZInt still to come.
                let followed = [bytes, &[0x2A]].concat();
                for input in [bytes, &followed[..]] {
                    let mut called = SceCursor::new(input);
                    let mut held = SceCursor::new(input);
                    let by_call = called.read_vle_u64();
                    assert_eq!(
                        (held.read_vle_u64_inline(), held.remaining()),
                        (by_call, called.remaining()),
                        "{input:?} by a cursor"
                    );
                }
            }
        }
    }

    #[test]
    fn a_cursor_moves_past_a_frame_read_whole_and_stays_on_a_refusal() {
        let bytes = [1u8, 2, 3];
        let mut cursor = SceCursor::new(&bytes);
        assert_eq!(
            cursor.read_frame(|r| {
                r.take_array::<2>();
            }),
            Ok(())
        );
        assert_eq!(cursor.remaining(), 1);
        assert_eq!(
            cursor.read_frame(|r| {
                r.take_array::<2>();
            }),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(cursor.remaining(), 1, "a refused frame leaves the cursor");
        assert_eq!(
            cursor.read_frame(|r| {
                r.take_array::<1>();
                r.note_capacity();
            }),
            Err(CodecError::CapacityExceeded)
        );
        assert_eq!(
            cursor.remaining(),
            0,
            "a frame past a capacity is read whole"
        );
    }

    #[test]
    fn a_frame_answers_the_value_its_read_returns_under_the_verdict() {
        let bytes = [4u8, 5, 6];
        let mut cursor = SceCursor::new(&bytes);
        assert_eq!(cursor.read_frame(|r| r.take_array::<2>()[1]), Ok(5));
        assert_eq!(cursor.remaining(), 1);
        // A refused frame answers its refusal, not the zeros its read returned,
        // and leaves the cursor where it was.
        assert_eq!(
            cursor.read_frame(|r| r.take_array::<2>()[0]),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(cursor.remaining(), 1);
        // A frame past a capacity answers the capacity and is read whole.
        assert_eq!(
            cursor.read_frame(|r| {
                r.note_capacity();
                r.take_array::<1>()[0]
            }),
            Err(CodecError::CapacityExceeded)
        );
        assert_eq!(cursor.remaining(), 0);
    }

    #[test]
    fn a_held_value_past_its_capacity_is_noted_and_any_other_refusal_recorded() {
        let mut r = SceReader::new(&[]);
        assert_eq!(r.hold::<u8>(Err(CodecError::CapacityExceeded)), 0);
        assert!(r.exceeded() && !r.failed());
        assert_eq!(r.hold::<u8>(Err(CodecError::InvalidUtf8)), 0);
        assert!(r.failed());
        assert_eq!(r.hold(Ok::<u8, CodecError>(3)), 3);
        assert_eq!(r.verdict(), Err(CodecError::InvalidUtf8));
    }
    /// The out-of-line ZInt reads a frame's fields make: a count of calls,
    /// not of instructions (`crate::calls`). The fields are those a message's
    /// header holds, three ZInts of one byte, one of two and one of three, read
    /// by the frame reader's reads, by its reads held in place, by the cursor's
    /// and by the cursor's one held in place.
    ///
    /// Turns red where a field nobody named hot answers a ZInt in place
    /// (`SceCursor::read_vle_inner` or `SceReader::read_vle_inner` holding the
    /// short answer), where a read held in place calls for a ZInt of one or
    /// two bytes, where the fast form decodes one, or where one of three bytes
    /// is read with no call of the cursor's one read, the program's one copy
    /// of the decode.
    #[test]
    fn a_frames_zints_call_the_out_of_line_reads_this_many_times() {
        use crate::calls::{take, Body};
        const FIELDS: &[u8] = &[0x05, 0x81, 0x01, 0x7F, 0xFF, 0xFF, 0x03, 0x01];
        // The reads out of line, each reader's shared one and its long one.
        let counted = |calls: crate::calls::Calls| {
            [
                Body::ReaderZintShared,
                Body::ReaderZint,
                Body::CursorZintShared,
                Body::CursorZint,
            ]
            .map(|body| calls.of(body))
        };
        let _ = take();
        let mut r = SceReader::new(FIELDS);
        let read = (
            r.read_vle_u32(),
            r.read_vle_u32(),
            r.read_vle_u16(),
            r.read_vle_u32(),
            r.read_vle_u64(),
        );
        assert_eq!(read, (5, 0x81, 0x7F, 0xFFFF, 1));
        assert_eq!(r.verdict(), Ok(()));
        // The frame reader's reads: in the fast form every field is one call,
        // which answers a ZInt of one or two bytes, and the three-byte one goes
        // on to the reader's long read and the cursor's; in the small form
        // every ZInt calls both long reads.
        let want = if FOR_SIZE { [0, 5, 0, 5] } else { [5, 1, 0, 1] };
        assert_eq!(counted(take()), want);
        let mut r = SceReader::new(FIELDS);
        let read = (
            r.read_vle_u32_inline(),
            r.read_vle_u32_inline(),
            r.read_vle_u16_inline(),
            r.read_vle_u32_inline(),
            r.read_vle_u64_inline(),
        );
        assert_eq!(read, (5, 0x81, 0x7F, 0xFFFF, 1));
        // The reads held in place answer a short ZInt with no call in either
        // form.
        assert_eq!(counted(take()), [0, 1, 0, 1]);
        let mut c = SceCursor::new(FIELDS);
        let read = (
            c.read_vle_u32(),
            c.read_vle_u32(),
            c.read_vle_u16(),
            c.read_vle_u32(),
            c.read_vle_u64(),
        );
        assert_eq!(read, (Ok(5), Ok(0x81), Ok(0x7F), Ok(0xFFFF), Ok(1)));
        // The cursor's reads: in the fast form every field is one call, and
        // only the three-byte ZInt goes on to the decode; in the small form
        // every ZInt calls the decode.
        let want = if FOR_SIZE { [0, 0, 0, 5] } else { [0, 0, 5, 1] };
        assert_eq!(counted(take()), want);
        let mut c = SceCursor::new(FIELDS);
        let read = [(); 5].map(|()| c.read_vle_u64_inline());
        assert_eq!(read, [Ok(5), Ok(0x81), Ok(0x7F), Ok(0xFFFF), Ok(1)]);
        // Held in place, a short ZInt is no call in either form, and a longer
        // one is one call of the decode and none of the shared read.
        assert_eq!(counted(take()), [0, 0, 0, 1]);
    }

    /// The element of a list that ends before a byte it names no arm for, by
    /// hand: a byte below 8 begins an entry of two bytes, one from 0x18 up is
    /// refused by the rule of ordinal 2, and any other is no tag of it.
    fn element(r: &mut SceReader<'_>) -> u8 {
        match r.peek_u8() {
            0..=7 => r.take_array::<2>()[1],
            0x18.. => {
                r.refuse_tag(2);
                0
            }
            _ => {
                r.fail(CodecError::TagUnmatched);
                0
            }
        }
    }

    /// docs/adr/0100 §5.1: the list reads entries while the element names
    /// their tag and ends before the first byte it does not, which it leaves
    /// unread. Turns red where `end_entry` reads `TagUnmatched` as a refusal.
    #[test]
    fn a_list_ends_before_a_byte_its_element_names_no_arm_for() {
        let bytes = [1u8, 10, 2, 20, 0x09, 0x55];
        let mut r = SceReader::new(&bytes);
        let mut held = [0u8; 4];
        let mut n = 0;
        while let Some(entry) = r.unmatched_entry(false, element) {
            held[n] = entry;
            n += 1;
        }
        assert_eq!(
            (&held[..n], r.position(), r.verdict()),
            (&[10u8, 20][..], 4, Ok(()))
        );
        assert_eq!(r.rest(), &[0x09, 0x55]);
        // A frame that ends after an entry ends the list there.
        let mut whole = SceReader::new(&bytes[..4]);
        while whole.unmatched_entry(false, element).is_some() {}
        assert_eq!((whole.position(), whole.verdict()), (4, Ok(())));
    }

    /// docs/adr/0100 §5.1: a byte a refusal of the element covers refuses the
    /// frame, whatever the count, and the rule is the frame's to answer. Turns
    /// red where `end_entry` ends the list on `TagRefused`, or leaves the rule
    /// in the entry's reader.
    #[test]
    fn a_byte_the_element_refuses_refuses_the_frame() {
        let bytes = [1u8, 10, 0x19, 0];
        for past in [false, true] {
            let mut r = SceReader::new(&bytes);
            assert_eq!(r.unmatched_entry(false, element), Some(10));
            assert_eq!(r.unmatched_entry(past, element), None);
            assert_eq!(
                (r.verdict(), r.refused_rule()),
                (Err(CodecError::TagRefused), Some(2)),
                "past {past}"
            );
        }
    }

    /// docs/adr/0100 §2.2: the rule that refused a tag is answered where the
    /// frame was read from, through a body read within a length and the frame
    /// of a cursor, and only for a frame whose first refusal it is.
    ///
    /// Turns red where `SceReader::refuse_tag` or `SceCursor::refuse_tag` keeps
    /// no ordinal, or keeps one for a frame refused before; where
    /// `end_within` or `end_frame` drops it; or where a later frame of the
    /// cursor answers an earlier one's.
    #[test]
    fn the_rule_that_refused_a_tag_is_answered_where_the_frame_was_read_from() {
        let mut r = SceReader::new(&[0x19u8, 0]);
        assert_eq!((r.within(2usize, element), r.position()), (0, 2));
        assert_eq!(
            (r.verdict(), r.refused_rule(), r.refused()),
            (Err(CodecError::TagRefused), Some(2), None)
        );
        // A frame refused before keeps its refusal, and answers no rule.
        let mut r = SceReader::new(&[]);
        r.take_array::<1>();
        r.refuse_tag(3);
        assert_eq!(
            (r.verdict(), r.refused_rule()),
            (Err(CodecError::NeedMoreBytes), None)
        );
        let mut cursor = SceCursor::new(&[0x19u8, 0]);
        assert_eq!(cursor.refused_rule(), None);
        assert_eq!(cursor.read_frame(element), Err(CodecError::TagRefused));
        assert_eq!((cursor.refused_rule(), cursor.refused()), (Some(2), None));
        assert_eq!(
            cursor.read_frame(|r| r.take_array::<3>()[0]),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(cursor.refused_rule(), None);
        // A dispatch, which reads no frame, answers it from the cursor.
        assert_eq!(cursor.refuse_tag(1), CodecError::TagRefused);
        assert_eq!((cursor.refused_rule(), cursor.remaining()), (Some(1), 2));
    }

    /// docs/adr/0100 §5.1: past `max-count`, an entry an arm names is
    /// refused with `TooManyElements` before it is held, and a byte no arm
    /// names still ends the list. Turns red where `end_entry` ignores `past`.
    #[test]
    fn past_its_bound_the_list_refuses_an_entry_and_still_ends_on_an_unmatched_byte() {
        let bytes = [1u8, 10, 2, 20];
        let mut r = SceReader::new(&bytes);
        assert_eq!(r.unmatched_entry(false, element), Some(10));
        assert_eq!(r.unmatched_entry(true, element), None);
        assert_eq!(r.verdict(), Err(CodecError::TooManyElements));
        let ends = [1u8, 10, 0x09];
        let mut r = SceReader::new(&ends);
        assert_eq!(r.unmatched_entry(false, element), Some(10));
        assert_eq!(r.unmatched_entry(true, element), None);
        assert_eq!((r.position(), r.verdict()), (2, Ok(())));
    }

    /// An entry the frame ends inside is the frame's refusal, as any read's is.
    #[test]
    fn an_entry_cut_short_is_the_frames_refusal() {
        let bytes = [1u8, 10, 3];
        let mut r = SceReader::new(&bytes);
        assert_eq!(r.unmatched_entry(false, element), Some(10));
        assert_eq!(r.unmatched_entry(false, element), None);
        assert_eq!(r.verdict(), Err(CodecError::NeedMoreBytes));
        assert_eq!(
            r.unmatched_entry(false, element),
            None,
            "a failed frame reads no entry"
        );
    }

    #[test]
    fn a_negative_length_is_out_of_range_and_reads_nothing() {
        let bytes = [1u8, 2, 3];
        let mut r = SceReader::new(&bytes);
        let read = r.within(-1i8, |inner| inner.take_array::<1>()[0]);
        assert_eq!(read, 0);
        assert_eq!(r.verdict(), Err(CodecError::LengthOutOfRange));
    }

    #[test]
    fn a_length_is_read_whole_whatever_its_type() {
        let bytes = [7u8, 8, 9];
        for n in [2u64.byte_count(), 2u8.byte_count(), 2i64.byte_count()] {
            let mut r = SceReader::new(&bytes);
            let head = r.within(n.unwrap(), |inner| inner.take_array::<2>()[1]);
            assert_eq!((head, r.position(), r.verdict()), (8, 2, Ok(())));
        }
    }
}
