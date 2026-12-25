// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The codecs the chains of a generated set read the bodies of their known
//! identities by, numbered once for the set (docs/adr/0225, D7, amendment of
//! 2026-12-20 and fifth amendment).
//!
//! A chain some of whose known identities' bodies a codec reads is walked by
//! the runtime's walker at the type that reads its bodies, which the admission
//! of its site names (`AdmitsReading`): the walker is one instance for each
//! entry walk, hook and admission type, and the read of a body out of the walk
//! one for each type of bodies and hook. A type of each chain made one instance
//! of each chain, and a type of each entry codec one read of a body for each
//! entry codec and hook. What differs from one such chain to another is which
//! codec reads the body of which identity, and that is data: the codecs every
//! chain of the set reads a body by are numbered once, here, in the order of
//! their documents' names, and the one type that reads them (`SetBodies`) is
//! printed in the set's module of shared bodies. The numbers of the codec each
//! chain's document reads the body of each identity by, by rank, are one table
//! of that type, the run of each admission laid in it end to end, each
//! distinct run once ([`NumberedBodies::table`]), and each chain's admission
//! holds where its own run starts and where its entry's body starts, numbers
//! and no pointer, which an image would relocate. Every chain of the set that
//! states an admission over an entry one of whose chains reads a body is
//! walked at that one type, those that read no body among them, whose
//! admission holds no place: the walker takes no body step of theirs, and the
//! entry codec is walked by one instance.
//!
//! The type names the module of each codec it reads by: each arm of it, and
//! the bound that asks a hook for the codec's view, is compiled only in the
//! builds the codec's module is, as the set's documents gate the imports of it
//! ([`module_gates`]), and those its identities are known in.
//!
//! Which codecs a set reads is a fact of the set, as which admissions its
//! chains state alike is (D1): it is counted once, beside them
//! ([`crate::forge::body_reads::BodyReadSites`]). A document generated alone is
//! a set of one, whose codec prints its own type of the codecs its chains
//! read, numbered by the same rule ([`NumberedBodies`]), as does a set one of
//! whose codecs bears the name of its module of shared bodies, which has no
//! room for that module.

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
    /// Whether the view of the chain's codec keeps the body as the view of the
    /// codec the document names ([`TlvKnown::keeps_its_body`], docs/adr/0180,
    /// D6, amendment of 2026-12-22).
    ///
    /// [`TlvKnown::keeps_its_body`]: crate::forge::model::TlvKnown::keeps_its_body
    pub(crate) kept: bool,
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
    let keeps = |id: u64| {
        admission
            .known
            .iter()
            .any(|known| known.keeps_its_body() && spans.whole(known.id, known.mandatory) == id)
    };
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
                kept: keeps(known.id),
            })
        })
        .collect();
    (!reads.is_empty()).then(|| ChainBodyReads {
        ranks: spans.known.len(),
        body_at: spans.body_at.unwrap_or(0),
        reads,
    })
}

/// The number of no codec, which the table of a chain's bodies holds for a
/// rank whose body no codec reads: the runtime's `NO_PLACE`.
pub(crate) const NO_BODY: u8 = u8::MAX;

/// The place of the numbers of an admission that reads no body, past every
/// place a table of them holds: the runtime's `NO_BODIES`.
pub(crate) const NO_BODIES: u16 = u16::MAX;

/// The numbers `ranks` as the table of the bodies of chains prints them
/// (`ChainBodies::NUMBERS`, docs/adr/0225, D7, amendments of 2026-12-20):
/// each a number, the runtime's `NO_PLACE` for a rank no codec reads.
pub(crate) fn table_numbers(ranks: &[u8]) -> Vec<String> {
    ranks
        .iter()
        .map(|number| match *number {
            NO_BODY => "::sce_forge_runtime::codec::NO_PLACE".to_string(),
            number => number.to_string(),
        })
        .collect()
}

/// The builds of a set in which a codec is compiled, or a body read by it, as
/// the build features of the set's documents state them (docs/adr/0072;
/// docs/adr/0225, D7, amendment of 2026-12-20): any of its conjunctions holds,
/// each the features all of which a build has; one conjunction of no feature
/// is every build. Held absorbed, so no conjunction holds another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct BuildGate(BTreeSet<BTreeSet<String>>);

impl BuildGate {
    /// Every build.
    pub(crate) fn every() -> Self {
        Self(BTreeSet::from([BTreeSet::new()]))
    }

    /// The builds with any of `features`.
    pub(crate) fn any_of<'a>(features: impl IntoIterator<Item = &'a String>) -> Self {
        Self(
            features
                .into_iter()
                .map(|feature| BTreeSet::from([feature.clone()]))
                .collect(),
        )
    }

    /// Whether it is every build.
    pub(crate) fn is_every(&self) -> bool {
        self.0.contains(&BTreeSet::new())
    }

    /// The builds of `self` or `other`; whether that adds a build to `self`.
    fn or(&mut self, other: &Self) -> bool {
        let before = self.clone();
        self.0.extend(other.0.iter().cloned());
        self.absorb();
        *self != before
    }

    /// The builds of both `self` and `other`.
    pub(crate) fn and(&self, other: &Self) -> Self {
        let mut both = Self(
            self.0
                .iter()
                .flat_map(|one| {
                    other
                        .0
                        .iter()
                        .map(move |two| one.union(two).cloned().collect())
                })
                .collect(),
        );
        both.absorb();
        both
    }

    /// Drop each conjunction another of it holds: the builds stay the same.
    fn absorb(&mut self) {
        let all = self.0.clone();
        self.0
            .retain(|one| !all.iter().any(|other| other != one && other.is_subset(one)));
    }

    /// The predicate of a Rust `cfg` the builds are, `None` for every build.
    pub(crate) fn predicate(&self) -> Option<String> {
        if self.is_every() {
            return None;
        }
        let terms: Vec<String> = self
            .0
            .iter()
            .map(|all| {
                let features: Vec<String> = all
                    .iter()
                    .map(|feature| format!("feature = \"{feature}\""))
                    .collect();
                match features.as_slice() {
                    [only] => only.clone(),
                    _ => format!("all({})", features.join(", ")),
                }
            })
            .collect();
        Some(match terms.as_slice() {
            [only] => only.clone(),
            _ => format!("any({})", terms.join(", ")),
        })
    }
}

/// The builds each codec of `set` is compiled in, by its name, as its
/// documents' build features state them (docs/adr/0072; docs/adr/0225, D7,
/// amendment of 2026-12-20): a codec no codec of the set imports, a root, in
/// every build; another in each build in which a codec that imports it is
/// compiled and names it, an import a codec names only in arms or for bodies
/// of identities compiled under build features in a build with one of them
/// (`generator::import_features_by_alias`), as the importer's `use` of it is
/// gated. The least such builds, reached from the roots through the imports
/// until no codec gains a build; a codec no root reaches, which only a cycle
/// imports, in every build.
///
/// It is the gate under which a module of the set may name a codec's module
/// where the codec is no import of its own, the codecs the bodies of an entry
/// codec are read by among them: a consumer that compiles a codec's module
/// under a feature compiles it at least where the set's documents name it, so
/// an item gated by this compiles in every build the consumer makes.
pub(crate) fn module_gates(set: &[SetCodec<'_>]) -> BTreeMap<String, BuildGate> {
    let names: BTreeSet<&str> = set
        .iter()
        .map(|member| member.codec.name.as_str())
        .collect();
    let mut edges: Vec<(&str, &str, BuildGate)> = Vec::new();
    for member in set {
        let features = crate::forge::generator::import_features_by_alias(
            member.codec,
            member.imports.keys().map(String::as_str),
        );
        for (alias, name) in member.imports {
            if name == &member.codec.name || !names.contains(name.as_str()) {
                continue;
            }
            let gate = features
                .get(alias)
                .map_or_else(BuildGate::every, BuildGate::any_of);
            edges.push((member.codec.name.as_str(), name.as_str(), gate));
        }
    }
    let imported: BTreeSet<&str> = edges.iter().map(|(_, to, _)| *to).collect();
    let mut gates: BTreeMap<String, BuildGate> = names
        .iter()
        .map(|name| {
            let gate = if imported.contains(name) {
                BuildGate::default()
            } else {
                BuildGate::every()
            };
            (name.to_string(), gate)
        })
        .collect();
    loop {
        let mut grew = false;
        for (from, to, gate) in &edges {
            let reached = gates.get(*from).cloned().unwrap_or_default();
            if reached.0.is_empty() {
                continue;
            }
            let through = reached.and(gate);
            if let Some(held) = gates.get_mut(*to) {
                grew |= held.or(&through);
            }
        }
        if !grew {
            break;
        }
    }
    for gate in gates.values_mut() {
        if gate.0.is_empty() {
            *gate = BuildGate::every();
        }
    }
    gates
}

/// The codecs the bodies of a set's chains are read by, or of the chains of a
/// document generated alone, each numbered by its place
/// in the order of the documents' names, with the builds it is read in
/// ([`BuildGate`]): those of the identities whose bodies it reads, every build
/// where one of them is known in every build, and of a set, those the codec's
/// module is compiled in besides ([`module_gates`]). A number is a `u8`, the
/// runtime's `NO_PLACE` the rank no codec reads: a chain of a set that reads
/// more than 255 codecs' bodies, one of whose codecs is past them, reads by a
/// type of its own codec's.
///
/// It holds besides the numbers of each chain that reads a body by them, by
/// rank, each distinct run once ([`Self::hold`]): laid end to end, they are
/// the table the type that reads the bodies prints, and each chain's admission
/// holds where its own run starts ([`Self::place_of`]).
///
/// And it holds which of the codecs a view of a chain added keeps a body as
/// the view of ([`Self::keeps`]): the type that reads the bodies prints one
/// sum of the places such views are kept in, so every view hands the walk of
/// its chain a keep of one type, and what a view keeps asks for no instance of
/// the walker (docs/adr/0225, D7, amendment of 2026-12-25). Of those it holds
/// which have a view read by its value read ([`Self::keeps_by_value`]), a fact
/// of the codec's model, which the type that reads the bodies names no import
/// of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NumberedBodies {
    /// Each codec, by its document's name.
    codecs: BTreeMap<String, BuildGate>,
    /// The codecs whose view the view of a chain added keeps a body as, by
    /// their documents' names.
    kept: BTreeSet<String>,
    /// Those of [`Self::kept`] whose view is read by its value read
    /// ([`CodecModel::view_is_read_by_value`]).
    kept_by_value: BTreeSet<String>,
    /// The numbers of each chain that reads a body, by rank, each distinct run
    /// once, in their order.
    runs: BTreeSet<Vec<u8>>,
    /// Whether an admission set of a chain added names the codec of a body,
    /// so the read of a body asks the set it is judged by.
    chosen_by_sets: bool,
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
        for read in &chain.reads {
            let read_in = read
                .feature
                .as_ref()
                .map_or_else(BuildGate::every, |feature| {
                    BuildGate::any_of(std::iter::once(feature))
                });
            for alias in read.document.iter().chain(&read.sets) {
                let Some(document) = document_of(alias) else {
                    continue;
                };
                self.codecs.entry(document).or_default().or(&read_in);
            }
            if read.kept {
                self.kept
                    .extend(read.document.as_deref().and_then(&document_of));
            }
            self.chosen_by_sets |= !read.sets.is_empty();
        }
    }

    /// Whether an admission set of a chain added names the codec of a body
    /// (`ChainBodies::CHOSEN_BY_SETS`, docs/adr/0225, D7, seventh
    /// amendment): where none does, the read of a body asks no set.
    pub(crate) fn chosen_by_sets(&self) -> bool {
        self.chosen_by_sets
    }

    /// Whether the view of a chain added keeps a body as the view of the codec
    /// whose document is named `document` ([`KnownBodyAliases::kept`]).
    pub(crate) fn keeps(&self, document: &str) -> bool {
        self.kept.contains(document)
    }

    /// Whether the view a body is kept as, of the codec whose document is named
    /// `document`, is read by its value read, so the place that keeps it stores
    /// it whole and makes no default of it first (docs/adr/0227, amendment of
    /// 2026-12-18): `false` of one read into its place, and where the codecs
    /// numbered are those of no set ([`Self::know_the_views`]).
    pub(crate) fn keeps_by_value(&self, document: &str) -> bool {
        self.kept_by_value.contains(document)
    }

    /// Note which of the codecs a body is kept as the view of have a view read
    /// by its value read, by the models of the codecs of `set`.
    fn know_the_views(&mut self, set: &[SetCodec<'_>]) {
        self.kept_by_value = set
            .iter()
            .filter(|member| {
                self.kept.contains(&member.codec.name) && member.codec.view_is_read_by_value()
            })
            .map(|member| member.codec.name.clone())
            .collect();
    }

    /// Each codec read only in the builds its module is compiled in, by the
    /// name of its document (`module_gates`).
    fn compiled_in(&mut self, gates: &BTreeMap<String, BuildGate>) {
        for (document, read_in) in &mut self.codecs {
            if let Some(compiled) = gates.get(document) {
                *read_in = read_in.and(compiled);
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
            .filter(|number| *number != NO_BODY)
    }

    /// The number of the codec the body of each rank of `chain` is read by,
    /// by rank, as its document reads it, [`NO_BODY`] where the document reads
    /// it by none: what the chain's admission holds (docs/adr/0225, D7,
    /// amendment of 2026-12-20). Each import alias is named by `document_of`
    /// as the name of the codec's document. `None` where a codec the chain or
    /// a set of its document reads a body by has no number here, so the chain
    /// reads by a type of its own.
    pub(crate) fn numbers_of(
        &self,
        chain: &ChainBodyReads,
        document_of: impl Fn(&str) -> Option<String>,
    ) -> Option<Vec<u8>> {
        for read in &chain.reads {
            for alias in read.document.iter().chain(&read.sets) {
                self.number_of(&document_of(alias)?)?;
            }
        }
        Some(self.ranks_of(chain, document_of))
    }

    /// The number of the codec the body of each rank of `chain` is read by, by
    /// rank, [`NO_BODY`] where its document reads it by none or by a codec
    /// with no number here; each import alias named by `document_of` as the
    /// name of the codec's document.
    pub(crate) fn ranks_of(
        &self,
        chain: &ChainBodyReads,
        document_of: impl Fn(&str) -> Option<String>,
    ) -> Vec<u8> {
        (0..chain.ranks)
            .map(|rank| {
                chain
                    .reads
                    .iter()
                    .find(|read| read.rank == rank)
                    .and_then(|read| read.document.as_deref())
                    .and_then(&document_of)
                    .and_then(|document| self.number_of(&document))
                    .unwrap_or(NO_BODY)
            })
            .collect()
    }

    /// Hold `numbers`, the number of the codec each rank of a chain that reads
    /// a body is read by: a run of the table, once however many chains hold
    /// it. A chain that reads none holds no run.
    pub(crate) fn hold(&mut self, numbers: Vec<u8>) {
        if !numbers.is_empty() {
            self.runs.insert(numbers);
        }
    }

    /// The table of the numbers of the codecs the bodies of the chains are
    /// read by (docs/adr/0225, D7, amendments of 2026-12-20): each run held
    /// ([`Self::hold`]) once, end to end, in their order, as the type that
    /// reads the bodies prints it (`ChainBodies::NUMBERS`).
    pub(crate) fn table(&self) -> Vec<u8> {
        self.runs.iter().flatten().copied().collect()
    }

    /// Where the run `numbers` starts in [`Self::table`], which the admission
    /// of a chain that holds it holds (`ChainAdmit::reading`); `None` where no
    /// chain holds it, or it starts past the places a `u16` holds beside the
    /// runtime's `NO_BODIES`, which a chain reads by a type of its own.
    pub(crate) fn place_of(&self, numbers: &[u8]) -> Option<u16> {
        let mut at = 0usize;
        for run in &self.runs {
            if run.as_slice() == numbers {
                return u16::try_from(at).ok().filter(|at| *at != NO_BODIES);
            }
            at += run.len();
        }
        None
    }

    /// Each codec, in the order of its number, with the builds it is read in.
    pub(crate) fn codecs(&self) -> impl Iterator<Item = (&str, &BuildGate)> {
        self.codecs
            .iter()
            .map(|(document, read_in)| (document.as_str(), read_in))
    }
}

/// The codecs the chains of a set read their bodies by, numbered once for the
/// set ([`NumberedBodies`]), and the entry codecs one of whose chains reads a
/// body, by name: every chain over one of them that states an admission reads
/// by the set's type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetChainBodies {
    /// The entry codecs one of whose chains reads a body, by name.
    reading: BTreeSet<String>,
    /// The codecs the set's chains read their bodies by, and the table of
    /// their numbers.
    bodies: NumberedBodies,
}

impl SetChainBodies {
    /// The codecs the chains of `set` read their bodies by: each chain of a
    /// codec generated with its view, whose scan reads the bodies, and whose
    /// entry codec is one of the set, numbered once for the set, whose module
    /// of shared bodies prints the type that reads them (docs/adr/0225, D6 and
    /// D7, fifth amendment). Each codec is read only in the builds its module
    /// is compiled in ([`module_gates`]), since the module of shared bodies
    /// names it in every build. A set one of whose codecs bears the name of
    /// that module has no room for it ([`crate::forge::shared_bodies::names_the_module`]),
    /// and numbers none: each of its codecs reads by a type of its own.
    pub(crate) fn count(set: &[SetCodec<'_>]) -> Self {
        if crate::forge::shared_bodies::names_the_module(set) {
            return Self::default();
        }
        let mut reading: BTreeSet<String> = BTreeSet::new();
        let mut bodies = NumberedBodies::default();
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
                bodies.add(&reads, |alias| parent.imports.get(alias).cloned());
                // A chain one of whose codecs is a codec of the document's
                // imports reads by the set's codecs, and so does every chain
                // over its entry that states an admission.
                let numbers_a_codec = reads.reads.iter().any(|read| {
                    read.document
                        .iter()
                        .chain(&read.sets)
                        .any(|alias| parent.imports.contains_key(alias))
                });
                if numbers_a_codec {
                    reading.insert(entry.codec.name.clone());
                }
            }
        }
        // The numbers of each chain whose codecs are numbered, once they all
        // are: the runs of the set's table.
        for parent in set.iter().filter(|member| member.views) {
            for field in &parent.codec.fields {
                let Some(entry) = crate::forge::codec_totality::child_alias(field)
                    .and_then(|alias| parent.imports.get(alias))
                    .and_then(|name| set.iter().find(|member| &member.codec.name == name))
                else {
                    continue;
                };
                if !reading.contains(&entry.codec.name) {
                    continue;
                }
                let Some(reads) = chain_body_reads(parent.codec, field, &entry.codec.fields) else {
                    continue;
                };
                if let Some(numbers) =
                    bodies.numbers_of(&reads, |alias| parent.imports.get(alias).cloned())
                {
                    bodies.hold(numbers);
                }
            }
        }
        if !reading.is_empty() {
            bodies.compiled_in(&module_gates(set));
            bodies.know_the_views(set);
        }
        Self { reading, bodies }
    }

    /// The codecs the chains of the set read their bodies by, where a chain
    /// over the entry codec `entry` reads by them: `None` where no chain of
    /// the set over `entry` reads a body, or the set is a set of one.
    pub(crate) fn of(&self, entry: &str) -> Option<&NumberedBodies> {
        self.reading.contains(entry).then_some(&self.bodies)
    }

    /// The codecs the chains of the set read their bodies by, which the set's
    /// module of shared bodies prints: `None` where none of them reads one.
    pub(crate) fn set(&self) -> Option<&NumberedBodies> {
        (!self.reading.is_empty()).then_some(&self.bodies)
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
                    kept: false,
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
    }

    /// Bodies a set reads only where a set of a chain added names the codec of
    /// one of its bodies: chains whose documents alone name codecs leave the
    /// read of a body asking no set, and one chain a set names a codec for
    /// makes every body of the type asked of its set.
    ///
    /// Turns red where `NumberedBodies::add` marks bodies a set chooses from a
    /// codec the document names, or leaves a set's codec unmarked.
    #[test]
    fn bodies_a_set_names_no_codec_of_are_read_without_asking_a_set() {
        let mut bodies = NumberedBodies::default();
        bodies.add(&chain(&[(0, None, Some("zid"), &[])]), document_of);
        assert!(!bodies.chosen_by_sets());
        bodies.add(&chain(&[(1, None, None, &["info"])]), document_of);
        assert!(bodies.chosen_by_sets());
        bodies.add(&chain(&[(2, None, Some("info"), &[])]), document_of);
        assert!(bodies.chosen_by_sets());
    }

    /// The codecs a view of the set keeps a body as the view of are those a
    /// kept identity's document names, by their documents' names, whichever
    /// chain keeps one: not one another chain reads a body of the same rank
    /// by, one a set names for a kept identity, or one an alias names no codec
    /// of the set by.
    ///
    /// Turns red where `NumberedBodies::add` takes the codec a set names for
    /// a kept identity as one its body is kept as, forgets the codec one
    /// chain keeps where a later chain keeps none, or takes the codec of an
    /// identity the view keeps no body of.
    #[test]
    fn the_codecs_a_body_is_kept_as_the_view_of_are_those_a_kept_identity_s_document_names() {
        let mut keeping = chain(&[
            (0, None, Some("zid"), &["info"]),
            (1, None, Some("unit"), &[]),
            (2, None, Some("unknown"), &[]),
        ]);
        keeping.reads[0].kept = true;
        keeping.reads[2].kept = true;
        let mut bodies = NumberedBodies::default();
        bodies.add(&keeping, document_of);
        bodies.add(&chain(&[(0, None, Some("zid"), &[])]), document_of);
        let kept: Vec<&str> = bodies
            .codecs()
            .map(|(document, _)| document)
            .filter(|document| bodies.keeps(document))
            .collect();
        assert_eq!(kept, ["codec_zid"]);
        assert!(!bodies.keeps("codec_unknown"));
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
        let read_in: Vec<(&str, Option<String>)> = bodies
            .codecs()
            .map(|(document, read_in)| (document, read_in.predicate()))
            .collect();
        assert_eq!(
            read_in,
            [
                (
                    "codec_gated",
                    Some(r#"any(feature = "one", feature = "two")"#.to_string())
                ),
                ("codec_open", None),
            ]
        );
    }

    /// The number of each rank of a chain is the number of the codec its
    /// document reads that rank's body by, `NO_BODY` where it reads by none;
    /// a chain one of whose codecs, a set's among them, has no number reads by
    /// a type of its own.
    ///
    /// Turns red where `NumberedBodies::numbers_of` numbers a rank by a codec
    /// a set names rather than the document, gives a rank no codec reads a
    /// number, or numbers a chain one of whose codecs it does not hold.
    #[test]
    fn a_chain_s_admission_holds_the_number_of_the_codec_of_each_rank() {
        let mut bodies = NumberedBodies::default();
        let reading = chain(&[
            (1, None, Some("zid"), &["info"]),
            (3, None, None, &["info"]),
        ]);
        bodies.add(&reading, document_of);
        assert_eq!(
            bodies.numbers_of(&reading, document_of),
            Some(vec![NO_BODY, 1, NO_BODY, NO_BODY])
        );
        let elsewhere = chain(&[(0, None, Some("other"), &[])]);
        assert_eq!(bodies.numbers_of(&elsewhere, document_of), None);
        assert_eq!(bodies.ranks_of(&elsewhere, document_of), vec![NO_BODY; 4]);
        assert_eq!(
            table_numbers(&[1, NO_BODY]),
            ["1", "::sce_forge_runtime::codec::NO_PLACE"]
        );
    }

    /// The numbers of the chains over one entry are one table, each distinct
    /// run once, end to end in their order, and each run's place is where it
    /// starts there; a run no chain holds, and a chain that reads none, has
    /// no place (docs/adr/0225, D7, amendment of 2026-12-20).
    ///
    /// Turns red where `NumberedBodies::hold` keeps a run twice or keeps an
    /// empty one, `NumberedBodies::table` lays the runs otherwise, or
    /// `NumberedBodies::place_of` answers another place than the run's start.
    #[test]
    fn the_numbers_of_the_chains_over_one_entry_are_one_table_each_run_once() {
        let mut bodies = NumberedBodies::default();
        bodies.hold(vec![1, NO_BODY]);
        bodies.hold(vec![0, NO_BODY, 1]);
        bodies.hold(vec![1, NO_BODY]);
        bodies.hold(Vec::new());
        assert_eq!(bodies.table(), [0, NO_BODY, 1, 1, NO_BODY]);
        assert_eq!(bodies.place_of(&[0, NO_BODY, 1]), Some(0));
        assert_eq!(bodies.place_of(&[1, NO_BODY]), Some(3));
        assert_eq!(bodies.place_of(&[1]), None);
        assert_eq!(bodies.place_of(&[]), None);
    }

    /// A table of numbers past the places a `u16` holds beside `NO_BODIES`
    /// places none of the runs that start past them.
    ///
    /// Turns red where `NumberedBodies::place_of` places a run whose start no
    /// `u16` below `NO_BODIES` holds.
    #[test]
    fn a_run_past_the_places_a_u16_holds_has_no_place() {
        let mut bodies = NumberedBodies::default();
        let long = vec![0u8; usize::from(NO_BODIES) - 1];
        bodies.hold(long.clone());
        bodies.hold(vec![1]);
        bodies.hold(vec![2, 2]);
        assert_eq!(bodies.place_of(&long), Some(0));
        assert_eq!(bodies.place_of(&[1]), Some(NO_BODIES - 1));
        assert_eq!(bodies.place_of(&[2, 2]), None);
    }

    /// Builds held as conjunctions of features: any and all of them print as
    /// a Rust `cfg` predicate, every build as none, and a conjunction another
    /// holds is dropped, so a gate prints the same whichever way it was made.
    ///
    /// Turns red where `BuildGate::and` or `BuildGate::or` loses a build or
    /// keeps a conjunction another holds, or `BuildGate::predicate` prints a
    /// gate as another.
    #[test]
    fn a_build_gate_prints_as_the_cfg_of_the_builds_it_holds() {
        let one = || BuildGate::any_of(&["one".to_string()]);
        let two = || BuildGate::any_of(&["two".to_string()]);
        assert_eq!(BuildGate::every().predicate(), None);
        assert_eq!(one().predicate().as_deref(), Some(r#"feature = "one""#));
        assert_eq!(
            one().and(&two()).predicate().as_deref(),
            Some(r#"all(feature = "one", feature = "two")"#)
        );
        let mut either = one();
        assert!(either.or(&two()));
        assert_eq!(
            either.predicate().as_deref(),
            Some(r#"any(feature = "one", feature = "two")"#)
        );
        // One alone holds one and two: the gate is one.
        let mut absorbed = one();
        assert!(!absorbed.or(&one().and(&two())));
        assert_eq!(absorbed, one());
        assert_eq!(BuildGate::every().and(&one()), one());
        let mut every = one();
        assert!(every.or(&BuildGate::every()));
        assert!(every.is_every());
    }
}
