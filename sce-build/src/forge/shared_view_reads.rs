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
//! Nor does where an input of a codec it embeds comes from (docs/adr/0225, D4,
//! amendment of 2026-12-28): the bits of a field the read has read, or the tag
//! of the arm the embedded codec's variant holds by default, are one form of
//! value the view hands the read ([`GivenInput`]), and a flag no read reads
//! then is no part of the shape. Two views are of one shape where their fields
//! agree in order, in type and in gate.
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
use crate::forge::model::{
    BitSize, CodecField, CodecModel, CountRef, FlagBindSource, ForgeImport, PresentIfScope, SceType,
};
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

/// Where the value of an input of an embedded codec comes from, in the view
/// that embeds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSource {
    /// The `width` bits from the bit `bit` of a field of flags of the view.
    Flag { bit: u32, width: u32 },
    /// The same value in every frame: the tag of the arm the embedded codec's
    /// variant holds by default, where the import names no flag for it.
    Constant(u64),
}

/// An input of a codec a view embeds, as the view can hand it to the one read
/// of its shape (docs/adr/0225, D4, amendment of 2026-12-28): the read names
/// the field `carrier`, which every view of the shape has, and the view says
/// which bits of it the input is, or that it is a constant and none of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GivenInput {
    /// The `<sce:flag-input>` of the embedded codec, or `None` for the tag
    /// its variant takes from its caller.
    pub input: Option<String>,
    /// The field of flags of the view the read applies `source` to.
    pub carrier: String,
    /// What the input is.
    pub source: InputSource,
}

impl GivenInput {
    /// What the input is of the shape's read, whatever its view says it comes
    /// from: its name and the field the read names.
    fn told(&self) -> (Option<&str>, &str) {
        (self.input.as_deref(), &self.carrier)
    }
}

/// The inputs of the codec `embedded` a view of `codec` can hand the read of
/// its shape for the body it embeds as `field` by `import`, in the order
/// `embedded` takes them, its caller's tag last. An input bound to one of
/// `codec`'s own is none of them: the read is handed that one under its name.
/// Nor is a tag no flag is named for where the view reads no field of flags
/// before the body: the read has none to name.
fn given_inputs(
    codec: &CodecModel,
    field: &CodecField,
    import: &ForgeImport,
    embedded: &CodecModel,
) -> Vec<GivenInput> {
    let given = |input: Option<&str>, carrier: &str, flag: &str| {
        let named = codec
            .fields
            .iter()
            .find(|declared| declared.id == carrier)?
            .flags
            .iter()
            .find(|declared| declared.name == flag)?;
        Some(GivenInput {
            input: input.map(str::to_string),
            carrier: carrier.to_string(),
            source: InputSource::Flag {
                bit: named.bit,
                width: named.width.max(1),
            },
        })
    };
    let bound = embedded.flag_inputs.iter().filter_map(|input| {
        let bind = import
            .flag_binds
            .iter()
            .find(|bind| bind.input == input.name)?;
        match &bind.source {
            FlagBindSource::Carrier { carrier, flag } => given(Some(&input.name), carrier, flag),
            FlagBindSource::Input { name: _ } => None,
        }
    });
    let tag = embedded
        .variant
        .as_ref()
        .filter(|variant| variant.tag_field.is_none())
        .and_then(|variant| match &import.embed_dispatch {
            Some(dispatch) => {
                let (carrier, flag) = dispatch.flag_source.split_once('.')?;
                given(None, carrier.trim(), flag.trim())
            }
            None => {
                let held = variant.arms.iter().find(|arm| arm.is_default)?;
                let carrier = codec
                    .fields
                    .iter()
                    .take_while(|before| before.id != field.id)
                    .find(|before| before.is_flags_carrier() && before.present_if.is_none())?;
                Some(GivenInput {
                    input: None,
                    carrier: carrier.id.clone(),
                    source: InputSource::Constant(held.value),
                })
            }
        });
    bound.chain(tag).collect()
}

/// The inputs a view of `codec` can hand the read of its shape
/// ([`given_inputs`]), by the field of each body it embeds; `embedded` answers
/// the codec an import names. The import of a codec a list of the view reads
/// too gives none: the list a view holds hands its entries what the import
/// binds whenever it is walked, so that is a part of what the view holds.
fn inputs_given_by<'a>(
    codec: &'a CodecModel,
    decls: &[ForgeImport],
    embedded: impl Fn(&str) -> Option<&'a CodecModel>,
) -> BTreeMap<&'a str, Vec<GivenInput>> {
    let alias_of = crate::forge::codec_totality::child_alias;
    let read_by_a_list = |alias: &str| {
        codec
            .fields
            .iter()
            .any(|field| !field.is_embed() && alias_of(field) == Some(alias))
    };
    codec
        .fields
        .iter()
        .filter(|field| field.is_embed())
        .filter_map(|field| {
            let alias = alias_of(field).filter(|alias| !read_by_a_list(alias))?;
            let import = decls.iter().find(|import| import.alias == alias)?;
            let given = given_inputs(codec, field, import, embedded(alias)?);
            (!given.is_empty()).then_some((field.id.as_str(), given))
        })
        .collect()
}

/// The flags of its own fields the read of the view of `codec`, whose imports
/// are `decls`, reads by name, each by its field and its name: those a gate
/// asks, one a length is said by, and those an import hands the codec it names.
fn flags_read<'a>(codec: &'a CodecModel, decls: &'a [ForgeImport]) -> BTreeSet<(&'a str, &'a str)> {
    let gates = codec
        .fields
        .iter()
        .filter_map(|field| field.present_if.as_ref())
        .flat_map(|gate| gate.atoms())
        .filter_map(|atom| match atom.scope {
            PresentIfScope::Local => Some((atom.field_id.as_str(), atom.flag_name.as_str())),
            PresentIfScope::Input | PresentIfScope::Chain => None,
        });
    let lengths = codec.fields.iter().flat_map(|field| {
        let said_by = match &field.bit_size {
            BitSize::LengthRef { length_field } => Some(length_field.as_str()),
            BitSize::Repeat {
                count_ref: CountRef::LengthField(length_field),
            } => Some(length_field.as_str()),
            BitSize::Repeat {
                count_ref: CountRef::UntilEof | CountRef::UntilUnmatched,
            }
            | BitSize::Fixed { .. }
            | BitSize::Tail
            | BitSize::Vle { .. }
            | BitSize::QuicVarint { .. }
            | BitSize::TlvChain { .. }
            | BitSize::Embed => None,
        };
        said_by
            .into_iter()
            .chain(field.embed_length_from.as_deref())
            .filter_map(|named| named.split_once('.'))
    });
    let bound = decls.iter().flat_map(|import| {
        let dispatch = import
            .embed_dispatch
            .iter()
            .filter_map(|dispatch| dispatch.flag_source.split_once('.'))
            .map(|(carrier, flag)| (carrier.trim(), flag.trim()));
        let binds = import
            .flag_binds
            .iter()
            .filter_map(|bind| match &bind.source {
                FlagBindSource::Carrier { carrier, flag } => {
                    Some((carrier.as_str(), flag.as_str()))
                }
                FlagBindSource::Input { name: _ } => None,
            });
        dispatch.chain(binds)
    });
    gates.chain(lengths).chain(bound).collect()
}

/// The codec `codec` and its imports `decls` as the read of its view reads
/// them: less the admission sets its document states, by one of which a reader
/// judges a frame and which no read names, and less what it states of its
/// encode; less the identities each chain of `handed` knows
/// ([`hands_its_identities`]); less what the imports say of the inputs `given`
/// ([`inputs_given_by`]); less the imports that name a codec for the bodies of
/// a known identity alone, or for an admission set's; and less the flags the
/// read then reads nowhere ([`flags_read`]), but one the document fixes, which
/// the read holds the frame to.
fn as_its_read_is_told(
    codec: &CodecModel,
    decls: &[ForgeImport],
    handed: &BTreeSet<&str>,
    given: &BTreeMap<&str, Vec<GivenInput>>,
) -> (CodecModel, Vec<ForgeImport>) {
    let mut told = codec.clone();
    told.admission_sets.clear();
    // Whether an encode can refuse a value is no fact of a read.
    told.encode_may_fail = false;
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
    let mut imports: Vec<ForgeImport> = decls
        .iter()
        .filter(|import| still.contains(&import.alias) || !named.contains(&import.alias))
        .cloned()
        .collect();
    for (field, inputs) in given {
        let import = codec
            .fields
            .iter()
            .find(|declared| declared.id == *field)
            .and_then(crate::forge::codec_totality::child_alias)
            .and_then(|alias| imports.iter_mut().find(|import| import.alias == alias));
        let Some(import) = import else {
            continue;
        };
        let gives = |name: Option<&str>| inputs.iter().any(|given| given.input.as_deref() == name);
        import.flag_binds.retain(|bind| !gives(Some(&bind.input)));
        if gives(None) {
            import.embed_dispatch = None;
        }
    }
    let read: BTreeSet<(String, String)> = flags_read(&told, &imports)
        .into_iter()
        .map(|(field, flag)| (field.to_string(), flag.to_string()))
        .collect();
    for field in &mut told.fields {
        let id = field.id.clone();
        field
            .flags
            .retain(|flag| flag.fixed.is_some() || read.contains(&(id.clone(), flag.name.clone())));
    }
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
/// their shape's key, each of two codecs or more (docs/adr/0225, D4), and what
/// each view of a group hands its read: the admission of a chain and the inputs
/// of a body it embeds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetViewReads {
    groups: BTreeMap<String, BTreeSet<String>>,
    /// The chains of the codecs of a group, each by its codec and its field,
    /// that hand their read the identities they know
    /// ([`hands_its_identities`]), and whether some view of the group keeps an
    /// entry or a body of the chain.
    handed: BTreeMap<(String, String), bool>,
    /// The inputs of the bodies the codecs of a group embed, each body by its
    /// codec and its field, that two views of the group take from other places
    /// ([`GivenInput`]), as the codec's own view says them.
    given: BTreeMap<(String, String), Vec<GivenInput>>,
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
    ///
    /// What a body a view embeds takes from its embedder is a part of the key
    /// by the field the read names for it alone ([`GivenInput::told`]), so two
    /// views that take it from other bits of that field are of one group.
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
        // The inputs each codec's view can hand its read, by the body.
        let mut given_by: BTreeMap<&str, BTreeMap<&str, Vec<GivenInput>>> = BTreeMap::new();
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
            let given = inputs_given_by(member.codec, member.import_decls, |alias| {
                let name = member.imports.get(alias)?;
                let embedded = set.iter().find(|other| &other.codec.name == name)?;
                Some(embedded.codec)
            });
            let (told, decls) = as_its_read_is_told(
                member.codec,
                member.import_decls,
                &handed.keys().copied().collect(),
                &given,
            );
            let in_every_build = decls
                .iter()
                .filter_map(|import| gates.get(member.imports.get(&import.alias)?))
                .all(BuildGate::is_every);
            if !in_every_build {
                continue;
            }
            if let Some(key) = shape_key(&told, &decls, member.imports) {
                let inputs: Vec<(&str, Vec<_>)> = given
                    .iter()
                    .map(|(body, given)| (*body, given.iter().map(GivenInput::told).collect()))
                    .collect();
                let key = format!("{key}{}", serde_json::json!(inputs));
                handed_by.insert(&member.codec.name, handed);
                given_by.insert(&member.codec.name, given);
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
        // An input is handed where two views of the group take it from other
        // places; one they all take alike is read as the read's text says.
        let mut given: BTreeMap<(String, String), Vec<GivenInput>> = BTreeMap::new();
        for members in by_key.values() {
            let of_each: Vec<(&String, &BTreeMap<&str, Vec<GivenInput>>)> = members
                .iter()
                .filter_map(|name| Some((name, given_by.get(name.as_str())?)))
                .collect();
            for (name, bodies) in &of_each {
                for (body, inputs) in *bodies {
                    let taken_otherwise = |input: &GivenInput| {
                        of_each
                            .iter()
                            .filter_map(|(_, bodies)| bodies.get(body))
                            .flatten()
                            .any(|other| {
                                other.told() == input.told() && other.source != input.source
                            })
                    };
                    let handed: Vec<GivenInput> = inputs
                        .iter()
                        .filter(|input| taken_otherwise(input))
                        .cloned()
                        .collect();
                    if !handed.is_empty() {
                        given.insert((name.to_string(), body.to_string()), handed);
                    }
                }
            }
        }
        Self {
            groups: by_key,
            handed,
            given,
        }
    }

    /// The inputs of the body `codec` embeds as its field `body` that each
    /// view read alike with `codec` hands their one read, in the order the
    /// embedded codec takes them, as the view of `codec` says them
    /// (docs/adr/0225, D4, amendment of 2026-12-28); none of an input those
    /// views all take alike.
    pub(crate) fn hands_the_inputs_of(&self, codec: &str, body: &str) -> &[GivenInput] {
        self.given
            .get(&(codec.to_string(), body.to_string()))
            .map_or(&[], Vec::as_slice)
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

    /// The sites of a set of the codecs `embedders` and the codec `side` each
    /// embeds, which takes an input `N` and, from its caller, the tag that
    /// selects one of its two arms, the one of 1 by default. Each embedder is its
    /// name, the flags of its header, those of the field after it, what its
    /// import of `side` states and the gate of the byte after the body.
    fn embedders_of(
        embedders: &[(&str, &str, &str, &str, &str)],
    ) -> crate::forge::body_reads::BodyReadSites {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let document = |name: &str, before: &str, fields: &str| {
            let text = format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
{before}
  <datamodel>
{fields}
  </datamodel>
</scxml>"#
            );
            let path = dir.path().join(format!("{name}.scxml"));
            std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
            path.display().to_string()
        };
        const INPUT: &str = r#"  <sce:flag-inputs>
    <sce:flag-input name="N" width="1"/>
  </sce:flag-inputs>"#;
        const LENGTH: &str = r#"    <sce:field id="number" sce:type="uint16" sce:byte="0" sce:bit-size="vle"/>
    <sce:field id="extra" sce:type="uint8" sce:byte="1" sce:bit-size="8" sce:present-if="N"/>"#;
        document("codec_side_there", INPUT, LENGTH);
        document("codec_side_here", INPUT, LENGTH);
        let bound = r#"<sce:flag-bind input="N" source="N"/>"#;
        document(
            "codec_side",
            &format!(
                r#"{INPUT}
  <sce:import src="codec_side_there.scxml" kind="codec" as="there">{bound}</sce:import>
  <sce:import src="codec_side_here.scxml" kind="codec" as="here">{bound}</sce:import>"#
            ),
            r#"    <sce:variant>
      <sce:arm value="0x00" type="there"/>
      <sce:arm value="0x01" type="here" default="true"/>
    </sce:variant>"#,
        );
        let paths: Vec<String> = embedders
            .iter()
            .map(|(name, header, more, bound, gate)| {
                document(
                    name,
                    &format!(
                        r#"  <sce:import src="codec_side.scxml" kind="codec" as="side">{bound}</sce:import>"#
                    ),
                    &format!(
                        r#"    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      {header}
    </sce:flags>
    <sce:flags id="more" sce:type="uint8" sce:byte="1" sce:bit-size="8">
      {more}
    </sce:flags>
    <sce:embed id="held" type="side" sce:byte="2"/>
    <sce:field id="trailer" sce:type="uint8" sce:byte="3" sce:bit-size="8" {gate}/>"#
                    ),
                )
            })
            .collect();
        crate::forge::body_reads::BodyReadSites::of_codecs_tables_state(&paths, |_| true)
    }

    /// Where an input of an embedded body comes from is no part of a shape,
    /// nor is a flag no read reads: a view that names one bit of its header for
    /// the body's tag, one that names another and one whose header has none, so
    /// the body is read as its default arm, are one shape, and each hands its
    /// read what it says. The field the read names for the input is a part of
    /// it, and so is a flag a gate asks. An input the views of a shape take
    /// alike is handed by none of them (docs/adr/0225, D4, amendment of
    /// 2026-12-28).
    ///
    /// Turns red where `given_inputs` leaves out the tag a dispatch names, the
    /// one it names no flag for or an input a flag is bound to; where
    /// `as_its_read_is_told` keeps what an import says of an input given, or a
    /// flag `flags_read` does not answer, or drops one it does; where
    /// `GivenInput::told` leaves out the field; or where
    /// `SetViewReads::hands_the_inputs_of` answers one no two views differ in.
    #[test]
    fn where_an_input_of_an_embedded_body_comes_from_is_no_part_of_a_shape() {
        const N_AND_M: &str = r#"<sce:flag name="N" bit="5"/><sce:flag name="M" bit="6"/><sce:flag name="Z" bit="7"/>"#;
        const N_BY_FIVE: &str = r#"<sce:flag-bind input="N" source="header.N"/>"#;
        const BY_THE_HEADER: &str = r#"<sce:variant-dispatch flag="header.M"/><sce:flag-bind input="N" source="header.N"/>"#;
        const BY_THE_NEXT: &str =
            r#"<sce:variant-dispatch flag="more.X"/><sce:flag-bind input="N" source="header.N"/>"#;
        const X: &str = r#"<sce:flag name="X" bit="0"/>"#;
        const GATED: &str = r#"sce:present-if="header.Z""#;
        let sites = embedders_of(&[
            ("codec_says_the_side", N_AND_M, X, BY_THE_HEADER, ""),
            (
                "codec_says_it_elsewhere",
                r#"<sce:flag name="N" bit="5"/><sce:flag name="M" bit="3"/>"#,
                X,
                BY_THE_HEADER,
                "",
            ),
            (
                "codec_says_none",
                r#"<sce:flag name="N" bit="5"/>"#,
                r#"<sce:flag name="Y" bit="1"/>"#,
                N_BY_FIVE,
                "",
            ),
            ("codec_says_it_next", N_AND_M, X, BY_THE_NEXT, ""),
            ("codec_gated_high", N_AND_M, X, BY_THE_HEADER, GATED),
            (
                "codec_gated_low",
                r#"<sce:flag name="N" bit="5"/><sce:flag name="M" bit="6"/><sce:flag name="Z" bit="4"/>"#,
                X,
                BY_THE_HEADER,
                GATED,
            ),
        ]);
        let one = [
            "codec_says_it_elsewhere",
            "codec_says_none",
            "codec_says_the_side",
        ];
        let group = |name: &str| {
            sites
                .view_shape_group(name)
                .map(|members| members.iter().map(String::as_str).collect::<Vec<_>>())
        };
        for (name, source) in [
            (
                "codec_says_the_side",
                InputSource::Flag { bit: 6, width: 1 },
            ),
            (
                "codec_says_it_elsewhere",
                InputSource::Flag { bit: 3, width: 1 },
            ),
            ("codec_says_none", InputSource::Constant(1)),
        ] {
            assert_eq!(group(name), Some(one.to_vec()), "{name}");
            assert_eq!(
                sites.hands_the_inputs_of(name, "held"),
                [GivenInput {
                    input: None,
                    carrier: "header".to_string(),
                    source,
                }],
                "{name}"
            );
        }
        for alone in ["codec_says_it_next", "codec_gated_high", "codec_gated_low"] {
            assert_eq!(group(alone), None, "{alone} shares a shape");
            assert_eq!(sites.hands_the_inputs_of(alone, "held"), [], "{alone}");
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
