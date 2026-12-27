// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The words of a target language that a generated name may not take as they
//! are, and whether a text of that language names a word.

/// Rust 2021 edition reserved keywords — must be escaped with `r#` prefix
pub const RUST_KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "async", "await", "dyn", // Reserved for future use
    "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized",
    "virtual", "yield", "try", "union",
];

/// Whether the Rust text `text` names `name` bare: as a whole word, and not a
/// field, a method or a path segment of something else (`filters::reads_name`); a
/// generated unit imports a name where its code names it so
/// (`rust_view::keep_named_uses`).
pub fn names_word(text: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let in_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let bytes = text.as_bytes();
    text.match_indices(name).any(|(at, _)| {
        let before = at.checked_sub(1).map(|i| bytes[i]);
        let after = bytes.get(at + name.len()).copied();
        !before.is_some_and(|b| in_word(b) || b == b'.' || b == b':') && !after.is_some_and(in_word)
    })
}

/// Go reserved keywords — must be escaped with `_` suffix
pub const GO_KEYWORDS: &[&str] = &[
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "type",
    "var",
];

/// The reserved words Swift's grammar reads after a `.`: `.self` (a postfix
/// self expression), `.init` (an initializer expression), `.Type` and
/// `.Protocol` (a metatype), and `Self`, the type an enum's own body names
/// itself by.
pub(crate) const SWIFT_WORDS_AFTER_A_DOT: &[&str] = &["Protocol", "Self", "Type", "init", "self"];
