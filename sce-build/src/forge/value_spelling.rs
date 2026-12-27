// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How each target language spells a value a forge document writes, the value a
//! type has before one is given to it, and the value that is absent.

use crate::forge::model::SceType;
use crate::literal_escape;

/// One member of a C++ aggregate initialized by position (docs/adr/0059,
/// section 5): `value`, with the member's name beside it as a comment the
/// compiler does not read. C++17 has no designated initializer, so what places
/// a value in its member is its position, which is the declaration's order.
pub(crate) fn cpp_positional_member(member: &str, value: &str) -> String {
    format!("/*{member}=*/{value}")
}

/// The inside of a C++ aggregate initializer by position: `members` holds every
/// member of the aggregate, in the order it is declared, each with its value. A
/// member cannot be left out, because a position cannot be skipped: one the
/// initializer did not give would take the next one's value.
pub fn cpp_positional_init<M: AsRef<str>, V: AsRef<str>>(members: &[(M, V)]) -> String {
    members
        .iter()
        .map(|(member, value)| cpp_positional_member(member.as_ref(), value.as_ref()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// C11 literal formatter. Mirrors `cpp_literal` exactly for the
/// shapes the transform fixtures exercise (decimal-integer-to-float
/// `.0` promotion, `f`
/// suffix for Float32). C and C++ accept the same literal grammar at
/// this level.
pub(crate) fn c_literal(text: &str, ty: &SceType) -> String {
    match ty {
        SceType::Float32 if looks_like_int(text) => format!("{text}.0f"),
        SceType::Float32 => format!("{text}f"),
        SceType::Float64 if looks_like_int(text) => format!("{text}.0"),
        _ => text.to_string(),
    }
}

/// The value a Swift field of `ty` holds before anything is written to it: the
/// zero a record of that type stands on, spelled as a Swift literal. One answer for
/// the struct a schema declares, the one a machine holds a record in and the one a
/// machine holds an event's payload in, so a value built whole from `init()` is the
/// same value in all three.
pub fn swift_zero_value(ty: &SceType) -> &'static str {
    match ty {
        SceType::Bool => "false",
        SceType::String => "\"\"",
        SceType::Bytes => "[]",
        SceType::Float32 | SceType::Float64 => "0.0",
        SceType::Uint8
        | SceType::Uint16
        | SceType::Uint32
        | SceType::Uint64
        | SceType::Int8
        | SceType::Int16
        | SceType::Int32
        | SceType::Int64 => "0",
        // An enum's zero is its first case, in the type the document that holds it
        // names (`<type>.allCases[0]`), which only that document can spell.
        SceType::Enum(_) => unreachable!(
            "swift_zero_value called on SceType::Enum — the holder names the enum's type"
        ),
    }
}

/// True if `n` is a textual integer (no decimal point or exponent).
pub fn looks_like_int(n: &str) -> bool {
    !n.contains('.') && !n.contains('e') && !n.contains('E')
}

pub fn rust_literal(text: &str, ty: &SceType) -> String {
    match ty {
        SceType::Float32 if looks_like_int(text) => format!("{text}.0_f32"),
        SceType::Float64 if looks_like_int(text) => format!("{text}.0"),
        SceType::Float32 => format!("{text}_f32"),
        SceType::Float64 => text.to_string(),
        SceType::Bool | SceType::String => text.to_string(),
        _ => text.to_string(),
    }
}

pub fn cpp_literal(text: &str, ty: &SceType) -> String {
    match ty {
        SceType::Float32 if looks_like_int(text) => format!("{text}.0f"),
        SceType::Float32 => format!("{text}f"),
        SceType::Float64 if looks_like_int(text) => format!("{text}.0"),
        _ => text.to_string(),
    }
}

pub fn go_literal(text: &str, ty: &SceType) -> String {
    // Go's untyped constants auto-convert in typed array context, but emit
    // explicit `.0` for float literals to match the cross-language style and
    // keep manual review readable.
    match ty {
        SceType::Float32 | SceType::Float64 if looks_like_int(text) => format!("{text}.0"),
        _ => text.to_string(),
    }
}

/// The whole number `digits`, which a `Long` holds, as Kotlin writes it: its
/// literal, and the least one by its name, since `-9223372036854775808L` is the
/// negation of a literal past `Long`. An expression and a constant table write
/// it by the same spelling ([`crate::forge::expr::wide_literal_spelling`]).
pub fn kotlin_long(digits: &str) -> String {
    use crate::forge::expr::{wide_literal_spelling, WideLiteral};
    digits
        .parse()
        .ok()
        .and_then(WideLiteral::of_signed)
        .and_then(|least| wide_literal_spelling(crate::language::Language::Kotlin, least, digits))
        .unwrap_or_else(|| format!("{digits}L"))
}

pub fn kotlin_literal(text: &str, ty: &SceType) -> String {
    match ty {
        SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64 => {
            // `100u.toUByte()` etc. — `u` suffix marks the literal as unsigned,
            // then narrow to the exact type. Kotlin has no UByte/UShort literal
            // form so the conversion is mandatory.
            let suffix = match ty {
                SceType::Uint8 => "toUByte",
                SceType::Uint16 => "toUShort",
                SceType::Uint32 => "toUInt",
                SceType::Uint64 => "toULong",
                _ => unreachable!(),
            };
            format!("{text}u.{suffix}()")
        }
        SceType::Int8 => format!("({text}).toByte()"),
        SceType::Int16 => format!("({text}).toShort()"),
        SceType::Int64 if looks_like_int(text) => kotlin_long(text),
        SceType::Float32 if looks_like_int(text) => format!("{text}.0f"),
        SceType::Float32 => format!("{text}f"),
        SceType::Float64 if looks_like_int(text) => format!("{text}.0"),
        SceType::String => format!("\"{text}\""),
        _ => text.to_string(),
    }
}

/// A constant of the type `ty` written as the document writes it, for Swift: a number
/// or a `bool` is its own text, which the type the literal lands in (an array or a
/// parameter of `ty`) reads at its width, an integer into a `Double` as well; a string
/// is quoted and escaped as every string literal of generated Swift is.
pub(crate) fn swift_literal(text: &str, ty: &SceType) -> String {
    match ty {
        SceType::String => format!("\"{}\"", literal_escape::escape_swift(text.to_string())),
        _ => text.to_string(),
    }
}

pub fn python_literal(text: &str, ty: &SceType) -> String {
    match ty {
        SceType::Float32 | SceType::Float64 if looks_like_int(text) => format!("{text}.0"),
        SceType::String => format!("'{text}'"),
        SceType::Bool => {
            // Python uses Title-cased booleans.
            match text {
                "true" => "True".to_string(),
                "false" => "False".to_string(),
                _ => text.to_string(),
            }
        }
        _ => text.to_string(),
    }
}

/// Default zero-value for Kotlin types.
pub fn kotlin_default(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "0.toUByte()",
        SceType::Uint16 => "0.toUShort()",
        SceType::Uint32 => "0u",
        SceType::Uint64 => "0uL",
        SceType::Int8 | SceType::Int16 | SceType::Int32 => "0",
        SceType::Int64 => "0L",
        SceType::Float32 => "0.0f",
        SceType::Float64 => "0.0",
        SceType::Bool => "false",
        SceType::String => "\"\"",
        SceType::Bytes => "byteArrayOf()",
        // Enum kind: the carrier's zero is not a value of a closed set,
        // so the default of an enum-typed field is the first variant the
        // document declares — which needs the importing document's
        // aliases. Callers that may meet one MUST use
        // `LangCtx::default_expr`; the panic surfaces the routing bug at
        // codegen time rather than emitting a default outside the type.
        SceType::Enum(_) => unreachable!(
            "kotlin_default called on SceType::Enum — use LangCtx::default_expr \
             from a context built with the document's imports"
        ),
    }
}

/// Default zero-value for Rust types.
pub(crate) fn rust_default(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64 => "0",
        SceType::Int8 | SceType::Int16 | SceType::Int32 | SceType::Int64 => "0",
        SceType::Float32 | SceType::Float64 => "0.0",
        SceType::Bool => "false",
        SceType::String => "String::new()",
        SceType::Bytes => "Vec::new()",
        // Enum kind: see `kotlin_default`.
        SceType::Enum(_) => unreachable!(
            "rust_default called on SceType::Enum — use LangCtx::default_expr \
             from a context built with the document's imports"
        ),
    }
}

/// Default zero-value for Python types.
pub fn python_default(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64 => "0",
        SceType::Int8 | SceType::Int16 | SceType::Int32 | SceType::Int64 => "0",
        SceType::Float32 | SceType::Float64 => "0.0",
        SceType::Bool => "False",
        SceType::String => "\"\"",
        SceType::Bytes => "b\"\"",
        // Enum kind: see `kotlin_default`.
        SceType::Enum(_) => unreachable!(
            "python_default called on SceType::Enum — use LangCtx::default_expr \
             from a context built with the document's imports"
        ),
    }
}

/// The absent value of the optional value over `present` on Go
/// (docs/adr/0055, section 5): `optional.None[T]()`, which names the type of the
/// present value, so it is spelled where that type is known — a place a
/// statement declares, and an expression whose element the lattice names.
pub fn go_optional_none(present: &str) -> String {
    format!("optional.None[{present}]()")
}
