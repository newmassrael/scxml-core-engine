// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! JSON text as SCE writes it on every engine, the one writer of the Rust crates
//! (docs/adr/0163, D13).
//!
//! - A string is written in one form ([`write_escaped`], [`write_quoted`]; `ARCHITECTURE.md`,
//!   "JSON Text"): `"` and `\` escaped, the five short forms `\b \f \n \r \t`, every other
//!   U+0000-U+001F as `\u00xx` in lowercase hex, and everything else as the UTF-8 it already is.
//!   `tests/json_text/string_escape.json` holds the cases.
//! - A float is written as the fewest decimal digits that read back as the same value in its own
//!   format, of that many the nearest (Steele and White, PLDI 1990), placed by ECMAScript's
//!   Number::toString from the count `k` of those digits and the exponent `n` of the point:
//!   decimal notation when `-6 < n <= 21`, and `d[.ddd]e[+-]p` otherwise ([`write_f64`],
//!   `ARCHITECTURE.md`, "JSON Number Text"; `tests/json_text/real_text.json`). A `float32` is
//!   written from its own binary32 digits and not from a binary64's ([`write_f32`],
//!   docs/adr/0163, D9; `tests/json_text/float32_text.json`): `0.1` is `0.1`, where the binary64
//!   that holds the same value is `0.10000000149011612`.
//!
//! # Sinks
//!
//! A writer hands its text to a [`Sink`] in pieces, each a whole UTF-8 text, and stops at the
//! first piece the sink does not take. [`Measure`] counts the bytes and takes every piece, so a
//! text can be measured before it is written; [`SliceSink`] writes into a buffer the caller lends
//! and refuses the piece that does not fit ([`Full`]). With the feature `alloc`, a `String` is a
//! sink that takes every piece. A writer's cost is linear in what it writes: each byte of a text is
//! read once, and a float's digits are at most seventeen.
//!
//! ```
//! let mut buffer = [0u8; 32];
//! let mut sink = sce_json_text::SliceSink::new(&mut buffer);
//! sce_json_text::write_quoted(&mut sink, "a\tb").unwrap();
//! sce_json_text::write_f32(&mut sink, 0.1).unwrap();
//! assert_eq!(sink.written(), b"\"a\\tb\"0.1");
//! ```

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

mod number;
mod sink;
mod text;

pub use number::{write_f32, write_f64};
pub use sink::{Full, Measure, Sink, SliceSink};
pub use text::{write_escaped, write_quoted};
