// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A field of a typed record a generated machine holds, an event's payload or the
//! request and the result of a host-run invocation, in each target language: the
//! type the field is generated as, and what writes it as the JSON its event or
//! completion carries.

use crate::forge::expr;
use crate::forge::lang_ctx::LangCtx;

use crate::forge::model::{EntryField, EntryType, SceType};
use crate::forge::type_spelling::{
    c_type, optional_of, rust_param_type, C11_LENT_BYTES_VIEW, RUST_FRAME_BYTES,
};
use crate::literal_escape;

/// The parameter type a generated HOST interface method takes for `ty`, on
/// `lang`.
///
/// A thin `pub(crate)` door onto [`crate::forge::lang_ctx::LangCtx::param_type`], which is the SSOT
/// every other per-language signature already resolves through (algorithms,
/// bounded collections, filters). §scxml-G-7's `<sce:action>` interface is one
/// more signature, so it resolves the same way rather than growing a seventh
/// per-language type table beside the six that exist. The one shape it cannot
/// express is C11's `bytes`, which is a pointer plus a length — two parameters
/// from one field — and `native_action::params_for` owns that expansion.
///
/// Primitive by construction: every `ty` here is a scalar a payload field or a
/// typed expression has, or that scalar made optional, and no value of an enum
/// is a host argument (`native_action::static_argument_type` refuses it, and
/// `schema_is_native_payload_eligible` refuses an enum-typed field before any
/// signature is collected).
///
/// An argument that may be absent (docs/adr/0055, step 10) is the backend's own
/// optional type over the type a present value is passed as: the one spelling
/// every other surface of the backend gives the type ([`optional_of`]), and on
/// C11 the struct `sce/c/forge/optional.h` declares for the element. A text or a
/// byte string a Rust host borrows is borrowed inside the optional too
/// (`Option<&str>`, `Option<&[u8]>`), and one a C++ host views is viewed inside it
/// (`std::optional<std::string_view>`), as an algorithm's parameter is on each.
pub(crate) fn host_param_type(lang: crate::language::Language, ty: &EntryType) -> String {
    let ctx = LangCtx::primitive(lang);
    match ty {
        // A C++ host is lent a text and a byte string as the views an algorithm's
        // parameter is, whatever storage the machine holds them in.
        EntryType::Scalar(scalar) if matches!(lang, crate::language::Language::Cpp) => {
            algorithm_scalar_param_type(lang, scalar)
        }
        EntryType::Scalar(scalar) => ctx.param_type(scalar),
        EntryType::Optional { elem } => match lang {
            crate::language::Language::C11 => crate::forge::static_lowering::c11_optional_type(
                c_type(elem),
            )
            .unwrap_or_else(|| {
                panic!(
                    "a C11 host method's optional parameter of {elem:?} was spelled: \
                         `host_optional_argument_spelled` refuses the elements that have no struct \
                         where the machine is lowered"
                )
            }),
            crate::language::Language::Rust => format!("Option<{}>", rust_param_type(elem)),
            crate::language::Language::Cpp => {
                let present = algorithm_scalar_param_type(lang, elem);
                optional_of(lang, &present).expect("C++ wraps the view in `std::optional`")
            }
            crate::language::Language::Kotlin
            | crate::language::Language::Go
            | crate::language::Language::Python
            | crate::language::Language::Swift => {
                let present = ctx.type_name(elem);
                optional_of(lang, &present)
                    .expect("these backends spell it as a wrap of the present type")
            }
        },
    }
}

/// The type an algorithm generated for `lang` declares its parameter of the scalar
/// `ty` with: the one spelling [`algorithm_param_type`] gives every algorithm's
/// signature, for a statechart's adapter that hands such a parameter on as it is
/// (`forge::static_lowering`, an `AdapterParam::Scalar`). A text is the view
/// the algorithm takes (`&str` in Rust, `std::string_view` in C++), and so
/// is a byte string (`&[u8]` in Rust, docs/adr/0184, D2), so the argument the
/// call site spells for the algorithm's own signature is the one the adapter
/// takes. Not for a value of an enum, which an adapter crosses into
/// the enum document's type.
pub(crate) fn algorithm_scalar_param_type(lang: crate::language::Language, ty: &SceType) -> String {
    debug_assert!(
        !matches!(ty, SceType::Enum(_)),
        "an adapter crosses a value of an enum; it does not hand it on as it is"
    );
    algorithm_param_type(&LangCtx::primitive(lang), ty)
}

/// The Rust type one field of a typed record is generated as — an event
/// schema's payload, or a host-run invocation's request or result.
///
/// Owned field types resolve through the runtime's types so one emission
/// compiles on both runtime profiles:
///   - `bytes`  -> `SceBytes<CAP, SceStorage>`, the portable byte string
///     `BoundedList<u8, CAP, SceStorage>` in the storage its holder chooses
///     (`Inline`, the CAP bytes in the value, or `Heap`, grown and never
///     past CAP; docs/adr/0086, section 16.3). CAP is the field's
///     `sce:max-size` (default `BYTES_DEFAULT_MAX`).
///   - `string` -> `SceString`, the engine's event text (`String` under
///     std, `heapless::String<MAX_EVENT_STRING_LEN>` under no_std; the
///     runtime owns that choice, like `StateChain`) — never a bare
///     `String`, which a no-alloc no_std target cannot resolve.
///
/// Both deref to `[u8]` / `str`, so the payload's parts borrow them as the
/// `&[u8]` / `&str` an `Actions` trait method takes (docs/adr/0124). Every other
/// primitive resolves through `LangCtx::type_name`; the callers admit
/// primitive fields only, so no enum-alias arm is hit. An optional field
/// (docs/adr/0055) is the backend's optional type over the type its present
/// value is ([`rust_record_present_type`]).
pub fn rust_record_field_type(l: &LangCtx, f: &EntryField) -> String {
    // docs/adr/0111, D7: a lent byte string is held as the view of the slot a
    // pool lent it in, which holds the slot, a few words whatever its bound.
    if f.lent {
        return RUST_FRAME_BYTES.to_string();
    }
    let present = rust_record_present_type(l, f);
    match f.sce_type {
        // An optional field is held in the backend's one optional type over its
        // present value's (docs/adr/0055).
        EntryType::Optional { .. } => l
            .optional_of(&present)
            .expect("Rust spells an optional value"),
        EntryType::Scalar(_) => present,
    }
}

/// The Rust type a present value of one field of a typed record is generated as
/// ([`rust_record_field_type`]): the field's own type, or the type an optional
/// field holds when it is present.
pub fn rust_record_present_type(l: &LangCtx, f: &EntryField) -> String {
    match f.sce_type.present_type() {
        SceType::Bytes => {
            let cap = crate::forge::limits::resolve_bytes_max(f.max_size);
            format!(
                "::sce_rust_runtime::SceBytes<{cap}, {}>",
                crate::forge::composed_lowering::RUST_STORAGE
            )
        }
        SceType::String => "::sce_rust_runtime::SceString".to_string(),
        other => l.type_name(other).into_owned(),
    }
}

/// The enum a `sce-static` machine declares for the alias a payload field is
/// typed with. A document whose payload names an enum it does not import is
/// refused where it is lowered ([`crate::forge::static_lowering::lower`]), so a
/// field that reaches a builder without one is a routing defect. A typed
/// host-run request's enum field is declared by the same lowering, and its
/// record is built from the same list
/// ([`crate::forge::host_invoker_interface::render_rust`]).
pub fn static_enum_of<'e>(
    enums: &'e [crate::forge::static_lowering::StaticEnumType],
    alias: &str,
) -> &'e crate::forge::static_lowering::StaticEnumType {
    enums.iter().find(|e| e.alias == alias).unwrap_or_else(|| {
        panic!(
            "a payload field of enum `{alias}` reached a builder that was given no \
             declaration of it: the static lowering declares an enum a payload holds \
             before the payload is built"
        )
    })
}

/// [`rust_record_field_type`] for a caller outside this module.
pub(crate) fn rust_record_type(f: &EntryField) -> String {
    rust_record_field_type(&LangCtx::primitive(crate::language::Language::Rust), f)
}

/// The expression spelling the record `receiver` (a binding of a generated
/// record struct over `fields`) as the JSON its completion or event carries,
/// laid out for a statement indented by `indent`.
///
/// ⚠ JSON has no byte string, so a `bytes` field rides as its byte-exact
/// Latin-1 text (`PayloadFields::bytes` reads it back the same way), and a
/// text is quoted and escaped. A field of an enum the machine declares
/// (`static_enums`) rides as the variant's declared name, quoted, as a saved
/// state holds it.
pub fn rust_record_wire_of(
    fields: &[EntryField],
    receiver: &str,
    indent: &str,
    static_enums: &[crate::forge::static_lowering::StaticEnumType],
) -> String {
    let mut items = String::new();
    let mut args = String::new();
    for f in fields {
        // How a present value `held` of the field is written: a place, or a
        // reference to one.
        let present = |held: &str| match f.sce_type.present_type() {
            SceType::Bytes => format!(
                "::sce_rust_runtime::event_payload::quote(\
&::sce_rust_runtime::event_payload::bytes_as_payload_text(&{held}))"
            ),
            SceType::String => format!("::sce_rust_runtime::event_payload::quote(&{held})"),
            SceType::Enum(r) => {
                let e = static_enum_of(static_enums, &r.alias);
                let arms: String = e
                    .variants
                    .iter()
                    .map(|v| {
                        format!(
                            "{}::{} => \"{}\", ",
                            e.ty,
                            v.ident,
                            literal_escape::escape_rust(v.declared.clone())
                        )
                    })
                    .collect();
                format!("::sce_rust_runtime::event_payload::quote(match {held} {{ {arms}}})")
            }
            // A float by its own width's shortest digits in ECMAScript's
            // notation (ARCHITECTURE.md, "JSON Number Text"; docs/adr/0163,
            // D9), which `Display` does not write.
            SceType::Float32 => format!("::sce_rust_runtime::event_payload::float32_json({held})"),
            SceType::Float64 => format!("::sce_rust_runtime::event_payload::float64_json({held})"),
            _ => held.to_string(),
        };
        // A 64-bit integer crosses as the text of its digits.
        let wide = matches!(f.sce_type.present_type(), SceType::Uint64 | SceType::Int64);
        let held = format!("{receiver}.{}", f.id);
        let (value, wire) = match f.sce_type {
            // An optional value is `null` where it is absent, its key written
            // all the same (docs/adr/0055, section 4), so the quotes of a 64-bit
            // integer are the present value's own.
            EntryType::Optional { .. } => {
                let written = crate::forge::rust_optional::payload_written(&held, &|v| {
                    match f.sce_type.present_type() {
                        SceType::Bytes | SceType::String | SceType::Enum(_) => present(v),
                        // The present value is lent: a float's writer takes
                        // the value itself.
                        SceType::Float32 | SceType::Float64 => present(&format!("*{v}")),
                        _ if wide => format!("format!(\"\\\"{{}}\\\"\", {})", present(v)),
                        _ => format!("{}.to_string()", present(v)),
                    }
                });
                ("{}", written)
            }
            EntryType::Scalar(_) if wide => ("\\\"{}\\\"", present(&held)),
            EntryType::Scalar(_) => ("{}", present(&held)),
        };
        if !items.is_empty() {
            items.push_str(", ");
        }
        items.push_str(&format!("\\\"{}\\\":{value}", f.id));
        args.push_str(&format!(", {wire}"));
    }
    format!(
        "::sce_rust_runtime::payload_wire(format_args!(\n{indent}    \
\"{{{{{items}}}}}\"{args}\n{indent}))"
    )
}

/// The C11 spelling of a typed record as the JSON its event or completion
/// carries: the statements of a function that writes the object into its
/// parameters `out` of `cap` bytes, each part written where it stands, behind a
/// cursor, with no buffer of their own, since a buffer of the object's size on
/// a stack overflows a microcontroller's (docs/adr/0086, section 8.5 (d)).
/// `receiver` is a pointer to the record (`payload`, `result`); the statements
/// `return false` when a field cannot be spelled or the object does not fit,
/// so they belong in a function that answers `bool`, and they end before its
/// `return true`.
pub struct C11RecordWire {
    pub body: String,
}

pub(crate) fn c11_record_wire(fields: &[EntryField], receiver: &str) -> C11RecordWire {
    c11_record_wire_of(fields, receiver, &[])
}

/// The statement that writes `text`, the content of a C string literal, with
/// the text writer `_w` of a [`C11RecordWire`] body (`sce/text.h`), which keeps
/// what fits and says when a part did not; the body asks it once, at its end.
fn c11_wire_put(text: &str) -> String {
    format!("    {}\n", c11_put_literal("&_w", text))
}

/// The C statement that puts the string literal of content `literal` (already
/// spelled as C writes it, escapes included) with the text writer `writer`, a
/// `sce_text_writer_t *` expression (`sce/text.h`): at the literal's own
/// length, which the compiler knows (`SCE_TEXT_PUT_LITERAL`), so no length is
/// measured at run time and an optimizer bounds the copy by the literal. Every
/// text the C lowering spells is put by this; a text of the run is put by
/// `sce_text_put_text`.
pub(crate) fn c11_put_literal(writer: &str, literal: &str) -> String {
    format!("SCE_TEXT_PUT_LITERAL({writer}, \"{literal}\");")
}

/// The statement that runs `call`, the text writer's call of a value
/// (`sce_text_put_u64(&_w, ...)`), in a [`C11RecordWire`] body.
fn c11_wire_put_with(call: &str) -> String {
    format!("    {call};\n")
}

/// The statement that runs `call`, a writer of its own at the end of what `_w`
/// holds (`out + _w.len`, `cap - _w.len`) that answers whether it wrote, and
/// moves `_w` past what it wrote; the function returns false when it did not,
/// or when `_w` had already cut a part.
fn c11_wire_wrote(call: &str) -> String {
    format!(
        "    if (_w.cut || !({call})) {{\n        return false;\n    }}\n    \
_w.len += sce_text_length(out + _w.len);\n"
    )
}

/// [`c11_record_wire`] over fields that may hold an enum the machine declares
/// (`static_enums`): it rides as the variant's declared name, quoted, as a saved
/// state holds it. A value no variant names is one the writer refuses, as it
/// refuses a real that is not finite.
pub fn c11_record_wire_of(
    fields: &[EntryField],
    receiver: &str,
    static_enums: &[crate::forge::static_lowering::StaticEnumType],
) -> C11RecordWire {
    // Written by the runtime's text writer, never the C library's formatter,
    // which a machine's core does not call (docs/adr/0110, D1).
    let mut body = String::from("    sce_text_writer_t _w = sce_text_writer(out, cap);\n");
    // What goes before the next key: the object's opening brace, and a comma
    // between each two members after it.
    let mut before = "{";
    for f in fields {
        let id = &f.id;
        // ⚠ A `bytes` field rides as its byte-exact Latin-1 text and a
        // `string` is quoted and escaped, both written in place — this backend
        // has no allocator.
        let key = format!("{before}\\\"{id}\\\":");
        before = ",";
        // An optional field (docs/adr/0055, section 4) is written with its key
        // always, `null` where it is absent, through the wire writer of a
        // `sce-static` machine, the one kind of machine whose payload holds one.
        if let EntryType::Optional { elem } = &f.sce_type {
            let field = format!("{receiver}->{id}");
            let present = match elem {
                SceType::Bool => format!("sce_forge_wire_bool({field}.value)"),
                SceType::Int64 => format!("sce_forge_wire_wide_int({field}.value)"),
                SceType::Uint64 => format!("sce_forge_wire_wide_uint({field}.value)"),
                SceType::Int8 | SceType::Int16 | SceType::Int32 => {
                    format!("sce_forge_wire_int((int64_t){field}.value)")
                }
                SceType::Uint8 | SceType::Uint16 | SceType::Uint32 => {
                    format!("sce_forge_wire_uint((uint64_t){field}.value)")
                }
                SceType::Float32 | SceType::Float64 => {
                    format!("sce_forge_wire_real((double){field}.value)")
                }
                SceType::String => format!("sce_forge_wire_string({field}.value.data)"),
                // A present byte string longer than its buffer, which a body of
                // a seam written in C may answer, is refused whole, as one that
                // is always present is, and never read past its buffer.
                SceType::Bytes => {
                    body.push_str(&format!(
                        "    if ({field}.present && {field}.value.len > sizeof({field}.value.data)) {{\n        \
return false;\n    }}\n"
                    ));
                    format!(
                        "sce_forge_wire_bytes((sce_forge_bytes_view_t){{ {field}.value.data, {field}.value.len }})"
                    )
                }
                // The name the enum declares for the value, which the wire carries
                // as a string; a value no variant names is written as none is.
                SceType::Enum(r) => {
                    let e = static_enum_of(static_enums, &r.alias);
                    let arms: String = e
                        .variants
                        .iter()
                        .map(|v| {
                            format!(
                                "case {}: _name_{id} = \"{}\"; break; ",
                                v.ident,
                                literal_escape::escape_c(v.declared.clone())
                            )
                        })
                        .collect();
                    body.push_str(&format!(
                        "    const char *_name_{id} = NULL;\n    \
if ({field}.present) {{\n        \
switch ({field}.value) {{ {arms}default: break; }}\n        \
if (_name_{id} == NULL) {{\n            return false;\n        }}\n    }}\n"
                    ));
                    format!("sce_forge_wire_string(_name_{id})")
                }
            };
            body.push_str(&c11_wire_put(&key));
            body.push_str(&c11_wire_wrote(&format!(
                "sce_forge_wire_json({field}.present ? {present} : sce_forge_wire_null(), out + _w.len, \
                 cap - _w.len)"
            )));
            continue;
        }
        match f.sce_type.present_type() {
            SceType::Bytes => {
                body.push_str(&c11_wire_put(&key));
                body.push_str(&c11_wire_wrote(&format!(
                    "{receiver}->{id}_len <= sizeof({receiver}->{id}) && \
                     sce_payload_quote_bytes({receiver}->{id}, {receiver}->{id}_len, out + _w.len, \
                     cap - _w.len)"
                )));
            }
            SceType::String => {
                body.push_str(&c11_wire_put(&key));
                body.push_str(&c11_wire_wrote(&format!(
                    "sce_payload_quote({receiver}->{id}, out + _w.len, cap - _w.len)"
                )));
            }
            SceType::Bool => {
                body.push_str(&c11_wire_put(&key));
                body.push_str(&format!(
                    "    if ({receiver}->{id}) {{\n        {}\n    }} else {{\n        {}\n    }}\n",
                    c11_put_literal("&_w", "true"),
                    c11_put_literal("&_w", "false")
                ));
            }
            // A real is written as ECMAScript spells it on every engine
            // (ARCHITECTURE.md, "JSON Number Text"), in place like a text
            // field, by the seam `_sce_real_text` (`sce/real_text.h`): the core
            // formats no real itself (docs/adr/0110, D1). A 32-bit one is the
            // double it widens to. JSON has no spelling for a value that is not
            // finite, so the writer refuses it, told apart without `<math.h>`:
            // a value less itself is zero exactly when it is finite. The seam
            // answers the length it wrote, 0 for none.
            SceType::Float64 | SceType::Float32 => {
                let real = format!("(double){receiver}->{id}");
                body.push_str(&format!(
                    "    if (!({real} - {real} == 0.0)) {{\n        return false;\n    }}\n"
                ));
                body.push_str(&c11_wire_put(&key));
                body.push_str(&c11_wire_wrote(&format!(
                    "_sce_real_text({real}, out + _w.len, cap - _w.len) != 0u"
                )));
            }
            // A 64-bit integer crosses as the text of its digits.
            SceType::Uint64 => {
                body.push_str(&c11_wire_put(&format!("{key}\\\"")));
                body.push_str(&c11_wire_put_with(&format!(
                    "sce_text_put_u64(&_w, (uint64_t){receiver}->{id})"
                )));
                body.push_str(&c11_wire_put("\\\""));
            }
            SceType::Uint8 | SceType::Uint16 | SceType::Uint32 => {
                body.push_str(&c11_wire_put(&key));
                body.push_str(&c11_wire_put_with(&format!(
                    "sce_text_put_u64(&_w, (uint64_t){receiver}->{id})"
                )));
            }
            SceType::Int64 => {
                body.push_str(&c11_wire_put(&format!("{key}\\\"")));
                body.push_str(&c11_wire_put_with(&format!(
                    "sce_text_put_i64(&_w, (int64_t){receiver}->{id})"
                )));
                body.push_str(&c11_wire_put("\\\""));
            }
            SceType::Int8 | SceType::Int16 | SceType::Int32 => {
                body.push_str(&c11_wire_put(&key));
                body.push_str(&c11_wire_put_with(&format!(
                    "sce_text_put_i64(&_w, (int64_t){receiver}->{id})"
                )));
            }
            // The variant's declared name, quoted, each a literal of its own; a
            // value no variant names is refused.
            SceType::Enum(r) => {
                let e = static_enum_of(static_enums, &r.alias);
                let arms: String = e
                    .variants
                    .iter()
                    .map(|v| {
                        format!(
                            "case {}: {} break; ",
                            v.ident,
                            c11_put_literal(
                                "&_w",
                                &format!(
                                    "\\\"{}\\\"",
                                    literal_escape::escape_c(v.declared.clone())
                                )
                            )
                        )
                    })
                    .collect();
                body.push_str(&c11_wire_put(&key));
                body.push_str(&format!(
                    "    switch ({receiver}->{id}) {{ {arms}default: return false; }}\n"
                ));
            }
        }
    }
    // The closing brace, and the opening one too for a record of no fields; an
    // object one part of which did not fit is refused whole.
    let close = if fields.is_empty() { "{}" } else { "}" };
    body.push_str(&c11_wire_put(close));
    body.push_str("    if (_w.cut) {\n        return false;\n    }\n");
    C11RecordWire { body }
}

/// The C type the present value of `f`, an optional field of the element `elem`
/// (docs/adr/0055), is held in: the buffer of its `sce:max-size` for a text or a
/// byte string, as a record's field is, and the element's own type otherwise —
/// the machine's type for an enum. What [`crate::forge::static_lowering::optional_present`]
/// answers for the C11 target, so a payload's field and a record's are one type.
fn c11_optional_present(l: &LangCtx, elem: &SceType, f: &EntryField) -> String {
    match (elem, f.max_size) {
        (SceType::String, Some(bound)) => {
            crate::forge::static_lowering::c_string_storage_type(bound)
        }
        (SceType::Bytes, Some(bound)) => crate::forge::static_lowering::c_bytes_storage_type(bound),
        _ => l.type_name(elem).into_owned(),
    }
}

/// [`c11_payload_field_decl`] for a caller outside this module, which has no
/// [`LangCtx`] of its own: the primitive C11 context.
pub(crate) fn c11_record_field_decl(f: &EntryField) -> String {
    c11_payload_field_decl(&LangCtx::primitive(crate::language::Language::C11), f)
}

/// One C11 payload-struct field declaration for EventSchema field `f`.
///
/// A `bytes` field lowers to a no-alloc fixed-capacity buffer plus a
/// length sibling (`uint8_t <id>[CAP]; size_t <id>_len;`), reusing the
/// codec bounded-bytes storage shape. CAP resolves from the field's
/// `sce:max-size`, else `BYTES_DEFAULT_MAX`. The inject seam copies the
/// struct by value, so the buffer is owned and survives the event queue;
/// the native guard reads `<id>` and `<id>_len` (see the C bytes-equality
/// lowering in [`crate::forge::expr`]). RFC §bytesguard-3 B4. Every other field type
/// is a self-contained scalar via [`crate::forge::lang_ctx::LangCtx::type_name`].
pub fn c11_payload_field_decl(l: &LangCtx, f: &EntryField) -> String {
    // docs/adr/0111, D7: a byte string lent on is held as the view of the slot a
    // pool lent it in, which holds the slot, a few words whatever its bound.
    if f.lent {
        return format!("    {C11_LENT_BYTES_VIEW} {};\n", f.id);
    }
    // An optional field (docs/adr/0055) is the struct `sce/c/forge/optional.h`
    // declares over its present value's type, which a text holds in the buffer of
    // its bound, so a record taken whole from the payload holds the same type.
    if let EntryType::Optional { elem } = &f.sce_type {
        let ty =
            crate::forge::static_lowering::c11_optional_type(&c11_optional_present(l, elem, f))
                .expect(
                    "an optional text or byte string with no sce:max-size is refused where the \
                 machine is lowered (CTarget::unsupported)",
                );
        return format!("    {ty} {};\n", f.id);
    }
    let present = f.sce_type.present_type();
    if matches!(present, SceType::Bytes) {
        let cap = crate::forge::limits::resolve_bytes_max(f.max_size);
        format!("    uint8_t {}[{cap}];\n    size_t {}_len;\n", f.id, f.id)
    } else {
        let ty = l.type_name(present).into_owned();
        format!("    {ty} {};\n", f.id)
    }
}

/// The Python expression that spells `value`, a present value of the schema type
/// `ty`, at the form it crosses the wire in, where that is not the value itself:
/// shared by an inject seam's `data` and the record a host completes an `<invoke>`
/// with, so the two cannot write one value two ways. `None` for a value
/// `json.dumps` writes as it is.
///
/// ⚠ JSON has no byte string, and `json.dumps` REFUSES one, so a `bytes` field
/// rides the wire as its byte-exact Latin-1 text (the lift reads it back the same
/// way). An enum rides as the name its document declares for the value, and a
/// 64-bit integer as the text of its digits (ARCHITECTURE.md, "JSON Number
/// Text"): a number past 2^53 - 1 is refused by a reader on every engine.
pub fn python_payload_wire_value(ty: &SceType, value: &str) -> Option<String> {
    match ty {
        SceType::Bytes => Some(format!("{value}.decode(\"latin-1\")")),
        SceType::Enum(_) => Some(format!("{value}.sce_name")),
        SceType::Uint64 | SceType::Int64 => Some(format!("str({value})")),
        _ => None,
    }
}

/// The Go expression that spells `value`, a present value of the schema type
/// `ty`, at the form it crosses the wire in: the one spelling of a payload field
/// shared by an inject seam's `Data` and the record a host completes an
/// `<invoke>` with, so the two cannot write one value two ways.
///
/// A 64-bit integer crosses as the text of its digits (ARCHITECTURE.md, "JSON
/// Number Text"): a reader that takes a JSON number through a double carries one
/// past 2^53 - 1 with its low bits wrong, so a number past that is refused.
pub fn go_payload_wire_value(ty: &SceType, value: &str) -> String {
    match ty {
        SceType::Bytes => format!("sce.BytesAsPayloadText({value})"),
        // The name the enum document declares for the value, which is what
        // the enum's `String` answers.
        SceType::Enum(_) => format!("{value}.String()"),
        SceType::Uint64 => format!("sce.Uint64PayloadText({value})"),
        SceType::Int64 => format!("sce.Int64PayloadText({value})"),
        _ => value.to_string(),
    }
}

/// The `PayloadPair` that spells one EventSchema field for the inject seam's `data`,
/// the wire the script engine binds `_event.data` from.
pub fn swift_payload_pair(f: &EntryField) -> String {
    let id = &f.id;
    // An optional field is written as `null` where it is absent and as its present
    // value's wire value where it is present, the key always written
    // (docs/adr/0055, section 4; `optionalJSON`).
    if let EntryType::Optional { .. } = &f.sce_type {
        let wire = match f.sce_type.present_type() {
            SceType::Enum(_) => "WireValue.text($0.declaredName)",
            SceType::Uint64 => "WireValue.unsigned64($0)",
            SceType::Int64 => "WireValue.signed64($0)",
            SceType::Uint8
            | SceType::Uint16
            | SceType::Uint32
            | SceType::Int8
            | SceType::Int16
            | SceType::Int32 => "WireValue.integer(Int64($0))",
            SceType::Float32 => "WireValue.real(Double($0))",
            SceType::Float64 => "WireValue.real($0)",
            SceType::Bool => "WireValue.truth($0)",
            SceType::String => "WireValue.text($0)",
            SceType::Bytes => "WireValue.bytes($0)",
        };
        return format!(".raw(\"{id}\", json: optionalJSON({id}) {{ {wire}.json }})");
    }
    match f.sce_type.present_type() {
        // The name the enum document declares for the value.
        SceType::Enum(_) => format!(".text(\"{id}\", {id}.declaredName)"),
        SceType::Uint64 => format!(".unsigned64(\"{id}\", {id})"),
        SceType::Int64 => format!(".signed64(\"{id}\", {id})"),
        SceType::Uint8
        | SceType::Uint16
        | SceType::Uint32
        | SceType::Int8
        | SceType::Int16
        | SceType::Int32 => format!(".integer(\"{id}\", {id})"),
        SceType::Float32 => format!(".real(\"{id}\", Double({id}))"),
        SceType::Float64 => format!(".real(\"{id}\", {id})"),
        SceType::Bool => format!(".truth(\"{id}\", {id})"),
        SceType::String => format!(".text(\"{id}\", {id})"),
        SceType::Bytes => format!(".bytes(\"{id}\", {id})"),
    }
}

/// The JSON value a record of entries is written with for its field `f`, read as
/// `value` — the member of the payload an inject seam built, or of the record
/// itself: a present value at the spelling its type deserves, and an optional one
/// (docs/adr/0055) as `null` where it is absent, the key always written.
pub fn cpp_payload_data_item(f: &EntryField, value: &str) -> String {
    let id = &f.id;
    // An enum rides as the name its document declares for the value, which the
    // enum's `sceLogName` answers; a 64-bit integer as the text of its digits.
    let written = |value: &str| match f.sce_type.present_type() {
        SceType::Enum(_) => format!("::std::string(sceLogName({value}))"),
        SceType::Uint64 | SceType::Int64 => format!("::std::to_string({value})"),
        _ => value.to_string(),
    };
    let field = |value: &str| {
        format!(
            "::SCE::Common::EventPayloadFields::field(\"{id}\", {})",
            written(value)
        )
    };
    match &f.sce_type {
        EntryType::Scalar(_) => field(value),
        EntryType::Optional { .. } => format!(
            "({value}.has_value() ? {} : ::SCE::Common::EventPayloadFields::absent(\"{id}\"))",
            field(&format!("*{value}"))
        ),
    }
}

/// The byte strings of the record of `event` a C++ machine `model` holds lent
/// on (docs/adr/0111, D7; docs/adr/0233, D9 step 2): those of a row of a link
/// it imports an argument lends on ([`crate::forge::lent::rows_lent_on`]),
/// each held as the view that holds the slot its frame lies in. None for any
/// other event.
pub fn cpp_rows_lent_on(
    model: &crate::model::SCXMLModel,
    event: &str,
) -> std::collections::BTreeSet<String> {
    if !model.is_link_row(event) {
        return std::collections::BTreeSet::new();
    }
    crate::forge::lent::rows_lent_on(model)
        .remove(event)
        .unwrap_or_default()
}

/// Per-language parameter type for an algorithm signature.
///
/// RFC §synth-5-A diverges from `cpp_param_type` for `bytes`: algorithms
/// emit a non-owning view (`SCE::Forge::Span<const std::uint8_t>`, the
/// runtime's `sce/forge/span.h`, docs/adr/0059) rather than
/// `const std::vector<uint8_t>&`, because RFC §synth-5-J-5 forbids STL
/// containers in the algorithm emit and span is the named
/// alternative. C11 lowers `bytes` to the borrowed `sce_forge_bytes_view_t`
/// (`{const uint8_t *data; size_t len}`) — its `.data[i]` / `.len` shape is
/// what `lower_algorithm_stmt`'s foreach arm reads, and the zero-copy view
/// matches the other five backends (all already borrow: Cpp `Span`,
/// Rust `&[u8]`, Go `[]byte`, …). A pure function reads its input, so it
/// takes the view, never the owned 256-byte `sce_forge_bytes_t` copy
/// (borrowed-by-default). A C++ algorithm takes a text as a view of it as well,
/// whatever holds it: a literal, a `std::string` or a text held in place
/// (docs/adr/0086, section 16.12). Other types and languages reuse
/// `param_type`.
pub fn algorithm_param_type(l: &LangCtx, ty: &SceType) -> String {
    use crate::language::Language;
    match (l.lang, ty) {
        (Language::Cpp, SceType::Bytes) => format!("{}<const std::uint8_t>", expr::CPP_SPAN),
        (Language::Cpp, SceType::String) => expr::CPP_TEXT_VIEW.to_string(),
        (Language::C11, SceType::Bytes) => "sce_forge_bytes_view_t".to_string(),
        // Swift takes no byte string yet (`swift_algorithm_unlowered`), and every
        // other parameter by value.
        (
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::C11
            | Language::Swift,
            _,
        ) => l.param_type(ty),
    }
}
