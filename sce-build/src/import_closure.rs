// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The documents a set of documents is generated from, each once, and where
//! each one's generated unit goes.
//!
//! `sce-codegen generate` generates the document it is given and nothing that
//! document imports: a forge kind an `<sce:import>` names is a unit of its own,
//! which the importer's generated code names by package and does not contain.
//! A build of a design that imports documents, its own and the standard
//! library's, has to generate each of them as well, and each where the import
//! line that names it looks for it. This is the walk that finds them, written
//! once, so a build does not keep its own copy of it in a script beside the
//! generator (`generate --with-imports`).
//!
//! What the walk follows from a document:
//!
//! * every `<sce:import>`, resolved as the generator resolves it: an
//!   `sce:std/...` name in the library, any other `src` beside the importing
//!   document ([`stdlib::resolve`]). A statechart's imports are read wherever
//!   they are written, an in-line child's among them, since the statechart's
//!   own run generates its in-line children and so has to find theirs. An
//!   event schema whose record holds a map or a set has no wire form, and a
//!   statechart that imports it holds the record in a type of its own
//!   (docs/adr/0108, D13 item 2), so its import by a statechart, or by
//!   another such schema, names no unit: the schema is read for what it names
//!   in turn, and is a unit only where the caller, any other document's
//!   import or an element names it;
//! * the element a bounded collection, a queue or a broadcast log names by its
//!   `<sce:element-type>`, the document of that name beside it, as the import
//!   enrichment reads it ([`ImportSource::read_element`]): the holder's
//!   generated code names it by package, and an algorithm that walks a
//!   collection reads each item as it. One that is not there is no unit;
//! * every `<invoke src="sce:std/...">`: a standard statechart a statechart
//!   starts is generated in-line by its parent's own run, so it is not a unit
//!   here, but what it imports is;
//! * every entry of a hybrid `<invoke>`'s `sce:candidates`, and the document
//!   an `<invoke type="scxml" src="...">` names by its file: a document the
//!   statechart starts, generated as its child into its package, as
//!   `generate --as-child --parent-stem` generates one.
//!
//! A reference that names no document is refused where it is written, and the
//! refusal carries the chain of references that brought that document into the
//! run ([`Refusal::reached_from`]): an import three documents down is
//! otherwise reported in a file the caller never named, with nothing saying
//! why it was read.

use crate::document_source::DocumentLabel;
use crate::rows::Placed as _;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Component, Path, PathBuf};

use crate::forge::error::{
    ForgeError, GenerateError, ImportError, Located, RelatedRole, RelatedSite, SourceLocation,
    ValidationError, XmlError,
};
use crate::forge::import_source::{element_src, ImportSource};
use crate::forge::instance::InstanceRecord;
use crate::forge::model::{ForgeDocument, ParsedForge};
use crate::forge::stdlib;
use crate::forge::type_param::Arguments;
use crate::language::Language;

/// Which pipeline generates a unit, and so which rule names its package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    /// A statechart: its machine's package is named for the document's stem,
    /// written as an identifier.
    Statechart,
    /// A forge kind: its package is named for the document's own name.
    Forge,
}

/// Why a unit is in the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    /// The caller named it.
    Named,
    /// An `<sce:import>` of a document of the run names it.
    Imported,
    /// A statechart of the run starts it — an `<invoke src>` names its file,
    /// or a hybrid `<invoke>` declares it in `sce:candidates` — so it is
    /// generated as a child into the package of the statechart `parent`
    /// names, which names its children as members of its own package.
    Child { parent: String },
}

/// One document the run generates.
#[derive(Debug, Clone)]
pub struct Unit {
    /// The document as the generator takes it: the caller's spelling for a
    /// document the caller named, the library name (`sce:std/...`) for a
    /// standard one, and otherwise the path its reference resolved to, with
    /// `.` and `..` folded.
    pub document: String,
    /// One spelling per document ([`stdlib::identity`]), whatever reference
    /// reached it.
    pub identity: String,
    /// The name its unit is generated under: a forge document's own name
    /// (`name=`, which an algorithm may set apart from its file), a
    /// statechart's machine name, its stem written as an identifier
    /// ([`crate::model::statechart_machine_name`]).
    pub name: String,
    pub kind: UnitKind,
    /// Whether the document is a seam (docs/adr/0170): a unit only the lanes
    /// that generate a seam's interface write a file of
    /// ([`Self::read_as_an_import_alone`]).
    pub seam: bool,
    pub role: Role,
    /// The references that brought it into the run, the document named on
    /// the command line first; empty for a document the caller named.
    pub reached_from: Vec<RelatedSite>,
    /// The files its load read besides the document itself: the targets of
    /// its `<xi:include>`s and the fragments of its `<sce:use>`s, canonical,
    /// as the loader recorded them (`LoadedForgeSource::deps`). Inputs of its
    /// generation as much as the document is, which a depfile and an input
    /// closure (ADR 0094) name.
    pub reads: Vec<PathBuf>,
    /// Whether an `<sce:import>` of a document the run reads names it: a
    /// unit of the run, or a standard statechart one of them starts in-line.
    pub imported: bool,
    /// The instance the unit is, when an import passes its document
    /// arguments (docs/adr/0166, D6): [`Self::document`] is then its generic,
    /// and [`Self::identity`] and [`Self::name`] the instance's. `None` for a
    /// document generated as it is written.
    pub instance: Option<UnitInstance>,
}

/// The instance a [`Unit`] is (docs/adr/0166, D6).
#[derive(Debug, Clone)]
pub struct UnitInstance {
    /// The instance as the manifest and the sourcemap name it.
    pub record: InstanceRecord,
    /// The arguments that make it, each document they name named by its
    /// identity ([`crate::forge::type_param::read_anywhere`]): the arguments
    /// its generation gives its generic as the root's
    /// ([`crate::forge::type_param::scope`]), wherever the run is.
    pub arguments: Arguments,
}

impl Unit {
    /// Whether the document is the standard library's, whose source set is
    /// the library's rather than a directory's.
    pub fn is_standard(&self) -> bool {
        stdlib::names_standard(Path::new(&self.document))
    }

    /// Whether a run of `lang` reads the unit only as the import it is and
    /// writes no file of it: a seam another document of the run reaches, on a
    /// lane whose machine calls a seam through the interface another lane
    /// generates (docs/adr/0170, the amendment for a C++ machine that calls a
    /// seam, item 9: a C++ machine calls the entries of the seam's C11 header,
    /// and its generation reads the seam as the import it is). The machine's
    /// own generation reads and checks the seam; a seam the caller named is
    /// generated, or refused by name, as any document is.
    pub fn read_as_an_import_alone(&self, lang: Language) -> bool {
        self.seam
            && self.role != Role::Named
            && !crate::forge::codegen_matrix::SEAM_BACKENDS.contains(&lang)
            && crate::forge::seam_call::SEAM_CALL_LANES
                .contains(&crate::forge::standard_host::HostLane::Generated(lang))
    }

    /// Where the unit is generated, below the root every unit of the run
    /// shares: the package its importers' import lines name, or, for a child,
    /// its parent's package.
    pub fn directory(&self, lang: Language, kotlin_package_prefix: Option<&str>) -> PathBuf {
        match (&self.role, self.kind) {
            (Role::Child { parent }, _) => {
                crate::machine_unit::machine_unit_dir(parent, lang, kotlin_package_prefix)
            }
            (Role::Named | Role::Imported, UnitKind::Statechart) => {
                crate::machine_unit::machine_unit_dir(&self.name, lang, kotlin_package_prefix)
            }
            (Role::Named | Role::Imported, UnitKind::Forge) => {
                crate::forge::unit_names::forge_unit_dir(&self.name, lang)
            }
        }
    }
}

/// A walk that met a reference naming no document it could read.
#[derive(Debug)]
pub struct Refusal {
    /// The refusal, located where the reference is written, in the words the
    /// importing document's own generation would use.
    ///
    /// Boxed, as the crate keeps every returned error under clippy's
    /// `result_large_err` threshold (128 B, `forge::error::ForgeError`): a
    /// `Located<ForgeError>` already sits near it, and the chain beside it
    /// would carry the whole `Result` of every walk over it.
    pub error: Box<Located<ForgeError>>,
    /// The references that brought the document holding that reference into
    /// the run, the document named on the command line first, each a
    /// `reached-from` site (SCE_ERROR_CONTRACT §2.4). Empty when the
    /// reference is in a document the caller named.
    pub reached_from: Vec<RelatedSite>,
}

impl Refusal {
    /// The refusal as one record, the chain carried as its related sites.
    pub fn into_located(self) -> Located<ForgeError> {
        self.reached_from
            .into_iter()
            .fold(*self.error, |error, site| error.related_to(site))
    }
}

/// Where the walk reads what a document names, beside the document itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct WalkOptions<'a> {
    /// The `-I` search path a document's `<xi:include>` and `<sce:use>`
    /// fragments are found on, as `generate` is given it: a reference the
    /// expansion brings in is read where the generation would read it.
    pub include_dirs: &'a [PathBuf],
    /// The `--input-root` a candidate is looked for under first, then beside
    /// its statechart — the order `generate` stages one in.
    pub input_root: Option<&'a Path>,
}

impl WalkOptions<'_> {
    /// The options as part of the key the fact [`CLOSURE`] is kept under.
    fn key(&self) -> OptionsKey {
        OptionsKey {
            include_dirs: self.include_dirs.to_vec(),
            input_root: self.input_root.map(Path::to_path_buf),
        }
    }
}

/// [`WalkOptions`], owned: what the fact [`CLOSURE`] is kept by beside the
/// documents a walk starts from.
#[derive(Debug, PartialEq, Eq, Hash)]
struct OptionsKey {
    include_dirs: Vec<PathBuf>,
    input_root: Option<PathBuf>,
}

/// The kind of the fact [`walk`] and [`reads`] are (docs/adr/0189, D3), as
/// `crate::query` keeps it and `--timings` counts it: every document a set of
/// documents reaches.
///
/// Each is kept by the documents it starts from and its options, and given
/// again while what its walk read holds: each document it loaded and each
/// fragment its load brought in (`crate::confine`), whether each document a
/// reference names is there, the spelling of each (`stdlib::identity`), and
/// the reads of each parse it asked. So a document edited to name another is
/// walked again. A refusal is not kept.
pub const CLOSURE: &str = "closure";

/// Every document `named` reaches, each once, in the order the walk reached
/// it: the named ones first, then each reference of each, breadth first.
///
/// A document named by the caller that a statechart of the run also starts as
/// a child is generated as that statechart's child only: generated as a
/// machine of its own as well, it would be a second copy nothing starts.
///
/// The fact [`CLOSURE`]: one walk per set of documents and options, while
/// what it read holds.
pub fn walk(named: &[String], options: WalkOptions<'_>) -> Result<Vec<Unit>, Refusal> {
    crate::query::get(CLOSURE, (named.to_vec(), options.key()), || {
        units_reached(named, options)
    })
}

/// What [`walk`] answers, walked.
fn units_reached(named: &[String], options: WalkOptions<'_>) -> Result<Vec<Unit>, Refusal> {
    let mut pending: VecDeque<Pending> = named
        .iter()
        .map(|document| Pending {
            document: document.clone(),
            role: PendingRole::Named,
            reached_from: Vec::new(),
            instance: None,
        })
        .collect();
    let mut seen: BTreeSet<(String, Option<String>)> = BTreeSet::new();
    let mut units: Vec<Unit> = Vec::new();
    // Every document an `<sce:import>` of a document read here names, by
    // identity: what a unit's `imported` answers.
    let mut imported: BTreeSet<String> = BTreeSet::new();
    // The identity of the instance each instance unit's name was first given
    // to (docs/adr/0166, D6): one name is one unit, so a second instance
    // under it is refused.
    let mut instance_units: BTreeMap<String, String> = BTreeMap::new();
    // docs/adr/0108, D13 item 2: every event schema read here whose record
    // holds a map or a set, by identity, and every document a reference names
    // the unit of, by identity: an element, and an import written anywhere
    // but in a statechart or in such a schema, each of which holds the record
    // of such a schema in a type of its own and names no unit of it.
    let mut map_holders: BTreeSet<String> = BTreeSet::new();
    let mut unit_named: BTreeSet<String> = BTreeSet::new();
    // docs/adr/0225, D7, sixteenth amendment: the site of each chain of the
    // set, no two of which are one number.
    let mut chain_sites = crate::forge::chain_site::ChainSites::default();
    while let Some(next) = pending.pop_front() {
        let identity = match &next.instance {
            Some(instance) => instance.identity.clone(),
            None => stdlib::identity(Path::new(&next.document)),
        };
        // A child is generated into its parent's package, so one document is
        // a unit once per package it is started in.
        let package = package_of(&next.role);
        if !seen.insert((identity.clone(), package.clone())) {
            continue;
        }
        let refused = |error: Located<ForgeError>| Refusal {
            error: Box::new(error),
            reached_from: next.reached_from.clone(),
        };
        let loaded = crate::document_source::load_forge_source(
            Path::new(&next.document),
            options.include_dirs,
        )
        .map_err(refused)?;
        let text = loaded.text();
        let label = DocumentLabel::for_input_path(&next.document);
        // An instance reads as the document its arguments make, named for its
        // unit; its own imports are read from its generic's directory.
        let (kind, name, references, seam) = if let Some(instance) = &next.instance {
            (
                UnitKind::Forge,
                instance.record.unit.clone(),
                forge_references(&instance.parsed, &instance.text),
                matches!(instance.parsed.document, ForgeDocument::Seam(_)),
            )
        } else {
            match crate::document_source::classify_document(text) {
                crate::pipeline::Pipeline::Forge => {
                    let parsed = crate::forge::parser::parse_forge_with_imports(text, label)
                        .map_err(|error| refused(loaded.positions.authored(error)))?
                        .ok_or_else(|| {
                            refused(Located::new(
                                ValidationError::WrongPipeline {
                                    kind: crate::forge::model::ForgeKind::Statechart,
                                    pipeline: crate::pipeline::Pipeline::Forge,
                                }
                                .into(),
                                label.diagnostic_label,
                                None,
                                None,
                            ))
                        })?;
                    if crate::forge::record_map::holds_map(&parsed, &containing_dir(&next.document))
                    {
                        map_holders.insert(identity.clone());
                    }
                    chain_sites
                        .hold(&parsed.document, |line| {
                            loaded.positions.authored_location(&SourceLocation {
                                file: label.diagnostic_label.to_string(),
                                line,
                                col: None,
                            })
                        })
                        .map_err(refused)?;
                    (
                        UnitKind::Forge,
                        parsed.document.name().to_string(),
                        forge_references(&parsed, text),
                        matches!(parsed.document, ForgeDocument::Seam(_)),
                    )
                }
                // Named as the statechart parser names the machine: the stem
                // written as an identifier, which its package is named for.
                crate::pipeline::Pipeline::Scxml => {
                    let mut references = statechart_references(text);
                    read_statechart_arguments(text, label.diagnostic_label, &mut references)
                        .map_err(|error| refused(loaded.positions.authored(error)))?;
                    (
                        UnitKind::Statechart,
                        crate::model::statechart_machine_name(label.identifier),
                        references,
                        false,
                    )
                }
            }
        };
        // The package this document's children are generated into: its own,
        // or, for a child, the one it was generated into itself.
        let children_package = package.unwrap_or_else(|| name.clone());
        let base = containing_dir(&next.document);
        // Whether an import written in this document names the unit of the
        // document it reads, whatever that document is.
        let names_units = kind == UnitKind::Forge && !map_holders.contains(&identity);
        for reference in references {
            let site = loaded.positions.authored_location(&SourceLocation {
                file: label.diagnostic_label.to_string(),
                line: reference.line,
                col: None,
            });
            let at_site = |error: ForgeError| {
                refused(Located::new(error, site.file.clone(), site.line, site.col))
            };
            let mut reached_from = next.reached_from.clone();
            reached_from.push(RelatedSite {
                role: RelatedRole::ReachedFrom,
                location: site.clone(),
                actual: reference.actual.clone(),
            });
            let (document, role) = match reference.by {
                By::Import => {
                    let source = ImportSource::read_src(&base, &reference.src)
                        .map_err(|error| at_site(error.into()))?;
                    // What the importer's own generation refuses, refused
                    // here first: a statechart is not a unit an import names,
                    // save a `test-component`, the statechart a test
                    // configuration imports as its MTC or a PTC
                    // (docs/SCE_TEST_PROFILE.md §11.6), which is a unit of its
                    // own as any statechart is.
                    if matches!(
                        crate::document_source::classify_document(&source.content),
                        crate::pipeline::Pipeline::Scxml
                    ) && !source.is_test_component()
                    {
                        return Err(at_site(
                            ImportError::NotForge {
                                src: reference.src.clone(),
                            }
                            .into(),
                        ));
                    }
                    // docs/adr/0166, D5 and D6: the unit an import that passes
                    // arguments names is the instance they make, read as the
                    // importer's own read reads it: one unit per instance,
                    // however many documents import it, named for it.
                    if !reference.arguments.is_empty() {
                        let read = crate::forge::import_source::imported_src(
                            &base,
                            &reference.src,
                            &reference.arguments,
                        )
                        .map_err(|failure| {
                            refused(failure.located(|error| {
                                Located::new(error.into(), site.file.clone(), site.line, site.col)
                            }))
                        })?;
                        if let (Some(instance), Some(parsed)) = (read.source.instance, read.parsed)
                        {
                            let unit = instance.record.unit.clone();
                            match instance_units.get(&unit) {
                                Some(first) if *first != instance.identity => {
                                    return Err(at_site(
                                        GenerateError::InstanceNameCollision {
                                            unit,
                                            first: first.clone(),
                                            second: instance.identity,
                                        }
                                        .into(),
                                    ));
                                }
                                Some(_) => {}
                                None => {
                                    instance_units.insert(unit, instance.identity.clone());
                                }
                            }
                            imported.insert(instance.identity.clone());
                            pending.push_back(Pending {
                                document: as_generated(&source.path),
                                role: PendingRole::Imported,
                                reached_from,
                                instance: Some(Box::new(PendingInstance {
                                    identity: instance.identity,
                                    record: instance.record,
                                    arguments: crate::forge::type_param::read_anywhere(
                                        &reference.arguments,
                                        &base,
                                    ),
                                    text: read.source.content,
                                    parsed,
                                })),
                            });
                            continue;
                        }
                    }
                    let document = as_generated(&source.path);
                    let named = stdlib::identity(Path::new(&document));
                    if names_units {
                        unit_named.insert(named.clone());
                    }
                    imported.insert(named);
                    (document, PendingRole::Imported)
                }
                // The element a collection, a queue or a log holds is a unit of
                // its own, which the holder's generated code names by package.
                // One that is not beside the holder is no unit of the run: a
                // document set that holds it elsewhere names it itself.
                By::Element => match ImportSource::read_element(&base, &reference.src) {
                    Ok(Some(source)) => {
                        let document = as_generated(&source.path);
                        unit_named.insert(stdlib::identity(Path::new(&document)));
                        (document, PendingRole::Imported)
                    }
                    Ok(None) => continue,
                    Err(error) => return Err(at_site(error.into())),
                },
                By::StandardChild => {
                    let path = stdlib::resolve(&base, &reference.src);
                    if stdlib::lookup(&path).is_none() {
                        return Err(at_site(
                            XmlError::FileNotFound {
                                path: format!(
                                    "{} (the SCE standard library built into this sce-codegen)",
                                    path.display()
                                ),
                            }
                            .into(),
                        ));
                    }
                    (
                        as_generated(&path),
                        PendingRole::InLine {
                            parent: children_package.clone(),
                        },
                    )
                }
                By::Candidate => {
                    let path = candidate_document(&base, options.input_root, &reference.src)
                        .ok_or_else(|| {
                            at_site(
                                XmlError::FileNotFound {
                                    path: format!(
                                        "{} (an sce:candidates entry, looked for under the \
                                         input root and beside {})",
                                        reference.src, label.diagnostic_label
                                    ),
                                }
                                .into(),
                            )
                        })?;
                    (
                        as_generated(&path),
                        PendingRole::Child {
                            parent: children_package.clone(),
                        },
                    )
                }
                By::FileChild => {
                    let path = base.join(&reference.src);
                    if !crate::confine::exists(&path) {
                        return Err(at_site(
                            XmlError::FileNotFound {
                                path: format!(
                                    "{} (the child an <invoke src> names, beside {})",
                                    path.display(),
                                    label.diagnostic_label
                                ),
                            }
                            .into(),
                        ));
                    }
                    (
                        as_generated(&path),
                        PendingRole::Child {
                            parent: children_package.clone(),
                        },
                    )
                }
            };
            pending.push_back(Pending {
                document,
                role,
                reached_from,
                instance: None,
            });
        }
        let role = match next.role {
            PendingRole::Named => Role::Named,
            PendingRole::Imported => Role::Imported,
            PendingRole::Child { parent } => Role::Child { parent },
            // Generated by its parent's own run, in-line.
            PendingRole::InLine { .. } => continue,
        };
        units.push(Unit {
            document: next.document,
            identity,
            name,
            kind,
            seam,
            role,
            reached_from: next.reached_from,
            reads: loaded.deps,
            imported: false,
            instance: next.instance.map(|instance| UnitInstance {
                record: instance.record,
                arguments: instance.arguments,
            }),
        });
    }
    for unit in &mut units {
        unit.imported = imported.contains(&unit.identity);
    }
    let started: BTreeSet<String> = units
        .iter()
        .filter(|unit| matches!(unit.role, Role::Child { .. }))
        .map(|unit| unit.identity.clone())
        .collect();
    units.retain(|unit| {
        !(unit.role == Role::Named
            && unit.kind == UnitKind::Statechart
            && started.contains(&unit.identity))
    });
    // docs/adr/0108, D13 item 2: a schema whose record holds a map or a set,
    // reached only by imports that name no unit of it, is no unit of the run.
    units.retain(|unit| {
        unit.role != Role::Imported
            || !map_holders.contains(&unit.identity)
            || unit_named.contains(&unit.identity)
    });
    Ok(units)
}

/// Every file the generation of `seeds` reads, each once, the seeds first:
/// every document reached from them by every kind of reference [`walk`]
/// follows, transitively, every fragment the load of each read (its
/// `<xi:include>` targets and `<sce:use>` fragments), and every shape file a
/// statechart's `<sce:migration>` names ([`migration_shapes`]).
///
/// The input closure a generated file's header digests (ADR 0094 section 1)
/// is taken over this list. It is [`walk`] made total where that walk is
/// strict, since a closure is taken before a generation and must not refuse
/// what the generation reports in its own words, or not at all: a reference
/// that names no document reads nothing; a document that does not load
/// contributes itself and nothing it names; a statechart a parent starts,
/// in-line or as a child, is followed as an import is, since the parent's
/// generation reads it. A child the parent starts by `src` is followed where
/// the parent's parse reads it, under `input_root` first and then where `src`
/// points, and a candidate as [`walk`] finds one.
///
/// A document is spelled as the generator takes it (a standard one by its
/// library name, a file with `.` and `..` folded); a fragment as the loader
/// recorded it, canonical.
///
/// The fact [`CLOSURE`]: one walk per set of seeds and options, while what
/// it read holds.
pub fn reads(seeds: &[PathBuf], options: WalkOptions<'_>) -> Vec<PathBuf> {
    let walked = crate::query::get(CLOSURE, (seeds.to_vec(), options.key()), || {
        Ok::<_, std::convert::Infallible>(files_read(seeds, options))
    });
    walked.unwrap_or_else(|never| match never {})
}

/// What [`reads`] answers, walked.
fn files_read(seeds: &[PathBuf], options: WalkOptions<'_>) -> Vec<PathBuf> {
    let mut pending: VecDeque<PathBuf> = seeds.iter().cloned().collect();
    let mut walked: BTreeSet<String> = BTreeSet::new();
    let mut listed: BTreeSet<String> = BTreeSet::new();
    let mut found: Vec<PathBuf> = Vec::new();
    while let Some(document) = pending.pop_front() {
        let identity = stdlib::identity(&document);
        if !walked.insert(identity.clone()) {
            continue;
        }
        if listed.insert(identity) {
            found.push(document.clone());
        }
        let Ok(loaded) = crate::document_source::load_forge_source(&document, options.include_dirs)
        else {
            continue;
        };
        for fragment in &loaded.deps {
            if listed.insert(stdlib::identity(fragment)) {
                found.push(fragment.clone());
            }
        }
        let base = document.parent().map(Path::to_path_buf).unwrap_or_default();
        for shape in migration_shapes(loaded.text(), &base, options.input_root) {
            if listed.insert(stdlib::identity(&shape)) {
                found.push(shape);
            }
        }
        for reference in statechart_references(loaded.text())
            .into_iter()
            .chain(element_references(loaded.text()))
        {
            if let Some(next) = read_of(&base, options.input_root, &reference) {
                pending.push_back(next);
            }
        }
    }
    found
}

/// The shape files the `<sce:migration>`s of a statechart's text name, its
/// `from` and its `to` (docs/adr/0109, D11), canonical, as its parse records
/// them read (`forge::saved_migration::read`). Each is read where the parse
/// reads it: from the directory the document's imports are read from, its own,
/// or `input_root` when the document is a staged copy whose imports lie there
/// and not beside it (`SCXMLParser::import_dir`). A file that is not there
/// reads nothing: the step that names it is refused where the machine is built.
///
/// Read from the root's own elements, as the parse reads a migration and an
/// import; a text that is not well-formed names nothing.
fn migration_shapes(text: &str, base: &Path, input_root: Option<&Path>) -> Vec<PathBuf> {
    let Ok(document) = crate::nesting::document(text) else {
        return Vec::new();
    };
    let root = document.root_element();
    let sce_children = |local: &'static str| {
        root.children().filter(move |node| {
            node.is_element()
                && node.tag_name().namespace() == Some(crate::template::SCE_EXT_NS)
                && node.tag_name().name() == local
        })
    };
    let imports: Vec<&str> = sce_children("import")
        .filter_map(|node| node.attribute("src"))
        .collect();
    let holds_every_import = |dir: &Path| {
        imports.iter().all(|src| {
            let path = stdlib::resolve(dir, src);
            stdlib::names_standard(&path) || crate::confine::exists(&path)
        })
    };
    let dir = if holds_every_import(base) {
        base
    } else {
        input_root
            .filter(|root| holds_every_import(root))
            .unwrap_or(base)
    };
    sce_children("migration")
        .flat_map(|node| [node.attribute("from"), node.attribute("to")])
        .flatten()
        .filter_map(|shape| crate::confine::canonicalize(&dir.join(shape)).ok())
        .collect()
}

/// The document `reference`, written in a document whose directory is `base`,
/// is read from, spelled as [`reads`] lists it; `None` when it names none.
fn read_of(base: &Path, input_root: Option<&Path>, reference: &Reference) -> Option<PathBuf> {
    let path = match reference.by {
        By::Import | By::StandardChild => stdlib::resolve(base, &reference.src),
        By::Element => stdlib::resolve(base, &element_src(&reference.src)),
        By::Candidate => candidate_document(base, input_root, &reference.src)?,
        By::FileChild => {
            let roots: Vec<PathBuf> = input_root.map(Path::to_path_buf).into_iter().collect();
            crate::parser::locate_child_document(&roots, Some(base), reference.read.as_deref()?)?
        }
    };
    if stdlib::names_standard(&path) {
        return stdlib::lookup(&path).map(|_| PathBuf::from(stdlib::identity(&path)));
    }
    crate::confine::exists(&path).then(|| PathBuf::from(as_generated(&path)))
}

/// A document waiting to be read.
struct Pending {
    document: String,
    role: PendingRole,
    reached_from: Vec<RelatedSite>,
    /// The instance an import that passes arguments names of the document,
    /// which is then its generic. Boxed, as it holds a whole read document.
    instance: Option<Box<PendingInstance>>,
}

/// An instance waiting to be read as a unit (docs/adr/0166, D6): its
/// identity, its record, the arguments that make it, read anywhere, and the
/// document they make, its text and its read.
struct PendingInstance {
    identity: String,
    record: InstanceRecord,
    arguments: Arguments,
    text: String,
    parsed: ParsedForge,
}

/// Why a document is waiting to be read.
enum PendingRole {
    Named,
    Imported,
    Child {
        parent: String,
    },
    /// A standard statechart a statechart of the run starts by its library
    /// name: generated in-line with its parent, and read here only for what
    /// it names in turn.
    InLine {
        parent: String,
    },
}

/// The package a document of `role` is generated into when it is not its
/// own: a child's parent's.
fn package_of(role: &PendingRole) -> Option<String> {
    match role {
        PendingRole::Child { parent } | PendingRole::InLine { parent } => Some(parent.clone()),
        PendingRole::Named | PendingRole::Imported => None,
    }
}

/// How a reference names a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    /// `<sce:import src>`.
    Import,
    /// `<sce:element-type>`, its `src` the element type it names: the
    /// document read beside the holder (`ImportSource::read_element`).
    Element,
    /// `<invoke src="sce:std/...">`.
    StandardChild,
    /// An entry of `<invoke sce:candidates>`.
    Candidate,
    /// `<invoke type="scxml" src="...">` naming the child's file, its `src`
    /// already reduced to the `<stem>.scxml` the parent's own generation
    /// stages and reads the child as.
    FileChild,
}

/// One reference of a document, with the row it is written on in the text the
/// walk read.
struct Reference {
    src: String,
    line: Option<u32>,
    by: By,
    /// The reference as the document spells it, when the whole of it is
    /// written on `line` (SCE_ERROR_CONTRACT §3.1.1): what a `reached-from`
    /// site it is carries as its `actual`. `None` where nothing on that row
    /// spells it, and for a reference the walk derives rather than reads.
    actual: Option<String>,
    /// For a [`By::FileChild`], the child's document as the parent's parse
    /// reads it for its interface: the directory `src` names, holding
    /// `<stem>.scxml` (`model::ScxmlInvokeInfo::child_document_path`), which
    /// [`reads`] follows. `None` for every other reference.
    read: Option<PathBuf>,
    /// The arguments an `<sce:import>` passes the document it names
    /// (docs/adr/0166, D3), as the forge parse reads them: where it passes
    /// any, the unit it names is that document's instance, not the document's
    /// own. Empty for every other reference.
    arguments: Arguments,
}

/// Every reference of the forge document `parsed`, read from `text`: each
/// `<sce:import>`, with the arguments it passes, each element it holds, and,
/// for a link that names the event its refusals are posted as or the one it
/// signals its backpressure by, the record that event carries.
fn forge_references(parsed: &ParsedForge, text: &str) -> Vec<Reference> {
    let mut found: Vec<Reference> = parsed
        .imports
        .iter()
        .map(|import| Reference {
            src: import.src.clone(),
            line: import.line,
            by: By::Import,
            actual: None,
            read: None,
            arguments: import.arguments.clone(),
        })
        .chain(element_references(text))
        .collect();
    // docs/adr/0111, D2: a link that posts its refusals posts each with the
    // record a refusal is typed by, and one that signals its backpressure
    // signals with the record a signal is typed by, which a document that
    // imports the link imports with it where its text does not
    // (`crate::forge::link_dial::derive_imports`).
    if let ForgeDocument::Link(link) = &parsed.document {
        for (declared, src) in [
            (
                link.instances.refused.is_some(),
                crate::model::LINK_REFUSAL_SRC,
            ),
            (
                link.instances.backpressure_event.is_some(),
                crate::model::LINK_BACKPRESSURE_SRC,
            ),
        ] {
            if declared && !found.iter().any(|r| r.by == By::Import && r.src == src) {
                found.push(Reference {
                    src: src.to_string(),
                    line: None,
                    by: By::Import,
                    actual: None,
                    read: None,
                    arguments: Arguments::default(),
                });
            }
        }
    }
    found
}

/// The arguments each `<sce:import>` of a statechart's text passes
/// (docs/adr/0166, D3), given to the reference written on its row: read as
/// the statechart's parse reads them ([`crate::forge::parser::parse_imports`]),
/// on the root and on each in-line child whose imports pass any, and only
/// there, so a statechart that passes none is read here as it always was. A
/// text that is not well-formed passes none here; its own generation reports
/// why.
fn read_statechart_arguments(
    text: &str,
    doc_name: &str,
    references: &mut [Reference],
) -> Result<(), Located<ForgeError>> {
    let Ok(document) = crate::nesting::document(text) else {
        return Ok(());
    };
    let holders = document.descendants().filter(|node| {
        node.children()
            .any(|child| is_sce_import(&child) && passes_arguments(&child))
    });
    for holder in holders {
        for import in crate::forge::parser::parse_imports(&holder, doc_name)? {
            if import.arguments.is_empty() {
                continue;
            }
            if let Some(reference) = references.iter_mut().find(|reference| {
                reference.by == By::Import
                    && reference.line == import.line
                    && reference.src == import.src
            }) {
                reference.arguments = import.arguments;
            }
        }
    }
    Ok(())
}

/// Whether `node` is an `<sce:import>`.
fn is_sce_import(node: &roxmltree::Node) -> bool {
    node.is_element()
        && node.tag_name().name() == "import"
        && node.tag_name().namespace() == Some(crate::template::SCE_EXT_NS)
}

/// The element a bounded collection, a queue or a broadcast log holds, which
/// its `<sce:element-type>` names ([`By::Element`]): a document the holder's
/// generation reads, and the one an algorithm that walks a collection reads
/// each item as. Read from the root's own elements, as the forge parse reads
/// it; a text that is not well-formed, and any other kind, names none.
fn element_references(text: &str) -> Vec<Reference> {
    let Ok(document) = crate::nesting::document(text) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for node in document.root_element().children() {
        let tag = node.tag_name();
        if !node.is_element()
            || tag.name() != "element-type"
            || tag.namespace() != Some(crate::template::SCE_EXT_NS)
        {
            continue;
        }
        let element_type = node.text().unwrap_or("").trim();
        if element_type.is_empty() {
            continue;
        }
        found.push(Reference {
            src: element_type.to_string(),
            line: Some(document.place_at(node.range().start).row),
            by: By::Element,
            actual: None,
            read: None,
            arguments: Arguments::default(),
        });
    }
    found
}

/// Every reference a statechart's text makes, in document order: each
/// `<sce:import>` (an in-line child's among them), each `<invoke>` that starts
/// a standard statechart by its library name, and each entry of each
/// `sce:candidates`.
///
/// Read from its elements, never from its text, as
/// [`stdlib::import_sources`] reads them. A text that is not well-formed
/// names nothing here; its own generation reports why.
fn statechart_references(text: &str) -> Vec<Reference> {
    let Ok(document) = crate::nesting::document(text) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for node in document.descendants().filter(|node| node.is_element()) {
        let line = Some(document.place_at(node.range().start).row);
        // The `src` as written, where the whole of it sits on the element's
        // own row: the row a site of this reference names.
        let src_spelled = || {
            crate::attribute_spelling::AttributeSpelling::of(&node, None, "src")
                .filter(|spelling| Some(spelling.row()) == line)
                .and_then(|spelling| {
                    spelling
                        .value()
                        .and_then(|written| written.on_one_row())
                        .map(str::to_string)
                })
        };
        let tag = node.tag_name();
        if tag.name() == "import" && tag.namespace() == Some(crate::template::SCE_EXT_NS) {
            if let Some(src) = node.attribute("src") {
                found.push(Reference {
                    src: src.to_string(),
                    line,
                    by: By::Import,
                    actual: src_spelled(),
                    read: None,
                    arguments: Arguments::default(),
                });
            }
        } else if tag.name() == "invoke" && tag.namespace() == Some(crate::model::SCXML_NAMESPACE) {
            if let Some(src) = node
                .attribute("src")
                .filter(|src| src.starts_with(stdlib::SCHEME))
            {
                found.push(Reference {
                    src: src.to_string(),
                    line,
                    by: By::StandardChild,
                    actual: src_spelled(),
                    read: None,
                    arguments: Arguments::default(),
                });
            } else if let Some((file, read)) = file_child(&node) {
                found.push(Reference {
                    src: file,
                    line,
                    by: By::FileChild,
                    actual: src_spelled(),
                    read: Some(read),
                    arguments: Arguments::default(),
                });
            }
            if let Some(entries) = crate::sce_attr::read(&node, "candidates") {
                for entry in entries.split_whitespace() {
                    if let Some(candidate) = crate::model::InvokeCandidate::from_path(entry) {
                        found.push(Reference {
                            src: candidate.path,
                            line,
                            by: By::Candidate,
                            actual: None,
                            read: None,
                            arguments: Arguments::default(),
                        });
                    }
                }
            }
        }
    }
    // docs/adr/0111, D3: a kind of host handle declared on the root reads the
    // records its index and its ends are typed by, imported by the document's
    // parse where its text does not import them
    // (`crate::forge::host_handle::derive_imports`).
    if let Some(declared) = document.root_element().children().find(|node| {
        node.tag_name().name() == "host-handle"
            && node.tag_name().namespace() == Some(crate::template::SCE_EXT_NS)
    }) {
        let line = Some(document.place_at(declared.range().start).row);
        for src in [
            crate::model::SLOT_INDEX_SRC,
            crate::model::HOST_HANDLE_END_SRC,
        ] {
            if found.iter().any(|r| r.by == By::Import && r.src == src) {
                continue;
            }
            found.push(Reference {
                src: src.to_string(),
                line,
                by: By::Import,
                actual: None,
                read: None,
                arguments: Arguments::default(),
            });
        }
    }
    // docs/adr/0111, D1: an import of a link reads the records its table's
    // handles and events are typed by, imported by the document's parse where
    // its text does not import them (`crate::forge::link_dial::derive_imports`).
    if let Some(imported) = document.root_element().children().find(|node| {
        node.tag_name().name() == "import"
            && node.tag_name().namespace() == Some(crate::template::SCE_EXT_NS)
            && node.attribute("kind") == Some("link")
    }) {
        let line = Some(document.place_at(imported.range().start).row);
        for src in [
            crate::model::SLOT_INDEX_SRC,
            crate::model::LINK_OPENED_SRC,
            crate::model::LINK_DIAL_FAILED_SRC,
            crate::model::LINK_CLOSED_SRC,
        ] {
            if found.iter().any(|r| r.by == By::Import && r.src == src) {
                continue;
            }
            found.push(Reference {
                src: src.to_string(),
                line,
                by: By::Import,
                actual: None,
                read: None,
                arguments: Arguments::default(),
            });
        }
    }
    found
}

/// Whether the `<sce:import>` `node` passes the document it names arguments:
/// a `<sce:type-arg>`, `<sce:bound-arg>` or `<sce:algorithm-arg>` child, as
/// the forge parse reads them (docs/adr/0166, D3).
fn passes_arguments(node: &roxmltree::Node) -> bool {
    node.children().any(|child| {
        child.tag_name().namespace() == Some(crate::template::SCE_EXT_NS)
            && matches!(
                child.tag_name().name(),
                "type-arg" | "bound-arg" | "algorithm-arg"
            )
    })
}

/// The file of the child an `<invoke>` starts by its `src`, as the parser
/// reads one (`parser::is_scxml_invoke_type` and the static `src` arm of the
/// invoke reader): an SCXML child — `type` absent or naming SCXML — with a
/// `src`, no `srcexpr` and no `contentexpr`, whose child is the document
/// `<stem>.scxml` beside the parent, the stem taken from `src` with a `file:`
/// scheme dropped. A `src` that names a Mesh peer (`#machine`) starts no
/// document of its own and is not one.
///
/// Beside that name, the path the parent's parse reads the child from for its
/// interface: the same file name in the directory `src` names
/// (`model::ScxmlInvokeInfo::child_document_path`), which [`reads`] follows.
fn file_child(node: &roxmltree::Node) -> Option<(String, PathBuf)> {
    let src = node.attribute("src").filter(|src| !src.is_empty())?;
    let written = |name: &str| node.attribute(name).is_some_and(|value| !value.is_empty());
    let dynamic = written("srcexpr") || written("contentexpr");
    if dynamic || src.starts_with('#') {
        return None;
    }
    if !crate::parser::is_scxml_invoke_type(node.attribute("type").unwrap_or("")) {
        return None;
    }
    let stripped = src.replace("file:", "");
    let stripped = Path::new(&stripped);
    let file = format!("{}.scxml", stripped.file_stem()?.to_str()?);
    let read = stripped.parent().unwrap_or(Path::new("")).join(&file);
    Some((file, read))
}

/// The document a candidate entry names: under `input_root` first, then
/// beside its statechart, as `generate` stages one; a standard statechart's
/// candidate inside the library.
fn candidate_document(base: &Path, input_root: Option<&Path>, entry: &str) -> Option<PathBuf> {
    let beside = stdlib::resolve(base, entry);
    if stdlib::names_standard(&beside) {
        return stdlib::lookup(&beside).map(|_| beside);
    }
    input_root
        .map(|root| root.join(entry))
        .into_iter()
        .chain(std::iter::once(beside))
        .find(|path| crate::confine::exists(path))
}

/// The directory a document named as the generator takes it lives in: its
/// library directory for a standard one, and an empty path, which joins as the
/// working directory, for a bare file name.
fn containing_dir(document: &str) -> PathBuf {
    Path::new(document)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

/// A resolved reference spelled as the generator is handed it: a standard
/// document by its library name, folded ([`stdlib::identity`]); a file by its
/// path with `.` and `..` folded, so the provenance a generated file carries
/// does not spell the route an import took to it.
fn as_generated(path: &Path) -> String {
    if stdlib::names_standard(path) {
        return stdlib::identity(path);
    }
    lexically_folded(path).display().to_string()
}

/// `path` with every `.` dropped and every `..` folded into the directory
/// before it, where there is one: lexical, since a document a reference names
/// is spelled, not opened, here.
fn lexically_folded(path: &Path) -> PathBuf {
    let mut folded = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(folded.components().next_back(), Some(Component::Normal(_))) {
                    folded.pop();
                } else {
                    folded.push("..");
                }
            }
            Component::Normal(_) | Component::RootDir | Component::Prefix(_) => {
                folded.push(component.as_os_str());
            }
        }
    }
    folded
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const SCXML_HEAD: &str =
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext""#;

    /// An algorithm document named `name` that imports `imports`, each
    /// `(src, alias)`.
    fn algorithm(name: &str, imports: &[(&str, &str)]) -> String {
        let lines: String = imports
            .iter()
            .map(|(src, alias)| {
                format!("  <sce:import kind=\"algorithm\" src=\"{src}\" as=\"{alias}\"/>\n")
            })
            .collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} sce:kind=\"algorithm\" \
             name=\"{name}\" version=\"1.0\">\n{lines}  <sce:signature>\n    <sce:param \
             name=\"n\" type=\"uint8\"/>\n    <sce:return type=\"bool\"/>\n  \
             </sce:signature>\n  <sce:body>\n    <sce:return expr=\"n % 2 === 0\"/>\n  \
             </sce:body>\n</scxml>\n"
        )
    }

    /// A statechart whose body is `body`, written after its root element.
    fn statechart(name: &str, body: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} version=\"1.0\" \
             initial=\"idle\" name=\"{name}\">\n{body}  <state id=\"idle\"/>\n</scxml>\n"
        )
    }

    fn write(dir: &Path, file: &str, text: &str) -> String {
        let path = dir.join(file);
        fs::write(&path, text).expect("write a document");
        path.display().to_string()
    }

    fn walked(named: &[String]) -> Vec<Unit> {
        walk(named, WalkOptions::default())
            .unwrap_or_else(|refusal| panic!("the walk was refused: {}", refusal.error))
    }

    /// A statechart that declares `<sce:migration from to>`, with its shape files
    /// under `shapes/`.
    fn migrating(name: &str, steps: &[(&str, &str)], imports: &str) -> String {
        let steps: String = steps
            .iter()
            .map(|(from, to)| {
                format!("  <sce:migration from=\"shapes/{from}\" to=\"shapes/{to}\"/>\n")
            })
            .collect();
        statechart(name, &format!("{imports}{steps}"))
    }

    fn shape_file(dir: &Path, file: &str) -> PathBuf {
        let shapes = dir.join("shapes");
        fs::create_dir_all(&shapes).expect("a shapes directory");
        let path = shapes.join(file);
        fs::write(&path, "sce-saved-state-shape 1\n").expect("write a shape file");
        fs::canonicalize(&path).expect("a shape file resolves")
    }

    /// docs/adr/0109, D11: the parse of a statechart that declares a migration
    /// reads the shape files its steps name, beside it, so they are read here
    /// once each; one not written reads nothing.
    #[test]
    fn the_shape_files_a_migration_names_are_read_beside_the_statechart() {
        let dir = tempfile::tempdir().expect("temp dir");
        let first = shape_file(dir.path(), "1.shape");
        let second = shape_file(dir.path(), "2.shape");
        let machine = write(
            dir.path(),
            "machine.scxml",
            &migrating(
                "machine",
                &[("1.shape", "2.shape"), ("2.shape", "3.shape")],
                "",
            ),
        );

        let read = reads(&[PathBuf::from(&machine)], WalkOptions::default());
        assert_eq!(read, [PathBuf::from(&machine), first, second]);
    }

    /// A staged copy whose imports are not beside it reads its shape files from
    /// the input root, where its imports are, as `SCXMLParser::import_dir` does.
    #[test]
    fn a_staged_copy_reads_its_shape_files_where_its_imports_are() {
        let original = tempfile::tempdir().expect("temp dir");
        let staged = tempfile::tempdir().expect("temp dir");
        write(
            original.path(),
            "inner.scxml",
            &algorithm("inner_even", &[]),
        );
        let shape = shape_file(original.path(), "1.shape");
        // Beside the copy, a shape file the parse does not read.
        shape_file(staged.path(), "1.shape");
        let text = migrating(
            "machine",
            &[("1.shape", "2.shape")],
            "  <sce:import kind=\"algorithm\" src=\"inner.scxml\" as=\"Inner\"/>\n",
        );
        write(original.path(), "machine.scxml", &text);
        let machine = write(staged.path(), "machine.scxml", &text);

        let read = reads(
            &[PathBuf::from(&machine)],
            WalkOptions {
                include_dirs: &[],
                input_root: Some(original.path()),
            },
        );
        assert!(
            read.contains(&shape),
            "the shape file under the input root is read: {read:?}"
        );
        assert!(
            !read.contains(
                &fs::canonicalize(staged.path().join("shapes/1.shape")).expect("resolves")
            ),
            "the shape file beside the copy is not read: {read:?}"
        );
    }

    #[test]
    fn an_import_of_an_import_and_the_library_behind_it_are_reached_once() {
        let dir = tempfile::tempdir().expect("temp dir");
        write(
            dir.path(),
            "algorithm_inner.scxml",
            &algorithm("inner_even", &[]),
        );
        write(
            dir.path(),
            "algorithm_outer.scxml",
            &algorithm("outer_pick", &[("algorithm_inner.scxml", "inner")]),
        );
        let machine = write(
            dir.path(),
            "machine.scxml",
            &statechart(
                "machine",
                "  <sce:import kind=\"algorithm\" src=\"algorithm_outer.scxml\" as=\"Outer\"/>\n  \
                 <sce:import kind=\"algorithm\" src=\"algorithm_inner.scxml\" as=\"Inner\"/>\n  \
                 <sce:import kind=\"algorithm\" src=\"sce:std/time/days_from_civil.scxml\" \
                 as=\"Civil\"/>\n",
            ),
        );

        let units = walked(std::slice::from_ref(&machine));
        let names: Vec<(&str, &Role)> = units
            .iter()
            .map(|unit| (unit.name.as_str(), &unit.role))
            .collect();
        assert_eq!(
            names,
            [
                ("machine", &Role::Named),
                ("outer_pick", &Role::Imported),
                ("inner_even", &Role::Imported),
                ("days_from_civil", &Role::Imported),
                ("days_in_month", &Role::Imported),
                ("is_leap_year", &Role::Imported),
            ],
            "each document once, breadth first, the library's by its own imports"
        );
        let standard: Vec<&str> = units
            .iter()
            .filter(|unit| unit.is_standard())
            .map(|unit| unit.document.as_str())
            .collect();
        assert_eq!(
            standard,
            [
                "sce:std/time/days_from_civil.scxml",
                "sce:std/time/days_in_month.scxml",
                "sce:std/time/is_leap_year.scxml",
            ]
        );
        let inner = units
            .iter()
            .find(|unit| unit.name == "inner_even")
            .expect("the inner algorithm is reached");
        assert_eq!(inner.kind, UnitKind::Forge);
        assert_eq!(
            inner.reached_from.len(),
            1,
            "reached first from the machine, which imports it directly"
        );
        assert_eq!(inner.reached_from[0].location.file, machine);
        assert_eq!(inner.reached_from[0].role, RelatedRole::ReachedFrom);
    }

    /// What a closure is taken over: the import of an import, the child a
    /// statechart starts by `src`, each once and breadth first, and nothing
    /// for an import that names no file, which the generation reports in its
    /// own words.
    #[test]
    fn reads_follow_every_reference_and_leave_out_what_names_nothing() {
        let dir = tempfile::tempdir().expect("temp dir");
        write(
            dir.path(),
            "algorithm_inner.scxml",
            &algorithm("inner_even", &[]),
        );
        write(
            dir.path(),
            "algorithm_outer.scxml",
            &algorithm("outer_pick", &[("algorithm_inner.scxml", "inner")]),
        );
        write(dir.path(), "child.scxml", &statechart("child", ""));
        let machine = write(
            dir.path(),
            "machine.scxml",
            &statechart(
                "machine",
                "  <sce:import kind=\"algorithm\" src=\"algorithm_outer.scxml\" as=\"Outer\"/>\n  \
                 <sce:import kind=\"algorithm\" src=\"algorithm_missing.scxml\" as=\"Gone\"/>\n  \
                 <state id=\"run\">\n    <invoke src=\"child.scxml\"/>\n  </state>\n",
            ),
        );

        let found = reads(&[PathBuf::from(&machine)], WalkOptions::default());
        let names: Vec<String> = found
            .iter()
            .map(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect();
        assert_eq!(
            names,
            [
                "machine.scxml",
                "algorithm_outer.scxml",
                "child.scxml",
                "algorithm_inner.scxml"
            ],
            "the seed, then each reference breadth first; the missing import reads nothing"
        );
    }

    /// The walk keeps what each unit's load read, so a caller declaring a
    /// unit's inputs does not read the document a second time for them.
    #[test]
    fn a_unit_keeps_the_fragments_its_load_read() {
        let dir = tempfile::tempdir().expect("temp dir");
        write(
            dir.path(),
            "frag.xml",
            // An included root is replaced by its children, so it carries one:
            // a root with none is refused (docs/SCE_ACCEPTED_SUBSET.md).
            "<state xmlns=\"http://www.w3.org/2005/07/scxml\" id=\"container\">\
             <state id=\"included\"/></state>\n",
        );
        let machine = write(
            dir.path(),
            "machine.scxml",
            &statechart(
                "machine",
                "  <xi:include xmlns:xi=\"http://www.w3.org/2001/XInclude\" href=\"frag.xml\"/>\n",
            ),
        );

        let units = walked(std::slice::from_ref(&machine));
        let reads: Vec<PathBuf> = units
            .iter()
            .flat_map(|unit| unit.reads.iter().cloned())
            .collect();
        let frag = fs::canonicalize(dir.path().join("frag.xml")).expect("frag resolves");
        assert_eq!(
            reads,
            std::slice::from_ref(&frag),
            "the unit names the fragment it read"
        );
        assert!(
            reads_of(&machine).contains(&frag),
            "and the closure walk lists it beside the documents"
        );
    }

    fn reads_of(document: &str) -> Vec<PathBuf> {
        reads(&[PathBuf::from(document)], WalkOptions::default())
    }

    #[test]
    fn a_missing_import_is_refused_where_it_is_written_with_the_chain_above_it() {
        let dir = tempfile::tempdir().expect("temp dir");
        let outer = write(
            dir.path(),
            "algorithm_outer.scxml",
            &algorithm("outer_pick", &[("algorithm_missing.scxml", "missing")]),
        );
        let machine = write(
            dir.path(),
            "machine.scxml",
            &statechart(
                "machine",
                "  <sce:import kind=\"algorithm\" src=\"algorithm_outer.scxml\" as=\"Outer\"/>\n",
            ),
        );

        let refusal = walk(std::slice::from_ref(&machine), WalkOptions::default())
            .expect_err("an import of a file that is not there is refused");
        assert!(
            matches!(
                refusal.error.error,
                ForgeError::Import(ImportError::FileNotFound { .. })
            ),
            "refused as the importer's own generation refuses it: {}",
            refusal.error
        );
        assert_eq!(refusal.error.location.file, outer);
        assert_eq!(
            refusal.error.location.line,
            Some(3),
            "at the <sce:import> that names it"
        );
        let chain: Vec<(&str, Option<u32>)> = refusal
            .reached_from
            .iter()
            .map(|site| (site.location.file.as_str(), site.location.line))
            .collect();
        assert_eq!(
            chain,
            [(machine.as_str(), Some(3))],
            "the machine's import of the algorithm that holds the broken one"
        );
        let located = refusal.into_located();
        assert_eq!(located.related().len(), 1, "the chain rides on the record");
    }

    #[test]
    fn a_candidate_is_generated_into_its_parents_package_and_only_there() {
        let dir = tempfile::tempdir().expect("temp dir");
        let child = write(dir.path(), "child.scxml", &statechart("child", ""));
        let parent = write(
            dir.path(),
            "parent.scxml",
            &statechart(
                "parent",
                "  <state id=\"running\">\n    <invoke srcexpr=\"which\" \
                 sce:candidates=\"child.scxml\"/>\n  </state>\n",
            ),
        );

        let units = walked(&[parent, child]);
        let roles: Vec<(&str, &Role)> = units
            .iter()
            .map(|unit| (unit.name.as_str(), &unit.role))
            .collect();
        assert_eq!(
            roles,
            [
                ("parent", &Role::Named),
                (
                    "child",
                    &Role::Child {
                        parent: "parent".to_string()
                    }
                ),
            ],
            "named as well, the candidate is generated as the parent's child alone"
        );
        let candidate = &units[1];
        assert_eq!(
            candidate.directory(Language::Kotlin, Some("com.acme.app")),
            Path::new("com/acme/app/parent"),
            "in the parent's package"
        );
        assert_eq!(candidate.directory(Language::Go, None), Path::new("parent"));
    }

    #[test]
    fn a_child_an_invoke_names_by_its_file_is_generated_into_its_parents_package() {
        let dir = tempfile::tempdir().expect("temp dir");
        write(dir.path(), "worker.scxml", &statechart("worker", ""));
        let parent = write(
            dir.path(),
            "parent.scxml",
            &statechart(
                "parent",
                "  <state id=\"running\">\n    <invoke type=\"scxml\" \
                 src=\"file:worker.scxml\"/>\n    <invoke type=\"http://example.com/other\" \
                 src=\"elsewhere.scxml\"/>\n    <invoke src=\"#peer\"/>\n  </state>\n",
            ),
        );

        let units = walked(&[parent]);
        let roles: Vec<(&str, &Role)> = units
            .iter()
            .map(|unit| (unit.name.as_str(), &unit.role))
            .collect();
        assert_eq!(
            roles,
            [
                ("parent", &Role::Named),
                (
                    "worker",
                    &Role::Child {
                        parent: "parent".to_string()
                    }
                ),
            ],
            "the file child, and neither a child of another processor nor a peer"
        );
        assert_eq!(
            units[1].reached_from[0].location.line,
            Some(4),
            "reached from the <invoke> that names it"
        );
    }

    #[test]
    fn a_child_file_that_is_not_there_is_refused_at_its_invoke() {
        let dir = tempfile::tempdir().expect("temp dir");
        let parent = write(
            dir.path(),
            "parent.scxml",
            &statechart(
                "parent",
                "  <state id=\"running\">\n    <invoke src=\"absent.scxml\"/>\n  </state>\n",
            ),
        );

        let refusal = walk(std::slice::from_ref(&parent), WalkOptions::default())
            .expect_err("a child file that is not there cannot be generated");
        assert!(
            matches!(
                refusal.error.error,
                ForgeError::Xml(XmlError::FileNotFound { .. })
            ),
            "{}",
            refusal.error
        );
        assert_eq!(refusal.error.location.file, parent);
        assert_eq!(refusal.error.location.line, Some(4));
    }

    #[test]
    fn a_unit_is_placed_in_the_package_its_import_line_names() {
        let forge = Unit {
            document: "x.scxml".to_string(),
            identity: "x".to_string(),
            name: "OuterPick".to_string(),
            kind: UnitKind::Forge,
            seam: false,
            role: Role::Imported,
            reached_from: Vec::new(),
            reads: Vec::new(),
            imported: true,
            instance: None,
        };
        assert_eq!(
            forge.directory(Language::Kotlin, Some("com.acme.app")),
            Path::new("com/sce/generated/outer_pick"),
            "a forge unit's Kotlin package does not follow the machine's prefix"
        );
        assert_eq!(forge.directory(Language::Go, None), Path::new("outer_pick"));
        assert_eq!(forge.directory(Language::Rust, None), Path::new(""));
        assert_eq!(
            forge.directory(Language::Swift, None),
            Path::new(""),
            "a Swift unit is a file of the module that calls it"
        );
        let machine = Unit {
            name: "door".to_string(),
            kind: UnitKind::Statechart,
            role: Role::Named,
            imported: false,
            ..forge
        };
        assert_eq!(
            machine.directory(Language::Kotlin, None),
            Path::new("com/sce/generated/door")
        );
        assert_eq!(machine.directory(Language::Python, None), Path::new(""));
    }

    /// docs/adr/0170, the amendment for a C++ machine that calls a seam, item
    /// 9: a seam a statechart imports is a unit of the run, marked a seam, and
    /// a run of a lane whose machine calls it through another lane's interface
    /// reads it as the import it is and writes no file of it. A run of a lane
    /// that generates a seam's interface, or of one that calls no seam, takes
    /// it as any unit; a seam the caller named is never read so.
    ///
    /// Red if the walk stops marking a seam, if `read_as_an_import_alone`
    /// answers for a lane of `SEAM_BACKENDS` or one outside `SEAM_CALL_LANES`,
    /// or for a seam the caller named.
    #[test]
    fn a_seam_a_cpp_machine_calls_is_read_as_its_import_alone() {
        let dir = tempfile::tempdir().expect("temp dir");
        let seam = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} version=\"1.0\" \
             sce:kind=\"seam\" name=\"stock\">\n  <sce:operation name=\"count\" \
             result=\"uint8\"/>\n</scxml>\n"
        );
        let stock = write(dir.path(), "stock.scxml", &seam);
        let caller = write(
            dir.path(),
            "caller.scxml",
            &statechart(
                "caller",
                "  <sce:import kind=\"seam\" src=\"stock.scxml\" as=\"stock\"/>\n",
            ),
        );

        let units = walked(std::slice::from_ref(&caller));
        let reached: Vec<(&str, bool, &Role)> = units
            .iter()
            .map(|unit| (unit.name.as_str(), unit.seam, &unit.role))
            .collect();
        assert_eq!(
            reached,
            [
                ("caller", false, &Role::Named),
                ("stock", true, &Role::Imported)
            ]
        );
        let imported = &units[1];
        assert!(imported.read_as_an_import_alone(Language::Cpp));
        for lang in [
            Language::Rust,
            Language::C11,
            Language::Kotlin,
            Language::Swift,
        ] {
            assert!(
                !imported.read_as_an_import_alone(lang),
                "{lang:?} takes the seam as any unit"
            );
        }
        assert!(!units[0].read_as_an_import_alone(Language::Cpp));

        let named = walked(std::slice::from_ref(&stock));
        assert!(named[0].seam);
        assert!(
            !named[0].read_as_an_import_alone(Language::Cpp),
            "a seam the caller named is generated, or refused by name"
        );
    }

    /// A test configuration imports its components, which are statecharts
    /// (docs/SCE_TEST_PROFILE.md §11.6): each is a statechart's unit of the
    /// run, where any other statechart an import names is refused.
    #[test]
    fn a_test_component_an_import_names_is_a_unit_and_a_plain_statechart_is_not() {
        let dir = tempfile::tempdir().expect("temp dir");
        write(
            dir.path(),
            "probe_component.scxml",
            &format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} version=\"1.0\" \
                 sce:kind=\"test-component\" name=\"probe_component\" \
                 datamodel=\"sce-static\" initial=\"done\">\n  <final id=\"done\"/>\n\
                 </scxml>\n"
            ),
        );
        write(dir.path(), "plain.scxml", &statechart("plain", ""));
        let configuration = |component: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} version=\"1.0\" \
                 sce:kind=\"test-configuration\" name=\"probe\">\n  <sce:import \
                 kind=\"test-component\" src=\"{component}\" as=\"Probe\"/>\n  <sce:mtc \
                 type=\"Probe\"/>\n</scxml>\n"
            )
        };

        let named = write(
            dir.path(),
            "probe_configuration.scxml",
            &configuration("probe_component.scxml"),
        );
        let units = walked(std::slice::from_ref(&named));
        let reached: Vec<(&str, UnitKind, &Role)> = units
            .iter()
            .map(|unit| (unit.name.as_str(), unit.kind, &unit.role))
            .collect();
        assert_eq!(
            reached,
            [
                ("probe_configuration", UnitKind::Forge, &Role::Named),
                ("probe_component", UnitKind::Statechart, &Role::Imported),
            ]
        );

        let named = write(
            dir.path(),
            "plain_configuration.scxml",
            &configuration("plain.scxml"),
        );
        let refusal = walk(std::slice::from_ref(&named), WalkOptions::default())
            .expect_err("a plain statechart is no unit an import names");
        assert!(
            matches!(
                refusal.error.error,
                ForgeError::Import(ImportError::NotForge { .. })
            ),
            "{}",
            refusal.error
        );
    }

    #[test]
    fn a_folded_path_keeps_a_parent_it_cannot_fold() {
        assert_eq!(
            lexically_folded(Path::new("a/./b/../c.scxml")),
            Path::new("a/c.scxml")
        );
        assert_eq!(
            lexically_folded(Path::new("../shared/x.scxml")),
            Path::new("../shared/x.scxml")
        );
        assert_eq!(
            lexically_folded(Path::new("/p/a/../b.scxml")),
            Path::new("/p/b.scxml")
        );
    }

    /// A bounded collection named `table` whose `<sce:element-type>` names
    /// `element`.
    fn collection(element: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} \
             sce:kind=\"bounded-collection\" name=\"table\" version=\"1.0\">\n  \
             <sce:element-type>{element}</sce:element-type>\n  \
             <sce:capacity const=\"8\"/>\n</scxml>\n"
        )
    }

    /// A codec named `entry` with one field, an element a collection holds.
    fn element_codec() -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} sce:kind=\"codec\" \
             name=\"entry\" version=\"1.0\">\n  <datamodel>\n    <sce:field \
             id=\"callback_id\" sce:type=\"uint32\" sce:byte=\"4\" sce:bit-size=\"32\"/>\n  \
             </datamodel>\n</scxml>\n"
        )
    }

    /// The element a collection names is a unit of the run, reached from the
    /// collection, and a file the generation of the collection reads: the
    /// document of that name beside it, which the import enrichment reads too.
    #[test]
    fn the_element_a_collection_names_is_a_unit_and_an_input() {
        let dir = tempfile::tempdir().expect("temp dir");
        let element = write(dir.path(), "entry.scxml", &element_codec());
        let table = write(dir.path(), "table.scxml", &collection("entry"));

        let units = walked(std::slice::from_ref(&table));
        let names: Vec<(&str, &Role)> = units
            .iter()
            .map(|unit| (unit.name.as_str(), &unit.role))
            .collect();
        assert_eq!(names, [("table", &Role::Named), ("entry", &Role::Imported)]);
        assert_eq!(units[1].document, element);
        assert_eq!(units[1].kind, UnitKind::Forge);

        let read = reads(&[PathBuf::from(&table)], WalkOptions::default());
        assert_eq!(read, [PathBuf::from(&table), PathBuf::from(&element)]);
    }

    /// An element that is not beside the collection is no unit and reads
    /// nothing: a document set that holds it elsewhere names it itself, and
    /// the walk is not refused for it.
    #[test]
    fn an_element_not_beside_its_collection_is_no_unit() {
        let dir = tempfile::tempdir().expect("temp dir");
        let table = write(dir.path(), "table.scxml", &collection("entry"));

        let units = walked(std::slice::from_ref(&table));
        let names: Vec<&str> = units.iter().map(|unit| unit.name.as_str()).collect();
        assert_eq!(names, ["table"]);

        let read = reads(&[PathBuf::from(&table)], WalkOptions::default());
        assert_eq!(read, [PathBuf::from(&table)]);
    }

    /// An event schema named `name` that imports each of `imports` as an event
    /// schema, `(src, alias)`, and whose fields are `fields`, each an id and
    /// a type.
    fn schema(name: &str, imports: &[(&str, &str)], fields: &[(&str, &str)]) -> String {
        let imports: String = imports
            .iter()
            .map(|(src, alias)| {
                format!("  <sce:import kind=\"event-schema\" src=\"{src}\" as=\"{alias}\"/>\n")
            })
            .collect();
        let fields: String = fields
            .iter()
            .map(|(id, ty)| {
                format!(
                    "    <data id=\"{id}\" sce:type=\"{}\" sce:direction=\"in\"/>\n",
                    ty.replace('<', "&lt;").replace('>', "&gt;")
                )
            })
            .collect();
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} version=\"1.0\" \
             sce:kind=\"event-schema\" name=\"{name}\" sce:event-name=\"{name}.sent\">\n\
             {imports}  <datamodel>\n{fields}  </datamodel>\n</scxml>\n"
        )
    }

    /// The import of the event schema `src` as `alias`, as a statechart
    /// writes it.
    fn schema_import(src: &str, alias: &str) -> String {
        format!("  <sce:import kind=\"event-schema\" src=\"{src}\" as=\"{alias}\"/>\n")
    }

    /// docs/adr/0108, D13 item 2: a statechart holds a record that holds a map
    /// in a type of its own, so the schema it imports is no unit of its run,
    /// directly or through a schema that holds the record whole, and is still
    /// a file its generation reads. Named by the caller it is a unit, as any
    /// document is.
    #[test]
    fn a_schema_whose_record_holds_a_map_is_no_unit_where_statecharts_alone_import_it() {
        let dir = tempfile::tempdir().expect("temp dir");
        let hat = write(
            dir.path(),
            "hat.scxml",
            &schema(
                "hat",
                &[],
                &[("id", "uint32"), ("subs", "map<uint8, uint16>[2]")],
            ),
        );
        let rack = write(
            dir.path(),
            "rack.scxml",
            &schema("rack", &[("hat.scxml", "Hat")], &[("best", "record:Hat")]),
        );
        let label = write(
            dir.path(),
            "label.scxml",
            &schema("label", &[], &[("id", "uint32")]),
        );
        let wearer = write(
            dir.path(),
            "wearer.scxml",
            &statechart(
                "wearer",
                &format!(
                    "{}{}",
                    schema_import("rack.scxml", "Rack"),
                    schema_import("label.scxml", "Label")
                ),
            ),
        );

        assert_eq!(
            unit_names(&wearer),
            ["wearer", "label"],
            "a schema with a wire form is a unit, and one that holds a map is none"
        );
        let read = reads(&[PathBuf::from(&wearer)], WalkOptions::default());
        assert_eq!(
            read,
            [
                PathBuf::from(&wearer),
                PathBuf::from(&rack),
                PathBuf::from(&label),
                PathBuf::from(&hat),
            ],
            "what is no unit is still read"
        );
        assert_eq!(unit_names(&hat), ["hat"]);
        let named: Vec<String> = walked(&[wearer, hat])
            .into_iter()
            .map(|unit| unit.name)
            .collect();
        assert_eq!(named, ["wearer", "hat", "label"]);
    }

    /// ... and the import of a document that is no statechart names the unit,
    /// which that document's generated code names by package: the schema is a
    /// unit of the run, and refused by name where it is generated.
    #[test]
    fn a_schema_whose_record_holds_a_map_is_a_unit_where_another_kind_imports_it() {
        let dir = tempfile::tempdir().expect("temp dir");
        write(
            dir.path(),
            "hat.scxml",
            &schema("hat", &[], &[("subs", "set<uint8>[2]")]),
        );
        let wearer = write(
            dir.path(),
            "wearer.scxml",
            &statechart("wearer", &schema_import("hat.scxml", "Hat")),
        );
        let reader = write(
            dir.path(),
            "reader.scxml",
            &algorithm("reader", &[("hat.scxml", "Hat")]).replace(
                "<sce:import kind=\"algorithm\"",
                "<sce:import kind=\"event-schema\"",
            ),
        );

        let units = walked(&[wearer, reader]);
        let names: Vec<(&str, &Role)> = units
            .iter()
            .map(|unit| (unit.name.as_str(), &unit.role))
            .collect();
        assert_eq!(
            names,
            [
                ("wearer", &Role::Named),
                ("reader", &Role::Named),
                ("hat", &Role::Imported),
            ]
        );
    }

    /// The names of the units `named` reaches, in the order the walk reached
    /// them.
    fn unit_names(named: &str) -> Vec<String> {
        walked(&[named.to_string()])
            .into_iter()
            .map(|unit| unit.name)
            .collect()
    }

    /// The file names of what the closure of `document` reads.
    fn read_names(document: &str) -> Vec<String> {
        reads_of(document)
            .iter()
            .map(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .collect()
    }

    /// Turns red if the fact [`CLOSURE`] is given again after a document it
    /// walked was edited to name another (docs/adr/0189, D2): a build script
    /// that edits an import between two generations would generate without
    /// the document it now names, and digest a closure without it.
    #[test]
    fn a_closure_is_walked_again_when_a_document_it_read_names_another() {
        let dir = tempfile::tempdir().expect("temp dir");
        write(dir.path(), "inner.scxml", &algorithm("inner_even", &[]));
        write(dir.path(), "extra.scxml", &algorithm("extra_even", &[]));
        write(
            dir.path(),
            "outer.scxml",
            &algorithm("outer_pick", &[("inner.scxml", "inner")]),
        );
        let machine = write(
            dir.path(),
            "machine.scxml",
            &statechart(
                "machine",
                "  <sce:import kind=\"algorithm\" src=\"outer.scxml\" as=\"Outer\"/>\n",
            ),
        );

        assert_eq!(
            unit_names(&machine),
            ["machine", "outer_pick", "inner_even"]
        );
        assert_eq!(
            unit_names(&machine),
            ["machine", "outer_pick", "inner_even"]
        );
        assert_eq!(
            read_names(&machine),
            ["machine.scxml", "outer.scxml", "inner.scxml"]
        );

        write(
            dir.path(),
            "outer.scxml",
            &algorithm(
                "outer_pick",
                &[("inner.scxml", "inner"), ("extra.scxml", "extra")],
            ),
        );
        assert_eq!(
            unit_names(&machine),
            ["machine", "outer_pick", "inner_even", "extra_even"]
        );
        assert_eq!(
            read_names(&machine),
            ["machine.scxml", "outer.scxml", "inner.scxml", "extra.scxml"]
        );
    }

    /// Turns red if the fact [`CLOSURE`], given again, stops making the reads
    /// its walk made: the documents it loaded, and the limits the parses it
    /// asked resolved, so a run that reuses a walk reports a deployment's
    /// name as taken as a run that walked does.
    #[test]
    fn a_closure_given_again_makes_the_reads_of_its_walk() {
        use crate::limits::{self, Limits};
        let dir = tempfile::tempdir().expect("temp dir");
        let sealed = write(
            dir.path(),
            "sealed.scxml",
            &format!(
                "{SCXML_HEAD} version=\"1.0\" sce:kind=\"event-schema\" name=\"sealed\" \
                 sce:event-name=\"service.request.seal\">\n  <datamodel>\n    <data id=\"cose\" \
                 sce:type=\"bytes[cose_sealed=4480]\" sce:direction=\"in\"/>\n  </datamodel>\n\
                 </scxml>\n"
            ),
        );
        let limits = Limits::parse(["cose_sealed=9000"]).unwrap();
        let walk_sealed = || walked(std::slice::from_ref(&sealed)).len();

        let (units, computed) = {
            let _scope = limits::scope(&limits);
            crate::query::reads_of(walk_sealed)
        };
        assert_eq!(units, 1);
        let _scope = limits::scope(&limits);
        assert_eq!(limits::unused(), ["cose_sealed"]);
        let (units, given) = crate::query::reads_of(walk_sealed);
        assert_eq!(units, 1);
        assert_eq!(given, computed, "given again, the same reads");
        assert!(
            given.as_slice().iter().any(|read| matches!(
                read,
                crate::query::Read::File { path, digest: Some(_) } if path.ends_with("sealed.scxml")
            )),
            "{given:?}"
        );
        assert!(limits::unused().is_empty(), "the replay took the limit");
    }

    /// Turns red if the spelling of a path stops being a read of the closure
    /// (`crate::confine::canonicalize`, a [`crate::query::Read::Canonical`]):
    /// a migration's shape file written after the closure was first taken is
    /// listed only once the closure sees that it now has one.
    #[test]
    fn a_shape_file_written_after_the_closure_was_taken_is_read() {
        let dir = tempfile::tempdir().expect("temp dir");
        let machine = write(
            dir.path(),
            "machine.scxml",
            &migrating("machine", &[("1.shape", "2.shape")], ""),
        );

        assert_eq!(reads_of(&machine), [PathBuf::from(&machine)]);
        assert_eq!(reads_of(&machine), [PathBuf::from(&machine)]);
        let first = shape_file(dir.path(), "1.shape");
        assert_eq!(reads_of(&machine), [PathBuf::from(&machine), first]);
    }
}
