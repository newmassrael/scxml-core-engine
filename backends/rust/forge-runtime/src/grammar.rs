// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The grammars a value of the language is written in, each by one walker over a
//! plan of the value's type the build folds and the generator prints as tables
//! (docs/adr/0163, D6): no code is generated per type.
//!
//! The way to a place of a value, and the RFC 6901 pointer it is written as,
//! are the one each walker names a refusal by (D6), so they are kept here.

use sce_json_text::{Measure, Sink};
use sce_portable_bytes::{CapacityExceeded, ListStorage, SceString};

pub mod json;
#[cfg(feature = "grammar-text")]
pub mod text;

/// One step of the way into a value: a member's name or a list's index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Member(&'static str),
    Index(usize),
}

/// `place` as an RFC 6901 pointer, `~` written `~0` and `/` written `~1`, by
/// whole tokens: a token that does not fit what is left of `P` ends it. The
/// build holds `P` to the longest pointer to a place a refusal can name, so
/// every pointer fits.
pub(crate) fn pointer<const P: usize, S: ListStorage>(place: &[Step]) -> SceString<P, S> {
    let mut pointer = SceString::new();
    for step in place {
        let mut measure = Measure::new();
        write_token(&mut measure, *step).unwrap_or_else(|never| match never {});
        if pointer.as_str().len().saturating_add(measure.len()) > P {
            break;
        }
        if write_token(&mut Place(&mut pointer), *step).is_err() {
            break;
        }
    }
    pointer
}

/// A text place as a sink: each piece appended, and one past its bound refused.
pub(crate) struct Place<'p, const N: usize, S: ListStorage>(pub(crate) &'p mut SceString<N, S>);

impl<const N: usize, S: ListStorage> Sink for Place<'_, N, S> {
    type Error = CapacityExceeded;

    fn put(&mut self, text: &str) -> Result<(), CapacityExceeded> {
        self.0.try_push_str(text)
    }
}

/// The digits of `magnitude`.
pub(crate) fn write_digits<K: Sink + ?Sized>(
    sink: &mut K,
    mut magnitude: u64,
) -> Result<(), K::Error> {
    let mut buffer = [0u8; 20];
    let mut at = buffer.len();
    loop {
        at -= 1;
        buffer[at] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 {
            break;
        }
    }
    // Every byte written is an ASCII digit, so the default is never taken.
    sink.put(core::str::from_utf8(&buffer[at..]).unwrap_or_default())
}

/// One reference token of a pointer, after its `/` (RFC 6901, section 3).
fn write_token<K: Sink + ?Sized>(sink: &mut K, step: Step) -> Result<(), K::Error> {
    sink.put("/")?;
    match step {
        Step::Index(index) => write_digits(sink, index as u64),
        Step::Member(name) => {
            let mut plain = 0;
            for (at, byte) in name.bytes().enumerate() {
                let escape = match byte {
                    b'~' => "~0",
                    b'/' => "~1",
                    _ => continue,
                };
                // `~` and `/` are ASCII, so each run ends on a character boundary.
                if plain < at {
                    sink.put(&name[plain..at])?;
                }
                sink.put(escape)?;
                plain = at + 1;
            }
            if plain < name.len() {
                sink.put(&name[plain..])?;
            }
            Ok(())
        }
    }
}
