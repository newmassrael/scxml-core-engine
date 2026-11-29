// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where a writer's text goes.

use core::convert::Infallible;

/// Where a writer's text goes, in pieces, each a whole UTF-8 text.
pub trait Sink {
    /// Why a piece was not taken: [`Infallible`] for a sink that takes every piece.
    type Error;

    /// Take `text` as the next piece of the text.
    fn put(&mut self, text: &str) -> Result<(), Self::Error>;
}

/// A sink that only counts the bytes it is given, so a text is measured exactly before a byte of
/// it is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Measure {
    len: usize,
}

impl Measure {
    /// A count of no bytes.
    pub const fn new() -> Self {
        Self { len: 0 }
    }

    /// The bytes counted so far.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether no byte was counted.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Sink for Measure {
    type Error = Infallible;

    fn put(&mut self, text: &str) -> Result<(), Infallible> {
        self.len = self.len.saturating_add(text.len());
        Ok(())
    }
}

/// A piece did not fit in what was left of a [`SliceSink`]'s buffer; none of it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Full;

impl core::fmt::Display for Full {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("the buffer has no room for the text")
    }
}

/// A sink over a buffer the caller lends. The text written so far is its first
/// [`SliceSink::len`] bytes, and a piece that does not fit in the rest is refused whole, so the
/// bytes written are always the pieces taken.
#[derive(Debug)]
pub struct SliceSink<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl<'a> SliceSink<'a> {
    /// A sink that writes from the start of `buf`.
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self { buf, len: 0 }
    }

    /// The bytes written so far.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether no byte was written.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The text written so far, as its bytes.
    pub fn written(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

impl Sink for SliceSink<'_> {
    type Error = Full;

    fn put(&mut self, text: &str) -> Result<(), Full> {
        let bytes = text.as_bytes();
        let end = self
            .len
            .checked_add(bytes.len())
            .filter(|end| *end <= self.buf.len())
            .ok_or(Full)?;
        self.buf[self.len..end].copy_from_slice(bytes);
        self.len = end;
        Ok(())
    }
}

/// A `String` takes every piece, appended.
#[cfg(feature = "alloc")]
impl Sink for alloc::string::String {
    type Error = Infallible;

    fn put(&mut self, text: &str) -> Result<(), Infallible> {
        self.push_str(text);
        Ok(())
    }
}
