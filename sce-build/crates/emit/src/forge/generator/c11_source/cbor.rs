// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C11 printer of a CBOR codec's plan (docs/adr/0081 step 4, docs/adr/0101
//! Landing order step 4f, SCE_FORGE.md §4.6.1).
//!
//! The codec's own map keeps the template's form: one struct of its entries,
//! a decode that reads the keys in any order and an encode that writes the
//! entries present in ascending key order. What the template does not spell
//! is printed here from the plan, as the C++ printer prints it
//! (`cpp_source::cbor`): a signed integer, a float, a list, a record and a
//! union, at the entry's own level and below it. A value below an entry's own
//! level is read, written and checked by a walk of the plan's shape, with one
//! read, one write and, where a value of it can be refused, one check for each
//! record and union document the codec reaches, named for the codec and the
//! document and shared wherever it is met (docs/adr/0101, section 5.1).
//!
//! Every value is read where it stands, into the type a schema unit holds it
//! in (`schema_unit_type`, docs/adr/0101 section 5.3), so no read allocates and
//! none copies a value: a list is a fixed array of its bound beside its length,
//! a byte string a buffer of its bound beside its length, a text a buffer one
//! byte past its bound ended by its terminator, an optional value a `present`
//! flag beside it, a record its schema's payload struct and a union its unit's
//! struct. What those types hold and no encoding carries is refused before the
//! first byte is written, so a refusal leaves the writer untouched: a list
//! past its bound or below its lower count, a byte string past its bound, a
//! text whose buffer holds no terminator at its bound, and a union whose tag
//! names no case, each `SCE_FORGE_CODEC_CBOR_OUT_OF_RANGE`.

use super::super::*;
use crate::forge::cbor_codec::{self, CborComposite};
use crate::forge::codec_failure::CodecFailure;
use crate::forge::composed_lowering::{c11_case_ident, C11_UNION_CASES, C11_UNION_TAG};
use crate::forge::encode_plan::{
    CborEnum, CborField, CborItem, CborPlan, CborRecord, CborShape, CborUnion,
};
use crate::forge::schema_unit_type::{unit_type, C11Declarations};
use crate::generator::Language;

/// What the C11 template of a CBOR codec reads of the printer.
pub(crate) struct C11CborPrinted {
    /// The declarations of the types the codec's own entries hold a
    /// composition in, each under its guard, before the codec's struct: the
    /// buffer of each text's bound, then each composition, an inner one before
    /// the outer one that names it.
    pub(crate) declarations: Vec<String>,
    /// The read, the write and the check of each record and union document
    /// the entries reach, each declared before any is defined, so one reaches
    /// another whatever their order; empty for a map that reaches none.
    pub(crate) composites: String,
    /// For each entry, in declaration order, what the printer prints of it,
    /// or `None` for one the template prints.
    pub(crate) entries: Vec<Option<C11CborEntry>>,
}

/// One entry of the codec's own map as the printer prints it.
pub(crate) struct C11CborEntry {
    /// The type the codec's struct holds it in, an optional one's `present`
    /// flag included; `None` for a number, whose type the template spells.
    pub(crate) field_type: Option<String>,
    /// The read of its value from the cursor `c` into `*v`, at the indent of
    /// the decode's `case`.
    pub(crate) decode: String,
    /// The write of its value from `*self` after its key, at the indent the
    /// encode writes it at: a required entry's in the function's block, an
    /// optional one's inside the test of its `present` flag.
    pub(crate) encode: String,
    /// The refusal of a value of it no encoding carries, run before the map's
    /// head is written; empty for one whose every value is written.
    pub(crate) check: String,
}

/// Where a value stands in the type a schema unit declares, which decides the
/// type C11 holds a byte string in (docs/adr/0086, section 7.1): a record's
/// own field, bare or optional, is held as the unit holds one entry, in the
/// buffer of its bound beside a `size_t` length; every other value, inside a
/// list or held whole by an entry, in the composition's struct, beside a
/// `uint32_t` length.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Held {
    Field,
    Composed,
}

/// The statement that refuses a frame or a value with `failure`.
fn refuse(failure: CodecFailure) -> String {
    failure.raise_stmt(Language::C11)
}

/// The statements that run `call`, a read or a write that answers a status,
/// keeping it in `s` and returning it where it is a refusal.
fn checked(call: &str) -> String {
    format!("s = {call};\nif (s != SCE_FORGE_CODEC_OK) {{\n    return s;\n}}")
}

/// The test `test` that refuses with `failure`.
fn refused_if(test: &str, failure: CodecFailure) -> String {
    format!("if ({test}) {{\n    {}\n}}", refuse(failure))
}

/// The name a walk binds at `depth`: `base` followed by the depth, so a
/// nested walk names its own and hides none of its holder's.
fn bound_name(base: &str, depth: usize) -> String {
    format!("{base}{depth}")
}

/// A C string literal of `text`, a key of a record's map or a union's case.
fn literal(text: &str) -> String {
    format!("\"{}\"", filters::escape_c(text.to_string()))
}

/// A part of a type the plan could not say, which the compile refused before
/// any printer reads the plan.
fn unresolved(what: &str) -> ! {
    unreachable!(
        "`{what}` of a CBOR entry did not resolve, which the compile refuses before any \
         printer reads the plan (`cbor_codec::unheld_value`)"
    )
}

/// The C integer type of `bits` bits, of either sign where `signed`.
fn int_type(bits: u32, signed: bool) -> String {
    format!("{}int{bits}_t", if signed { "" } else { "u" })
}

/// The `<stdint.h>` limit `end` (`MIN` or `MAX`) of the integer type `ty`, as
/// the 64-bit integer `wide` a read is held to it in: `(uint64_t)UINT16_MAX`
/// of `uint16_t`.
fn int_limit(ty: &str, end: &str, wide: &str) -> String {
    format!("({wide}){}_{end}", ty.trim_end_matches("_t").to_uppercase())
}

/// The read of an integer of the type `ty` from the cursor `c` into the
/// local `raw` (`uint64_t` or `int64_t`), held to the type's range: major
/// type 1 below zero for a signed one (docs/adr/0101, section 2.1), a number
/// past the range `CBOR_OUT_OF_RANGE`.
fn int_read(c: &str, ty: &str, signed: bool, raw: &str) -> Vec<String> {
    if signed {
        vec![
            format!("int64_t {raw} = 0;"),
            checked(&format!(
                "sce_forge_cbor_read_int_within({c}, {}, {}, &{raw})",
                int_limit(ty, "MIN", "int64_t"),
                int_limit(ty, "MAX", "int64_t")
            )),
        ]
    } else {
        vec![
            format!("uint64_t {raw} = 0;"),
            checked(&format!(
                "sce_forge_cbor_read_uint_upto({c}, {}, &{raw})",
                int_limit(ty, "MAX", "uint64_t")
            )),
        ]
    }
}

/// `lines` as a block of their own, so the names they bind end with it.
fn block(lines: &[String]) -> String {
    format!("{{\n{}}}", indent(lines, 4))
}

/// Whether a value of `shape` that its C11 type holds can have no encoding: a
/// text, whose buffer may hold no terminator at its bound, a byte string and a
/// list, whose length may pass its bound or fall below its lower count, a
/// union, whose tag may name no case, and a record or an optional value that
/// holds one of them. A superset of what the plan's totality names
/// (`codec_totality::cbor_value_refuses`): a C type holds what the types of the
/// other languages do not.
fn can_refuse(shape: &CborShape) -> bool {
    match shape {
        CborShape::Text { .. } | CborShape::Bytes { .. } | CborShape::List { .. } => true,
        CborShape::Union(_) => true,
        CborShape::Record(record) => record_can_refuse(record),
        CborShape::Nullable(elem) => can_refuse(elem),
        CborShape::Int { .. } | CborShape::Float { .. } | CborShape::Bool | CborShape::Enum(_) => {
            false
        }
        CborShape::Decimal(decimal) => cbor_codec::decimal_unprinted(decimal),
        CborShape::Unresolved { what } => unresolved(what),
    }
}

/// Whether a record of `record` can have no encoding: a field of it can.
fn record_can_refuse(record: &CborRecord) -> bool {
    record.fields.iter().any(|field| can_refuse(&field.shape))
}

/// The member a record's field is held in.
fn member(field: &CborField) -> String {
    event_schema_field_ident(&field.id, Language::C11)
}

/// The printer of one codec's map: the codec's name, which the functions of
/// its records and unions begin with, since a C program holds every codec's in
/// one scope.
struct Printer {
    codec: String,
}

/// The prototypes and the definitions of the functions of a map's records and
/// unions.
#[derive(Default)]
struct Functions {
    prototypes: Vec<String>,
    definitions: Vec<String>,
}

impl Functions {
    /// The function `signature` (its return type, name and parameters), its
    /// body `lines`, after the comment `about`.
    fn define(&mut self, about: &str, signature: String, lines: &[String]) {
        self.prototypes.push(format!(
            "static inline sce_forge_codec_status_t {signature};"
        ));
        self.definitions.push(format!(
            "{about}static inline sce_forge_codec_status_t {signature} {{\n{}}}\n",
            indent(lines, 4)
        ));
    }
}

impl Printer {
    /// The codec's read, write and check of a value of the record or union
    /// document `name` (`what` is `record` or `union`), as `[decode, encode,
    /// check]`, named for the document, so a document met at two places, under
    /// two aliases, is read by one function.
    fn composite_fns(&self, what: &str, name: &str) -> [String; 3] {
        let document = filters::to_snake_case(name.to_string());
        let codec = &self.codec;
        [
            format!("{codec}_decode_{what}_{document}"),
            format!("{codec}_encode_{what}_{document}"),
            format!("{codec}_check_{what}_{document}"),
        ]
    }

    /// The statements that read a value of `shape` standing at `held` from the
    /// cursor `c` (a `sce_forge_cursor_t *`) into the place `place`, which the
    /// caller zeroed: a refusal is returned as it is. A number past its type's
    /// range, a text or a byte string past its bound and a list's count outside
    /// its bounds are `CBOR_OUT_OF_RANGE`, the count judged before any element
    /// is read (docs/adr/0101, section 3.3), as is a text that carries the byte
    /// its terminator is, which its buffer does not hold; a number a closed enum
    /// does not declare is `UNDECLARED_ENUM_VALUE`; `null` stands only for a
    /// list's element that may be absent. Every name it binds is suffixed by
    /// `depth`.
    fn read_stmts(
        &self,
        shape: &CborShape,
        c: &str,
        place: &str,
        held: Held,
        depth: usize,
    ) -> Vec<String> {
        let raw = bound_name("raw", depth);
        match shape {
            CborShape::Int {
                bits: 64,
                signed: false,
            } => vec![checked(&format!("sce_forge_cbor_read_uint({c}, &{place})"))],
            CborShape::Int { bits, signed } => {
                let ty = int_type(*bits, *signed);
                let mut lines = int_read(c, &ty, *signed, &raw);
                lines.push(format!("{place} = ({ty}){raw};"));
                vec![block(&lines)]
            }
            CborShape::Float { bits: 32 } => {
                vec![checked(&format!(
                    "sce_forge_cbor_read_float32({c}, &{place})"
                ))]
            }
            CborShape::Float { .. } => {
                vec![checked(&format!(
                    "sce_forge_cbor_read_float({c}, &{place})"
                ))]
            }
            CborShape::Bool => vec![checked(&format!("sce_forge_cbor_read_bool({c}, &{place})"))],
            CborShape::Text { max } => {
                let len = bound_name("text", depth);
                vec![block(&[
                    format!("size_t {len} = 0;"),
                    checked(&format!(
                        "sce_forge_cbor_read_text({c}, {max}U, {max}U, {place}.data, &{len})"
                    )),
                    refused_if(
                        &format!("sce_text_length({place}.data) != {len}"),
                        CodecFailure::CborOutOfRange,
                    ),
                ])]
            }
            CborShape::Bytes { max, .. } if held == Held::Field => vec![checked(&format!(
                "sce_forge_cbor_read_bytes({c}, {max}U, {max}U, {place}.data, &{place}.len)"
            ))],
            CborShape::Bytes { max, .. } => {
                let len = bound_name("size", depth);
                vec![block(&[
                    format!("size_t {len} = 0;"),
                    checked(&format!(
                        "sce_forge_cbor_read_bytes({c}, {max}U, {max}U, {place}.data, &{len})"
                    )),
                    format!("{place}.len = (uint32_t){len};"),
                ])]
            }
            CborShape::Enum(enumeration) => vec![enum_read(enumeration, c, place, &raw)],
            CborShape::Record(record) => {
                let [decode, _, _] = self.composite_fns("record", &record.name);
                vec![checked(&format!("{decode}({c}, &{place})"))]
            }
            CborShape::Union(union) => {
                let [decode, _, _] = self.composite_fns("union", &union.name);
                vec![checked(&format!("{decode}({c}, &{place})"))]
            }
            // A definite-length array, its count judged against the list's
            // bound and lower count before any element is read (docs/adr/0101,
            // section 3.3), each element read into its place of the array.
            CborShape::List { elem, max, min } => {
                let (len, n) = (bound_name("len", depth), bound_name("n", depth));
                let short = if *min > 0 {
                    format!(" || {len} < {min}U")
                } else {
                    String::new()
                };
                let element = self.read_stmts(
                    elem,
                    c,
                    &format!("{place}.items[{n}]"),
                    Held::Composed,
                    depth + 1,
                );
                vec![block(&[
                    format!("uint64_t {len} = 0;"),
                    checked(&format!("sce_forge_cbor_read_array_len({c}, &{len})")),
                    refused_if(
                        &format!("{len} > {max}U{short}"),
                        CodecFailure::CborOutOfRange,
                    ),
                    format!("{place}.len = (uint32_t){len};"),
                    format!(
                        "for (uint32_t {n} = 0; {n} < {place}.len; ++{n}) {{\n{}}}",
                        indent(&element, 4)
                    ),
                ])]
            }
            // `null` is an absent element; anything else is read as the
            // element, which refuses what is no value of it.
            CborShape::Nullable(elem) => {
                let null = bound_name("null", depth);
                let mut present = vec![format!("{place}.present = true;")];
                present.extend(self.read_stmts(
                    elem,
                    c,
                    &format!("{place}.value"),
                    Held::Composed,
                    depth + 1,
                ));
                vec![block(&[
                    format!("bool {null} = false;"),
                    checked(&format!("sce_forge_cbor_take_null({c}, &{null})")),
                    format!("if (!{null}) {{\n{}}}", indent(&present, 4)),
                ])]
            }
            CborShape::Decimal(decimal) => cbor_codec::decimal_unprinted(decimal),
            CborShape::Unresolved { what } => unresolved(what),
        }
    }

    /// The statements that write the value of `shape` that the expression
    /// `value` names, in its one form (docs/adr/0101, section 2.1), into the
    /// writer `w`. They refuse nothing but the writer's own failure: what a
    /// value can break is checked before ([`Printer::check_stmts`]). Every name
    /// they bind is suffixed by `depth`.
    fn write_stmts(&self, shape: &CborShape, value: &str, depth: usize) -> Vec<String> {
        let call = match shape {
            CborShape::Int { signed: false, .. } => {
                format!("sce_forge_cbor_write_uint(w, (uint64_t){value})")
            }
            CborShape::Int { signed: true, .. } => {
                format!("sce_forge_cbor_write_int(w, (int64_t){value})")
            }
            CborShape::Float { .. } => format!("sce_forge_cbor_write_float(w, (double){value})"),
            CborShape::Bool => format!("sce_forge_cbor_write_bool(w, {value})"),
            CborShape::Text { .. } => {
                format!("sce_forge_cbor_write_text(w, {value}.data, sce_text_length({value}.data))")
            }
            CborShape::Bytes { .. } => {
                format!("sce_forge_cbor_write_bytes(w, {value}.data, {value}.len)")
            }
            CborShape::Enum(enumeration) => {
                let to = format!(
                    "{}_to_underlying({value})",
                    crate::forge::enum_naming::c11_function_prefix(&enumeration.name)
                );
                if enumeration.carrier.is_signed() {
                    format!("sce_forge_cbor_write_int(w, (int64_t){to})")
                } else {
                    format!("sce_forge_cbor_write_uint(w, (uint64_t){to})")
                }
            }
            CborShape::Record(record) => {
                let [_, encode, _] = self.composite_fns("record", &record.name);
                format!("{encode}(&{value}, w)")
            }
            CborShape::Union(union) => {
                let [_, encode, _] = self.composite_fns("union", &union.name);
                format!("{encode}(&{value}, w)")
            }
            // A definite-length array of the elements in their order.
            CborShape::List { elem, .. } => {
                let n = bound_name("n", depth);
                let element = self.write_stmts(elem, &format!("{value}.items[{n}]"), depth + 1);
                return vec![
                    checked(&format!(
                        "sce_forge_cbor_write_array_head(w, (uint64_t){value}.len)"
                    )),
                    format!(
                        "for (uint32_t {n} = 0; {n} < {value}.len; ++{n}) {{\n{}}}",
                        indent(&element, 4)
                    ),
                ];
            }
            // An absent element is `null`, the one item no other form takes.
            CborShape::Nullable(elem) => {
                let element = self.write_stmts(elem, &format!("{value}.value"), depth + 1);
                return vec![format!(
                    "if (!{value}.present) {{\n{}}} else {{\n{}}}",
                    indent(&[checked("sce_forge_cbor_write_null(w)")], 4),
                    indent(&element, 4)
                )];
            }
            CborShape::Decimal(decimal) => cbor_codec::decimal_unprinted(decimal),
            CborShape::Unresolved { what } => unresolved(what),
        };
        vec![checked(&call)]
    }

    /// The statements that refuse, with `CBOR_OUT_OF_RANGE`, a value of
    /// `shape` named by `value` that has no encoding ([`can_refuse`]); empty
    /// for one that cannot. A record's and a union's own check answers its
    /// refusal, which is returned as it is.
    fn check_stmts(&self, shape: &CborShape, value: &str, depth: usize) -> Vec<String> {
        if !can_refuse(shape) {
            return Vec::new();
        }
        let out_of_range = |test: String| refused_if(&test, CodecFailure::CborOutOfRange);
        match shape {
            // A text ends inside its buffer, which is one byte past its bound.
            CborShape::Text { max } => vec![out_of_range(format!("{value}.data[{max}] != '\\0'"))],
            CborShape::Bytes { max, .. } => vec![out_of_range(format!("{value}.len > {max}U"))],
            // The count first, so no element past the array is read.
            CborShape::List { elem, max, min } => {
                let short = if *min > 0 {
                    format!(" || {value}.len < {min}U")
                } else {
                    String::new()
                };
                let mut lines = vec![out_of_range(format!("{value}.len > {max}U{short}"))];
                if can_refuse(elem) {
                    let n = bound_name("n", depth);
                    let element = self.check_stmts(elem, &format!("{value}.items[{n}]"), depth + 1);
                    lines.push(format!(
                        "for (uint32_t {n} = 0; {n} < {value}.len; ++{n}) {{\n{}}}",
                        indent(&element, 4)
                    ));
                }
                lines
            }
            CborShape::Nullable(elem) => {
                let element = self.check_stmts(elem, &format!("{value}.value"), depth + 1);
                vec![format!(
                    "if ({value}.present) {{\n{}}}",
                    indent(&element, 4)
                )]
            }
            CborShape::Record(record) => {
                let [_, _, check] = self.composite_fns("record", &record.name);
                vec![checked(&format!("{check}(&{value})"))]
            }
            CborShape::Union(union) => {
                let [_, _, check] = self.composite_fns("union", &union.name);
                vec![checked(&format!("{check}(&{value})"))]
            }
            CborShape::Int { .. }
            | CborShape::Float { .. }
            | CborShape::Bool
            | CborShape::Enum(_) => Vec::new(),
            CborShape::Decimal(decimal) => cbor_codec::decimal_unprinted(decimal),
            CborShape::Unresolved { what } => unresolved(what),
        }
    }

    /// The read of the field `field` of a record from the cursor `c` into
    /// `*out`: an optional one is present once its key is read.
    fn field_read(&self, field: &CborField, c: &str) -> Vec<String> {
        let place = format!("out->{}", member(field));
        if field.optional {
            let mut lines = vec![format!("{place}.present = true;")];
            lines.extend(self.read_stmts(
                &field.shape,
                c,
                &format!("{place}.value"),
                Held::Field,
                0,
            ));
            lines
        } else {
            self.read_stmts(&field.shape, c, &place, Held::Field, 0)
        }
    }

    /// The read, the write and the check of the record `record`.
    fn record_fns(&self, record: &CborRecord, functions: &mut Functions) {
        let [decode, encode, check] = self.composite_fns("record", &record.name);
        let payload = event_schema_payload_type(&record.name, Language::C11);
        let schema = &record.name;

        // The read: each field marked once its key is read, so a key given
        // twice and a field that is not optional missing are told apart from
        // the value.
        let mut lines = vec!["uint64_t count = 0;".to_string(), "uint64_t i;".to_string()];
        for field in &record.fields {
            lines.push(format!("bool seen_{} = false;", member(field)));
        }
        lines.push("sce_forge_codec_status_t s = sce_forge_cbor_read_map_len(c, &count);".into());
        lines.push("if (s != SCE_FORGE_CODEC_OK) {\n    return s;\n}".into());
        lines.push("memset(out, 0, sizeof *out);".into());
        let mut arms = String::new();
        for (index, field) in record.fields.iter().enumerate() {
            let m = member(field);
            let mut body = vec![
                "/* A key given twice is not one map entry. */".to_string(),
                refused_if(&format!("seen_{m}"), CodecFailure::CborDuplicateKey),
                format!("seen_{m} = true;"),
            ];
            body.extend(self.field_read(field, "c"));
            arms.push_str(&format!(
                "{open}if (key_len == {len}U && memcmp(key, {key}, {len}U) == 0) {{\n{}",
                indent(&body, 4),
                open = if index == 0 { "" } else { "} else " },
                len = field.id.len(),
                key = literal(&field.id),
            ));
        }
        arms.push_str(&format!(
            "}} else {{\n{}}}",
            indent(&[checked("sce_forge_cbor_skip(c)")], 4)
        ));
        lines.push(format!(
            "for (i = 0; i < count; ++i) {{\n{}}}",
            indent(
                &[
                    "const char *key = NULL;".to_string(),
                    "size_t key_len = 0;".to_string(),
                    checked("sce_forge_cbor_read_text_in_place(c, &key, &key_len)"),
                    arms,
                ],
                4
            )
        ));
        for field in record.fields.iter().filter(|f| !f.optional) {
            let m = member(field);
            match &field.default {
                // A field a later revision of the schema added: a map a writer
                // of an earlier revision wrote lacks its key, and it reads the
                // value the plan holds for it, by the reader of the field's own
                // value.
                Some(bytes) => {
                    let each: Vec<String> = bytes.iter().map(u8::to_string).collect();
                    let mut lacked = vec![
                        "/* A map of a revision before the field was added lacks its key, and\n \
                         * reads its default (docs/adr/0044). */"
                            .to_string(),
                        format!("static const uint8_t lacked_bytes[] = {{{}}};", each.join(", ")),
                        "sce_forge_cursor_t lacked = sce_forge_cursor_init(lacked_bytes, sizeof lacked_bytes);"
                            .to_string(),
                    ];
                    lacked.extend(self.read_stmts(
                        &field.shape,
                        "&lacked",
                        &format!("out->{m}"),
                        Held::Field,
                        0,
                    ));
                    lines.push(format!("if (!seen_{m}) {{\n{}}}", indent(&lacked, 4)));
                }
                None => lines.push(refused_if(
                    &format!("!seen_{m}"),
                    CodecFailure::CborRequiredKeyMissing,
                )),
            }
        }
        lines.push("return SCE_FORGE_CODEC_OK;".into());
        let lacked = if record.fields.iter().any(|f| f.default.is_some()) {
            " A field a later revision of\n * the schema added, missing, reads its default."
        } else {
            ""
        };
        functions.define(
            &format!(
                "/* Read one record of the event schema `{schema}` from `c` into `*out`, the\n \
                 * payload type the schema's own unit declares: one CBOR map of its present\n \
                 * fields, each under its id as text (docs/adr/0101, section 2.1). Its keys in\n \
                 * any order, a key the schema does not declare skipped whole, a key given\n \
                 * twice and a field that is not optional missing refused, and a value of no\n \
                 * field's type refused.{lacked} */\n"
            ),
            format!("{decode}(sce_forge_cursor_t *c, {payload} *out)"),
            &lines,
        );

        // The write: the map head counts the fields present, then each follows
        // in the order of its key's encoding, which the plan decided.
        let required = record.fields.iter().filter(|f| !f.optional).count();
        let optional: Vec<&CborField> = record.fields.iter().filter(|f| f.optional).collect();
        let mut lines = Vec::new();
        if optional.is_empty() {
            lines.push("sce_forge_codec_status_t s;".to_string());
            lines.push(checked(&format!(
                "sce_forge_cbor_write_map_head(w, {required}U)"
            )));
        } else {
            lines.push(format!("uint64_t count = {required}U;"));
            lines.push("sce_forge_codec_status_t s;".to_string());
            for field in &optional {
                lines.push(format!(
                    "if (record->{}.present) {{\n    count++;\n}}",
                    member(field)
                ));
            }
            lines.push(checked("sce_forge_cbor_write_map_head(w, count)"));
        }
        for field in record.fields_by_key() {
            let m = member(field);
            let key = checked(&format!(
                "sce_forge_cbor_write_text(w, {}, {}U)",
                literal(&field.id),
                field.id.len()
            ));
            if field.optional {
                let mut inner = vec![key];
                inner.extend(self.write_stmts(&field.shape, &format!("record->{m}.value"), 0));
                lines.push(format!(
                    "if (record->{m}.present) {{\n{}}}",
                    indent(&inner, 4)
                ));
            } else {
                lines.push(key);
                lines.extend(self.write_stmts(&field.shape, &format!("record->{m}"), 0));
            }
        }
        lines.push("return SCE_FORGE_CODEC_OK;".into());
        functions.define(
            &format!(
                "/* Write one record of `{schema}` as one map of its present fields, the keys in\n \
                 * the order RFC 8949 §4.2.1 sorts their encodings: a shorter key first. */\n"
            ),
            format!("{encode}(const {payload} *record, sce_forge_writer_t *w)"),
            &lines,
        );

        // The check: what the record's struct holds and its encoding cannot
        // carry.
        if record_can_refuse(record) {
            let mut lines = vec![
                "sce_forge_codec_status_t s = SCE_FORGE_CODEC_OK;".to_string(),
                "(void)s;".to_string(),
            ];
            for field in record.fields.iter().filter(|f| can_refuse(&f.shape)) {
                let m = member(field);
                if field.optional {
                    let inner = self.check_stmts(&field.shape, &format!("record->{m}.value"), 0);
                    lines.push(format!(
                        "if (record->{m}.present) {{\n{}}}",
                        indent(&inner, 4)
                    ));
                } else {
                    lines.extend(self.check_stmts(&field.shape, &format!("record->{m}"), 0));
                }
            }
            lines.push("return SCE_FORGE_CODEC_OK;".into());
            functions.define(
                &format!(
                    "/* Refuse a record of `{schema}` that its struct holds and no encoding\n \
                     * carries: a list past its bound or below its lower count, a byte string\n \
                     * past its bound, a text whose buffer holds no terminator at its bound, a\n \
                     * union whose tag names no case. */\n"
                ),
                format!("{check}(const {payload} *record)"),
                &lines,
            );
        }
    }

    /// The read, the write and the check of the union `union`: a map of one
    /// entry keyed by its case's variant name, whose value is the case's record
    /// or the empty map (docs/adr/0101, section 2.1). A case is told by the
    /// tag of the union's struct, the constant of its variant
    /// (docs/adr/0092, section 7, the C11 row).
    fn union_fns(&self, union: &CborUnion, functions: &mut Functions) {
        let [decode, encode, check] = self.composite_fns("union", &union.name);
        let ty = union_unit_type(&union.name, Language::C11);
        let stem = ty.trim_end_matches("_t");
        let name = &union.name;
        let kind = |variant: &str| {
            crate::forge::enum_naming::variant_ident(Language::C11, &union.tag_enum, variant)
        };
        let names: Vec<String> = union.cases.iter().map(|c| literal(&c.variant)).collect();

        let mut arms = Vec::new();
        for (at, case) in union.cases.iter().enumerate() {
            let ident = c11_case_ident(&case.variant);
            let read = match &case.record {
                Some(record) => {
                    let [decode_record, _, _] = self.composite_fns("record", &record.name);
                    format!("return {decode_record}(c, &out->{C11_UNION_CASES}.{ident});")
                }
                None => "return sce_forge_cbor_read_empty_case(c);".to_string(),
            };
            arms.push(format!(
                "case {at}U:\n    {stem}_case_{ident}(out);\n    {read}"
            ));
        }
        arms.push(format!(
            "default:\n    \
             /* `sce_forge_cbor_read_variant` answers the place of a case it names, so no\n     \
             * other number reaches here; a decode refuses rather than stops all the same. */\n    \
             {}",
            refuse(CodecFailure::CborUnknownVariant)
        ));
        functions.define(
            &format!(
                "/* Read one value of the union `{name}` from `c` into `*out`: a map of exactly\n \
                 * one entry, judged for its count before its key is read, keyed by a case's\n \
                 * variant name, whose value is the case's record or a map of no field it\n \
                 * declares. */\n"
            ),
            format!("{decode}(sce_forge_cursor_t *c, {ty} *out)"),
            &[
                format!(
                    "static const char *const cases[] = {{{}}};",
                    names.join(", ")
                ),
                "size_t at = 0;".to_string(),
                format!(
                    "sce_forge_codec_status_t s = sce_forge_cbor_read_variant(c, cases, {}U, &at);",
                    union.cases.len()
                ),
                "if (s != SCE_FORGE_CODEC_OK) {\n    return s;\n}".to_string(),
                format!("switch (at) {{\n{}\n}}", arms.join("\n")),
            ],
        );

        let mut lines = vec!["sce_forge_codec_status_t s;".to_string()];
        for case in &union.cases {
            let head = checked(&format!(
                "sce_forge_cbor_write_variant(w, {}, {}U)",
                literal(&case.variant),
                case.variant.len()
            ));
            let body = match &case.record {
                Some(record) => {
                    let [_, encode_record, _] = self.composite_fns("record", &record.name);
                    format!(
                        "return {encode_record}(&value->{C11_UNION_CASES}.{}, w);",
                        c11_case_ident(&case.variant)
                    )
                }
                None => "return sce_forge_cbor_write_map_head(w, 0);".to_string(),
            };
            lines.push(format!(
                "if (value->{C11_UNION_TAG} == {}) {{\n{}}}",
                kind(&case.variant),
                indent(&[head, body], 4)
            ));
        }
        lines.push(format!(
            "/* A tag that names no case, which the check refuses before any byte. */\n{}",
            refuse(CodecFailure::CborOutOfRange)
        ));
        functions.define(
            &format!(
                "/* Write one value of the union `{name}`: the map of one entry its case's\n \
                 * variant name keys, then the case's record or the empty map. */\n"
            ),
            format!("{encode}(const {ty} *value, sce_forge_writer_t *w)"),
            &lines,
        );

        let mut lines = Vec::new();
        for case in &union.cases {
            let answer = match case.record.as_ref().filter(|r| record_can_refuse(r)) {
                Some(record) => {
                    let [_, _, check_record] = self.composite_fns("record", &record.name);
                    format!(
                        "return {check_record}(&value->{C11_UNION_CASES}.{});",
                        c11_case_ident(&case.variant)
                    )
                }
                None => "return SCE_FORGE_CODEC_OK;".to_string(),
            };
            lines.push(format!(
                "if (value->{C11_UNION_TAG} == {}) {{\n    {answer}\n}}",
                kind(&case.variant)
            ));
        }
        lines.push(refuse(CodecFailure::CborOutOfRange));
        functions.define(
            &format!(
                "/* Refuse a value of `{name}` whose tag names no case, or whose case's record\n \
                 * has no encoding. */\n"
            ),
            format!("{check}(const {ty} *value)"),
            &lines,
        );
    }

    /// The functions of each record and union document the entries of `plan`
    /// reach (docs/adr/0101, section 5.1): their prototypes, then their
    /// definitions.
    fn composites(&self, plan: &CborPlan<'_>) -> String {
        let reached = cbor_codec::reached_composites(plan);
        if reached.is_empty() {
            return String::new();
        }
        let mut functions = Functions::default();
        for composite in &reached {
            match composite {
                CborComposite::Record(record) => self.record_fns(record, &mut functions),
                CborComposite::Union(union) => self.union_fns(union, &mut functions),
            }
        }
        format!(
            "/* The records and unions the entries of this map reach, at any depth: each read,\n \
             * written and, where a value of it can be refused, checked by one function named\n \
             * for its document and shared wherever it is met (docs/adr/0101, section 5.1). */\n\
             {}\n\n{}",
            functions.prototypes.join("\n"),
            functions.definitions.join("\n")
        )
    }

    /// The entry `item` as the printer prints it, or `None` for one the
    /// template prints: a number of either sign within its type, a float, a list,
    /// a record and a union are the printer's, read in place into the codec's
    /// struct, `*v` on decode and `*self` on encode.
    fn entry(
        &self,
        item: &CborItem<'_>,
        l: &LangCtx,
        names: &SchemaUnitNames<'_>,
        declarations: &mut C11Declarations,
    ) -> Option<C11CborEntry> {
        let e = item.entry;
        let field_type = match cbor_codec::kind(e) {
            "int" | "float" => None,
            "composed" | "record_list" => Some(
                unit_type(Language::C11, &e.sce_type, names, declarations).unwrap_or_else(|why| {
                    unreachable!(
                        "CBOR entry '{}': {why}, which the compile refuses before any printer \
                         reads the plan (`cbor_codec::unheld_value`)",
                        e.id
                    )
                }),
            ),
            _ => return None,
        };
        let name = l.codec_field_id(&e.id);
        let (value, present) = if item.required {
            (name, None)
        } else {
            (format!("{name}.value"), Some(format!("{name}.present")))
        };
        let shape = &item.value;
        let decode = indent(
            &self.read_stmts(shape, "&c", &format!("v->{value}"), Held::Composed, 0),
            12,
        );
        let written = self.write_stmts(shape, &format!("self->{value}"), 0);
        let checks = self.check_stmts(shape, &format!("self->{value}"), 0);
        let (encode, check) = match &present {
            None => (indent(&written, 4), indent(&checks, 4)),
            Some(_) if checks.is_empty() => (indent(&written, 8), String::new()),
            Some(present) => (
                indent(&written, 8),
                indent(
                    &[format!("if (self->{present}) {{\n{}}}", indent(&checks, 4))],
                    4,
                ),
            ),
        };
        Some(C11CborEntry {
            field_type,
            decode,
            encode,
            check,
        })
    }
}

/// The read of a value of `enumeration` from the cursor `c` into `place`: the
/// integer of its carrier within the carrier's range, major type 1 below zero
/// for a signed one (docs/adr/0101, section 2.1), and the variant it declares,
/// a number a closed enum does not declare refused. `raw` is the name the
/// integer is bound to.
fn enum_read(enumeration: &CborEnum, c: &str, place: &str, raw: &str) -> String {
    let carrier = c_type(&enumeration.carrier);
    let from = format!(
        "{}_from_underlying",
        crate::forge::enum_naming::c11_function_prefix(&enumeration.name)
    );
    let mut lines = int_read(c, carrier, enumeration.carrier.is_signed(), raw);
    if enumeration.closed {
        lines.push(refused_if(
            &format!("!{from}(({carrier}){raw}, &{place})"),
            CodecFailure::UndeclaredEnumValue,
        ));
    } else {
        lines.push(format!("{place} = {from}(({carrier}){raw});"));
    }
    block(&lines)
}

/// What the C11 template of the CBOR codec `plan` reads of the printer: the
/// declarations of the compositions its entries hold, the functions of the
/// records and unions they reach, and the statements of each entry the
/// template does not print.
pub(in super::super) fn render(
    plan: &CborPlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
) -> C11CborPrinted {
    let printer = Printer {
        codec: c11_codec_prefix(&plan.model.name),
    };
    let names = SchemaUnitNames::of_unit(l, imports);
    let mut compositions = C11Declarations::default();
    let entries = plan
        .entries
        .iter()
        .map(|item| printer.entry(item, l, &names, &mut compositions))
        .collect();
    let mut declarations: Vec<String> = compositions
        .texts
        .iter()
        .map(|&bound| crate::forge::static_lowering::c_string_storage_def(bound))
        .collect();
    declarations.extend(compositions.defs);
    C11CborPrinted {
        declarations,
        composites: printer.composites(plan),
        entries,
    }
}
