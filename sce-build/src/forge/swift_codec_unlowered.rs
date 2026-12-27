// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What of a codec the Swift backend does not write, named as the refusal its
//! generation answers (docs/adr/0100): asked by the printer of the codec, and by a
//! document that imports one.

use crate::forge::bit_layout::BitSpan;
use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, CodecVariant, CountRef, SceType,
};
use crate::forge::swift_unlowered::{cbor_unlowered, MEMBERS};
use crate::letter_case;

/// RFC §synth-5-B dotted-path `sce:length-field` — split a length-field reference into
/// (carrier_id, flag_name) when the dotted-path form
/// `<carrier>.<flag>` is used. Returns `None` for the plain bare-id
/// form. Mirrors present-if's dotted-path split exactly.
pub fn dotted_length_field(len_field: &str) -> Option<(&str, &str)> {
    len_field.split_once('.').map(|(c, f)| (c.trim(), f.trim()))
}

/// What of the codec `m` the Swift backend does not lower yet, described for a refusal by name
/// (`generate/unsupported-feature`); `None` for a codec it writes. A validator that imports a
/// codec is refused for it, since the unit its member names is not written.
///
/// `element` answers for the alias a list of the codec names its entry codec by what of that codec
/// is not written ([`crate::forge::static_imports::swift_codec_through_imports`] reads it from the
/// imports).
pub(crate) fn swift_codec_unlowered(
    m: &CodecModel,
    element: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    element_unlowered(m, element)
}

/// What of the import `alias` of the codec `m`, whose importer drives its arm into a flag
/// (`<sce:variant-dispatch>`), the Swift backend does not write: the dispatch is written for a codec
/// that embeds it, and not for the entries of a list or a chain.
pub(crate) fn swift_dispatch_outside_an_embed(m: &CodecModel, alias: &str) -> Option<String> {
    dispatch_outside_an_embed(m, alias)
}

/// The Swift spelling of a native-width integer type, and its width in bits: the one set of types a
/// field may have.
pub fn integer(sce_type: &SceType) -> Option<(&'static str, u32)> {
    Some(match sce_type {
        SceType::Uint8 => ("UInt8", 8),
        SceType::Uint16 => ("UInt16", 16),
        SceType::Uint32 => ("UInt32", 32),
        SceType::Uint64 => ("UInt64", 64),
        SceType::Int8 => ("Int8", 8),
        SceType::Int16 => ("Int16", 16),
        SceType::Int32 => ("Int32", 32),
        SceType::Int64 => ("Int64", 64),
        _ => return None,
    })
}

/// What of the codec `m` the Swift backend does not lower yet, described for a refusal by name
/// (`generate/unsupported-feature`) before `forge::generator::swift_codec::render` writes a field; `None` for a codec it does.
///
/// Swift lowers a positional codec of fields that are integers of a native width, each at a byte
/// offset and in a byte order the document names, or an unsigned number of the bits of the bytes
/// it spans (docs/adr/0095 §1). Each construct past that is named here until its spelling is
/// written.
///
/// `element` answers, for the alias a `<sce:repeat>` names its entries by, what of that codec the
/// Swift backend does not write (`None` for one it does): a list of entries whose unit is not
/// written names a type that is not there.
pub fn unlowered(m: &CodecModel, element: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    match m.encoding {
        CodecEncoding::Positional => {}
        CodecEncoding::Cbor => return cbor_unlowered(m),
        CodecEncoding::ContentLine => return content_line_unlowered(m),
        CodecEncoding::Grammar => return Some(GRAMMAR_CODEC.to_string()),
    }
    if let Some(variant) = &m.variant {
        if let Some(why) = variant_unlowered(m, variant, element) {
            return Some(why);
        }
    }
    // A flag input is a parameter of `decode` and of `encode`, read in the body by the name the
    // document gives it, so it must not be a name the body already uses for something else.
    if let Some(input) = m
        .flag_inputs
        .iter()
        .find(|input| LOCALS.contains(&input.name.as_str()))
    {
        return Some(format!(
            "a flag input named `{}`, a name the body of the codec uses",
            input.name
        ));
    }
    // A codec with no field is a frame of no bytes: what a body whose tag is written outside it
    // carries (`codec_zenoh_keep_alive`).
    m.fields
        .iter()
        .find_map(|f| field_unlowered(m, f, element))
        .or_else(|| flags_unlowered(m))
}

/// What a `sce:encoding="grammar"` codec is to Swift: a text codec, which only the lanes of
/// [`crate::forge::print::TEXT_CODEC_LANES`] serve (docs/adr/0163, D18).
pub const GRAMMAR_CODEC: &str = "a text codec read by a grammar";

/// What of the content-line codec `m` (SCE_FORGE.md section 4.6.4) the Swift codec does not lower yet:
/// an entry, or a parameter of one, named for a member of the struct, which the struct would declare
/// twice. The line grammar and the shapes of an entry are the runtime's and the template's, and are the
/// same on every backend that lowers one ([`crate::forge::content_line_codec::lowers`]), whose shared
/// refusal `forge::generator::swift_codec::document_refusal` asks first, in its own sentence.
pub fn content_line_unlowered(m: &CodecModel) -> Option<String> {
    let model = m.content_line.as_ref()?;
    model
        .entries
        .iter()
        .find(|e| MEMBERS.contains(&e.id.as_str()))
        .map(|e| {
            format!(
                "the content-line entry '{}', named for a member of the struct",
                e.id
            )
        })
}

/// What of the codec `m` the Swift codec does not lower yet when another document holds it as an
/// element (an embedded codec, the entries of a list or a chain, the element of a log) and not as a
/// document of its own. A codec of another encoding is a document of its own: a CBOR map is
/// self-delimiting, but it has no fixed length for the document that holds it to add to its own, and
/// is held by no other document yet.
pub(super) fn element_unlowered(
    m: &CodecModel,
    element: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    match m.encoding {
        CodecEncoding::Positional => unlowered(m, element),
        CodecEncoding::Cbor => Some("a `sce:encoding=\"cbor\"` codec".to_string()),
        CodecEncoding::ContentLine => Some("a `sce:encoding=\"content-line\"` codec".to_string()),
        CodecEncoding::Grammar => Some("a `sce:encoding=\"grammar\"` codec".to_string()),
    }
}

/// The names the body of `decode` and `encode` binds besides the fields it reads through `frame` and
/// `self`, which a parameter of the same name would hide.
const LOCALS: &[&str] = &[
    "cursor", "reader", "frame", "sink", "piece", "entry", "arm", "value",
];

/// The property that reads and writes the flag `name` of a carrier: lowerCamel, as a Swift
/// property is spelled.
pub fn flag_property(name: &str) -> String {
    letter_case::to_camel_case(name.to_string())
}

/// What of the flags the fields of `m` carry the Swift codec does not lower yet: a flag is a
/// property of the struct beside the fields, so a name the struct already has (a member of it,
/// or a field), or that two flags would share, is refused and not renamed. A flag the document
/// fixes (docs/adr/0100 §3) is no property, so it takes no name of the struct.
///
/// A name that is a reserved word, in Swift's list or in any backend's, and two flags whose names
/// are the one name in any backend, are refused when the document is validated
/// (`ReservedCodeIdentifier`, `CollidingCodeIdentifier`), spelled as each backend spells them; a
/// flag and a field are not compared there, and the members the struct has are Swift's own.
fn flags_unlowered(m: &CodecModel) -> Option<String> {
    let mut taken: std::collections::BTreeMap<String, String> = m
        .fields
        .iter()
        .map(|f| (f.id.clone(), format!("the field '{}'", f.id)))
        .collect();
    for member in MEMBERS {
        taken.insert((*member).to_string(), format!("the member `{member}`"));
    }
    for f in &m.fields {
        for flag in f.flags.iter().filter(|flag| flag.fixed.is_none()) {
            let property = flag_property(&flag.name);
            if let Some(other) = taken.insert(property.clone(), format!("the flag `{}`", flag.name))
            {
                return Some(format!(
                    "field '{}': the flag `{}` and {other}, which are the one property `{property}`",
                    f.id, flag.name
                ));
            }
        }
    }
    None
}

/// What of the field `f` of `m` the Swift codec does not lower yet.
fn field_unlowered(
    m: &CodecModel,
    f: &CodecField,
    element: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let what = |text: &str| Some(format!("field '{}': {text}", f.id));
    if let BitSize::Repeat { count_ref } = &f.bit_size {
        return repeat_unlowered(m, f, count_ref, element);
    }
    if f.is_tlv_chain() {
        return chain_unlowered(f, element);
    }
    if f.is_embed() {
        return embed_unlowered(m, f, element);
    }
    if f.dma_burst_align.is_some() {
        return what("a DMA alignment");
    }
    if f.is_varint() {
        return varint_field_unlowered(f);
    }
    if matches!(f.bit_size, BitSize::Tail | BitSize::LengthRef { .. }) {
        return variable_field_unlowered(m, f);
    }
    if f.is_variable_length() {
        return what("a variable-length field");
    }
    // A number is an integer of a native width, or a value of an imported enum, which the wire
    // carries as the integer its document declares (`sce:underlying-type`) and which the render
    // resolves through the import ([`Carrier`]).
    let integer_type = integer(&f.sce_type);
    if integer_type.is_none() && !matches!(f.sce_type, SceType::Enum(_)) {
        return what(&format!("a `{}` field", f.sce_type.as_attr()));
    }
    let Some(span) = BitSpan::of(f, m.default_endian) else {
        return what("a bit size that is not fixed");
    };
    // A frame read field by field gives each field bytes of its own, read in the order of the
    // document: a field of whole bytes is read as the number they make, however many of its
    // type's bytes they are, and a field of bits has no byte of its own to be read from
    // (docs/adr/0095 §3).
    if is_sequential(m) && !span.whole() {
        if f.bit_offset.is_some() {
            return what("a bit offset in a frame whose layout depends on what it holds");
        }
        return what(&format!(
            "{} bits that are not whole bytes, in a frame whose layout depends on what it holds",
            span.bits
        ));
    }
    // A field of whole bytes fewer than its integer has is the number of its bits, sign-extended
    // where the integer is signed ([`Carrier::extended`]); a field of part of its bytes is an
    // unsigned number, of an unsigned integer or an enum whose carrier is unsigned, which
    // `bit_layout::refusal` holds every backend to.
    // A word in the native byte order is read and written as a big-endian one, as every backend
    // reads it (`bit_layout::BitSpan::endian`, [`order_of`]), and a flags carrier is never gated:
    // the parser refuses `sce:present-if` on one for every backend.
    None
}

/// What of the variant `v` of `m` the Swift codec does not lower yet; `None` for one it does.
///
/// It is the arm a tag selects, held with the fields before it: the tag is a field of the codec
/// (the whole of it, or a range of bits of a flags carrier), and each arm is the struct of an
/// imported entry codec, read from the frame once the tag is. The unit of every arm must be
/// written (`element`). An arm that is built only under a feature is a case of the build that has
/// it (`forge::generator::swift_codec::feature_off_condition`). Two arms of one entry codec would be two cases of one name, and
/// a field named `body` would be the name of the arm's own. A tag its caller supplies is the `tag`
/// the decode is given; an encode needs none, since the arm that is held says which it is.
fn variant_unlowered(
    m: &CodecModel,
    v: &CodecVariant,
    element: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let what = |text: &str| Some(format!("a `<sce:variant>` {text}"));
    // The tag its caller supplies is the `tag` of the decode, and the value answers it as `tag`: a
    // field of that name would be the name of both.
    if v.tag_field.is_none() && m.fields.iter().any(|f| f.id == CALLER_TAG) {
        return what(&format!(
            "whose tag its caller supplies, in a codec with a field named `{CALLER_TAG}`"
        ));
    }
    if m.fields.iter().any(|f| f.id == VARIANT_FIELD) {
        return what(&format!(
            "in a codec with a field named `{VARIANT_FIELD}`, which holds the arm"
        ));
    }
    let mut seen: Vec<&str> = Vec::new();
    for arm in &v.arms {
        if seen.contains(&arm.body_alias.as_str()) {
            return what(&format!("with two arms of '{}'", arm.body_alias));
        }
        seen.push(arm.body_alias.as_str());
    }
    v.arms
        .iter()
        .chain(v.default_arm.as_ref())
        .find_map(|arm| {
            element(&arm.body_alias).map(|why| {
                what(&format!(
                    "with an arm '{}', which has no Swift lowering ({why})",
                    arm.body_alias
                ))
            })
        })
        .flatten()
}

/// The name of the field a variant's arm is held in.
pub const VARIANT_FIELD: &str = crate::scxml_identifier::VARIANT_MEMBER;

/// The name of the tag a caller gives a decode, and of the property that answers it for a value.
const CALLER_TAG: &str = crate::scxml_identifier::CALLER_TAG_MEMBER;

/// What of the list `f` (a `<sce:repeat>`) of `m` the Swift codec does not lower yet; `None` for one
/// it does.
///
/// It is an `Array` of the struct the entry codec is written as, read from the frame until the count
/// an earlier field states is reached, or to the end of the frame. The entries' unit must be
/// written (`element`), and a count is read from an unsigned field: a signed one can be negative,
/// which no range of entries is. A gated list may have a gated count (validation holds the two to
/// one predicate) or an ungated one.
fn repeat_unlowered(
    m: &CodecModel,
    f: &CodecField,
    count_ref: &CountRef,
    element: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let what = |text: &str| Some(format!("field '{}': {text}", f.id));
    let Some(alias) = f.repeat_body_alias.as_deref() else {
        return what("a list with no entry codec");
    };
    if let Some(why) = element(alias) {
        return what(&format!(
            "a list of '{alias}', which has no Swift lowering ({why})"
        ));
    }
    if let CountRef::LengthField(name) = count_ref {
        let unsigned = m.fields.iter().find(|g| g.id == *name).map(|g| {
            matches!(
                g.sce_type,
                SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64
            )
        });
        if unsigned != Some(true) {
            return what(&format!(
                "a count held in `{name}`, which is not an unsigned integer"
            ));
        }
    }
    None
}

/// What of the chain `f` (a `<sce:tlv-chain>`) the Swift codec does not lower yet; `None` for one
/// it does.
///
/// It is an `Array` of the struct the entry codec is written as, read one entry after another until
/// the frame ends or the entry says it is the last, and at most as many as the document's `max-depth`
/// (`terminate_on`). The entry codec's unit must be written (`element`). A chain may hand its
/// entries an input read off the entry before, which the loop carries in a local of its own.
fn chain_unlowered(f: &CodecField, element: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let what = |text: &str| Some(format!("field '{}': {text}", f.id));
    let Some(alias) = f.tlv_chain_body_alias.as_deref() else {
        return what("a chain with no entry codec");
    };
    if let Some(why) = element(alias) {
        return what(&format!(
            "a chain of '{alias}', which has no Swift lowering ({why})"
        ));
    }
    None
}

/// What of the embedded codec `f` (a `<sce:embed>`) of `m` the Swift codec does not lower yet;
/// `None` for one it does.
///
/// It is a field of the struct the entry codec is written as, read in place from the frame with no
/// bytes of its own, optional when gated. The unit of the embedded codec must be written
/// (`element`), which a codec that takes a flag input or dispatches on a tag is not. When the
/// embedded codec is bounded by the length an earlier field states (`sce:length-from`), that field
/// must be an unsigned integer: validation holds it to one every frame carries, and a signed one
/// can be negative, which no number of bytes is.
fn embed_unlowered(
    m: &CodecModel,
    f: &CodecField,
    element: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let what = |text: &str| Some(format!("field '{}': {text}", f.id));
    let Some(alias) = f.embed_body_alias.as_deref() else {
        return what("an embedded codec with no codec");
    };
    if let Some(why) = element(alias) {
        return what(&format!(
            "an embedded '{alias}', which has no Swift lowering ({why})"
        ));
    }
    if let Some(name) = f.embed_length_from.as_deref() {
        let unsigned = m.fields.iter().find(|g| g.id == name).map(|g| {
            matches!(
                g.sce_type,
                SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64
            )
        });
        if unsigned != Some(true) {
            return what(&format!(
                "a length held in `{name}`, which is not an unsigned integer"
            ));
        }
    }
    None
}

/// Whether `f` runs to the end of the frame or for the length an earlier field states.
pub fn is_variable(f: &CodecField) -> bool {
    matches!(f.bit_size, BitSize::Tail | BitSize::LengthRef { .. })
}

/// Whether the frame of `m` is read and written field by field.
///
/// A frame of fields that are the whole of an integer, or bits of the bytes they span, is laid out
/// at the byte each field names: the fields are at fixed places. A frame with a field whose size depends
/// on what it holds (a variable-length integer, a `tail`, a `length-ref`) has no fixed place for
/// the fields after it, so it is read from the cursor in the order of the document, and each field
/// begins where the last one ended; the `sce:byte` of a field is then its place in that order.
pub fn is_sequential(m: &CodecModel) -> bool {
    m.variant.is_some()
        || m.fields.iter().any(|f| {
            f.is_varint()
                || is_variable(f)
                || f.is_repeat()
                || f.is_embed()
                || f.is_tlv_chain()
                || f.present_if.is_some()
        })
}

/// What of the variable-length integer `f` the Swift codec does not lower yet; `None` for one it
/// does. The parser takes a `uint16`, a `uint32` or a `uint64` for a ZInt, and any unsigned type
/// for a QUIC integer (docs/adr/0198), and gives it the width of its type, which is the width the
/// runtime's `readVle` and `appendVle`, and `readQuicVarint` and `appendQuicVarint`, take from
/// the type they are given, so every variable-length integer a document can declare is lowered.
fn varint_field_unlowered(f: &CodecField) -> Option<String> {
    let lowered = matches!(
        (&f.sce_type, &f.bit_size),
        (
            SceType::Uint16 | SceType::Uint32 | SceType::Uint64,
            BitSize::Vle { .. }
        ) | (
            SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64,
            BitSize::QuicVarint { .. }
        )
    );
    if lowered {
        None
    } else {
        Some(format!(
            "field '{}': a variable-length integer of type `{}`",
            f.id,
            f.sce_type.as_attr()
        ))
    }
}

/// What of the variable-length field `f` of `m` (a `tail` or a `length-ref`) the Swift codec does
/// not lower yet; `None` for one it does.
///
/// It is a `bytes` field, held as an array, or a `string` field, held as the `String` its UTF-8 bytes
/// spell. A `length-ref` takes its count from an unsigned integer field of the codec, plus the
/// `length-arith` the document names; a length field that is on the wire only on a condition is
/// read inside the gate of the field it counts, so the two must hold the one predicate. A length
/// held in the bits of a flag is read from the carrier the frame has read. A length held in a signed
/// field is named.
fn variable_field_unlowered(m: &CodecModel, f: &CodecField) -> Option<String> {
    let what = |text: &str| Some(format!("field '{}': {text}", f.id));
    if !matches!(f.sce_type, SceType::Bytes | SceType::String) {
        return what(&format!(
            "a `{}` field of variable length",
            f.sce_type.as_attr()
        ));
    }
    if let Some(name) = f.length_field() {
        // A length held in the bits of a flag is read from a carrier the frame has already
        // read, which validation holds to a flags carrier of an unsigned type that every frame
        // carries; only a length held in a field of its own has more to be held to.
        if dotted_length_field(name).is_none() {
            let unsigned = m.fields.iter().find(|g| g.id == name).map(|g| {
                matches!(
                    g.sce_type,
                    SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64
                )
            });
            if unsigned != Some(true) {
                return what(&format!(
                    "a length held in `{name}`, which is not an unsigned integer"
                ));
            }
            // A length gated otherwise than the field it measures is refused for
            // every backend by validation (the co-gating contract of
            // `forge::parser`), before a generator sees the document.
        }
    }
    None
}

/// What of the import `alias` of `m`, whose arm the importer drives into a flag of its own
/// (`<sce:variant-dispatch>`), the Swift codec does not lower: the dispatch is written where the
/// codec is embedded (the carrier of the flag is derived from the arm the embedded value holds), and
/// not for the entries of a list or a chain of that codec.
pub fn dispatch_outside_an_embed(m: &CodecModel, alias: &str) -> Option<String> {
    m.fields
        .iter()
        .any(|f| {
            f.repeat_body_alias.as_deref() == Some(alias)
                || f.tlv_chain_body_alias.as_deref() == Some(alias)
        })
        .then(|| "its arm is driven into a flag of the codec that holds its entries".to_string())
}
