// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The crossing read: a frame of a variant's arm that a build leaves out, read
//! past by its framing alone (docs/adr/0072, amendment of 2026-12-15).
//!
//! A build without an arm's feature holds none of the arm's codec, so it cannot
//! read the arm's body. Where the document says the build crosses the arm
//! (`unbuilt="cross"`), the decode reads past the body by what makes its
//! length: the numbers a gate, a length, a count, a tag or the end of a chain
//! reads, kept, and every other value skipped by its width. The body is handed
//! over as its bytes ([`Crossed`]), and the frames after it are read as usual.
//!
//! What to read is data: a program of 64-bit words, which `sce-build`'s
//! `forge::cross_plan` prints from the same codec model the full read is
//! printed from, one routine per codec the crossing reaches, shared by every arm
//! and every crossing of one generated unit. This module is its one interpreter,
//! [`cross`]: the crossing of a program links it once, and no code of the
//! codecs it crosses.
//!
//! The same program is also lowered to printed code (docs/adr/0072, amendment
//! of 2026-12-15, section H): `sce-build`'s `forge::cross_print` specializes
//! this interpreter to one program, one function per routine, each instruction
//! a call of the step it is here ([`take`], [`pick`], [`fixed`], [`skip`],
//! [`list`], [`chain`], [`unnamed`] and the reader's own reads), and the
//! decode holds what it read past by [`hold`]. The steps are one code, which
//! the interpreter calls with the operands it reads off the words and a printed
//! routine with the operands the generator read off them, so the two lowerings
//! consume the same bytes and refuse alike.
//!
//! It judges nothing but what keeps it from the end of the body: a frame shorter
//! than what it says (`NeedMoreBytes`), a length no input holds
//! (`LengthOutOfRange`), a tag
//! no arm of a variant inside the body names (`UndeclaredEnumValue`), and a
//! list or a chain whose entry takes no byte where the frame decides its end
//! (`TooManyElements`). Bounds, fixed values, enums, texts, admissions and
//! depths are the full read's to judge: for every frame a build that reads the
//! arm accepts, the crossing consumes the same bytes, and it crosses content
//! such a build refuses.
//!
//! # The program
//!
//! A codec's routine is a run of instructions ending with `END`. Each starts
//! with a word whose low byte is its operation and whose next byte is the count
//! of the clauses of its gate, which follow it, two words each; the instruction
//! runs where one clause holds, or where it has none. A clause holds where the
//! bits `mask` of slot `slot` are not all zero, or, where `set` is 0, where they
//! are. A routine reads into sixteen slots of its own, the inputs its caller
//! hands it first.
//!
//! | op | word 0 above the clause count | then |
//! |---|---|---|
//! | 0 `END` | | |
//! | 1 `TAKE` | | count of bytes |
//! | 2 `PICK` | slot, order, bytes, shift | offset from the routine's start, mask |
//! | 3 `WORD` | slot, order, bytes | |
//! | 4 `ZINT` | slot | |
//! | 5 `QUIC` | slot | |
//! | 6 `SKIP` | slot, shift | mask, signed addend |
//! | 7 `REST` | | |
//! | 8 `CALL` | inputs | routine, inputs |
//! | 9 `LIST` | inputs, counted, slot, shift | routine, mask, inputs |
//! | 10 `CHAIN` | inputs, by flag, watches, by id | routine, end, end mask, id, id mask, watches, inputs |
//! | 11 `VARIANT` | peek, arms, otherwise | tag, tag mask, arms, otherwise |
//!
//! Each field of word 0 is a byte, from bit 16 up, in the order the table names
//! them; a slot of 255 keeps nothing. An order is 0 for big-endian, 1 for
//! little-endian. A word that names bits of a slot holds the slot in its low
//! byte and the shift in the next. An input is two words: its kind (0 bits of a
//! slot, 1 a constant, 2 whether the entry before in a chain had the given
//! identifier) in the low byte of the first, with the slot and shift above it,
//! and the mask, the constant or the identifier in the second. A watch is the
//! identifier and the slot set to 1 when an entry of the chain has it. An arm is
//! its tag, its routine, its count of inputs and its inputs; the otherwise arm
//! is its routine, count and inputs.

use crate::bounded::{Bounded, Bytes};
use crate::codec::CodecError;
use crate::reader::SceReader;
use crate::storage::{HeldBytes, HoldsStaticBytes, StoresBytes};
use crate::table::FrameBytes;

/// The slots a routine reads into, its inputs first.
pub const SLOTS: usize = 16;

/// The slot of an instruction that keeps nothing.
const NONE: usize = 0xFF;

const END: u64 = 0;
const TAKE: u64 = 1;
const PICK: u64 = 2;
const WORD: u64 = 3;
const ZINT: u64 = 4;
const QUIC: u64 = 5;
const SKIP: u64 = 6;
const REST: u64 = 7;
const CALL: u64 = 8;
const LIST: u64 = 9;
const CHAIN: u64 = 10;
const VARIANT: u64 = 11;

/// An input bound to bits of a slot.
const INPUT_BITS: u64 = 0;
/// An input of a constant.
const INPUT_CONSTANT: u64 = 1;
/// An input that says whether the entry before in a chain had an identifier.
const INPUT_FOLLOWS: u64 = 2;

/// The arm of a variant a build crossed: the tag its frame named and the bytes
/// of its body as the frame holds them, the peeked byte among them where the
/// variant peeks (docs/adr/0072, amendment of 2026-12-15).
///
/// A decode makes one, and so does the `Default` of a variant whose default arm
/// the build crosses; the encode writes the bytes as they are. Two are equal
/// where their tags and their bytes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Crossed<T, B> {
    tag: T,
    body: B,
}

impl<T: Copy, B> Crossed<T, B> {
    /// The crossed arm of `tag` whose body is `body`: what a generated decode
    /// makes of the bytes the crossing read past, and its `Default` of the
    /// least frame of the arm. A value made otherwise holds bytes no read
    /// promised are a frame.
    #[doc(hidden)]
    pub const fn read(tag: T, body: B) -> Self {
        Self { tag, body }
    }

    /// The tag the frame named.
    pub const fn tag(&self) -> T {
        self.tag
    }

    /// The bytes of the body.
    pub const fn body(&self) -> &B {
        &self.body
    }

    /// The same arm, its body held as `f` makes it: how an owned form takes
    /// the bytes a view of the frame holds.
    pub fn map<C>(self, f: impl FnOnce(B) -> C) -> Crossed<T, C> {
        Crossed {
            tag: self.tag,
            body: f(self.body),
        }
    }
}

impl<T: Copy, B: HeldBytes, const MAX: usize, const MIN: usize> Crossed<T, Bounded<B, MAX, MIN>> {
    /// The bytes of the body.
    pub fn bytes(&self) -> &[u8] {
        self.body.inner().held_bytes()
    }

    /// The same arm, its bytes lent: what a form of the value that holds it
    /// hands the encode, which writes them as they are.
    pub fn lend(&self) -> Crossed<T, Bytes<'_, MAX, MIN>> {
        Crossed {
            tag: self.tag,
            body: self.body.as_bytes(),
        }
    }
}

impl<'f, T: Copy, const MAX: usize, const MIN: usize> Crossed<T, Bytes<'f, MAX, MIN>> {
    /// The same arm as the profile `S` holds the bytes `Tag` of a frame of the
    /// lifetime `'f`: where an owned value keeps what a read lent it.
    pub fn store<S, Tag>(self) -> Result<Crossed<T, Bounded<S::Bytes, MAX, MIN>>, CodecError>
    where
        S: StoresBytes<'f, Tag>,
    {
        Ok(Crossed {
            tag: self.tag,
            body: self.body.store::<S, Tag>()?,
        })
    }
}

/// The arm of `tag` a build crosses, read from `r` by the routine at `at` of
/// `program`: its bytes, lent from the frame, at most `MAX` of them. A body
/// of more is refused as a length out of range, and where the reader refused
/// the frame the arm holds no byte, the verdict the reader's.
#[inline(never)]
pub fn read<'a, T: Copy + Default, const MAX: usize>(
    r: &mut SceReader<'a>,
    program: &[u64],
    at: usize,
    tag: T,
) -> Crossed<T, Bytes<'a, MAX>> {
    let body = crossed(r, program, at, &[]);
    held(r, tag, body)
}

/// The arm of `tag` a build crosses, read from `r` by `body`, the printed
/// routine of the arm's body (`sce-build`'s `forge::cross_print`): its bytes,
/// lent from the frame, at most `MAX` of them, as [`read`] answers them.
#[inline(never)]
pub fn hold<'a, T: Copy + Default, const MAX: usize>(
    r: &mut SceReader<'a>,
    tag: T,
    body: fn(&mut SceReader<'a>),
) -> Crossed<T, Bytes<'a, MAX>> {
    let from = r.mark();
    body(r);
    let bytes = r.since(from);
    held(r, tag, bytes)
}

/// The arm of `tag` whose body is `body`, the bytes a crossing read past:
/// refused as a length out of range past `MAX`, and no byte where the reader
/// refused the frame.
fn held<'a, T: Copy + Default, const MAX: usize>(
    r: &mut SceReader<'a>,
    tag: T,
    body: &'a [u8],
) -> Crossed<T, Bytes<'a, MAX>> {
    let body = r.settle(Bounded::new(FrameBytes::new(body)).ok_or(CodecError::LengthOutOfRange));
    Crossed { tag, body }
}

/// The arm of `tag` whose body is `frame`, lent: what a value made by
/// default holds where it starts at an arm the build crosses, `frame` the
/// least frame of the arm's body, which the generator prints. A frame past
/// `MAX` is none the generator prints, and is held as no byte.
pub fn lent<'f, T: Copy, const MAX: usize>(tag: T, frame: &'f [u8]) -> Crossed<T, Bytes<'f, MAX>> {
    Crossed {
        tag,
        body: Bounded::new(FrameBytes::new(frame)).unwrap_or_default(),
    }
}

/// [`lent`], held as the profile `S` holds the bytes `Tag`. The least frame
/// of a crossed body is one the build accepts, so it is within the most bytes
/// a profile that holds the variant holds; a profile that refuses it holds no
/// byte.
pub fn least<S, Tag, T: Copy + Default, const MAX: usize>(
    tag: T,
    frame: &'static [u8],
) -> Crossed<T, Bounded<S::Bytes, MAX>>
where
    S: HoldsStaticBytes<Tag>,
{
    Crossed {
        tag,
        body: lent::<T, MAX>(tag, frame)
            .body
            .store_static::<S, Tag>()
            .unwrap_or_default(),
    }
}

/// Read past the body the routine at `at` of `program` crosses, its inputs
/// `inputs`, and answer its bytes: empty where the reader refused the frame,
/// whose verdict the reader holds.
#[inline(never)]
pub fn crossed<'a>(r: &mut SceReader<'a>, program: &[u64], at: usize, inputs: &[u64]) -> &'a [u8] {
    let from = r.mark();
    cross(r, program, at, inputs);
    r.since(from)
}

/// Read past the body the routine at `at` of `program` crosses, its inputs
/// `inputs`, recording in `r` what keeps it from the body's end.
pub fn cross(r: &mut SceReader<'_>, program: &[u64], at: usize, inputs: &[u64]) {
    let mut slots = [0u64; SLOTS];
    for (slot, value) in slots.iter_mut().zip(inputs) {
        *slot = *value;
    }
    run(r, program, at, &mut slots);
}

/// `TAKE`: consume `n` bytes, a count no `usize` holds refused as a length
/// out of range.
pub fn take(r: &mut SceReader<'_>, n: u64) {
    match usize::try_from(n) {
        Ok(n) => r.advance(n),
        Err(_) => r.fail(CodecError::LengthOutOfRange),
    }
}

/// `PICK`: the integer of the `bytes` bytes at `at` of the routine that
/// started at the mark `start`, in `order`, and 0 where the routine has not
/// read them.
pub fn pick(r: &SceReader<'_>, start: usize, at: u64, bytes: usize, order: usize) -> u64 {
    let head = r.since(start);
    let at = usize::try_from(at).unwrap_or(usize::MAX);
    at.checked_add(bytes)
        .and_then(|end| head.get(at..end))
        .map_or(0, |b| integer(b, order))
}

/// `WORD`: the integer of the next `bytes` bytes in `order`, consumed.
pub fn fixed(r: &mut SceReader<'_>, bytes: usize, order: usize) -> u64 {
    integer(r.take_slice(bytes), order)
}

/// `SKIP`: consume `length` bytes and `addend`, a signed number in two's
/// complement, more; a sum below zero or past a `usize` refused as a length
/// out of range.
pub fn skip(r: &mut SceReader<'_>, length: u64, addend: u64) {
    match length
        .checked_add_signed(addend as i64)
        .and_then(|n| usize::try_from(n).ok())
    {
        Some(n) => r.advance(n),
        None => r.fail(CodecError::LengthOutOfRange),
    }
}

/// `LIST`: the entries `entry` reads, `count` of them or, where it is
/// `None`, as many as the frame holds. Entries of one routine and the same
/// inputs that take no byte are alike: once one takes none, every one after it
/// does, so a counted list ends there whatever its count, and a list read to
/// the frame's end is refused as too many elements.
pub fn list<'a>(
    r: &mut SceReader<'a>,
    count: Option<u64>,
    mut entry: impl FnMut(&mut SceReader<'a>),
) {
    match count {
        Some(count) => {
            for _ in 0..count {
                let before = r.position();
                entry(r);
                if r.failed() || r.position() == before {
                    return;
                }
            }
        }
        None => {
            while r.remaining() > 0 {
                let before = r.position();
                entry(r);
                if r.position() == before && !r.failed() {
                    r.fail(CodecError::TooManyElements);
                }
            }
        }
    }
}

/// `CHAIN`: the entries `entry` reads, each handed the identifier of the
/// entry before where it had one, and answering the bits its end flag holds and
/// its identifier where it has one. Where `by_flag`, the chain ends at the
/// entry whose end bits are clear; otherwise with the frame. An entry that
/// takes no byte is refused as too many elements.
pub fn chain<'a>(
    r: &mut SceReader<'a>,
    by_flag: bool,
    mut entry: impl FnMut(&mut SceReader<'a>, Option<u64>) -> (u64, Option<u64>),
) {
    let mut previous = None;
    loop {
        if !by_flag && r.remaining() == 0 {
            return;
        }
        let before = r.position();
        let (end, id) = entry(r, previous);
        if r.failed() {
            return;
        }
        if r.position() == before {
            r.fail(CodecError::TooManyElements);
            return;
        }
        if id.is_some() {
            previous = id;
        }
        if by_flag && end == 0 {
            return;
        }
    }
}

/// `VARIANT` of a tag no arm names, with no catch-all: refused as a value no
/// arm declares.
pub fn unnamed(r: &mut SceReader<'_>) {
    r.fail(CodecError::UndeclaredEnumValue);
}

/// The word at `i`, and 0, which ends a routine, past the program's end.
fn word(p: &[u64], i: usize) -> u64 {
    p.get(i).copied().unwrap_or(0)
}

/// Byte `n` of `w`, counted from the least significant.
fn byte(w: u64, n: u32) -> usize {
    ((w >> (8 * n)) & 0xFF) as usize
}

/// Slot `slot`, and 0 for a slot past the routine's.
fn slot(slots: &[u64; SLOTS], slot: usize) -> u64 {
    slots.get(slot).copied().unwrap_or(0)
}

/// The bits of a slot a word names (its low byte the slot, its next the
/// shift) under `mask`.
fn bits(slots: &[u64; SLOTS], w: u64, mask: u64) -> u64 {
    slot(slots, byte(w, 0))
        .checked_shr(byte(w, 1) as u32)
        .unwrap_or(0)
        & mask
}

/// Keep `value` in slot `at`, where the instruction keeps it.
fn keep(slots: &mut [u64; SLOTS], at: usize, value: u64) {
    if let Some(slot) = slots.get_mut(at) {
        *slot = value;
    }
}

/// Whether the gate of `clauses` clauses from `i` holds.
fn holds(p: &[u64], i: usize, clauses: usize, slots: &[u64; SLOTS]) -> bool {
    clauses == 0
        || (0..clauses).any(|c| {
            let w = word(p, i + 2 * c);
            let set = (slot(slots, byte(w, 0)) & word(p, i + 2 * c + 1)) != 0;
            set == (byte(w, 1) != 0)
        })
}

/// The integer of `bytes` in `order`: 0 big-endian, 1 little-endian.
fn integer(bytes: &[u8], order: usize) -> u64 {
    let fold = |acc: u64, b: &u8| (acc << 8) | u64::from(*b);
    if order == 1 {
        bytes.iter().rev().fold(0, fold)
    } else {
        bytes.iter().fold(0, fold)
    }
}

/// The `n` inputs from `i` as the callee's slots, with `previous` the
/// identifier of the entry before in a chain. Answers the slots and the index
/// past the inputs.
fn inputs(
    p: &[u64],
    i: usize,
    n: usize,
    slots: &[u64; SLOTS],
    previous: Option<u64>,
) -> ([u64; SLOTS], usize) {
    let mut callee = [0u64; SLOTS];
    for (k, input) in callee.iter_mut().enumerate().take(n) {
        let w = word(p, i + 2 * k);
        let second = word(p, i + 2 * k + 1);
        *input = match w & 0xFF {
            INPUT_BITS => bits(slots, w >> 8, second),
            INPUT_CONSTANT => second,
            INPUT_FOLLOWS => u64::from(previous == Some(second)),
            _ => 0,
        };
    }
    (callee, i + 2 * n)
}

/// Run the routine at `pc` over `slots`.
fn run(r: &mut SceReader<'_>, p: &[u64], mut pc: usize, slots: &mut [u64; SLOTS]) {
    let start = r.mark();
    while !r.failed() {
        let w = word(p, pc);
        let op = w & 0xFF;
        if op == END {
            return;
        }
        let clauses = byte(w, 1);
        let on = holds(p, pc + 1, clauses, slots);
        pc += 1 + 2 * clauses;
        match op {
            TAKE => {
                if on {
                    take(r, word(p, pc));
                }
                pc += 1;
            }
            PICK => {
                if on {
                    let value = pick(r, start, word(p, pc), byte(w, 4), byte(w, 3));
                    let shifted = value.checked_shr(byte(w, 5) as u32).unwrap_or(0);
                    keep(slots, byte(w, 2), shifted & word(p, pc + 1));
                }
                pc += 2;
            }
            WORD => {
                if on {
                    let value = fixed(r, byte(w, 4), byte(w, 3));
                    if byte(w, 2) != NONE {
                        keep(slots, byte(w, 2), value);
                    }
                }
            }
            ZINT | QUIC => {
                if on {
                    let value = if op == ZINT {
                        r.read_vle_u64()
                    } else {
                        r.read_quic_varint_u64()
                    };
                    if byte(w, 2) != NONE {
                        keep(slots, byte(w, 2), value);
                    }
                }
            }
            SKIP => {
                if on {
                    skip(r, bits(slots, w >> 16, word(p, pc)), word(p, pc + 1));
                }
                pc += 2;
            }
            REST => {
                if on {
                    r.take_rest();
                }
            }
            CALL => {
                let routine = usize::try_from(word(p, pc)).unwrap_or(usize::MAX);
                let (mut callee, next) = inputs(p, pc + 1, byte(w, 2), slots, None);
                if on {
                    run(r, p, routine, &mut callee);
                }
                pc = next;
            }
            LIST => {
                let routine = usize::try_from(word(p, pc)).unwrap_or(usize::MAX);
                let count = bits(slots, w >> 32, word(p, pc + 1));
                let counted = byte(w, 3) != 0;
                let (callee, next) = inputs(p, pc + 2, byte(w, 2), slots, None);
                if on {
                    list(r, counted.then_some(count), |r| {
                        let mut entry = callee;
                        run(r, p, routine, &mut entry);
                    });
                }
                pc = next;
            }
            CHAIN => {
                let routine = usize::try_from(word(p, pc)).unwrap_or(usize::MAX);
                let watches = byte(w, 4);
                let chain = Chain {
                    routine,
                    by_flag: byte(w, 3) != 0,
                    end: (word(p, pc + 1), word(p, pc + 2)),
                    id: (byte(w, 5) != 0).then(|| (word(p, pc + 3), word(p, pc + 4))),
                    watches: pc + 5,
                    count: watches,
                    inputs: pc + 5 + 2 * watches,
                    arity: byte(w, 2),
                };
                if on {
                    chain.read(r, p, slots);
                }
                pc = chain.inputs + 2 * chain.arity;
            }
            VARIANT => {
                let tag = if byte(w, 2) != 0 {
                    u64::from(r.peek_u8())
                        .checked_shr(byte(word(p, pc), 1) as u32)
                        .unwrap_or(0)
                        & word(p, pc + 1)
                } else {
                    bits(slots, word(p, pc), word(p, pc + 1))
                };
                pc += 2;
                let mut taken = false;
                for _ in 0..byte(w, 3) {
                    let value = word(p, pc);
                    let routine = usize::try_from(word(p, pc + 1)).unwrap_or(usize::MAX);
                    let arity = usize::try_from(word(p, pc + 2)).unwrap_or(0);
                    let (mut callee, next) = inputs(p, pc + 3, arity, slots, None);
                    if !taken && value == tag {
                        run(r, p, routine, &mut callee);
                        taken = true;
                    }
                    pc = next;
                }
                if byte(w, 4) != 0 {
                    let routine = usize::try_from(word(p, pc)).unwrap_or(usize::MAX);
                    let arity = usize::try_from(word(p, pc + 1)).unwrap_or(0);
                    let (mut callee, next) = inputs(p, pc + 2, arity, slots, None);
                    if !taken {
                        run(r, p, routine, &mut callee);
                        taken = true;
                    }
                    pc = next;
                }
                if !taken {
                    unnamed(r);
                }
            }
            _ => {
                r.fail(CodecError::UndeclaredEnumValue);
                return;
            }
        }
    }
}

/// A chain's instruction, its operands read off the program.
struct Chain {
    /// The routine of an entry.
    routine: usize,
    /// Whether the chain ends at the entry whose end bits are clear, rather
    /// than with its frame.
    by_flag: bool,
    /// The word naming the entry's end bits, and their mask.
    end: (u64, u64),
    /// The word naming the entry's identifier bits, and their mask.
    id: Option<(u64, u64)>,
    /// Where the watches start.
    watches: usize,
    /// How many watches there are.
    count: usize,
    /// Where the inputs start.
    inputs: usize,
    /// How many inputs an entry takes.
    arity: usize,
}

impl Chain {
    /// Read the chain's entries, setting each watch whose identifier an entry
    /// has.
    fn read(&self, r: &mut SceReader<'_>, p: &[u64], slots: &mut [u64; SLOTS]) {
        // A watch is set by the entry that has its identifier, before the
        // chain asks whether the entry read anything: where it did not, or
        // where the frame was refused, the crossing is refused and no slot is
        // read again.
        chain(r, self.by_flag, |r, previous| {
            let (mut entry, _) = inputs(p, self.inputs, self.arity, slots, previous);
            run(r, p, self.routine, &mut entry);
            let id = self.id.map(|(at, mask)| bits(&entry, at, mask));
            if let Some(id) = id {
                for k in 0..self.count {
                    if word(p, self.watches + 2 * k) == id {
                        let watch = usize::try_from(word(p, self.watches + 2 * k + 1));
                        keep(slots, watch.unwrap_or(NONE), 1);
                    }
                }
            }
            (bits(&entry, self.end.0, self.end.1), id)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A routine of a flags byte whose bit 0 gates a ZInt length and the bytes
    /// it counts, then a ZInt kept nowhere.
    const GATED: [u64; 9] = [
        // WORD slot 0, big-endian, 1 byte.
        WORD | (1 << 32),
        // ZINT slot 1, gated on bit 0 of slot 0.
        ZINT | (1 << 8) | (1 << 16),
        1 << 8,
        1,
        // SKIP by slot 1, gated alike.
        SKIP | (1 << 8) | (1 << 16),
        1 << 8,
        1,
        u64::MAX,
        0,
    ];

    fn program_of(routine: &[u64], tail: &[u64]) -> ([u64; 64], usize) {
        let mut p = [0u64; 64];
        let mut n = 0;
        for w in routine.iter().chain(tail) {
            p[n] = *w;
            n += 1;
        }
        (p, n)
    }

    fn crossing(program: &[u64], at: usize, frame: &[u8]) -> (Result<(), CodecError>, usize) {
        let mut r = SceReader::new(frame);
        cross(&mut r, program, at, &[]);
        (r.verdict(), r.position())
    }

    #[test]
    fn a_gated_length_is_read_where_its_gate_holds_and_skipped_where_not() {
        let (p, _) = program_of(&GATED, &[ZINT | (0xFF << 16), END]);
        assert_eq!(
            crossing(&p, 0, &[0x01, 0x02, 0xAA, 0xBB, 0x05]),
            (Ok(()), 5)
        );
        assert_eq!(crossing(&p, 0, &[0x00, 0x05, 0x99]), (Ok(()), 2));
    }

    #[test]
    fn a_length_past_the_frame_needs_more_bytes() {
        let (p, _) = program_of(&GATED, &[ZINT | (0xFF << 16), END]);
        let (verdict, _) = crossing(&p, 0, &[0x01, 0x05, 0xAA]);
        assert_eq!(verdict, Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn a_zint_the_frame_ends_inside_needs_more_bytes() {
        let p = [ZINT | (0xFF << 16), END];
        let (verdict, _) = crossing(&p, 0, &[0x80]);
        assert_eq!(verdict, Err(CodecError::NeedMoreBytes));
        assert_eq!(crossing(&p, 0, &[0xFF; 10]), (Ok(()), 9));
    }

    #[test]
    fn a_negative_length_is_out_of_range() {
        // WORD slot 0, then SKIP by slot 0 minus 2.
        let p = [WORD | (1 << 32), SKIP, u64::MAX, (-2i64) as u64, END];
        let (verdict, _) = crossing(&p, 0, &[0x01, 0xAA]);
        assert_eq!(verdict, Err(CodecError::LengthOutOfRange));
        assert_eq!(crossing(&p, 0, &[0x03, 0xAA]), (Ok(()), 2));
    }

    /// A chain of one-byte entries whose bit 7 says another follows, each with
    /// a ZInt when its bit 0 is set, then one byte after the chain.
    #[test]
    fn a_flag_chain_ends_at_the_entry_whose_flag_is_clear() {
        let entry = [
            WORD | (1 << 32),
            ZINT | (1 << 8) | (0xFF << 16),
            1 << 8,
            1,
            END,
        ];
        let chain = [
            CHAIN | (1 << 24) | (1 << 32) | (1 << 40),
            0,
            0,
            0x80,
            0,
            0x7F,
            // Watch identifier 0x01 into slot 0.
            0x01,
            0,
            TAKE,
            1,
            END,
        ];
        let mut p = [0u64; 32];
        p[..entry.len()].copy_from_slice(&entry);
        let at = entry.len();
        p[at..at + chain.len()].copy_from_slice(&chain);
        // The routine of an entry is at 0.
        let frame = [0x81, 0x05, 0x02, 0x77];
        assert_eq!(crossing(&p, at, &frame), (Ok(()), 4));
        let short = [0x81, 0x05, 0x82];
        assert_eq!(crossing(&p, at, &short).0, Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn a_peeked_tag_names_the_arm_and_the_arm_reads_the_byte_again() {
        // Arm 1 at 0: a byte and a ZInt. Arm 2 at 3: a byte and two bytes.
        let p = [
            WORD | (1 << 32),
            ZINT | (0xFF << 16),
            END,
            WORD | (0xFF << 16) | (3 << 32),
            END,
            VARIANT | (1 << 16) | (2 << 24),
            0,
            0x1F,
            1,
            0,
            0,
            2,
            3,
            0,
            END,
        ];
        assert_eq!(crossing(&p, 5, &[0x01, 0x7F, 0xEE]), (Ok(()), 2));
        assert_eq!(crossing(&p, 5, &[0x02, 0x10, 0x11, 0xEE]), (Ok(()), 3));
        let (verdict, _) = crossing(&p, 5, &[0x03, 0x00]);
        assert_eq!(verdict, Err(CodecError::UndeclaredEnumValue));
    }

    #[test]
    fn a_list_until_the_frame_ends_refuses_an_entry_that_takes_no_byte() {
        let p = [END, LIST, 0, 0, END];
        let (verdict, _) = crossing(&p, 1, &[0x00]);
        assert_eq!(verdict, Err(CodecError::TooManyElements));
    }

    #[test]
    fn a_counted_list_of_empty_entries_ends_at_once() {
        // WORD slot 0; LIST counted by slot 0 of the empty routine at 0.
        let p = [END, WORD | (1 << 32), LIST | (1 << 24), 0, u64::MAX, END];
        assert_eq!(crossing(&p, 1, &[0xFF]), (Ok(()), 1));
    }

    #[test]
    fn a_positional_head_is_picked_by_its_bits() {
        // TAKE 2; PICK slot 0 from byte 1, bits 4..8; SKIP by it; END.
        let p = [
            TAKE,
            2,
            PICK | (1 << 32) | (4 << 40),
            1,
            0x0F,
            SKIP,
            0x0F,
            0,
            END,
        ];
        assert_eq!(
            crossing(&p, 0, &[0x00, 0x20, 0xAA, 0xBB, 0xCC]),
            (Ok(()), 4)
        );
    }

    /// [`GATED`] and a ZInt kept nowhere, as `forge::cross_print` prints it:
    /// the routine's steps called with the operands its words hold.
    fn printed_gated(r: &mut SceReader<'_>) {
        let s0 = fixed(r, 1, 0);
        let mut s1 = 0;
        if s0 & 0x1 != 0 {
            s1 = r.read_vle_u64();
        }
        if s0 & 0x1 != 0 {
            skip(r, s1, 0);
        }
        let _ = r.read_vle_u64();
    }

    /// Where `printed_gated` turns red: a step of the printed routine reads
    /// another number of bytes, or refuses otherwise, than the interpreter's
    /// step of the same instruction.
    #[test]
    fn a_printed_routine_holds_what_the_interpreter_holds() {
        let (p, _) = program_of(&GATED, &[ZINT | (0xFF << 16), END]);
        let frames: [&[u8]; 5] = [
            &[0x01, 0x02, 0xAA, 0xBB, 0x05, 0x42],
            &[0x00, 0x05, 0x99],
            &[0x01, 0x05, 0xAA],
            &[0x01],
            &[0x00, 0x80],
        ];
        for frame in frames {
            let mut by_table = SceReader::new(frame);
            let table = read::<u8, 4>(&mut by_table, &p, 0, 7);
            let mut by_print = SceReader::new(frame);
            let printed = hold::<u8, 4>(&mut by_print, 7, printed_gated);
            assert_eq!(printed, table, "{frame:02X?}");
            assert_eq!(by_print.verdict(), by_table.verdict(), "{frame:02X?}");
            assert_eq!(by_print.position(), by_table.position(), "{frame:02X?}");
        }
        // A body past the bound is refused alike.
        let mut by_print = SceReader::new(&[0x01, 0x04, 0xAA, 0xBB, 0xCC, 0xDD, 0x00]);
        let _ = hold::<u8, 4>(&mut by_print, 7, printed_gated);
        assert_eq!(by_print.verdict(), Err(CodecError::LengthOutOfRange));
    }

    #[test]
    fn the_bytes_crossed_are_the_body_and_nothing_after_it() {
        let (p, _) = program_of(&GATED, &[END]);
        let frame = [0x01, 0x01, 0xAA, 0x42];
        let mut r = SceReader::new(&frame);
        assert_eq!(crossed(&mut r, &p, 0, &[]), &frame[..3]);
        assert_eq!(r.verdict(), Ok(()));
    }
}
