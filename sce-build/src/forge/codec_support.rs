// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which constructs of a codec each backend prints, and so which it refuses by
//! name (docs/adr/0100).

/// Whether the backend of `lang` prints a variant's refusals (docs/adr/0100
/// §2): a decode that refuses a tag a `<sce:refuse>` in force covers with
/// `TagRefused`, the rule's ordinal kept where the frame was read from, and a
/// default arm whose tag leaves those tags out. The Rust printer prints them, a
/// refusal under a feature under its `#[cfg]`; every other backend refuses a
/// codec that states one by name (`forge::generator::own_variant_refusal_refusal`) until its
/// step of docs/adr/0100.
pub fn prints_variant_refusal(lang: crate::language::Language) -> bool {
    matches!(lang, crate::language::Language::Rust)
}

/// Whether the backend of `lang` prints a list that ends before a byte its
/// element names no arm for (`<sce:repeat until="unmatched">`, docs/adr/0100
/// §5), and the decode of a variant on a peeked byte with no default that
/// answers a tag no arm names with `TagUnmatched`, the outcome that list reads
/// as its end. The Rust printer prints both; every other backend refuses a
/// codec that holds either by name (`forge::generator::own_until_unmatched_refusal`).
pub fn prints_until_unmatched(lang: crate::language::Language) -> bool {
    matches!(lang, crate::language::Language::Rust)
}

/// Whether the backend of `lang` prints a fixed value (docs/adr/0100 §3): an
/// element the document fixes, which the encode writes from the declaration,
/// the decode holds a frame to, and no member of the backend's value holds.
/// The Rust, the C++ and the Python printer print one, and the C11, the Go,
/// the Kotlin and the Swift printer in the encode each prints from a codec's
/// plan, refusing by name a codec whose plan it does not lower
/// (`forge::generator::fixed_value_unprinted`). Every backend prints one, so no codec is
/// refused for fixing a value alone; the answer is kept per backend, as the
/// rows of the other constructs are, for a backend still to come.
pub fn prints_fixed_value(lang: crate::language::Language) -> bool {
    match lang {
        crate::language::Language::Rust
        | crate::language::Language::C11
        | crate::language::Language::Cpp
        | crate::language::Language::Go
        | crate::language::Language::Kotlin
        | crate::language::Language::Python
        | crate::language::Language::Swift => true,
    }
}

/// Whether the backend of `lang` prints a value constraint (docs/adr/0100 §6):
/// a range of an integer field or a byte string that holds a byte that is not
/// zero, which the decode refuses a frame for when it reads the field and the
/// encode refuses a value for before it writes a byte. The Rust printer prints
/// one (`forge::generator::value_check_stmt`, `rust_source`'s `value_checks`), and so does the
/// C11 printer in a codec it prints from its plan (`c11_source`), refusing by
/// name one it does not (`forge::generator::value_constraint_unprinted`); a codec that states
/// one is refused by name on every other backend.
pub fn prints_value_constraint(lang: crate::language::Language) -> bool {
    match lang {
        crate::language::Language::Rust | crate::language::Language::C11 => true,
        crate::language::Language::Cpp
        | crate::language::Language::Go
        | crate::language::Language::Kotlin
        | crate::language::Language::Python
        | crate::language::Language::Swift => false,
    }
}
