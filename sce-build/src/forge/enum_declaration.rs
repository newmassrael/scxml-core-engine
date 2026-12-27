// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The declaration of an enum document in C11 and in Swift, and the C11 reading of
//! the variant a number declares.
//!
//! [`crate::forge::enum_naming`] spells the variants.

use crate::forge::c11_results::c11_found_reading;
use crate::forge::model::{EnumModel, SceType};
use crate::forge::type_spelling::{c_type, swift_type};
use crate::forge::unit_names::enum_qualified_type;
use crate::literal_escape;

// ── Enum rendering (unified) ──────────────────────────────────
//
// Emit a backend-native typed enum from
// `EnumModel`. Each backend lowers a CLOSED variant list to its
// idiomatic shape:
//   * C++  : `enum class <Pascal> : <underlying_int> { <Pascal> = N, … };`
//   * Rust : `#[repr(<underlying_int>)] pub enum <Pascal> { <Pascal> = N, … }`
//   * Kotlin: `enum class <Pascal>(val raw: <UnderlyingInt>) { <UPPER_SNAKE>(N), … }`
//   * Go   : `type <Pascal> <underlying_int>` + `const ( <Pascal><PascalVariant> <Pascal> = N )`
//   * Python: `class <Pascal>(IntEnum): <UPPER_SNAKE> = N`
//   * C11  : `typedef enum { <UPPER_TYPE>_<UPPER_VARIANT> = N, … } <Pascal>_t;`
//
// An OPEN list (`sce:strict-variants="false"`) must also hold a value no
// variant declares. C++, Go and C11 already do — their types carry every
// value of the carrier — so their shape is unchanged. Rust and Kotlin
// cannot (an undeclared Rust discriminant is undefined behaviour; a
// Kotlin `enum class` has a fixed instance set), so they emit a type
// that carries the carrier and names the declared values as constants;
// Python keeps `IntEnum` and makes an undeclared value a member through
// `_missing_`. Every backend answers the same two conversions either way
// — `to_underlying`, and a `from_underlying` that is partial for a
// closed list and total for an open one — so a codec field reads and
// writes an enum the same way whichever it is.
//
// `m.underlying_type` is always a fixed-width integer primitive
// (`Uint8/16/32/64`, `Int8/16/32/64`); the parser rejects any other
// shape via `validation/enum-unsupported-underlying-type`, so the
// `<lang>_type(&m.underlying_type)` lookups here never reach the
// `SceType::Enum(_)` arm.
//
// Strict-variants note: `m.strict_variants` is consumed here, and it
// used not to be. It still gates the parse-time membership check in
// `event_schema_check::enum_variant_not_declared`; it now also decides
// which of the two shapes above a backend emits, because a type that
// cannot hold an undeclared value cannot stand for an open set.
// `strict_variants_defaults_to_strict_and_reaches_every_backend` pins
// that every backend reads it.
/// The C declaration of the enum `m`: the type the enum document names
/// (`<Pascal>_t`, [`enum_qualified_type`]) with a constant per variant, and the
/// function that answers the name the document declares for a value, under one
/// guard named by the document. Every C header that holds a value of the enum
/// writes this one text — the enum kind's own and a `sce-static` machine's, which
/// holds the value in the same type — so a program that includes both declares
/// them once, whichever it includes first, and a value crosses between a machine
/// and an algorithm as the value it is (SCE Accepted Subset §2.15), as a bounded
/// text does through `static_lowering::c_string_storage_def`.
///
/// A C enumerated type holds every value of its carrier, so one shape serves an
/// open and a closed set; what differs is whether a value outside the declared
/// list is a value of the type, which the enum kind's `from_underlying` answers.
pub fn c11_enum_declaration(m: &EnumModel) -> String {
    use crate::language::Language;
    let prefix = crate::forge::enum_naming::c11_function_prefix(&m.name);
    let guard = format!("SCE_ENUM_{}_DECLARED", prefix.to_uppercase());
    let ty = enum_qualified_type(&m.name, Language::C11);
    let variants: String = m
        .variants
        .iter()
        .map(|v| {
            format!(
                "    {} = {},\n",
                crate::forge::enum_naming::variant_ident(Language::C11, &m.name, &v.name),
                v.value
            )
        })
        .collect();
    let names: String = m
        .variants
        .iter()
        .map(|v| {
            format!(
                "    case {}:\n        return \"{}\";\n",
                crate::forge::enum_naming::variant_ident(Language::C11, &m.name, &v.name),
                literal_escape::escape_c(v.name.clone())
            )
        })
        .collect();
    format!(
        "#ifndef {guard}\n#define {guard}\n\
         typedef enum {{\n{variants}}} {ty};\n\n\
         /* The name the document declares for this value, or NULL for a value no\n \
         * variant names. */\n\
         static inline const char *{prefix}_declared_name({ty} value) {{\n    \
         switch (value) {{\n{names}    }}\n    return NULL;\n}}\n#endif  /* {guard} */"
    )
}

/// The Swift declaration of the closed enum `model` as the type `ty`, under the doc
/// comment `doc`: an `Int`-style enum over the enum document's own carrier, each case
/// holding the number the document declares for it. `declaredName` answers the name
/// the document gives a value — what a `<log>` shows and what a host compares to a
/// scenario — and `init?(declaredName:)` is its inverse.
///
/// One text for the unit an enum document is written as and for the enum a
/// `sce-static` machine's file declares under its own name
/// ([`crate::forge::static_lowering`]), so a value is spelled, named and converted the
/// same wherever it is held.
pub fn swift_enum_declaration(ty: &str, doc: &str, model: &EnumModel) -> String {
    let case_of = |variant: &str| {
        crate::forge::enum_naming::variant_ident(
            crate::language::Language::Swift,
            &model.name,
            variant,
        )
    };
    let carrier = swift_type(&model.underlying_type);
    let cases: String = model
        .variants
        .iter()
        .map(|v| format!("    case {} = {}\n", case_of(&v.name), v.value))
        .collect();
    let names: String = model
        .variants
        .iter()
        .map(|v| {
            format!(
                "        case .{}: return \"{}\"\n",
                case_of(&v.name),
                literal_escape::escape_swift(v.name.clone())
            )
        })
        .collect();
    let reads: String = model
        .variants
        .iter()
        .map(|v| {
            format!(
                "        case \"{}\": self = .{}\n",
                literal_escape::escape_swift(v.name.clone()),
                case_of(&v.name)
            )
        })
        .collect();
    format!(
        "{doc}\n\
         public enum {ty}: {carrier}, CaseIterable, Sendable {{\n{cases}\n\
         \x20   /// The name the enum document declares for the value.\n\
         \x20   public var declaredName: String {{\n\
         \x20       switch self {{\n{names}\x20       }}\n\
         \x20   }}\n\n\
         \x20   /// The number the enum document declares for the value.\n\
         \x20   public static func toUnderlying(_ value: {ty}) -> {carrier} {{\n\
         \x20       value.rawValue\n\
         \x20   }}\n\n\
         \x20   /// The variant that declares `raw`, and nil for a number no variant declares.\n\
         \x20   public static func fromUnderlying(_ raw: {carrier}) -> {ty}? {{\n\
         \x20       {ty}(rawValue: raw)\n\
         \x20   }}\n\n\
         \x20   /// The variant the enum document gives `name`, and nil for a name it does not\n\
         \x20   /// declare.\n\
         \x20   public init?(declaredName: String) {{\n\
         \x20       switch declaredName {{\n{reads}\
         \x20       default: return nil\n\
         \x20       }}\n\
         \x20   }}\n\
         }}"
    )
}

/// The C11 reading of the variant a number declares, for the enum document
/// `enum_name` carried as `carrier` (a C integer type) with `variants` (each
/// variant's name and declared value): `<prefix>_from_number(raw)`, which answers
/// the variant or that none declares `raw` (`out-of-range`, the failure a number
/// outside the enum is on every backend), and `<prefix>_from_number_take`, which
/// hands a failure to the `sce_forge_algorithm_failure_t` of the statement that
/// asked, as every call that may fail does in C. Written as one text under a guard
/// of the document's name, by a machine that holds a value of the enum and by an
/// algorithm that may fail, so a program that includes both declares it once. It
/// includes `sce/c/forge/algorithm.h`, whose failure it records: a machine's header,
/// where the text stands, includes no runtime header of its own. The result and its
/// `_take` are the ones a `may-fail` algorithm declares ([`c11_found_reading`]).
pub fn c11_enum_from_number(
    enum_name: &str,
    carrier: &SceType,
    variants: &[(String, i128)],
) -> String {
    use crate::language::Language;
    let prefix = crate::forge::enum_naming::c11_function_prefix(enum_name);
    let ty = enum_qualified_type(enum_name, Language::C11);
    let cases: String = variants
        .iter()
        .map(|(name, value)| {
            format!(
                "    case {value}:\n        result.ok = true;\n        result.value = {};\n        break;\n",
                crate::forge::enum_naming::variant_ident(Language::C11, enum_name, name)
            )
        })
        .collect();
    c11_found_reading(
        &format!("{prefix}_from_number"),
        &ty,
        &format!("{} raw", c_type(carrier)),
        "The variant `raw` declares, or why there is none: a number no variant\n \
         * declares is outside the enum.",
        &format!("    switch (raw) {{\n{cases}    default:\n        break;\n    }}\n"),
    )
}
