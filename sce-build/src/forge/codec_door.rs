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
//! fields. A field the encoding derives (a length, a count, the tag of an arm)
//! is held by no view, and the codec's encode writes it from what it holds.
//!
//! What the door has no form for yet is refused by name
//! (`generate/unsupported-feature`) where a configuration's port type names
//! the codec: a codec that is not positional (a CBOR or a content-line codec,
//! whose view the export writes), a field that may be absent, an arm a build
//! compiles under a feature or crosses, and a variant that reads its tag from
//! a part of a byte.

use std::path::Path;

use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::model::{
    BitSize, CodecEncoding, CodecVariant, ForgeImport, ForgeKind, TestPortTypeModel,
};
use crate::forge::record_view::{read_codec, ReadCodec, ARM_FIELD, OTHER_ARM};
use crate::forge::value_type::{ScopedRecord, ScopedUnion, ValueType};

/// A codec as its door crosses it: the codec, the record of its view, the
/// steps from each field of the view to the codec's field of the same id, and
/// its variant's arms.
#[derive(Debug, Clone)]
pub struct DoorCodec {
    /// The codec document's name, which names its unit.
    pub name: String,
    /// Whether the codec's value takes a storage profile (`<Codec>In<S>` on
    /// Rust), which a codec that holds a byte string, a text or a list, or one
    /// that does, does.
    pub generic: bool,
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
}

impl DoorField {
    /// The id of the field, in the view and in the codec.
    pub fn id(&self) -> &str {
        match self {
            DoorField::Value { id }
            | DoorField::Bytes { id }
            | DoorField::Text { id }
            | DoorField::Record { id, .. }
            | DoorField::Records { id, .. } => id,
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
/// of the tag field it holds the tag it read under, and its body's codec,
/// whose fields are the record's after the tag.
#[derive(Debug, Clone)]
pub struct DoorOther {
    pub record: ScopedRecord,
    pub tag: String,
    pub body: Box<DoorCodec>,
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
        let door = plan(&codec, &view.record).map_err(at_the_import)?;
        doors.push((alias.to_string(), door));
    }
    Ok(doors)
}

/// The door of `codec`, whose view is `record`; refused, in words, where it
/// has no form for a field.
fn plan(codec: &ReadCodec, record: &ScopedRecord) -> Result<DoorCodec, String> {
    let name = &codec.model.name;
    if codec.model.encoding != CodecEncoding::Positional {
        return Err(format!(
            "the codec '{name}' is not positional, and a door crosses the value of a positional \
             codec alone"
        ));
    }
    let mut fields = Vec::new();
    let mut arm = None;
    for (id, ty) in &record.fields {
        if id == ARM_FIELD {
            if let Some(variant) = &codec.model.variant {
                arm = Some(plan_arm(codec, variant, record, ty)?);
                continue;
            }
        }
        fields.push(plan_field(codec, record, id, ty)?);
    }
    let held = fields.len() + usize::from(arm.is_some());
    let holds = codec.model.fields.len() + usize::from(codec.model.variant.is_some());
    Ok(DoorCodec {
        name: name.clone(),
        generic: crate::codec_is_borrowed_recursive(
            &codec.model,
            &codec.imports,
            &codec.dir,
            &mut std::collections::HashSet::new(),
        ),
        record: record.clone(),
        fields,
        arm,
        derives: held < holds,
        encode_may_fail: codec.model.encode_may_fail,
    })
}

/// The step of the field `id` of the view `record` of `codec`, of the type
/// `ty`.
fn plan_field(
    codec: &ReadCodec,
    record: &ScopedRecord,
    id: &str,
    ty: &ValueType,
) -> Result<DoorField, String> {
    let name = &codec.model.name;
    let field = codec
        .model
        .fields
        .iter()
        .find(|field| field.id == id)
        .ok_or_else(|| format!("the codec '{name}' holds no field '{id}' its record view names"))?;
    let refused = |why: &str| format!("the field '{id}' of the codec '{name}' {why}");
    if crate::filters::to_snake_case(id.to_string()) != id {
        return Err(refused(
            "is named by no identifier its value and its view's spell alike",
        ));
    }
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
        plan(&held, view).map(Box::new)
    };
    let id = id.to_string();
    match ty {
        ValueType::Scalar(_) => Ok(DoorField::Value { id }),
        ValueType::Bytes { .. } => Ok(DoorField::Bytes { id }),
        ValueType::Text { .. } => Ok(DoorField::Text { id }),
        ValueType::Record { alias } => {
            let codec = nested(alias, field.embed_body_alias.as_deref())?;
            Ok(DoorField::Record { id, codec })
        }
        ValueType::List { elem, .. } => {
            let ValueType::Record { alias } = elem.as_ref() else {
                return Err(refused("is a list of no codec's entries"));
            };
            let body = match &field.bit_size {
                BitSize::Repeat { .. } => field.repeat_body_alias.as_deref(),
                BitSize::TlvChain { .. } => field.tlv_chain_body_alias.as_deref(),
                _ => return Err(refused("is a list read by neither a repeat nor a chain")),
            };
            let codec = nested(alias, body)?;
            Ok(DoorField::Records { id, codec })
        }
        ValueType::Optional { .. } => Err(refused(
            "may be absent, and a door crosses a value whose every field is present",
        )),
        other => Err(refused(&format!(
            "is of {other}, which a door does not cross"
        ))),
    }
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
    if variant.tag_flag.is_some() || !variant.tag_except.is_empty() || variant.peek_byte.is_some() {
        return Err(format!(
            "the variant of the codec '{name}' reads its tag from a part of a byte, and a door \
             crosses a variant whose tag is a whole field"
        ));
    }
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
        let body = match case_record(&arm.body_alias)? {
            None => None,
            Some(view) => Some(Box::new(plan(&body_of(&arm.body_alias)?, view)?)),
        };
        cases.push(DoorCase {
            alias: arm.body_alias.clone(),
            body,
        });
    }
    let other = match (&variant.default_arm, &variant.tag_field) {
        (Some(default), Some(tag)) => {
            let other = case_record(OTHER_ARM)?.ok_or_else(|| {
                format!("the catch-all arm of the codec '{name}' holds no record")
            })?;
            let mut body_record = other.clone();
            body_record.fields.retain(|(id, _)| id != tag);
            Some(DoorOther {
                record: other.clone(),
                tag: tag.clone(),
                body: Box::new(plan(&body_of(&default.body_alias)?, &body_record)?),
            })
        }
        (Some(_), None) => {
            return Err(format!(
                "the codec '{name}' takes the tag of its variant from its caller"
            ))
        }
        (None, _) => None,
    };
    Ok(DoorArm {
        union: union.clone(),
        cases,
        other,
    })
}
