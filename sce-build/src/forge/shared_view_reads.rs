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
//! What a chain knows of its entries' identities tells no two reads apart
//! either, where the walk is handed it (docs/adr/0225, D4, amendment of
//! 2026-12-26): the identities, their repeat, their mark and the codecs their
//! bodies are read by are places of the rule of the chain's site, which the
//! view hands the read, and the entries and the bodies a view keeps are kept
//! where the keep it hands says. The sets a reader may judge a frame by are
//! `static`s of the codec's module, which no read names.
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
use crate::forge::import_use::codec_names;
use crate::forge::model::{BitSize, CodecField, CodecModel, ForgeImport, SceType};
use crate::forge::shared_admissions::SetAdmissions;
use crate::forge::shared_chain_bodies::{module_gates, BuildGate};
use crate::forge::shared_scans::SetScans;

/// Whether the walk of the chain `field` of `codec`, over the entry codec
/// `entry`, is told the identities the chain knows by what the view hands it
/// alone (docs/adr/0225, D4, amendment of 2026-12-26): by the rule of the
/// chain's site, which holds the chain's admission and the runs of its view's
/// slots as places of the set's tables, and by a keep that holds the places the
/// view keeps entries and bodies in and nothing of the read's own. The read
/// then holds nothing of those identities, so two views that know and keep
/// others are read by one body.
///
/// A keep holds something of the read's own where the walk starts with an
/// input the read has read (`<sce:flag-inputs>` of the entry), where a gate of
/// the codec asks for a kind of entry, which the walk notes in it by the rank
/// of an identity the chain knows, and where the view holds the chain's first
/// entry apart, which the walk moves to a local of the read. Such a chain
/// tells its known identities to its read, and they stay in its shape.
fn hands_its_identities(codec: &CodecModel, field: &CodecField, entry: &CodecModel) -> bool {
    matches!(
        &field.bit_size,
        BitSize::TlvChain {
            admission: Some(_),
            ..
        }
    ) && entry.flag_inputs.is_empty()
        && crate::forge::chain_scan::chain_has_values(&codec.fields, &field.id).is_empty()
        // The codec holds no group, which a shape's codecs do not
        // ([`SetViewReads::count`]).
        && !crate::forge::codec_totality::held_by_its_first_entry(field, &codec.fields, &[])
}

/// Whether the view of the codec keeps an entry of the chain `field`, or its
/// body, in a field of its own (`<sce:known keep>`, docs/adr/0180, D6).
fn keeps_of(field: &CodecField) -> bool {
    matches!(
        &field.bit_size,
        BitSize::TlvChain { admission: Some(admission), .. }
            if admission.known.iter().any(|known| known.keep.is_some())
    )
}

/// The codec `codec` and its imports `decls` as the read of its view reads
/// them: less the admission sets its document states, by one of which a reader
/// judges a frame and which no read names, less the identities each chain of
/// `handed` knows ([`hands_its_identities`]), and less the imports that name
/// a codec for the bodies of either alone.
fn as_its_read_is_told(
    codec: &CodecModel,
    decls: &[ForgeImport],
    handed: &BTreeSet<&str>,
) -> (CodecModel, Vec<ForgeImport>) {
    let mut told = codec.clone();
    told.admission_sets.clear();
    for field in &mut told.fields {
        if !handed.contains(field.id.as_str()) {
            continue;
        }
        if let BitSize::TlvChain {
            admission: Some(admission),
            ..
        } = &mut field.bit_size
        {
            admission.known.clear();
        }
    }
    let named = codec_names(codec);
    let still = codec_names(&told);
    let imports = decls
        .iter()
        .filter(|import| still.contains(&import.alias) || !named.contains(&import.alias))
        .cloned()
        .collect();
    (told, imports)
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
/// their shape's key, each of two codecs or more (docs/adr/0225, D4), and the
/// chains whose admission each view of a group hands its read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetViewReads {
    groups: BTreeMap<String, BTreeSet<String>>,
    /// The chains of the codecs of a group, each by its codec and its field,
    /// that hand their read the identities they know
    /// ([`hands_its_identities`]), and whether some view of the group keeps an
    /// entry or a body of the chain.
    handed: BTreeMap<(String, String), bool>,
}

impl SetViewReads {
    /// The groups of `set`: each codec generated with its view whose shape has
    /// a key ([`shape_key`]) and each of whose chains is scanned by a table
    /// its set shares (`scans`, docs/adr/0225 D3) and tells its read nothing of
    /// its own: a chain that hands its read the identities it knows
    /// ([`hands_its_identities`]) names its admission and its bodies in the
    /// rule its view hands, and any other is judged by an admission its set
    /// shares (`admissions`, D1) or by none, and none of its known identities'
    /// bodies is read by a codec (D7, amendment of 2026-12-20). A key two
    /// codecs or more have is a group.
    ///
    /// The one read names the codecs the views read besides, the entry of a
    /// chain and an embedded body, in the module of shared bodies, which every
    /// build compiles (D6): a codec whose view reads by one that the set's
    /// documents compile in some builds alone ([`module_gates`]) reads by its
    /// own body, and so does a codec whose value holds a type of its own, which
    /// the read makes ([`SetCodec::grouped`]). A set a codec of which bears the
    /// name of that module
    /// ([`crate::forge::shared_bodies::MODULE`]) has no room for it beside its
    /// codecs, and shares no read.
    pub(crate) fn count(
        set: &[SetCodec<'_>],
        scans: &SetScans,
        admissions: &SetAdmissions,
    ) -> Self {
        if crate::forge::shared_bodies::names_the_module(set) {
            return Self::default();
        }
        let gates = module_gates(set);
        let mut by_key: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        // The chains of each codec that hand their read the identities they
        // know, and whether its view keeps an entry or a body of each.
        let mut handed_by: BTreeMap<&str, BTreeMap<&str, bool>> = BTreeMap::new();
        for member in set.iter().filter(|member| member.views && !member.grouped) {
            let mut handed: BTreeMap<&str, bool> = BTreeMap::new();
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
                let scanned = crate::forge::chain_scan::chain_shared_scan(
                    field,
                    &entry.codec.fields,
                    entry.codec.flag_inputs.len(),
                )
                .is_some_and(|scan| scans.shares(&scan));
                if hands_its_identities(member.codec, field, entry.codec) {
                    handed.insert(&field.id, keeps_of(field));
                    return scanned;
                }
                scanned
                    && admissions.shares_the_chain_s(&member.codec.name, field, entry.codec)
                    && !member.codec.reads_a_body_of(&field.id)
            });
            if !chains_shared {
                continue;
            }
            let (told, decls) = as_its_read_is_told(
                member.codec,
                member.import_decls,
                &handed.keys().copied().collect(),
            );
            let in_every_build = decls
                .iter()
                .filter_map(|import| gates.get(member.imports.get(&import.alias)?))
                .all(BuildGate::is_every);
            if !in_every_build {
                continue;
            }
            if let Some(key) = shape_key(&told, &decls, member.imports) {
                handed_by.insert(&member.codec.name, handed);
                by_key
                    .entry(crate::forge::shared_bodies::digest(&key))
                    .or_default()
                    .insert(member.codec.name.clone());
            }
        }
        by_key.retain(|_, members| members.len() >= 2);
        // The views of a group hand their read a chain's keep where one of
        // them keeps something of the chain, so the read of each names one
        // signature.
        let mut handed: BTreeMap<(String, String), bool> = BTreeMap::new();
        for members in by_key.values() {
            let of_each = || {
                members
                    .iter()
                    .filter_map(|name| Some((name, handed_by.get(name.as_str())?)))
            };
            for (name, chains) in of_each() {
                for chain in chains.keys() {
                    let kept = of_each().any(|(_, chains)| chains.get(chain) == Some(&true));
                    handed.insert((name.clone(), chain.to_string()), kept);
                }
            }
        }
        Self {
            groups: by_key,
            handed,
        }
    }

    /// Whether each view read alike with `codec` hands their one read the keep
    /// of the walk of the chain `chain` (docs/adr/0225, D4, amendment of
    /// 2026-12-26): one of them keeps an entry or a body of it, and which is
    /// each view's own.
    pub fn hands_the_keep_of(&self, codec: &str, chain: &str) -> bool {
        self.handed.get(&(codec.to_string(), chain.to_string())) == Some(&true)
    }

    /// Whether the chain `chain` of each view read alike with `codec` hands
    /// the walk what it admits (docs/adr/0225, D4, amendment of 2026-12-26):
    /// the views may then admit otherwise and be one shape still. Every other
    /// chain of a shape admits alike in each of its views.
    pub fn hands_the_admission_of(&self, codec: &str, chain: &str) -> bool {
        self.handed
            .contains_key(&(codec.to_string(), chain.to_string()))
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
        match crate::forge::parser::parse_forge(
            &xml,
            crate::document_source::DocumentLabel::symmetric(name),
        ) {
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
        let declare = std::path::Path::new(crate::PACKAGE_DIR)
            .join("../tests/forge/resources/codec_zenoh_declare.scxml");
        // No shape is read of the Rust generation, so no fact of it is asked.
        let sites = crate::forge::body_reads::BodyReadSites::of_codecs_tables_state(
            &[declare.display().to_string()],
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

    /// The sites of a set of the tree's entry codec `codec_walks_entry` and the
    /// codecs `chains`, each by its name, what its document states before its
    /// fields, the gate of its chain, the identities its chain knows and what
    /// it holds after the chain.
    fn sites_of(
        chains: &[(&str, &str, &str, &str, &str)],
    ) -> crate::forge::body_reads::BodyReadSites {
        let resources = std::path::Path::new(crate::PACKAGE_DIR).join("../tests/forge/resources");
        let dir = tempfile::tempdir().expect("a scratch folder");
        for name in [
            "codec_walks_entry",
            "codec_walks_unit",
            "codec_walks_count",
            "codec_walks_run",
            "codec_walks_origin",
        ] {
            let file = format!("{name}.scxml");
            std::fs::copy(resources.join(&file), dir.path().join(&file))
                .unwrap_or_else(|e| panic!("{name} is a fixture of the tree: {e}"));
        }
        let paths: Vec<String> = chains
            .iter()
            .map(|(name, before, gate, known, after)| {
                let text = format!(
                    r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="codec_walks_entry.scxml" kind="codec" as="codec_walks_entry"/>
  {before}
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:tlv-chain id="extensions" type="codec_walks_entry" sce:byte="1" {gate}
                   max-depth="4" terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header" entry-id-except="header.Z"
                   unknown-mandatory="refuse" mandatory-flag="header.M">{known}</sce:tlv-chain>
    {after}
  </datamodel>
</scxml>"#
                );
                let path = dir.path().join(format!("{name}.scxml"));
                std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
                path.display().to_string()
            })
            .collect();
        crate::forge::body_reads::BodyReadSites::of_codecs_tables_state(&paths, |_| true)
    }

    /// The identities a chain knows, what its view keeps of them, the codec
    /// their bodies are read by, imported for them alone, and the admission
    /// sets of its document tell no two reads apart where the walk is handed
    /// them: four codecs that differ in nothing else are one shape, each of
    /// which hands its read the keep of the chain, since one of them keeps a
    /// body; two whose chains know one identity each and keep none are one
    /// shape besides, whose read makes the keep itself. Where the walk is told
    /// of an identity by what the read holds, they are a part of the shape: a
    /// gate that asks for a kind of entry, which the walk notes by the rank of
    /// the identity, and a chain that is always there, whose first entry the
    /// view holds apart (docs/adr/0225, D4, amendment of 2026-12-26).
    ///
    /// Turns red where `as_its_read_is_told` leaves any of them in the key,
    /// where `hands_its_identities` answers for a chain a gate asks a kind of
    /// or whose first entry the view holds, where
    /// `SetViewReads::hands_the_keep_of` answers for a codec by its own chain
    /// alone, or `SetViewReads::hands_the_admission_of` by what one keeps.
    #[test]
    fn what_a_walk_is_handed_of_its_chain_is_no_part_of_a_shape() {
        const GATED: &str = r#"sce:present-if="header.Z""#;
        const ORIGIN: &str =
            r#"<sce:import src="codec_walks_origin.scxml" kind="codec" as="origin"/>"#;
        const KEEPS: &str =
            r#"<sce:known id="0x4F" mandatory="true" keep="origin_of" body="origin"/>"#;
        const COUNT: &str = r#"<sce:known id="0x21" mandatory="false"/>"#;
        const TWO: &str =
            r#"<sce:known id="0x21" mandatory="false"/><sce:known id="0x22" mandatory="false"/>"#;
        const TRAILER: &str =
            r#"<sce:field id="trailer" sce:type="uint8" sce:byte="2" sce:bit-size="8"/>"#;
        const ASKED: &str = r#"<sce:field id="trailer" sce:type="uint8" sce:byte="2" sce:bit-size="8"
               sce:present-if="extensions.has(0x21)"/>"#;
        let sites = sites_of(&[
            ("codec_knows_none", "", GATED, "", ""),
            (
                "codec_knows_none_by_a_set",
                r#"<sce:admission-set name="lenient" unknown-mandatory="read-past"/>"#,
                GATED,
                "",
                "",
            ),
            ("codec_knows_one", "", GATED, COUNT, ""),
            ("codec_keeps_one", ORIGIN, GATED, KEEPS, ""),
            ("codec_trailed_one", "", GATED, COUNT, TRAILER),
            ("codec_trailed_two", "", GATED, TWO, TRAILER),
            ("codec_asked_one", "", GATED, COUNT, ASKED),
            ("codec_asked_two", "", GATED, TWO, ASKED),
            ("codec_always_one", "", "", COUNT, TRAILER),
            ("codec_always_two", "", "", TWO, TRAILER),
        ]);
        let group = |name: &str| {
            sites
                .view_shape_group(name)
                .map(|members| members.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let handed = [
            "codec_keeps_one",
            "codec_knows_none",
            "codec_knows_none_by_a_set",
            "codec_knows_one",
        ];
        for name in handed {
            assert_eq!(group(name), Some(handed.to_vec()), "{name}");
            assert!(
                sites.hands_the_keep_of(name, "extensions"),
                "{name} does not hand the keep one of its shape keeps by"
            );
            assert!(
                sites.hands_the_admission_of(name, "extensions"),
                "{name} does not hand what its chain admits"
            );
        }
        let made = ["codec_trailed_one", "codec_trailed_two"];
        for name in made {
            assert_eq!(group(name), Some(made.to_vec()), "{name}");
            assert!(
                !sites.hands_the_keep_of(name, "extensions"),
                "{name} hands a keep none of its shape keeps by"
            );
            assert!(
                sites.hands_the_admission_of(name, "extensions"),
                "{name} does not hand what its chain admits"
            );
        }
        for alone in [
            "codec_asked_one",
            "codec_asked_two",
            "codec_always_one",
            "codec_always_two",
        ] {
            assert_eq!(group(alone), None, "{alone} shares a shape");
            assert!(
                !sites.hands_the_admission_of(alone, "extensions"),
                "{alone} hands what its chain admits to a read of its own"
            );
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
                grouped: false,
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
