// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The codec door of a test configuration (docs/adr/0102, section 2.2): for
//! each codec message type a system port carries, the walk that turns a value
//! of the codec, as its own generated decode reads it, into the value of its
//! record view ([`crate::forge::record_view`]), and the walk back that turns a
//! value of the view into a value of the codec its own generated encode
//! writes. The codec is read and written by the code generated for it, once;
//! the door is only the conversion between the two values, written from one
//! walk of the view and the codec's model that every backend spells
//! ([`DoorCodec`]), as the canonical form is one walk every backend spells.
//!
//! The walk is the view's: each field of the record view is the field of the
//! codec of the same id, and the view's `arm` is the codec's variant, a case
//! per arm named by the alias its body is read by and the catch-all arm the
//! case `other`, whose record holds the tag it read and then its body's
//! fields. Where the body of the catch-all arm reads its own arm by bits
//! inside the tag (`<sce:variant-dispatch>` on its import, docs/adr/0100
//! §1.2), the codec's value holds the arm as the pair of its tag and its body
//! ([`DoorOther::dispatched`]), which refuses a body whose arm is not the one
//! the tag's bits name. A field the encoding derives (a length, a count, the tag of an arm)
//! is held by no view, and the codec's encode writes it from what it holds.
//!
//! A carrier of flags the view holds by the flags the encoding does not derive
//! ([`crate::forge::record_view::held_fields`]) is written from those flags,
//! the derived bits left clear for the encode to write, and read into them
//! (docs/adr/0102, amendment of 2026-12-22). A flag the view holds only where
//! nothing else in the value says it ([`FlagPart::sayers`]) is held there and
//! nowhere else: the door refuses a value that states the flag beside what
//! says it, and one that says it nowhere, so a frame has one value (docs/adr/0102,
//! amendment of 2026-12-25). Where a variant reads its tag
//! from its arm's first byte (`<sce:peek-byte>`), the door writes the arm's
//! tag into that byte of the body, since the body's encode writes the byte it
//! holds: a declared arm's tag, or the tag the record of the catch-all arm
//! holds.
//!
//! A CBOR codec holds each field of the view as the entry of the same id, and
//! its encoding derives none (docs/adr/0102, amendment of 2026-12-27). Its texts
//! and byte strings are held to the bounds of the side they cross to, and a
//! value of a record, a union or a list is of the types documents declare on
//! both sides, so it crosses whole ([`DoorField::Whole`]).
//!
//! A content-line codec holds a value of the view as the entry of the same id,
//! and derives none (docs/adr/0102, sections 4.1 and 2.2): the values of a line
//! cut at a separator and those of the lines of a repeated property are a list
//! of the view, crossed an element at a time ([`DoorField::List`]), and a line
//! that has a parameter or a list of values is a line record, which the codec's
//! own unit declares ([`DoorForm::Line`]) and holds its value under a name of its
//! own ([`DoorField::LineValue`]).
//!
//! What the door has no form for is refused by name
//! (`generate/unsupported-feature`) where a configuration's port type names
//! the codec: a value the test log writes no form of, as a float
//! ([`has_form`]); an arm a build compiles under a feature or crosses; and an
//! arm of a variant that reads its tag from the arm's first byte whose view
//! holds no field while that tag is no fixed flag of its body.

use std::path::Path;

use crate::forge::codec_constraints::{body_uses, DispatchBits, TagPartition, UseSite};
use crate::forge::codec_roles::ElementId;
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecVariant, ForgeImport, ForgeKind, SceType,
    TestPortTypeModel,
};
use crate::forge::record_view::{
    chain_written, held_fields, other_tag, peek_written, read_codec, FlagPart, Held, ReadCodec,
    Refused, ARM_FIELD, OTHER_ARM,
};
use crate::forge::test_profile::{has_form, present};
use crate::forge::value_type::{ScopedRecord, ScopedUnion, ValueType};

/// A codec as its door crosses it: the codec, the record of its view, the
/// steps from each field of the view to the codec's field of the same id, and
/// its variant's arms.
#[derive(Debug, Clone)]
pub struct DoorCodec {
    /// The codec document's name, which names its unit.
    pub name: String,
    /// The form the codec's unit gives its value.
    pub form: DoorForm,
    /// The record of its view (or, for the body of a catch-all arm, the
    /// fields of the case `other` that are the body's).
    pub record: ScopedRecord,
    /// A step per field of the view other than `arm`, in the view's order.
    pub fields: Vec<DoorField>,
    /// The variant, where the codec has one.
    pub arm: Option<DoorArm>,
    /// Whether the codec's value holds a field the view does not: a field the
    /// encoding derives, which a value built from a view leaves at its
    /// default for the encode to write.
    pub derives: bool,
    /// Whether the codec's encode can refuse a value (`sce:encode-may-fail`,
    /// held to the encode's own refusals where the codec is generated,
    /// docs/adr/0065), which decides what its encode returns.
    pub encode_may_fail: bool,
}

/// The form the unit of a codec gives a value of it, which decides the type the
/// door holds the value in and how it reads and fills its texts and lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DoorForm {
    /// A value of no byte string, text or list, nor of a codec that holds one,
    /// which takes no storage profile.
    Plain,
    /// A value held at a storage profile (`<Codec>In<S>` on Rust), each byte
    /// string, text and list with the bounds the document states of it.
    Held,
    /// A value whose texts and byte strings the decode lends from the octets it
    /// reads, as a CBOR codec's does, so the door holds the copy its owned form
    /// is.
    Lent,
    /// The lines of a component (a content-line codec), held at a storage
    /// profile, each text and list in the profile's own container: the encode
    /// holds them to their bounds where it writes a line.
    Lines,
    /// One line of the repeated property the entry `entry` of the content-line
    /// codec `codec` is, a record the unit of that codec declares, held as
    /// [`DoorForm::Lines`] is.
    Line { codec: String, entry: String },
}

/// A field of a view and the field of its codec it is.
#[derive(Debug, Clone)]
pub enum DoorField {
    /// A number, a `bool` or a value of an enum: the codec's value is the
    /// view's.
    Value { id: String },
    /// A byte string.
    Bytes { id: String },
    /// A text.
    Text { id: String },
    /// The value of a codec the field embeds, as its own view.
    Record { id: String, codec: Box<DoorCodec> },
    /// The entries of a repeated field or of a chain, each the view of the
    /// codec it is read by.
    Records { id: String, codec: Box<DoorCodec> },
    /// The values of a content-line entry the view holds as a list, those of one
    /// line or of the lines of a repeated property: what each of them is.
    List { id: String, held: Box<DoorField> },
    /// The value of a line record, which the view holds under the id of the
    /// property's entry and the codec's record as `value`, or as `values` where
    /// the line holds a list of them (`many`): what it is.
    LineValue {
        id: String,
        many: bool,
        held: Box<DoorField>,
    },
    /// A field the value may not hold (`sce:present-if`), held as an optional
    /// field of the view: what it is where the value holds it.
    Optional { id: String, held: Box<DoorField> },
    /// An entry the octets may not hold (`optional<T>` in a CBOR or a
    /// content-line codec), which both values hold as the language's own
    /// optional value: what it is where the octets hold it.
    Entry { id: String, held: Box<DoorField> },
    /// A value of a record, a union or a list of the type `ty`, which the
    /// codec's value and the view's hold in one type, the one its documents'
    /// units declare: it crosses whole.
    Whole { id: String, ty: ValueType },
    /// A carrier of flags the view holds by the flags the encoding does not
    /// derive, each a field of the view (`parts`), of the unsigned integer
    /// type `carrier`; and the tag the door writes into it, where a variant
    /// reads the tag of the arm the codec is the body of from it.
    Flags {
        id: String,
        carrier: SceType,
        parts: Vec<FlagPart>,
        tag: Option<DoorTag>,
    },
}

/// A tag the door writes into a carrier of the body of an arm of a variant
/// that reads its tag from the arm's first byte (`<sce:peek-byte>`): at
/// `bit`, of `width` bits, the arm's own tag or the tag the record of the
/// catch-all arm holds.
#[derive(Debug, Clone)]
pub struct DoorTag {
    pub bit: u32,
    pub width: u32,
    pub value: DoorTagValue,
}

/// What a [`DoorTag`] writes.
#[derive(Debug, Clone)]
pub enum DoorTagValue {
    /// The tag a declared arm is read by.
    Arm(u64),
    /// The tag the record of the catch-all arm holds, as the field of that
    /// id beside the body's.
    Held(String),
}

impl DoorField {
    /// The id of the field in the value of the codec: its id in the view, but for
    /// the value of a line record.
    pub fn codec_id(&self) -> &str {
        match self {
            DoorField::LineValue { many: true, .. } => "values",
            DoorField::LineValue { many: false, .. } => "value",
            DoorField::Value { .. }
            | DoorField::Bytes { .. }
            | DoorField::Text { .. }
            | DoorField::Record { .. }
            | DoorField::Records { .. }
            | DoorField::List { .. }
            | DoorField::Optional { .. }
            | DoorField::Entry { .. }
            | DoorField::Whole { .. }
            | DoorField::Flags { .. } => self.id(),
        }
    }

    /// The id of the field in the view.
    pub fn id(&self) -> &str {
        match self {
            DoorField::Value { id }
            | DoorField::Bytes { id }
            | DoorField::Text { id }
            | DoorField::Record { id, .. }
            | DoorField::Records { id, .. }
            | DoorField::List { id, .. }
            | DoorField::LineValue { id, .. }
            | DoorField::Optional { id, .. }
            | DoorField::Entry { id, .. }
            | DoorField::Whole { id, .. }
            | DoorField::Flags { id, .. } => id,
        }
    }
}

/// The variant of a codec, as the field `arm` of its view holds it: the
/// union of the arms, a case per arm and the catch-all's.
#[derive(Debug, Clone)]
pub struct DoorArm {
    /// The union of the arms (`<codec>_arm`), whose unit holds a value of it.
    pub union: ScopedUnion,
    /// Each arm, in declaration order.
    pub cases: Vec<DoorCase>,
    /// The catch-all arm, where the variant has one.
    pub other: Option<DoorOther>,
}

/// An arm of a variant: the alias its body is read by, which names the arm
/// of the codec and the case of the union, and the body's codec, or none for
/// a body of no field, which is a case of no record.
#[derive(Debug, Clone)]
pub struct DoorCase {
    pub alias: String,
    pub body: Option<Box<DoorCodec>>,
}

/// The catch-all arm of a variant: the record of the case `other`, the id
/// of the tag field it holds the tag it read under, its body's codec, whose
/// fields are the record's after the tag, and whether the body reads its own
/// arm by bits inside the tag.
#[derive(Debug, Clone)]
pub struct DoorOther {
    pub record: ScopedRecord,
    pub tag: String,
    pub body: Box<DoorCodec>,
    /// Whether the body reads its own arm by bits inside the variant's tag
    /// (`DispatchBits::Held`, docs/adr/0100 §1.2): the codec's value then
    /// holds the arm as the pair of its tag and its body, built by one
    /// checked constructor, where it holds the two apart otherwise.
    pub dispatched: bool,
}

/// The door of each codec message type a port type names, by the alias its
/// imports name the codec by ([`doors`]).
pub type Doors = Vec<(String, DoorCodec)>;

/// The door of each codec message type the port type `port_type` names, by
/// the alias its imports name the codec by, in the order of its messages; the
/// imports resolve against `dir`. Refused by name with the line of the
/// codec's import where the door has no form for its value.
pub fn doors(
    port_type: &TestPortTypeModel,
    imports: &[ForgeImport],
    dir: &Path,
) -> Result<Doors, (ForgeError, Option<u32>)> {
    let mut doors: Doors = Vec::new();
    for message in &port_type.messages {
        let alias = message.schema.as_str();
        let Some(import) = imports
            .iter()
            .find(|import| import.alias == alias && import.kind == ForgeKind::Codec)
        else {
            continue;
        };
        if doors.iter().any(|(held, _)| held == alias) {
            continue;
        }
        let at_the_import = |why: String| {
            (
                ForgeError::from(GenerateError::unsupported(format!(
                    "<sce:import kind=\"codec\" as=\"{alias}\">: a codec message type crosses \
                     the system adapter through the codec door of its configuration, and {why} \
                     (docs/adr/0102, section 2.2)"
                ))),
                import.line,
            )
        };
        let view = crate::forge::record_view::message_view(dir, import)
            .map_err(|error| (error, import.line))?;
        let codec = read_codec(dir, std::slice::from_ref(import), alias).ok_or_else(|| {
            at_the_import(format!("the codec '{}' could not be read", import.src))
        })?;
        for (id, ty) in &view.record.fields {
            has_form(present(ty), &view.record.scope).map_err(|why| {
                at_the_import(format!(
                    "no trace writes the field '{id}' of the record view of '{}': {why}",
                    codec.model.name
                ))
            })?;
        }
        let door = plan(&codec, &view.record).map_err(at_the_import)?;
        doors.push((alias.to_string(), door));
    }
    Ok(doors)
}

/// The words of `refused`, a refusal of the record view the door walks.
fn words(refused: Refused) -> String {
    match refused {
        Refused::Unread(why) | Refused::Unsupported(why) => why,
        Refused::Taken { what, id } => format!("'{id}' is taken as the {what}"),
    }
}

/// The door of the message type `codec`, whose view is `record`, by the
/// encoding of the codec; refused, in words, where it has no form for it.
fn plan(codec: &ReadCodec, record: &ScopedRecord) -> Result<DoorCodec, String> {
    let name = &codec.model.name;
    match codec.model.encoding {
        CodecEncoding::Positional => plan_positional(codec, record, &[], None),
        CodecEncoding::Cbor => plan_cbor(codec, record),
        CodecEncoding::ContentLine => plan_lines(codec, record),
        CodecEncoding::Grammar => Err(format!(
            "the codec '{name}' reads a text by a grammar, whose value has no record view"
        )),
    }
}

/// Whether the value of `codec` takes a storage profile ([`DoorForm`]).
fn takes_profile(codec: &ReadCodec) -> bool {
    crate::forge::imported_codec::codec_is_borrowed_recursive(
        &codec.model,
        &codec.imports,
        &codec.dir,
        &mut std::collections::HashSet::new(),
    )
}

/// The door of the CBOR codec `codec`, whose view is `record` (docs/adr/0102,
/// amendment of 2026-12-27): a step per entry, in the view's order, which is
/// the document's. The encoding derives no entry, and a map holds no variant.
fn plan_cbor(codec: &ReadCodec, record: &ScopedRecord) -> Result<DoorCodec, String> {
    let name = &codec.model.name;
    let mut fields = Vec::new();
    for (id, ty) in &record.fields {
        let step = plan_entry(name, id, present(ty))?;
        fields.push(match ty.optional_elem() {
            Some(_) => DoorField::Entry {
                id: id.clone(),
                held: Box::new(step),
            },
            None => step,
        });
    }
    Ok(DoorCodec {
        name: name.clone(),
        form: if takes_profile(codec) {
            DoorForm::Lent
        } else {
            DoorForm::Plain
        },
        record: record.clone(),
        fields,
        arm: None,
        derives: false,
        encode_may_fail: codec.model.encode_may_fail,
    })
}

/// The step of the entry `id` of the CBOR codec `codec`, a present value of
/// which is of the type `ty`.
fn plan_entry(codec: &str, id: &str, ty: &ValueType) -> Result<DoorField, String> {
    let id = id.to_string();
    Ok(match ty {
        ValueType::Scalar(_) => DoorField::Value { id },
        ValueType::Bytes { .. } => DoorField::Bytes { id },
        ValueType::Text { .. } => DoorField::Text { id },
        ValueType::Record { .. } | ValueType::Union { .. } | ValueType::List { .. } => {
            DoorField::Whole { id, ty: ty.clone() }
        }
        ValueType::Regexp { .. }
        | ValueType::Optional { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Inductive { .. }
        | ValueType::JsonObject(_)
        | ValueType::Param { .. } => {
            return Err(format!(
                "the entry '{id}' of the codec '{codec}' is of {ty}, which a door does not cross"
            ))
        }
    })
}

/// The door of the content-line codec `codec`, whose view is `record`
/// (docs/adr/0102, section 4.1): a step per entry the view holds as a field, in
/// the view's order. The encoding derives no entry, and a component holds no
/// variant.
fn plan_lines(codec: &ReadCodec, record: &ScopedRecord) -> Result<DoorCodec, String> {
    let name = &codec.model.name;
    let encode_may_fail = codec.model.encode_may_fail;
    Ok(DoorCodec {
        name: name.clone(),
        form: DoorForm::Lines,
        record: record.clone(),
        fields: record
            .fields
            .iter()
            .map(|(id, ty)| plan_line(name, record, id, ty, encode_may_fail))
            .collect::<Result<_, _>>()?,
        arm: None,
        derives: false,
        encode_may_fail,
    })
}

/// The step of the value `id` of the type `ty` of the content-line codec
/// `codec`, a field of `record`, its view or a line record of it, or, of the
/// type of an element, what each element of the list `id` is.
fn plan_line(
    codec: &str,
    record: &ScopedRecord,
    id: &str,
    ty: &ValueType,
    encode_may_fail: bool,
) -> Result<DoorField, String> {
    let step = |ty: &ValueType| plan_line(codec, record, id, ty, encode_may_fail).map(Box::new);
    let id = id.to_string();
    Ok(match ty {
        ValueType::Scalar(_) => DoorField::Value { id },
        ValueType::Text { .. } => DoorField::Text { id },
        ValueType::Optional { elem } => DoorField::Entry {
            held: step(elem)?,
            id,
        },
        ValueType::List { elem, .. } => DoorField::List {
            held: step(elem)?,
            id,
        },
        ValueType::Record { alias } => {
            let line = record.scope.records.get(alias).ok_or_else(|| {
                format!(
                    "the entry '{id}' of the codec '{codec}' holds '{alias}', which its view \
                     does not name"
                )
            })?;
            // The value of the line stands after its parameters, under the id
            // of the entry whose lines the records are.
            let fields = line
                .fields
                .iter()
                .map(|(field, ty)| {
                    let held = plan_line(codec, line, field, ty, encode_may_fail)?;
                    Ok(if *field == id {
                        DoorField::LineValue {
                            id: field.clone(),
                            many: matches!(ty, ValueType::List { .. }),
                            held: Box::new(held),
                        }
                    } else {
                        held
                    })
                })
                .collect::<Result<_, String>>()?;
            DoorField::Record {
                codec: Box::new(DoorCodec {
                    name: alias.clone(),
                    form: DoorForm::Line {
                        codec: codec.to_string(),
                        entry: id.clone(),
                    },
                    record: line.clone(),
                    fields,
                    arm: None,
                    derives: false,
                    encode_may_fail,
                }),
                id,
            }
        }
        ValueType::Bytes { .. }
        | ValueType::Union { .. }
        | ValueType::Regexp { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Inductive { .. }
        | ValueType::JsonObject(_)
        | ValueType::Param { .. } => {
            return Err(format!(
                "the entry '{id}' of the codec '{codec}' is of {ty}, which a door does not cross"
            ))
        }
    })
}

/// The door of the positional codec `codec`, whose view is `record`, its holder
/// writing the flags `written` of it and the door the tag `tag` into the carrier
/// it names; refused, in words, where it has no form for a field.
fn plan_positional(
    codec: &ReadCodec,
    record: &ScopedRecord,
    written: &[ElementId],
    tag: Option<(String, DoorTag)>,
) -> Result<DoorCodec, String> {
    let name = &codec.model.name;
    if !codec.model.encoding.is_positional() {
        return Err(format!(
            "a positional codec holds the value of the codec '{name}', which is not positional, \
             and a door crosses such a value only as a message of its own"
        ));
    }
    let mut fields = Vec::new();
    for held in held_fields(codec, written).map_err(words)? {
        match held {
            Held::Whole(field) => {
                let ty = record
                    .fields
                    .iter()
                    .find(|(id, _)| *id == field.id)
                    .map(|(_, ty)| ty)
                    .ok_or_else(|| {
                        format!(
                            "the record view of the codec '{name}' holds no field '{}'",
                            field.id
                        )
                    })?;
                fields.push(plan_field(codec, record, field, ty)?);
            }
            Held::Parts { carrier, parts } => {
                if !matches!(
                    carrier.sce_type,
                    SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64
                ) {
                    return Err(format!(
                        "the field '{}' of the codec '{name}' carries flags in a value of no \
                         unsigned integer type",
                        carrier.id
                    ));
                }
                let tag = tag
                    .as_ref()
                    .filter(|(at, _)| *at == carrier.id)
                    .map(|(_, tag)| tag.clone());
                fields.push(DoorField::Flags {
                    id: carrier.id.clone(),
                    carrier: carrier.sce_type.clone(),
                    parts,
                    tag,
                });
            }
        }
    }
    let arm = match &codec.model.variant {
        Some(variant) => {
            let ty = record
                .fields
                .iter()
                .find(|(id, _)| id == ARM_FIELD)
                .map(|(_, ty)| ty)
                .ok_or_else(|| {
                    format!("the record view of the codec '{name}' holds no '{ARM_FIELD}'")
                })?;
            Some(plan_arm(codec, variant, record, ty)?)
        }
        None => None,
    };
    let derives = codec
        .model
        .fields
        .iter()
        .any(|field| !fields.iter().any(|held| held.id() == field.id));
    Ok(DoorCodec {
        name: name.clone(),
        form: if takes_profile(codec) {
            DoorForm::Held
        } else {
            DoorForm::Plain
        },
        record: record.clone(),
        fields,
        arm,
        derives,
        encode_may_fail: codec.model.encode_may_fail,
    })
}

/// The step of `field` of `codec`, whose view `record` holds it as `ty`.
fn plan_field(
    codec: &ReadCodec,
    record: &ScopedRecord,
    field: &CodecField,
    ty: &ValueType,
) -> Result<DoorField, String> {
    let name = &codec.model.name;
    let id = &field.id;
    let refused = |why: &str| format!("the field '{id}' of the codec '{name}' {why}");
    let nested = |alias: &str, body: Option<&str>| -> Result<Box<DoorCodec>, String> {
        let body = body.unwrap_or_default();
        let held = read_codec(&codec.dir, &codec.imports, body).ok_or_else(|| {
            refused(&format!(
                "holds the codec '{body}', which could not be read"
            ))
        })?;
        let view =
            record.scope.records.get(alias).ok_or_else(|| {
                refused(&format!("holds '{alias}', which its view does not name"))
            })?;
        let written = chain_written(field, &held.model);
        plan_positional(&held, view, &written, None).map(Box::new)
    };
    let held = match ty {
        ValueType::Optional { elem } => elem.as_ref(),
        other => other,
    };
    let id = id.clone();
    let step = match held {
        ValueType::Scalar(_) => DoorField::Value { id: id.clone() },
        ValueType::Bytes { .. } => DoorField::Bytes { id: id.clone() },
        ValueType::Text { .. } => DoorField::Text { id: id.clone() },
        ValueType::Record { alias } => DoorField::Record {
            id: id.clone(),
            codec: nested(alias, field.embed_body_alias.as_deref())?,
        },
        ValueType::List { elem, .. } => {
            let ValueType::Record { alias } = elem.as_ref() else {
                return Err(refused("is a list of no codec's entries"));
            };
            let body = match &field.bit_size {
                BitSize::Repeat { .. } => field.repeat_body_alias.as_deref(),
                BitSize::TlvChain { .. } => field.tlv_chain_body_alias.as_deref(),
                _ => return Err(refused("is a list read by neither a repeat nor a chain")),
            };
            DoorField::Records {
                id: id.clone(),
                codec: nested(alias, body)?,
            }
        }
        other => {
            return Err(refused(&format!(
                "is of {other}, which a door does not cross"
            )))
        }
    };
    Ok(match ty {
        ValueType::Optional { .. } => DoorField::Optional {
            id,
            held: Box::new(step),
        },
        _ => step,
    })
}

/// The tag the door writes into the carrier of the body of an arm of
/// `variant` that `written` names, the flag the variant reads its tag from
/// in the arm's first byte ([`peek_written`]), as `value`. None for a
/// variant that reads its tag from no such byte.
fn peek_tag(
    variant: &CodecVariant,
    written: &[ElementId],
    value: DoorTagValue,
) -> Option<(String, DoorTag)> {
    let peek = variant.peek_byte.as_ref()?;
    let flag = variant.tag_flag.as_deref()?;
    let tag = peek.flags.iter().find(|f| f.name == flag)?;
    written.iter().find_map(|id| match id {
        ElementId::Flag { field, .. } => Some((
            field.clone(),
            DoorTag {
                bit: tag.bit,
                width: tag.width,
                value: value.clone(),
            },
        )),
        ElementId::Field(_) | ElementId::Variant => None,
    })
}

/// The step of the variant of `codec`, held in its view `record` as `arm` of
/// the type `ty`.
fn plan_arm(
    codec: &ReadCodec,
    variant: &CodecVariant,
    record: &ScopedRecord,
    ty: &ValueType,
) -> Result<DoorArm, String> {
    let name = &codec.model.name;
    if let Some(arm) = variant
        .arms
        .iter()
        .chain(variant.default_arm.iter())
        .find(|arm| arm.feature.is_some() || arm.crosses)
    {
        return Err(format!(
            "the arm '{}' of the codec '{name}' is built under a feature, and a door crosses \
             the arms every build holds",
            arm.body_alias
        ));
    }
    let union: &ScopedUnion = match ty {
        ValueType::Union { alias } => record.scope.unions.get(alias),
        _ => None,
    }
    .ok_or_else(|| format!("the record view of the codec '{name}' holds no union of its arms"))?;
    let body_of = |alias: &str| {
        read_codec(&codec.dir, &codec.imports, alias).ok_or_else(|| {
            format!(
                "an arm of the codec '{name}' holds the codec '{alias}', which could not be read"
            )
        })
    };
    let case_record = |variant_name: &str| -> Result<Option<&ScopedRecord>, String> {
        let case = union
            .cases
            .iter()
            .find(|case| case.variant.name == variant_name)
            .ok_or_else(|| {
                format!("the union of the arms of the codec '{name}' has no case '{variant_name}'")
            })?;
        case.record
            .as_ref()
            .map(|alias| {
                union.scope.records.get(alias).ok_or_else(|| {
                    format!("the case '{variant_name}' of the arms of '{name}' names no record")
                })
            })
            .transpose()
    };
    let mut cases = Vec::new();
    for arm in &variant.arms {
        let body = body_of(&arm.body_alias)?;
        let written = peek_written(variant, &body, name, &arm.body_alias).map_err(words)?;
        let tag = peek_tag(variant, &written, DoorTagValue::Arm(arm.value));
        let planned = match case_record(&arm.body_alias)? {
            Some(view) => Some(Box::new(plan_positional(&body, view, &written, tag)?)),
            None if tag.is_some() && !tag_is_fixed(&body.model.fields, &written) => {
                return Err(format!(
                    "the arm '{}' of the codec '{name}' holds no field its view says, and the \
                     tag the variant reads from its first byte is no fixed flag of it, which \
                     the door would write through a value of its view",
                    arm.body_alias
                ))
            }
            None => None,
        };
        cases.push(DoorCase {
            alias: arm.body_alias.clone(),
            body: planned,
        });
    }
    let other = match &variant.default_arm {
        Some(default) => {
            let (tag, _) = other_tag(&codec.model, variant).ok_or_else(|| {
                format!("the catch-all arm of the codec '{name}' holds its tag by no field")
            })?;
            let other = case_record(OTHER_ARM)?.ok_or_else(|| {
                format!("the catch-all arm of the codec '{name}' holds no record")
            })?;
            let body = body_of(&default.body_alias)?;
            let written = peek_written(variant, &body, name, &default.body_alias).map_err(words)?;
            let written_tag = peek_tag(variant, &written, DoorTagValue::Held(tag.clone()));
            let mut body_record = other.clone();
            body_record.fields.retain(|(id, _)| *id != tag);
            Some(DoorOther {
                record: other.clone(),
                tag,
                body: Box::new(plan_positional(&body, &body_record, &written, written_tag)?),
                dispatched: default_dispatch_held(codec),
            })
        }
        None => None,
    };
    Ok(DoorArm {
        union: union.clone(),
        cases,
        other,
    })
}

/// Whether the body of the catch-all arm of the variant of `codec` reads its
/// own arm by bits inside the variant's tag: the flag its import's
/// `<sce:variant-dispatch>` names lies inside the tag
/// ([`TagPartition::dispatch_bits`], `DispatchBits::Held`).
fn default_dispatch_held(codec: &ReadCodec) -> bool {
    let Some(partition) = TagPartition::of(&codec.model) else {
        return false;
    };
    let uses = body_uses(&codec.model, &|alias| {
        codec
            .imports
            .iter()
            .find(|import| import.alias == alias)
            .and_then(|import| import.embed_dispatch.as_ref())
            .map(|dispatch| dispatch.flag_source.clone())
    });
    uses.into_iter()
        .filter(|used| used.site == UseSite::Default)
        .filter_map(|used| used.dispatch)
        .any(|(carrier, flag)| {
            codec
                .model
                .fields
                .iter()
                .find(|field| field.id == carrier)
                .and_then(|field| field.flags.iter().find(|held| held.name == flag))
                .and_then(|flag| partition.dispatch_bits(&UseSite::Default, &carrier, flag))
                == Some(DispatchBits::Held)
        })
}

/// Whether the flag `written` names among `fields` is fixed (`fixed`), so
/// the encode writes it whatever the value holds.
fn tag_is_fixed(fields: &[CodecField], written: &[ElementId]) -> bool {
    written.iter().all(|id| match id {
        ElementId::Flag { field, flag } => fields
            .iter()
            .filter(|carrier| carrier.id == *field)
            .flat_map(|carrier| carrier.flags.iter())
            .any(|f| f.name == *flag && f.fixed.is_some()),
        ElementId::Field(_) | ElementId::Variant => false,
    })
}
