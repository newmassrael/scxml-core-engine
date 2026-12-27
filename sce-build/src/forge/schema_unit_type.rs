// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The type a schema unit declares a field of a composed type in, on each
//! backend (docs/adr/0086, section 7.1, the schema-unit column).
//!
//! A field that is one entry (a number, `bool`, an enum, a bounded text or byte
//! string, or an optional one) is spelled where the unit has always spelled it;
//! a list, a record, and an optional over either are spelled here, by one walk
//! of the type, one case per constructor, so a composition of any depth is a
//! composition of the cases:
//!
//! | Backend | `list<T>[N]` | `string[N]` / `bytes[N]` | `optional<T>` | record |
//! |---|---|---|---|---|
//! | Rust | `BoundedList<T, N, SceStorage>` | `SceString<N, SceStorage>` / `SceBytes<N, SceStorage>` | `Option<T>` | its payload struct |
//! | Kotlin | `List<T>` | `String` / `ByteArray` | `T?` | its data class |
//! | C++ | `OwnedList<T, N, SceStorage>` | `OwnedText<N, SceStorage>` / `OwnedBytes<N, SceStorage>` | `std::optional<T>` | its struct |
//! | Go | `[]T` | `string` / `[]byte` | `optional.Of[T]` | its struct |
//! | Python | `list[T]` | `str` / `bytes` | `Optional[T]` | its record class |
//! | Swift | `[T]` | `String` / `[UInt8]` | `T?` | its struct |
//! | C11 | `{ uint32_t len; T items[N]; }` | `sce_static_string_<N>_t` / `{ uint32_t len; uint8_t data[N]; }` | `{ bool present; T value; }` | its struct |
//!
//! A JSON object of no schema (docs/adr/0163, "Amendment (2026-12-25)") is
//! spelled on a backend that serves one
//! ([`crate::forge::codegen_matrix::JSON_OBJECT_BACKENDS`]): on Rust the forge
//! runtime's `JsonObject<B, D, K, SceStorage>`, its canonical text in the
//! storage a text is held in. Every other backend refuses it by name.
//!
//! A union (docs/adr/0092, section 7) is spelled on a backend that lowers one
//! ([`crate::forge::codegen_matrix::UNION_BACKENDS`]) as the sum type its own
//! unit declares, named as the import names the union's unit: on Rust the enum
//! through its sibling module (`union_shape::UnionShape`), on Kotlin the sealed
//! interface, on Go the value struct through the package its import binds
//! (`sce_union_shape.UnionShape`), on C++ the struct through its namespace
//! (`SCE::Generated::UnionShape::UnionShape`), on Python the class through the
//! module its import binds (`sce_union_shape.UnionShape`), on C11 the typedef
//! its header declares (`union_shape_t`), on Swift the enum bare in the module.
//! Every other backend refuses it by name.
//!
//! Rust's text, byte string and list inside a composition are the bounded types
//! of `sce-portable-bytes`, whose every constructor refuses a value past its
//! bound on every profile (sections 5.4 and 7.4), the types a machine holds
//! the same values in; C++'s are the forge runtime's owned `Bounded` forms
//! (`sce/forge/bounded.h`), which hold the same bounds for the same reason. On
//! both, a record or a union that holds one is generic over the storage of what
//! it holds, `SceStorage`, and its holder names it (sections 16.3 and 16.12).
//! C11 lays every composition out
//! statically: each distinct one is one named type, its name mangled from its
//! structure (`sce_list_3_list_4_string_8_t`), declared once under a guard
//! named by it, so the same composition is one type across the units of a
//! build (section 7.2).

use std::collections::BTreeSet;

use crate::forge::composed_lowering::{
    cpp_owned_bytes, cpp_owned_list, cpp_owned_text, rust_json_object_type, CPP_ALGORITHM_STORAGE,
    CPP_UNIT_STORAGE, RUST_STORAGE,
};
use crate::forge::model::SceType;
use crate::forge::value_type::{ScopedEnum, ScopedRecord, ScopedUnion, TypeScope, ValueType};
use crate::language::Language;

/// What a unit's type names from outside it, as the unit's language spells it.
pub trait UnitNames {
    /// The type a value of the scalar `ty` (a number, `bool`, or a value of an
    /// enum the unit imports) is held in.
    fn scalar(&self, ty: &SceType) -> String;
    /// The payload type of the record the import `alias` names, or `None` when
    /// no event-schema import goes by that alias.
    fn record(&self, alias: &str) -> Option<String>;
    /// The sum type the unit of the union the import `alias` names declares,
    /// or `None` when no union import goes by that alias.
    fn union(&self, alias: &str) -> Option<String>;
    /// The name the enum the import `alias` names is mangled by in a C11
    /// composition's type name: its document, so one enum is one name whatever
    /// alias a unit imports it under.
    fn enum_mangle(&self, alias: &str) -> String;
    /// The storage a C++ value of the unit holds its lists, texts and byte
    /// strings in: the parameter the unit's own record or union is declared
    /// over, the default, or the storage of whoever holds a value of the unit.
    fn cpp_storage(&self) -> &str {
        CPP_UNIT_STORAGE
    }
}

/// The C11 declarations a unit makes for the compositions its fields hold:
/// the bounds of the texts it holds (declared by the buffer every header of
/// that bound shares), and each composition's type, once, an inner one before
/// the outer one that names it.
#[derive(Debug, Default)]
pub struct C11Declarations {
    /// The bound of each text a composition holds.
    pub texts: BTreeSet<u32>,
    /// Each composition's declaration, under its guard, in the order they are
    /// written.
    pub defs: Vec<String>,
    declared: BTreeSet<String>,
}

impl C11Declarations {
    fn declare(&mut self, mangled: &str, body: String) -> String {
        let name = format!("sce_{mangled}_t");
        if self.declared.insert(mangled.to_string()) {
            let guard = format!("SCE_{}_DECLARED", mangled.to_uppercase());
            self.defs.push(format!(
                "#ifndef {guard}\n#define {guard}\ntypedef struct {{\n{body}}} {name};\n#endif"
            ));
        }
        name
    }
}

/// The type a unit of `lang` holds a value of `ty` in, at any depth, and on C11
/// the declarations it names gathered in `c11`. Refused, with the sentence, when
/// the type names a record no import of the unit resolves.
pub fn unit_type(
    lang: Language,
    ty: &ValueType,
    names: &dyn UnitNames,
    c11: &mut C11Declarations,
) -> Result<String, String> {
    let record = |alias: &str| {
        names
            .record(alias)
            .ok_or_else(|| format!("`record:{alias}` names no event schema the document imports"))
    };
    // Every backend lowers a union (docs/adr/0092, section 7,
    // `codegen_matrix::UNION_BACKENDS`) and names the sum type of its unit.
    let union_type = |alias: &str| {
        names
            .union(alias)
            .ok_or_else(|| format!("`union:{alias}` names no union the document imports"))
    };
    // No unit holds a map or a set yet. An event schema's field may be one
    // (docs/adr/0108, D13 item 2), which has no wire form and is held by the
    // machine in a record of its own, so the unit refuses it by name.
    let keyed = |ty: &ValueType| crate::forge::value_type::record_map_unlowered(&ty.to_string());
    // No unit holds a value of a member of an inductive document yet
    // (docs/adr/0164, D13), and it is refused by name.
    let tree = |ty: &ValueType| crate::forge::value_type::inductive_unlowered(&ty.to_string());
    // A JSON object of no schema is a type of the lanes that hold its reader
    // (docs/adr/0163, "Amendment (2026-12-25)", A5), and every other refuses it.
    let object =
        |ty: &ValueType| crate::forge::value_type::json_object_unserved_on(&ty.to_string(), lang);
    let inner = |elem: &ValueType, c11: &mut C11Declarations| unit_type(lang, elem, names, c11);
    Ok(match lang {
        Language::Rust => match ty {
            ValueType::Scalar(t) => names.scalar(t),
            ValueType::Text { max } | ValueType::Regexp { max } => {
                format!(
                    "::sce_forge_runtime::portable::SceString<{}, {RUST_STORAGE}>",
                    max.max
                )
            }
            ValueType::Bytes { max } => {
                format!(
                    "::sce_forge_runtime::portable::SceBytes<{}, {RUST_STORAGE}>",
                    max.max
                )
            }
            ValueType::Optional { elem } => format!("Option<{}>", inner(elem, c11)?),
            ValueType::Record { alias } => record(alias)?,
            ValueType::Union { alias } => union_type(alias)?,
            ValueType::Decimal(decimal) => {
                crate::forge::composed_lowering::rust_decimal_type(*decimal)
            }
            ValueType::JsonObject(object) => rust_json_object_type(object, "::sce_forge_runtime"),
            ValueType::Map { .. } | ValueType::Set { .. } => return Err(keyed(ty)),
            ValueType::Inductive { .. } => return Err(tree(ty)),
            ValueType::List { elem, max } => format!(
                "::sce_forge_runtime::portable::BoundedList<{}, {}, {RUST_STORAGE}>",
                inner(elem, c11)?,
                max.max
            ),
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        },
        Language::Kotlin => match ty {
            ValueType::Scalar(t) => names.scalar(t),
            ValueType::Text { .. } | ValueType::Regexp { .. } => "String".to_string(),
            ValueType::Bytes { .. } => "ByteArray".to_string(),
            ValueType::Optional { elem } => format!("{}?", inner(elem, c11)?),
            ValueType::Record { alias } => record(alias)?,
            ValueType::Union { alias } => union_type(alias)?,
            ValueType::Decimal(_) => {
                return Err(crate::forge::value_type::decimal_unserved_on(
                    &ty.to_string(),
                    lang,
                ))
            }
            ValueType::JsonObject(_) => return Err(object(ty)),
            ValueType::Map { .. } | ValueType::Set { .. } => return Err(keyed(ty)),
            ValueType::Inductive { .. } => return Err(tree(ty)),
            ValueType::List { elem, .. } => format!("List<{}>", inner(elem, c11)?),
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        },
        Language::Cpp => match ty {
            ValueType::Scalar(t) => names.scalar(t),
            ValueType::Text { max } | ValueType::Regexp { max } => {
                cpp_owned_text(max.max, names.cpp_storage())
            }
            ValueType::Bytes { max } => cpp_owned_bytes(max.max, names.cpp_storage()),
            ValueType::Optional { elem } => format!("std::optional<{}>", inner(elem, c11)?),
            ValueType::Record { alias } => record(alias)?,
            ValueType::Union { alias } => union_type(alias)?,
            ValueType::Decimal(_) => {
                return Err(crate::forge::value_type::decimal_unserved_on(
                    &ty.to_string(),
                    lang,
                ))
            }
            ValueType::JsonObject(_) => return Err(object(ty)),
            ValueType::Map { .. } | ValueType::Set { .. } => return Err(keyed(ty)),
            ValueType::Inductive { .. } => return Err(tree(ty)),
            ValueType::List { elem, max } => {
                cpp_owned_list(&inner(elem, c11)?, max.max, names.cpp_storage())
            }
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        },
        Language::Go => match ty {
            ValueType::Scalar(t) => names.scalar(t),
            ValueType::Text { .. } | ValueType::Regexp { .. } => "string".to_string(),
            ValueType::Bytes { .. } => "[]byte".to_string(),
            ValueType::Optional { elem } => format!("optional.Of[{}]", inner(elem, c11)?),
            ValueType::Record { alias } => record(alias)?,
            ValueType::Union { alias } => union_type(alias)?,
            ValueType::Decimal(_) => {
                return Err(crate::forge::value_type::decimal_unserved_on(
                    &ty.to_string(),
                    lang,
                ))
            }
            ValueType::JsonObject(_) => return Err(object(ty)),
            ValueType::Map { .. } | ValueType::Set { .. } => return Err(keyed(ty)),
            ValueType::Inductive { .. } => return Err(tree(ty)),
            ValueType::List { elem, .. } => format!("[]{}", inner(elem, c11)?),
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        },
        Language::Python => match ty {
            ValueType::Scalar(t) => names.scalar(t),
            ValueType::Text { .. } | ValueType::Regexp { .. } => "str".to_string(),
            ValueType::Bytes { .. } => "bytes".to_string(),
            ValueType::Optional { elem } => format!("Optional[{}]", inner(elem, c11)?),
            ValueType::Record { alias } => record(alias)?,
            ValueType::Union { alias } => union_type(alias)?,
            ValueType::Decimal(_) => {
                return Err(crate::forge::value_type::decimal_unserved_on(
                    &ty.to_string(),
                    lang,
                ))
            }
            ValueType::JsonObject(_) => return Err(object(ty)),
            ValueType::Map { .. } | ValueType::Set { .. } => return Err(keyed(ty)),
            ValueType::Inductive { .. } => return Err(tree(ty)),
            ValueType::List { elem, .. } => format!("list[{}]", inner(elem, c11)?),
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        },
        Language::Swift => match ty {
            ValueType::Scalar(t) => names.scalar(t),
            ValueType::Text { .. } | ValueType::Regexp { .. } => "String".to_string(),
            ValueType::Bytes { .. } => "[UInt8]".to_string(),
            ValueType::Optional { elem } => format!("{}?", inner(elem, c11)?),
            ValueType::Record { alias } => record(alias)?,
            ValueType::Union { alias } => union_type(alias)?,
            ValueType::Decimal(_) => {
                return Err(crate::forge::value_type::decimal_unserved_on(
                    &ty.to_string(),
                    lang,
                ))
            }
            ValueType::JsonObject(_) => return Err(object(ty)),
            ValueType::Map { .. } | ValueType::Set { .. } => return Err(keyed(ty)),
            ValueType::Inductive { .. } => return Err(tree(ty)),
            ValueType::List { elem, .. } => format!("[{}]", inner(elem, c11)?),
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        },
        Language::C11 => match ty {
            ValueType::Scalar(t) => names.scalar(t),
            ValueType::Text { max } | ValueType::Regexp { max } => {
                c11.texts.insert(max.max);
                crate::forge::static_lowering::c_string_storage_type(max.max)
            }
            ValueType::Bytes { max } => c11.declare(
                &c11_mangle(ty, names),
                format!("    uint32_t len;\n    uint8_t data[{}];\n", max.max),
            ),
            ValueType::Optional { elem } => {
                let value = inner(elem, c11)?;
                c11.declare(
                    &c11_mangle(ty, names),
                    format!("    bool present;\n    {value} value;\n"),
                )
            }
            ValueType::Record { alias } => record(alias)?,
            ValueType::Union { alias } => union_type(alias)?,
            ValueType::Decimal(_) => {
                return Err(crate::forge::value_type::decimal_unserved_on(
                    &ty.to_string(),
                    lang,
                ))
            }
            ValueType::JsonObject(_) => return Err(object(ty)),
            ValueType::Map { .. } | ValueType::Set { .. } => return Err(keyed(ty)),
            ValueType::Inductive { .. } => return Err(tree(ty)),
            ValueType::List { elem, max } => {
                let item = inner(elem, c11)?;
                c11.declare(
                    &c11_mangle(ty, names),
                    format!("    uint32_t len;\n    {item} items[{}];\n", max.max),
                )
            }
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        },
    })
}

/// The name a C11 composition's type is mangled from, by its structure: one
/// word per constructor and its bound, outermost first, as
/// `list_3_list_4_string_8`. An optional is `opt_`, which no type
/// `sce/c/forge/optional.h` declares begins with, so a composition's optional
/// and the runtime's optional scalar never share a name.
fn c11_mangle(ty: &ValueType, names: &dyn UnitNames) -> String {
    match ty {
        ValueType::Scalar(SceType::Enum(reference)) => {
            format!("enum_{}", names.enum_mangle(&reference.alias))
        }
        ValueType::Scalar(t) => t.as_attr(),
        ValueType::Text { max } | ValueType::Regexp { max } => format!("string_{}", max.max),
        ValueType::Bytes { max } => format!("bytes_{}", max.max),
        ValueType::Optional { elem } => format!("opt_{}", c11_mangle(elem, names)),
        ValueType::Record { alias } => format!(
            "record_{}",
            names
                .record(alias)
                .unwrap_or_else(|| alias.to_string())
                .trim_end_matches("_t")
        ),
        // By the type its unit declares, as a record is, so one union is one
        // name whatever alias a unit imports it under (docs/adr/0092, section 7).
        ValueType::Union { alias } => format!(
            "union_{}",
            names
                .union(alias)
                .unwrap_or_else(|| alias.to_string())
                .trim_end_matches("_t")
        ),
        ValueType::List { elem, max } => format!("list_{}_{}", max.max, c11_mangle(elem, names)),
        // By its bound, its key and its value, as a list is; [`unit_type`]
        // refuses a map before it names one (docs/adr/0108, D13 item 2).
        ValueType::Map {
            key, value, max, ..
        } => format!(
            "map_{}_{}_{}",
            max.max,
            c11_mangle(key, names),
            c11_mangle(value, names)
        ),
        ValueType::Set { key, max, .. } => format!("set_{}_{}", max.max, c11_mangle(key, names)),
        ValueType::Decimal(decimal) => {
            format!("decimal_{}_{}", decimal.precision(), decimal.scale())
        }
        // By its three bounds, as a list is by its one; [`unit_type`] refuses one
        // before it names one.
        ValueType::JsonObject(object) => {
            let (bytes, depth, members) = object.numbers();
            format!("json_object_{bytes}_{depth}_{members}")
        }
        // By its member and its node bound; [`unit_type`] refuses one before it
        // names one (docs/adr/0164, D13).
        ValueType::Inductive {
            sort, alias, nodes, ..
        } => format!("{}_{alias}_{}", sort.word(), nodes.max),
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// Whether a Rust or a C++ value of `ty`, its aliases read in `scope`, holds a
/// text, a byte string, a JSON object of no schema or a list at any depth
/// (docs/adr/0086, sections 16.3 and 16.12): each of those names the storage its
/// holder chose, so a record or a union that holds one is generic over that
/// storage, `<SceStorage: ListStorage>` in Rust and `template <typename
/// SceStorage>` in C++, and every type that names it names the storage too. A map
/// or a set is held by no unit yet (docs/adr/0108, D13 item 2).
pub fn holds_storage(ty: &ValueType, scope: &TypeScope) -> bool {
    match ty {
        ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::JsonObject(_)
        | ValueType::List { .. } => true,
        ValueType::Map { .. } | ValueType::Set { .. } => true,
        ValueType::Optional { elem } => holds_storage(elem, scope),
        ValueType::Record { alias } => scope.records.get(alias).is_some_and(record_holds_storage),
        ValueType::Union { alias } => scope.unions.get(alias).is_some_and(union_holds_storage),
        // A number, a truth value, an enum and a decimal (docs/adr/0162) are
        // of a fixed width, and hold nothing a storage keeps.
        ValueType::Scalar(_) | ValueType::Decimal(_) => false,
        // A value of a member of an inductive document is a tree held in an
        // arena of at most its node bound (docs/adr/0164), a bounded list of
        // nodes, so it names the storage its holder chose.
        ValueType::Inductive { .. } => true,
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// Whether the payload struct of the record `record` is generic over the
/// storage of what it holds ([`holds_storage`]).
pub fn record_holds_storage(record: &ScopedRecord) -> bool {
    record
        .fields
        .iter()
        .any(|(_, ty)| holds_storage(ty, &record.scope))
}

/// Whether the enum of the union `union` is generic over the storage of what
/// it holds: a case's record that is ([`record_holds_storage`]).
pub fn union_holds_storage(union: &ScopedUnion) -> bool {
    union.cases.iter().any(|case| {
        case.record.as_ref().is_some_and(|alias| {
            union
                .scope
                .records
                .get(alias)
                .is_some_and(record_holds_storage)
        })
    })
}

/// Whether the payload struct of a schema whose every field is one entry holds
/// a text or a byte string its schema bounds, present or optional, which it
/// holds in the bounded type of the storage its holder chose.
pub fn entries_hold_storage<'f>(
    fields: impl IntoIterator<Item = &'f crate::forge::model::EntryField>,
) -> bool {
    fields.into_iter().any(|f| {
        f.max_size.is_some()
            && matches!(f.sce_type.present_type(), SceType::String | SceType::Bytes)
    })
}

/// The type arguments a Rust unit's record or union is named with where a
/// type holds it: `::<SceStorage>` for one generic over its storage, none for
/// one that holds no collection. Spelled with the turbofish, which a type, an
/// expression and a pattern all read, so one name of the record serves its
/// type, its struct literal and a match of its cases alike.
pub fn rust_storage_arguments(holds: bool) -> String {
    if holds {
        format!("::<{RUST_STORAGE}>")
    } else {
        String::new()
    }
}

/// The type arguments an algorithm of `lang` names a unit's record or union with,
/// which `holds` a collection or does not: the algorithm's own storage parameter
/// in Rust (docs/adr/0086, section 16.3), the value itself in C++ (section
/// 16.12), and none in a language whose lists, texts and byte strings name no
/// storage.
pub fn algorithm_storage_arguments(lang: Language, holds: bool) -> String {
    match lang {
        Language::Rust => rust_storage_arguments(holds),
        Language::Cpp => cpp_storage_arguments(holds, CPP_ALGORITHM_STORAGE),
        Language::Kotlin | Language::Go | Language::Python | Language::C11 | Language::Swift => {
            String::new()
        }
    }
}

/// The template arguments a C++ unit's record or union is named with where a
/// value of it is held in `storage` (docs/adr/0086, section 16.12): `<S>` for
/// one declared over its storage, none for one that holds no collection, which
/// is a plain struct.
pub fn cpp_storage_arguments(holds: bool, storage: &str) -> String {
    if holds {
        format!("<{storage}>")
    } else {
        String::new()
    }
}

/// The expression that holds `value`, of the Rust type of `ty` in its holder's
/// storage, in the storage `R` of a `into_storage::<R>()` around it, at the same
/// bounds: what a record or a union generic over its storage converts each
/// field by (docs/adr/0086, section 16.3, item 3). A field that holds no
/// collection is taken as it is.
pub fn rust_storage_conversion(ty: &ValueType, scope: &TypeScope, value: &str) -> String {
    if !holds_storage(ty, scope) {
        return value.to_string();
    }
    match ty {
        ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::JsonObject(_) => {
            format!("{value}.into_storage()")
        }
        ValueType::List { elem, .. } if !holds_storage(elem, scope) => {
            format!("{value}.into_storage()")
        }
        ValueType::List { elem, .. } => format!(
            "{value}.map_each(|sce_each| {})",
            rust_storage_conversion(elem, scope, "sce_each")
        ),
        ValueType::Optional { elem } => format!(
            "{value}.map(|sce_present| {})",
            rust_storage_conversion(elem, scope, "sce_present")
        ),
        ValueType::Record { .. } | ValueType::Union { .. } => format!("{value}.into_storage()"),
        ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Scalar(_)
        | ValueType::Decimal(_) => value.to_string(),
        // docs/adr/0164, D13: no lowering holds a value of a member of an
        // inductive document yet; the type that would hold it is refused first.
        ValueType::Inductive { .. } => {
            unreachable!(
                "{}",
                crate::forge::value_type::inductive_unlowered(&ty.to_string())
            )
        }
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}

/// The module the Rust unit of the document `name` is, as an import of it names
/// it ([`crate::forge::import_identity::forge_import_identity`]): the path a unit names
/// a type another document declares by, at any depth, whatever it imports.
pub fn rust_unit_module(
    name: &str,
    options: &crate::compile_options::ForgeCompileOptions,
) -> String {
    crate::forge::import_identity::forge_import_identity(name, &Language::Rust, false, options)
        .module
}

/// The payload struct of `record`, through the module of the unit it is
/// generated as ([`crate::forge::record_view::record_unit`]), with no storage
/// named: what a value of it is written with.
pub(crate) fn rust_payload_path(
    record: &ScopedRecord,
    options: &crate::compile_options::ForgeCompileOptions,
) -> String {
    let unit = crate::forge::record_view::record_unit(record);
    format!(
        "{}::{}Payload",
        rust_unit_module(&unit, options),
        crate::letter_case::to_pascal_case(unit)
    )
}

/// The type of `record`'s payload, through its document's module, in the
/// storage of its holder where it holds a collection.
pub fn rust_record_type(
    record: &ScopedRecord,
    options: &crate::compile_options::ForgeCompileOptions,
) -> String {
    format!(
        "{}{}",
        rust_payload_path(record, options),
        rust_storage_arguments(record_holds_storage(record))
    )
}

/// The type of the enum `declared`, through its document's module.
pub fn rust_enum_type(
    declared: &ScopedEnum,
    options: &crate::compile_options::ForgeCompileOptions,
) -> String {
    format!(
        "{}::{}",
        rust_unit_module(&declared.name, options),
        crate::letter_case::to_pascal_case(declared.name.clone())
    )
}

/// The sum type of `union`, through its document's module, with no storage
/// named: what a case of it is written and matched with.
pub(crate) fn rust_union_path(
    union: &ScopedUnion,
    options: &crate::compile_options::ForgeCompileOptions,
) -> String {
    format!(
        "{}::{}",
        rust_unit_module(&union.name, options),
        crate::letter_case::to_pascal_case(union.name.clone())
    )
}

/// The type of `union`, through its document's module, in the storage of its
/// holder where a case's record holds a collection.
pub fn rust_union_type(
    union: &ScopedUnion,
    options: &crate::compile_options::ForgeCompileOptions,
) -> String {
    format!(
        "{}{}",
        rust_union_path(union, options),
        rust_storage_arguments(union_holds_storage(union))
    )
}

/// The Rust names of the types a scope names, each through the module of its
/// own document ([`rust_unit_module`]), so a unit names a type at any depth
/// with no `use` of its own: what a view's unit and a text codec's unit spell
/// the values they hold in ([`rust_scope_type`]).
pub struct RustScopeNames<'s> {
    pub scope: &'s TypeScope,
    pub options: &'s crate::compile_options::ForgeCompileOptions,
}

impl UnitNames for RustScopeNames<'_> {
    fn scalar(&self, ty: &SceType) -> String {
        match ty {
            SceType::Enum(reference) => self.scope.enums.get(&reference.alias).map_or_else(
                || reference.alias.clone(),
                |e| rust_enum_type(e, self.options),
            ),
            other => crate::forge::type_spelling::rust_type(other).to_string(),
        }
    }
    fn record(&self, alias: &str) -> Option<String> {
        self.scope
            .records
            .get(alias)
            .map(|record| rust_record_type(record, self.options))
    }
    fn union(&self, alias: &str) -> Option<String> {
        self.scope
            .unions
            .get(alias)
            .map(|union| rust_union_type(union, self.options))
    }
    fn enum_mangle(&self, alias: &str) -> String {
        alias.to_string()
    }
}

/// The Rust type of a value of `ty`, its aliases read in `scope`, each type
/// another document declares named through that document's module
/// ([`RustScopeNames`]). `Err` names a type the scope does not resolve.
pub(crate) fn rust_scope_type(
    ty: &ValueType,
    scope: &TypeScope,
    options: &crate::compile_options::ForgeCompileOptions,
) -> Result<String, String> {
    unit_type(
        Language::Rust,
        ty,
        &RustScopeNames { scope, options },
        &mut C11Declarations::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::WrittenType;

    struct Names;

    impl UnitNames for Names {
        fn scalar(&self, ty: &SceType) -> String {
            match ty {
                SceType::Enum(r) => format!("E{}", r.alias),
                other => other.as_attr(),
            }
        }
        fn record(&self, alias: &str) -> Option<String> {
            (alias == "Item").then(|| "ItemPayload_t".to_string())
        }
        fn union(&self, alias: &str) -> Option<String> {
            (alias == "Shape").then(|| "UnionShape".to_string())
        }
        fn enum_mangle(&self, alias: &str) -> String {
            format!("doc_{}", alias.to_lowercase())
        }
    }

    fn read(text: &str) -> ValueType {
        WrittenType::read(text)
            .expect("a type")
            .bounded()
            .expect("every bound stated")
    }

    fn spelled(lang: Language, text: &str) -> String {
        unit_type(lang, &read(text), &Names, &mut C11Declarations::default()).expect("spelled")
    }

    #[test]
    fn each_backend_spells_a_composition_by_its_constructors() {
        let ty = "list<optional<list<string[8]>[4]>>[3]";
        for (lang, want) in [
            (
                Language::Rust,
                "::sce_forge_runtime::portable::BoundedList<Option<::sce_forge_runtime::portable::BoundedList<\
                 ::sce_forge_runtime::portable::SceString<8, SceStorage>, 4, SceStorage>>, 3, SceStorage>",
            ),
            (Language::Kotlin, "List<List<String>?>"),
            (
                Language::Cpp,
                "::SCE::Forge::OwnedList<std::optional<::SCE::Forge::OwnedList<\
                 ::SCE::Forge::OwnedText<8, SceStorage>, 4, SceStorage>>, 3, SceStorage>",
            ),
            (Language::Go, "[]optional.Of[[]string]"),
            (Language::Python, "list[Optional[list[str]]]"),
            (Language::Swift, "[[String]?]"),
            (Language::C11, "sce_list_3_opt_list_4_string_8_t"),
        ] {
            assert_eq!(spelled(lang, ty), want, "{lang:?}");
        }
    }

    #[test]
    fn a_record_and_an_enum_are_named_by_the_unit() {
        assert_eq!(
            spelled(Language::Kotlin, "list<record:Item>[2]"),
            "List<ItemPayload_t>"
        );
        assert_eq!(spelled(Language::Swift, "list<enum:Level>[2]"), "[ELevel]");
        assert!(unit_type(
            Language::Rust,
            &read("record:Other"),
            &Names,
            &mut C11Declarations::default()
        )
        .is_err());
    }

    /// Kotlin names a union by the sealed interface its unit declares, Rust by
    /// its enum and Go by its value struct, at any depth; a union no import
    /// names is refused, and a backend that does not lower a union refuses it
    /// by name (docs/adr/0092, section 7).
    #[test]
    fn kotlin_names_a_union_by_its_units_sum_and_the_rest_refuse_it() {
        assert_eq!(spelled(Language::Kotlin, "union:Shape"), "UnionShape");
        assert_eq!(
            spelled(Language::Kotlin, "list<optional<union:Shape>>[3]"),
            "List<UnionShape?>"
        );
        let unnamed = unit_type(
            Language::Kotlin,
            &read("union:Other"),
            &Names,
            &mut C11Declarations::default(),
        )
        .expect_err("no import names the union");
        assert!(unnamed.contains("`union:Other`"), "{unnamed}");
        // Rust names the same sum inside its bounded list and its optional.
        assert_eq!(spelled(Language::Rust, "union:Shape"), "UnionShape");
        assert_eq!(
            spelled(Language::Rust, "list<optional<union:Shape>>[3]"),
            "::sce_forge_runtime::portable::BoundedList<Option<UnionShape>, 3, SceStorage>"
        );
        // Go names its value struct inside its slice and the runtime's
        // optional (docs/adr/0092, section 7 item 4).
        assert_eq!(spelled(Language::Go, "union:Shape"), "UnionShape");
        assert_eq!(
            spelled(Language::Go, "list<optional<union:Shape>>[3]"),
            "[]optional.Of[UnionShape]"
        );
        let unnamed = unit_type(
            Language::Go,
            &read("union:Other"),
            &Names,
            &mut C11Declarations::default(),
        )
        .expect_err("no import names the union");
        assert!(unnamed.contains("`union:Other`"), "{unnamed}");
        // C++ names its struct inside its bounded list and `std::optional`
        // (docs/adr/0092, section 7, the C++ row).
        assert_eq!(spelled(Language::Cpp, "union:Shape"), "UnionShape");
        assert_eq!(
            spelled(Language::Cpp, "list<optional<union:Shape>>[3]"),
            "::SCE::Forge::OwnedList<std::optional<UnionShape>, 3, SceStorage>"
        );
        // Python names its class inside `list` and `Optional` (docs/adr/0092,
        // section 7, the Python row).
        assert_eq!(spelled(Language::Python, "union:Shape"), "UnionShape");
        assert_eq!(
            spelled(Language::Python, "list<optional<union:Shape>>[3]"),
            "list[Optional[UnionShape]]"
        );
        // C11 names the typedef its unit declares, and a composition over it by
        // that type, inside the struct of each composition.
        assert_eq!(spelled(Language::C11, "union:Shape"), "UnionShape");
        let mut c11 = C11Declarations::default();
        assert_eq!(
            unit_type(
                Language::C11,
                &read("list<optional<union:Shape>>[3]"),
                &Names,
                &mut c11
            ),
            Ok("sce_list_3_opt_union_UnionShape_t".to_string())
        );
        assert!(
            c11.defs
                .iter()
                .any(|def| def.contains("    bool present;\n    UnionShape value;\n")),
            "{:#?}",
            c11.defs
        );
        for lang in Language::ALL.iter().copied() {
            if crate::forge::codegen_matrix::UNION_BACKENDS.contains(&lang) {
                continue;
            }
            assert_eq!(
                unit_type(
                    lang,
                    &read("union:Shape"),
                    &Names,
                    &mut C11Declarations::default()
                ),
                Err(crate::forge::value_type::union_unlowered("Shape")),
                "{lang:?}"
            );
        }
    }

    #[test]
    fn c11_declares_each_composition_once_inner_first() {
        let mut c11 = C11Declarations::default();
        let outer = unit_type(
            Language::C11,
            &read("list<list<bytes[4]>[2]>[3]"),
            &Names,
            &mut c11,
        )
        .expect("spelled");
        assert_eq!(outer, "sce_list_3_list_2_bytes_4_t");
        let again = unit_type(Language::C11, &read("list<bytes[4]>[2]"), &Names, &mut c11)
            .expect("spelled");
        assert_eq!(again, "sce_list_2_bytes_4_t");
        assert_eq!(c11.defs.len(), 3, "{:#?}", c11.defs);
        assert!(c11.defs[0].contains("uint8_t data[4];") && c11.defs[0].contains("sce_bytes_4_t"));
        assert!(c11.defs[1].contains("sce_bytes_4_t items[2];"));
        assert!(c11.defs[2].contains("sce_list_2_bytes_4_t items[3];"));
        assert!(c11.defs[2].starts_with("#ifndef SCE_LIST_3_LIST_2_BYTES_4_DECLARED"));
        // A text is held in the buffer every header of its bound shares.
        let text = unit_type(
            Language::C11,
            &read("optional<string[8]>"),
            &Names,
            &mut c11,
        )
        .expect("spelled");
        assert_eq!(text, "sce_opt_string_8_t");
        assert!(c11.texts.contains(&8));
        // An enum is mangled by its document, a record by its payload type.
        assert_eq!(
            unit_type(
                Language::C11,
                &read("list<enum:Level>[2]"),
                &Names,
                &mut c11
            )
            .expect("spelled"),
            "sce_list_2_enum_doc_level_t"
        );
        assert_eq!(
            unit_type(
                Language::C11,
                &read("optional<record:Item>"),
                &Names,
                &mut c11
            )
            .expect("spelled"),
            "sce_opt_record_ItemPayload_t"
        );
    }
}
