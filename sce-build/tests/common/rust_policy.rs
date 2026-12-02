// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! How a generated Rust policy starts its fields, as the tests that read the
//! generated text find it.
//!
//! The policy is built where it lives (docs/adr/0175, D1): `build_in_place`
//! writes each field through its own address in a call of its own, so the value
//! a field starts at stands in the closure of that call, not in a `let` of the
//! constructor. A variable an initial value declared after it reads is the one
//! exception, held as a local until the last write; a test that reads such a
//! variable's start reads the `let` itself.

#![allow(dead_code)]

/// The start of the write of the policy field `field` where the machine is
/// built, up to the closure's body: what follows it is the value the field
/// starts at, then `);`.
pub fn put_of(field: &str) -> String {
    format!("::sce_rust_runtime::place::put(::core::ptr::addr_of_mut!((*sce_policy).{field}), || ")
}
