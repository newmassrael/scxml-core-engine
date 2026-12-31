// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The one reader of a JSON object of unknown shape and the canonical text of its value
//! (docs/adr/0163, "Amendment (2026-12-25)", A2 to A4), `no_std` and with no heap.
//!
//! [`Room::read`] walks a text once, with a stack of its own and no recursion, and answers the
//! value or the first rule the text breaks ([`Refusal`]). The value is held as its canonical text:
//!
//! - no white space;
//! - the members of every object in ascending order of what their names say, by code point
//!   (`ARCHITECTURE.md`, "JSON Object Key Order"), and the elements of an array as they came;
//! - each text and name in the one spelling of `ARCHITECTURE.md`, "JSON Text";
//! - each number by the digits of its exact decimal value, placed as `ARCHITECTURE.md`, "JSON
//!   Number Text", places a float's.
//!
//! So two texts that say one value are one text, and two values are equal exactly when their
//! texts are the same bytes.
//!
//! # The passes
//!
//! A read writes the canonical token of each token it reads into the room's bytes, in the order
//! read, and keeps a [`Span`] of each member; as an object closes, its members are put in order by
//! a merge sort of the links between their spans (Knuth, "The Art of Computer Programming" 3,
//! section 5.2.4, Algorithm L), which moves no text. [`Canonical::write`] then writes the bytes
//! once, each object's members in that order. Every byte is so written twice, whatever the nesting,
//! and the work is linear in the text but for the ordering, which takes at most
//! `K * ceil(log2 K) + K` comparisons of names for `K` members.

use core::cmp::Ordering;

use crate::body::{write_body, Body, Piece, Said};
use crate::exact::Spelled;
use crate::{steps, Full, Sink, SliceSink};

/// Why a text is not a value held to its bounds, as the classes of
/// `stdlib/lift/refusal_code.scxml` name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The text is not one JSON value: it breaks the grammar, goes on past the value, names one
    /// half of a UTF-16 pair alone, or gives one object the same name twice, as the names are
    /// after their escapes (`notJson`).
    NotJson,
    /// The value is `null` (`nullNotOptional`).
    Null,
    /// The value is no object (`wrongKind`).
    WrongKind,
    /// A container stands past the level `depth`, the object itself being the first
    /// (`tooDeep`).
    TooDeep {
        /// The most levels a value has.
        depth: usize,
    },
    /// The objects of the value have more than `members` members, all of them together
    /// (`tooMany`).
    TooMany {
        /// The most members a value has.
        members: usize,
    },
    /// The canonical text is longer than `bytes` (`tooLong`).
    TooLong {
        /// The most UTF-8 bytes of a value's canonical text.
        bytes: usize,
    },
    /// The exponent of a number is past 999999999 either way, as its canonical text would write
    /// it (`outOfRange`).
    OutOfRange,
    /// A text or a name holds U+0000 (`nulInText`).
    NulInText,
}

impl Refusal {
    /// The bound the text broke, where it broke one.
    pub const fn bound(self) -> Option<usize> {
        match self {
            Refusal::TooDeep { depth } => Some(depth),
            Refusal::TooMany { members } => Some(members),
            Refusal::TooLong { bytes } => Some(bytes),
            Refusal::NotJson
            | Refusal::Null
            | Refusal::WrongKind
            | Refusal::OutOfRange
            | Refusal::NulInText => None,
        }
    }
}

impl core::fmt::Display for Refusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Refusal::NotJson => f.write_str("is not one JSON value"),
            Refusal::Null => f.write_str("is null, and its type is not optional"),
            Refusal::WrongKind => f.write_str("is not a JSON object"),
            Refusal::TooDeep { depth } => {
                write!(
                    f,
                    "opens a container deeper than the {depth} levels its type declares"
                )
            }
            Refusal::TooMany { members } => {
                write!(f, "holds more than the {members} members its type declares")
            }
            Refusal::TooLong { bytes } => write!(
                f,
                "is longer than the {bytes} bytes its type declares, as its canonical text"
            ),
            Refusal::OutOfRange => {
                f.write_str("holds a number whose exponent is past 999999999 either way")
            }
            Refusal::NulInText => f.write_str("holds a text with U+0000"),
        }
    }
}

/// No member, where one is named by its index.
const NONE: usize = usize::MAX;

/// One member of an object being read: where its canonical text stands, and how it is joined to
/// the others. A room holds one for each member a value may have; nothing in it is read before a
/// read writes it.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    /// Where the member starts, at the opening quotation mark of its name.
    start: usize,
    /// Where its value ends.
    end: usize,
    /// The first member read after its value.
    after: usize,
    /// The next member of the same object: in the order read, and in the order of the names once
    /// the object has closed.
    next: usize,
    /// On the first member of an object that was read, the first in the order of the names.
    head: usize,
}

impl Span {
    /// A span that says nothing yet.
    pub const EMPTY: Self = Span {
        start: 0,
        end: 0,
        after: 0,
        next: NONE,
        head: NONE,
    };
}

/// One container a read, and then a write, stands in. A room holds one for each level a value may
/// have; nothing in it is read before a read writes it.
#[derive(Clone, Copy, Debug)]
pub struct Frame(Stand);

impl Frame {
    /// A frame that says nothing yet.
    pub const EMPTY: Self = Frame(Stand::Array);
}

#[derive(Clone, Copy, Debug)]
enum Stand {
    /// An array being read.
    Array,
    /// An object being read, by the first and the last of its members read so far, [`NONE`] twice
    /// before the first.
    Object { first: usize, last: usize },
    /// An object being written.
    Written {
        /// The member being written.
        member: usize,
        /// Where the object's last member ends, of the ones written so far.
        close: usize,
        /// The first member read after the object, by the same ones.
        after: usize,
        /// Where the part of the text that holds the object ends.
        end: usize,
    },
}

/// What a read takes of its caller, whose lengths are the bounds the value is held to: the bytes
/// of its canonical text, a frame for each level and a span for each member. Nothing grows, and a
/// text that needs more is refused with the length it is past.
#[derive(Debug)]
pub struct Room<'r> {
    /// The bytes the canonical text is held to, written in the order read.
    pub bytes: &'r mut [u8],
    /// The levels the value is held to, the object itself being the first.
    pub frames: &'r mut [Frame],
    /// The members the value is held to, those of every object of it together.
    pub spans: &'r mut [Span],
}

impl<'r> Room<'r> {
    /// Read `text`, white space around it aside, as one JSON object held to this room; or the
    /// first rule it breaks, in the order of the text. Of one name or value that breaks two, what
    /// it holds is said before what it adds to a count, and the count of the members before the
    /// bytes.
    pub fn read(self, text: &str) -> Result<Canonical<'r>, Refusal> {
        let mut reading = Reading {
            text,
            at: 0,
            bytes: self.bytes,
            len: 0,
            frames: self.frames,
            open: 0,
            spans: self.spans,
            members: 0,
        };
        match reading.object() {
            Ok(()) => Ok(Canonical {
                bytes: &reading.bytes[..reading.len],
                frames: reading.frames,
                spans: &reading.spans[..reading.members],
            }),
            Err(Refusal::NotJson) => Err(Refusal::NotJson),
            // The names read before the text was refused may break a rule before it did.
            Err(refusal) => Err(if reading.repeated() {
                Refusal::NotJson
            } else {
                refusal
            }),
        }
    }
}

/// What a room holds for a value of at most `B` canonical bytes, `D` levels and `K` members, in
/// one value its caller lends to one read after another.
#[derive(Clone, Debug)]
pub struct Workspace<const B: usize, const D: usize, const K: usize> {
    bytes: [u8; B],
    frames: [Frame; D],
    spans: [Span; K],
}

impl<const B: usize, const D: usize, const K: usize> Workspace<B, D, K> {
    /// A workspace. Nothing in it is read before a read writes it.
    pub const fn new() -> Self {
        Workspace {
            bytes: [0; B],
            frames: [Frame::EMPTY; D],
            spans: [Span::EMPTY; K],
        }
    }

    /// The workspace as the room of one read.
    pub fn room(&mut self) -> Room<'_> {
        Room {
            bytes: &mut self.bytes,
            frames: &mut self.frames,
            spans: &mut self.spans,
        }
    }
}

impl<const B: usize, const D: usize, const K: usize> Default for Workspace<B, D, K> {
    fn default() -> Self {
        Self::new()
    }
}

/// The room of one read on the heap: as long as the bounds or, where that is less, as long as any
/// value the text can say, so the memory a read takes is of the order of its text and not of its
/// type.
#[cfg(feature = "alloc")]
#[derive(Clone, Debug)]
pub struct HeapRoom {
    bytes: alloc::vec::Vec<u8>,
    frames: alloc::vec::Vec<Frame>,
    spans: alloc::vec::Vec<Span>,
}

#[cfg(feature = "alloc")]
impl HeapRoom {
    /// A room for `text`, of a value of at most `bytes` canonical bytes, `depth` levels and
    /// `members` members.
    ///
    /// No canonical text is six times as long as the text it was read from: the token that grows
    /// the most is `1e20`, four bytes read and twenty-one written. A container takes a bracket
    /// of the text, and a member the two quotation marks of its name. So a length less than its
    /// bound is one no value of `text` is past, and a refusal always gives the bound.
    pub fn new(text: &str, bytes: usize, depth: usize, members: usize) -> Self {
        let read = text.len();
        HeapRoom {
            bytes: alloc::vec![0; bytes.min(read.saturating_mul(6))],
            frames: alloc::vec![Frame::EMPTY; depth.min(read)],
            spans: alloc::vec![Span::EMPTY; members.min(read / 2)],
        }
    }

    /// The room of one read.
    pub fn room(&mut self) -> Room<'_> {
        Room {
            bytes: &mut self.bytes,
            frames: &mut self.frames,
            spans: &mut self.spans,
        }
    }
}

/// A value read: its canonical text, to be written.
#[derive(Debug)]
pub struct Canonical<'r> {
    /// The canonical tokens, in the order read.
    bytes: &'r [u8],
    frames: &'r mut [Frame],
    spans: &'r [Span],
}

impl Canonical<'_> {
    /// The bytes of the canonical text.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether the text holds no byte, which no object's is.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Write the canonical text into `sink`.
    pub fn write<S: Sink + ?Sized>(self, sink: &mut S) -> Result<(), S::Error> {
        let mut open = 0;
        // The part of the bytes being written, and the first member read past `at`.
        let (mut at, mut end) = (0, self.bytes.len());
        let mut member = 0;
        loop {
            // The first member read past here is the first one read of an object of this part,
            // where it starts within the part.
            if let Some(first) = self.spans.get(member).filter(|first| first.start < end) {
                self.put(sink, at, first.start)?;
                self.frames[open] = Frame(Stand::Written {
                    member: first.head,
                    close: 0,
                    after: 0,
                    end,
                });
                open += 1;
                at = self.spans[first.head].start;
                end = self.spans[first.head].end;
                member = first.head + 1;
                continue;
            }
            // Nothing is left in the part to put in order.
            self.put(sink, at, end)?;
            let Some(outer) = open.checked_sub(1) else {
                return Ok(());
            };
            // Every frame of a write is an object being written.
            let Stand::Written {
                member: written,
                close,
                after,
                end: outer_end,
            } = self.frames[outer].0
            else {
                return Ok(());
            };
            let span = self.spans[written];
            // The object ends where the member of it that was read last does.
            let (close, after) = if span.end > close {
                (span.end, span.after)
            } else {
                (close, after)
            };
            if span.next == NONE {
                (at, end, member) = (close, outer_end, after);
                open = outer;
            } else {
                sink.put(",")?;
                self.frames[outer] = Frame(Stand::Written {
                    member: span.next,
                    close,
                    after,
                    end: outer_end,
                });
                at = self.spans[span.next].start;
                end = self.spans[span.next].end;
                member = span.next + 1;
            }
        }
    }

    /// Write the bytes from `from` to `to`.
    fn put<S: Sink + ?Sized>(&self, sink: &mut S, from: usize, to: usize) -> Result<(), S::Error> {
        steps::add(to - from + 1);
        // Each end is one of a token, and each token was written whole, so the bytes are UTF-8 and
        // the default is never taken.
        sink.put(core::str::from_utf8(&self.bytes[from..to]).unwrap_or_default())
    }
}

/// What the next token may be.
#[derive(Clone, Copy)]
enum Expected {
    /// The name of a member.
    Name,
    /// The same, or the end of the object just opened.
    NameOrClose,
    /// A value.
    Value,
    /// The same, or the end of the array just opened.
    ValueOrClose,
    /// A comma, or the end of the container.
    Past,
}

struct Reading<'t, 'r> {
    text: &'t str,
    at: usize,
    bytes: &'r mut [u8],
    len: usize,
    frames: &'r mut [Frame],
    /// The containers the reading stands in.
    open: usize,
    spans: &'r mut [Span],
    /// The members read.
    members: usize,
}

impl Reading<'_, '_> {
    /// Read the whole text as one object.
    fn object(&mut self) -> Result<(), Refusal> {
        self.root()?;
        let mut expected = self.open(Stand::Object {
            first: NONE,
            last: NONE,
        })?;
        while self.open > 0 {
            expected = match (expected, self.token()) {
                (Expected::Name | Expected::NameOrClose, Some(b'"')) => self.name()?,
                (Expected::NameOrClose, Some(b'}')) | (Expected::ValueOrClose, Some(b']')) => {
                    self.close()?
                }
                (Expected::Value | Expected::ValueOrClose, Some(byte)) => self.value(byte)?,
                (Expected::Past, Some(b',')) => {
                    self.put(",")?;
                    self.at += 1;
                    match self.innermost() {
                        Stand::Array => Expected::Value,
                        Stand::Object { .. } | Stand::Written { .. } => Expected::Name,
                    }
                }
                (Expected::Past, Some(byte)) if byte == self.closing() => self.close()?,
                _ => return Err(Refusal::NotJson),
            };
        }
        match self.token() {
            None => Ok(()),
            Some(_) => Err(Refusal::NotJson),
        }
    }

    /// Stand before the text's one value, an object; or say what the value is instead.
    fn root(&mut self) -> Result<(), Refusal> {
        match self.token() {
            Some(b'{') => Ok(()),
            Some(b'[') => Err(Refusal::WrongKind),
            Some(b'"') => Err(match self.text_end(self.at + 1) {
                Err(Refusal::NotJson) => Refusal::NotJson,
                // A string is no object, whatever it holds.
                Ok(_) | Err(_) => Refusal::WrongKind,
            }),
            Some(b'n') => {
                self.word("null")?;
                Err(Refusal::Null)
            }
            Some(b't') => {
                self.word("true")?;
                Err(Refusal::WrongKind)
            }
            Some(b'f') => {
                self.word("false")?;
                Err(Refusal::WrongKind)
            }
            Some(_) => Err(match Spelled::read(self.text, self.at) {
                Some(_) => Refusal::WrongKind,
                None => Refusal::NotJson,
            }),
            None => Err(Refusal::NotJson),
        }
    }

    /// The byte the next token starts with, past the white space before it (RFC 8259, section 2).
    fn token(&mut self) -> Option<u8> {
        let bytes = self.text.as_bytes();
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = bytes.get(self.at) {
            steps::add(1);
            self.at += 1;
        }
        steps::add(1);
        bytes.get(self.at).copied()
    }

    /// The container the reading stands in.
    fn innermost(&self) -> Stand {
        self.frames[self.open - 1].0
    }

    /// The byte that ends the container the reading stands in.
    fn closing(&self) -> u8 {
        match self.innermost() {
            Stand::Array => b']',
            Stand::Object { .. } | Stand::Written { .. } => b'}',
        }
    }

    /// Enter the container whose bracket the reading stands before.
    fn open(&mut self, stand: Stand) -> Result<Expected, Refusal> {
        let depth = self.frames.len();
        let Some(frame) = self.frames.get_mut(self.open) else {
            return Err(Refusal::TooDeep { depth });
        };
        *frame = Frame(stand);
        self.open += 1;
        self.at += 1;
        match stand {
            Stand::Array => self.put("[").map(|()| Expected::ValueOrClose),
            Stand::Object { .. } | Stand::Written { .. } => {
                self.put("{").map(|()| Expected::NameOrClose)
            }
        }
    }

    /// Leave the container whose closing bracket the reading stands before, its members in order
    /// where it is an object.
    fn close(&mut self) -> Result<Expected, Refusal> {
        match self.innermost() {
            Stand::Array => self.put("]")?,
            Stand::Object { first, .. } | Stand::Written { member: first, .. } => {
                if first != NONE {
                    let head = in_order(self.spans, self.bytes, first).ok_or(Refusal::NotJson)?;
                    self.spans[first].head = head;
                }
                self.put("}")?;
            }
        }
        self.open -= 1;
        self.at += 1;
        Ok(self.passed())
    }

    /// A value has ended: the member it is of, where it is one's, ends with it.
    fn passed(&mut self) -> Expected {
        if let Some(Frame(Stand::Object { last, .. })) = self
            .open
            .checked_sub(1)
            .map(|innermost| self.frames[innermost])
        {
            let span = &mut self.spans[last];
            span.end = self.len;
            span.after = self.members;
        }
        Expected::Past
    }

    /// Read the member's name the reading stands before, and the colon after it.
    fn name(&mut self) -> Result<Expected, Refusal> {
        let body = self.at + 1;
        let end = self.text_end(body)?;
        let bound = self.spans.len();
        if self.members == bound {
            return Err(self.said_before(body, Refusal::TooMany { members: bound }));
        }
        let start = self.len;
        let text = self.text;
        if let Err(refusal) = self.write(|sink| quoted(sink, text, body)) {
            return Err(self.said_before(body, refusal));
        }
        self.at = end + 1;
        let member = self.members;
        self.spans[member] = Span {
            start,
            ..Span::EMPTY
        };
        self.members += 1;
        if let Stand::Object { first, last } = &mut self.frames[self.open - 1].0 {
            if *first == NONE {
                *first = member;
            } else {
                self.spans[*last].next = member;
            }
            *last = member;
        }
        if self.token() != Some(b':') {
            return Err(Refusal::NotJson);
        }
        self.put(":")?;
        self.at += 1;
        Ok(Expected::Value)
    }

    /// Read the value the reading stands before, whose first byte is `byte`.
    fn value(&mut self, byte: u8) -> Result<Expected, Refusal> {
        let text = self.text;
        match byte {
            b'{' => {
                return self.open(Stand::Object {
                    first: NONE,
                    last: NONE,
                })
            }
            b'[' => return self.open(Stand::Array),
            b'"' => {
                let body = self.at + 1;
                let end = self.text_end(body)?;
                self.write(|sink| quoted(sink, text, body))?;
                self.at = end + 1;
            }
            b't' => self.word("true").and_then(|()| self.put("true"))?,
            b'f' => self.word("false").and_then(|()| self.put("false"))?,
            b'n' => self.word("null").and_then(|()| self.put("null"))?,
            _ => {
                let (spelled, end) = Spelled::read(text, self.at).ok_or(Refusal::NotJson)?;
                steps::add(end - self.at);
                let value = spelled.value().map_err(|_| Refusal::OutOfRange)?;
                self.write(|sink| value.write(sink))?;
                self.at = end;
            }
        }
        Ok(self.passed())
    }

    /// Read `word`, which the reading stands before the first byte of.
    fn word(&mut self, word: &str) -> Result<(), Refusal> {
        if !self.text.as_bytes()[self.at..].starts_with(word.as_bytes()) {
            return Err(Refusal::NotJson);
        }
        self.at += word.len();
        Ok(())
    }

    /// Where the string whose body starts at `body` ends, at its closing quotation mark, once
    /// everything it holds is read.
    fn text_end(&self, body: usize) -> Result<usize, Refusal> {
        let mut body = Body::at(self.text.as_bytes(), body);
        loop {
            match body.piece() {
                Ok(Some(Piece::Char('\0'))) => return Err(Refusal::NulInText),
                Ok(Some(_)) => {}
                Ok(None) => return Ok(body.place()),
                Err(_) => return Err(Refusal::NotJson),
            }
        }
    }

    /// Append `token` to the canonical text.
    fn put(&mut self, token: &str) -> Result<(), Refusal> {
        self.write(|sink| sink.put(token))
    }

    /// Append the token `token` writes to the canonical text, refused where it does not fit in
    /// what is left of the bytes.
    fn write(
        &mut self,
        token: impl FnOnce(&mut SliceSink<'_>) -> Result<(), Full>,
    ) -> Result<(), Refusal> {
        let bytes = self.bytes.len();
        let mut sink = SliceSink::new(&mut self.bytes[self.len..]);
        token(&mut sink).map_err(|Full| Refusal::TooLong { bytes })?;
        let written = sink.len();
        steps::add(written);
        self.len += written;
        Ok(())
    }

    /// What the name whose body starts at `body` is refused for, where it is past a count: that
    /// it stands in its object a second time, or `refusal`.
    fn said_before(&self, body: usize, refusal: Refusal) -> Refusal {
        let Stand::Object { first, .. } = self.innermost() else {
            return refusal;
        };
        let mut member = first;
        while member != NONE {
            let before = Said::at(self.bytes, self.spans[member].start + 1);
            if before.eq(Said::at(self.text.as_bytes(), body)) {
                return Refusal::NotJson;
            }
            member = self.spans[member].next;
        }
        refusal
    }

    /// Whether an object the reading stands in was given one name twice before the reading
    /// stopped. A closed object was asked as it closed; an open one is asked here, so a name
    /// given twice is the first rule a text breaks wherever its object ends.
    fn repeated(&mut self) -> bool {
        (0..self.open).any(|level| match self.frames[level].0 {
            Stand::Object { first, .. } if first != NONE => {
                in_order(self.spans, self.bytes, first).is_none()
            }
            _ => false,
        })
    }
}

/// Write the string of `text` whose body starts at `body`, quoted, in the one spelling.
fn quoted<S: Sink + ?Sized>(sink: &mut S, text: &str, body: usize) -> Result<(), S::Error> {
    sink.put("\"")?;
    write_body(sink, text, body)?;
    sink.put("\"")
}

/// The order of the names of the members `a` and `b`, by what they say.
fn compared(spans: &[Span], bytes: &[u8], a: usize, b: usize) -> Ordering {
    let name = |member: usize| Said::at(bytes, spans[member].start + 1);
    name(a).cmp(name(b))
}

/// Put the members of one object in ascending order of their names, by their links: `first` is
/// the first one, linked to the others in the order read. The answer is the first in the new
/// order, or `None` where two have one name.
///
/// Members already in order, as a canonical text has them, are found so by one comparison each.
/// Otherwise the runs of one, two, four and so on are merged in pairs until one is left (list merge
/// sort), at most `ceil(log2 n)` passes over `n` members. Two members of one name end up beside each
/// other, and no merge puts one member beside another without comparing the two.
fn in_order(spans: &mut [Span], bytes: &[u8], first: usize) -> Option<usize> {
    let mut member = first;
    loop {
        steps::add(1);
        let next = spans[member].next;
        if next == NONE {
            return Some(first);
        }
        match compared(spans, bytes, member, next) {
            Ordering::Less => member = next,
            Ordering::Equal => return None,
            Ordering::Greater => break,
        }
    }
    let mut head = first;
    let mut width = 1;
    loop {
        // The rest of the list still to merge, the merged list's last member, and its first.
        let mut rest = head;
        let mut tail = NONE;
        head = NONE;
        let mut merges = 0;
        while rest != NONE {
            merges += 1;
            // Two runs of at most `width`: from `left`, and from `right` where the first ends.
            let mut left = rest;
            let mut right = rest;
            let mut left_count = 0;
            while left_count < width && right != NONE {
                steps::add(1);
                right = spans[right].next;
                left_count += 1;
            }
            let mut right_count = width;
            loop {
                let of_right = right_count > 0 && right != NONE;
                let takes_left = match (left_count > 0, of_right) {
                    (false, false) => break,
                    (true, false) => true,
                    (false, true) => false,
                    (true, true) => match compared(spans, bytes, left, right) {
                        Ordering::Less => true,
                        Ordering::Equal => return None,
                        Ordering::Greater => false,
                    },
                };
                steps::add(1);
                let taken = if takes_left { left } else { right };
                let next = spans[taken].next;
                if takes_left {
                    left_count -= 1;
                    left = next;
                } else {
                    right_count -= 1;
                    right = next;
                }
                if tail == NONE {
                    head = taken;
                } else {
                    spans[tail].next = taken;
                }
                tail = taken;
            }
            rest = right;
        }
        spans[tail].next = NONE;
        if merges <= 1 {
            return Some(head);
        }
        width *= 2;
    }
}

/// Each member of the first level of `object`, the canonical text of a value, in the order it holds
/// them: the text of its name, with its quotation marks and escapes as they stand there, and its
/// canonical text.
pub fn members(object: &str) -> impl Iterator<Item = (&str, &str)> {
    placed(object)
        .filter_map(|(at, colon, end)| object.get(at..colon).zip(object.get(colon + 1..end)))
}

/// The text of each member of the first level of `object`, the canonical text of a value, in the
/// order it holds them: its name, the colon and its value, as they stand there. The text of a value
/// is one, so two objects have one member exactly when they have one of the same text, and
/// [`contains`] is that each of the one is among those of the other.
pub fn member_texts(object: &str) -> impl Iterator<Item = &str> {
    placed(object).filter_map(|(at, _, end)| object.get(at..end))
}

/// Where each member of the first level of `object` stands: where its name starts, its colon, and
/// where its value ends.
fn placed(object: &str) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
    let bytes = object.as_bytes();
    // Past the opening bracket, and then past the comma after each member.
    let mut at = 1;
    core::iter::from_fn(move || {
        if bytes.get(at) != Some(&b'"') {
            return None;
        }
        let from = at;
        let colon = past_text(bytes, from + 1);
        let end = past_value(bytes, colon + 1);
        at = end + 1;
        Some((from, colon, end))
    })
}

/// The canonical text of the member `name` of `object`, at its first level, or `None` where it has
/// none (docs/adr/0163, "Amendment (2026-12-25)", A3). `object` is the canonical text of a value,
/// as a read wrote it; its members stand in the order of their names, so the walk ends at the first
/// past `name`, and reads each byte before that once.
pub fn member<'t>(object: &'t str, name: &str) -> Option<&'t str> {
    let bytes = object.as_bytes();
    // Past the opening bracket, and then past the comma after each member.
    let mut at = 1;
    while bytes.get(at) == Some(&b'"') {
        let order = Said::at(bytes, at + 1).cmp(name.bytes());
        let value = past_text(bytes, at + 1) + 1;
        let end = past_value(bytes, value);
        match order {
            Ordering::Less => at = end + 1,
            Ordering::Equal => return object.get(value..end),
            Ordering::Greater => return None,
        }
    }
    None
}

/// Whether `object` holds every member of `part` at its first level: under each name of `part` a
/// member whose canonical text is the one there, so an object or an array is held whole or not at
/// all, and a member that is JSON `null` is held by one that is and not by none
/// (docs/adr/0163, "Amendment (2026-12-27)", V5). It is [`member`] of the two asked of each name of
/// `part`, and an empty `part` is held by every object. Each is the canonical text of a value, whose
/// members stand in the order of their names, so the two are walked once, together.
pub fn contains(object: &str, part: &str) -> bool {
    let (held, asked) = (object.as_bytes(), part.as_bytes());
    let (mut at, mut from) = (1, 1);
    while asked.get(from) == Some(&b'"') {
        if held.get(at) != Some(&b'"') {
            return false;
        }
        let order = Said::at(held, at + 1).cmp(Said::at(asked, from + 1));
        let value = past_text(held, at + 1) + 1;
        let end = past_value(held, value);
        match order {
            Ordering::Less => at = end + 1,
            Ordering::Equal => {
                let wanted = past_text(asked, from + 1) + 1;
                let wanted_end = past_value(asked, wanted);
                if object.get(value..end) != part.get(wanted..wanted_end) {
                    return false;
                }
                (at, from) = (end + 1, wanted_end + 1);
            }
            Ordering::Greater => return false,
        }
    }
    true
}

/// Where the string whose body starts at `at` ends, past its closing quotation mark.
fn past_text(bytes: &[u8], at: usize) -> usize {
    let mut body = Body::at(bytes, at);
    while let Ok(Some(_)) = body.piece() {}
    body.place() + 1
}

/// Where the value that starts at `at` ends: at the first comma or closing bracket past it that is
/// none of its own.
fn past_value(bytes: &[u8], mut at: usize) -> usize {
    let mut open = 0usize;
    while let Some(&byte) = bytes.get(at) {
        steps::add(1);
        match byte {
            b'"' => {
                at = past_text(bytes, at + 1);
                continue;
            }
            b'{' | b'[' => open += 1,
            b'}' | b']' if open > 0 => open -= 1,
            b'}' | b']' => return at,
            b',' if open == 0 => return at,
            _ => {}
        }
        at += 1;
    }
    at
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::string::String;
    use std::vec::Vec;
    use std::{format, vec};

    use super::{Frame, Room, Span};
    use crate::{steps, SliceSink};

    /// The canonical text of `text` and the steps the read and the write of it took, in a room
    /// that holds it.
    fn measured(text: &str) -> (String, u64) {
        let mut bytes = vec![0; 6 * text.len()];
        let mut frames = vec![Frame::EMPTY; 100];
        let mut spans = vec![Span::EMPTY; text.len()];
        steps::take();
        let room = Room {
            bytes: &mut bytes,
            frames: &mut frames,
            spans: &mut spans,
        };
        let value = room.read(text).expect("a value within the room");
        let mut held = vec![0; value.len()];
        value
            .write(&mut SliceSink::new(&mut held))
            .expect("the length is the text's");
        let taken = steps::take();
        (String::from_utf8(held).expect("UTF-8"), taken)
    }

    /// The most steps a read and a write take for each byte of the text read and of its canonical
    /// text, the ordering of members aside.
    const PER_BYTE: u64 = 4;

    /// The work is linear in the text whatever it holds and however it nests. Members in order
    /// take one comparison each, and an object inside sixty others whose members are not in order
    /// is moved once and not once for each of them.
    #[test]
    fn a_read_and_a_write_take_a_few_steps_for_each_byte() {
        for size in [1000, 32_000] {
            let object = |inner: String| format!(r#"{{"a":{inner}}}"#);
            let nested = r#"{"b":0,"a":"#.repeat(60)
                + &format!(r#""{}""#, "x".repeat(size))
                + &"}".repeat(60);
            let names: Vec<String> = (0..size / 10).map(|n| format!(r#""{n:06}":0"#)).collect();
            for (shape, text) in [
                ("one text", object(format!(r#""{}""#, "x".repeat(size)))),
                (
                    "escapes",
                    object(format!(r#""{}""#, r"\u0061\n".repeat(size / 8))),
                ),
                (
                    "numbers",
                    object(format!("[{}0]", "0.10e3,".repeat(size / 7))),
                ),
                (
                    "empty containers",
                    object(format!("[{}0]", "{},[],".repeat(size / 6))),
                ),
                ("white space", object(" ".repeat(size) + "1")),
                ("objects in objects", nested),
                ("members in order", format!("{{{}}}", names.join(","))),
            ] {
                let (held, taken) = measured(&text);
                let most = PER_BYTE * (text.len() + held.len()) as u64;
                assert!(
                    taken <= most,
                    "{shape} of {size}: {taken} steps, past {most}"
                );
            }
        }
    }

    /// A room on the heap is as short as the text allows, and a text that fills it is read as in a
    /// room of the bounds: the value where the bounds hold it, and never a refusal that gives a
    /// length of the room for a bound.
    #[cfg(feature = "alloc")]
    #[test]
    fn a_room_on_the_heap_is_past_no_value_its_text_says() {
        use super::{HeapRoom, Refusal};
        const MOST: usize = 1 << 20;
        for text in [
            "{}",
            r#"{"":{"":{"":{}}}}"#,
            r#"{"":0,"a":0,"b":0,"c":[[[[]]]]}"#,
            r#"{"a":[1e20,1e20,1e20,1e20,1e20,1e20]}"#,
            r#"{"a":"\u0001\u0002\u0003"}"#,
        ] {
            let mut room = HeapRoom::new(text, MOST, MOST, MOST);
            let held = room.room().read(text).map(|value| value.len());
            assert_eq!(held, Ok(measured(text).0.len()), "{text}");
        }
        for text in [
            "",
            "{",
            r#"{""#,
            r#"{"""#,
            r#"{"":"#,
            r#"{"":[[["#,
            "{\"\":1e20,\"a\"",
        ] {
            let mut room = HeapRoom::new(text, MOST, MOST, MOST);
            let refused = room.room().read(text).map(|value| value.len());
            assert_eq!(refused, Err(Refusal::NotJson), "{text}");
        }
        let text = r#"{"a":[1e20]}"#;
        for (bytes, depth, members, refusal) in [
            (28, 2, 1, Refusal::TooLong { bytes: 28 }),
            (29, 1, 1, Refusal::TooDeep { depth: 1 }),
            (29, 2, 0, Refusal::TooMany { members: 0 }),
        ] {
            let mut room = HeapRoom::new(text, bytes, depth, members);
            let refused = room.room().read(text).map(|value| value.len());
            assert_eq!(refused, Err(refusal));
        }
    }

    /// Members in any order take on the order of `K log K` comparisons of names, however long a
    /// start the names share.
    #[test]
    fn members_are_put_in_order_by_a_sort_of_k_log_k_comparisons() {
        const MEMBERS: usize = 4096;
        const SHARED: usize = 40;
        let start = "n".repeat(SHARED);
        let member = |n: usize| format!(r#""{start}{n:04}":0"#);
        let in_order: Vec<String> = (0..MEMBERS).map(member).collect();
        let expected = format!("{{{}}}", in_order.join(","));
        for (shape, order) in [
            ("the last first", (0..MEMBERS).rev().collect::<Vec<_>>()),
            // An odd factor permutes the residues of a power of two.
            (
                "scattered",
                (0..MEMBERS).map(|n| n * 2897 % MEMBERS).collect(),
            ),
            (
                "two in order but the last",
                (1..MEMBERS).chain([0]).collect(),
            ),
        ] {
            let members: Vec<String> = order.into_iter().map(member).collect();
            let text = format!("{{{}}}", members.join(","));
            let (held, taken) = measured(&text);
            assert!(held == expected, "{shape}: not in order");
            let passes = u64::from(MEMBERS.ilog2());
            let members = MEMBERS as u64;
            // A comparison reads each name no further than where the two part, and a pass walks
            // the list twice.
            let compared = members * (passes + 1) * 2 * (SHARED as u64 + 5);
            let most =
                PER_BYTE * (text.len() + held.len()) as u64 + compared + 2 * members * passes;
            assert!(taken <= most, "{shape}: {taken} steps, past {most}");
        }
    }
}
