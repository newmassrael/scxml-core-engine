// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where a byte of a text stands, as the row and the column a reader is told.
//!
//! The XML reader answers that for a byte of its document by reading the text
//! from its start to the byte, which its own words keep for a refusal. A
//! generation asks it of nearly every element, for the line each part of a
//! model records, so a document of twice the elements took four times the
//! reading. Here the text is read once, into a table of where its lines start
//! ([`Table`]), and every row is asked of that.
//!
//! - [`Placed::place_at`] is the one way to ask it of a document. The table of a
//!   document read through [`crate::nesting::document`] is made at its first
//!   question and kept as long as the document is ([`Kept`]).
//! - A position map keeps the tables of the texts it leads through
//!   ([`crate::position_map::PositionMap`]).

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;

/// Where the lines of a text start, and which of its bytes begin no character,
/// so that a row and a column are found by halving and not by reading. A row
/// is one past the line feeds before it, and a column one past the characters
/// of its line before it, as the XML reader counts both.
#[derive(Debug, Clone)]
pub struct Table {
    /// The byte each line starts at. The first is 0, and one after a line feed
    /// that ends the text is a line too, an empty one.
    starts: Vec<usize>,
    /// The bytes that continue a character of more than one.
    continued: Vec<usize>,
    /// How long the text is.
    len: usize,
}

impl Table {
    /// The table of `text`, which is read once for it.
    pub fn of(text: &str) -> Self {
        BYTES_READ.with(|read| read.set(read.get() + text.len()));
        let mut starts = vec![0];
        let mut continued = Vec::new();
        for (at, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                starts.push(at + 1);
            } else if byte & 0b1100_0000 == 0b1000_0000 {
                continued.push(at);
            }
        }
        Self {
            starts,
            continued,
            len: text.len(),
        }
    }

    /// The row and the column of the byte `offset`, and of the end of the text
    /// for one past it.
    pub fn at(&self, offset: usize) -> roxmltree::TextPos {
        let offset = offset.min(self.len);
        let row = self.starts.partition_point(|&start| start <= offset);
        let col = 1 + self.characters(self.starts[row - 1], offset);
        roxmltree::TextPos::new(
            u32::try_from(row).unwrap_or(u32::MAX),
            u32::try_from(col).unwrap_or(u32::MAX),
        )
    }

    /// The byte the character at `row` and `col` begins at: the inverse of
    /// [`Self::at`]. A row past the last is the last, a column past the end of
    /// its line is the line's end, and a 0, which no row or column is, is a 1.
    pub fn offset_of(&self, row: u32, col: u32) -> usize {
        let line = (row.saturating_sub(1) as usize).min(self.starts.len() - 1);
        let start = self.starts[line];
        let end = self.starts.get(line + 1).map_or(self.len, |next| next - 1);
        let before = col.saturating_sub(1) as usize;
        // The last byte of the line with no more characters before it than the
        // column says: the first byte of a character has as many as it follows,
        // and the byte after it one more.
        let (mut low, mut high) = (start, end);
        while low < high {
            let middle = low + (high - low).div_ceil(2);
            if self.characters(start, middle) <= before {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        low
    }

    /// How many characters begin in the bytes from `start` to `end`.
    fn characters(&self, start: usize, end: usize) -> usize {
        let before = |at: usize| self.continued.partition_point(|&byte| byte < at);
        end - start - (before(end) - before(start))
    }
}

/// Where the parts of an XML document stand.
pub trait Placed {
    /// The row and the column of the byte `offset` of the document's text.
    fn place_at(&self, offset: usize) -> roxmltree::TextPos;
}

impl Placed for roxmltree::Document<'_> {
    fn place_at(&self, offset: usize) -> roxmltree::TextPos {
        let text = self.input_text();
        KEPT.with(|kept| {
            kept.borrow_mut()
                .iter_mut()
                .rev()
                .find(|entry| entry.of == key(text))
                .map(|entry| {
                    entry
                        .table
                        .get_or_insert_with(|| Table::of(text))
                        .at(offset)
                })
        })
        // A document that did not come through the generator's door is read for
        // each question, as the XML reader does.
        .unwrap_or_else(|| Table::of(text).at(offset))
    }
}

/// How many bytes of text this thread has read to answer rows: what a count of
/// the work is made by, which no clock is.
pub fn bytes_read() -> usize {
    BYTES_READ.with(Cell::get)
}

/// The text a table is of, named by where it stands. Two texts that are there
/// at one time do not stand in one place, and an entry is gone before the text
/// it is of can be ([`Kept`]).
type Key = (*const u8, usize);

fn key(text: &str) -> Key {
    (text.as_ptr(), text.len())
}

/// The table of one document that is open, made when a row is first asked.
struct Entry {
    of: Key,
    table: Option<Table>,
}

thread_local! {
    static BYTES_READ: Cell<usize> = const { Cell::new(0) };
    /// The tables of the documents open on this thread, in the order they were
    /// opened. A document is asked about on the thread that read it, since
    /// [`Kept`] goes to no other.
    static KEPT: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

/// Keeps the table of one document's text while it lives. It is held beside
/// the document, which borrows the text, so the text outlives it.
pub(crate) struct Kept {
    of: Key,
    /// The entry is this thread's, so the document stays on it.
    on_this_thread: PhantomData<*const ()>,
}

impl Kept {
    /// Keep the table of `text` from here on.
    pub(crate) fn of(text: &str) -> Self {
        let of = key(text);
        KEPT.with(|kept| kept.borrow_mut().push(Entry { of, table: None }));
        Self {
            of,
            on_this_thread: PhantomData,
        }
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        // A thread that is ending may have dropped its tables already.
        let _ = KEPT.try_with(|kept| {
            let mut kept = kept.borrow_mut();
            // One text may be open twice: each closes one entry, and the two
            // are alike.
            if let Some(at) = kept.iter().rposition(|entry| entry.of == self.of) {
                kept.remove(at);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text of one line feed and of none at its end, with characters of one to
    /// four bytes, an empty line, and rows longer than each other.
    const TEXT: &str = "<a b=\"\u{e9}\u{d55c}\u{1f600}x\">\n\n  <c/> \u{d55c}\n<d/></a>";

    /// The table answers what the XML reader answers, for every character of a
    /// text and for its end.
    #[test]
    fn a_table_places_each_character_where_the_reader_does() {
        for text in [TEXT.to_string(), format!("{TEXT}\n")] {
            let document = crate::nesting::document(&text).expect("the text is XML");
            let table = Table::of(&text);
            for (offset, _) in text.char_indices().chain([(text.len(), ' '), (999, ' ')]) {
                assert_eq!(table.at(offset), document.text_pos_at(offset), "{offset}");
            }
        }
    }

    /// The byte of a place is the byte the place is of. A place outside the text
    /// is moved to the nearest there is.
    #[test]
    fn a_place_leads_back_to_its_byte() {
        let table = Table::of(TEXT);
        for (offset, _) in TEXT.char_indices().chain([(TEXT.len(), ' ')]) {
            let at = table.at(offset);
            assert_eq!(table.offset_of(at.row, at.col), offset);
        }
        let first_line_ends = TEXT.find('\n').expect("a line feed");
        assert_eq!(table.offset_of(1, 999), first_line_ends);
        assert_eq!(table.offset_of(999, 999), TEXT.len());
        assert_eq!(table.offset_of(0, 0), 0);
        assert_eq!(table.offset_of(0, 3), table.offset_of(1, 3));
    }

    /// A text is read once for all the rows of a document that is open, whichever
    /// is asked first and whatever is open beside it, and again for one that is
    /// read anew. Red if the table is made for each question.
    #[test]
    fn an_open_document_is_read_once_for_its_rows() {
        let inner = "<inner/>".to_string();
        let read = bytes_read();
        {
            let document = crate::nesting::document(TEXT).expect("the text is XML");
            for node in document.descendants() {
                let beside = crate::nesting::document(&inner).expect("the text is XML");
                assert_eq!(
                    document.place_at(node.range().start),
                    document.text_pos_at(node.range().start)
                );
                drop(beside);
            }
            assert_eq!(bytes_read() - read, TEXT.len());
        }
        KEPT.with(|kept| assert!(kept.borrow().is_empty(), "a closed document keeps no table"));
        let again = crate::nesting::document(TEXT).expect("the text is XML");
        again.place_at(0);
        assert_eq!(bytes_read() - read, 2 * TEXT.len());
    }
}
