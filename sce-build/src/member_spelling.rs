// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! §scxml-3.14: how generated code spells the member that stands for a state
//! or an event, in each target language: the convention of the language and,
//! where the name written in it is no identifier there, what is added to it.
//!
//! [`crate::member_names`] holds the names of a document to stay apart in
//! every spelling given here.

use crate::language_words::SWIFT_WORDS_AFTER_A_DOT;
use crate::letter_case::{capitalize_first, to_camel_case, to_pascal_case, RE_WORD_DELIMITERS};
use std::borrow::Cow;

/// Convert dot-separated SCXML event name to Rust enum variant PascalCase:
/// [`to_pascal_case`], with a keyword escaped as [`pascal_member`] says.
pub fn to_event_variant(name: String) -> String {
    pascal_member(to_pascal_case(name))
}

/// A document name spelled PascalCase as the member of a generated type — a
/// Rust variant, a Kotlin object or enum entry, the tail of a Go constant —
/// with a keyword escaped.
///
/// A PascalCase spelling begins with a capital or a digit, so of the words
/// the backends that write it bare reserve (Rust and Kotlin), only Rust's
/// `Self` can be one: a state `self` was the variant `Self`, which does not
/// parse. `r#Self` is no identifier either (Rust refuses the raw form of
/// `self`, `Self`, `super` and `crate`), so the escape is a trailing `_`.
///
/// A spelling that is no identifier at all is made one by
/// [`joined_identifier`]: an event `1x` is `_1x`, a state `_` is `_Blank`.
///
/// No escape can meet another name: [`to_pascal_case`] drops every `_` it
/// reads, so no name of a document is spelled with one, and the three escapes
/// put it where no other does (after a word, before a digit, before
/// `Blank`). Every site that writes such a member calls this one spelling,
/// Go's and Kotlin's included, so a member is named alike where it is
/// declared and wherever it is used.
fn pascal_member(spelled: String) -> String {
    let reserved = |language| crate::reader_names::is_reserved_word(language, &spelled);
    if reserved(crate::language::Language::Rust) || reserved(crate::language::Language::Kotlin) {
        format!("{spelled}_")
    } else {
        joined_identifier(spelled, "Blank")
    }
}

/// A spelling that joins a name's words with nothing (PascalCase, lowerCamel)
/// as an identifier.
///
/// An event token may begin with a digit where an XML Name may not (an event
/// `1x`, the second token of `DIGIT.0`), and a state's first word may be `_`
/// and a digit (`_1`), so the joined spelling can begin with a digit: it is
/// written after a `_` (`_1x`). A name made of delimiters alone (`_`, `_-_`,
/// `_._`) has no word left and joins to nothing: it is `_` and `blank`. Two
/// such names are one member, and refused as any two names one backend folds
/// together are (`crate::member_names`). The joined spelling holds no `_`, so
/// neither escape is ever the spelling of another name.
fn joined_identifier(spelled: String, blank: &str) -> String {
    match spelled.chars().next() {
        None => format!("_{blank}"),
        Some(first) if first.is_ascii_digit() => format!("_{spelled}"),
        Some(_) => spelled,
    }
}

/// Convert SCXML state ID to Rust enum variant PascalCase.
///
/// Splits on `.` as well as `_` and `-`, exactly as an event variant does:
/// all three are legal in an XML Name and none in a Rust, Go or Kotlin
/// identifier. It used to split on `_` and `-` only, a leftover of byte
/// parity with an earlier generator, and a state `a.b` became the variant
/// `A.b` in Rust, Go and Kotlin, none of which compiled (measured
/// 2026-09-29; `sce-build/tests/generated_names.rs`). A keyword is escaped as
/// [`pascal_member`] says: a state `self` is the variant `Self_`.
pub fn to_state_variant(name: String) -> String {
    pascal_member(to_pascal_case(name))
}

/// A state id or an event name as the case of a Swift enum: lowerCamel, the
/// spelling `crate::scxml_identifier` and `crate::reader_names` hold a document
/// name against for this backend.
///
/// A name Swift reserves is written in backticks, which declare it and name it
/// again wherever the template writes it (`case `break``, `.`break``): an event a
/// document calls `break` is a case, not a refusal.
///
/// Except the words in [`SWIFT_WORDS_AFTER_A_DOT`]: the template names a case
/// after a `.` (`.idle`, `State.idle`), and there Swift's grammar gives each of
/// them a meaning of its own, which a backtick is not known to reach (an enum
/// case `init` is read as the initializer where a leading dot names it). Each
/// is spelled with a trailing `_`, a name and no word: a state `self` is the
/// case `self_`. [`to_camel_case`] drops every `_` it reads, so no other name
/// of a document is spelled so, and the escape cannot meet another case.
///
/// A spelling that is no identifier at all is made one as
/// [`joined_identifier`] says: an event `1x` is the case `_1x`, a state `_`
/// the case `_blank`.
pub fn to_swift_variant(name: String) -> String {
    let spelled = to_camel_case(name);
    if SWIFT_WORDS_AFTER_A_DOT.contains(&spelled.as_str()) {
        format!("{spelled}_")
    } else if crate::reader_names::is_reserved_word(crate::language::Language::Swift, &spelled) {
        format!("`{spelled}`")
    } else {
        joined_identifier(spelled, "blank")
    }
}

/// Capitalize state/event names for C++ enums.
///
/// `.` and `-` are written `_` first: both are legal in an XML Name and in
/// an event name (§scxml-3.12.1), and neither in a C++ identifier. Event
/// names always had this; state ids did not, and a state `door-open` was
/// declared `Door-open`, which clang-format then printed as `Door - open`
/// (measured 2026-09-29; `sce-build/tests/generated_names.rs`).
///
/// A spelling a C++ translation unit cannot declare is written after an `m`
/// ([`cpp_member`]).
pub fn capitalize_state(name: String) -> String {
    let name = name.replace(['.', '-'], "_");
    if name.is_empty() {
        return "Empty".to_string();
    }
    let spelled = match name.to_lowercase().as_str() {
        "pass" => "Pass".to_string(),
        "fail" => "Fail".to_string(),
        _ => capitalize_first(&name),
    };
    cpp_member(spelled)
}

/// A capitalised C++ member, escaped where the translation unit cannot
/// declare it.
///
/// No C++ keyword begins with a capital, but the preprocessor runs first: an
/// event `EOF` would be the enumerator `Event::(-1)`, and a state `__LINE__`
/// a number. A spelling that is a macro the C library headers define or a
/// name the standard reserves to the implementation
/// (`crate::reader_names::is_reserved_word`), or that begins with a digit (an
/// event `1x`), is written after an `m`: `mEOF`, `m__LINE__`, `m1x`. The
/// capitalised spelling begins with a capital, a digit or `_` and never with
/// a lower-case letter, so the escape is never the spelling of another name.
fn cpp_member(spelled: String) -> String {
    let leading_digit = spelled.starts_with(|c: char| c.is_ascii_digit());
    if leading_digit
        || crate::reader_names::is_reserved_word(crate::language::Language::Cpp, &spelled)
    {
        format!("m{spelled}")
    } else {
        spelled
    }
}

/// An SCXML event name as a member of the C++ `Event` enum — spelled as a
/// state is. A named filter rather than the chain each template used to
/// spell, because [`crate::member_names`] has to ask exactly this question
/// of every name before the document is accepted.
pub fn to_cpp_event_variant(name: Cow<'_, str>) -> String {
    capitalize_state(name.into_owned())
}

/// An SCXML name as the part it contributes to a C11 upper-case symbol:
/// `<PREFIX><MACHINE>_STATE_<ID>`, `…_EVENT_<NAME>`, `…_HIST_<ID>`.
///
/// Upper-cased, with `.` and `-` — legal in an XML Name and an event name,
/// legal in no C identifier — written `_`. One function for every such
/// symbol rather than the filter chain the C11 templates used to repeat,
/// because [`crate::member_names`] has to ask exactly this question of every
/// name before the document is accepted: two names that spell one symbol
/// declare one enumerator twice.
pub fn to_c11_upper_ident(name: Cow<'_, str>) -> String {
    name.to_uppercase().replace(['-', '.'], "_")
}

/// The same part of a C11 lower-case symbol (a per-state function name).
/// Kept beside [`to_c11_upper_ident`] because the two fold names together
/// the same way only for ASCII: Unicode case mapping is not symmetric.
pub fn to_c11_lower_ident(name: Cow<'_, str>) -> String {
    name.to_lowercase().replace(['-', '.'], "_")
}

/// Convert dot-separated SCXML event name to Kotlin nested class reference.
pub fn to_event_class_name(name: String) -> String {
    if name.is_empty() {
        return "Empty".to_string();
    }
    name.split('.')
        .map(to_kotlin_event_segment)
        .collect::<Vec<_>>()
        .join(".")
}

/// One dot-separated token of an event name (§scxml-3.12.1) as the Kotlin
/// class it becomes: `door.open` is `Door.Open`, one nested type per token.
///
/// The event tree (`kotlin::render_event_tree`) declares these
/// classes and [`to_event_class_name`] refers to them, so both spell a token
/// here — two spellings would declare one class and name another.
///
/// A token may begin with a digit (`DIGIT.0`) or be delimiters alone (`_`),
/// and a class name may be neither, so the spelling is made an identifier as
/// [`joined_identifier`] says: `DIGIT.0` is `DIGIT._0`, a token `_` is
/// `_Blank`. No Kotlin keyword begins with a capital, so no token needs a
/// keyword escape.
pub fn to_kotlin_event_segment(segment: &str) -> String {
    let joined = RE_WORD_DELIMITERS
        .split(segment)
        .map(|p| {
            if p.is_empty() {
                String::new()
            } else {
                capitalize_first(p)
            }
        })
        .collect::<String>();
    joined_identifier(joined, "Blank")
}

/// Convert SCXML state ID to Kotlin PascalCase class name: the spelling of
/// [`to_state_variant`], keyword escape included.
pub fn to_state_class_name(name: String) -> String {
    to_state_variant(name)
}

/// Convert an SCXML identifier (state id / event name) into a Python `IntEnum`
/// member name. The result is UPPER_SNAKE_CASE with `.` / `-` mapped to `_`.
///
/// Example: `"temp_high"` → `"TEMP_HIGH"`, `"error.execution"` → `"ERROR_EXECUTION"`,
/// `"passingState"` → `"PASSING_STATE"`. Empty input maps to `"EMPTY"`.
/// A name that starts with a digit gets an underscore prefix so the resulting
/// member is a valid identifier. No keyword of Python is written in capitals,
/// and of its soft keywords only `_` can be spelled, which names a member as
/// any name does. A spelling `Enum` reads as no member is escaped as
/// [`python_enum_member`] says.
pub fn to_python_const(name: String) -> String {
    if name.is_empty() {
        return "EMPTY".to_string();
    }
    let name = name.replace(['.', '-'], "_");
    let chars: Vec<char> = name.chars().collect();
    let mut result = String::with_capacity(name.len() + 4);
    for (i, &ch) in chars.iter().enumerate() {
        if i > 0 && ch.is_ascii_uppercase() {
            let prev = chars[i - 1];
            if prev.is_ascii_lowercase() || prev.is_ascii_digit() {
                result.push('_');
            }
        }
        result.push(ch);
    }
    let upper = result.to_uppercase();
    let prefixed = if upper.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("_{upper}")
    } else {
        upper
    };
    // Avoid collisions with the manually-injected `NULL` sentinel.
    if prefixed == "NULL" {
        return "NULL_".to_string();
    }
    python_enum_member(prefixed)
}

/// An `UPPER_SNAKE` spelling as an ordinary member of a Python `Enum`.
///
/// `Enum` reads three forms of name in a class body as something other than
/// a member: a `_sunder_` name is refused unless it is one `Enum` gives a
/// meaning (`_order_`), a `__dunder__` name is an attribute, and a `__private`
/// name is mangled to `_<Class>__private` and then left out. A state `_x_`
/// is spelled the first (`_X_`), and so is an event `1x_` once the leading
/// digit is written after a `_` (`_1X_`). Each such spelling, and every one
/// that begins `__`, is written after an `m`: `m_X_`, `m__X`. The
/// `UPPER_SNAKE` spelling holds no lower-case letter, so the
/// escape is never the spelling of another name. The lower-case name `Enum`
/// refuses as a member, `mro`, is none it can spell.
fn python_enum_member(spelled: String) -> String {
    let sunder_or_dunder = spelled.len() > 2 && spelled.starts_with('_') && spelled.ends_with('_');
    if sunder_or_dunder || spelled.starts_with("__") {
        format!("m{spelled}")
    } else {
        spelled
    }
}

/// The member a state, a history or an event becomes in each backend is an
/// identifier the backend can declare, whatever conforming name it is.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pascal_member_escapes_a_keyword_a_leading_digit_and_a_blank() {
        assert_eq!(to_state_variant("self".to_string()), "Self_");
        assert_eq!(to_event_variant("Self".to_string()), "Self_");
        assert_eq!(to_event_variant("1x".to_string()), "_1x");
        assert_eq!(to_state_variant("_1".to_string()), "_1");
        assert_eq!(to_state_variant("_".to_string()), "_Blank");
        assert_eq!(to_state_variant("_-_".to_string()), "_Blank");
        // A name no rule touches is spelled as it always was.
        assert_eq!(to_state_variant("door-open".to_string()), "DoorOpen");
        assert_eq!(to_event_variant("DIGIT.0".to_string()), "DIGIT0");
        assert_eq!(to_state_class_name("self".to_string()), "Self_");
    }

    #[test]
    fn a_kotlin_event_token_escapes_a_leading_digit_and_a_blank() {
        assert_eq!(to_kotlin_event_segment("0"), "_0");
        assert_eq!(to_kotlin_event_segment("_"), "_Blank");
        assert_eq!(to_kotlin_event_segment("open"), "Open");
        // No Kotlin keyword is capitalised, and the `Self` an event that is
        // also a prefix declares stays a collision `member_names` refuses.
        assert_eq!(to_kotlin_event_segment("self"), "Self");
    }

    #[test]
    fn a_swift_case_escapes_what_a_backtick_does_not_reach() {
        assert_eq!(to_swift_variant("self".to_string()), "self_");
        assert_eq!(to_swift_variant("init".to_string()), "init_");
        assert_eq!(to_swift_variant("Type".to_string()), "Type_");
        assert_eq!(to_swift_variant("break".to_string()), "`break`");
        assert_eq!(to_swift_variant("1x".to_string()), "_1x");
        assert_eq!(to_swift_variant("_".to_string()), "_blank");
        assert_eq!(to_swift_variant("doorOpen".to_string()), "doorOpen");
    }

    #[test]
    fn a_cpp_member_escapes_what_the_preprocessor_would_expand() {
        for (name, spelled) in [
            ("EOF", "mEOF"),
            ("NULL", "mNULL"),
            ("INFINITY", "mINFINITY"),
            ("EXIT_SUCCESS", "mEXIT_SUCCESS"),
            ("TRUE", "mTRUE"),
            ("SIGINT", "mSIGINT"),
            ("INT32_MAX", "mINT32_MAX"),
            ("UINT_LEAST8_MAX", "mUINT_LEAST8_MAX"),
            ("DBL_EPSILON", "mDBL_EPSILON"),
            ("PRId64", "mPRId64"),
            ("__LINE__", "m__LINE__"),
            ("_Bool", "m_Bool"),
            ("1x", "m1x"),
        ] {
            assert_eq!(capitalize_state(name.to_string()), spelled, "{name}");
        }
        // The lower-case macros cannot be a capitalised member at all.
        assert_eq!(capitalize_state("errno".to_string()), "Errno");
        assert_eq!(capitalize_state("stdin".to_string()), "Stdin");
        assert_eq!(capitalize_state("assert".to_string()), "Assert");
        // A name nothing reserves, as it always was.
        for (name, spelled) in [
            ("idle", "Idle"),
            ("_x", "_x"),
            ("_1", "_1"),
            ("_", "_"),
            ("EOFX", "EOFX"),
            ("pass", "Pass"),
        ] {
            assert_eq!(capitalize_state(name.to_string()), spelled, "{name}");
        }
        assert_eq!(to_cpp_event_variant(Cow::Borrowed("EOF")), "mEOF");
    }

    #[test]
    fn a_python_member_is_never_a_name_enum_reads_as_something_else() {
        for (name, spelled) in [
            ("_x_", "m_X_"),
            ("__x__", "m__X__"),
            ("__x", "m__X"),
            ("1x_", "m_1X_"),
            ("__", "m__"),
        ] {
            assert_eq!(to_python_const(name.to_string()), spelled, "{name}");
        }
        for (name, spelled) in [
            ("_x", "_X"),
            ("1x", "_1X"),
            ("_", "_"),
            ("idle", "IDLE"),
            ("null", "NULL_"),
        ] {
            assert_eq!(to_python_const(name.to_string()), spelled, "{name}");
        }
    }
}
