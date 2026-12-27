// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The heads of a generated set's codecs written alike, each shape written by
//! one body (docs/adr/0225, D5).
//!
//! A codec whose writes before its variant's body read its fields alone prints
//! them as a function of their own, `write_envelope` (docs/adr/0126), over the
//! values its fields hold and not the form that holds them. Two codecs whose
//! fields before the variant are one list, of one set of imports, write those
//! fields alike whatever arms their variants hold: the arms are written after
//! the head, by their own codecs. What tells two such heads apart is the
//! codec's name, the default of a flag, the arms, and the name of a field the
//! head reads only as a value, none of which a write of the head reads. A Rust
//! function is never merged with another of equal code by the toolchain in a
//! build that keeps its symbols apart, so a set of such codecs held one copy of
//! the head per codec.
//!
//! The shape is the key of the view reads (`shape_key` of
//! [`crate::forge::shared_view_reads`]) of the codec's head: the model less its
//! variant, its imports less those only an arm names, and each field the head
//! reads only as a value named by its place. The codecs of one key whose heads
//! are printed apart form a group, and each codec of a group the build prints
//! alike writes its head by one body, printed in the set's module of shared
//! bodies ([`crate::forge::shared_bodies`], docs/adr/0225, D6) and named by
//! the digest of its text.

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::body_reads::SetCodec;
use crate::forge::codec_totality::child_alias;
use crate::forge::model::{BitSize, CodecField, CodecModel, ForgeImport, SceType};
use crate::forge::shared_view_reads::shape_value;

/// Whether `field` is one a head reads only as a value: an integer of a fixed
/// width or a ZInt, no carrier of flags, no gate, no length, no body, no fixed
/// value and no feature. Its name is then the name of the head's parameter
/// alone, where no other part of the codec names it (`named_once`).
fn read_as_a_value(field: &CodecField) -> bool {
    let integer = matches!(
        field.sce_type,
        SceType::Uint8
            | SceType::Uint16
            | SceType::Uint32
            | SceType::Uint64
            | SceType::Int8
            | SceType::Int16
            | SceType::Int32
            | SceType::Int64
    );
    integer
        && matches!(field.bit_size, BitSize::Fixed { .. } | BitSize::Vle { .. })
        && field.flags.is_empty()
        && field.present_if.is_none()
        && field.feature.is_none()
        && child_alias(field).is_none()
        && field.embed_length_from.is_none()
        && field.length_arith.is_none()
        && field.fixed.is_none()
        && field.fixed_text.is_empty()
        && field.quantity.is_none()
}

/// How many strings of `value` name the field `id`: the name itself, or a
/// path through it (`id.flag`).
fn names_of(value: &serde_json::Value, id: &str) -> usize {
    match value {
        serde_json::Value::String(text) => usize::from(
            text == id
                || text
                    .strip_prefix(id)
                    .is_some_and(|rest| rest.starts_with('.')),
        ),
        serde_json::Value::Array(items) => items.iter().map(|item| names_of(item, id)).sum(),
        serde_json::Value::Object(members) => {
            members.values().map(|member| names_of(member, id)).sum()
        }
        _ => 0,
    }
}

/// The key of the shape of the head of `codec`, whose imports are `imports`
/// and whose codec imports name the codecs `resolved` by alias
/// (docs/adr/0225, D5): `shape_key` of the codec less its variant and the
/// imports only an arm names, each field read only as a value
/// ([`read_as_a_value`]) that no other part of the codec names renamed by its
/// place. `None` where the codec has no variant, or its head is of a form
/// `shape_key` gives no key.
pub(crate) fn head_shape_key(
    codec: &CodecModel,
    imports: &[ForgeImport],
    resolved: &BTreeMap<String, String>,
) -> Option<String> {
    codec.variant.as_ref()?;
    let mut head = codec.clone();
    head.variant = None;
    // Whether an arm can refuse a value is no fact of the head.
    head.encode_may_fail = false;
    let held: BTreeSet<&str> = codec.fields.iter().filter_map(child_alias).collect();
    let imports: Vec<ForgeImport> = imports
        .iter()
        .filter(|import| held.contains(import.alias.as_str()))
        .cloned()
        .collect();
    let mut value = shape_value(&head, &imports, resolved)?;
    let renamed: Vec<usize> = codec
        .fields
        .iter()
        .enumerate()
        .filter(|(_, field)| read_as_a_value(field) && names_of(&value, &field.id) == 1)
        .map(|(place, _)| place)
        .collect();
    if let Some(fields) = value
        .pointer_mut("/model/fields")
        .and_then(serde_json::Value::as_array_mut)
    {
        for place in renamed {
            if let Some(field) = fields
                .get_mut(place)
                .and_then(serde_json::Value::as_object_mut)
            {
                field.insert("id".into(), format!("#{place}").into());
            }
        }
    }
    Some(value.to_string())
}

/// The groups of the codecs of a set whose heads are written alike, by the
/// digest of their shape's key, each of two codecs or more (docs/adr/0225, D5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetHeadWrites {
    groups: BTreeMap<String, BTreeSet<String>>,
}

impl SetHeadWrites {
    /// The groups of `set`: each codec whose head its Rust generation prints
    /// apart as a body that names nothing of the codec ([`SetCodec::head_apart`])
    /// and whose head has a key ([`head_shape_key`]); a key two codecs or more
    /// have is a group. A set a codec of which bears the name of the module of
    /// shared bodies ([`crate::forge::shared_bodies::MODULE`]) shares no head.
    pub(crate) fn count(set: &[SetCodec<'_>]) -> Self {
        if crate::forge::shared_bodies::names_the_module(set) {
            return Self::default();
        }
        let mut by_key: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for member in set.iter().filter(|member| member.head_apart) {
            if let Some(key) = head_shape_key(member.codec, member.import_decls, member.imports) {
                by_key
                    .entry(crate::forge::shared_bodies::digest(&key))
                    .or_default()
                    .insert(member.codec.name.clone());
            }
        }
        by_key.retain(|_, members| members.len() >= 2);
        Self { groups: by_key }
    }

    /// The codecs of the set whose heads are written alike with `codec`'s,
    /// itself among them, in the order of their names; `None` where no other
    /// codec of the set's is.
    pub(crate) fn group(&self, codec: &str) -> Option<&BTreeSet<String>> {
        self.groups.values().find(|members| members.contains(codec))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A codec named `name` of a header whose identity flag defaults to `mid`,
    /// an identifier named `id` of `id_type` read as a ZInt, a wire expression
    /// and the arms `arms`, each a tag and the import alias of its codec.
    fn codec(
        name: &str,
        mid: u64,
        id: &str,
        id_type: &str,
        arms: &[(u64, &str)],
    ) -> (CodecModel, Vec<ForgeImport>) {
        let imports: String = arms
            .iter()
            .map(|(_, alias)| {
                format!(
                    r#"  <sce:import src="{alias}.scxml" kind="codec" as="{alias}"/>
"#
                )
            })
            .collect();
        let arm_lines: String = arms
            .iter()
            .map(|(tag, alias)| {
                format!(
                    r#"      <sce:arm value="{tag:#04x}" type="{alias}"/>
"#
                )
            })
            .collect();
        let default = arms.first().map_or("put", |(_, alias)| *alias);
        let xml = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="wire.scxml" kind="codec" as="wire"/>
{imports}  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="{mid:#x}"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:field id="{id}" sce:type="{id_type}" sce:byte="1" sce:bit-size="vle"/>
    <sce:embed id="keyexpr" type="wire" sce:byte="2"/>
    <sce:variant tag="peek.mid">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="mid" bit="0" width="5"/>
      </sce:peek-byte>
{arm_lines}      <sce:default type="{default}"/>
    </sce:variant>
  </datamodel>
</scxml>"#
        );
        match crate::forge::parser::parse_forge_with_imports(
            &xml,
            crate::document_source::DocumentLabel::symmetric(name),
        ) {
            Ok(Some(crate::forge::model::ParsedForge {
                document: crate::forge::model::ForgeDocument::Codec(codec),
                imports,
                ..
            })) => (codec, imports),
            other => panic!("{name} is no codec: {other:?}"),
        }
    }

    /// The codecs each alias names: every alias the codecs of the tests
    /// import, by itself.
    fn resolved() -> BTreeMap<String, String> {
        ["wire", "put", "erase", "reply", "fault"]
            .into_iter()
            .map(|alias| (alias.to_string(), alias.to_string()))
            .collect()
    }

    /// Two codecs that differ in their name, a flag's default, the name of the
    /// identifier they read only as a value and their arms have one head key;
    /// one whose identifier is of another width has another, and a codec with
    /// no variant has none.
    #[test]
    fn a_head_is_the_model_less_its_variant_and_the_names_of_its_values() {
        let resolved = resolved();
        let key = |(codec, imports): (CodecModel, Vec<ForgeImport>)| {
            head_shape_key(&codec, &imports, &resolved)
        };
        let request = key(codec(
            "request",
            0x1C,
            "rid",
            "uint32",
            &[(1, "put"), (2, "erase")],
        ));
        let response = key(codec(
            "response",
            0x1B,
            "request_id",
            "uint32",
            &[(4, "reply"), (5, "fault")],
        ));
        let wide = key(codec(
            "wide",
            0x1C,
            "rid",
            "uint64",
            &[(1, "put"), (2, "erase")],
        ));
        assert!(request.is_some());
        assert_eq!(request, response);
        assert_ne!(request, wide);
        let (mut plain, imports) = codec("plain", 0x1C, "rid", "uint32", &[(1, "put")]);
        plain.variant = None;
        assert_eq!(head_shape_key(&plain, &imports, &resolved), None);
    }

    /// The member of a set the codec `of` is, its imports resolved by
    /// `resolved`, its head printed apart.
    fn member<'a>(
        of: &'a (CodecModel, Vec<ForgeImport>),
        resolved: &'a BTreeMap<String, String>,
    ) -> SetCodec<'a> {
        SetCodec {
            codec: &of.0,
            imports: resolved,
            import_decls: &of.1,
            views: true,
            table_refused: None,
            head_apart: true,
            grouped: false,
        }
    }

    /// Two codecs of one head shape are a group of the set; a set a codec of
    /// which bears the name of the module of shared bodies has no room for
    /// that module beside its codecs, and shares no head (docs/adr/0225, D6).
    ///
    /// Turns red where `SetHeadWrites::count` groups the codecs of a set that
    /// names the module.
    #[test]
    fn a_set_that_names_the_module_of_shared_bodies_shares_no_head() {
        let resolved = resolved();
        let request = codec("request", 0x1C, "rid", "uint32", &[(1, "put")]);
        let response = codec("response", 0x1B, "request_id", "uint32", &[(4, "reply")]);
        let writes =
            SetHeadWrites::count(&[member(&request, &resolved), member(&response, &resolved)]);
        assert_eq!(writes.group("request").map(BTreeSet::len), Some(2));
        let named = codec(
            "shared_bodies",
            0x1B,
            "request_id",
            "uint32",
            &[(4, "reply")],
        );
        assert_eq!(
            SetHeadWrites::count(&[member(&request, &resolved), member(&named, &resolved)]),
            SetHeadWrites::default()
        );
    }

    /// A field another part of the codec names keeps its name in the key: a
    /// head that reads it by name is no head of another.
    #[test]
    fn a_field_another_part_names_keeps_its_name() {
        let resolved = resolved();
        let (mut one, imports) = codec("one", 0x1C, "rid", "uint32", &[(1, "put")]);
        let (mut two, _) = codec("two", 0x1C, "other", "uint32", &[(1, "put")]);
        assert_eq!(
            head_shape_key(&one, &imports, &resolved),
            head_shape_key(&two, &imports, &resolved)
        );
        one.fields[1].max_size_limit = Some("rid".to_string());
        two.fields[1].max_size_limit = Some("other".to_string());
        assert_ne!(
            head_shape_key(&one, &imports, &resolved),
            head_shape_key(&two, &imports, &resolved)
        );
    }
}
