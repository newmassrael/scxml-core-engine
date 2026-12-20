// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The codecs the chains of a generated set read the bodies of their known
//! identities by, numbered once for each entry codec (docs/adr/0225, D7,
//! amendment of 2026-12-20).
//!
//! A chain some of whose known identities' bodies a codec reads is walked by
//! the runtime's walker at the type that reads its bodies, which the admission
//! of its site names (`AdmitsReading`): the walker is one instance for each
//! entry walk, hook and admission type. A type of each chain made one instance
//! of each chain, so a set whose chains over one entry did the same work held
//! as many copies of it as it had such chains. What differs from one such
//! chain to another is which codec reads the body of which identity, and that
//! is data: the codecs every chain of the set over one entry reads a body by
//! are numbered once, here, in the order of their documents' names, and the
//! one type that reads them (`{Entry}Bodies`) is printed in the entry codec's
//! module; each chain's admission holds, by rank, the number of the codec its
//! document reads the body of that identity by.
//!
//! Which codecs a set reads is a fact of the set, as which admissions its
//! chains state alike is (D1): it is counted once, beside them
//! ([`crate::forge::body_reads::BodyReadSites`]). A document generated alone is
//! a set of one, whose chains each print their own type of the codecs they
//! read, numbered by the same rule ([`NumberedBodies`]).

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::body_reads::SetCodec;
use crate::forge::model::{BitSize, CodecField, CodecModel};

/// The read of the body of one known identity of a chain, each codec named by
/// the import alias the chain's document gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KnownBodyAliases {
    /// The rank of the identity among those the chain's document states,
    /// ascending, the rank its admission reads off each entry.
    pub(crate) rank: usize,
    /// The build feature the identity is known under (docs/adr/0199, D3),
    /// `None` where it is known in every build.
    pub(crate) feature: Option<String>,
    /// The codec the document reads the body by, where it names one.
    pub(crate) document: Option<String>,
    /// Each other codec a set of the document reads it by (docs/adr/0199,
    /// amendment of 2026-12-10), in the order the sets name them.
    pub(crate) sets: Vec<String>,
}

/// The reads of the bodies of the known identities of a chain
/// ([`chain_body_reads`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChainBodyReads {
    /// How many identities the chain's document states: the ranks its
    /// admission reads.
    pub(crate) ranks: usize,
    /// Where an entry's body starts within the bytes it occupies.
    pub(crate) body_at: u32,
    /// The read of each identity whose body a codec reads, by rank.
    pub(crate) reads: Vec<KnownBodyAliases>,
}

/// The reads of the bodies of the known identities of the chain `f` of `m`,
/// whose entry codec's fields are `entry_fields`: the codec the document names
/// for an identity, and each codec a set of the document names for it
/// (docs/adr/0199, D4 and amendment of 2026-12-10). `None` where the chain
/// states no admission, its admission does not resolve against its entry
/// codec (which its own generation refuses by name), or no codec reads a body
/// of it.
pub(crate) fn chain_body_reads(
    m: &CodecModel,
    f: &CodecField,
    entry_fields: &[CodecField],
) -> Option<ChainBodyReads> {
    let BitSize::TlvChain {
        admission: Some(admission),
        entry_id: Some(identifier),
        ..
    } = &f.bit_size
    else {
        return None;
    };
    let spans =
        crate::forge::generator::resolve_chain_admission(identifier, admission, entry_fields)
            .ok()?;
    // Each body a set of the document reads of this chain, by the identity,
    // whole, its chain's admission knows.
    let set_reads: Vec<(u64, &str)> = m
        .admission_sets
        .iter()
        .flat_map(|set| &set.bodies)
        .filter(|body| body.chain == f.id)
        .filter_map(|body| {
            let known = admission.known.iter().find(|known| known.id == body.id)?;
            Some((spans.whole(known.id, known.mandatory), body.codec.as_str()))
        })
        .collect();
    let reads: Vec<KnownBodyAliases> = spans
        .known
        .iter()
        .enumerate()
        .filter_map(|(rank, known)| {
            let mut sets: Vec<String> = Vec::new();
            for (_, alias) in set_reads.iter().filter(|(id, _)| *id == known.id) {
                if !sets.iter().any(|held| held == alias) {
                    sets.push((*alias).to_string());
                }
            }
            (known.body.is_some() || !sets.is_empty()).then(|| KnownBodyAliases {
                rank,
                feature: known.feature.clone(),
                document: known.body.clone(),
                sets,
            })
        })
        .collect();
    (!reads.is_empty()).then(|| ChainBodyReads {
        ranks: spans.known.len(),
        body_at: spans.body_at.unwrap_or(0),
        reads,
    })
}

/// The codecs the bodies of a set's chains over one entry codec are read by,
/// or of one chain of a document generated alone, each numbered by its place
/// in the order of the documents' names, with the build features it is read
/// under: `None` where some identity whose body it reads is known in every
/// build, and else the features of those identities, any of which reads it.
/// A number is a `u8`, the runtime's `NO_PLACE` the rank no codec reads: a
/// chain over an entry whose set reads more than 255 codecs' bodies, one of
/// whose codecs is past them, reads by a type of its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NumberedBodies {
    /// Each codec, by its document's name.
    codecs: BTreeMap<String, Option<BTreeSet<String>>>,
    /// Where an entry's body starts within the bytes it occupies: the bytes
    /// after its identifier carrier, the entry codec's first field, the one
    /// carrier a chain whose bodies a codec reads may name, so one for every
    /// chain over the entry.
    body_at: u32,
}

impl NumberedBodies {
    /// Add the codecs `chain` reads its bodies by, each import alias named by
    /// `document_of` as the name of the codec's document; an alias it names
    /// none for is read by no codec of the set.
    pub(crate) fn add(
        &mut self,
        chain: &ChainBodyReads,
        document_of: impl Fn(&str) -> Option<String>,
    ) {
        self.body_at = chain.body_at;
        for read in &chain.reads {
            for alias in read.document.iter().chain(&read.sets) {
                let Some(document) = document_of(alias) else {
                    continue;
                };
                let features = self
                    .codecs
                    .entry(document)
                    .or_insert_with(|| Some(BTreeSet::new()));
                match (features.as_mut(), read.feature.as_deref()) {
                    (Some(features), Some(feature)) => {
                        features.insert(feature.to_string());
                    }
                    _ => *features = None,
                }
            }
        }
    }

    /// The number of the codec whose document is named `document`, `None`
    /// where no body is read by it, or its place is past the numbers a `u8`
    /// holds beside the runtime's `NO_PLACE`, which a chain reads by a type
    /// of its own.
    pub(crate) fn number_of(&self, document: &str) -> Option<u8> {
        self.codecs
            .keys()
            .position(|held| held == document)
            .and_then(|number| u8::try_from(number).ok())
            .filter(|number| *number != u8::MAX)
    }

    /// Each codec, in the order of its number, with the build features it is
    /// read under, `None` where it is read in every build.
    pub(crate) fn codecs(&self) -> impl Iterator<Item = (&str, Option<&BTreeSet<String>>)> {
        self.codecs
            .iter()
            .map(|(document, features)| (document.as_str(), features.as_ref()))
    }

    /// Where an entry's body starts within the bytes it occupies.
    pub(crate) fn body_at(&self) -> u32 {
        self.body_at
    }
}

/// The codecs each entry codec of a set has its chains' bodies read by, by the
/// entry codec's name ([`NumberedBodies`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetChainBodies {
    by_entry: BTreeMap<String, NumberedBodies>,
}

impl SetChainBodies {
    /// The codecs the chains of `set` read their bodies by, over each entry
    /// codec: each chain of a codec generated with its view, whose scan reads
    /// the bodies, and whose entry codec is one of the set, whose module
    /// prints the type that reads them, as it prints the admissions its
    /// chains share (D1).
    pub(crate) fn count(set: &[SetCodec<'_>]) -> Self {
        let mut by_entry: BTreeMap<String, NumberedBodies> = BTreeMap::new();
        for parent in set.iter().filter(|member| member.views) {
            for field in &parent.codec.fields {
                let Some(entry) = crate::forge::codec_totality::child_alias(field)
                    .and_then(|alias| parent.imports.get(alias))
                    .and_then(|name| set.iter().find(|member| &member.codec.name == name))
                else {
                    continue;
                };
                let Some(reads) = chain_body_reads(parent.codec, field, &entry.codec.fields) else {
                    continue;
                };
                by_entry
                    .entry(entry.codec.name.clone())
                    .or_default()
                    .add(&reads, |alias| parent.imports.get(alias).cloned());
            }
        }
        by_entry.retain(|_, bodies| !bodies.codecs.is_empty());
        Self { by_entry }
    }

    /// The codecs the chains of the set over the entry codec `entry` read
    /// their bodies by, `None` where none of them reads one, or the set is a
    /// set of one.
    pub(crate) fn of(&self, entry: &str) -> Option<&NumberedBodies> {
        self.by_entry.get(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The read of the body of the identity of a rank, known under a feature,
    /// by the alias the document names and by each a set names.
    type Read<'a> = (usize, Option<&'a str>, Option<&'a str>, &'a [&'a str]);

    /// The reads of a chain whose identity of rank `rank`, known under
    /// `feature`, reads its body by the alias `document` and by each of `sets`.
    fn chain(reads: &[Read<'_>]) -> ChainBodyReads {
        ChainBodyReads {
            ranks: 4,
            body_at: 1,
            reads: reads
                .iter()
                .map(|(rank, feature, document, sets)| KnownBodyAliases {
                    rank: *rank,
                    feature: feature.map(str::to_string),
                    document: document.map(str::to_string),
                    sets: sets.iter().map(|alias| (*alias).to_string()).collect(),
                })
                .collect(),
        }
    }

    /// The alias `alias` as the name of the document it is, `codec_` before it.
    fn document_of(alias: &str) -> Option<String> {
        (alias != "unknown").then(|| format!("codec_{alias}"))
    }

    /// The codecs two chains read their bodies by are numbered once, in the
    /// order of their documents' names whichever chain reads them first; a
    /// codec a set names is numbered as one a document names; an alias that
    /// names no codec of the set is read by none.
    ///
    /// Turns red where `NumberedBodies::add` numbers a codec twice, numbers by
    /// the order the chains are counted in, or leaves out a set's codec.
    #[test]
    fn the_codecs_of_the_chains_over_one_entry_are_numbered_once_by_name() {
        let mut bodies = NumberedBodies::default();
        bodies.add(&chain(&[(0, None, Some("zid"), &["info"])]), document_of);
        bodies.add(
            &chain(&[
                (1, None, Some("info"), &[]),
                (2, None, Some("unknown"), &[]),
            ]),
            document_of,
        );
        let numbered: Vec<&str> = bodies.codecs().map(|(document, _)| document).collect();
        assert_eq!(numbered, ["codec_info", "codec_zid"]);
        assert_eq!(bodies.number_of("codec_info"), Some(0u8));
        assert_eq!(bodies.number_of("codec_zid"), Some(1));
        assert_eq!(bodies.number_of("codec_unknown"), None);
        assert_eq!(bodies.body_at(), 1);
    }

    /// A codec read only for identities known under build features is read
    /// under any of them, and one read for an identity of every build is read
    /// in every build, whatever else reads it under a feature.
    ///
    /// Turns red where `NumberedBodies::add` gates a codec some identity of
    /// every build reads, or drops a feature another identity reads it under.
    #[test]
    fn a_codec_is_read_under_the_features_of_the_identities_whose_bodies_it_reads() {
        let mut bodies = NumberedBodies::default();
        bodies.add(
            &chain(&[
                (0, Some("one"), Some("gated"), &[]),
                (1, Some("two"), Some("gated"), &[]),
                (2, Some("one"), Some("open"), &[]),
                (3, None, Some("open"), &[]),
            ]),
            document_of,
        );
        let features: Vec<(&str, Option<Vec<&str>>)> = bodies
            .codecs()
            .map(|(document, features)| {
                (
                    document,
                    features.map(|features| features.iter().map(String::as_str).collect()),
                )
            })
            .collect();
        assert_eq!(
            features,
            [
                ("codec_gated", Some(vec!["one", "two"])),
                ("codec_open", None),
            ]
        );
    }
}
