// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How a generated Rust test writes a byte string in the canonical form of the test
//! log (docs/SCE_TEST_PROFILE.md §12.5): a field of a record, and a message of the
//! octets message type, which a machine that sends one writes as well.

/// The writers of the canonical form of a value in the test log, in the
/// profile's Rust runtime (`backends/rust/runtime/src/test/canonical.rs`).
pub const CANONICAL: &str = "::sce_rust_runtime::test::canonical";

/// The canonical form of the byte string `value` reads: what a field of a record
/// and a message of the octets message type are both written as.
pub fn rust_canonical_bytes(value: &str) -> String {
    format!("{CANONICAL}::bytes({value}.as_slice())")
}

/// The writer of the canonical form of a message of the octets message type
/// (docs/adr/0102, amendment of 2026-12-23) whose value the template unit
/// `unit` builds: a closure over the unit's `Value`, a byte string, written as
/// every byte string is ([`rust_canonical_bytes`]).
pub(crate) fn rust_octets_canonical(unit: &str) -> String {
    format!("|value: &{unit}::Value| {}", rust_octets_written())
}

/// The canonical form of `value`, a message of the octets message type: a byte
/// string's, as [`rust_octets_canonical`] writes it of a template's value. It
/// names no type another document declares, so no option of the build changes it.
pub fn rust_octets_written() -> String {
    rust_canonical_bytes("value")
}
