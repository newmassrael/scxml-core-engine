// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of a JSON string, read where it stands (RFC 8259, section 7): its runs that need no
//! escape and the characters its escapes name, in order, with no copy of it made.

use core::ops::Range;

use crate::steps;
use crate::text::write_escaped;
use crate::Sink;

/// The string breaks the grammar of JSON: it does not end, it holds a raw control character or an
/// escape there is none of, or it names one half of a UTF-16 pair alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Malformed;

/// The next part of a string's body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    /// The bytes that stand for themselves, by their places in the text read.
    Run(Range<usize>),
    /// The character an escape names.
    Char(char),
}

/// A string's body being read, from past its opening quotation mark to its closing one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Body<'t> {
    text: &'t [u8],
    at: usize,
}

impl<'t> Body<'t> {
    /// The body that starts at the byte `at` of `text`, past its opening quotation mark.
    pub(crate) fn at(text: &'t [u8], at: usize) -> Self {
        Self { text, at }
    }

    /// Where the reading stands: the closing quotation mark, once a piece was `None`.
    pub(crate) fn place(&self) -> usize {
        self.at
    }

    /// The next piece, or `None` at the closing quotation mark.
    pub(crate) fn piece(&mut self) -> Result<Option<Piece>, Malformed> {
        let from = self.at;
        while let Some(byte) = self.text.get(self.at) {
            steps::add(1);
            if matches!(byte, b'"' | b'\\' | 0x00..=0x1F) {
                break;
            }
            self.at += 1;
        }
        if from < self.at {
            return Ok(Some(Piece::Run(from..self.at)));
        }
        match self.text.get(self.at) {
            Some(b'"') => Ok(None),
            Some(b'\\') => self.escape().map(|named| Some(Piece::Char(named))),
            _ => Err(Malformed),
        }
    }

    /// The character the escape the reading stands before names, read past.
    fn escape(&mut self) -> Result<char, Malformed> {
        let named = match self.text.get(self.at + 1) {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => return self.code_point(),
            _ => return Err(Malformed),
        };
        self.at += 2;
        Ok(named)
    }

    /// The character the `\uXXXX` the reading stands before names, with the one after it where
    /// the two are a UTF-16 pair.
    fn code_point(&mut self) -> Result<char, Malformed> {
        let unit = self.code_unit()?;
        let point = match unit {
            0xD800..=0xDBFF => match self.code_unit()? {
                low @ 0xDC00..=0xDFFF => 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00),
                _ => return Err(Malformed),
            },
            // A second half with no first one before it is no code point, which the conversion
            // refuses.
            _ => unit,
        };
        char::from_u32(point).ok_or(Malformed)
    }

    /// The UTF-16 code unit the `\uXXXX` the reading stands before spells, read past.
    fn code_unit(&mut self) -> Result<u32, Malformed> {
        let Some([b'\\', b'u', digits @ ..]) = self.text.get(self.at..self.at + 6) else {
            return Err(Malformed);
        };
        let mut unit = 0;
        for &digit in digits {
            unit = unit * 16 + char::from(digit).to_digit(16).ok_or(Malformed)?;
        }
        self.at += 6;
        Ok(unit)
    }
}

/// Write the body of `text` that starts at the byte `at`, which was read before to its end, in the
/// one spelling a string has ([`write_escaped`]): each escape as the character it names, which is
/// escaped only where that spelling escapes it.
pub(crate) fn write_body<S: Sink + ?Sized>(
    sink: &mut S,
    text: &str,
    at: usize,
) -> Result<(), S::Error> {
    let mut body = Body::at(text.as_bytes(), at);
    while let Ok(Some(piece)) = body.piece() {
        match piece {
            // A run holds nothing the spelling escapes.
            Piece::Run(run) => sink.put(&text[run])?,
            Piece::Char(named) => write_escaped(sink, named.encode_utf8(&mut [0; 4]))?,
        }
    }
    Ok(())
}

/// The bytes of the text a string's body says, its escapes read. The order of two texts by code
/// point is the order of these (RFC 3629, section 1), so `cmp` of two of them is the order of two
/// names (`ARCHITECTURE.md`, "JSON Object Key Order").
#[derive(Clone, Debug)]
pub(crate) struct Said<'t> {
    body: Body<'t>,
    /// The bytes of the character an escape named, and the ones of them that are left.
    named: [u8; 4],
    left: Range<usize>,
}

impl<'t> Said<'t> {
    /// The text the body that starts at the byte `at` of `text` says.
    pub(crate) fn at(text: &'t [u8], at: usize) -> Self {
        Self {
            body: Body::at(text, at),
            named: [0; 4],
            left: 0..0,
        }
    }
}

impl Iterator for Said<'_> {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        steps::add(1);
        if let Some(at) = self.left.next() {
            return Some(self.named[at]);
        }
        match self.body.text.get(self.body.at) {
            None | Some(b'"') => None,
            Some(b'\\') => {
                let named = self.body.escape().ok()?;
                self.left = 0..named.encode_utf8(&mut self.named).len();
                self.left.next().map(|at| self.named[at])
            }
            Some(&byte) => {
                self.body.at += 1;
                Some(byte)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{write_body, Body, Malformed, Piece, Said};
    use crate::SliceSink;

    /// Where the body of `text`, a string with its opening quotation mark, ends.
    fn end_of(text: &str) -> Result<usize, Malformed> {
        let mut body = Body::at(text.as_bytes(), 1);
        while body.piece()?.is_some() {}
        Ok(body.place())
    }

    /// Each escape of RFC 8259 is read, a UTF-16 pair as the one character it names, and written
    /// back in the one spelling a string has.
    #[test]
    fn an_escape_is_read_as_its_character_and_written_in_the_one_spelling() {
        for (text, spelled) in [
            (r#""""#, ""),
            (r#""plain""#, "plain"),
            (r#""\"\\\/\b\f\n\r\t""#, r#"\"\\/\b\f\n\r\t"#),
            (r#""a\u0061b""#, "aab"),
            (r#""\u0009\u000B\u001f""#, r"\t\u000b\u001f"),
            (
                r#""\u00e9\uD83D\uDE00\ud83d\ude00""#,
                "\u{e9}\u{1f600}\u{1f600}",
            ),
            (r#""\u0022\u005C""#, r#"\"\\"#),
            ("\"\u{7f}\u{e9}\u{1f600}\"", "\u{7f}\u{e9}\u{1f600}"),
        ] {
            assert_eq!(end_of(text), Ok(text.len() - 1), "{text}");
            let mut room = [0; 64];
            let mut sink = SliceSink::new(&mut room);
            write_body(&mut sink, text, 1).expect("the room holds it");
            assert_eq!(sink.written(), spelled.as_bytes(), "{text}");
        }
    }

    /// A string of no grammar is refused where it breaks it.
    #[test]
    fn a_string_that_breaks_the_grammar_is_refused() {
        for text in [
            "\"",
            "\"ab",
            "\"a\\\"",
            "\"a\u{1f}b\"",
            "\"a\tb\"",
            r#""\x41""#,
            r#""\u12""#,
            r#""\u12g4""#,
            r#""\u+123""#,
            r#""\ud800""#,
            r#""\udc00""#,
            r#""\ud800\u0041""#,
            r#""\ud800x""#,
            r#""\udc00\ud800""#,
        ] {
            assert_eq!(end_of(text), Err(Malformed), "{text:?}");
        }
        assert_eq!(
            Body::at(b"\"ab\"", 1).piece(),
            Ok(Some(Piece::Run(1..3))),
            "a run is given by its places"
        );
    }

    /// Two names are ordered by what they say, by code point, whatever escapes spell them: an
    /// order of the spellings puts `"` (written `\"`) past `#`, and one by UTF-16 units puts
    /// U+1F600 before U+FF5E.
    #[test]
    fn names_are_ordered_by_what_they_say() {
        use core::cmp::Ordering::{Equal, Greater, Less};
        for (left, right, order) in [
            (r#""a""#, r#""\u0061""#, Equal),
            (r#""""#, r#""""#, Equal),
            (r#""a""#, r#""ab""#, Less),
            (r#""\"""#, r##""#""##, Less),
            (r#""\n""#, r#"" ""#, Less),
            (r#""\ud83d\ude00""#, "\"\u{ff5e}\"", Greater),
            ("\"\u{1f600}\"", r#""\uff5e""#, Greater),
            ("\"\u{1f600}\"", r#""\ud83d\ude00""#, Equal),
        ] {
            let said = |text| Said::at(str::as_bytes(text), 1);
            assert_eq!(said(left).cmp(said(right)), order, "{left} beside {right}");
            assert_eq!(
                said(right).cmp(said(left)),
                order.reverse(),
                "{right} beside {left}"
            );
        }
    }
}
