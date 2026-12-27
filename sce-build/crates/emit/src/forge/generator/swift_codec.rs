// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Swift codec, in part: a positional codec whose fields are native-width integers laid at
//! byte offsets, written as a struct with the `decode` and `encode` the runtime's cursor and sink
//! (`backends/swift/forge-runtime/Sources/SceForgeRuntime/Codec.swift`) carry out.
//!
//! It is written beside the shared `render_codec` and not through it. That function is the codec
//! of every other backend and carries a branch for each of the shapes a codec can hold in each
//! language, and a backend that lowers one shape in part does not need the rest of them threaded
//! through a function that is not its own: what the Swift codec does not write is refused by name,
//! before a field is spelled ([`unlowered`]), which is what
//! [`crate::forge::codegen_matrix::ships_in_part`] promises of an in-part backend. The refusal
//! shrinks as the shapes land, and the codec moves to the shared renderer when nothing is left.

use super::*;
use crate::forge::codec_constraints::flag_bits;
use crate::forge::swift_codec_unlowered::{
    content_line_unlowered, integer, is_sequential, is_variable, unlowered, GRAMMAR_CODEC,
    VARIANT_FIELD,
};
pub(crate) use crate::forge::swift_codec_unlowered::{dispatch_outside_an_embed, flag_property};

use crate::generator::Language;

// The Swift printer of a codec's encode plan (docs/adr/0081 step 5).
pub(super) mod source;
// A byte case of the Swift conformance harness, its value a printed codec's (docs/adr/0081 §5).
pub(super) mod source_case;

/// How a field that holds a number is carried on the wire: the integer its bytes are read and
/// written as, and, for a field typed by an imported enum, the enum that number is converted to and
/// from (`sce:underlying-type` is the carrier the enum's document declares).
struct Carrier {
    /// The Swift integer type of the bytes.
    integer: &'static str,
    /// Its width in bits.
    width: u32,
    /// The enum the field holds; `None` for a field of an integer type.
    enumeration: Option<EnumCarried>,
}

/// The imported enum a field holds, as the field converts its value: the conversion to the carrier,
/// spelled by the shared context ([`crate::forge::lang_ctx::LangCtx::codec_carrier_expr`]), the one from it
/// ([`crate::forge::lang_ctx::LangCtx::enum_from_underlying`]), and whether the set is open, whose conversion from the
/// carrier is total.
struct EnumCarried {
    /// The field's type, an `enum:<alias>`.
    sce_type: SceType,
    /// The name of the enum's conversion from its carrier, written before an argument list.
    from_underlying: String,
    /// Whether the enum is open (`sce:strict-variants="false"`).
    open: bool,
}

impl Carrier {
    /// The integer the value `value` of the field is written as.
    fn to_wire(&self, l: &LangCtx, value: &str) -> String {
        match &self.enumeration {
            Some(e) => l.codec_carrier_expr(&e.sce_type, value),
            None => value.to_string(),
        }
    }

    /// `word`, the unsigned number of the `bits` bits a field holds in this carrier, as the
    /// field's number: itself where the carrier is unsigned or has no more bits than the field,
    /// and where a signed carrier is wider, the two's complement of the bits, sign-extended from
    /// the top one (SCE_FORGE.md, "Where a fixed field's bits lie"). No operation of it
    /// overflows: the word lies below the top bit of the carrier.
    fn extended(&self, word: &str, bits: u32) -> String {
        if !self.integer.starts_with("Int") || bits >= self.width {
            return word.to_string();
        }
        let top = 1u64 << (bits - 1);
        format!("({word} ^ 0x{top:X}) - 0x{top:X}")
    }

    /// The value of the field that the integer `wire` stands for, as a decode reads it, with the
    /// one `try` that covers every call in it: the integer itself, or the enum's value of it, which
    /// a closed enum refuses with `undeclaredEnumValue` for a number none of its variants declares
    /// (the runtime's `declaredEnumValue`), as the other backends refuse it.
    fn read_wire(&self, wire: &str) -> String {
        match &self.enumeration {
            None => format!("try {wire}"),
            Some(e) if e.open => format!("try {}({wire})", e.from_underlying),
            Some(e) => format!("try declaredEnumValue({}({wire}))", e.from_underlying),
        }
    }
}

/// The carrier of each field of `m` that holds a number, by the field's id: an integer field's own
/// type, and an enum field's carrier as its import resolved it. An enum whose import resolved no
/// integer carrier is refused by name, as it is on every backend. A field of an enum the document
/// fixes (docs/adr/0100 §3) is read and written as that carrier and converted to no value of the
/// enum ([`fixed_field_as_read`]): a number no variant declares is `fixedValueMismatch`, as any
/// other number but the fixed one is.
fn carriers(
    l: &LangCtx,
    m: &CodecModel,
    imports: &[ImportContext],
) -> Result<std::collections::HashMap<String, Carrier>, ForgeError> {
    let mut out = std::collections::HashMap::new();
    for f in m.fields.iter().filter(|f| {
        matches!(
            f.bit_size,
            BitSize::Fixed { .. } | BitSize::Vle { .. } | BitSize::QuicVarint { .. }
        )
    }) {
        let read_as = fixed_field_as_read(l, f);
        let carrier = match &read_as.sce_type {
            SceType::Enum(r) => {
                let resolved = crate::forge::cbor_unit::enum_carrier(imports, &r.alias)
                    .as_ref()
                    .and_then(integer);
                let Some((integer, width)) = resolved else {
                    return Err(ForgeError::from(GenerateError::unsupported(refusal(
                        m,
                        &format!(
                            "field '{}': an enum '{}' whose import resolves no integer carrier",
                            f.id, r.alias
                        ),
                    ))));
                };
                Carrier {
                    integer,
                    width,
                    enumeration: Some(EnumCarried {
                        sce_type: f.sce_type.clone(),
                        from_underlying: l.enum_from_underlying(&r.alias),
                        open: l.enum_is_open(&r.alias),
                    }),
                }
            }
            other => {
                let Some((integer, width)) = integer(other) else {
                    continue;
                };
                Carrier {
                    integer,
                    width,
                    enumeration: None,
                }
            }
        };
        out.insert(f.id.clone(), carrier);
    }
    Ok(out)
}

/// The sentence `generate` refuses the codec `m` with on Swift, or `None` for a codec it writes.
///
/// A CBOR map's is the one sentence `cbor_codec::refusal` gives, which the conformance schedule
/// reads too and which asks what is Swift's own last (`swift_unlowered::cbor_unlowered`); a content-line
/// component's is `content_line_codec::refusal`'s, or the construct of its own Swift refuses; a
/// positional codec's names the construct [`unlowered`] finds. Each is the whole sentence, never
/// wrapped a second time.
pub(super) fn document_refusal(
    m: &CodecModel,
    element: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    match m.encoding {
        CodecEncoding::Cbor => crate::forge::cbor_codec::refusal(Language::Swift, m),
        CodecEncoding::ContentLine => crate::forge::content_line_codec::refusal(Language::Swift, m)
            .or_else(|| content_line_unlowered(m).map(|construct| refusal(m, &construct))),
        CodecEncoding::Positional => unlowered(m, element).map(|construct| refusal(m, &construct)),
        CodecEncoding::Grammar => Some(refusal(m, GRAMMAR_CODEC)),
    }
}

/// The Swift compilation condition that leaves out an arm compiled under the build feature
/// `feature` (docs/adr/0072): the C and C++ macro's name ([`c_feature_macro`]) followed by `_OFF`.
/// A Swift condition is set or not and holds no value, so the arm is built unless the build sets
/// the condition (`-D SCE_FEATURE_<NAME>_OFF`, or `.define` in a package's `swiftSettings`), as a
/// feature that is on by default is. In a build that sets it the arm's case is not declared, and a
/// decode refuses the arm's tag with `variantArmNotBuilt` and does not read the frame as another arm.
pub(super) fn feature_off_condition(feature: &str) -> String {
    format!("{}_OFF", c_feature_macro(feature))
}

/// The Swift condition under which a field gated by `predicate` is on the wire: the bit a flag of
/// an earlier carrier names is set, or the flag input the codec is given (or clear, for a negated
/// clause), or an entry of a chain the codec holds has a given identifier (or none does, for a
/// negated clause), and any clause of a disjunction holds. `holder` names the value whose carriers
/// are read, `self` when it is encoded; `None` reads the local a decode has read each carrier into
/// ([`decoded`]). An input is a parameter of both, and a chain's answer is the boolean the codec
/// binds beside the chain ([`chain_has_decl_lines`]). The mask is the one every backend tests,
/// from the shared resolution of the predicate. The carrier a local clause names, and its flag,
/// exist and are unsigned integers, and an input a clause names is one the codec declares:
/// validation has refused a codec where they do not.
fn present_if_condition(
    m: &CodecModel,
    predicate: &PresentIfPredicate,
    holder: Option<&str>,
) -> String {
    predicate
        .clauses()
        .expect(GATE_FORMULA_IS_REFUSED)
        .into_iter()
        .map(|clause| present_if_clause_condition(m, clause, holder))
        .collect::<Vec<_>>()
        .join(" || ")
}

/// One clause of [`present_if_condition`].
fn present_if_clause_condition(
    m: &CodecModel,
    predicate: PresentIfLiteral<'_>,
    holder: Option<&str>,
) -> String {
    if predicate.scope == PresentIfScope::Chain {
        return present_if_chain_clause(predicate, Language::Swift);
    }
    let (mask, _, carrier) = present_if_carrier_info(&m.fields, predicate.atom);
    let operand = match (carrier, holder) {
        (PresentIfCarrier::Local(carrier), Some(holder)) => format!("{holder}.{}", carrier.id),
        (PresentIfCarrier::Local(carrier), None) => decoded(&carrier.id),
        (PresentIfCarrier::Input, _) => predicate.flag_name.clone(),
    };
    format!(
        "({operand} & 0x{mask:X}) {} 0",
        if predicate.negate { "==" } else { "!=" }
    )
}

/// The local a decode reads the field `id` into, which a later field's gate, length, count or tag
/// reads: the field's own name. The decode makes the value of these locals once the whole frame is
/// read, so an element the encode derives (docs/adr/0081 §3) is read and is no member of it.
pub(super) fn decoded(id: &str) -> String {
    id.to_string()
}

/// The length a variable-length field `f` reads from the field `name`, as Swift spells it while the
/// frame is decoded: the field, or, where it is on the wire only on the predicate `f` holds too, the
/// value it has where `f` is read, which the gate the two share proves to be present.
fn carried_length_expr(m: &CodecModel, name: &str) -> String {
    // The bits of a flag of a carrier the frame has read, shifted down and masked.
    if let Some((carrier, flag)) = dotted_length_field(name) {
        let (shift, mask, _) = dotted_length_resolve(carrier, flag, &m.fields);
        return format!("(({} >> {shift}) & 0x{mask:X})", decoded(carrier));
    }
    if m.fields
        .iter()
        .any(|g| g.id == name && g.present_if.is_some())
    {
        format!("({} ?? 0)", decoded(name))
    } else {
        decoded(name)
    }
}

/// Whether the field of `span`, whose integer type is `width` bits wide, is the whole of that
/// integer: whole bytes from bit 0, as many as the type has. Such a field is read and written as
/// its type by the runtime's cursor and sink; any other is bits of its word (docs/adr/0095 §1).
fn whole_of_its_type(span: &BitSpan, width: u32) -> bool {
    span.whole() && span.bits == width
}

/// The Swift spelling of a byte order: `native` is read as big, as every backend reads it.
fn order_of(endian: Endian) -> &'static str {
    match endian {
        Endian::Little => "little",
        Endian::Big | Endian::Native => "big",
    }
}

/// The value of a positional field of the Swift integer type `swift_type` that is bits of the
/// word `span` (docs/adr/0095 §1), as a decode reads it from the cursor: the word read in
/// its byte order as the narrowest unsigned integer that holds it, moved down by the field's bit
/// offset and masked to its bits, then converted to the field's type where that is another. A
/// word of a width no integer type has (three bytes, five, six, seven) is read by the count of
/// its bytes.
fn bits_of_word(span: &BitSpan, swift_type: &str) -> String {
    let word_type = smallest_unsigned(8 * span.bytes);
    let order = order_of(span.endian);
    let word = if matches!(span.bytes, 1 | 2 | 4 | 8) {
        format!(
            "cursor.peekInteger({word_type}.self, at: {}, .{order})",
            span.byte
        )
    } else {
        format!(
            "cursor.peekInteger({word_type}.self, bytes: {}, at: {}, .{order})",
            span.bytes, span.byte
        )
    };
    let bits = format!("({word} >> {}) & 0x{:X}", span.shift, span.mask());
    if word_type == swift_type {
        bits
    } else {
        format!("{swift_type}(truncatingIfNeeded: {bits})")
    }
}

/// The statement that ors the piece `piece` of a field into byte `at` of the frame
/// (docs/adr/0095 §2), `read` being the field's value as the encode reads it (`self.f`, the source
/// a printed encode is handed, or a carrier it has folded flags into): the value moved down to the
/// piece's first bit and masked, narrowed to a byte where the field is wider than one, and moved up
/// to where the piece lands in the byte.
fn piece_write(l: &LangCtx, carrier: &Carrier, read: &str, at: u32, piece: Piece) -> String {
    let value = carrier.to_wire(l, read);
    let down = if piece.from == 0 {
        value
    } else {
        format!("({value} >> {})", piece.from)
    };
    let masked = format!("{down} & 0x{:X}", piece.mask);
    let byte = if carrier.integer == "UInt8" {
        format!("({masked})")
    } else {
        format!("UInt8(truncatingIfNeeded: {masked})")
    };
    format!("frame[{at}] |= {byte} << {}", piece.to)
}

/// The statements a positional encode writes its fields with into a frame of zeros, one step of
/// the frame (`bit_layout::slots`) after another (docs/adr/0095 §2). A field that is the whole of
/// its integer is stored as its bytes in its byte order. Every other byte is the or of the piece
/// each field holds in it, written as one statement per piece; a byte no field holds stays zero.
/// A field whose bytes are whole but fewer than its type has is written by the piece it holds in
/// each of them.
///
/// A carrier an embedded variant fills (`parent_tag_derived`) is a field of a codec that embeds
/// another, which is read field by field and never written here.
fn fixed_writes(
    l: &LangCtx,
    m: &CodecModel,
    carriers: &std::collections::HashMap<String, Carrier>,
) -> Vec<String> {
    let carrier_of = |f: &CodecField| {
        carriers
            .get(&f.id)
            .expect("every field of a frame laid out by byte holds a number")
    };
    let mut lines = Vec::new();
    for slot in crate::forge::bit_layout::slots(&m.fields, m.default_endian) {
        match slot {
            Slot::Whole(f) => {
                lines.extend(whole_write(
                    l,
                    f,
                    carrier_of(f),
                    &format!("self.{}", f.id),
                    m.default_endian,
                ));
            }
            Slot::Byte { at, pieces } => {
                for (f, piece) in pieces {
                    lines.push(piece_write(
                        l,
                        carrier_of(f),
                        &format!("self.{}", f.id),
                        at,
                        piece,
                    ));
                }
            }
        }
    }
    lines
}

/// The statements that write the fixed field `f`, which shares none of its bytes, into a frame of
/// zeros (docs/adr/0095 §2), `read` being its value as the encode reads it: stored as its bytes in
/// its byte order where it is the whole of its carrier, and else by the piece it holds in each of
/// its bytes.
fn whole_write(
    l: &LangCtx,
    f: &CodecField,
    carrier: &Carrier,
    read: &str,
    default_endian: Endian,
) -> Vec<String> {
    let span = BitSpan::of(f, default_endian).expect("a fixed field");
    if whole_of_its_type(&span, carrier.width) {
        return vec![format!(
            "storeInteger({}, into: &frame, at: {}, .{})",
            carrier.to_wire(l, read),
            span.byte,
            order_of(span.endian)
        )];
    }
    (span.byte..span.end())
        .filter_map(|at| span.piece(at).map(|p| piece_write(l, carrier, read, at, p)))
        .collect()
}

/// The statement that appends `value`, the value of the number field `f` as the encode reads it, to
/// a frame written field by field: a variable-length integer as its chain, and a fixed field as the
/// bytes of its carrier in its byte order, as many as the field spans where they are fewer than its
/// carrier has. `filled` is where an embedded variant's arm fills flags of the carrier (ADR 0058):
/// the bits of the value it keeps and the locals that hold the arm's bits, or'ed in.
fn streamed_append(
    l: &LangCtx,
    f: &CodecField,
    carrier: &Carrier,
    value: &str,
    default_endian: Endian,
    filled: Option<(&str, &str)>,
) -> String {
    let held = carrier.to_wire(l, value);
    if f.is_vle() {
        return format!("appendVle({held}, to: &frame)");
    }
    // A 64-bit one past the bits the encoding carries is refused by the append
    // (docs/adr/0198 D7), which every width throws as one.
    if f.is_quic_varint() {
        return format!("try appendQuicVarint({held}, to: &frame)");
    }
    let order = order_of(f.effective_endian(default_endian));
    let wire = match filled {
        Some((keep, terms)) => format!("({held} & {keep}) | {terms}"),
        None => held,
    };
    match BitSpan::of(f, default_endian).filter(|s| 8 * s.bytes != carrier.width) {
        Some(span) => format!(
            "appendInteger({wire}, bytes: {}, to: &frame, .{order})",
            span.bytes
        ),
        None => format!("appendInteger({wire}, to: &frame, .{order})"),
    }
}

/// The refusals, at the top of an encode, of a value whose gated field and whose gate contradict each
/// other: the field is held by the value when the gate is clear, or is not when it is set. They are
/// made for the fields `checks` names, which are the ones whose gate the value does not carry (a flag
/// input the caller hands in), and before the first byte is written, as the other backends make them.
fn presence_mismatch_checks(
    m: &CodecModel,
    checks: &[crate::forge::codec_roles::Check],
) -> Vec<String> {
    let mut lines = Vec::new();
    for field in &m.fields {
        let Some(predicate) = &field.present_if else {
            continue;
        };
        if !checks.iter().any(|check| check.field == field.id) {
            continue;
        }
        let test = present_if_condition(m, predicate, Some("self"));
        let refuse = "throw CodecError.presentIfMismatch";
        lines.push(format!("if {test} {{"));
        lines.push(format!("    if self.{} == nil {{", field.id));
        lines.push(format!("        {refuse}"));
        lines.push("    }".to_string());
        lines.push(format!("}} else if self.{} != nil {{", field.id));
        lines.push(format!("    {refuse}"));
        lines.push("}".to_string());
    }
    lines
}

/// What the template needs to write a variant: the field that holds the arm, and the enum of arms
/// that field has the type of.
struct VariantParts {
    /// The `body` field, which the struct holds the active arm in.
    field: serde_json::Value,
    /// The enum of arms, declared before the struct.
    arms_enum: serde_json::Value,
    /// The fewest bytes of any arm: what the variant adds to the codec's own `frameLength`.
    fewest_bytes: String,
    /// The visitor a frame is read into by its arm (docs/adr/0202), for a codec whose frame is the
    /// body of one arm and nothing else; `None` for any other.
    dispatch: Option<serde_json::Value>,
}

/// The type the catch-all arm of the codec `codec`'s variant holds its tag in (docs/adr/0065 §6
/// R3): a tag no arm names, within the bits the tag is read from.
pub(super) fn unknown_tag_type(codec: &str) -> String {
    format!("{}UnknownTag", filters::to_pascal_case(codec.to_string()))
}

/// The smallest unsigned Swift integer type that holds `width` bits.
fn smallest_unsigned(width: u32) -> &'static str {
    match width {
        0..=8 => "UInt8",
        9..=16 => "UInt16",
        17..=32 => "UInt32",
        _ => "UInt64",
    }
}

/// The variant `v` of `m`, `forge::swift_codec_unlowered::variant_unlowered` having found nothing to refuse in it.
///
/// The tag is read from the fields before the arm, as they have been read into `frame`: the whole of
/// a field, or the bits of a flag in a carrier, shifted down and masked. Each arm of the enum holds the
/// struct of its entry codec; the catch-all holds the tag the frame said besides, so that a value
/// that names no arm is not lost. Where there is no catch-all the tag domain is covered by the arms
/// (validation has refused a codec where it is not), and the last arm stands for what is left, as
/// Swift requires every `switch` over an integer to end with one that matches the rest.
fn variant_context(
    m: &CodecModel,
    v: &CodecVariant,
    imports: &[ImportContext],
    thread: &dyn Fn(&str) -> (String, String),
) -> Result<VariantParts, ForgeError> {
    let enum_name = format!("{}Variant", filters::to_pascal_case(m.name.clone()));
    // The tag as the fields before the arm have left it, and the type a tag the arms do not name is
    // held in. A tag that is peeked is a range of bits of the next byte, which stays where it is
    // for the arm to read as its own header; one the caller supplies is the `tag` the decode is
    // given, a byte; any other is a field of the codec.
    let (tag, tag_type) = if v.tag_field.is_none() {
        ("tag".to_string(), "UInt8")
    } else if let Some(peek) = &v.peek_byte {
        let name = v
            .tag_flag
            .as_ref()
            .expect("validation holds a peeked tag to a flag of the byte");
        let flag = peek
            .flags
            .iter()
            .find(|fl| &fl.name == name)
            .expect("validation holds a peeked tag to a flag of the byte");
        let width = flag.width.max(1);
        (
            format!(
                "try (reader.peekInteger(UInt8.self, at: 0, .big) >> {}) & 0x{:X}",
                flag.bit,
                flag_bits(0, width)
            ),
            smallest_unsigned(width),
        )
    } else {
        let tag_field = v
            .tag_field
            .as_deref()
            .expect("a variant that takes no tag of its caller has a tag field");
        let carrier = m
            .fields
            .iter()
            .find(|f| f.id == tag_field)
            .expect("validation holds the tag to a field of the codec");
        let (carrier_type, _) =
            integer(&carrier.sce_type).expect("validation holds the tag to an unsigned integer");
        match &v.tag_flag {
            Some(name) => {
                let flag = carrier
                    .flags
                    .iter()
                    .find(|fl| &fl.name == name)
                    .expect("validation holds the tag to a flag of its carrier");
                let width = flag.width.max(1);
                let mask = flag_bits(0, width);
                (
                    format!("({} >> {}) & 0x{mask:X}", decoded(tag_field), flag.bit),
                    smallest_unsigned(width),
                )
            }
            None => (decoded(tag_field), carrier_type),
        }
    };
    let local = format!("{VARIANT_FIELD}_tag");
    let narrowed = if v.tag_flag.is_some() {
        format!("{tag_type}(truncatingIfNeeded: {local})")
    } else {
        local.clone()
    };
    // The tag the catch-all holds is a type of its own (docs/adr/0065 §6 R3), which admits the tags
    // no arm names within the bits the tag is read from; the decode reaches the catch-all with no
    // other, so it makes the tag through the door that checks nothing.
    let unknown = crate::forge::codec_totality::unknown_tag(m);
    let unknown_name = unknown_tag_type(&m.name);
    let admitted = |tag: &str| format!("{unknown_name}(admitted: {tag})");
    let entry = |alias: &str| resolve_repeat_body_type(&m.name, alias, imports, Language::Swift);
    let mut arms = Vec::new();
    for arm in &v.arms {
        arms.push((
            arm,
            filters::to_camel_case(arm.body_alias.clone()),
            entry(&arm.body_alias)?,
        ));
    }
    let default = match &v.default_arm {
        Some(arm) => Some(entry(&arm.body_alias)?),
        None => None,
    };
    // Without a catch-all the last arm matches whatever the others do not.
    let last = arms.len().saturating_sub(1);
    let mut cases: Vec<serde_json::Value> = arms
        .iter()
        .enumerate()
        .map(|(index, (arm, case, ty))| {
            let label = if default.is_none() && index == last {
                "default:".to_string()
            } else {
                format!("case 0x{:X}:", arm.value)
            };
            let (decode_args, encode_args) = thread(&arm.body_alias);
            serde_json::json!({
                "label": label,
                "value": format!(".{case}(try {ty}.decode(&reader{decode_args}))"),
                "pattern": format!(".{case}(let arm)"),
                "encode_args": encode_args,
                // The condition a build leaves the arm out by, for an arm under a feature.
                "off": arm.feature.as_deref().map(feature_off_condition),
            })
        })
        .collect();
    if let (Some(ty), Some(arm)) = (&default, &v.default_arm) {
        let (decode_args, encode_args) = thread(&arm.body_alias);
        cases.push(serde_json::json!({
            "label": "default:",
            "value": format!(
                ".default(tag: {}, body: try {ty}.decode(&reader{decode_args}))",
                admitted(&narrowed)
            ),
            "pattern": ".default(_, let arm)",
            "encode_args": encode_args,
            // The catch-all is never under a feature: every build holds it.
            "off": serde_json::Value::Null,
        }));
    }
    // docs/adr/0202: a codec whose frame is the body of one arm and nothing else is read as its
    // dispatch as well: the arm the tag names is decoded and handed to the visitor's method of it,
    // under the labels the decode's cases have, and an arm a build leaves out hands the visitor the
    // frame's first byte instead (docs/adr/0072).
    let dispatch = super::arm_dispatch::reads_by_dispatch(m, imports).then(|| {
        serde_json::json!({
            "protocol": format!("{}Visitor", filters::to_pascal_case(m.name.clone())),
            "tag": tag,
            "local": local,
            "gated": arms.iter().any(|(arm, ..)| arm.feature.is_some()),
            "cases": arms
                .iter()
                .zip(&cases)
                .map(|((arm, case, ty), decoded)| serde_json::json!({
                    "label": decoded["label"],
                    "case": case,
                    "method": super::arm_dispatch::visit_method(&arm.body_alias, Language::Swift),
                    "type": ty,
                    "off": decoded["off"],
                }))
                .collect::<Vec<_>>(),
            "other": default.as_ref().map(|ty| serde_json::json!({
                "tag": admitted(&narrowed),
                "tag_type": unknown_name,
                "type": ty,
            })),
        })
    });
    // What a value that has read no frame yet holds: the arm the document marks as its default,
    // which is never under a feature, else the first arm every build holds, else the catch-all, which
    // every build holds too. A variant whose every arm is under a feature and that has no catch-all
    // starts at its first arm, which the build that has every feature holds.
    let held_by_every_build = arms
        .iter()
        .find(|(arm, ..)| arm.is_default)
        .or_else(|| arms.iter().find(|(arm, ..)| arm.feature.is_none()));
    // The catch-all starts at the least tag it admits; one that admits none holds no value, and the
    // value starts at its first arm.
    let least_unknown = unknown
        .as_ref()
        .and_then(|unknown| (0..=unknown.known.len() as u64).find(|tag| unknown.admits(*tag)));
    let initial = match (held_by_every_build, &default, least_unknown) {
        (Some((_, case, ty)), _, _) => format!(".{case}({ty}())"),
        (None, Some(ty), Some(tag)) => format!(
            ".default(tag: {}, body: {ty}())",
            admitted(&format!("0x{tag:X}"))
        ),
        (None, _, _) => {
            let (_, case, ty) = arms.first().expect("a variant holds an arm");
            format!(".{case}({ty}())")
        }
    };
    let mut bodies: Vec<String> = Vec::new();
    for ty in arms.iter().map(|(_, _, ty)| ty).chain(default.as_ref()) {
        if !bodies.contains(ty) {
            bodies.push(ty.clone());
        }
    }
    let fewest_bytes = match bodies.as_slice() {
        [only] => format!("{only}.frameLength"),
        many => format!(
            "Swift.min({})",
            many.iter()
                .map(|ty| format!("{ty}.frameLength"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    Ok(VariantParts {
        field: serde_json::json!({
            "id": VARIANT_FIELD,
            "swift_type": enum_name,
            "offset": 0,
            "default": initial,
            "flags": Vec::<serde_json::Value>::new(),
            "bits": serde_json::Value::Null,
            "present": serde_json::Value::Null,
            "variant": {
                "tag": tag,
                "local": local,
                "cases": cases,
            },
        }),
        arms_enum: serde_json::json!({
            "name": enum_name,
            "cases": arms
                .iter()
                .map(|(arm, case, ty)| serde_json::json!({
                    "case": case,
                    "type": ty,
                    "tag": format!("0x{:X}", arm.value),
                    "off": arm.feature.as_deref().map(feature_off_condition),
                }))
                .collect::<Vec<_>>(),
            "default": default.as_ref().map(|ty| serde_json::json!({
                "type": ty,
                "tag_type": unknown_name,
            })),
            "unknown_tag": unknown.as_ref().map(|unknown| serde_json::json!({
                "name": unknown_name,
                "type": tag_type,
                "known": unknown
                    .known_runs()
                    .iter()
                    .map(|&(first, last)| if first == last {
                        format!("0x{first:X}")
                    } else {
                        format!("0x{first:X}...0x{last:X}")
                    })
                    .collect::<Vec<_>>()
                    .join(", "),
                "max": unknown.max_below_type().map(|max| format!("0x{max:X}")),
            })),
        }),
        fewest_bytes,
        dispatch,
    })
}

/// What an encode writes into the carrier `carrier` besides its stored value, when the arm of an
/// embedded variant fills flags of it (ADR 0058): the bits of the stored value it keeps, every bit
/// outside those flags, and, per embedded variant, the tag of the arm it holds shifted into its
/// flag. Each embedded variant is read by the arm it holds, as every backend reads it, so a
/// variant that finds its own tag on the wire is driven as one whose caller hands it the tag, and
/// a body held by the catch-all presents the tag it was read for. The shifted tags are the locals
/// [`parent_tag_locals`] declares, which an embed that is absent leaves at zero, or at the bits
/// the stored carrier holds in the flag where no embed says it. `null` for a
/// carrier no embedded variant fills.
fn parent_tag_derived(derivations: &[ParentTagDerivation], carrier: &str) -> serde_json::Value {
    let mut keep: u64 = 0xFF;
    let mut terms = Vec::new();
    for (index, d) in derivations.iter().enumerate() {
        if d.carrier_field_id != carrier {
            continue;
        }
        let mask = flag_bits(0, d.width);
        keep &= !((mask << d.bit) & 0xFF);
        terms.push(parent_tag_local(index));
    }
    if terms.is_empty() {
        return serde_json::Value::Null;
    }
    serde_json::json!({
        "keep": format!("0x{keep:02X}"),
        "terms": terms.join(" | "),
    })
}

/// The local an encode keeps the bits the embedded variant of derivation `index` fills.
fn parent_tag_local(index: usize) -> String {
    format!("derived_tag_{index}")
}

/// The lines an encode opens with, one per derivation: the bits of the flag the arm that the
/// embedded variant holds names, in place in the carrier's byte, and zero for an embed a gate leaves
/// off the wire, or, where no embed that fills the flag is there, the bits the stored carrier holds
/// in it (`parent_tag_unsaid_with`), as a decode that read the frame left them. A switch over the
/// variant's arms declares the local without a value first, so the compiler holds every arm to give
/// it one.
fn parent_tag_locals(derivations: &[ParentTagDerivation]) -> Vec<String> {
    let mut lines = Vec::new();
    for (index, d) in derivations.iter().enumerate() {
        let carrier_items: Vec<&ParentTagDerivation> = derivations
            .iter()
            .filter(|o| o.carrier_field_id == d.carrier_field_id)
            .collect();
        let local = parent_tag_local(index);
        let mask = flag_bits(0, d.width);
        let embed = d.embed_field();
        lines.push(format!("        let {local}: UInt8"));
        let (held, pad) = if d.present_if.is_some() {
            lines.push(format!("        if let held = self.{embed} {{"));
            ("held".to_string(), "    ")
        } else {
            (format!("self.{embed}"), "")
        };
        lines.push(format!("{pad}        switch {held}.{VARIANT_FIELD} {{"));
        for arm in &d.arms {
            let shifted = ((arm.value & mask) << d.bit) & 0xFF;
            // An arm under a feature is a case of the build that has it (docs/adr/0072).
            let off = arm.feature.as_deref().map(feature_off_condition);
            if let Some(off) = &off {
                lines.push(format!("{pad}        #if !{off}"));
            }
            lines.push(format!(
                "{pad}        case .{}: {local} = 0x{shifted:02X}",
                filters::to_camel_case(arm.body_alias.clone())
            ));
            if off.is_some() {
                lines.push(format!("{pad}        #endif"));
            }
        }
        if d.catch_all {
            lines.push(format!(
                "{pad}        case .default(let tag, _): {local} = (UInt8(truncatingIfNeeded: tag.value) & 0x{mask:X}) << {}",
                d.bit
            ));
        }
        lines.push(format!("{pad}        }}"));
        if d.present_if.is_some() {
            let absent = match parent_tag_unsaid_with(d, &carrier_items) {
                None => "0".to_string(),
                Some(others) => {
                    let kept = format!("self.{} & 0x{:02X}", d.carrier_field_id, d.filled());
                    if others.is_empty() {
                        kept
                    } else {
                        let none = others
                            .iter()
                            .map(|o| format!("self.{} == nil", o.embed_field()))
                            .collect::<Vec<_>>()
                            .join(" && ");
                        format!("({none}) ? ({kept}) : 0")
                    }
                }
            };
            lines.push("        } else {".to_string());
            lines.push(format!("            {local} = {absent}"));
            lines.push("        }".to_string());
        }
    }
    lines
}

/// What the template needs to write the property of one flag: its name, where its bits lie in
/// the carrier (`mask` is the bits shifted into place, `value_mask` the same bits at zero), and,
/// for a flag of more than one bit, the unsigned integer type that reads and writes it (the
/// smallest that holds its width). A flag of one bit is a `Bool`.
fn flag_context(flag: &FlagDef) -> serde_json::Value {
    let width = flag.width.max(1);
    let value_mask = flag_bits(0, width);
    let result_type = match width {
        1 => "Bool",
        2..=8 => "UInt8",
        9..=16 => "UInt16",
        17..=32 => "UInt32",
        _ => "UInt64",
    };
    serde_json::json!({
        "property": flag_property(&flag.name),
        "name": flag.name,
        "bit": flag.bit,
        "width": width,
        "multi_bit": width > 1,
        "mask": format!("0x{:X}", value_mask << flag.bit),
        "value_mask": format!("0x{value_mask:X}"),
        "result_type": result_type,
    })
}

/// The refusal of the codec `m` for the Swift construct `construct` it holds ([`unlowered`]).
pub(super) fn refusal(m: &CodecModel, construct: &str) -> String {
    format!("codec '{}': {construct} has no Swift lowering yet", m.name)
}

/// The Swift unit of the codec `m`, which [`unlowered`] has found nothing to refuse in.
pub(super) fn render(
    env: &minijinja::Environment,
    m: &CodecModel,
    imports: &[ImportContext],
    options: &crate::ForgeCompileOptions,
) -> Result<String, ForgeError> {
    // A codec that writes one CBOR map has none of the positional codec's layout to render.
    if m.encoding == CodecEncoding::Cbor {
        return crate::forge::cbor_unit::render(env, m, imports, Language::Swift, options);
    }
    // So is a component of content lines (SCE_FORGE.md section 4.6.4), whose line grammar is the
    // runtime's.
    if m.encoding == CodecEncoding::ContentLine {
        return crate::forge::content_line_unit::render(env, m, imports, Language::Swift);
    }
    // A text a grammar reads is served where its reader is printed (docs/adr/0185, D8).
    if m.encoding == CodecEncoding::Grammar {
        crate::forge::grammar::refuse_unserved(
            m,
            crate::forge::standard_host::HostLane::Generated(Language::Swift),
        )?;
        return Err(ForgeError::from(GenerateError::unsupported_at(
            refusal(m, GRAMMAR_CODEC),
            m.source_location.clone(),
        )));
    }
    let l = LangCtx::new(crate::generator::Language::Swift, imports);
    let sequential = is_sequential(m);
    // The integer each number of the frame is carried as, an enum's as its import declares it.
    let carriers = carriers(&l, m, imports)?;
    // The bits of an entry's value that are its identifier, for each chain that leaves flags out of it.
    let masks = chain_identifier_masks(m, imports);
    // The carriers whose flags an embedded variant's arm fills at encode (ADR 0058).
    let derivations = collect_parent_tag_derivations(m, imports);
    // The bytes of the frame: for fields at fixed places the end of the last of them, for a frame
    // read field by field the fewest bytes it can have, which is each integer at its width, each
    // variable-length integer at one byte, and the bytes of a variable-length field at none.
    let mut frame_length = 0;
    // The fewest bytes of each codec embedded where it is always on the wire: its own `frameLength`.
    let mut embedded_lengths: Vec<String> = Vec::new();
    // The struct each list's entries or embedded codec are, by the alias the field names its codec
    // by: the unit of an imported codec is a type of the same module, named as the document is.
    let mut element_types = std::collections::HashMap::new();
    for f in m
        .fields
        .iter()
        .filter(|f| f.is_repeat() || f.is_embed() || f.is_tlv_chain())
    {
        if let Some(alias) = f
            .repeat_body_alias
            .as_deref()
            .or(f.embed_body_alias.as_deref())
            .or(f.tlv_chain_body_alias.as_deref())
        {
            element_types.insert(
                f.id.clone(),
                resolve_repeat_body_type(&m.name, alias, imports, Language::Swift)?,
            );
            // An entry that says it is the last does so through a flag of its own carrier, which its
            // struct holds as a `Bool` when the flag is one bit wide.
            if let BitSize::TlvChain {
                terminate_on: TlvTerminateStrategy::EntryFlag { flag_name },
                ..
            } = &f.bit_size
            {
                let one_bit = imports
                    .iter()
                    .find(|import| import.alias == alias)
                    .is_some_and(|import| {
                        import
                            .codec_fields
                            .iter()
                            .flat_map(|g| g.flags.iter())
                            .any(|flag| flag.name == *flag_name && flag.width.max(1) == 1)
                    });
                if !one_bit {
                    return Err(ForgeError::from(GenerateError::unsupported(format!(
                        "codec '{}': field '{}': a chain closed by the flag `{flag_name}` of \
                         '{alias}', which is not a flag of one bit that codec carries has no \
                         Swift lowering yet",
                        m.name, f.id
                    ))));
                }
            }
        }
    }
    // What the codec an embed, a list or a variant names is handed for each flag input it declares,
    // after the cursor of a decode and the sink of an encode: the bit of a carrier of this codec, or
    // an input of its own handed on.
    let thread = |alias: &str| {
        let args = embed_flag_bind_thread_args(
            imports.iter().find(|import| import.alias == alias),
            m,
            Language::Swift,
            &c11_source::Derived::default(),
        );
        (args.decode_arg, args.encode_arg)
    };
    // The encode printed from the codec's plan where the Swift printer lowers every form the plan
    // holds (docs/adr/0081 step 5), with the protocol the value presents its elements through; the
    // template's own encode where it does not yet (§6), never both. A printed value holds each byte
    // string and text in the bounded type its plan gives it (docs/adr/0065 §6 R1).
    let plan = crate::forge::encode_plan::EncodePlan::of(m, imports);
    let prints = source::unlowered_positional(&plan, imports).is_none();
    let struct_name = filters::to_pascal_case(m.name.clone());
    // A member of a gate group is held so in the arm that holds it.
    let bounded_of = |f: &CodecField| {
        if prints {
            source::bounded_field_type(&struct_name, &plan, f)
        } else {
            None
        }
    };
    // A printed value holds each list and chain in the bounded list type its plan gives it, of the
    // entry codec's own value (docs/adr/0065 §6 R2, R7), an element or a member of a gate group,
    // and held to its law where its entries say the inputs it hands them (R8), which a decode makes
    // of the entries it read in `items` through the doors that refuse what the bound and the law
    // do not hold.
    let listed_of = |f: &CodecField, entry: &str, items: &str| {
        if prints {
            source::listed_field_type(&struct_name, &plan, f, entry, items)
        } else {
            None
        }
    };
    // The type, the default and what a decode makes of the entries `items` it read, of a list or a
    // chain of entries `element`, and whether its type holds it to its bound: the list a printed
    // value holds, which holds the fewest entries its bound admits until a frame is read, or an
    // array.
    let list_parts = |f: &CodecField, element: &str, items: &str, gated: bool| {
        let listed = listed_of(f, element, items);
        let optional = if gated { "?" } else { "" };
        let swift_type = match &listed {
            Some(listed) => format!("{}{optional}", listed.ty),
            None => format!("[{element}]{optional}"),
        };
        let default = match (&listed, gated) {
            (_, true) => "nil".to_string(),
            (Some(listed), false) => listed.default.clone(),
            (None, false) => "[]".to_string(),
        };
        let bounded = listed.is_some();
        let made = listed.map_or_else(|| items.to_string(), |listed| listed.made);
        (swift_type, default, made, bounded)
    };
    let fields: Vec<serde_json::Value> = m
        .fields
        .iter()
        .map(|f| {
            // The condition under which a gated field is on the wire, as the decode of the frame
            // and the encode of the value read it; `null` for a field that always is. A gated
            // field is optional, `nil` when it is not on the wire.
            let present = f.present_if.as_ref().map(|p| {
                serde_json::json!({
                    "decode": present_if_condition(m, p, None),
                    "encode": present_if_condition(m, p, Some("self")),
                })
            });
            let optional = if present.is_some() { "?" } else { "" };
            if f.is_embed() {
                let element = element_types
                    .get(&f.id)
                    .expect("an embedded codec this renderer is given names a codec")
                    .clone();
                if present.is_none() {
                    embedded_lengths.push(format!("{element}.frameLength"));
                }
                // The embedded codec is read from the bytes an earlier field says, when the
                // document bounds it so, and from the frame's own cursor otherwise.
                let length = f
                    .embed_length_from
                    .as_deref()
                    .map(|name| format!("Int(clamping: {})", decoded(name)));
                // The tag a variant takes from its caller is a flag of this frame when the import
                // declares which, and so is handed to the decode after the flag inputs.
                let embed_args = embed_parent_flags_thread_args(
                    f.embed_body_alias.as_deref().unwrap_or_default(),
                    imports,
                    m,
                    Language::Swift,
                    &c11_source::Derived::default(),
                );
                let (decode_args, encode_args) = (embed_args.decode_arg, embed_args.encode_arg);
                return serde_json::json!({
                    "id": f.id,
                    "swift_type": format!("{element}{optional}"),
                    "offset": f.byte_offset,
                    "default": if present.is_some() { "nil".to_string() } else { format!("{element}()") },
                    "flags": Vec::<serde_json::Value>::new(),
                    "bits": serde_json::Value::Null,
                    "present": present,
                    "embed": {
                        "element": element,
                        "length": length,
                        "inner": format!("{}_inner", f.id),
                        "decode_args": decode_args,
                        "encode_args": encode_args,
                    },
                });
            }
            if let BitSize::TlvChain {
                max_depth,
                terminate_on,
                ..
            } = &f.bit_size
            {
                let element = element_types
                    .get(&f.id)
                    .expect("a chain this renderer is given names an entry codec")
                    .clone();
                // An input the chain supplies is a local of its own, which the loop declares before
                // the first entry, hands to each entry, and rewrites from the entry it has just handled.
                let (decode_args, encode_args) = {
                    let alias = f.tlv_chain_body_alias.as_deref().unwrap_or_default();
                    let args = embed_flag_bind_thread_args_supplying(
                        imports.iter().find(|import| import.alias == alias),
                        m,
                        Language::Swift,
                        &c11_source::Derived::default(),
                        |input| ChainEntryBinds::local_of(f, input),
                    );
                    (args.decode_arg, args.encode_arg)
                };
                let binds = ChainEntryBinds::of(f, &masks);
                let pad = if present.is_some() { 4 } else { 0 };
                let at = |extra: usize| " ".repeat(8 + pad + extra);
                // What the codec's gates ask of the chain's entries, bound once the chain is read.
                let has_decode: Vec<String> = chain_has_values(&m.fields, &f.id)
                    .into_iter()
                    .flat_map(|value| {
                        chain_has_decl_lines(
                            f,
                            value,
                            &masks,
                            Language::Swift,
                            PresentIfSite::Decode,
                            None,
                        )
                    })
                    .collect();
                let accessor = match terminate_on {
                    TlvTerminateStrategy::ExhaustOrDepth => serde_json::Value::Null,
                    TlvTerminateStrategy::EntryFlag { flag_name } => {
                        serde_json::Value::String(flag_property(flag_name))
                    }
                };
                let items = format!("{}_items", f.id);
                let (swift_type, default, made, bounded) =
                    list_parts(f, &element, &items, present.is_some());
                // docs/adr/0229: a chain that states which entries it admits notes where each
                // entry starts and, once the entry is read, hands it to the runtime's one judge,
                // which judges nothing where the read is an observer's.
                let admit = super::admission_plan::chain_admit(m, f, imports, Language::Swift);
                return serde_json::json!({
                    "id": f.id,
                    "swift_type": swift_type,
                    "offset": f.byte_offset,
                    "default": default,
                    "flags": Vec::<serde_json::Value>::new(),
                    "bits": serde_json::Value::Null,
                    "present": present,
                    "chain": {
                        "element": element,
                        "items": items,
                        "more": format!("{}_more", f.id),
                        "max_depth": max_depth,
                        "accessor": accessor,
                        "decode_args": decode_args,
                        "encode_args": encode_args,
                        "decls": binds.decls(Language::Swift, &at(0)),
                        "admit_decls": admit.as_ref().map(|a| a.decls(&at(0))).unwrap_or_default(),
                        "mark": admit.as_ref().map(|a| a.mark_line()),
                        "judge": admit
                            .as_ref()
                            .map(|a| a.judge_lines("entry", &at(4)))
                            .unwrap_or_default(),
                        "updates": binds.update_lines(f, "entry", Language::Swift, &at(4)),
                        "has_decode": has_decode,
                        "made": made,
                        "wrap": bounded,
                    },
                });
            }
            if let BitSize::Repeat { count_ref } = &f.bit_size {
                let element = element_types
                    .get(&f.id)
                    .expect("a list this renderer is given names an entry codec")
                    .clone();
                // The list is read into a local and set when it is whole, so a gated list, an
                // optional on the frame, is not appended to through the optional.
                let items = format!("{}_items", f.id);
                let (decode_args, encode_args) =
                    thread(f.repeat_body_alias.as_deref().unwrap_or_default());
                let pad = if present.is_some() { 4 } else { 0 };
                let at = |extra: usize| " ".repeat(8 + pad + extra);
                let (swift_type, default, made, wrap) =
                    list_parts(f, &element, &items, present.is_some());
                let list = match count_ref {
                    CountRef::LengthField(name) => {
                        // A count that is on the wire only on a condition is an optional; it is
                        // read inside the gate that holds the list to the same predicate, where
                        // it is present.
                        let count = carried_length_expr(m, name);
                        serde_json::json!({
                            "kind": "count",
                            "count_field": name,
                            "element": element,
                            "decode_args": decode_args,
                            "encode_args": encode_args,
                            "items": items,
                            "count": count,
                            "guard": repeat_count_guard(f, &m.fields, &count, Language::Swift, &at(0)),
                            "made": made,
                            "wrap": wrap,
                        })
                    }
                    // docs/adr/0100 §5.1: refused by name before a Swift codec
                    // renders (`prints_until_unmatched`).
                    CountRef::UntilUnmatched => unreachable!(
                        "the list '{}' ends before a byte its element names no arm for, which \
                         Swift refuses before it renders",
                        f.id
                    ),
                    CountRef::UntilEof => serde_json::json!({
                        "kind": "until_eof",
                        "element": element,
                        "decode_args": decode_args,
                        "encode_args": encode_args,
                        "items": items,
                        "room": repeat_room_guard(
                            f,
                            &m.fields,
                            &format!("{items}.count"),
                            Language::Swift,
                            &at(4),
                        ),
                        "made": made,
                        "wrap": wrap,
                    }),
                };
                return serde_json::json!({
                    "id": f.id,
                    "swift_type": swift_type,
                    "offset": f.byte_offset,
                    "default": default,
                    "flags": Vec::<serde_json::Value>::new(),
                    "bits": serde_json::Value::Null,
                    "present": present,
                    "list": list,
                });
            }
            if is_variable(f) {
                let kind = match f.bit_size {
                    BitSize::Tail => "tail",
                    _ => "length_ref",
                };
                // The check of the length the frame says against the bound the document
                // declares, made before the bytes are cut so a frame that says too many is
                // refused and never waited on (docs/adr/0077 §2). A `tail` says its length by
                // the bytes that are left.
                let (carried, held) = match f.length_field() {
                    Some(name) => (
                        carried_length_expr(m, name),
                        length_guard::carried_held(name, &m.fields, Language::Swift),
                    ),
                    None => ("reader.remaining".to_string(), length_guard::Held::HostInt),
                };
                let text = matches!(f.sce_type, SceType::String);
                let indent = if present.is_some() {
                    "            "
                } else {
                    "        "
                };
                let guard = length_guard::Guard::of(f, &m.fields)
                    .map(|g| g.stmt(Language::Swift, &carried, held, indent))
                    .unwrap_or_default();
                // A value printed from its plan holds the bytes or text in its bounded type, which a
                // decode makes through the door that refuses what the bound does not hold.
                let bounded = bounded_of(f);
                let (value_type, empty) = match (&bounded, text) {
                    (Some(ty), _) => (ty.clone(), ".fewest"),
                    (None, true) => ("String".to_string(), "\"\""),
                    (None, false) => ("[UInt8]".to_string(), "[]"),
                };
                return serde_json::json!({
                    "id": f.id,
                    "swift_type": format!("{value_type}{optional}"),
                    "offset": f.byte_offset,
                    "default": if present.is_some() { "nil" } else { empty },
                    "flags": Vec::<serde_json::Value>::new(),
                    "bits": serde_json::Value::Null,
                    "present": present,
                    "variable": {
                        "kind": kind,
                        "text": text,
                        "length_field": f.length_field().unwrap_or_default(),
                        "carried": carried,
                        "arith": f.length_arith.unwrap_or(0),
                        "guard": guard,
                        "wrap": bounded,
                    },
                });
            }
            let carrier = carriers
                .get(&f.id)
                .expect("a field this renderer is given holds a number");
            // The field's type: its integer, or the enum the integer stands for.
            let swift_type = l.type_name(&f.sce_type).into_owned();
            // Where the field's bits lie: in a frame laid out by byte the word it is read from
            // (docs/adr/0095 §1), and in a frame read field by field the bytes of its own, which
            // are whole and may be fewer than its carrier has.
            let span = BitSpan::of(f, m.default_endian);
            let positional = span.filter(|_| !sequential);
            let order = order_of(f.effective_endian(m.default_endian));
            if present.is_some() {
                // On the wire only on a condition: it adds nothing to the fewest bytes.
            } else if f.is_varint() {
                frame_length += 1;
            } else if let Some(span) = &positional {
                // The frame runs to the end of the last field's bytes.
                frame_length = frame_length.max(span.end());
            } else {
                frame_length += span.map_or(carrier.width / 8, |s| s.bytes);
            }
            // The bytes a field of a frame read field by field has, where they are fewer than its
            // carrier's: read and written as the number those bytes make.
            let narrow_bytes = span
                .filter(|s| !f.is_varint() && 8 * s.bytes != carrier.width)
                .map(|s| s.bytes);
            // The decode of the field from the cursor at its place in a frame read field by field.
            let read = carrier.read_wire(&if f.is_vle() {
                format!("reader.readVle({}.self)", carrier.integer)
            } else if f.is_quic_varint() {
                format!("reader.readQuicVarint({}.self)", carrier.integer)
            } else if let Some(bytes) = narrow_bytes {
                carrier.extended(
                    &format!(
                        "reader.readInteger({}.self, bytes: {bytes}, .{order})",
                        carrier.integer
                    ),
                    8 * bytes,
                )
            } else {
                format!("reader.readInteger({}.self, .{order})", carrier.integer)
            });
            // The statement that appends `value`, the field's value or what a gated one holds, to a
            // frame written field by field: the carrier of a value the field holds, with the bits a
            // parent derives in a byte of it where an embedded variant fills flags of it (ADR 0058).
            let derived = parent_tag_derived(&derivations, &f.id);
            let filled = match (&derived["keep"], &derived["terms"]) {
                (serde_json::Value::String(keep), serde_json::Value::String(terms)) => {
                    Some((keep.as_str(), terms.as_str()))
                }
                _ => None,
            };
            let append =
                |value: &str| streamed_append(&l, f, carrier, value, m.default_endian, filled);
            // The decode of the field at its byte in a frame laid out by byte: the whole of its
            // carrier, or the bits of the word its bytes make.
            let word = positional.map(|s| {
                if whole_of_its_type(&s, carrier.width) {
                    format!(
                        "cursor.peekInteger({}.self, at: {}, .{order})",
                        carrier.integer, f.byte_offset
                    )
                } else {
                    carrier.extended(&bits_of_word(&s, carrier.integer), s.bits)
                }
            });
            // The value before anything is read into it: for an enum the first variant its document
            // declares, and for an integer the bits the document's `<sce:flag value=>` declarations
            // set, zero where it declares none. A number a printed value states where what it
            // measures is absent is an optional of its own (docs/adr/0058 §1), `nil` until a frame
            // is read; the decode reads it always.
            let stated = prints
                && plan.elements.iter().any(|e| {
                    e.field.id == f.id && e.presence == crate::forge::encode_plan::Presence::Stated
                });
            let optional = if stated { "?" } else { optional };
            let default = match (&f.sce_type, flag_default_carrier_value(f)) {
                _ if present.is_some() || stated => "nil".to_string(),
                (SceType::Enum(r), _) => l.enum_default_expr(&r.alias),
                (_, 0) => "0".to_string(),
                (_, bits) => format!("0x{bits:X}"),
            };
            serde_json::json!({
                "id": f.id,
                "swift_type": format!("{swift_type}{optional}"),
                "present": present,
                "offset": f.byte_offset,
                "order": order,
                "default": default,
                "vle": f.is_vle(),
                "quic": f.is_quic_varint(),
                // A flag the document fixes is no property (docs/adr/0100 §3): the encode writes
                // it and the decode holds the carrier to it.
                "flags": f
                    .flags
                    .iter()
                    .filter(|flag| flag.fixed.is_none())
                    .map(flag_context)
                    .collect::<Vec<_>>(),
                "read": read,
                // The statement the decode holds the local it read the field into to what the
                // document fixes of it by, a whole field's value or a carrier's fixed flags;
                // `null` where it fixes nothing.
                "fixed_check": fixed_check_stmt(
                    Language::Swift,
                    &fixed_field_as_read(&l, f),
                    &decoded(&f.id),
                ),
                "append": append(&format!("self.{}", f.id)),
                "append_held": append(&f.id),
                "peek": word.as_deref().map(|word| carrier.read_wire(word)),
                // Where its bits lie in the word its bytes make, for a field that is bits of a
                // word: `null` for a field that is the whole of its carrier.
                "bits": positional.filter(|s| !whole_of_its_type(s, carrier.width)).map(|s| {
                    serde_json::json!({
                        "shift": s.shift,
                        "size": s.bits,
                        "bytes": s.bytes,
                    })
                }),
            })
        })
        .collect();
    // A value printed from its plan holds no element the encode derives (docs/adr/0081 §3): the
    // decode reads it into a local alone. A member of a gate group is no property of its own
    // either, a body and a list among them: the value holds it in its group, which the decode
    // makes of the members' locals.
    let mut fields = fields;
    for field in &mut fields {
        let id = field["id"].as_str().unwrap_or_default();
        let derived = prints && !plan.elements.iter().any(|e| e.field.id == id);
        field["derived"] = derived.into();
    }
    let mut ctx = l.base_context(&m.name);
    // The arm a tag selects is the last of the fields, and its enum is declared before the struct.
    if let Some(variant) = &m.variant {
        let parts = variant_context(m, variant, imports, &thread)?;
        fields.push(parts.field);
        embedded_lengths.push(parts.fewest_bytes);
        ctx.insert("variant_enum".into(), parts.arms_enum);
        if let Some(dispatch) = parts.dispatch {
            ctx.insert("dispatch".into(), dispatch);
        }
    }
    ctx.insert("fields".into(), fields.into());
    // The statements that write a frame laid out by byte; a frame read field by field writes each
    // field in turn instead.
    let writes = if sequential {
        Vec::new()
    } else {
        fixed_writes(&l, m, &carriers)
    };
    ctx.insert("fixed_writes".into(), writes.into());
    ctx.insert(
        "parent_tag_locals".into(),
        parent_tag_locals(&derivations).into(),
    );
    // The refusals an encode makes before its first byte: of a field and the gate it is held to that
    // contradict each other, and of a value outside its bound.
    let roles = crate::forge::codec_roles::classify(m, imports);
    let mismatches = presence_mismatch_checks(m, &roles.checks);
    // The value is asked what the gates asked of the frame, once, before a check reads the answer;
    // when no check does, the answer is not bound, and the compiler has no unused value to warn of.
    let mut bound_checks: Vec<String> = Vec::new();
    if !mismatches.is_empty() {
        for chain in m.fields.iter().filter(|f| f.is_tlv_chain()) {
            for value in chain_has_values(&m.fields, &chain.id) {
                bound_checks.extend(chain_has_decl_lines(
                    chain,
                    value,
                    &masks,
                    Language::Swift,
                    PresentIfSite::Encode,
                    None,
                ));
            }
        }
    }
    bound_checks.extend(mismatches);
    bound_checks.extend(encode_bound_guard_lines(&m.fields, Language::Swift).0);
    ctx.insert("bound_checks".into(), bound_checks.into());
    // The flag inputs the codec is handed by whoever decodes or encodes it, in declared order.
    ctx.insert(
        "flag_params".into(),
        m.flag_inputs
            .iter()
            .map(|input| input.name.clone())
            .collect::<Vec<_>>()
            .into(),
    );
    // A variant with no tag of its own is told which arm the frame holds by its caller, as the last
    // argument of a decode; an encode is told nothing, the arm that is held says which it is.
    ctx.insert(
        "caller_tag".into(),
        m.variant
            .as_ref()
            .is_some_and(|v| v.tag_field.is_none())
            .into(),
    );
    // A number of bytes and each embedded codec's own, summed: a constant of the codec's unit.
    let frame_length = match (frame_length, embedded_lengths.is_empty()) {
        (n, true) => n.to_string(),
        (0, false) => embedded_lengths.join(" + "),
        (n, false) => format!("{n} + {}", embedded_lengths.join(" + ")),
    };
    ctx.insert("frame_length".into(), frame_length.into());
    // Whether the frame is read and written field by field (`is_sequential`), each field beginning
    // where the last one ended, and not at the byte its field names.
    ctx.insert("sequential".into(), sequential.into());
    // The struct of each arm's codec, in the plan's order.
    let arm_types = plan
        .arms
        .iter()
        .map(|arm| resolve_repeat_body_type(&m.name, arm.codec, imports, Language::Swift))
        .collect::<Result<Vec<_>, _>>()?;
    let printed =
        prints.then(|| source::context(&l, &plan, &carriers, &element_types, &arm_types, imports));
    ctx.insert("printed".into(), printed.into());
    // docs/adr/0229: what a codec whose chains state which entries they admit holds for them after
    // its encode: the rules, sets and body reads its decode judges by, its participant's read and
    // whether it shows an entry, static members of the struct, and the entries its value keeps,
    // methods of the value. The participant's read takes the parameters the decode takes.
    let caller_tag = m.variant.as_ref().is_some_and(|v| v.tag_field.is_none());
    let tag = |param: &str| {
        if caller_tag {
            param.to_string()
        } else {
            String::new()
        }
    };
    let params: String = m
        .flag_inputs
        .iter()
        .map(|input| format!(", {}: UInt8", input.name))
        .chain(std::iter::once(tag(", tag: UInt8")))
        .collect();
    let args: String = m
        .flag_inputs
        .iter()
        .map(|input| format!(", {0}: {0}", input.name))
        .chain(std::iter::once(tag(", tag: tag")))
        .collect();
    ctx.insert(
        "swift_admission".into(),
        swift_admission::items(m, imports, &params, &args).into(),
    );
    l.render(env, "codec", ctx)
}
