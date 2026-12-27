// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The conventions a name is written in: snake_case, camelCase, PascalCase and
//! UPPER_SNAKE_CASE, and how a name that is written in none of them is cut into
//! the words of one.
//!
//! What a language makes of the outcome, a keyword it reserves or a character
//! it admits in no identifier, is [`crate::member_spelling`]'s.

use regex::Regex;
use std::sync::LazyLock;

/// Splits on dot, underscore, or hyphen — used for PascalCase, camelCase, event variants.
static RE_DELIMITERS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[._\-]").unwrap());

/// Splits on underscore or hyphen only (no dot) — used for state variants, state/event class names.
pub(crate) static RE_WORD_DELIMITERS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[_\-]").unwrap());

/// Capitalize the first character of a string.
pub fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// Convert identifier to snake_case for Rust function/variable/module names.
pub fn to_snake_case(name: String) -> String {
    if name.is_empty() {
        return "empty".to_string();
    }
    let name = name.replace(['.', '-'], "_");
    // Insert underscore before uppercase letters preceded by lowercase/digit
    // (Rust regex doesn't support lookaround, so we build manually)
    let mut result = String::with_capacity(name.len() + 4);
    let chars: Vec<char> = name.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if i > 0 && ch.is_ascii_uppercase() {
            let prev = chars[i - 1];
            if prev.is_ascii_lowercase() || prev.is_ascii_digit() {
                result.push('_');
            }
        }
        result.push(ch);
    }
    result.to_lowercase()
}

/// Convert identifier to UPPER_SNAKE_CASE for macros, constant names, and
/// `_MAX_BYTES`-style enclosing-scope references in generated code.
pub fn to_upper_snake_case(name: String) -> String {
    to_snake_case(name).to_uppercase()
}

/// Convert identifier to PascalCase for Rust struct/enum/variant names.
pub fn to_pascal_case(name: String) -> String {
    if name.is_empty() {
        return "Empty".to_string();
    }
    RE_DELIMITERS
        .split(&name)
        .map(|p| {
            if p.is_empty() {
                String::new()
            } else {
                capitalize_first(p)
            }
        })
        .collect()
}

/// [`to_pascal_case`] with its first letter lowered: the unexported field a
/// Go value printed from its plan holds an element in, behind the exported
/// method of the Pascal name. Lowering the first letter of distinct Pascal
/// names keeps them distinct.
pub fn to_lower_pascal_case(name: String) -> String {
    let pascal = to_pascal_case(name);
    let mut chars = pascal.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => pascal,
    }
}

/// Convert identifier to camelCase for Kotlin property names.
pub fn to_camel_case(name: String) -> String {
    if name.is_empty() {
        return String::new();
    }
    let parts: Vec<&str> = RE_DELIMITERS.split(&name).collect();
    let mut result = String::new();
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() {
            continue;
        }
        if i == 0 {
            result.push_str(p);
        } else {
            result.push_str(&capitalize_first(p));
        }
    }
    result
}
