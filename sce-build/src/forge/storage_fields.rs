// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a storage profile of a printed Rust codec answers for, field by field
//! (docs/adr/0077), and the attribute of what a build without a feature leaves
//! out.

use crate::forge::model::{CodecEncoding, CodecModel, CodecVariant, SceType};
use crate::forge::type_spelling::rust_build_limit;
use crate::letter_case;

/// The attribute of the decode arm that refuses the tag of an arm compiled
/// under `feature` in a build without it (docs/adr/0072):
/// `#[cfg(not(feature = "<feature>"))]`.
pub fn rust_feature_cfg_off(feature: &str) -> String {
    format!("#[cfg(not(feature = \"{feature}\"))]")
}

/// The identities of a chain's admission a build leaves out, of those it
/// states, `known`, each with the build feature it is known under: each of them
/// known under one, with the attribute of an element a build without the
/// feature has (docs/adr/0199, D3), which the macro `chain_admit_new` prints as
/// what the admission of that build lacks. An admission states every identity in
/// every build, so each has one rank in all of them (docs/adr/0229, D8,
/// amendment of 2026-12-17).
pub(crate) fn rust_identities_left_out<'a>(
    known: impl Iterator<Item = (u64, Option<&'a str>)>,
) -> Vec<serde_json::Value> {
    known
        .filter_map(|(id, feature)| {
            let feature = feature?;
            Some(serde_json::json!({
                "id": format!("{id:#x}"),
                "cfg_off": rust_feature_cfg_off(feature),
            }))
        })
        .collect()
}

/// The id the bytes of a crossed arm are held at by a storage profile, as a
/// field of the codec is (docs/adr/0077 §7).
pub const RUST_CROSSED_FIELD: &str = "crossed_arm";

/// The type a storage profile answers for the variable field `field` of the
/// codec `codec` by (docs/adr/0077 §7). The field's name is in it so that a
/// deployment's file, which is the only other place that names one, reads as
/// the document does.
pub fn rust_storage_tag(codec: &str, field: &str) -> String {
    format!(
        "{}{}Field",
        letter_case::to_pascal_case(codec.to_string()),
        letter_case::to_pascal_case(field.to_string())
    )
}

/// One variable field as the storage macro takes it: its tag, which of the
/// profile's traits answers for it, and what `Inline` holds of it. A field with
/// no capacity, neither bound nor deployment's, has no inline container: `Inline`
/// does not answer for it, so it is held only by a profile whose container
/// grows (docs/adr/0077 §7), and `capacity` is null.
pub(crate) fn rust_storage_field(
    codec: &str,
    field: &str,
    kind: &str,
    capacity: Option<u32>,
) -> serde_json::Value {
    serde_json::json!({
        "id": field,
        "tag": rust_storage_tag(codec, field),
        "kind": kind,
        "capacity": capacity,
    })
}

/// The storage field the bytes of the arms a build crosses are held at, of the
/// codec `m` whose variant crosses one (docs/adr/0072, amendment of
/// 2026-12-15), to `capacity`: a byte string as a field of the codec is,
/// which the value made by default stores its least frame in, so a profile
/// holds it made from bytes of the program's (`HoldsStaticBytes`). `None`
/// for a codec that crosses no arm.
pub fn rust_crossed_storage_field(
    m: &CodecModel,
    capacity: Option<u32>,
) -> Option<serde_json::Value> {
    if !m.variant.as_ref().is_some_and(CodecVariant::crosses_any) {
        return None;
    }
    let mut field = rust_storage_field(&m.name, RUST_CROSSED_FIELD, "Bytes", capacity);
    field["stores_static"] = true.into();
    Some(field)
}

/// The fields of the codec `m` a storage profile answers for, as
/// [`rust_storage_field`] takes them: each field the owned form holds in a
/// container of the profile's, at what `m` says a form that stores it holds
/// (its bound, or a deployment's capacity where `m` has taken one). The tree
/// declares a tag for each, and a deployment's file answers for the same list,
/// so the two cannot name different fields.
pub fn rust_storage_fields(m: &CodecModel) -> Vec<serde_json::Value> {
    if m.encoding == CodecEncoding::Cbor {
        return crate::forge::cbor_codec::rust_storage_fields(m);
    }
    if m.encoding == CodecEncoding::ContentLine {
        return crate::forge::content_line_codec::rust_storage(m).fields;
    }
    // A text a grammar reads holds no value of its own: what it reads is the
    // record of its type, whose storage is that record's (docs/adr/0163, D3).
    if m.encoding == CodecEncoding::Grammar {
        return Vec::new();
    }
    m.fields
        .iter()
        .filter_map(|f| {
            let (kind, capacity) = if f.is_repeat() || f.is_tlv_chain() {
                ("List", f.storage_entries(&m.fields))
            } else if f.is_embed() {
                return None;
            } else {
                match f.sce_type {
                    SceType::String => ("Str", f.storage_bytes(&m.fields)),
                    SceType::Bytes => ("Bytes", f.storage_bytes(&m.fields)),
                    _ => return None,
                }
            };
            let mut entry = rust_storage_field(&m.name, &f.id, kind, capacity);
            // docs/adr/0222: a field whose bound the build fixes, given no
            // capacity, is held at that bound, the constant the crate supplies.
            if let (None, Some(limit)) = (capacity, f.bound_at_build()) {
                entry["capacity"] = rust_build_limit(limit).into();
            }
            Some(entry)
        })
        .collect()
}
