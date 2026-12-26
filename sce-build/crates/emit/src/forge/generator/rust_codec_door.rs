// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The codec door of a Rust test configuration (docs/adr/0102, section 2.2), as
//! its unit declares it: for each codec message type a system port carries, the
//! decode of its octets, by the codec's own generated decode, into the value of
//! its record view, and the encode of a value of the view, by the codec's own
//! generated encode, into its octets; and the conversion between the two
//! values, a function each way per codec, which walks the plan every backend
//! shares ([`crate::forge::codec_door`]).
//!
//! The codec's value is held at the forge runtime's default storage profile
//! (`DefaultStorage`), which holds every byte string, text and list it reads,
//! and the view's in the configuration's (`SceStorage`). A codec whose decode
//! lends them from the octets, a CBOR codec's, is held in the owned form that
//! decode's value is copied into; what its map holds of a record, a union or a
//! list is held in the value by either, in the configuration's storage. A
//! content-line codec's value and each line record of it are held in the
//! profile's own containers, with no bound in their type. A conversion that
//! meets a list, a text or a byte string outside the other side's bounds
//! answers `None`, which the door refuses as the codec's own decode or encode
//! refuses (docs/adr/0102, section 2.3 and the amendment of 2026-12-26).
//!
//! A codec is named by the module of its unit as the import identity resolves it
//! (docs/adr/0174, as amended 2026-12-22): its sibling, or the path the build names
//! for it, which the configuration's unit holds to the digest of the document it
//! was generated against, as it holds every unit it names by its path.

use std::collections::BTreeSet;

use super::*;
use crate::forge::codec_door::{DoorArm, DoorCodec, DoorField, DoorForm, DoorTag, DoorTagValue};
use crate::forge::codec_roles::Sayer;
use crate::forge::composed_lowering::rust_case_ident;
use crate::forge::model::SceType;
use crate::forge::record_view::{bits_mask, bits_type, FlagPart};
use crate::forge::schema_unit_type::{rust_record_type, rust_union_type};
use crate::forge::value_type::ValueType;

/// The storage profile the door holds a codec's value at.
const STORAGE: &str = "::sce_forge_runtime::codec::DefaultStorage";

/// The module of the unit that declares the value of `codec`, the codec's own or,
/// for a line record, its codec's: its sibling (`super::<snake>`), or the path the
/// build names for it under `options` (docs/adr/0174, D1).
fn module(codec: &DoorCodec, options: &crate::ForgeCompileOptions) -> String {
    let unit = match &codec.form {
        DoorForm::Line { codec, .. } => codec,
        DoorForm::Plain | DoorForm::Held | DoorForm::Lent | DoorForm::Lines => &codec.name,
    };
    crate::forge::schema_unit_type::rust_unit_module(unit, options)
}

/// The name that unit declares the value of `codec` under.
fn struct_name(codec: &DoorCodec) -> String {
    match &codec.form {
        DoorForm::Line { codec, entry } => format!(
            "{}{}Line",
            filters::to_pascal_case(codec.clone()),
            filters::to_pascal_case(entry.clone())
        ),
        DoorForm::Plain | DoorForm::Held | DoorForm::Lent | DoorForm::Lines => {
            filters::to_pascal_case(codec.name.clone())
        }
    }
}

/// The type of a value of `codec` the door holds: its owned form at the
/// default profile, the lines of a component or one of them at that profile, or
/// the plain struct of a codec that takes no profile.
fn codec_type(codec: &DoorCodec, options: &crate::ForgeCompileOptions) -> String {
    let held = format!("{}::{}", module(codec, options), struct_name(codec));
    match codec.form {
        DoorForm::Plain => held,
        DoorForm::Held | DoorForm::Lent => format!("{held}Owned<{STORAGE}>"),
        DoorForm::Lines | DoorForm::Line { .. } => format!("{held}In<{STORAGE}>"),
    }
}

/// The struct a value of `codec` is written with: the one its unit declares, of
/// which the owned form of a positional codec is an alias, or the owned form of
/// a codec whose own value lends.
fn codec_constructor(codec: &DoorCodec, options: &crate::ForgeCompileOptions) -> String {
    let held = format!("{}::{}", module(codec, options), struct_name(codec));
    match codec.form {
        DoorForm::Plain => held,
        DoorForm::Lent => format!("{held}Owned"),
        DoorForm::Held => format!("{held}In"),
        // The type of a text or a list is the profile's answer for its tag, so
        // the struct names the profile.
        DoorForm::Lines | DoorForm::Line { .. } => format!("{held}In::<{STORAGE}>"),
    }
}

/// Whether the texts and lists of `codec` are held in the containers of the
/// profile, with no bound in their type ([`DoorForm::Lines`]).
fn holds_lines(codec: &DoorCodec) -> bool {
    match codec.form {
        DoorForm::Lines | DoorForm::Line { .. } => true,
        DoorForm::Plain | DoorForm::Held | DoorForm::Lent => false,
    }
}

/// The identifier the field `id` has in the value of a codec and in the value
/// of its record view, which both name by one rule on Rust
/// ([`event_schema_field_ident`], [`LangCtx::codec_field_id`]).
fn member(id: &str) -> String {
    event_schema_field_ident(id, crate::generator::Language::Rust)
}

/// The enum of the arms of the variant of `codec`.
fn variant_enum(codec: &DoorCodec, options: &crate::ForgeCompileOptions) -> String {
    let held = format!("{}::{}Variant", module(codec, options), struct_name(codec));
    match codec.form {
        DoorForm::Plain => held,
        DoorForm::Held | DoorForm::Lent | DoorForm::Lines | DoorForm::Line { .. } => {
            format!("{held}In")
        }
    }
}

/// The function that converts a value of `codec` into its record view.
fn view_fn(codec: &DoorCodec) -> String {
    format!("view_of_{}", filters::to_snake_case(codec.name.clone()))
}

/// The function that converts a value of the record view of `codec` into a
/// value of it.
fn codec_fn(codec: &DoorCodec) -> String {
    format!("codec_of_{}", filters::to_snake_case(codec.name.clone()))
}

/// The codecs `codec` holds a value of through a conversion of their own:
/// each field's, and each arm's body. The body of the catch-all arm is
/// written in place, as the record of the case `other` holds it beside its
/// tag, so it is none of them, and the codecs it holds are.
fn held(codec: &DoorCodec) -> Vec<&DoorCodec> {
    let mut codecs: Vec<&DoorCodec> = field_codecs(codec).collect();
    if let Some(arm) = &codec.arm {
        codecs.extend(arm.cases.iter().filter_map(|case| case.body.as_deref()));
        if let Some(other) = &arm.other {
            codecs.extend(held(&other.body));
        }
    }
    codecs
}

/// The codecs the fields of `codec` hold a value of.
fn field_codecs(codec: &DoorCodec) -> impl Iterator<Item = &DoorCodec> {
    codec.fields.iter().filter_map(held_codec)
}

/// The codec `field` holds a value of, where it holds one.
fn held_codec(field: &DoorField) -> Option<&DoorCodec> {
    match field {
        DoorField::Record { codec, .. } | DoorField::Records { codec, .. } => Some(codec.as_ref()),
        DoorField::Optional { held, .. }
        | DoorField::Entry { held, .. }
        | DoorField::List { held, .. }
        | DoorField::LineValue { held, .. } => held_codec(held),
        DoorField::Value { .. }
        | DoorField::Bytes { .. }
        | DoorField::Text { .. }
        | DoorField::Whole { .. }
        | DoorField::Flags { .. } => None,
    }
}

/// Whether the conversion of a value of the view of `codec` writes a flag the
/// view holds only where nothing else in the value says it
/// ([`FlagPart::sayers`]): one of the codec's own, or of the body of its
/// catch-all arm, which is written in place.
fn holds_unsaid(codec: &DoorCodec) -> bool {
    codec.fields.iter().any(|field| match field {
        DoorField::Flags { parts, .. } => parts.iter().any(|part| !part.sayers.is_empty()),
        DoorField::Value { .. }
        | DoorField::Bytes { .. }
        | DoorField::Text { .. }
        | DoorField::Record { .. }
        | DoorField::Records { .. }
        | DoorField::List { .. }
        | DoorField::LineValue { .. }
        | DoorField::Entry { .. }
        | DoorField::Whole { .. }
        | DoorField::Optional { .. } => false,
    }) || codec
        .arm
        .as_ref()
        .and_then(|arm| arm.other.as_ref())
        .is_some_and(|other| holds_unsaid(&other.body))
}

/// Whether [`holds_unsaid`] is so of `codec` or of a codec it holds.
fn reaches_unsaid(codec: &DoorCodec) -> bool {
    holds_unsaid(codec) || held(codec).into_iter().any(reaches_unsaid)
}

/// The Rust type of a value of the unsigned integer type `ty`.
fn uint(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "u8",
        SceType::Uint16 => "u16",
        SceType::Uint32 => "u32",
        _ => "u64",
    }
}

/// The bits of a value of the unsigned integer type `ty`.
fn uint_bits(ty: &SceType) -> u32 {
    match ty {
        SceType::Uint8 => 8,
        SceType::Uint16 => 16,
        SceType::Uint32 => 32,
        _ => 64,
    }
}

/// Whether the step `field` crosses a value as it is, its two sides of one type.
fn crosses_as_it_is(field: &DoorField) -> bool {
    match field {
        DoorField::Value { .. } | DoorField::Whole { .. } => true,
        DoorField::LineValue { held, .. } => crosses_as_it_is(held),
        DoorField::Bytes { .. }
        | DoorField::Text { .. }
        | DoorField::Record { .. }
        | DoorField::Records { .. }
        | DoorField::List { .. }
        | DoorField::Optional { .. }
        | DoorField::Entry { .. }
        | DoorField::Flags { .. } => false,
    }
}

/// The value at `from` of the type `ty`, which `codec` and its record view hold
/// whole: copied where its type is `Copy`, as the payload of a record of plain
/// data is ([`rust_event_schema_payload_derives`]), and cloned otherwise.
fn whole(codec: &DoorCodec, ty: &ValueType, from: &str) -> String {
    let copied = match ty {
        ValueType::Record { alias } => codec.record.scope.records.get(alias).is_some_and(|held| {
            rust_event_schema_payload_derives(held.fields.iter().map(|(_, ty)| ty)).is_copy()
        }),
        _ => false,
    };
    if copied {
        from.to_string()
    } else {
        format!("{from}.clone()")
    }
}

/// The value a scalar field holds, read from `from`, or, `by_ref`, from the
/// reference to it `from` is.
fn scalar(from: &str, by_ref: bool) -> String {
    if by_ref {
        format!("*{from}")
    } else {
        from.to_string()
    }
}

/// The value at `from` of an entry the octets may not hold, which both sides hold as
/// an `Option`: `cross` of the option itself where the value it holds, of the
/// step `held`, crosses as it is, and otherwise `cross` of a reference to that
/// value (`true`) where there is one.
fn entry(held: &DoorField, from: &str, cross: impl Fn(&str, bool) -> String) -> String {
    if crosses_as_it_is(held) {
        cross(from, false)
    } else {
        format!(
            "match &{from} {{ Some(held) => Some({}), None => None }}",
            cross("held", true)
        )
    }
}

/// The value of the view the field `field` of the value of `codec` holds, read
/// from `from`: the field itself, or, `by_ref`, a reference to the value an
/// optional field holds. A carrier of flags is read by its parts
/// ([`view_fields`]).
fn view_value(codec: &DoorCodec, field: &DoorField, from: &str, by_ref: bool) -> String {
    let borrowed = if by_ref {
        from.to_string()
    } else {
        format!("&{from}")
    };
    match field {
        DoorField::Value { .. } => scalar(from, by_ref),
        DoorField::Flags { .. } => from.to_string(),
        DoorField::Whole { ty, .. } => whole(codec, ty, from),
        DoorField::Bytes { .. } => format!(
            "::sce_forge_runtime::portable::BoundedList::from_slice({from}.as_slice()).ok()?"
        ),
        DoorField::Text { .. } if holds_lines(codec) => format!(
            "::sce_forge_runtime::portable::SceString::from_text(::sce_forge_runtime::codec::HeldStr::held_str({borrowed})).ok()?"
        ),
        DoorField::Text { .. } => {
            format!("::sce_forge_runtime::portable::SceString::from_text({from}.as_str()).ok()?")
        }
        DoorField::Record { codec: held, .. } => format!("{}({borrowed})?", view_fn(held)),
        DoorField::Records { codec: held, .. } => format!(
            "::sce_forge_runtime::portable::BoundedList::try_from_iter({from}.as_slice().iter().map({}).collect::<Option<Vec<_>>>()?).ok()?",
            view_fn(held)
        ),
        DoorField::List { held, .. } => format!(
            "{{ let mut list = ::sce_forge_runtime::portable::BoundedList::new(); \
             for held in ::sce_forge_runtime::codec::SceList::as_slice({borrowed}) {{ list.push({}).ok()?; }} list }}",
            view_value(codec, held, "held", true)
        ),
        DoorField::LineValue { held, .. } => view_value(codec, held, from, by_ref),
        DoorField::Optional { held, .. } => match held.as_ref() {
            DoorField::Value { .. } => format!("{from}.as_option().copied()"),
            held => format!(
                "match {from}.as_option() {{ Some(held) => Some({}), None => None }}",
                view_value(codec, held, "held", true)
            ),
        },
        DoorField::Entry { held, .. } => entry(held, from, |from, by_ref| {
            view_value(codec, held, from, by_ref)
        }),
    }
}

/// The value of the part `part` of the carrier `from` of the unsigned
/// integer type `carrier`: a `bool` of one bit, its bits shifted down and
/// masked otherwise.
fn part_read(carrier: &SceType, part: &FlagPart, from: &str) -> String {
    if part.width == 1 {
        return format!("({from} & {:#x}) != 0", 1u64 << part.bit);
    }
    let shifted = match part.bit {
        0 => from.to_string(),
        bit => format!("{from} >> {bit}"),
    };
    let masked = match (part.bit + part.width >= uint_bits(carrier), part.bit) {
        (true, _) => shifted,
        (false, 0) => format!("{shifted} & {:#x}", bits_mask(part.width)),
        (false, _) => format!("({shifted}) & {:#x}", bits_mask(part.width)),
    };
    let held = bits_type(part.width);
    if uint(&held) == uint(carrier) {
        masked
    } else {
        format!("({masked}) as {}", uint(&held))
    }
}

/// Which of the two values a door converts between `place` holds.
#[derive(Clone, Copy)]
enum Place {
    /// A value of the codec.
    Codec,
    /// A value of its record view.
    View,
}

/// Whether the value at `place`, of `codec` or of its view as `of` says, holds
/// a part that says a flag, one of `sayers` ([`FlagPart::sayers`]).
fn says(
    codec: &DoorCodec,
    sayers: &[Sayer],
    place: &str,
    of: Place,
    options: &crate::ForgeCompileOptions,
) -> String {
    let arm_held = |alias: Option<&str>| match (of, &codec.arm) {
        (Place::View, Some(arm)) => format!(
            "matches!({place}.{}, {}::{} {{ .. }})",
            crate::forge::record_view::ARM_FIELD,
            rust_union_type(&arm.union, options),
            rust_case_ident(alias.unwrap_or(crate::forge::record_view::OTHER_ARM)),
        ),
        (Place::Codec, Some(_)) => format!(
            "matches!({place}.body, {}::{} {{ .. }})",
            variant_enum(codec, options),
            variant_arm_name(alias)
        ),
        (_, None) => unreachable!("an arm says a flag of a codec that has a variant"),
    };
    sayers
        .iter()
        .map(|sayer| match (sayer, of) {
            (Sayer::Field(id), Place::View) => format!("{place}.{}.is_some()", member(id)),
            (Sayer::Field(id), Place::Codec) => {
                format!("{place}.{}.as_option().is_some()", member(id))
            }
            (Sayer::Arm(alias), _) => arm_held(Some(alias)),
            (Sayer::DefaultArm, _) => arm_held(None),
        })
        .collect::<Vec<_>>()
        .join(" || ")
}

/// The fields of the view `field` of the value of `codec` at `place` is: the
/// field of the same id, or each part of a carrier of flags, one that parts of
/// the value may say held where none of them is there.
fn view_fields(
    codec: &DoorCodec,
    field: &DoorField,
    place: &str,
    options: &crate::ForgeCompileOptions,
) -> Vec<String> {
    let id = member(field.id());
    let from = format!("{place}.{}", member(field.codec_id()));
    match field {
        DoorField::Flags { carrier, parts, .. } => parts
            .iter()
            .map(|part| {
                let read = part_read(carrier, part, &from);
                if part.sayers.is_empty() {
                    return format!("{}: {read}", member(&part.id));
                }
                format!(
                    "{}: if {} {{ None }} else {{ Some({read}) }}",
                    member(&part.id),
                    says(codec, &part.sayers, place, Place::Codec, options)
                )
            })
            .collect(),
        _ => vec![format!("{id}: {}", view_value(codec, field, &from, false))],
    }
}

/// The value of the field `field` of a value of `codec`, written from the view
/// at `place`, its field read from `from`: the field itself, or, `by_ref`,
/// a reference to the value an optional field holds.
fn codec_value(
    codec: &DoorCodec,
    field: &DoorField,
    place: &str,
    from: &str,
    by_ref: bool,
    options: &crate::ForgeCompileOptions,
) -> String {
    let borrowed = if by_ref {
        from.to_string()
    } else {
        format!("&{from}")
    };
    match field {
        DoorField::Value { .. } => scalar(from, by_ref),
        DoorField::Whole { ty, .. } => whole(codec, ty, from),
        DoorField::Bytes { .. } => {
            format!("::sce_forge_runtime::codec::Bounded::from_slice({from}.as_slice()).ok()?")
        }
        DoorField::Text { .. } if holds_lines(codec) => {
            format!("::sce_forge_runtime::codec::SceStr::from_view({from}.as_str()).ok()?")
        }
        DoorField::Text { .. } => {
            format!("::sce_forge_runtime::codec::Bounded::from_text({from}.as_str()).ok()?")
        }
        DoorField::Record { codec: held, .. } => format!("{}({borrowed})?", codec_fn(held)),
        DoorField::Records { codec: held, .. } => format!(
            "::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::portable::BoundedList::try_from_iter({from}.as_slice().iter().map({}).collect::<Option<Vec<_>>>()?).ok()?)?",
            codec_fn(held)
        ),
        DoorField::List { held, .. } => format!(
            "{{ let mut list = ::sce_forge_runtime::codec::SceList::empty(); \
             for held in {from}.as_slice() {{ ::sce_forge_runtime::codec::SceList::try_push(&mut list, {}).ok()?; }} list }}",
            codec_value(codec, held, place, "held", true, options)
        ),
        DoorField::LineValue { held, .. } => {
            codec_value(codec, held, place, from, by_ref, options)
        }
        DoorField::Optional { held, .. } => match held.as_ref() {
            DoorField::Value { .. } => format!("::sce_forge_runtime::codec::Maybe::from({from})"),
            held => format!(
                "::sce_forge_runtime::codec::Maybe::from(match &{from} {{ Some(held) => Some({}), None => None }})",
                codec_value(codec, held, place, "held", true, options)
            ),
        },
        DoorField::Entry { held, .. } => entry(held, from, |from, by_ref| {
            codec_value(codec, held, place, from, by_ref, options)
        }),
        DoorField::Flags {
            carrier,
            parts,
            tag,
            ..
        } => carrier_write(codec, carrier, parts, tag.as_ref(), place, options),
    }
}

/// A carrier of flags of `codec`, of the unsigned integer type `carrier`,
/// written from the parts `parts` the view at `place` holds and the tag `tag`
/// the door writes, the bits the encoding derives left clear for the codec's
/// encode to write. A part of more than one bit the view holds a value past its
/// bits of answers `None`, which the door refuses; so does a part held beside
/// what says it, and one held by neither.
fn carrier_write(
    codec: &DoorCodec,
    carrier: &SceType,
    parts: &[FlagPart],
    tag: Option<&DoorTag>,
    place: &str,
    options: &crate::ForgeCompileOptions,
) -> String {
    let ty = uint(carrier);
    let mut checks: Vec<String> = Vec::new();
    let mut terms: Vec<(String, u32)> = Vec::new();
    let widened = |from: String, width: u32| {
        let held = if width == 1 {
            "bool"
        } else {
            uint(&bits_type(width))
        };
        rust_widened(&from, held, ty)
    };
    for part in parts {
        let id = member(&part.id);
        let mut from = format!("{place}.{id}");
        if !part.sayers.is_empty() {
            checks.push(format!(
                "let {id} = match ({said}, {from}) {{ (true, None) => {clear}, \
                 (false, Some(held)) => held, _ => return None }};",
                said = says(codec, &part.sayers, place, Place::View, options),
                clear = if part.width == 1 { "false" } else { "0" },
            ));
            from = id;
        }
        if part.width > 1 && part.width < uint_bits(&bits_type(part.width)) {
            checks.push(format!(
                "if {from} > {:#x} {{ return None; }}",
                bits_mask(part.width)
            ));
        }
        terms.push((widened(from, part.width), part.bit));
    }
    match tag {
        Some(DoorTag {
            bit,
            value: DoorTagValue::Arm(value),
            ..
        }) if *value != 0 => terms.push((format!("{:#x}", value << bit), 0)),
        Some(DoorTag {
            bit,
            width,
            value: DoorTagValue::Held(id),
        }) => terms.push((widened(format!("{place}.{}", member(id)), *width), *bit)),
        Some(_) | None => {}
    }
    let shifted = |(term, bit): &(String, u32)| match bit {
        0 => term.clone(),
        bit => format!("{term} << {bit}"),
    };
    let value = match terms.as_slice() {
        [] => "0".to_string(),
        [one] => shifted(one),
        many => many
            .iter()
            .map(|term| match term.1 {
                0 => shifted(term),
                _ => format!("({})", shifted(term)),
            })
            .collect::<Vec<_>>()
            .join(" | "),
    };
    if checks.is_empty() {
        value
    } else {
        // A line for each: two `if`s that follow on one line read as an
        // `else if` whose `else` is missing (clippy::possible_missing_else).
        format!("{{\n{}\n{value}\n}}", checks.join("\n"))
    }
}

/// The field `field` of a value of `codec`, of the view at `place`.
fn codec_field(
    codec: &DoorCodec,
    field: &DoorField,
    place: &str,
    options: &crate::ForgeCompileOptions,
) -> String {
    let from = format!("{place}.{}", member(field.id()));
    format!(
        "{}: {}",
        member(field.codec_id()),
        codec_value(codec, field, place, &from, false, options)
    )
}

/// The fields of the record view of the value of `codec` at `place`: each
/// field's, then the case of its variant's arm, where it has one.
fn view_members(
    codec: &DoorCodec,
    place: &str,
    options: &crate::ForgeCompileOptions,
) -> Vec<String> {
    let mut fields: Vec<String> = codec
        .fields
        .iter()
        .flat_map(|field| view_fields(codec, field, place, options))
        .collect();
    if let Some(arm) = &codec.arm {
        fields.push(format!(
            "{}: {}",
            crate::forge::record_view::ARM_FIELD,
            view_arm(codec, arm, place, options)
        ));
    }
    fields
}

/// The record view of the value of `codec` at `place`, written as its struct.
fn view_literal(codec: &DoorCodec, place: &str, options: &crate::ForgeCompileOptions) -> String {
    format!(
        "{} {{ {} }}",
        rust_record_type(&codec.record, options),
        view_members(codec, place, options).join(", ")
    )
}

/// The case of the union of the arms of `codec` the arm of its value at
/// `place` is.
fn view_arm(
    codec: &DoorCodec,
    arm: &DoorArm,
    place: &str,
    options: &crate::ForgeCompileOptions,
) -> String {
    let union = rust_union_type(&arm.union, options);
    let variants = variant_enum(codec, options);
    let mut arms: Vec<String> = arm
        .cases
        .iter()
        .map(|case| {
            let held = variant_arm_name(Some(&case.alias));
            let ident = rust_case_ident(&case.alias);
            match &case.body {
                Some(body) => format!(
                    "{variants}::{held}(body) => {union}::{ident}({}(body)?)",
                    view_fn(body)
                ),
                None => format!("{variants}::{held}(_) => {union}::{ident}"),
            }
        })
        .collect();
    if let Some(other) = &arm.other {
        let default = variant_arm_name(None);
        let case = rust_case_ident(crate::forge::record_view::OTHER_ARM);
        let record = rust_record_type(&other.record, options);
        // The pair of the tag and a body whose arm its bits name is read
        // through its accessors; a tag beside its body is read in place.
        let (tag, body) = if other.dispatched {
            ("pair.tag()", "pair.body()")
        } else {
            ("tag", "body")
        };
        let held = view_members(&other.body, body, options);
        let pattern = match (other.dispatched, held.is_empty()) {
            (true, _) => format!("{default}(pair)"),
            // A body the record holds no field of is not read.
            (false, true) => format!("{default} {{ tag, body: _ }}"),
            (false, false) => format!("{default} {{ tag, body }}"),
        };
        let mut fields = vec![format!("{}: {tag}.get()", member(&other.tag))];
        fields.extend(held);
        arms.push(format!(
            "{variants}::{pattern} => {union}::{case}({record} {{ {} }})",
            fields.join(", ")
        ));
    }
    format!("match &{place}.body {{ {} }}", arms.join(", "))
}

/// A value of `codec` of its view at `place`, written as its struct: every
/// field the view holds, the arm of its variant, and each field the encoding
/// derives at its default, which the encode writes.
fn codec_literal(codec: &DoorCodec, place: &str, options: &crate::ForgeCompileOptions) -> String {
    let mut fields: Vec<String> = codec
        .fields
        .iter()
        .map(|field| codec_field(codec, field, place, options))
        .collect();
    if let Some(arm) = &codec.arm {
        fields.push(format!("body: {}", codec_arm(codec, arm, place, options)));
    }
    if codec.derives {
        fields.push("..Default::default()".to_string());
    }
    format!(
        "{} {{ {} }}",
        codec_constructor(codec, options),
        fields.join(", ")
    )
}

/// The arm of the variant of `codec` the case of the view at `place` is.
fn codec_arm(
    codec: &DoorCodec,
    arm: &DoorArm,
    place: &str,
    options: &crate::ForgeCompileOptions,
) -> String {
    let union = rust_union_type(&arm.union, options);
    let variants = variant_enum(codec, options);
    let mut arms: Vec<String> = arm
        .cases
        .iter()
        .map(|case| {
            let held = variant_arm_name(Some(&case.alias));
            let ident = rust_case_ident(&case.alias);
            match &case.body {
                Some(body) => format!(
                    "{union}::{ident}(case) => {variants}::{held}({}(case)?)",
                    codec_fn(body)
                ),
                None => format!("{union}::{ident} => {variants}::{held}(Default::default())"),
            }
        })
        .collect();
    if let Some(other) = &arm.other {
        let tag = format!(
            "{}::{}::new(case.{})?",
            module(codec, options),
            super::rust_source::unknown_tag_type(&struct_name(codec)),
            member(&other.tag)
        );
        let body = codec_literal(&other.body, "case", options);
        // A body whose arm the bits of the tag name is held with the tag as
        // one pair, whose constructor refuses a body of another arm.
        let value = if other.dispatched {
            format!(
                "({}::{}::new({tag}, {body})?)",
                module(codec, options),
                super::rust_source::default_arm_type(&struct_name(codec))
            )
        } else {
            format!(" {{ tag: {tag}, body: {body} }}")
        };
        arms.push(format!(
            "{union}::{}(case) => {variants}::{}{value}",
            rust_case_ident(crate::forge::record_view::OTHER_ARM),
            variant_arm_name(None),
        ));
    }
    format!(
        "match &{place}.{} {{ {} }}",
        crate::forge::record_view::ARM_FIELD,
        arms.join(", ")
    )
}

/// The conversion of each value of `codec`, and of every codec it holds, into
/// its record view, each codec once (`written`), appended to `items`.
fn view_items(
    codec: &DoorCodec,
    options: &crate::ForgeCompileOptions,
    written: &mut BTreeSet<String>,
    items: &mut Vec<String>,
) {
    if !written.insert(codec.name.clone()) {
        return;
    }
    for held in held(codec) {
        view_items(held, options, written, items);
    }
    items.push(format!(
        "/// A value of the codec `{name}` as its record view, or `None` where it holds\n\
         /// a list, a text or a byte string outside the view's bounds.\n\
         fn {function}(value: &{codec}) -> Option<{view}> {{\n    Some({literal})\n}}",
        name = codec.name,
        function = view_fn(codec),
        codec = codec_type(codec, options),
        view = rust_record_type(&codec.record, options),
        literal = view_literal(codec, "value", options),
    ));
}

/// The conversion of each value of the record view of `codec`, and of every
/// codec it holds, into a value of the codec, each codec once (`written`),
/// appended to `items`.
fn codec_items(
    codec: &DoorCodec,
    options: &crate::ForgeCompileOptions,
    written: &mut BTreeSet<String>,
    items: &mut Vec<String>,
) {
    if !written.insert(codec.name.clone()) {
        return;
    }
    for held in held(codec) {
        codec_items(held, options, written, items);
    }
    items.push(format!(
        "/// A value of the record view of the codec `{name}` as a value of the codec,\n\
         /// or `None` where it holds a list, a text or a byte string outside the\n\
         /// codec's bounds, or the tag of the catch-all arm of one of the arms.\n\
         {unsaid}fn {function}(view: &{view}) -> Option<{codec}> {{\n    Some({literal})\n}}",
        name = codec.name,
        unsaid = if holds_unsaid(codec) {
            "/// `None` too where it states a flag beside what says it, or states none\n\
             /// where nothing does (docs/adr/0102, amendment of 2026-12-25).\n"
        } else {
            ""
        },
        function = codec_fn(codec),
        codec = codec_type(codec, options),
        view = rust_record_type(&codec.record, options),
        literal = codec_literal(codec, "view", options),
    ));
}

/// A codec message type a system port carries, as its door crosses it: the
/// name of its type in the test log, its door, the event a message of it
/// travels under, whether a port takes it in, which the door decodes, and the
/// options of the configuration's compile, under which each codec is named
/// (docs/adr/0174, as amended 2026-12-22).
pub(super) struct DoorType<'a> {
    pub(super) type_name: String,
    pub(super) door: &'a DoorCodec,
    pub(super) event: String,
    pub(super) decoded: bool,
    pub(super) options: &'a crate::ForgeCompileOptions,
}

/// The octets message type a system port carries (docs/adr/0102, amendment of
/// 2026-12-23): its name, its bound, and whether a port takes it in. Its
/// message is its octets, which the door hands on as they are both ways.
pub(super) struct OctetsType {
    pub(super) type_name: String,
    pub(super) max: u32,
    pub(super) decoded: bool,
}

impl OctetsType {
    /// The Rust type of a message of it: the one a template of `bytes[N]` of
    /// its bound holds.
    pub(super) fn value_type(&self) -> String {
        format!(
            "::sce_forge_runtime::portable::SceBytes<{}, SceStorage>",
            self.max
        )
    }
}

/// What a configuration's unit declares of its codec door: the conversions,
/// the decode and the encode of each codec message type and of each octets
/// message type, and the door's `decode` and `encode`, each a dispatch
/// on the type's name.
pub(super) fn rust_door_items(types: &[DoorType<'_>], octets: &[OctetsType]) -> Vec<String> {
    let mut items = Vec::new();
    let mut viewed = BTreeSet::new();
    let mut encoded = BTreeSet::new();
    for door in types {
        if door.decoded {
            view_items(door.door, door.options, &mut viewed, &mut items);
        }
        codec_items(door.door, door.options, &mut encoded, &mut items);
    }
    let refusal = "::sce_rust_runtime::test::CodecRefusal";
    let message = "::sce_rust_runtime::test::Message";
    for door in types.iter().filter(|door| door.decoded) {
        let type_name = &door.type_name;
        items.push(format!(
            "/// The octets of a message of the codec type `{type_name}`, every one of them\n\
             /// read by the codec's own decode, as a message of its record view, or why\n\
             /// they are none (docs/adr/0102, section 2.2).\n\
             fn decode_{type_name}(octets: &[u8]) -> Result<{message}, {refusal}> {{\n\
             \x20   let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(octets);\n\
             \x20   let value = {decode}\n\
             \x20       .map_err(|error| format!(\"the octets of '{type_name}' do not decode: {{error:?}}\"))?;\n\
             \x20   if cursor.remaining() != 0 {{\n\
             \x20       return Err(format!(\n\
             \x20           \"{{}} octets follow the value of '{type_name}'\",\n\
             \x20           cursor.remaining()\n\
             \x20       ));\n\
             \x20   }}\n\
             \x20   let view = {view_fn}(&value).ok_or_else(|| {{\n\
             \x20       \"the value of '{type_name}' holds more than its record view's bounds\".to_string()\n\
             \x20   }})?;\n\
             \x20   Ok({message}::new({event}, view, {literal}, canonical_{type_name}))\n\
             }}",
            decode = decode_call(door.door, door.options),
            view_fn = view_fn(door.door),
            event = door.event,
            literal = super::rust_test_template::rust_literal(type_name),
        ));
    }
    for door in types {
        let type_name = &door.type_name;
        let encoded = if door.door.encode_may_fail {
            format!(
                "value\n\
                 \x20       .encode_to_vec()\n\
                 \x20       .map_err(|error| format!(\"the value of '{type_name}' does not encode: {{error:?}}\"))"
            )
        } else {
            "Ok(value.encode_to_vec())".to_string()
        };
        items.push(format!(
            "/// The value of a message of the codec type `{type_name}` as its octets, by the\n\
             /// codec's own encode, or why it has none (docs/adr/0102, section 2.2).\n\
             fn encode_{type_name}(message: &{message}) -> Result<Vec<u8>, {refusal}> {{\n\
             \x20   let view = message.value_as::<{view}>().ok_or_else(|| {{\n\
             \x20       \"a message of '{type_name}' holds no value of its record view\".to_string()\n\
             \x20   }})?;\n\
             \x20   let value = {codec_fn}(view).ok_or_else(|| {{\n\
             \x20       \"the value of '{type_name}' is outside its codec's bounds{unsaid}\".to_string()\n\
             \x20   }})?;\n\
             \x20   {encoded}\n\
             }}",
            view = rust_record_type(&door.door.record, door.options),
            codec_fn = codec_fn(door.door),
            unsaid = if reaches_unsaid(door.door) {
                ", or a flag beside what says it, or no flag where nothing does"
            } else {
                ""
            },
        ));
    }
    for held in octets.iter().filter(|held| held.decoded) {
        let type_name = &held.type_name;
        items.push(format!(
            "/// The octets of a message of the octets message type `{type_name}` as the\n\
             /// message, as they are given: no codec reads them, and a frame past the bound\n\
             /// of the type is refused (docs/adr/0102, amendment of 2026-12-23).\n\
             fn decode_{type_name}(octets: &[u8]) -> Result<{message}, {refusal}> {{\n\
             \x20   let value: {value} = ::sce_forge_runtime::portable::SceBytes::from_slice(octets)\n\
             \x20       .map_err(|_| {{\n\
             \x20           format!(\n\
             \x20               \"a frame of {{}} octets is past the {max} '{type_name}' holds\",\n\
             \x20               octets.len()\n\
             \x20           )\n\
             \x20       }})?;\n\
             \x20   Ok({message}::new({literal}, value, {literal}, canonical_{type_name}))\n\
             }}",
            value = held.value_type(),
            max = held.max,
            literal = super::rust_test_template::rust_literal(type_name),
        ));
    }
    for held in octets {
        let type_name = &held.type_name;
        items.push(format!(
            "/// The value of a message of the octets message type `{type_name}` as its octets,\n\
             /// as they are written: no codec encodes it (docs/adr/0102, amendment of\n\
             /// 2026-12-23).\n\
             fn encode_{type_name}(message: &{message}) -> Result<Vec<u8>, {refusal}> {{\n\
             \x20   message\n\
             \x20       .value_as::<{value}>()\n\
             \x20       .map(|value| value.as_slice().to_vec())\n\
             \x20       .ok_or_else(|| \"a message of '{type_name}' holds no octets\".to_string())\n\
             }}",
            value = held.value_type(),
        ));
    }
    items
}

/// The decode of a value of `codec` from `cursor`, in the form the door holds
/// ([`codec_type`]): the codec's own, copied into its owned form where the
/// value it gives lends from the octets.
fn decode_call(codec: &DoorCodec, options: &crate::ForgeCompileOptions) -> String {
    let module = module(codec, options);
    let name = struct_name(codec);
    match codec.form {
        DoorForm::Plain => format!("{module}::{name}::decode(&mut cursor)"),
        DoorForm::Held => format!("{module}::{name}Owned::<{STORAGE}>::decode(&mut cursor)"),
        DoorForm::Lent => format!(
            "{module}::{name}::decode(&mut cursor)\n        \
             .and_then(|value| value.try_into_owned_in::<{STORAGE}>())"
        ),
        DoorForm::Lines | DoorForm::Line { .. } => {
            format!("{module}::{name}In::<{STORAGE}>::decode(&mut cursor)")
        }
    }
}

/// The door's `decode` and `encode`: a dispatch on the name of the type
/// each is asked for, `None` for a type that is no codec type of the
/// configuration and no octets message type it carries. The decode is the
/// runtime's where no port takes a type of either kind in.
pub(super) fn rust_door_dispatch(
    types: &[DoorType<'_>],
    octets: &[OctetsType],
) -> (Option<String>, String) {
    let refusal = "::sce_rust_runtime::test::CodecRefusal";
    let message = "::sce_rust_runtime::test::Message";
    let decoded: Vec<String> = types
        .iter()
        .filter(|door| door.decoded)
        .map(|door| &door.type_name)
        .chain(
            octets
                .iter()
                .filter(|held| held.decoded)
                .map(|held| &held.type_name),
        )
        .map(|type_name| {
            format!(
                "        {} => Some(decode_{type_name}(octets)),",
                super::rust_test_template::rust_literal(type_name),
            )
        })
        .collect();
    let decode = (!decoded.is_empty()).then(|| {
        format!(
            "/// The decode of each codec type and each octets message type the\n\
             /// configuration's system ports take in.\n\
             fn decode_octets(type_name: &str, octets: &[u8]) -> Option<Result<{message}, {refusal}>> {{\n\
             \x20   match type_name {{\n{}\n        _ => None,\n    }}\n}}",
            decoded.join("\n")
        )
    });
    let encoded: Vec<String> = types
        .iter()
        .map(|door| &door.type_name)
        .chain(octets.iter().map(|octets| &octets.type_name))
        .map(|type_name| {
            format!(
                "        {} => Some(encode_{type_name}(message)),",
                super::rust_test_template::rust_literal(type_name),
            )
        })
        .collect();
    let encode = format!(
        "/// The encode of each codec type and each octets message type the\n\
         /// configuration's system ports carry.\n\
         fn encode_message(message: &{message}) -> Option<Result<Vec<u8>, {refusal}>> {{\n\
         \x20   match message.type_name() {{\n{}\n        _ => None,\n    }}\n}}",
        encoded.join("\n")
    );
    (decode, encode)
}
