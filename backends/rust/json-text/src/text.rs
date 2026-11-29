// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A string's one form in JSON text (`ARCHITECTURE.md`, "JSON Text").

use crate::Sink;

/// The escape of each code point below U+0020, by its value: the five short forms where RFC 8259
/// has one (section 7), and the six-character form in lowercase hex for the rest.
const CONTROL: [&str; 32] = [
    "\\u0000", "\\u0001", "\\u0002", "\\u0003", "\\u0004", "\\u0005", "\\u0006", "\\u0007", "\\b",
    "\\t", "\\n", "\\u000b", "\\f", "\\r", "\\u000e", "\\u000f", "\\u0010", "\\u0011", "\\u0012",
    "\\u0013", "\\u0014", "\\u0015", "\\u0016", "\\u0017", "\\u0018", "\\u0019", "\\u001a",
    "\\u001b", "\\u001c", "\\u001d", "\\u001e", "\\u001f",
];

/// Write `text` as the body of a JSON string, escaped and unquoted: `"` and `\` by a reverse
/// solidus, each code point below U+0020 as `CONTROL` spells it, and everything else, U+007F
/// and every code point past U+007F included, as the UTF-8 it already is.
///
/// Each run of bytes that needs no escape is one piece, so the sink is handed at most two pieces
/// per escaped byte and one more, and every byte of `text` is read once.
pub fn write_escaped<S: Sink + ?Sized>(sink: &mut S, text: &str) -> Result<(), S::Error> {
    let mut plain = 0;
    for (at, byte) in text.bytes().enumerate() {
        let escape = match byte {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            0x00..=0x1F => CONTROL[usize::from(byte)],
            _ => continue,
        };
        // Every byte escaped is ASCII, so the run before it ends, and the next begins, on a
        // character boundary.
        if plain < at {
            sink.put(&text[plain..at])?;
        }
        sink.put(escape)?;
        plain = at + 1;
    }
    if plain < text.len() {
        sink.put(&text[plain..])?;
    }
    Ok(())
}

/// Write `text` as a JSON string: [`write_escaped`] between two quotation marks.
pub fn write_quoted<S: Sink + ?Sized>(sink: &mut S, text: &str) -> Result<(), S::Error> {
    sink.put("\"")?;
    write_escaped(sink, text)?;
    sink.put("\"")
}
