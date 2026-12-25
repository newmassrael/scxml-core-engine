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
//! - A number of a JSON text of unknown shape is written by the digits of its exact decimal value,
//!   all of them, never through a double (docs/adr/0163, "Amendment (2026-12-25)", A2), in the
//!   float's placement. It is written where such a text is read, by [`object`], the one reader of a
//!   JSON object no schema declares: it writes the object's canonical text, which is one text for
//!   one value, and refuses a text past the bounds of its type.
//!   `tests/json_text/json_object.json` holds the cases.
//!
//! # Depth
//!
//! Every reader of JSON text SCE has, on every engine, reads it to one depth ([`MAX_DEPTH`]).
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

mod body;
mod exact;
mod number;
pub mod object;
mod sink;
mod steps;
mod text;

pub use number::{write_f32, write_f64};
pub use sink::{Full, Measure, Sink, SliceSink};
pub use text::{write_escaped, write_quoted};

/// The most containers a JSON text nests that any runtime reads: an object or an array that would
/// stand in `MAX_DEPTH` others is refused as it opens (docs/adr/0087, "Amendment (2026-12-25)").
/// RFC 8259 (section 9) lets a reader set the limit.
///
/// It is one number on every runtime, since a state one saves another reads and a delivery one
/// refuses every other refuses, and 64 because a C11 machine writes and reads its state with one
/// bit of a `uint64_t` for each container it stands in (`SCE_JSON_MAX_DEPTH`,
/// `sce/saved_json.h`). The shared cases at the bound and one past it
/// (`tests/json_text/payload_refusal.json`) hold each runtime to it.
///
/// Written here once for the Rust crates: the runtime's reader refuses by it
/// (`sce_rust_runtime::json::MAX_DEPTH`), and the generator refuses a type whose value would stand
/// past it where a machine reads one back, in a delivery or in a saved state, so no machine is
/// built whose values that reader refuses for their type (`sce_build::forge::json_depth`). The
/// generator links no runtime for the number, which this crate, beside the text it bounds, gives
/// both.
pub const MAX_DEPTH: usize = 64;
