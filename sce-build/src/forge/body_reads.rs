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
//! ([`crate::ForgeCompileOptions::body_reads`]). A document generated alone is a
//! set of one, which reads no body of its own.
//!
//! Which reads are on a build's hot path is not a fact of the set but of the
//! build's workload, which neither a document nor the generator knows: the
//! build names the codecs its hot path reads ([`InlineDecode::Codecs`],
//! docs/adr/0139), each by its document's stem or by an alias an import of the
//! set gives it, checked against the set ([`BodyReadSites::hot_codecs`]) so a
//! name that is no codec of it, or names two, is refused.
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

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::model::{CodecModel, ForgeDocument, ForgeKind};
use crate::forge::shared_admissions::{SetAdmissions, SharedAdmission};
use crate::forge::shared_chain_bodies::{NumberedBodies, SetChainBodies};
use crate::forge::shared_head_writes::SetHeadWrites;
use crate::forge::shared_scans::{SetScans, SharedScan};
use crate::forge::shared_view_reads::SetViewReads;
use crate::forge::size_model::{self, CodecShape, CodecSize, SetShapes, SizeModel};
use crate::forge::stdlib;
use crate::DocumentLabel;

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
    /// What the size model reads of each codec of the set, by its name
    /// (docs/adr/0203).
    shapes: BTreeMap<String, CodecShape>,
    /// The admissions the chains of the set state, by their entry codec, each
    /// two chains or more state printed once (docs/adr/0225, D1).
    admissions: SetAdmissions,
    /// The codecs the chains of the set read their bodies by, numbered once
    /// for each entry codec (docs/adr/0225, D7, amendment of 2026-12-20).
    chain_bodies: SetChainBodies,
    /// The scan tables the chains of the set state, each two chains or more
    /// state printed once (docs/adr/0225, D3).
    scans: SetScans,
    /// The codecs of the set whose views are read alike, each shape read by
    /// one body (docs/adr/0225, D4).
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
        lists.sized = self.sized(&lists.bodies, &lists.printed, model);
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
        // The sites of the hot bodies that read each codec, which call the
        // forms held in place and not the entry points.
        let mut sites: BTreeMap<String, BodyReads> = BTreeMap::new();
        for held in bodies.iter().filter_map(|body| self.children.get(body)) {
            for (codec, reads) in held {
                let hot = sites.entry(codec.clone()).or_default();
                *hot = hot.and(*reads);
            }
        }
        let sized = self.sized(&bodies, &kept_printed, &SizeModel::default());
        Ok(HotCodecs {
            named,
            bodies,
            sites,
            printed: kept_printed,
            sized,
        })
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
                    let mut reads = BodyReads { eager: 1, view: 0 };
                    if parent.views {
                        if has_own_view {
                            reads.view += view;
                        } else {
                            reads.eager += view;
                        }
                    }
                    reads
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
        let chain_bodies = SetChainBodies::count(set);
        let admissions = SetAdmissions::count(set, &chain_bodies);
        let scans = SetScans::count(set);
        Self {
            reads: sites,
            children,
            codecs,
            aliases,
            shapes,
            view_reads: SetViewReads::count(set, &scans, &admissions),
            scans,
            admissions,
            chain_bodies,
            writes,
            head_writes: SetHeadWrites::count(set),
        }
    }

    /// The sites of the set that write the codec named `codec`: none where the
    /// set writes it nowhere, or holds no codec of that name
    /// (docs/adr/0219, amendment of 2026-12-13).
    pub(crate) fn write_sites(&self, codec: &str) -> u32 {
        self.writes.get(codec).copied().unwrap_or_default()
    }

    /// The codecs of the set whose heads are written alike with `codec`'s,
    /// itself among them, in the order of their names (docs/adr/0225, D5);
    /// `None` where no other codec of the set's is.
    pub(crate) fn head_shape_group(&self, codec: &str) -> Option<&BTreeSet<String>> {
        self.head_writes.group(codec)
    }

    /// The admissions the module of the entry codec `entry` prints for the
    /// chains of the set over it, each two chains or more state alike
    /// (docs/adr/0225, D1): none in a set of one.
    pub(crate) fn shared_admissions(&self, entry: &str) -> Vec<&SharedAdmission> {
        self.admissions.shared_of(entry)
    }

    /// The name of the admission a chain over the entry codec `entry` that
    /// states `admission` is judged by where its set shares it
    /// (docs/adr/0225, D1), printed where [`SharedAdmission::path`] says;
    /// `None` where the chain prints its own.
    pub(crate) fn shared_admission(
        &self,
        entry: &str,
        admission: &SharedAdmission,
    ) -> Option<String> {
        self.admissions.shared(entry, admission)
    }

    /// The codecs the chains of the set read their bodies by, numbered once
    /// for the set (docs/adr/0225, D7, amendment of 2026-12-20 and fifth
    /// amendment), where a chain over the entry codec `entry` reads by them:
    /// the bodies the set's module of shared bodies prints, which each chain
    /// over `entry` that states an admission reads by; `None` where no chain
    /// over `entry` reads a body, or the set is a set of one, whose codecs
    /// print their own.
    pub(crate) fn chain_bodies(&self, entry: &str) -> Option<&NumberedBodies> {
        self.chain_bodies.of(entry)
    }

    /// The codecs the chains of the set read their bodies by, numbered once
    /// for the set, which its module of shared bodies prints as one type
    /// (docs/adr/0225, D7, fifth amendment); `None` where no chain of the set
    /// reads a body.
    pub(crate) fn set_bodies(&self) -> Option<&NumberedBodies> {
        self.chain_bodies.set()
    }

    /// Whether the set prints the scan table `scan` once, in its module of
    /// shared bodies, for the chains that state it (docs/adr/0225, D3); where
    /// not, the chain prints its own.
    pub(crate) fn shares_scan(&self, scan: &SharedScan) -> bool {
        self.scans.shares(scan)
    }

    /// The codecs of the set whose views are read alike with `codec`, itself
    /// among them, in the order of their names (docs/adr/0225, D4); `None`
    /// where no other codec of the set is.
    pub(crate) fn view_shape_group(&self, codec: &str) -> Option<&BTreeSet<String>> {
        self.view_reads.group(codec)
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
    pub fn of_documents(
        documents: &[String],
        include_dirs: &[PathBuf],
        views: impl Fn(&str) -> bool,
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
            let Ok(loaded) = crate::load_forge_source(&path, include_dirs) else {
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
            })
            .collect();
        Self::count(&set)
    }
}

/// What the count of a set reads of the codec of one document, as its Rust
/// generation answers it, the document and its imports read once.
pub(crate) struct RustSetFacts {
    /// Why no table states the codec (docs/adr/0180, D1), each codec it holds
    /// counted as one a table states: what the size model reads of it
    /// (docs/adr/0203); `None` where one does.
    pub(crate) table_refused: Option<String>,
    /// Whether the codec's head is printed apart as a body that names nothing
    /// of the codec ([`SetCodec::head_apart`], docs/adr/0225, D5).
    pub(crate) head_apart: bool,
}

/// [`RustSetFacts`] of the codec of the document at `path`. A document whose
/// codec is not read whole is one no table states, so the model counts no
/// table of it, and whose head no other codec writes by.
fn rust_facts(path: &Path, include_dirs: &[PathBuf]) -> RustSetFacts {
    let options = crate::ForgeCompileOptions {
        include_dirs: include_dirs.to_vec(),
        ..crate::ForgeCompileOptions::default()
    };
    let unread = |why: String| RustSetFacts {
        table_refused: Some(why),
        head_apart: false,
    };
    match crate::codec_set_facts_file(path, include_dirs, &options) {
        Ok(Some(facts)) => facts,
        Ok(None) => unread("its document is no codec".to_string()),
        Err(refused) => unread(format!("its document is refused: {refused}")),
    }
}

/// The codecs of a generated set a build names because its hot path reads
/// them, each checked to be a codec of the set ([`BodyReadSites::hot_codecs`],
/// the one way one is made; docs/adr/0139), and what that makes hot
/// (docs/adr/0140): the body of each codec named, and each read a hot body
/// makes, transitively.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotCodecs {
    /// The codecs the build names, by their documents' stems.
    named: BTreeSet<String>,
    /// The codecs whose bodies are read on the hot path: those named and every
    /// codec a hot body reads.
    bodies: BTreeSet<String>,
    /// The sites of the hot bodies that read each codec's body; a codec no hot
    /// body reads has no entry.
    sites: BTreeMap<String, BodyReads>,
    /// The codecs the build keeps printed off its hot path (`--printed`,
    /// docs/adr/0180, D1), by their documents' stems.
    printed: BTreeSet<String>,
    /// The size model's answer for each codec off the hot path the build does
    /// not keep printed (docs/adr/0203), by its name.
    sized: BTreeMap<String, CodecSize>,
}

/// Which of a build's lists of the set's codecs a name is given in
/// (docs/adr/0139, docs/adr/0180, D1): both are checked against the set alike,
/// and a refusal names the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildCodecList {
    /// The hot roots, whose closure is printed in forms held in place
    /// (`--inline-decode-for`).
    HotRoots,
    /// The codecs kept printed off the hot path, their fields out of line
    /// (`--printed`).
    Printed,
}

impl BuildCodecList {
    /// The flag the list is given by.
    pub fn flag(self) -> &'static str {
        match self {
            Self::HotRoots => "--inline-decode-for",
            Self::Printed => "--printed",
        }
    }

    /// What the build names a codec in the list for, as a refusal says it.
    pub fn purpose(self) -> &'static str {
        match self {
            Self::HotRoots => "for its body reads to be inlined",
            Self::Printed => "to be kept printed off its hot path",
        }
    }
}

impl HotCodecs {
    /// Whether the build names the codec whose document's stem is `codec`.
    pub fn named(&self, codec: &str) -> bool {
        self.named.contains(codec)
    }

    /// Whether the body of the codec `codec` is read on the hot path: it is
    /// named, or a hot body reads it.
    pub fn is_hot(&self, codec: &str) -> bool {
        self.bodies.contains(codec)
    }

    /// The sites of the hot bodies that read the body of the codec `codec`,
    /// which call the forms held in place.
    pub fn sites_of(&self, codec: &str) -> BodyReads {
        self.sites.get(codec).copied().unwrap_or_default()
    }

    /// Whether the build keeps the codec `codec` printed off its hot path
    /// (`--printed`, docs/adr/0180, D1).
    pub fn printed(&self, codec: &str) -> bool {
        self.printed.contains(codec)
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
        self.sized.get(codec)
    }

    /// The size model's answer for every codec off the hot path the build does
    /// not keep printed, by name: what a build hands its size ledger, which
    /// reads each beside what its image holds of the codec (docs/adr/0203).
    pub fn sizes(&self) -> impl Iterator<Item = &CodecSize> + '_ {
        self.sized.values()
    }

    /// Whether the size model prints the codec `codec`, which a table would
    /// otherwise state (docs/adr/0203): a build that generates the smaller form
    /// of each cold codec prints it.
    pub fn model_prints(&self, codec: &str) -> bool {
        self.sized.get(codec).is_some_and(|size| !size.table)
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
    /// they are called (`read_into_inline`, `read_inline`, `read_with_inline`),
    /// which read them by their forms held in place. No entry point calls a
    /// form held in place.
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
    /// them, whatever the body that holds the list.
    pub entry: BodyReads,
}

impl BodyReadForms {
    /// The forms of a body a build that names its hot roots generates its cold
    /// codecs by `cold` (docs/adr/0180, D1; docs/adr/0203): a codec that would
    /// be a table is one where the build asks for tables, or for the smaller
    /// form and the size model does not print it ([`Self::model_printed`]),
    /// and a codec states its layout wherever the build makes tables at all. A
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
            ..self
        }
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
