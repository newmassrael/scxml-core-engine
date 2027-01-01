// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the ECMAScript a document of the static data model is lowered to calls the
//! runtime it is installed with, and how it writes a type to it.

use crate::forge::model::SceType;

/// The global of the script engine the library is bound to, so every lowered
/// expression reads `$SceStatic.<member>`.
///
/// ⚠ A global, not a `<data>` value: the Interpreter carries a data value
/// between its script engine and the machine as plain data, and an object
/// whose members are functions comes out of that with none of them
/// (`$SceStatic.U8.add` was "not a function", measured 2026-09-30). The
/// library is installed by the expression of a `<data>` instead, which writes
/// the global as it runs and leaves the `<data>` holding a flag.
pub const RUNTIME_GLOBAL: &str = "$SceStatic";

/// The objects of the language, and the predicate of the SCXML processor,
/// that the lowered text reads, each as the member of the library that holds
/// it as it stood when the library was installed.
///
/// A variable is a global of the script's scope under its id, and `Math`,
/// `String` or `Number` is an id a document may give: the generated backends
/// hold such a variable like any other. Read by its own name, the object
/// would be whatever the variable holds once it is initialised. The library
/// takes each object before any variable is (the `<data>` that installs it is
/// the document's first; `static_js/sce_static.js` takes them as the
/// parameters of the function it is), and the lowered text reads no object of
/// the language by another name than these (docs/adr/0213, D11).
pub const HELD_BIGINT: &str = "$SceStatic.BigInt";

pub const HELD_ERROR: &str = "$SceStatic.Error";

pub const HELD_IN: &str = "$SceStatic.In";

pub const HELD_MATH: &str = "$SceStatic.Math";

pub const HELD_NUMBER: &str = "$SceStatic.Number";

pub const HELD_STRING: &str = "$SceStatic.String";

/// What `_event.data` is read through: the Interpreter's own name for the data
/// of the event being processed. The expression lowerer spells a field of it
/// as a call of the library's `field` (`ExprTarget::Js`).
pub const PAYLOAD_ACCESSOR: &str = "_event.data";

/// The integer widths the library implements, and so the only ones an
/// operation may be checked at. A width outside this list has no
/// `$SceStatic.<I|U><bits>` to call — the lowering refuses it rather than write
/// a call that fails at run time.
pub const INTEGER_WIDTHS: [u8; 4] = [8, 16, 32, 64];

/// The type the library's `field` holds an enum field to: the array of the
/// names its variants declare. An enum a composed value holds at any depth is
/// read by the same array ([`crate::forge::composed_lowering::ecmascript::JsComposed`]).
pub fn variant_list(variants: &[&str]) -> String {
    let names: Vec<String> = variants.iter().map(|name| format!("'{name}'")).collect();
    format!("[{}]", names.join(", "))
}

/// The type the library reads a map or a set of by (docs/adr/0108, D10):
/// `{key: K}` for a map and `{key: K, set: true}` for a set, `K` the key's
/// type as [`key_descriptor`] writes it. `map` is the place of the map, read
/// where the expression or the statement stands
/// ([`crate::forge::types::TypeCtx::value_of`]), and `base` the scope the
/// statechart names its types in, in which a record key's fields are read.
/// `None` for a place that holds no map or set, and for a key the scope does
/// not resolve.
///
/// It names no order: a read, a replace and a remove find their key by its
/// text and call no comparison (docs/adr/0207, D4). A put is handed
/// `forge::static_js::put_descriptor`.
pub fn map_descriptor(
    map: &crate::forge::value_path::Place,
    base: Option<&crate::forge::value_type::TypeScope>,
) -> Option<String> {
    keyed_descriptor(map, base, None)
}

/// The descriptor of the map or the set at `map`: its key, `set: true` for a
/// set, `order`, the function of its comparison, where one is handed, and
/// `lookup: 'sorted'` for a type of the sorted lookup (docs/adr/0263, D4).
pub fn keyed_descriptor(
    map: &crate::forge::value_path::Place,
    base: Option<&crate::forge::value_type::TypeScope>,
    order: Option<&str>,
) -> Option<String> {
    let key = map.map_key()?;
    let scope = match base {
        Some(base) => Some(crate::forge::value_path::scope_at(base, &key.scope)?),
        None => None,
    };
    let key = key_descriptor(&key.ty, scope)?;
    let set = if map.is_set() { ", set: true" } else { "" };
    let order = order
        .map(|function| format!(", order: {function}"))
        .unwrap_or_default();
    let lookup = map
        .ty
        .map_lookup()
        .and_then(crate::forge::value_type::MapLookup::word)
        .map(|word| format!(", lookup: '{word}'"))
        .unwrap_or_default();
    Some(format!("{{key: {key}{set}{order}{lookup}}}"))
}

/// The type of a key as the library's `keyText` reads it (docs/adr/0108, D1):
/// the kind of the key wherever the kind decides its canonical text, so every
/// fixed-width integer is `'integer'` (its text is its decimal digits, whatever
/// its width), and `'bool'`, `'enum'`, `'string'` and `'bytes'` the others; a
/// record key is `{record: [[field, K], ...]}`, its fields in the order its
/// schema declares them, each read in the scope of the record's own document.
/// `None` for a type that is no key, and for a record `scope` does not hold.
pub fn key_descriptor(
    key: &crate::forge::value_type::ValueType,
    scope: Option<&crate::forge::value_type::TypeScope>,
) -> Option<String> {
    use crate::forge::value_type::ValueType;
    match key {
        ValueType::Scalar(scalar) => match scalar {
            SceType::Uint8
            | SceType::Uint16
            | SceType::Uint32
            | SceType::Uint64
            | SceType::Int8
            | SceType::Int16
            | SceType::Int32
            | SceType::Int64 => Some("'integer'".to_string()),
            SceType::Bool => Some("'bool'".to_string()),
            SceType::Enum(_) => Some("'enum'".to_string()),
            SceType::Float32 | SceType::Float64 | SceType::String | SceType::Bytes => None,
        },
        ValueType::Text { .. } | ValueType::Regexp { .. } => Some("'string'".to_string()),
        ValueType::Bytes { .. } => Some("'bytes'".to_string()),
        ValueType::Record { alias } => {
            let record = scope?.records.get(alias)?;
            let fields = record
                .fields
                .iter()
                .map(|(id, ty)| {
                    key_descriptor(ty, Some(&record.scope)).map(|field| {
                        format!(
                            "[{}, {field}]",
                            crate::literal_escape::ecmascript_string_literal(id)
                        )
                    })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(format!("{{record: [{}]}}", fields.join(", ")))
        }
        ValueType::Optional { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => None,
        ValueType::Param { .. } => {
            unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
        }
    }
}
