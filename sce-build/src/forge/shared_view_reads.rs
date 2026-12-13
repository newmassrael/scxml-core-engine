// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The views of a generated set that are read alike, each shape read by one
//! body (docs/adr/0225, D4).
//!
//! Two codecs of one field list, one set of imports and one way of reading
//! each import read a frame alike: the same reads in the same order, the same
//! refusals, the same chains scanned by the same table. What tells them apart is
//! their name, the default a value is written with (a flag's `value`), the
//! source line and the test vectors, none of which a read reads, and the site
//! each chain's entries are shown to a hook at, which names the codec. A Rust
//! function is never merged with another of equal code by the toolchain in a
//! build that keeps its symbols apart, so a set of such codecs held one copy of
//! the read per codec.
//!
//! The shape is a fact of the set, counted once beside the bodies it reads
//! twice (docs/adr/0137): each codec's model and imports, less what no read
//! reads, is its key, and the codecs of one key are a group. Each codec of a
//! group that is printed alike (no hot body, no table, the same field forms) is
//! read by the body of the group's first codec by name, the site of each chain
//! handed as a value as the scan's table is (docs/adr/0225, D3). The body's name
//! is the digest of its text, so a codec that would read otherwise calls a
//! function that does not exist and fails to compile, never reads by another's
//! body.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest as _, Sha256};

use crate::forge::body_reads::SetCodec;
use crate::forge::model::{BitSize, CodecModel, ForgeImport, SceType};
use crate::forge::shared_admissions::reads_a_body_by_a_set;
use crate::forge::shared_scans::SetScans;

/// The first 64 bits of the SHA-256 of `text`, in upper-case hexadecimal: the
/// name of a body by its text (the template's `shape_digest` filter).
pub(crate) fn shape_digest(text: String) -> String {
    use std::fmt::Write as _;
    let mut hex = String::with_capacity(16);
    for byte in Sha256::digest(text.as_bytes()).iter().take(8) {
        let _ = write!(hex, "{byte:02X}");
    }
    hex
}

/// The key of the shape of `codec`, whose imports are `imports` and whose
/// codec imports name the codecs `resolved` by alias: the model and the
/// imports as one text, less what no read of the view reads (the codec's name,
/// its source line, its test vectors and the default of each flag), each import
/// by the codec it names in place of its path. `None` where the codec is of a
/// form whose read names its own codec beyond its chains' sites: a variant, a
/// grammar, a CBOR map, a content line, an admission set, a repeat or an
/// enumerated field.
pub(crate) fn shape_key(
    codec: &CodecModel,
    imports: &[ForgeImport],
    resolved: &BTreeMap<String, String>,
) -> Option<String> {
    shape_value(codec, imports, resolved).map(|value| value.to_string())
}

/// [`shape_key`] as the value its text is written from: `{ "model", "imports" }`,
/// which a key of a part of the codec reads further (docs/adr/0225, D5).
pub(crate) fn shape_value(
    codec: &CodecModel,
    imports: &[ForgeImport],
    resolved: &BTreeMap<String, String>,
) -> Option<serde_json::Value> {
    let read_alike = codec.variant.is_none()
        && codec.grammar.is_none()
        && codec.cbor_entries.is_empty()
        && codec.content_line.is_none()
        && codec.encoding.is_positional()
        && codec.admission_sets.is_empty()
        && codec.fields.iter().all(|field| {
            !matches!(field.bit_size, BitSize::Repeat { .. })
                && !matches!(field.sce_type, SceType::Enum(_))
        });
    if !read_alike {
        return None;
    }
    let mut model = serde_json::to_value(codec).ok()?;
    let object = model.as_object_mut()?;
    for part in ["name", "source_location", "test_vectors"] {
        object.remove(part);
    }
    if let Some(fields) = object
        .get_mut("fields")
        .and_then(serde_json::Value::as_array_mut)
    {
        for (field, declared) in fields.iter_mut().zip(&codec.fields) {
            let Some(field) = field.as_object_mut() else {
                continue;
            };
            // The capacity a deployment gives a field is no part of the
            // serialized model, and a type of the view may hold it.
            field.insert("capacity".into(), declared.capacity.into());
            if let Some(flags) = field
                .get_mut("flags")
                .and_then(serde_json::Value::as_array_mut)
            {
                for flag in flags
                    .iter_mut()
                    .filter_map(serde_json::Value::as_object_mut)
                {
                    flag.remove("value");
                }
            }
        }
    }
    let imports: Vec<serde_json::Value> = imports
        .iter()
        .map(|import| {
            let mut value = serde_json::to_value(import).unwrap_or_default();
            if let Some(object) = value.as_object_mut() {
                object.remove("src");
                object.insert(
                    "names".into(),
                    resolved
                        .get(&import.alias)
                        .cloned()
                        .unwrap_or_default()
                        .into(),
                );
            }
            value
        })
        .collect();
    Some(serde_json::json!({ "model": model, "imports": imports }))
}

/// The groups of the codecs of a set that are read alike, by the digest of
/// their shape's key, each of two codecs or more (docs/adr/0225, D4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetViewReads {
    groups: BTreeMap<String, BTreeSet<String>>,
}

impl SetViewReads {
    /// The groups of `set`: each codec generated with its view whose shape has
    /// a key ([`shape_key`]) and each of whose chains is scanned by a table
    /// its set shares (`scans`, docs/adr/0225 D3), so its read names no table
    /// of its own; a key two codecs or more have is a group.
    pub(crate) fn count(set: &[SetCodec<'_>], scans: &SetScans) -> Self {
        let mut by_key: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for member in set.iter().filter(|member| member.views) {
            let chains_shared = member.codec.fields.iter().all(|field| {
                if !matches!(field.bit_size, BitSize::TlvChain { .. }) {
                    return true;
                }
                let Some(entry) = crate::forge::codec_totality::child_alias(field)
                    .and_then(|alias| member.imports.get(alias))
                    .and_then(|name| set.iter().find(|other| &other.codec.name == name))
                else {
                    return false;
                };
                crate::forge::generator::chain_shared_scan(
                    field,
                    &entry.codec.fields,
                    entry.codec.flag_inputs.len(),
                    reads_a_body_by_a_set(&member.codec.admission_sets, &field.id),
                )
                .is_some_and(|scan| scans.shared(&entry.codec.name, &scan).is_some())
            });
            if !chains_shared {
                continue;
            }
            if let Some(key) = shape_key(member.codec, member.import_decls, member.imports) {
                by_key
                    .entry(shape_digest(key))
                    .or_default()
                    .insert(member.codec.name.clone());
            }
        }
        by_key.retain(|_, members| members.len() >= 2);
        Self { groups: by_key }
    }

    /// The codecs of the set read alike with `codec`, itself among them, in
    /// the order of their names; `None` where no other codec of the set is.
    pub(crate) fn group(&self, codec: &str) -> Option<&BTreeSet<String>> {
        self.groups.values().find(|members| members.contains(codec))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A codec named `name` of a header whose identity flag defaults to
    /// `mid` and a ZInt identifier of `id_bits` bits.
    fn codec(name: &str, mid: u64, id_bits: u32) -> CodecModel {
        let xml = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="mid" bit="0" width="5" value="{mid:#x}"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:field id="id" sce:type="uint{id_bits}" sce:byte="1" sce:bit-size="vle"/>
  </datamodel>
</scxml>"#
        );
        match crate::forge::parser::parse_forge(&xml, crate::DocumentLabel::symmetric(name)) {
            Ok(Some(crate::forge::model::ForgeDocument::Codec(codec))) => codec,
            other => panic!("{name} is no codec: {other:?}"),
        }
    }

    /// Two codecs that differ in their name and the default of a flag have one
    /// key; one whose identifier is of another width has another.
    #[test]
    fn a_shape_is_the_model_less_its_name_and_its_defaults() {
        let none = BTreeMap::new();
        let one = shape_key(&codec("decl_one", 0x02, 64), &[], &none);
        let two = shape_key(&codec("decl_two", 0x04, 64), &[], &none);
        let wide = shape_key(&codec("decl_wide", 0x02, 32), &[], &none);
        assert!(one.is_some());
        assert_eq!(one, two);
        assert_ne!(one, wide);
    }

    /// The digest names a body by its text: equal texts are one name, any
    /// change another.
    #[test]
    fn a_body_is_named_by_the_digest_of_its_text() {
        let body = shape_digest("let id = read(cursor);".to_string());
        assert_eq!(body.len(), 16);
        assert_eq!(body, shape_digest("let id = read(cursor);".to_string()));
        assert_ne!(body, shape_digest("let id = read(cursor) ;".to_string()));
    }
}
