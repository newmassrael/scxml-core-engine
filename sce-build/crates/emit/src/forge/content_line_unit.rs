// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The unit of a `sce:encoding="content-line"` codec, rendered (SCE_FORGE.md
//! §4.6.4, docs/adr/0010).
//!
//! A content-line codec is one RFC 5545 component, so none of the positional
//! codec's machinery has anything to say about it, and it is rendered here rather
//! than through `render_codec`'s positional path, which never sees one. What such a
//! codec is, how long it may be and which backend generates it is
//! [`crate::forge::content_line_codec`]'s to say.
//!
//! The context below carries data only, each entry's property, kind, bounds and
//! type spellings, and the template writes every statement: the line grammar
//! (unfolding, TEXT escapes, quoting, folding) is the runtime's
//! (`sce_forge_runtime::content_line`), so none of it is spelled in this generator
//! either.

use crate::forge::content_line_codec::{
    bound_literal, max_encoded_bytes_with, refusal, rust_storage, RUST_RUNTIME,
};
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::import_context::ImportContext;
use crate::forge::lang_ctx::LangCtx;
use crate::forge::model::{CodecModel, ContentLineEntry, LineHeld, Measured, SceType};
use crate::language::Language;

/// Render a content-line codec for `lang`.
pub fn render(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
    lang: Language,
) -> Result<String, ForgeError> {
    if let Some(why) = refusal(lang, m) {
        return Err(ForgeError::from(GenerateError::unsupported_at(
            why,
            m.source_location.clone(),
        )));
    }
    match lang {
        Language::Rust => render_rust(env, m, imports),
        Language::Kotlin => render_kotlin(env, m, imports),
        Language::Cpp => render_cpp(env, m, imports),
        Language::Go => render_go(env, m, imports),
        Language::Python => render_python(env, m, imports),
        Language::C11 => render_c(env, m, imports),
        Language::Swift => render_swift(env, m, imports),
    }
}

/// What an entry's value is, as the templates branch on it.
fn kind(entry: &ContentLineEntry) -> &'static str {
    match entry.present_type() {
        SceType::String => "string",
        SceType::Bool => "bool",
        SceType::Enum(_) => "enum",
        ty if ty.is_signed() => "int",
        _ => "uint",
    }
}

/// What a template needs of an entry or parameter that is an enum, written and
/// read by the text of its variants (docs/adr/0015): the table it matches
/// against, the conversion of a carrier into the enum's own type, whether the
/// enum is open, and the expression that takes `value` to its carrier. Empty for
/// anything else.
fn enum_keys(l: &LangCtx, ty: &SceType, value: &str) -> serde_json::Map<String, serde_json::Value> {
    let mut keys = serde_json::Map::new();
    if let SceType::Enum(r) = ty {
        keys.insert("enum_alias".into(), r.alias.clone().into());
        keys.insert("enum_from".into(), l.enum_from_underlying(&r.alias).into());
        keys.insert("enum_to".into(), l.codec_carrier_expr(ty, value).into());
        keys.insert("enum_is_open".into(), l.enum_is_open(&r.alias).into());
        keys.insert("carrier_type".into(), l.enum_carrier_type(&r.alias).into());
        // A required entry starts at the first variant the enum declares, as a CBOR
        // enum field does: a closed set need not declare the zero a language would
        // start it at.
        keys.insert("enum_default".into(), l.enum_default_expr(&r.alias).into());
        // One more than the longest text, for a backend that reads a value into a
        // buffer of a size fixed at compile time: a value that fills it is longer
        // than any text, and names no variant.
        let longest = l
            .enum_texts(&r.alias)
            .iter()
            .map(|row| row.text.len())
            .max()
            .unwrap_or(0);
        keys.insert("enum_cap".into(), (longest + 1).into());
        // The conversion to the carrier as a function name, for a backend whose
        // holder is not one name: C11 reads a value out of `self->x[i]` or
        // `rec->x`, and the template writes the call over that holder.
        keys.insert(
            "enum_to_fn".into(),
            l.codec_carrier_expr(ty, "\u{1}")
                .trim_end_matches("(\u{1})")
                .to_string()
                .into(),
        );
    }
    keys
}

/// The tables of the enums the codec reads an entry by, one for each enum in
/// the order an entry first names it, as a template writes them out.
fn insert_enum_tables(
    ctx: &mut serde_json::Map<String, serde_json::Value>,
    l: &LangCtx,
    m: &CodecModel,
) {
    let model = m
        .content_line
        .as_ref()
        .expect("a content-line codec carries its entries");
    let mut tables: Vec<serde_json::Value> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for entry in &model.entries {
        let SceType::Enum(r) = entry.present_type() else {
            continue;
        };
        if seen.contains(&r.alias.as_str()) {
            continue;
        }
        seen.push(&r.alias);
        let rows: Vec<serde_json::Value> = l
            .enum_texts(&r.alias)
            .iter()
            .map(|row| serde_json::json!({ "text": row.text, "value": row.value.to_string() }))
            .collect();
        tables.push(serde_json::json!({ "alias": r.alias, "rows": rows }));
    }
    ctx.insert("enum_tables".into(), tables.into());
}

/// The width in bits of an integer type, as the bound its entry's read is held
/// to — written into the context once so no template spells a width.
fn int_bits(ty: &SceType) -> Option<u32> {
    Some(match ty {
        SceType::Uint8 | SceType::Int8 => 8,
        SceType::Uint16 | SceType::Int16 => 16,
        SceType::Uint32 | SceType::Int32 => 32,
        SceType::Uint64 | SceType::Int64 => 64,
        _ => return None,
    })
}

/// The smallest and largest number an integer type holds, as the bounds its
/// entry's read and write are held to — for a backend whose integer carries no
/// width of its own.
fn int_range(ty: &SceType) -> Option<(i64, u64)> {
    Some(match ty {
        SceType::Uint8 => (0, u64::from(u8::MAX)),
        SceType::Uint16 => (0, u64::from(u16::MAX)),
        SceType::Uint32 => (0, u64::from(u32::MAX)),
        SceType::Uint64 => (0, u64::MAX),
        SceType::Int8 => (i64::from(i8::MIN), i8::MAX as u64),
        SceType::Int16 => (i64::from(i16::MIN), i16::MAX as u64),
        SceType::Int32 => (i64::from(i32::MIN), i32::MAX as u64),
        SceType::Int64 => (i64::MIN, i64::MAX as u64),
        _ => return None,
    })
}

/// The value entries of `m` in declaration order, each with the parameters
/// declared for its property, as the context the templates read. `value_type`
/// is this backend's type for one value of an entry (`string_type` spells a
/// string of at most `n` bytes); the callers wrap it as their language makes an
/// entry optional or a list.
fn entries_context(
    l: &LangCtx,
    m: &CodecModel,
    string_type: impl Fn(u32) -> String,
    default_of: impl Fn(&SceType) -> Option<String>,
) -> Vec<serde_json::Value> {
    let model = m
        .content_line
        .as_ref()
        .expect("a content-line codec carries its entries");
    let value_type = |e: &ContentLineEntry| match e.present_type() {
        SceType::String => string_type(e.max_size.unwrap_or(0)),
        other => l.type_name(other).into_owned(),
    };
    // A bound as this language's reader and writer take it; C11 holds a number
    // of its own for each array and reads none of these.
    let literal = |bound: Option<u32>| -> Option<String> {
        match (l.language(), bound) {
            (Language::C11, None) => None,
            (lang @ Language::C11, Some(_)) => Some(bound_literal(lang, bound)),
            (
                lang @ (Language::Rust
                | Language::Cpp
                | Language::Kotlin
                | Language::Go
                | Language::Python
                | Language::Swift),
                bound,
            ) => Some(bound_literal(lang, bound)),
        }
    };
    let struct_name = l
        .base_context(&m.name)
        .get("struct_name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    model
        .entries
        .iter()
        .filter(|e| e.param.is_none())
        .map(|e| {
            let is_records = model.reads_records(e);
            let params: Vec<serde_json::Value> = model
                .parameters_of(e)
                .map(|p| {
                    let name = l.codec_field_id(&p.id);
                    let mut param = serde_json::json!({
                        "name": name,
                        "local": format!("field_{name}"),
                        "param": p.param,
                        "kind": kind(p),
                        // What a template branches on is whether a line without
                        // the parameter is refused: it is of a bare type
                        // (docs/adr/0055, section 8).
                        "required": p.is_required(),
                        "max_size": p.max_size,
                        "max_size_lit": literal(p.max_size),
                        "value_type": value_type(p),
                        "default": default_of(p.present_type()),
                    });
                    // A parameter's carrier is taken from a local of the line
                    // that holds the parameter, `pv`.
                    param
                        .as_object_mut()
                        .expect("a json object")
                        .extend(enum_keys(l, p.present_type(), "pv"));
                    param
                })
                .collect();
            let name = l.codec_field_id(&e.id);
            let mut entry = serde_json::json!({
                "name": name,
                "local": format!("field_{name}"),
                "property": e.property,
                "kind": kind(e),
                "text": e.text,
                "required": e.is_required(),
                "max_size": e.max_size,
                "max_size_lit": literal(e.max_size),
                "max_count": e.max_count,
                // One value a line, on several lines.
                "is_list": e.repeated && !is_records,
                // One line holding a list of values (docs/adr/0014).
                "is_values": model.reads_values(e),
                // Several lines, each a record of its parameters and its value or
                // values (docs/adr/0014). The parameters are members of the record
                // and not of the codec, and the record is a type of its own.
                "is_records": is_records,
                "separator": e.separator,
                "max_values": e.max_values,
                "max_values_lit": literal(e.max_values),
                "record_type": is_records.then(|| format!(
                    "{struct_name}{}Line",
                    crate::letter_case::to_pascal_case(e.id.clone())
                )),
                "value_member": l.codec_field_id(if e.separator.is_some() { "values" } else { "value" }),
                "value_type": value_type(e),
                "bits": int_bits(e.present_type()),
                "min": int_range(e.present_type()).map(|r| r.0),
                "max": int_range(e.present_type()).map(|r| r.1),
                "default": default_of(e.present_type()),
                // What a line record or a list starts its value at, kept apart from
                // `default`, which a template reads for the field that holds the
                // record or the list.
                "value_default": default_of(e.present_type()),
                "params": params,
            });
            entry
                .as_object_mut()
                .expect("a json object")
                .extend(enum_keys(l, e.present_type(), "v"));
            entry
        })
        .collect()
}

/// The component the codec reads and writes, as the name between `BEGIN:` and
/// `END:`.
fn insert_component(ctx: &mut serde_json::Map<String, serde_json::Value>, m: &CodecModel) {
    ctx.insert(
        "component".into(),
        m.content_line
            .as_ref()
            .map(|c| c.component.clone())
            .unwrap_or_default()
            .into(),
    );
}

fn render_kotlin(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::Kotlin, imports);
    let mut ctx = l.base_context(&m.name);
    l.insert_imports(&mut ctx, imports);
    // Owned values, as every Kotlin codec holds them: a string is a `String`, a
    // list a `MutableList`, and an optional entry or parameter absent is `null`.
    // A required entry starts at its type's own default and is filled in by
    // decode.
    let mut entries = entries_context(
        &l,
        m,
        |_| "String".to_string(),
        |ty| Some(l.default_expr(ty)),
    );
    shape_fields(
        &mut entries,
        &FieldShapes {
            list_of: &|t| format!("MutableList<{t}>"),
            list_default: Some("mutableListOf()"),
            optional_type: &|t| l.codec_optional_of(t),
            optional_default: Some("null"),
        },
    );
    // docs/adr/0081 step 4: the component is printed from its plan, the value
    // and each line record implementing the interface of what they present,
    // and encoded over any source of it.
    ctx.insert(
        "kotlin_source".into(),
        crate::forge::generator::kotlin_content_line_printed(m, imports),
    );
    insert_component(&mut ctx, m);
    insert_enum_tables(&mut ctx, &l, m);
    ctx.insert("entries".into(), entries.into());
    l.render(env, "codec_content_line", ctx)
}

fn render_swift(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::Swift, imports);
    let mut ctx = l.base_context(&m.name);
    l.insert_imports(&mut ctx, imports);
    // Owned values, as every Swift codec holds them: a string is a `String`, a list an `Array`, and
    // an optional entry or parameter absent is `nil`. A required entry starts at its type's own
    // default (an enum at its first declared variant) and is filled in by decode.
    let mut entries = entries_context(
        &l,
        m,
        |_| "String".to_string(),
        |ty| Some(l.default_expr(ty)),
    );
    shape_fields(
        &mut entries,
        &FieldShapes {
            list_of: &|t| format!("[{t}]"),
            list_default: Some("[]"),
            optional_type: &|t| l.codec_optional_of(t),
            optional_default: Some("nil"),
        },
    );
    // The members of the struct in declaration order, which its memberwise initializer takes: an
    // entry, then the parameters declared for it unless they are members of its line record.
    let mut fields: Vec<serde_json::Value> = Vec::new();
    for entry in &entries {
        fields.push(serde_json::json!({
            "name": entry["name"],
            "field_type": entry["field_type"],
        }));
        if entry["is_records"].as_bool() != Some(true) {
            for param in entry["params"].as_array().into_iter().flatten() {
                fields.push(serde_json::json!({
                    "name": param["name"],
                    "field_type": param["field_type"],
                }));
            }
        }
    }
    insert_component(&mut ctx, m);
    insert_enum_tables(&mut ctx, &l, m);
    ctx.insert("entries".into(), entries.into());
    ctx.insert("fields".into(), fields.into());
    l.render(env, "codec_content_line", ctx)
}

fn render_cpp(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::Cpp, imports);
    let mut ctx = l.base_context(&m.name);
    l.insert_imports(&mut ctx, imports);
    insert_enum_tables(&mut ctx, &l, m);
    // docs/adr/0081 step 4: the codec is printed from its plan, every entry
    // presented through an accessor and encoded over any source of it.
    ctx.insert(
        "cpp_source".into(),
        crate::forge::generator::cpp_content_line_printed(m, imports).into(),
    );
    l.render(env, "codec_content_line", ctx)
}

fn render_python(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::Python, imports);
    let mut ctx = l.base_context(&m.name);
    l.insert_imports(&mut ctx, imports);
    let mut entries = entries_context(&l, m, |_| "str".to_string(), |ty| Some(l.default_expr(ty)));
    // docs/adr/0081 step 4: the component is printed from its plan, every
    // entry presented over a `Protocol` and encoded over any source of it. The
    // printer says what type and default each field of the value and of each
    // line record is declared with: an integer held alone in the class of its
    // width, a text a `str`, a list a `List` each instance starts empty, an
    // optional entry or parameter `None`.
    let (printed, declared, records) =
        crate::forge::generator::python_content_line_printed(m, imports);
    let model = m
        .content_line
        .as_ref()
        .expect("a content-line codec carries its entries");
    for (entry, e) in entries
        .iter_mut()
        .zip(model.entries.iter().filter(|e| e.param.is_none()))
    {
        let (ty, default) = &declared[&e.id];
        entry["field_type"] = ty.clone().into();
        entry["default"] = default.clone().into();
        if let Some((value_type, value_default, hold)) = records.get(&e.id) {
            entry["value_field_type"] = value_type.clone().into();
            entry["value_field_default"] = value_default.clone().into();
            entry["record_hold"] = hold.clone().into();
        }
        for (param, p) in entry["params"]
            .as_array_mut()
            .into_iter()
            .flatten()
            .zip(model.parameters_of(e))
        {
            let (ty, default) = &declared[&p.id];
            param["field_type"] = ty.clone().into();
            param["default"] = default.clone().into();
        }
    }
    ctx.insert("python_source".into(), printed);
    insert_component(&mut ctx, m);
    insert_enum_tables(&mut ctx, &l, m);
    ctx.insert("entries".into(), entries.into());
    l.render(env, "codec_content_line", ctx)
}

fn render_go(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::Go, imports);
    let mut ctx = l.base_context(&m.name);
    l.insert_imports(&mut ctx, imports);
    // Owned values, as every Go codec holds them: a string is a `string`, a list a
    // slice, and an optional entry or parameter an `optional.Of[T]`, absent at its
    // zero value. A field starts at its zero value, which is the right start for
    // every kind this codec holds.
    let mut entries = entries_context(&l, m, |_| "string".to_string(), |_| None);
    shape_fields(
        &mut entries,
        &FieldShapes {
            list_of: &|t| format!("[]{t}"),
            list_default: None,
            optional_type: &|t| l.codec_optional_of(t),
            optional_default: None,
        },
    );
    // `math` is imported for the bounds of an integer entry's read, and only
    // then: an unused import is a compile error in Go.
    let uses_math = entries.iter().any(|e| e["bits"].is_u64());
    ctx.insert("uses_math".into(), uses_math.into());
    insert_component(&mut ctx, m);
    insert_enum_tables(&mut ctx, &l, m);
    ctx.insert("entries".into(), entries.into());
    l.render(env, "codec_content_line", ctx)
}

/// How a backend spells an entry that is a list or is optional, and what such
/// a field starts at, for [`shape_fields`].
struct FieldShapes<'a> {
    /// The type of a list of `t`: of values, or of the line records of a repeated
    /// property (docs/adr/0014).
    list_of: &'a dyn Fn(&str) -> String,
    /// The start of a list, when the backend spells one.
    list_default: Option<&'a str>,
    /// The type of a value that may be absent.
    optional_type: &'a dyn Fn(&str) -> String,
    /// What an absent value starts at, when the backend spells one.
    optional_default: Option<&'a str>,
}

/// Give each entry and each of its parameters the type of the field that holds
/// it — the value's type when it is required, the backend's optional spelling
/// when it is not, its list type for a list — and list the parameters that may be
/// absent, which an encode must check against an absent property. A required
/// value keeps the `default` the context gave it.
fn shape_fields(entries: &mut [serde_json::Value], shapes: &FieldShapes<'_>) {
    for entry in entries {
        let value_type = entry["value_type"].as_str().unwrap_or_default().to_string();
        let required = entry["required"].as_bool() == Some(true);
        if entry["is_records"].as_bool() == Some(true) {
            let record_type = entry["record_type"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            entry["field_type"] = (shapes.list_of)(&record_type).into();
            entry["default"] = shapes.list_default.into();
        } else if entry["is_list"].as_bool() == Some(true)
            || entry["is_values"].as_bool() == Some(true)
        {
            entry["field_type"] = (shapes.list_of)(&value_type).into();
            entry["default"] = shapes.list_default.into();
        } else if !required {
            entry["field_type"] = (shapes.optional_type)(&value_type).into();
            entry["default"] = shapes.optional_default.into();
        } else {
            entry["field_type"] = value_type.into();
        }
        if let Some(serde_json::Value::Array(params)) = entry.get_mut("params") {
            for param in params {
                let value_type = param["value_type"].as_str().unwrap_or_default().to_string();
                if param["required"].as_bool() == Some(true) {
                    param["field_type"] = value_type.into();
                } else {
                    param["field_type"] = (shapes.optional_type)(&value_type).into();
                    param["default"] = shapes.optional_default.into();
                }
            }
        }
        mark_optional_params(entry);
    }
}

/// List, as `optional_params`, the parameters of `entry` that may be absent:
/// an encode of an absent property must check that none of them is given.
fn mark_optional_params(entry: &mut serde_json::Value) {
    let optional: Vec<serde_json::Value> = entry["params"]
        .as_array()
        .map(|params| {
            params
                .iter()
                .filter(|p| p["required"].as_bool() != Some(true))
                .map(|p| serde_json::json!({ "name": p["name"] }))
                .collect()
        })
        .unwrap_or_default();
    entry["optional_params"] = optional.into();
}

/// What a C11 codec holds of `e`, of each kind it holds a variable number of
/// (docs/adr/0077 §7): `size_*` of a text, `values_*` of a line of values,
/// `count_*` of a repeated property's lines. `*_bound` is the bound as the
/// runtime's readers take it, `SIZE_MAX` where the protocol states none, and
/// `*_cap` the capacity an array is sized at and a reader holds: the
/// deployment's, or the bound. A container with neither is refused before this
/// renders ([`refusal`]).
fn c11_held_keys(item: &mut serde_json::Value, e: &ContentLineEntry) {
    for held in e.held() {
        let key = match held {
            LineHeld::Text => "size",
            LineHeld::Values => "values",
            LineHeld::Lines => "count",
        };
        item[format!("{key}_bound")] = e
            .bound(held)
            .map_or_else(|| "SIZE_MAX".to_string(), |n| format!("{n}U"))
            .into();
        item[format!("{key}_cap")] = e
            .storage(held)
            .expect("C11 refuses a container it holds no number of before it renders")
            .into();
    }
}

/// How a C11 codec holds `item`, the context of an entry `e` or of one of its
/// parameters, by the member paths its template reads and writes it through. The
/// value of one that may be absent (`optional`) is the `value` of the struct
/// `sce/c/forge/optional.h` declares for its element, present when its `present`
/// member is true (docs/adr/0055, section 8), and the declaration that struct needs
/// first is added to `declarations` once:
///
/// - `value_ref`: the member that holds the value of a number, a `bool` or an enum;
/// - `data_ref`: the member that holds the data written to a line — the buffer of
///   a string, and the value itself for any other kind;
/// - `len_ref`: the member that holds the length of a string held beside its
///   buffer, none for one held as every text of the machine is, ended by its
///   terminator;
/// - `present_ref`: the member that says a value that may be absent is present.
fn c11_hold(
    l: &LangCtx,
    item: &mut serde_json::Value,
    e: &ContentLineEntry,
    optional: bool,
    declarations: &mut Vec<String>,
) {
    c11_held_keys(item, e);
    let name = item["name"].as_str().unwrap_or_default().to_string();
    let value = if optional {
        let held = l.c11_codec_optional(e.present_type(), e.storage(LineHeld::Text));
        if !held.declaration.is_empty() && !declarations.contains(&held.declaration) {
            declarations.push(held.declaration);
        }
        item["field_type"] = held.type_name.into();
        format!("{name}.value")
    } else {
        name.clone()
    };
    let (data, len) = match (e.present_type(), optional) {
        (SceType::String, true) => (format!("{value}.data"), None),
        (SceType::String, false) => (name.clone(), Some(format!("{name}_len"))),
        _ => (value.clone(), None),
    };
    item["optional_c"] = optional.into();
    item["value_ref"] = value.into();
    item["data_ref"] = data.into();
    item["len_ref"] = len.into();
    item["present_ref"] = format!("{name}.present").into();
}

fn render_c(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::C11, imports);
    let mut ctx = l.base_context(&m.name);
    l.insert_imports(&mut ctx, imports);
    crate::forge::unit_names::insert_c_codec_symbols(&mut ctx, &m.name);
    // A required string is a fixed array the size of its bound beside its
    // length, and a list an array of them beside a count. An entry or parameter
    // that may be absent is the struct `sce/c/forge/optional.h` declares for its
    // element (docs/adr/0055, section 5), the one a statechart's variable of the
    // same type is held in: no allocation, as the rest of the C11 runtime. An
    // entry with no bound is refused before this renders ([`refusal`]), so
    // every array here has one.
    let mut entries = entries_context(&l, m, |_| "char".to_string(), |_| None);
    let codec_snake = crate::letter_case::to_snake_case(m.name.clone());
    let content = m
        .content_line
        .as_ref()
        .expect("a content-line codec carries its entries");
    let mut declarations: Vec<String> = Vec::new();
    for (entry, e) in entries
        .iter_mut()
        .zip(content.entries.iter().filter(|e| e.param.is_none()))
    {
        // A list, a list of values and a line record are held by the shapes
        // their own members give them, never by the struct of one value.
        let alone = ["is_list", "is_values", "is_records"]
            .iter()
            .all(|key| entry[*key].as_bool() != Some(true));
        c11_hold(&l, entry, e, !e.is_required() && alone, &mut declarations);
        if let Some(serde_json::Value::Array(params)) = entry.get_mut("params") {
            for (param, p) in params.iter_mut().zip(content.parameters_of(e)) {
                c11_hold(&l, param, p, !p.is_required(), &mut declarations);
            }
        }
        // The parameters an encode of an absent property must find absent, by
        // the member each is present in.
        let optional_params: Vec<serde_json::Value> = entry["params"]
            .as_array()
            .map(|params| {
                params
                    .iter()
                    .filter(|p| p["required"].as_bool() != Some(true))
                    .map(|p| serde_json::json!({ "present_ref": p["present_ref"] }))
                    .collect()
            })
            .unwrap_or_default();
        entry["optional_params"] = optional_params.into();
        // A line record is a typedef of its own, named from the codec and the entry
        // as the codec's own typedef is (`<codec>_t`).
        if entry["is_records"].as_bool() == Some(true) {
            entry["record_type"] = format!(
                "{codec_snake}_{}_line_t",
                entry["name"].as_str().unwrap_or_default()
            )
            .into();
        }
        // The bounds of an integer entry's read, as C literals: a 64-bit literal
        // needs its width said, and the smallest int64 has no literal at all.
        let (min, max) = (entry["min"].as_i64(), entry["max"].as_u64());
        if let (Some(min), Some(max)) = (min, max) {
            entry["max_expr"] = if entry["kind"] == "uint" {
                format!("UINT64_C({max})")
            } else {
                format!("INT64_C({max})")
            }
            .into();
            entry["min_expr"] = if min == i64::MIN {
                "INT64_MIN".to_string()
            } else {
                format!("INT64_C({min})")
            }
            .into();
        }
    }
    ctx.insert("optional_declarations".into(), declarations.into());
    insert_component(&mut ctx, m);
    insert_enum_tables(&mut ctx, &l, m);
    // One buffer serves every enum the codec reads, so it is the size of the
    // widest: one more than the longest text of any of them.
    let word_cap = m
        .content_line
        .as_ref()
        .into_iter()
        .flat_map(|c| c.entries.iter())
        .filter_map(|e| match e.present_type() {
            SceType::Enum(r) => l
                .enum_texts(&r.alias)
                .iter()
                .map(|row| row.text.len())
                .max(),
            _ => None,
        })
        .max()
        .map_or(0, |longest| longest + 1);
    ctx.insert("enum_word_cap".into(), word_cap.into());
    ctx.insert("entries".into(), entries.into());
    // What this node writes at most: each text and list at what it holds, the
    // deployment's capacity where it gives one.
    let max_encoded_bytes = max_encoded_bytes_with(
        m,
        &|alias: &str| {
            l.enum_texts(alias)
                .iter()
                .map(|row| row.text.len() as u64)
                .max()
                .unwrap_or(0)
        },
        Measured::Held,
    )
    .expect("C11 refuses a content-line entry it holds no number of before it renders");
    ctx.insert("max_encoded_bytes".into(), max_encoded_bytes.into());
    l.render(env, "codec_content_line", ctx)
}

/// The field id the tag of one value of the list `e` is named by: a text in a
/// list has a tag of its own, apart from the list's.
fn value_id(e: &ContentLineEntry) -> String {
    e.value_slot_id()
}

/// The field id the tag of a line record's list of values is named by.
fn values_id(e: &ContentLineEntry) -> String {
    e.values_slot_id()
}

/// A bound as the `Option<usize>` a content-line reader takes.
fn rust_bound_arg(bound: Option<u32>) -> String {
    bound.map_or_else(|| "None".to_string(), |n| format!("Some({n})"))
}

fn render_rust(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
) -> Result<String, ForgeError> {
    use crate::forge::storage_fields::rust_storage_tag;
    let l = LangCtx::new(Language::Rust, imports);
    let mut ctx = l.base_context(&m.name);
    l.insert_imports(&mut ctx, imports);
    let model = m
        .content_line
        .as_ref()
        .expect("a content-line codec carries its entries");
    // docs/adr/0065: whether the encode can refuse a value, which decides what
    // `encode` and `encode_to_vec` return.
    ctx.insert(
        "encode_may_fail".into(),
        crate::forge::codec_totality::may_fail(m, imports).into(),
    );
    // docs/adr/0137, amendment of 2026-12-13: a component its document states
    // is exchanged per link is decoded by functions out of line and cold.
    ctx.insert("frame_read_cold".into(), m.frequency.is_per_link().into());
    // A value is held at a storage profile, each text and list in what the
    // profile answers for its tag (docs/adr/0077 §7). A content line is
    // unescaped and unfolded as it is read, so nothing borrows the frame.
    let str_ty = |id: &str| {
        format!(
            "<S as {RUST_RUNTIME}::HoldsStr<{}>>::Str",
            rust_storage_tag(&m.name, id)
        )
    };
    let list_ty = |id: &str, entry: &str| {
        format!(
            "<S as {RUST_RUNTIME}::HoldsList<{}>>::List<{entry}>",
            rust_storage_tag(&m.name, id)
        )
    };
    let mut entries = entries_context(&l, m, |_| String::new(), |_| None);
    let values = model.entries.iter().filter(|e| e.param.is_none());
    for (entry, e) in entries.iter_mut().zip(values) {
        let is_text = e.present_type() == &SceType::String;
        let plain = l.type_name(e.present_type()).into_owned();
        let required = e.is_required();
        // The type of one value of the entry, where it is one of a list.
        let one = if is_text {
            str_ty(&value_id(e))
        } else {
            plain.clone()
        };
        entry["max_size_arg"] = rust_bound_arg(e.max_size).into();
        entry["max_values_arg"] = rust_bound_arg(e.max_values).into();
        // A decode counts the lines of a repeated property where a count is
        // judged: past its `sce:max-count`, or none where it is required. The
        // list may hold fewer than were read, past a profile's capacity.
        entry["counts_lines"] = (e.repeated && (e.max_count.is_some() || e.is_required())).into();
        // The type a text read for this entry is built in: one of the list, or
        // the entry's own where it holds one value.
        entry["str_type"] = one.clone().into();
        let (field_type, local_type, local_init) = if model.reads_records(e) {
            // A line record is a struct of its own, and the field a list of
            // them. What its value member holds is one value, or the list a
            // separator makes.
            let record = format!("{}In<S>", entry["record_type"].as_str().unwrap_or_default());
            entry["value_field_type"] = if e.separator.is_some() {
                list_ty(&values_id(e), &one)
            } else {
                one.clone()
            }
            .into();
            entry["value_str_type"] = one.clone().into();
            let list = list_ty(&e.id, &record);
            (list.clone(), list, "Default::default()".to_string())
        } else if model.reads_values(e) {
            // One line holding a list: the field is the list, and its local an
            // option, so a second line of the property is told from the first.
            let list = list_ty(&e.id, &one);
            (list.clone(), l.codec_optional_of(&list), "None".to_string())
        } else if e.repeated {
            let list = list_ty(&e.id, &one);
            (list.clone(), list, "Default::default()".to_string())
        } else {
            let value = if is_text { str_ty(&e.id) } else { plain };
            entry["str_type"] = value.clone().into();
            let optional = l.codec_optional_of(&value);
            if required {
                (value, optional, "None".to_string())
            } else {
                (optional.clone(), optional, "None".to_string())
            }
        };
        entry["field_type"] = field_type.into();
        entry["local_type"] = local_type.into();
        entry["local_init"] = local_init.into();
        let params = model.parameters_of(e);
        if let Some(serde_json::Value::Array(rows)) = entry.get_mut("params") {
            for (param, p) in rows.iter_mut().zip(params) {
                let value = if p.present_type() == &SceType::String {
                    str_ty(&p.id)
                } else {
                    l.type_name(p.present_type()).into_owned()
                };
                param["str_type"] = value.clone().into();
                param["value_type"] = value.clone().into();
                param["max_size_arg"] = rust_bound_arg(p.max_size).into();
                param["field_type"] = if p.is_required() {
                    value
                } else {
                    l.codec_optional_of(&value)
                }
                .into();
            }
        }
    }
    let storage = rust_storage(m);
    let name = crate::letter_case::to_pascal_case(m.name.clone());
    ctx.insert(
        "text_bounds".into(),
        storage
            .text_tags
            .iter()
            .map(|tag| {
                format!("<S as {RUST_RUNTIME}::HoldsStr<{tag}>>::Str: {RUST_RUNTIME}::SceStr")
            })
            .collect::<Vec<_>>()
            .join(", ")
            .into(),
    );
    crate::forge::generator::insert_rust_storage(&mut ctx, &m.name, storage.fields, &[], false);
    ctx.insert(
        "default_profile_holds".into(),
        crate::forge::generator::codec_inline_holds(m, imports).into(),
    );
    ctx.insert("storage_trait".into(), format!("{name}Storage").into());
    insert_component(&mut ctx, m);
    insert_enum_tables(&mut ctx, &l, m);
    ctx.insert("entries".into(), entries.into());
    ctx.insert(
        "codec_struct_derives_attr".into(),
        crate::rust_derive_policy::RustDeriveCategory::CodecStruct
            .derives_attr()
            .into(),
    );
    l.render(env, "codec_content_line", ctx)
}
