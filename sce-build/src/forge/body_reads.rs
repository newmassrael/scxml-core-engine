// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How many sites of a generated codec set read each codec's body, which is what
//! decides whether the function that reads the body is kept out of line
//! (docs/adr/0137).
//!
//! A body read from one site is best left to the compiler: kept out of line it
//! is a call frame its one caller pays for and a function the caller cannot
//! inline, and the copy it would save does not exist. A body the set reads from
//! two sites or more (an arm two dispatching codecs share, a body several codecs
//! embed, the entry of a list a view both scans and walks) is one function, out
//! of line, so it is not copied into each site. A site is a call in the code the
//! set generates, not a call a consumer writes: the decode a consumer calls is
//! the codec's own wrapper, which a consumer's build inlines or not as it calls
//! it.
//!
//! What a set reads is a fact of the set, not of one document: a document does
//! not know which documents import it. It is counted once, here, from the
//! codecs of the set and the codec each of their imports names
//! ([`BodyReadSites::count`]), and handed to the generation of each codec
//! ([`crate::compile_options::ForgeCompileOptions::body_reads`]). A document generated alone is a
//! set of one, which reads no body of its own.
//!
//! Which reads are on a build's hot path is not a fact of the set but of the
//! build's workload, which neither a document nor the generator knows: the
//! build names the codecs its hot path reads ([`InlineDecode::Codecs`],
//! docs/adr/0139), each by its document's stem or by an alias an import of the
//! set gives it, checked against the set ([`BodyReadSites::hot_codecs`]) so a
//! name that is no codec of it, or names two, is refused.
//!
//! Naming a codec hot says nothing of its chains: each is walked as every
//! other chain over its entry codec is, by the walk its set shares, and the read
//! of its codec, held in place or not, holds the call of that walk. The one
//! entry that ends nearly every frame of a hot path may be read before that
//! call, where it is told by the frame's next byte: a second copy of one
//! entry's read, so a build asks for it by the chain's own name,
//! `<codec>.<chain>` ([`BodyReadSites::inline_chains`], docs/adr/0225, D7,
//! fifteenth amendment), of a codec on its hot path or off it. It then stands
//! in the reads of that codec's own view, whoever calls them, and of the views
//! read by one body with it whose chain admits alike: no parent of it need be
//! named, and no other sibling of it grows.
//!
//! Hotness is a property of a site, the read of one codec's body inside
//! another's, not of a codec (docs/adr/0140): the body of a codec the build
//! names is hot, and so is every read a hot body makes, through the codecs it
//! reads, transitively ([`HotCodecs`]). Every body is printed in its entry
//! points, whose reads are cold sites and call the entry points of what it
//! holds, and which keep the rule of the cold sites that call them
//! ([`BodyReadForms`]); a hot body is printed a second time, from the same
//! text, as forms held in place where they are called, which every hot site
//! calls and whose reads call the forms held in place of what it holds. A body
//! read from a hot and from a cold site so has its code once in each hot site
//! and once in its entry point, and a cold read of it expands no hot body. The
//! walk of a list is a cold site whatever the body that holds the list: a read
//! a consumer makes after the frame is read.

use crate::document_source::DocumentLabel;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use crate::forge::codec_totality;
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::model::{CodecField, CodecModel, ForgeDocument, ForgeKind};
use crate::forge::shared_admissions::SetAdmissions;
use crate::forge::shared_chain_bodies::{NumberedBodies, SetChainBodies};
use crate::forge::shared_head_writes::SetHeadWrites;
use crate::forge::shared_scans::SetScans;
use crate::forge::shared_view_reads::SetViewReads;
use crate::forge::size_model::{self, CodecShape, CodecSize, SetShapes, SizeModel};
use crate::forge::stdlib;

/// The sites of a set that read one codec's body, by the function each calls.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BodyReads {
    /// The sites that call the codec's eager body read: `read_into` of a codec
    /// that reads into its destination, `read` of one built as a value. A codec
    /// that is its own view (`{Codec}View` an alias of `{Codec}`) is read by
    /// the views of the set through the same function, so their sites are
    /// counted here too.
    pub eager: u32,
    /// The sites that call the `read_with` of a codec's view of its own.
    pub view: u32,
}

impl BodyReads {
    /// These sites and `other`'s.
    fn and(self, other: Self) -> Self {
        Self {
            eager: self.eager + other.eager,
            view: self.view + other.view,
        }
    }

    /// The sites a view reads a codec's body at, `sites` of them: of the
    /// codec's view where it has one of its own (`has_own_view`), and else of
    /// its eager body read, which a codec that is its own view is read by.
    fn of_a_view(sites: u32, has_own_view: bool) -> Self {
        if has_own_view {
            Self {
                eager: 0,
                view: sites,
            }
        } else {
            Self {
                eager: sites,
                view: 0,
            }
        }
    }

    /// These sites but `other`'s, a part of them.
    fn but(self, other: Self) -> Self {
        Self {
            eager: self.eager.saturating_sub(other.eager),
            view: self.view.saturating_sub(other.view),
        }
    }
}

/// A codec of a generated set, with what the count reads of it beside its
/// model.
#[derive(Debug, Clone, Copy)]
pub struct SetCodec<'a> {
    /// The codec.
    pub codec: &'a CodecModel,
    /// The name of the codec each import alias of [`Self::codec`] names.
    pub imports: &'a BTreeMap<String, String>,
    /// The imports [`Self::codec`]'s document declares, as it declares them.
    pub import_decls: &'a [crate::forge::model::ForgeImport],
    /// Whether the codec is generated with its view (`generate --views`), whose
    /// read reads the view of each codec it holds.
    pub views: bool,
    /// Why no table states the codec's forms whatever the build's lists, as its
    /// Rust generation answers it (docs/adr/0180, D1), which the size model
    /// reads (docs/adr/0203); `None` where one does.
    pub table_refused: Option<&'a str>,
    /// Whether the codec's Rust generation prints the writes before its
    /// variant's body as a function of their own (docs/adr/0126) that names
    /// nothing of the codec but the fields it is handed, so that the codecs of
    /// the set whose heads are one shape may write them by one body
    /// (docs/adr/0225, D5).
    pub head_apart: bool,
    /// Whether a Rust value of the codec holds the fields its gates decide
    /// together in a type of the codec's own (docs/adr/0065 §6 R4b), which a
    /// read of its view makes and no read of another codec's view does, so no
    /// other codec's view is read by one body with it (docs/adr/0225, D4).
    pub grouped: bool,
}

/// The sites of a generated set that read each of its codecs' bodies, by the
/// codec's name, the sites of each body that read each codec it holds, the name
/// of every codec of the set and the codecs each import alias of it names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BodyReadSites {
    /// The sites that read each codec's body; a codec no site reads has no
    /// entry.
    reads: BTreeMap<String, BodyReads>,
    /// The sites of each codec's body that read each codec it holds, by the
    /// holder's name and then the held codec's: the edges the hot closure is
    /// walked along (docs/adr/0140). The walk of a list is no site of the body
    /// that holds the list. A codec that reads no body has no entry.
    children: BTreeMap<String, BTreeMap<String, BodyReads>>,
    /// The name of every codec of the set, read by a site of it or not.
    codecs: BTreeSet<String>,
    /// The codecs of the set each import alias of a codec of the set names, by
    /// the alias: one, unless two imports give one alias to two codecs.
    aliases: BTreeMap<String, BTreeSet<String>>,
    /// The chains of each codec of the set, by the codec's name and then the
    /// chain field's: what a build may name for its last entry to be read in
    /// place ([`Self::inline_chains`]).
    chains: BTreeMap<String, BTreeMap<String, SetChain>>,
    /// What each chain of the set admits, and which admit alike
    /// (docs/adr/0225, D1).
    admissions: SetAdmissions,
    /// What the size model reads of each codec of the set, by its name
    /// (docs/adr/0203).
    shapes: BTreeMap<String, CodecShape>,
    /// The codecs the chains of the set read their bodies by, numbered once
    /// for each entry codec (docs/adr/0225, D7, amendment of 2026-12-20).
    pub chain_bodies: SetChainBodies,
    /// Whether the module of shared bodies prints the tables of the chains of
    /// the set's codecs (docs/adr/0225, D7, fifth amendment): a set of two
    /// codecs or more, none of which bears the name of that module.
    chain_tables: bool,
    /// The codecs of the set whose views are read alike, each shape read by
    /// one body (docs/adr/0225, D4), each of whose chains is scanned by a
    /// table two chains of the set state and judged by an admission two
    /// chains state or by none (D1 and D3).
    view_reads: SetViewReads,
    /// The sites of the set that write each codec, by its name: each arm and
    /// default arm of a variant, each embedded body and each list that holds
    /// it (docs/adr/0219, amendment of 2026-12-13). A codec no site writes has
    /// no entry.
    writes: BTreeMap<String, u32>,
    /// The codecs of the set whose heads are written alike, each shape written
    /// by one body (docs/adr/0225, D5).
    head_writes: SetHeadWrites,
}

/// A chain of a codec of a generated set, as the count reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SetChain {
    /// How the codec's view walks the chain.
    walk: ChainWalk,
    /// The codec of the set its entries are, where the set holds it.
    entry: Option<String>,
    /// The site of the entry's body the view's scan of the chain is: the scan
    /// alone, not the eager read of the chain nor the walk of its list. None
    /// where the codec is generated without its view.
    scan: BodyReads,
    /// Why no site of the chain could read its last entry in place, `None`
    /// where one could: a fact of the chain and its entry codec, whatever the
    /// build names.
    unread_in_place: Option<NoSoleLast>,
}

/// How the view of a codec of a set walks a chain of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChainWalk {
    /// By the rule of the chain's site (docs/adr/0225, D7): the walk every
    /// chain over its entry codec shares, before which a site its build names
    /// reads the one last entry of the chain in place.
    BySiteRule,
    /// By a rule that is a type of the chain's own, since its scan is no table
    /// (docs/adr/0173, decision 4).
    ByOwnRule,
    /// By none: the codec is generated without its view.
    WithoutView,
}

impl SetChain {
    /// The chain `field` of the codec `parent` of `set`.
    fn of(set: &[SetCodec<'_>], parent: &SetCodec<'_>, field: &CodecField) -> Self {
        let entry = codec_totality::child_alias(field)
            .and_then(|alias| parent.imports.get(alias))
            .and_then(|name| set.iter().find(|member| &member.codec.name == name));
        let scanned_by_a_table = entry.is_some_and(|entry| {
            crate::forge::chain_scan::chain_shared_scan(
                field,
                &entry.codec.fields,
                entry.codec.flag_inputs.len(),
            )
            .is_some()
        });
        let unread_in_place = entry.and_then(|entry| {
            crate::forge::chain_scan::chain_unread_in_place(
                field,
                &entry.codec.fields,
                entry.codec.flag_inputs.len(),
            )
        });
        Self {
            walk: match (parent.views, scanned_by_a_table) {
                (false, _) => ChainWalk::WithoutView,
                (true, true) => ChainWalk::BySiteRule,
                (true, false) => ChainWalk::ByOwnRule,
            },
            entry: entry.map(|entry| entry.codec.name.clone()),
            scan: match entry {
                Some(entry) if parent.views => BodyReads::of_a_view(1, entry.codec.has_own_view()),
                _ => BodyReads::default(),
            },
            unread_in_place,
        }
    }
}

impl BodyReadSites {
    /// The sites that read the body of the codec named `codec`: none where the
    /// set reads it nowhere, or holds no codec of that name.
    pub fn of(&self, codec: &str) -> BodyReads {
        self.reads.get(codec).copied().unwrap_or_default()
    }

    /// Whether the set holds a codec named `codec`.
    pub fn holds(&self, codec: &str) -> bool {
        self.codecs.contains(codec)
    }

    /// The codecs of the set named by `names`, which a build names because its
    /// hot path reads them, and every codec a hot body reads, transitively
    /// (docs/adr/0139, docs/adr/0140), with no codec kept printed: what
    /// [`Self::build_lists`] makes, the one way a [`HotCodecs`] is made, so
    /// a name reaches a generation only once the set it names a codec of has
    /// been asked.
    ///
    /// A codec is named by its document's stem, the name the count keeps it
    /// by, or by an alias an import of the set gives it; both resolve to the
    /// one codec. A name that is no codec of the set is refused
    /// (`codegen/inline-decode-codec-not-in-set`), and so is one that names two
    /// (`codegen/inline-decode-codec-ambiguous`), the first such one as the
    /// names are given: a name misspelt or read as another codec would
    /// otherwise leave the hot read it meant out of line, and the build would
    /// measure the slower image with no word said of why. A name given twice,
    /// or a codec given by its stem and by an alias, is one codec.
    pub fn hot_codecs<I>(&self, names: I) -> Result<HotCodecs, ForgeError>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        self.build_lists(names, core::iter::empty::<&str>())
    }

    /// [`Self::build_lists`], each cold codec priced in each of its forms by
    /// `model` in place of the stated one ([`SizeModel::THIRTY_TWO_BIT`]): a build
    /// whose size ledger refits the model hands its own (docs/adr/0203).
    pub fn build_lists_sized<I, J>(
        &self,
        hot: I,
        printed: J,
        model: &SizeModel,
    ) -> Result<HotCodecs, ForgeError>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
        J: IntoIterator,
        J::Item: AsRef<str>,
    {
        let mut lists = self.build_lists(hot, printed)?;
        let held = &mut *lists.held;
        held.sized = self.sized(&held.bodies, &held.printed, model);
        held.model = *model;
        Ok(lists)
    }

    /// The size model's answer for each codec of the set off the hot path
    /// `bodies` that the build does not keep printed (`printed`), under
    /// `model` (docs/adr/0203).
    fn sized(
        &self,
        bodies: &BTreeSet<String>,
        printed: &BTreeSet<String>,
        model: &SizeModel,
    ) -> BTreeMap<String, CodecSize> {
        let cold: BTreeSet<String> = self
            .codecs
            .iter()
            .filter(|codec| !bodies.contains(*codec) && !printed.contains(*codec))
            .cloned()
            .collect();
        let held: BTreeMap<String, BTreeSet<String>> = self
            .children
            .iter()
            .map(|(holder, held)| (holder.clone(), held.keys().cloned().collect()))
            .collect();
        size_model::choose(
            &SetShapes {
                shapes: &self.shapes,
                held: &held,
                cold: &cold,
                kept_printed: printed,
            },
            model,
        )
    }

    /// The build's two lists of the set's codecs (docs/adr/0180, D1): its hot
    /// roots `hot`, as [`Self::hot_codecs`] reads them, and the codecs
    /// `printed` it keeps printed off its hot path, checked against the set as
    /// the hot roots are, each refusal naming the list the name was given in
    /// ([`BuildCodecList`]). Every other codec of the set is a table where its
    /// forms allow ([`HotCodecs::is_table`]). A list of hot roots that names no
    /// codec is a declaration too: no read of the set is hot. Each such codec is
    /// priced in each of its forms by the stated size model
    /// ([`HotCodecs::size_of`], docs/adr/0203).
    pub fn build_lists<I, J>(&self, hot: I, printed: J) -> Result<HotCodecs, ForgeError>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
        J: IntoIterator,
        J::Item: AsRef<str>,
    {
        let mut named = BTreeSet::new();
        for name in hot {
            named.insert(self.resolve(name.as_ref(), BuildCodecList::HotRoots)?);
        }
        let mut kept_printed = BTreeSet::new();
        for name in printed {
            kept_printed.insert(self.resolve(name.as_ref(), BuildCodecList::Printed)?);
        }
        // The hot bodies: the codecs named, and each codec a hot body reads.
        let mut bodies: BTreeSet<String> = BTreeSet::new();
        let mut pending: Vec<&str> = named.iter().map(String::as_str).collect();
        while let Some(codec) = pending.pop() {
            if !bodies.insert(codec.to_string()) {
                continue;
            }
            if let Some(held) = self.children.get(codec) {
                pending.extend(held.keys().map(String::as_str));
            }
        }
        let sites = self.hot_sites(&bodies);
        let model = SizeModel::default();
        let sized = self.sized(&bodies, &kept_printed, &model);
        Ok(HotCodecs {
            held: Box::new(BuildLists {
                named,
                bodies,
                sites,
                inline_chains: BTreeMap::new(),
                printed: kept_printed,
                sized,
                model,
            }),
        })
    }

    /// The sites of the hot bodies `bodies` that read each codec, which call
    /// the forms held in place and not the entry points. The scan of a chain
    /// of one is none, whatever chains the build names: it is the call of the
    /// walk its set shares, which reads each entry by its entry point wherever
    /// it is called from (docs/adr/0225, D7, eleventh amendment), and a site
    /// that reads its last entry in place holds that call still (fifteenth
    /// amendment). A chain walked by a rule of its own type is scanned at its
    /// site, so its scan is one (docs/adr/0140).
    fn hot_sites(&self, bodies: &BTreeSet<String>) -> BTreeMap<String, BodyReads> {
        let mut sites: BTreeMap<String, BodyReads> = BTreeMap::new();
        for body in bodies {
            for (codec, reads) in self.children.get(body).into_iter().flatten() {
                let hot = sites.entry(codec.clone()).or_default();
                *hot = hot.and(*reads);
            }
            for chain in self.chains.get(body).into_iter().flat_map(BTreeMap::values) {
                match chain.walk {
                    ChainWalk::BySiteRule => {}
                    ChainWalk::ByOwnRule | ChainWalk::WithoutView => continue,
                }
                if let Some(hot) = chain.entry.as_ref().and_then(|entry| sites.get_mut(entry)) {
                    *hot = hot.but(chain.scan);
                }
            }
        }
        sites
    }

    /// The lists `lists` of this set, the last entry of each chain `chains`
    /// names read in place besides (`--inline-chain`, docs/adr/0225, D7,
    /// fifteenth amendment): the reads of the chain's codec's own view
    /// (`read_with`, `read_into_with`) by the document's own set, whoever calls
    /// them, compare the frame's next byte with the first byte of the one entry
    /// that nearly always ends the chain, and read that entry themselves where
    /// it is there. Every other frame is read by the one walk the chains of the
    /// set share, as every frame of a chain no build names is, one of a hot
    /// codec included, so no read holds a loop, and what the one entry costs is
    /// asked for by the name of the site that holds it, which the constant of
    /// the site's rule says in the generated source.
    ///
    /// The codec need not be hot, and naming its chain makes it none: no read
    /// that holds it changes. Where it is hot, by its own name or by a hot body
    /// that holds it, its forms held in place, which are a second copy of its
    /// reads in each hot site by that alone, hold the entry's read too. A codec
    /// off the hot path is kept printed, as a build's list of those it keeps
    /// printed keeps one ([`HotCodecs::printed`]): a table is read by the
    /// runtime's interpreter, which holds no site an entry could be read at.
    ///
    /// The views of a shape are read by one body (docs/adr/0225, D4), so a name
    /// reaches each view the build prints alike with the one it names whose
    /// chain admits alike ([`Self::admit_alike`]): the same rule, handed to the
    /// one body, and so no second read of it. The generation of each view asks
    /// that, which knows the forms its build prints.
    ///
    /// A chain is named `<codec>.<chain>`: its codec as a build names one of
    /// the set, by its document's stem or an alias an import of the set gives
    /// it, each refused as [`Self::build_lists`] refuses it, and its field in
    /// that codec. A name that names no chain, one no rule of its site walks,
    /// and one of a chain that has no such entry ([`NoSoleLast`]), as one that
    /// knows several identities or none has not, is refused
    /// (`codegen/inline-chain-not-walkable`, [`InlineChainRefused`]): the name
    /// would otherwise ask for a read the build does not print, with no word
    /// said. A chain named twice is one chain.
    pub fn inline_chains<I>(&self, mut lists: HotCodecs, chains: I) -> Result<HotCodecs, ForgeError>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        let held = &mut *lists.held;
        for name in chains {
            let name = name.as_ref();
            let refused = |why: InlineChainRefused| {
                ForgeError::from(GenerateError::CodegenInlineChainNotWalkable {
                    chain: name.to_string(),
                    why,
                })
            };
            let Some((codec, field)) = name.rsplit_once('.') else {
                return Err(refused(InlineChainRefused::NoChainOfACodec));
            };
            let codec = self.resolve(codec, BuildCodecList::InlineChains)?;
            let chains = self.chains.get(&codec);
            let Some(chain) = chains.and_then(|chains| chains.get(field)) else {
                return Err(refused(InlineChainRefused::NotOfTheCodec {
                    chains: chains
                        .into_iter()
                        .flat_map(|chains| chains.keys().cloned())
                        .collect(),
                    codec,
                }));
            };
            match chain.walk {
                ChainWalk::BySiteRule => {
                    if let Some(why) = chain.unread_in_place {
                        return Err(refused(InlineChainRefused::NoSoleLast { codec, why }));
                    }
                    if !held.bodies.contains(&codec) {
                        held.printed.insert(codec.clone());
                    }
                    held.inline_chains
                        .entry(codec)
                        .or_default()
                        .insert(field.to_string());
                }
                ChainWalk::ByOwnRule => {
                    return Err(refused(InlineChainRefused::WalkedByItsOwnRule { codec }));
                }
                ChainWalk::WithoutView => {
                    return Err(refused(InlineChainRefused::WithoutView { codec }));
                }
            }
        }
        held.sized = self.sized(&held.bodies, &held.printed, &held.model);
        Ok(lists)
    }

    /// Whether two chains of the set, each named by its codec and its field,
    /// are over one entry codec and state one admission.
    pub fn admit_alike(&self, one: (&str, &str), other: (&str, &str)) -> bool {
        let entry_of =
            |(codec, chain): (&str, &str)| self.chains.get(codec)?.get(chain)?.entry.as_deref();
        entry_of(one).is_some()
            && entry_of(one) == entry_of(other)
            && self.admissions.alike(one, other)
    }

    /// The one codec of the set `name` names, its document's stem or an alias
    /// an import of the set gives it, or the refusal of a name that names none
    /// or two.
    fn resolve(&self, name: &str, list: BuildCodecList) -> Result<String, ForgeError> {
        let mut named: BTreeSet<&str> = self
            .aliases
            .get(name)
            .map(|codecs| codecs.iter().map(String::as_str).collect())
            .unwrap_or_default();
        if self.holds(name) {
            named.insert(name);
        }
        let mut found = named.iter();
        match (found.next(), found.next()) {
            (Some(codec), None) => Ok((*codec).to_string()),
            (None, _) => Err(ForgeError::from(
                GenerateError::CodegenInlineDecodeCodecNotInSet {
                    codec: name.to_string(),
                    set: self.codecs.iter().cloned().collect(),
                    list,
                },
            )),
            (Some(_), Some(_)) => Err(ForgeError::from(
                GenerateError::CodegenInlineDecodeCodecAmbiguous {
                    name: name.to_string(),
                    codecs: named.iter().map(|codec| (*codec).to_string()).collect(),
                    list,
                },
            )),
        }
    }

    /// Count, for each codec `set` imports, the sites of the set that read its
    /// body: the one count of the set's import graph (docs/adr/0137).
    ///
    /// Each arm of a variant and its default arm is a site, and so is each
    /// embedded body; a list's entry (`<sce:repeat>`, `<sce:tlv-chain>`) is read
    /// at one site of the eager decode (its fill, or the rule of its chain) and
    /// at two of a view, the scan that counts the entries and the walk that
    /// yields them. A codec that is its own view is read by a parent's view
    /// through its eager body read, so those sites are counted as eager ones. An
    /// alias that names no codec of the set is no site of it.
    ///
    /// The sites are kept by the body that holds them too, which the hot
    /// closure is walked along, and each import alias by the codecs it names,
    /// which a build may name a codec by ([`Self::hot_codecs`]). A body holds
    /// every site but the walk of a list: a walk is a read a consumer makes of
    /// the list after the frame is read, by the entry's entry point, and no read
    /// the body makes, so a hot body makes it no hot site (docs/adr/0140).
    pub fn count(set: &[SetCodec<'_>]) -> Self {
        let codecs: BTreeSet<String> = set.iter().map(|member| member.codec.name.clone()).collect();
        // docs/adr/0203: what the size model reads of each codec.
        let shapes: BTreeMap<String, CodecShape> = set
            .iter()
            .map(|member| {
                (
                    member.codec.name.clone(),
                    CodecShape::of(member.codec, member.views, member.table_refused),
                )
            })
            .collect();
        let own_view: BTreeMap<&str, bool> = set
            .iter()
            .map(|member| (member.codec.name.as_str(), member.codec.has_own_view()))
            .collect();
        let mut sites: BTreeMap<String, BodyReads> = BTreeMap::new();
        let mut writes: BTreeMap<String, u32> = BTreeMap::new();
        let mut children: BTreeMap<String, BTreeMap<String, BodyReads>> = BTreeMap::new();
        let mut aliases: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for parent in set {
            let codec = parent.codec;
            // The name a build may give each codec of the set the parent
            // imports, beside its document's stem (docs/adr/0140).
            for (alias, name) in parent.imports {
                if own_view.contains_key(name.as_str()) {
                    aliases
                        .entry(alias.clone())
                        .or_default()
                        .insert(name.clone());
                }
            }
            // (alias, sites of the parent's view that read it, those of them
            // its body holds): a list's walk is no site of the body.
            let arms = codec
                .variant
                .iter()
                .flat_map(|v| v.arms.iter().chain(v.default_arm.iter()))
                .map(|arm| (arm.body_alias.as_str(), 1u32, 1u32));
            let fields = codec.fields.iter().filter_map(|f| {
                if let Some(alias) = f.embed_body_alias.as_deref() {
                    return Some((alias, 1u32, 1u32));
                }
                f.repeat_body_alias
                    .as_deref()
                    .or(f.tlv_chain_body_alias.as_deref())
                    .map(|alias| (alias, 2u32, 1u32))
            });
            for (alias, view_sites, body_view_sites) in arms.chain(fields) {
                let Some(name) = parent.imports.get(alias) else {
                    continue;
                };
                let Some(&has_own_view) = own_view.get(name.as_str()) else {
                    continue;
                };
                // The sites that read the body, and those the parent's body
                // holds: a codec that is its own view is read by a parent's
                // view through its eager read.
                let read_at = |view: u32| {
                    let eager = BodyReads { eager: 1, view: 0 };
                    if parent.views {
                        eager.and(BodyReads::of_a_view(view, has_own_view))
                    } else {
                        eager
                    }
                };
                let total = sites.entry(name.clone()).or_default();
                *total = total.and(read_at(view_sites));
                // The parent's printed write writes the codec once at each place
                // that holds it, a list's entries by one walk.
                *writes.entry(name.clone()).or_default() += 1;
                let held = children
                    .entry(codec.name.clone())
                    .or_default()
                    .entry(name.clone())
                    .or_default();
                *held = held.and(read_at(body_view_sites));
            }
        }
        let chains = set
            .iter()
            .map(|parent| {
                let chains = parent
                    .codec
                    .fields
                    .iter()
                    .filter(|field| field.is_tlv_chain())
                    .map(|field| (field.id.clone(), SetChain::of(set, parent, field)))
                    .collect();
                (parent.codec.name.clone(), chains)
            })
            .collect();
        let chain_bodies = SetChainBodies::count(set);
        let admissions = SetAdmissions::count(set, &chain_bodies);
        let scans = SetScans::count(set);
        Self {
            reads: sites,
            children,
            codecs,
            aliases,
            chains,
            shapes,
            view_reads: SetViewReads::count(set, &scans, &admissions),
            admissions,
            chain_tables: set.len() >= 2 && !crate::forge::shared_bodies::names_the_module(set),
            chain_bodies,
            writes,
            head_writes: SetHeadWrites::count(set),
        }
    }

    /// The sites of the set that write the codec named `codec`: none where the
    /// set writes it nowhere, or holds no codec of that name
    /// (docs/adr/0219, amendment of 2026-12-13).
    pub fn write_sites(&self, codec: &str) -> u32 {
        self.writes.get(codec).copied().unwrap_or_default()
    }

    /// The codecs of the set whose heads are written alike with `codec`'s,
    /// itself among them, in the order of their names (docs/adr/0225, D5);
    /// `None` where no other codec of the set's is.
    pub fn head_shape_group(&self, codec: &str) -> Option<&BTreeSet<String>> {
        self.head_writes.group(codec)
    }

    /// The codecs the chains of the set read their bodies by, numbered once
    /// for the set (docs/adr/0225, D7, amendment of 2026-12-20 and fifth
    /// amendment), where a chain over the entry codec `entry` reads by them:
    /// the bodies the set's module of shared bodies prints, which each chain
    /// over `entry` that states an admission reads by; `None` where no chain
    /// over `entry` reads a body, or the set is a set of one, whose codecs
    /// print their own.
    pub fn chain_bodies(&self, entry: &str) -> Option<&NumberedBodies> {
        self.chain_bodies.of(entry)
    }

    /// The codecs the chains of the set read their bodies by, numbered once
    /// for the set, which its module of shared bodies prints as one type
    /// (docs/adr/0225, D7, fifth amendment); `None` where no chain of the set
    /// reads a body.
    pub fn set_bodies(&self) -> Option<&NumberedBodies> {
        self.chain_bodies.set()
    }

    /// Whether the tables the rules of the chains of `codec` name what each is
    /// scanned and judged by in are the set's, which its module of shared
    /// bodies prints for every codec of it, so every chain over one entry is
    /// walked by one instance (docs/adr/0225, D7, fifth amendment): `codec`
    /// is of a set of two codecs or more with room for that module. A
    /// document generated alone is a set of one, whose codec prints its own.
    pub fn holds_chain_tables(&self, codec: &str) -> bool {
        self.chain_tables && self.holds(codec)
    }

    /// The codecs of the set whose views are read alike with `codec`, itself
    /// among them, in the order of their names (docs/adr/0225, D4); `None`
    /// where no other codec of the set is.
    pub fn view_shape_group(&self, codec: &str) -> Option<&BTreeSet<String>> {
        self.view_reads.group(codec)
    }

    /// Whether the views of the set read alike with `codec` each hand their
    /// one read the keep of the walk of the chain `chain` of it
    /// ([`SetViewReads::hands_the_keep_of`]).
    pub fn hands_the_keep_of(&self, codec: &str, chain: &str) -> bool {
        self.view_reads.hands_the_keep_of(codec, chain)
    }

    /// Whether the views of the set read alike with `codec` may differ in
    /// what the chain `chain` of each admits
    /// ([`SetViewReads::hands_the_admission_of`]).
    pub fn hands_the_admission_of(&self, codec: &str, chain: &str) -> bool {
        self.view_reads.hands_the_admission_of(codec, chain)
    }

    /// The inputs of the body `codec` embeds as `body` that each view of the
    /// set read alike with it hands their one read
    /// ([`SetViewReads::hands_the_inputs_of`]).
    pub fn hands_the_inputs_of(
        &self,
        codec: &str,
        body: &str,
    ) -> &[crate::forge::shared_view_reads::GivenInput] {
        self.view_reads.hands_the_inputs_of(codec, body)
    }

    /// [`Self::count`] of the codecs `documents` hold and every codec they
    /// import, each document read once however many import it, its fragments
    /// expanded from `include_dirs` as its generation expands them. `views` says
    /// of each document, by its identity ([`stdlib::identity`]), whether it is
    /// generated with its view.
    ///
    /// A document that is no codec, or that cannot be read or parsed, holds no
    /// site: its own generation is what refuses it, and a site the count misses
    /// only leaves a body's read to the compiler.
    ///
    /// `rust_facts` answers what the count reads of the Rust generation of the
    /// codec of one document, read with the directories its fragments are
    /// expanded from; the generator's own answer is what `of_documents` of this
    /// module hands in.
    pub fn of_documents_with(
        documents: &[String],
        include_dirs: &[PathBuf],
        views: impl Fn(&str) -> bool,
        rust_facts: impl Fn(&Path, &[PathBuf]) -> RustSetFacts,
    ) -> Self {
        struct ReadCodec {
            identity: String,
            codec: CodecModel,
            /// Why no table states the codec, as its Rust generation answers
            /// it (docs/adr/0203).
            table_refused: Option<String>,
            /// Whether its Rust generation prints its head apart, a body its
            /// set may share (docs/adr/0225, D5).
            head_apart: bool,
            /// Whether its Rust value holds a type of its own that a read of
            /// its view makes (docs/adr/0225, D4).
            grouped: bool,
            /// Each codec import's alias and the identity of the document it
            /// names.
            imports: Vec<(String, String)>,
            /// The imports the document declares.
            import_decls: Vec<crate::forge::model::ForgeImport>,
        }
        let mut pending: VecDeque<PathBuf> = documents.iter().map(PathBuf::from).collect();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut read: Vec<ReadCodec> = Vec::new();
        while let Some(path) = pending.pop_front() {
            let identity = stdlib::identity(&path);
            if !seen.insert(identity.clone()) {
                continue;
            }
            let Ok(loaded) = crate::document_source::load_forge_source(&path, include_dirs) else {
                continue;
            };
            let spelled = path.to_string_lossy();
            let Ok(Some(parsed)) = crate::forge::parser::parse_forge_with_imports(
                loaded.text(),
                DocumentLabel::for_input_path(&spelled),
            ) else {
                continue;
            };
            let ForgeDocument::Codec(codec) = parsed.document else {
                continue;
            };
            let base = path.parent().unwrap_or_else(|| Path::new(""));
            let mut imports = Vec::new();
            for import in parsed
                .imports
                .iter()
                .filter(|i| matches!(i.kind, ForgeKind::Codec))
            {
                let imported = stdlib::resolve(base, &import.src);
                imports.push((import.alias.clone(), stdlib::identity(&imported)));
                pending.push_back(imported);
            }
            let facts = rust_facts(&path, include_dirs);
            read.push(ReadCodec {
                identity,
                codec,
                table_refused: facts.table_refused,
                head_apart: facts.head_apart,
                grouped: facts.grouped,
                imports,
                import_decls: parsed.imports,
            });
        }
        let names: BTreeMap<&str, &str> = read
            .iter()
            .map(|r| (r.identity.as_str(), r.codec.name.as_str()))
            .collect();
        let imports: Vec<BTreeMap<String, String>> = read
            .iter()
            .map(|r| {
                r.imports
                    .iter()
                    .filter_map(|(alias, identity)| {
                        names
                            .get(identity.as_str())
                            .map(|name| (alias.clone(), (*name).to_string()))
                    })
                    .collect()
            })
            .collect();
        let set: Vec<SetCodec<'_>> = read
            .iter()
            .zip(&imports)
            .map(|(r, imports)| SetCodec {
                codec: &r.codec,
                imports,
                import_decls: &r.import_decls,
                views: views(&r.identity),
                table_refused: r.table_refused.as_deref(),
                head_apart: r.head_apart,
                grouped: r.grouped,
            })
            .collect();
        Self::count(&set)
    }
}

/// What the count of a set reads of the codec of one document, as its Rust
/// generation answers it, the document and its imports read once.
pub struct RustSetFacts {
    /// Why no table states the codec (docs/adr/0180, D1), each codec it holds
    /// counted as one a table states: what the size model reads of it
    /// (docs/adr/0203); `None` where one does.
    pub table_refused: Option<String>,
    /// Whether the codec's head is printed apart as a body that names nothing
    /// of the codec ([`SetCodec::head_apart`], docs/adr/0225, D5).
    pub head_apart: bool,
    /// Whether the codec's value holds a type of its own that a read of its
    /// view makes ([`SetCodec::grouped`], docs/adr/0225, D4).
    pub grouped: bool,
}

#[cfg(test)]
impl BodyReadSites {
    /// The count of `documents` and what they import where no printer stands to
    /// answer for them, which is a test of this crate: each codec is one a table
    /// states, whose head is printed with it and whose value groups no fields. A
    /// test of what a printer answers is one of the crate that prints.
    pub(crate) fn of_codecs_tables_state(
        documents: &[String],
        views: impl Fn(&str) -> bool,
    ) -> Self {
        Self::of_documents_with(documents, &[], views, |_, _| RustSetFacts {
            table_refused: None,
            head_apart: false,
            grouped: false,
        })
    }
}

/// The codecs of a generated set a build names because its hot path reads
/// them, each checked to be a codec of the set ([`BodyReadSites::hot_codecs`],
/// the one way one is made; docs/adr/0139), and what that makes hot
/// (docs/adr/0140): the body of each codec named, and each read a hot body
/// makes, transitively.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotCodecs {
    /// Behind one pointer: [`InlineDecode::Codecs`] is the one value of its
    /// enum that holds anything, so the options of a build that names no codec
    /// are not the size of these.
    held: Box<BuildLists>,
}

/// What a [`HotCodecs`] holds: the lists a build names of the codecs of its
/// set, and what the set answers of them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BuildLists {
    /// The codecs the build names, by their documents' stems.
    named: BTreeSet<String>,
    /// The codecs whose bodies are read on the hot path: those named and every
    /// codec a hot body reads.
    bodies: BTreeSet<String>,
    /// The sites of the hot bodies that read each codec's body; a codec no hot
    /// body reads has no entry.
    sites: BTreeMap<String, BodyReads>,
    /// The chains the build names for their last entry to be read in place
    /// (`--inline-chain`, docs/adr/0225, D7, fifteenth amendment), by the stem
    /// of their codec's document, each codec one of [`Self::bodies`] or of
    /// [`Self::printed`]; a codec of which it names none has no entry.
    inline_chains: BTreeMap<String, BTreeSet<String>>,
    /// The codecs the build keeps printed off its hot path (`--printed`,
    /// docs/adr/0180, D1), by their documents' stems, and each codec off it a
    /// chain of which the build names for its last entry to be read in place.
    printed: BTreeSet<String>,
    /// The size model's answer for each codec off the hot path the build does
    /// not keep printed (docs/adr/0203), by its name.
    sized: BTreeMap<String, CodecSize>,
    /// The size model that answered [`Self::sized`].
    model: SizeModel,
}

/// Which of a build's lists of the set's codecs a name is given in
/// (docs/adr/0139, docs/adr/0180, D1, docs/adr/0225, D7): each is checked
/// against the set alike, and a refusal names the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildCodecList {
    /// The hot roots, whose closure is printed in forms held in place
    /// (`--inline-decode-for`).
    HotRoots,
    /// The codecs kept printed off the hot path, their fields out of line
    /// (`--printed`).
    Printed,
    /// The codecs the last entry of a chain of which is read in place
    /// (`--inline-chain`), each the first part of the chain's name.
    InlineChains,
}

impl BuildCodecList {
    /// The flag the list is given by.
    pub fn flag(self) -> &'static str {
        match self {
            Self::HotRoots => "--inline-decode-for",
            Self::Printed => "--printed",
            Self::InlineChains => "--inline-chain",
        }
    }

    /// What the build names a codec in the list for, as a refusal says it.
    pub fn purpose(self) -> &'static str {
        match self {
            Self::HotRoots => "for its body reads to be inlined",
            Self::Printed => "to be kept printed off its hot path",
            Self::InlineChains => "for the last entry of a chain of it to be read in place",
        }
    }
}

/// Why a chain a build names for its last entry to be read in place
/// ([`BodyReadSites::inline_chains`]) has no site that could read one, as the
/// refusal says it (`codegen/inline-chain-not-walkable`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InlineChainRefused {
    /// The name is no codec's and chain's joined by a point.
    NoChainOfACodec,
    /// The codec `codec` has no chain field of the name; `chains` are those
    /// it has, in the order of their names.
    NotOfTheCodec {
        /// The codec, by its document's stem.
        codec: String,
        /// The chain fields it has.
        chains: Vec<String>,
    },
    /// The chain's scan is no table (docs/adr/0173, decision 4): its view
    /// scans it by a rule of its own type and not by the rule of its site.
    WalkedByItsOwnRule {
        /// The codec, by its document's stem.
        codec: String,
    },
    /// The codec `codec` is generated without its view, whose read alone walks
    /// a chain by the rule of its site.
    WithoutView {
        /// The codec, by its document's stem.
        codec: String,
    },
    /// The chain of the codec `codec` has no entry that ends it and that its
    /// site could tell by the frame's next byte.
    NoSoleLast {
        /// The codec, by its document's stem.
        codec: String,
        /// What the chain lacks.
        why: NoSoleLast,
    },
}

/// What a chain lacks for a site of it to read its last entry in place
/// (docs/adr/0225, D7, fifteenth amendment): one entry, told by the frame's next
/// byte, that nearly every frame of a hot path ends it with. Each is a fact of
/// the chain and its entry codec, and each names what a build or a document
/// changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSoleLast {
    /// The chain knows this many identities and not one: none where it states
    /// no `<sce:known>`.
    Knows(usize),
    /// The chain ends with its frame, so no entry says it is the last.
    EndsWithItsFrame,
    /// The entry's identifier carrier is no unsigned byte at the start of its
    /// entry, so its identity and the flag that ends the chain are not the
    /// frame's next byte.
    HeadPastTheFirstByte,
    /// The one identity the chain knows holds the flag that says another entry
    /// follows, so no entry of it is the last.
    IdentityIsNeverLast,
}

impl core::fmt::Display for NoSoleLast {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        const REPAIR: &str = "drop the name, or have the chain state one <sce:known>";
        match self {
            Self::Knows(0) => write!(
                f,
                "it knows no identity, where a site reads in place the one entry of the one \
                 identity its chain knows; {REPAIR}"
            ),
            Self::Knows(known) => write!(
                f,
                "it knows {known} identities, where a site reads in place the one entry of the \
                 one identity its chain knows; {REPAIR}"
            ),
            Self::EndsWithItsFrame => f.write_str(
                "it ends with its frame, where a site reads in place an entry that says it is \
                 the last; drop the name, or end the chain on a flag of its entries \
                 (terminate-on=\"entry-flag\")",
            ),
            Self::HeadPastTheFirstByte => f.write_str(
                "its entry's identifier carrier is no uint8 field at the start of the entry, \
                 where a site tells the entry it reads in place by the frame's next byte; drop \
                 the name",
            ),
            Self::IdentityIsNeverLast => f.write_str(
                "the one identity it knows holds the flag that says another entry follows, so \
                 no entry of it ends the chain; drop the name",
            ),
        }
    }
}

impl core::fmt::Display for InlineChainRefused {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NoChainOfACodec => f.write_str(
                "the name is not a codec's and a chain field's of it joined by a point, \
                 `<codec>.<chain>`",
            ),
            Self::NotOfTheCodec { codec, chains } if chains.is_empty() => {
                write!(f, "the codec '{codec}' holds no chain")
            }
            Self::NotOfTheCodec { codec, chains } => write!(
                f,
                "the codec '{codec}' has no chain named so: its chains are {}",
                chains.join(", ")
            ),
            Self::WalkedByItsOwnRule { codec } => write!(
                f,
                "the view of the codec '{codec}' scans the chain by a rule of its own type, \
                 since no table states its scan, and not by the rule of its site"
            ),
            Self::WithoutView { codec } => write!(
                f,
                "the codec '{codec}' is generated without its view, whose read alone walks a \
                 chain by the rule of its site"
            ),
            Self::NoSoleLast { codec, why } => write!(
                f,
                "the chain of the codec '{codec}' has no last entry a site could read in place: \
                 {why}"
            ),
        }
    }
}

impl HotCodecs {
    /// Whether the build names the codec whose document's stem is `codec`.
    pub fn named(&self, codec: &str) -> bool {
        self.held.named.contains(codec)
    }

    /// Whether the body of the codec `codec` is read on the hot path: it is
    /// named, or a hot body reads it.
    pub fn is_hot(&self, codec: &str) -> bool {
        self.held.bodies.contains(codec)
    }

    /// The sites of the hot bodies that read the body of the codec `codec`,
    /// which call the forms held in place.
    pub fn sites_of(&self, codec: &str) -> BodyReads {
        self.held.sites.get(codec).copied().unwrap_or_default()
    }

    /// The chains of the codec `codec` the build names for their last entry to
    /// be read in place ([`BodyReadSites::inline_chains`]), by their fields;
    /// `None` where it names none.
    pub fn inline_chains_of(&self, codec: &str) -> Option<&BTreeSet<String>> {
        self.held.inline_chains.get(codec)
    }

    /// Whether the build keeps the codec `codec` printed off its hot path
    /// (`--printed`, docs/adr/0180, D1), as it keeps one a chain of which it
    /// names ([`BodyReadSites::inline_chains`]).
    pub fn printed(&self, codec: &str) -> bool {
        self.held.printed.contains(codec)
    }

    /// Whether the codec `codec` is generated as a table (docs/adr/0180, D1):
    /// its body is not read on the hot path and the build does not keep it
    /// printed. A codec whose forms a table does not state stays printed
    /// whatever this says, and its generation names why.
    pub fn is_table(&self, codec: &str) -> bool {
        !self.is_hot(codec) && !self.printed(codec)
    }

    /// The size model's answer for the codec `codec` (docs/adr/0203): each of
    /// its types' bytes as a table and printed, and the form a build that
    /// generates the smaller one ([`ColdCodecs::Smaller`]) gives it. `None`
    /// for a codec read on the hot path or kept printed, whose form is the
    /// build's declaration, and for a name that is no codec of the set.
    pub fn size_of(&self, codec: &str) -> Option<&CodecSize> {
        self.held.sized.get(codec)
    }

    /// The size model's answer for every codec off the hot path the build does
    /// not keep printed, by name: what a build hands its size ledger, which
    /// reads each beside what its image holds of the codec (docs/adr/0203).
    pub fn sizes(&self) -> impl Iterator<Item = &CodecSize> + '_ {
        self.held.sized.values()
    }

    /// Whether the size model prints the codec `codec`, which a table would
    /// otherwise state (docs/adr/0203): a build that generates the smaller form
    /// of each cold codec prints it.
    pub fn model_prints(&self, codec: &str) -> bool {
        self.held.sized.get(codec).is_some_and(|size| !size.table)
    }
}

/// How the generation of one codec prints the functions that read its body
/// (docs/adr/0137, docs/adr/0139, docs/adr/0140), as [`InlineDecode::forms`]
/// answers it. The default is the body read of ADR 0137: one function, placed
/// by the sites that call it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BodyReadForms {
    /// Whether the body is read on the build's hot path ([`HotCodecs::is_hot`]).
    /// Its code is printed twice from its one text: in its entry points
    /// (`read_into`, `read`, `read_with`), which read the codecs it holds and
    /// its ZInts by their entry points, and in the forms held in place where
    /// they are called (`read_into_inline`, `read_inline`, `read_with_inline`,
    /// `read_into_with_inline`), which read them by their forms held in place.
    /// No entry point calls a form held in place, and no form held in place an
    /// entry point.
    pub hot: bool,
    /// Whether the build names its hot roots, the body is not read on its hot
    /// path and the build does not keep the codec printed
    /// ([`HotCodecs::is_table`]): the codec is a table of its value's layout,
    /// read and written by the runtime's one interpreter, where its forms allow
    /// (docs/adr/0180, D1). Never set with [`Self::hot`].
    pub table: bool,
    /// Whether the build generates the tables of its cold codecs and does not
    /// keep this codec printed: the codec's value states its layout to the
    /// runtime's interpreter where a table states its forms, whether its own
    /// reads and writes go through it ([`Self::table`]) or are printed, so that
    /// a table that holds it reads and writes it as one of its rows
    /// (docs/adr/0180, D3). A codec the build keeps printed (`--printed`)
    /// states none, and asks nothing of a profile's containers.
    pub layouts: bool,
    /// Whether the build names its hot roots and the body is not read on its
    /// hot path, whatever the build asks of tables ([`ColdCodecs`]): each field
    /// a body of the codec that is printed reads or writes goes through the
    /// runtime's field forms out of line (`sce_forge_runtime::cold`,
    /// docs/adr/0173 decision 3), and the forms ADR 0140 holds in place are the
    /// hot closure's, a codec the build keeps printed among them. Never set
    /// with [`Self::hot`].
    pub cold_fields: bool,
    /// Whether the size model prices the codec's tables above its printed
    /// bodies, or its set's tables below the walker ([`HotCodecs::model_prints`],
    /// docs/adr/0203): a build that generates the smaller form of each cold
    /// codec ([`ColdCodecs::Smaller`]) prints it, and it still states its
    /// layout, so a table that holds it reads it as a row.
    pub model_printed: bool,
    /// Whether every entry point is asked inlined (`--inline-decode`,
    /// [`InlineDecode::Every`]).
    pub every: bool,
    /// The sites of the set that call the entry points, which place them by
    /// ADR 0137's rule: every site that reads the body but those hot bodies
    /// hold, which call the forms held in place; the walks of lists among
    /// them, whatever the body that holds the list, and the scan of a hot
    /// body's chain, which is the walk its set shares.
    pub entry: BodyReads,
}

impl BodyReadForms {
    /// The forms of a body a build that names its hot roots generates its cold
    /// codecs by `cold` (docs/adr/0180, D1; docs/adr/0203): a codec that would
    /// be a table is one where the build asks for tables, or for the smaller
    /// form and the size model does not print it ([`Self::model_printed`]),
    /// and a codec states its layout wherever the build makes tables at all; the
    /// size model's answer is asked in the build for the smaller form alone. A
    /// printed body's fields are read out of line either way
    /// ([`Self::cold_fields`]).
    pub fn with_cold_codecs(self, cold: ColdCodecs) -> Self {
        let table = match cold {
            ColdCodecs::Tables => self.table,
            ColdCodecs::Smaller => self.table && !self.model_printed,
            ColdCodecs::Printed => false,
        };
        Self {
            table,
            layouts: self.layouts && cold != ColdCodecs::Printed,
            model_printed: self.model_printed && cold == ColdCodecs::Smaller,
            ..self
        }
    }

    /// Whether a codec printed so and one printed as `other` says are printed
    /// in the same forms: all the two say but the sites that call their entry
    /// points ([`Self::entry`]), which place each codec's own.
    pub fn prints_alike(self, other: Self) -> bool {
        Self {
            entry: other.entry,
            ..self
        } == other
    }
}

/// How a build that names its hot roots generates the codecs outside their
/// closure that it does not keep printed (docs/adr/0180, D1). A build that
/// names none generates every codec printed whatever this says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ColdCodecs {
    /// Each such codec whose forms a table states is a table of its value's
    /// layout, read and written by the runtime's one interpreter. The default.
    #[default]
    Tables,
    /// Each such codec is printed as a build that names its hot roots prints
    /// it with no table (docs/adr/0140), its fields read and written out of
    /// line as every cold printed body's are (docs/adr/0173 decision 3): the
    /// build the tables are measured against, whose public types and fields
    /// are the same text. Its source traits are not: a printed codec is written
    /// from a consumer's value where it lies, and a table from the parts it
    /// fills (docs/adr/0171, amendment of 2026-12-17).
    Printed,
    /// Each such codec is in the smaller of its two forms by the size model
    /// (docs/adr/0203): a table where, in every type it has, its table is
    /// smaller than its printed body and the set's tables save more than the
    /// walker costs, and printed otherwise, its unit saying the model's
    /// figures. Every such codec still states its layout, so the public types
    /// and fields are the same text as in the other two builds; a codec whose
    /// source a consumer implements in every build states
    /// `sce:source="in-place"`, which no build reads by a table.
    Smaller,
}

/// Which body reads a build asks inlined (docs/adr/0136 section 4,
/// docs/adr/0139, docs/adr/0140). Like `inline_encode` it is the build's
/// declaration: what a build's hot path reads is a fact of its workload, and
/// nothing in a document says it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum InlineDecode {
    /// No read is asked inlined: each body read is placed by the sites of its
    /// set that read it (docs/adr/0137). The default.
    #[default]
    None,
    /// Every body read (`generate --inline-decode`, docs/adr/0136 section 4):
    /// the one function that reads each body is `#[inline(always)]`. A
    /// property of one document, which knows nothing of the forms its imports
    /// print, so no form held in place is asked of them.
    Every,
    /// The reads of the hot path of a set (`generate --with-imports
    /// --inline-decode-for`, docs/adr/0139, docs/adr/0140): the hot bodies are
    /// printed in forms held in place, which every hot site calls, and every
    /// other site calls an entry point placed by the rule of [`Self::None`]. A
    /// property of a set, whose every document is generated with it.
    Codecs(HotCodecs),
}

impl InlineDecode {
    /// Whether the body of the codec `codec` is read on the build's hot path
    /// (docs/adr/0140): the build names hot codecs and `codec` is in their
    /// closure ([`HotCodecs::is_hot`]). Neither [`Self::None`] nor
    /// [`Self::Every`] makes a body hot: `--inline-decode` prints no form held
    /// in place.
    pub fn is_hot(&self, codec: &str) -> bool {
        matches!(self, Self::Codecs(hot) if hot.is_hot(codec))
    }

    /// Whether the build names the chain `field` of the codec `codec` for its
    /// last entry to be read in place ([`HotCodecs::inline_chains_of`]); a
    /// build that gives no list of its codecs names none.
    pub fn names_chain(&self, codec: &str, field: &str) -> bool {
        match self {
            Self::Codecs(hot) => hot
                .inline_chains_of(codec)
                .is_some_and(|chains| chains.contains(field)),
            Self::None | Self::Every => false,
        }
    }

    /// Whether a build of this `InlineDecode` whose cold codecs are `cold`
    /// states the layouts of its codecs (docs/adr/0180, D1, D3): it names its
    /// hot roots and makes tables of its cold codecs, every one
    /// ([`ColdCodecs::Tables`]) or those the size model finds the smaller
    /// ([`ColdCodecs::Smaller`], docs/adr/0203), so each codec it does not
    /// keep printed states its layout ([`BodyReadForms::layouts`]), and the
    /// profiles that hold them state themselves.
    pub fn states_layouts(&self, cold: ColdCodecs) -> bool {
        matches!(self, Self::Codecs(_)) && cold != ColdCodecs::Printed
    }

    /// How the generation of the codec `codec` prints the functions that read
    /// its body, `sites` being the count of the set it is generated in, the
    /// one [`BodyReadSites::hot_codecs`] was asked of.
    pub fn forms(&self, codec: &str, sites: &BodyReadSites) -> BodyReadForms {
        let all = sites.of(codec);
        match self {
            Self::None => BodyReadForms {
                entry: all,
                ..BodyReadForms::default()
            },
            Self::Every => BodyReadForms {
                every: true,
                entry: all,
                ..BodyReadForms::default()
            },
            Self::Codecs(hot) => BodyReadForms {
                hot: hot.is_hot(codec),
                table: hot.is_table(codec),
                layouts: !hot.printed(codec),
                cold_fields: !hot.is_hot(codec),
                model_printed: hot.model_prints(codec),
                every: false,
                entry: all.but(hot.sites_of(codec)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::SceType;

    /// The codec of the conformance resource `name`.
    fn codec(name: &str) -> CodecModel {
        let path =
            Path::new(crate::PACKAGE_DIR).join(format!("../tests/forge/resources/{name}.scxml"));
        let loaded = crate::document_source::load_forge_source(&path, &[])
            .unwrap_or_else(|e| panic!("{name} is readable: {e:?}"));
        let spelled = path.to_string_lossy();
        let parsed = crate::forge::parser::parse_forge_with_imports(
            loaded.text(),
            DocumentLabel::for_input_path(&spelled),
        )
        .unwrap_or_else(|e| panic!("{name} parses: {e:?}"))
        .unwrap_or_else(|| panic!("{name} is a forge document"));
        match parsed.document {
            ForgeDocument::Codec(m) => m,
            _ => panic!("{name} is a codec"),
        }
    }

    /// Of the documents `documents`, each its codec's name, whether its header
    /// holds a flag beside `Z`, the attributes of its chain over
    /// `codec_walks_entry` and the identities that chain knows, the count, each
    /// codec generated with its view where `views` and one a table states. The
    /// entry codec, and what it reads, are the tree's, the entry's text changed by `entry`.
    fn sites_of(
        documents: &[(&str, bool, &str, &str)],
        entry: impl Fn(String) -> String,
        views: bool,
    ) -> BodyReadSites {
        let resources = Path::new(crate::PACKAGE_DIR).join("../tests/forge/resources");
        let dir = tempfile::tempdir().expect("a scratch folder");
        let write = |name: &str, text: String| {
            let path = dir.path().join(format!("{name}.scxml"));
            std::fs::write(&path, text).unwrap_or_else(|e| panic!("write {name}: {e}"));
            path.display().to_string()
        };
        for name in [
            "codec_walks_entry",
            "codec_walks_unit",
            "codec_walks_count",
            "codec_walks_run",
        ] {
            let text = std::fs::read_to_string(resources.join(format!("{name}.scxml")))
                .unwrap_or_else(|e| panic!("{name} is a fixture of the tree: {e}"));
            let text = if name == "codec_walks_entry" {
                entry(text)
            } else {
                text
            };
            write(name, text);
        }
        let paths: Vec<String> = documents
            .iter()
            .map(|(name, flagged, chain, known)| {
                let flag = if *flagged {
                    r#"<sce:flag name="S" bit="6"/>"#
                } else {
                    ""
                };
                write(
                    name,
                    format!(
                        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="codec_walks_entry.scxml" kind="codec" as="codec_walks_entry"/>
  <datamodel>
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">{flag}
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:tlv-chain id="extensions" type="codec_walks_entry" sce:byte="1"
                   sce:present-if="header.Z" max-depth="4" {chain}>{known}</sce:tlv-chain>
  </datamodel>
</scxml>"#
                    ),
                )
            })
            .collect();
        BodyReadSites::of_codecs_tables_state(&paths, |_| views)
    }

    /// A chain that ends on its entries' flag, admits by the identity its
    /// document gives an entry and refuses an unknown one that must be
    /// understood.
    const ADMITS: &str = r#"terminate-on="entry-flag" entry-flag-name="Z" entry-id="header"
        entry-id-except="header.Z" unknown-mandatory="refuse" mandatory-flag="header.M""#;

    /// The one identity of a chain, and two of another.
    const ONE: &str = r#"<sce:known id="0x43" mandatory="false"/>"#;
    const TWO: &str = r#"<sce:known id="0x43" mandatory="false"/>
        <sce:known id="0x22" mandatory="false"/>"#;

    /// The lists of a build of `sites` whose hot roots are `hot`, the last
    /// entry of each chain `chains` names read in place.
    fn naming(
        sites: &BodyReadSites,
        hot: &[&str],
        chains: &[&str],
    ) -> Result<HotCodecs, ForgeError> {
        let lists = sites
            .hot_codecs(hot)
            .unwrap_or_else(|e| panic!("{hot:?} are codecs of the set: {e}"));
        sites.inline_chains(lists, chains)
    }

    /// A chain a build names for its last entry to be read in place
    /// (docs/adr/0225, D7, fifteenth amendment) is one that knows one identity,
    /// whether its codec is hot, whose name leaves it hot, or not, whose name
    /// makes it none and keeps it printed, sized no longer; and no build but the
    /// one that names it does, one whose codec is hot included.
    ///
    /// Turns red where `inline_chains` asks a codec to be hot or makes it so,
    /// or leaves a cold one a table, or where `names_chain` answers for a chain
    /// no build names.
    #[test]
    fn a_chain_named_for_its_last_entry_is_one_that_knows_one_identity() {
        const CODEC: &str = "codec_knows_one";
        let sites = sites_of(&[(CODEC, false, ADMITS, ONE)], |entry| entry, true);
        let chain = format!("{CODEC}.extensions");
        for (hot, is_hot) in [(&[CODEC][..], true), (&[][..], false)] {
            let unnamed = naming(&sites, hot, &[]).expect("a list that names no chain is a list");
            assert_eq!(unnamed.is_table(CODEC), !is_hot);
            assert!(!InlineDecode::Codecs(unnamed).names_chain(CODEC, "extensions"));
            let named = naming(&sites, hot, &[&chain, &chain])
                .unwrap_or_else(|e| panic!("the chain of {CODEC} is one: {e}"));
            assert_eq!(
                named.inline_chains_of(CODEC),
                Some(&BTreeSet::from(["extensions".to_string()]))
            );
            assert_eq!(named.is_hot(CODEC), is_hot);
            assert_eq!(named.is_hot("codec_walks_entry"), is_hot);
            assert!(!named.is_table(CODEC));
            assert_eq!(named.printed(CODEC), !is_hot);
            assert!(named.size_of(CODEC).is_none());
            assert!(!named.printed("codec_walks_entry"));
            let decode = InlineDecode::Codecs(named);
            assert!(decode.names_chain(CODEC, "extensions"));
            assert!(!decode.names_chain(CODEC, "header"));
            assert!(!decode.names_chain("codec_walks_entry", "extensions"));
        }
        for decode in [InlineDecode::None, InlineDecode::Every] {
            assert!(
                !decode.names_chain(CODEC, "extensions"),
                "a build that gives no list of its codecs names a chain: {decode:?}"
            );
        }
    }

    /// Two chains admit alike where they are over one entry codec and state one
    /// admission, whatever codecs hold them: not where one knows another
    /// identity or none, and not where one states no admission. It is what the
    /// name of a chain reaches the chains of the views read alike by
    /// (docs/adr/0225, D7, fifteenth amendment).
    ///
    /// Turns red where `admit_alike` compares the codecs that hold the chains,
    /// or answers for a chain that states nothing.
    #[test]
    fn two_chains_admit_alike_where_they_state_one_admission() {
        const UNRULED: &str = r#"terminate-on="entry-flag" entry-flag-name="Z""#;
        let sites = sites_of(
            &[
                ("codec_knows_one", false, ADMITS, ONE),
                ("codec_knows_one_wider", true, ADMITS, ONE),
                ("codec_knows_none", false, ADMITS, ""),
                ("codec_knows_two", false, ADMITS, TWO),
                ("codec_states_none", false, UNRULED, ""),
                ("codec_states_none_too", false, UNRULED, ""),
            ],
            |entry| entry,
            true,
        );
        let alike =
            |one: &str, other: &str| sites.admit_alike((one, "extensions"), (other, "extensions"));
        assert!(alike("codec_knows_one", "codec_knows_one_wider"));
        for other in ["codec_knows_none", "codec_knows_two", "codec_states_none"] {
            assert!(!alike("codec_knows_one", other), "{other}");
        }
        assert!(!alike("codec_states_none", "codec_states_none_too"));
        assert!(!sites.admit_alike(
            ("codec_knows_one", "extensions"),
            ("codec_knows_one", "header")
        ));
    }

    /// The forms a build prints a codec in are told apart by what it prints and
    /// not by the sites that call it, and the size model's answer is a part of
    /// them in the build for the smaller form alone (docs/adr/0203;
    /// docs/adr/0225, D4).
    ///
    /// Turns red where `prints_alike` compares the sites, or leaves a form out,
    /// or where `with_cold_codecs` holds what the size model says in a build
    /// that does not ask it.
    #[test]
    fn two_codecs_print_alike_by_their_forms_and_not_by_their_sites() {
        let cold = BodyReadForms {
            table: true,
            layouts: true,
            cold_fields: true,
            ..BodyReadForms::default()
        };
        let modelled = BodyReadForms {
            model_printed: true,
            entry: BodyReads::of_a_view(2, true),
            ..cold
        };
        for (codecs, alike) in [
            (ColdCodecs::Tables, true),
            (ColdCodecs::Printed, true),
            (ColdCodecs::Smaller, false),
        ] {
            assert_eq!(
                cold.with_cold_codecs(codecs)
                    .prints_alike(modelled.with_cold_codecs(codecs)),
                alike,
                "{codecs:?}"
            );
        }
        let kept_printed = BodyReadForms {
            table: false,
            layouts: false,
            ..cold
        };
        let hot = BodyReadForms {
            hot: true,
            ..BodyReadForms::default()
        };
        for other in [kept_printed, hot, BodyReadForms::default()] {
            assert!(!cold.prints_alike(other), "{other:?}");
            assert!(other.prints_alike(other), "{other:?}");
        }
        assert!(cold
            .with_cold_codecs(ColdCodecs::Printed)
            .prints_alike(kept_printed.with_cold_codecs(ColdCodecs::Printed)));
    }

    /// Why the name `chain` is refused of a build of `sites` that names no
    /// codec hot, and what the refusal says.
    fn refused(sites: &BodyReadSites, chain: &str) -> (InlineChainRefused, String) {
        let refusal = naming(sites, &[], &[chain]).expect_err("the name is refused");
        let said = refusal.to_string();
        let ForgeError::Generate(boxed) = refusal else {
            panic!("the refusal is not a generation error: {refusal:?}");
        };
        match *boxed {
            GenerateError::CodegenInlineChainNotWalkable { chain: named, why } => {
                assert_eq!(chain, named);
                (why, said)
            }
            other => panic!("the refusal is not of the chain: {other:?}"),
        }
    }

    /// A name of no chain is refused, and one of a chain no rule of its site
    /// walks: one of a codec generated without its view, and one whose entry
    /// answers the flag the chain ends on by no carrier (docs/adr/0225, D7).
    /// The codec of the name is checked as every codec a build names is. Each
    /// refusal says which it is.
    ///
    /// Turns red where `inline_chains` takes a name it makes nothing of, or
    /// where `SetChain::of` reads a chain with no scan table as one its site's
    /// rule walks.
    #[test]
    fn a_name_of_no_chain_its_sites_rule_walks_is_refused() {
        const CODEC: &str = "codec_knows_one";
        let documents = [(CODEC, false, ADMITS, ONE)];
        let sites = sites_of(&documents, |entry| entry, true);
        assert_eq!(
            refused(&sites, CODEC).0,
            InlineChainRefused::NoChainOfACodec
        );
        assert_eq!(
            refused(&sites, "codec_knows_one.header").0,
            InlineChainRefused::NotOfTheCodec {
                codec: CODEC.to_string(),
                chains: vec!["extensions".to_string()],
            }
        );
        assert_eq!(
            refused(&sites, "codec_walks_entry.extensions").0,
            InlineChainRefused::NotOfTheCodec {
                codec: "codec_walks_entry".to_string(),
                chains: Vec::new(),
            }
        );
        let chain = "codec_knows_one.extensions";
        let without_views = sites_of(&documents, |entry| entry, false);
        assert_eq!(
            refused(&without_views, chain).0,
            InlineChainRefused::WithoutView {
                codec: CODEC.to_string(),
            }
        );

        // The entry's carrier read as a signed number is no carrier it answers.
        let envelope = codec("codec_zenoh_ext_envelope");
        let mut entry = codec("codec_zenoh_ext_entry");
        entry.fields[0].sce_type = SceType::Int8;
        let none = BTreeMap::new();
        let imports = BTreeMap::from([(entry.name.clone(), entry.name.clone())]);
        let member = |codec, imports| SetCodec {
            codec,
            imports,
            import_decls: &[],
            views: true,
            table_refused: None,
            head_apart: false,
            grouped: false,
        };
        let signed = BodyReadSites::count(&[member(&envelope, &imports), member(&entry, &none)]);
        assert_eq!(
            refused(&signed, "codec_zenoh_ext_envelope.extensions").0,
            InlineChainRefused::WalkedByItsOwnRule {
                codec: envelope.name.clone(),
            }
        );

        let unknown = naming(&sites, &[], &["codec_knows_on.extensions"])
            .expect_err("a name of no codec of the set is refused");
        assert!(
            unknown.to_string().starts_with(
                "the build names the codec 'codec_knows_on' for the last entry of a chain of it \
                 to be read in place (--inline-chain), and no codec of the set"
            ),
            "{unknown}"
        );
    }

    /// A chain with no one entry its site could tell as the last by the frame's
    /// next byte is refused by its name, which says what it lacks, the number
    /// of identities it knows among it, and what to change (docs/adr/0225, D7,
    /// fifteenth amendment): one that knows none, whether it states an
    /// admission or not, or several; one that ends with its frame; one whose
    /// entry's first byte is not its identifier carrier, or not the whole of
    /// it; and one whose one identity holds the flag that says another entry
    /// follows.
    ///
    /// Turns red where `ChainScanPlan::unread_in_place` lets one of them
    /// through, whose rule the runtime's `SoleLast` then refuses to compile,
    /// or takes one of them for another.
    #[test]
    fn a_chain_with_no_one_last_entry_is_refused_by_what_it_lacks() {
        const UNRULED: &str = r#"terminate-on="entry-flag" entry-flag-name="Z""#;
        const TO_THE_FRAMES_END: &str = r#"terminate-on="exhaust-or-depth" entry-id="header"
            unknown-mandatory="refuse" mandatory-flag="header.M""#;
        const BY_THE_WHOLE_BYTE: &str = r#"terminate-on="entry-flag" entry-flag-name="Z"
            entry-id="header" unknown-mandatory="refuse" mandatory-flag="header.M""#;
        const FOLLOWED: &str = r#"<sce:known id="0xC3" mandatory="false"/>"#;
        let as_it_is = |entry: String| entry;
        let after_a_byte = |entry: String| {
            entry
                .replace(
                    r#"sce:byte="0" sce:bit-size="8""#,
                    r#"sce:byte="1" sce:bit-size="8""#,
                )
                .replace(
                    "  <datamodel>",
                    r#"  <datamodel>
    <sce:field id="lead" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
                )
        };
        let of_two_bytes = |entry: String| {
            entry.replace(
                r#"sce:type="uint8" sce:byte="0" sce:bit-size="8""#,
                r#"sce:type="uint16" sce:byte="0" sce:bit-size="16""#,
            )
        };
        type Entry = fn(String) -> String;
        let cases: [(&str, &str, Entry, NoSoleLast, &[&str]); 7] = [
            (
                UNRULED,
                "",
                as_it_is,
                NoSoleLast::Knows(0),
                &[
                    "it knows no identity",
                    "drop the name",
                    "state one <sce:known>",
                ],
            ),
            (
                ADMITS,
                "",
                as_it_is,
                NoSoleLast::Knows(0),
                &[
                    "it knows no identity",
                    "drop the name",
                    "state one <sce:known>",
                ],
            ),
            (
                ADMITS,
                TWO,
                as_it_is,
                NoSoleLast::Knows(2),
                &[
                    "it knows 2 identities",
                    "drop the name",
                    "state one <sce:known>",
                ],
            ),
            (
                TO_THE_FRAMES_END,
                ONE,
                as_it_is,
                NoSoleLast::EndsWithItsFrame,
                &[
                    "ends with its frame",
                    "terminate-on=\"entry-flag\"",
                    "drop the name",
                ],
            ),
            (
                ADMITS,
                ONE,
                after_a_byte,
                NoSoleLast::HeadPastTheFirstByte,
                &["no uint8 field at the start of the entry", "drop the name"],
            ),
            (
                ADMITS,
                ONE,
                of_two_bytes,
                NoSoleLast::HeadPastTheFirstByte,
                &["no uint8 field at the start of the entry", "drop the name"],
            ),
            (
                BY_THE_WHOLE_BYTE,
                FOLLOWED,
                as_it_is,
                NoSoleLast::IdentityIsNeverLast,
                &[
                    "holds the flag that says another entry follows",
                    "drop the name",
                ],
            ),
        ];
        for (chain, known, entry, lacks, says) in cases {
            let sites = sites_of(&[("codec_named", false, chain, known)], entry, true);
            let (why, said) = refused(&sites, "codec_named.extensions");
            assert_eq!(
                why,
                InlineChainRefused::NoSoleLast {
                    codec: "codec_named".to_string(),
                    why: lacks,
                },
                "{chain} {known}"
            );
            let named = ["'codec_named.extensions'", "'codec_named'"];
            for part in named.iter().chain(says) {
                assert!(
                    said.contains(part),
                    "the refusal does not say `{part}`: {said}"
                );
            }
        }
    }
}
