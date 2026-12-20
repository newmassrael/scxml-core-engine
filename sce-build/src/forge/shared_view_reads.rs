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
//! group that is printed alike (read by no table, the same field forms) is
//! read by one body, printed in the set's module of shared bodies
//! ([`crate::forge::shared_bodies`], docs/adr/0225, D6), the site of each
//! chain handed as a value as the scan's table is (docs/adr/0225, D3). The
//! body is named by the digest of its text, which each codec of the group
//! prints alike and hands up, so a codec that would read otherwise names
//! another body, never reads by another's.

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::body_reads::SetCodec;
use crate::forge::model::{BitSize, CodecModel, ForgeImport, SceType};
use crate::forge::shared_admissions::SetAdmissions;
use crate::forge::shared_scans::SetScans;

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
    /// its set shares (`scans`, docs/adr/0225 D3) and judged by an admission
    /// its set shares (`admissions`, D1) or by none, and none of whose known
    /// identities' bodies a codec reads (D7, amendment of 2026-12-20), so its
    /// read names no table, no admission and no bodies of its own; a key two
    /// codecs or more have is a group. A set a codec of
    /// which bears the name of the module of shared bodies
    /// ([`crate::forge::shared_bodies::MODULE`]) has no room for that module
    /// beside its codecs, and shares no read.
    pub(crate) fn count(
        set: &[SetCodec<'_>],
        scans: &SetScans,
        admissions: &SetAdmissions,
    ) -> Self {
        if crate::forge::shared_bodies::names_the_module(set) {
            return Self::default();
        }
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
                )
                .is_some_and(|scan| scans.shares(&scan))
                    && admissions.shares_the_chain_s(&member.codec.name, field, entry.codec)
                    && !member.codec.reads_a_body_of(&field.id)
            });
            if !chains_shared {
                continue;
            }
            if let Some(key) = shape_key(member.codec, member.import_decls, member.imports) {
                by_key
                    .entry(crate::forge::shared_bodies::digest(&key))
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

    /// Of the arms of the tree's declaration dispatcher, the undeclarations of
    /// a subscriber, a queryable and a token are one shape, an identifier and
    /// an extension body their caller's `Z` gates, and the declarations of a
    /// subscriber and a token another, an identifier and a wire expression.
    /// The declaration of a queryable, whose fields are others, and the two of
    /// a key expression, whose identifier is narrower, are each of a shape of
    /// their own (docs/adr/0225, D4, amendment of 2026-12-20).
    ///
    /// Turns red where `shape_key` keeps a codec's name in its key, or leaves a
    /// field or an identifier's width out of it, or where `SetViewReads::count`
    /// keys only a codec whose read reaches a chain.
    #[test]
    fn the_arms_of_the_declaration_are_grouped_by_what_they_read() {
        let declare = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/forge/resources/codec_zenoh_declare.scxml");
        let sites = crate::forge::body_reads::BodyReadSites::of_documents(
            &[declare.display().to_string()],
            &[],
            |_| true,
        );
        let group = |name: &str| {
            sites
                .view_shape_group(name)
                .map(|members| members.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let undeclarations = [
            "codec_zenoh_undecl_queryable",
            "codec_zenoh_undecl_subscriber",
            "codec_zenoh_undecl_token",
        ];
        for name in undeclarations {
            assert_eq!(group(name), Some(undeclarations.to_vec()), "{name}");
        }
        let declarations = ["codec_zenoh_decl_subscriber", "codec_zenoh_decl_token"];
        for name in declarations {
            assert_eq!(group(name), Some(declarations.to_vec()), "{name}");
        }
        for alone in [
            "codec_zenoh_decl_queryable",
            "codec_zenoh_decl_kexpr",
            "codec_zenoh_undecl_kexpr",
        ] {
            assert_eq!(group(alone), None, "{alone} shares a shape");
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

    /// Two codecs of one shape generated with their views are a group of the
    /// set; a set a codec of which bears the name of the module of shared
    /// bodies has no room for that module beside its codecs, and shares no
    /// read (docs/adr/0225, D6).
    ///
    /// Turns red where `SetViewReads::count` groups the codecs of a set that
    /// names the module.
    #[test]
    fn a_set_that_names_the_module_of_shared_bodies_shares_no_read() {
        fn member<'a>(
            codec: &'a CodecModel,
            imports: &'a BTreeMap<String, String>,
        ) -> SetCodec<'a> {
            SetCodec {
                codec,
                imports,
                import_decls: &[],
                views: true,
                table_refused: None,
                head_apart: false,
            }
        }
        let none = BTreeMap::new();
        let one = codec("decl_one", 0x02, 64);
        let two = codec("decl_two", 0x04, 64);
        let reads = SetViewReads::count(
            &[member(&one, &none), member(&two, &none)],
            &SetScans::default(),
            &SetAdmissions::default(),
        );
        assert_eq!(reads.group("decl_one").map(BTreeSet::len), Some(2));
        let named = codec("shared_bodies", 0x04, 64);
        assert_eq!(
            SetViewReads::count(
                &[member(&one, &none), member(&named, &none)],
                &SetScans::default(),
                &SetAdmissions::default()
            ),
            SetViewReads::default()
        );
    }
}
