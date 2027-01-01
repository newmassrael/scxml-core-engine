// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The document an `<sce:import>` names, read the one way every reader
//! reads it.
//!
//! ⚠ WHY THIS IS ONE PLACE. Six readers resolved, read, labelled and
//! parsed an imported document each on its own: the import enrichment
//! that reports what is wrong with an import, the member-surface table of
//! [`crate::forge::cross_kind_check`], the statechart parser's sibling
//! schemas and enums, and one `variants_of` apiece in
//! [`crate::forge::coverage`], [`crate::forge::retention`] and
//! [`crate::forge::cycle_check`] — three bodies identical but for their
//! comments. Two of the six labelled the document by its path and four by
//! its basename, so what an imported document was called depended on who
//! asked (measured 2026-09-21).
//!
//! The label is the path, resolved against the importing document's
//! directory, because the one reader that reports an imported document's
//! failures — the enrichment — always used it: an imported document is
//! refused under that name, and every other reader stays silent.

use crate::document_source::DocumentLabel;
use std::path::{Path, PathBuf};

use crate::forge::error::{ForgeError, ImportError, Located};
use crate::forge::model::{ForgeDocument, ForgeImport, ForgeKind, ParsedForge};
use crate::forge::value_type::{
    AddedField, ScopedCase, ScopedEnum, ScopedRecord, ScopedUnion, ScopedVariant, TypeScope,
};

/// An imported document's text, the path it was read from, and what the
/// reference that names it wrote: its `src`, and the arguments an import
/// passes a generic document (docs/adr/0166, D3), none for a reference by
/// `src` alone.
#[derive(Debug, Clone)]
pub struct ImportSource {
    pub path: PathBuf,
    pub content: String,
    pub src: String,
    pub arguments: crate::forge::type_param::Arguments,
    /// What makes the document an instance, where the reference passes a
    /// generic its arguments (docs/adr/0166, D5): `content` is then the
    /// instance's text, and `path` stays the generic's, whose lines the
    /// instance keeps and whose directory its imports are read from.
    pub instance: Option<crate::forge::instance::InstanceOf>,
}

impl ImportSource {
    /// Read the document `import` names, resolved against `base_dir` —
    /// the importing document's directory.
    ///
    /// An `sce:std/...` document — or a relative import made by one — is
    /// read from the standard library this generator embeds, never from
    /// disk ([`crate::forge::stdlib`]).
    pub fn read(base_dir: &Path, import: &ForgeImport) -> Result<Self, ImportError> {
        let mut source = Self::read_src(base_dir, &import.src)?;
        source.arguments = import.arguments.clone();
        Ok(source)
    }

    /// [`Self::read`] for an import known by its `src` alone — what a reader
    /// that walks a document's references without parsing it as a forge
    /// document holds (`crate::import_closure`).
    pub fn read_src(base_dir: &Path, src: &str) -> Result<Self, ImportError> {
        let path = crate::forge::stdlib::resolve(base_dir, src);
        if crate::forge::stdlib::names_standard(&path) {
            return match crate::forge::stdlib::lookup(&path) {
                Some(content) => Ok(Self {
                    path,
                    content: content.to_string(),
                    src: src.to_string(),
                    arguments: Default::default(),
                    instance: None,
                }),
                None => Err(ImportError::FileNotFound {
                    src: src.to_string(),
                    searched: format!(
                        "{} (the SCE standard library built into this sce-codegen)",
                        path.display()
                    ),
                }),
            };
        }
        // A document outside the folder a caller confined the generator to is answered as a file
        // that is not there (`crate::confine`), whichever of the two reads it.
        if !crate::confine::exists(&path) {
            return Err(ImportError::FileNotFound {
                src: src.to_string(),
                searched: path.display().to_string(),
            });
        }
        let content =
            crate::confine::read_to_string(&path).map_err(|source| ImportError::ReadError {
                src: src.to_string(),
                source,
            })?;
        Ok(Self {
            path,
            content,
            src: src.to_string(),
            arguments: Default::default(),
            instance: None,
        })
    }

    /// The document the `<sce:element-type>` of a bounded collection, a queue
    /// or a broadcast log names, read from `base_dir`, the directory of the
    /// document that names it: the document of that name there
    /// ([`element_src`]), read as an import of it written in that document
    /// is read ([`Self::read_src`]). `Ok(None)` when there is no such
    /// document.
    ///
    /// The one place an element is resolved from the document that names it,
    /// so the import enrichment, the walk of a run's documents and the input
    /// closure a generated file's digest covers all reach the same document.
    pub fn read_element(base_dir: &Path, element_type: &str) -> Result<Option<Self>, ImportError> {
        match Self::read_src(base_dir, &element_src(element_type)) {
            Ok(source) => Ok(Some(source)),
            Err(ImportError::FileNotFound { .. }) => Ok(None),
            Err(other) => Err(other),
        }
    }

    /// The label the document parses under ([`label_of`]).
    pub fn label(&self) -> DocumentLabel<'_> {
        label_of(&self.path)
    }

    /// The document's identity, which the build's types are told apart by
    /// (SCE_FORGE §4.12): an instance's (docs/adr/0166, D3), or that of the
    /// document at its path ([`crate::forge::stdlib::identity`]).
    pub fn identity(&self) -> String {
        match &self.instance {
            Some(instance) => instance.identity.clone(),
            None => crate::forge::stdlib::identity(&self.path),
        }
    }

    /// The aliases of the imports an instance adds
    /// ([`crate::forge::instance::InstanceOf::added`], docs/adr/0166, D5);
    /// none for a written document.
    pub(crate) fn added(&self) -> &[String] {
        self.instance
            .as_ref()
            .map_or(&[][..], |instance| instance.added.as_slice())
    }

    /// The document parsed, or `None` when it is a plain statechart —
    /// one this pipeline does not own.
    ///
    /// Held to the arguments the reference passes (docs/adr/0166, D3), here
    /// where every reader of an imported document reads it, so no reader meets
    /// a generic's parameters where it expects a written document's types:
    /// a parameter without its argument and an argument without its
    /// parameter are refused (`type_param::hold_import`), and a generic given
    /// every argument is read as its instance by the fact [`imported`].
    ///
    /// Asked only by the fact [`imported`] computes, which every reader of an
    /// imported document asks instead.
    fn parse(&self) -> Result<Option<ParsedForge>, Located<ForgeError>> {
        let label = self.label();
        let parsed = crate::forge::parser::parse_forge_with_imports(&self.content, label)?;
        if let Some(parsed) = &parsed {
            crate::forge::type_param::hold_import(
                parsed,
                &self.src,
                &self.arguments,
                label.diagnostic_label,
            )?;
        }
        Ok(parsed)
    }

    /// Whether the document is a `test-component` (docs/SCE_TEST_PROFILE.md
    /// §11.5): a statechart, which [`Self::parse`] leaves to the statechart
    /// parser, and which a test configuration names by an `<sce:import>`
    /// (§11.6).
    pub fn is_test_component(&self) -> bool {
        matches!(
            crate::forge::parser::detect_kind(&self.content),
            Ok(Some(ForgeKind::TestComponent))
        )
    }

    /// The document read by the statechart parser when it is a
    /// `test-component`, or `None` when it is of another kind: the record a
    /// test configuration reads of a component it names, its ports, the PTCs
    /// it invokes and the module parameters it reads
    /// ([`crate::test_component`]). Read from its path, as every statechart
    /// is, so its fragments are expanded and a standard document is read from
    /// the library.
    pub fn parse_test_component(
        &self,
    ) -> Result<Option<crate::model::SCXMLModel>, Located<ForgeError>> {
        if !self.is_test_component() {
            return Ok(None);
        }
        crate::parser::SCXMLParser::new()
            .parse_file(&self.path.to_string_lossy())
            .map(Some)
    }
}

/// The label a document read from `path` parses under: its file stem
/// identifies it, and its path labels its diagnostics. An instance parses
/// under its generic's (docs/adr/0166, D5), so a refusal of it names the
/// generic's file and line.
pub fn label_of(path: &Path) -> DocumentLabel<'_> {
    let identifier = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown");
    DocumentLabel {
        identifier,
        diagnostic_label: path.to_str().unwrap_or(identifier),
    }
}

/// The `src` an element type is read from, beside the document that names
/// it: the element is the document whose file is named for it.
pub fn element_src(element_type: &str) -> String {
    format!("{element_type}.scxml")
}

/// The kind of the fact [`imported`] is (docs/adr/0189, D3), as
/// `crate::query` keeps it and `--timings` counts it.
pub const IMPORTS: &str = "imports";

/// The kind of the fact [`imported_types`] is (docs/adr/0189, D3).
pub const TYPE_SCOPE: &str = "type_scope";

/// The document a reference names, read and parsed: what [`imported`]
/// answers.
#[derive(Debug, Clone)]
pub struct Imported {
    /// The document as it was read, and the reference that names it.
    pub source: ImportSource,
    /// The document parsed and held to the arguments the reference passes, or
    /// `None` when it is a plain statechart, which the statechart parser reads.
    pub parsed: Option<ParsedForge>,
}

/// Why the document a reference names is not [`Imported`].
#[derive(Debug)]
pub enum ImportFailure {
    /// It could not be read ([`ImportSource::read`]): not there, or not text.
    Unread(ImportError),
    /// It was read, and its parse refused it, in its own file and words, or
    /// the arguments the reference passes do not fit it.
    Refused(Located<ForgeError>),
}

impl ImportFailure {
    /// The failure as a reader reports it: a document that could not be read
    /// placed by `unread` (at the reference, as each reader words it), and a
    /// refusal of the document as its parse placed it.
    pub fn located(
        self,
        unread: impl FnOnce(ImportError) -> Located<ForgeError>,
    ) -> Located<ForgeError> {
        match self {
            Self::Unread(error) => unread(error),
            Self::Refused(refusal) => refusal,
        }
    }
}

/// The document `import` names, resolved against `base_dir`, read and
/// parsed: the fact `imports` of docs/adr/0189 (D3), computed once per
/// reference and given again while what it read holds (`crate::query`).
///
/// Its key is the reference: the directory it is resolved against, its `src`
/// and the arguments it passes. What it reads is recorded as it reads it: the
/// file (`crate::confine`; a document of the standard library is fixed for
/// the process and reads none), and the limits its parse resolves, by the fact
/// `parse` it asks. So an edited document is read again, and a document
/// whose bound a deployment moves is parsed again. A failure is not kept.
///
/// A generic given its arguments is read as the instance they make, made once
/// per identity by the fact [`crate::forge::instance::INSTANCES`] and judged
/// as a written document is (docs/adr/0166, D5).
///
/// Every reader that parses an imported document asks this, and reads the
/// document itself ([`ImportSource::read`]) only to look at its text before
/// a parse, as the import enrichment looks at its kind.
pub fn imported(base_dir: &Path, import: &ForgeImport) -> Result<Imported, ImportFailure> {
    imported_src(base_dir, &import.src, &import.arguments)
}

/// [`imported`] of a reference known by its `src` and the arguments it
/// passes.
pub fn imported_src(
    base_dir: &Path,
    src: &str,
    arguments: &crate::forge::type_param::Arguments,
) -> Result<Imported, ImportFailure> {
    let key = (
        base_dir.to_path_buf(),
        src.to_string(),
        crate::forge::type_param::arguments_text(arguments),
    );
    crate::query::get(IMPORTS, key, || {
        let mut source = ImportSource::read_src(base_dir, src).map_err(ImportFailure::Unread)?;
        source.arguments = arguments.clone();
        let generic = match source.parse().map_err(ImportFailure::Refused)? {
            Some(parsed) if !parsed.parameters.is_empty() => parsed,
            parsed => return Ok(Imported { source, parsed }),
        };
        let instance = crate::forge::instance::read(
            crate::forge::instance::GenericDocument {
                path: &source.path,
                text: &source.content,
                parsed: &generic,
            },
            crate::forge::instance::InstanceImport {
                src,
                arguments,
                base_dir,
            },
        )
        .map_err(ImportFailure::Refused)?;
        source.instance = Some(instance.of());
        source.content = instance.text;
        Ok(Imported {
            source,
            parsed: Some(instance.parsed),
        })
    })
}

/// [`imported`] of the document the `<sce:element-type>` `element_type`
/// names, read from `base_dir` as [`ImportSource::read_element`] reads it:
/// `Ok(None)` when there is no such document.
pub fn imported_element(
    base_dir: &Path,
    element_type: &str,
) -> Result<Option<Imported>, ImportFailure> {
    match imported_src(base_dir, &element_src(element_type), &Default::default()) {
        Ok(imported) => Ok(Some(imported)),
        Err(ImportFailure::Unread(ImportError::FileNotFound { .. })) => Ok(None),
        Err(other) => Err(other),
    }
}

/// The document `import` names, parsed — or `None` when it cannot be
/// read, is refused, or is not a forge document.
///
/// ⚠ SILENT BY DESIGN, and only for readers that run where the import
/// enrichment has already had its say: that pass reports a missing,
/// unreadable or refused import, and a second reader saying it again would
/// double-emit. A reader that is the ONLY voice for what it resolves — a
/// cycle's `of=` is one, since the enrichment never looks at it — must
/// turn `None` into its own refusal rather than skip.
pub fn parse_quietly(base_dir: &Path, import: &ForgeImport) -> Option<ParsedForge> {
    imported(base_dir, import).ok()?.parsed
}

/// The variant names the enum imported as `alias` declares, in document
/// order — or `None` when `alias` names no readable enum. Silent as
/// [`parse_quietly`] is, for the same reason.
pub fn enum_variants(parsed: &ParsedForge, base_dir: &Path, alias: &str) -> Option<Vec<String>> {
    enum_model(parsed, base_dir, alias).map(|e| e.variants.into_iter().map(|v| v.name).collect())
}

/// The enum imported as `alias`, whole — or `None` when `alias` names no
/// readable enum. Silent as [`parse_quietly`] is, for the same reason.
pub fn enum_model(
    parsed: &ParsedForge,
    base_dir: &Path,
    alias: &str,
) -> Option<crate::forge::model::EnumModel> {
    enum_model_in(&parsed.imports, base_dir, alias)
}

/// The enum `imports` (written relative to `base_dir`) name as `alias`, as
/// [`enum_model`] reads it from a document's imports.
pub fn enum_model_in(
    imports: &[ForgeImport],
    base_dir: &Path,
    alias: &str,
) -> Option<crate::forge::model::EnumModel> {
    let import = imports.iter().find(|i| i.alias == alias)?;
    match parse_quietly(base_dir, import)?.document {
        ForgeDocument::Enum(e) => Some(e),
        _ => None,
    }
}

/// The enum an enum document read from no file is, as a type that holds it is
/// sized: [`scoped_enum_of`] with no identity, so it is told by its name.
pub fn scoped_enum(model: &crate::forge::model::EnumModel) -> ScopedEnum {
    scoped_enum_of(model, String::new())
}

/// The enum the enum document of `identity` is, as a type that holds it is
/// sized (docs/adr/0086, sections 2 and 9.2): the document, which every alias
/// of it names alike, the document's name, each variant with its declared
/// name and number (`value=`), its underlying type, and whether it is closed.
pub fn scoped_enum_of(model: &crate::forge::model::EnumModel, identity: String) -> ScopedEnum {
    ScopedEnum {
        identity,
        name: model.name.clone(),
        variants: model
            .variants
            .iter()
            .map(|v| ScopedVariant {
                name: v.name.clone(),
                value: v.value,
            })
            .collect(),
        underlying: model.underlying_type.clone(),
        strict: model.strict_variants,
    }
}

/// The record an event-schema document is, as a type that holds it is sized
/// (docs/adr/0086, section 2): its identity, its fields of the one value type,
/// and the scope its own imports (`imports`, written relative to `base_dir`,
/// the schema's directory) name enums and records in, at every depth.
///
/// The record is named by the identity of the document `source` holds, an
/// instance's where it is one (docs/adr/0166, D6), and its scope reads the
/// imports an instance added as such: two imports of one instance are one
/// record, and two instances of one generic two.
pub fn scoped_record(
    source: &ImportSource,
    schema: &crate::forge::model::EventSchemaModel,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> ScopedRecord {
    let identity = source.identity();
    let mut walk = ScopeWalk::starting_at(&source.path, identity.clone());
    scoped_record_at(
        identity,
        schema,
        imports,
        base_dir,
        source.added(),
        &mut walk,
    )
}

/// What a walk of a document's imports carries down: the documents on the
/// way, which are not read again, the marks (`sce:sensitivity`) of every
/// record it read, and the schema of each record and the tag enum of each union
/// it read, by the document's identity.
#[derive(Default)]
struct ScopeWalk {
    /// Each document on the way down, by its path and its identity.
    on_path: Vec<(PathBuf, String)>,
    marks: crate::forge::sensitivity::Marks,
    documents: crate::forge::schema_revision::RecordDocuments,
}

impl ScopeWalk {
    /// A walk that starts in the document at `path`, of identity `identity`.
    fn starting_at(path: &Path, identity: String) -> Self {
        Self {
            on_path: vec![(path.to_path_buf(), identity)],
            ..Self::default()
        }
    }

    /// Whether the document `source` holds is on the way down already, and
    /// is not read again: the same document, or, through an import its
    /// importer wrote, the same file. An import an instance adds for its
    /// arguments (`added`) names a document its importer's arguments name,
    /// below the import that made the instance in the acyclic graph of those
    /// arguments (docs/adr/0166, D5), so it may be another instance of a
    /// generic on the way, and a walk that follows it ends. Any other import
    /// that reaches a file on the way is a cycle of the documents' imports,
    /// refused where the imports are walked (`crate::forge::cross_kind_check`).
    fn holds(&self, source: &ImportSource, added: bool) -> bool {
        let identity = source.identity();
        self.on_path
            .iter()
            .any(|(path, on)| *on == identity || (!added && *path == source.path))
    }

    /// Go down into the document `source` holds.
    fn enter(&mut self, source: &ImportSource) {
        self.on_path.push((source.path.clone(), source.identity()));
    }
}

/// The record `schema` is, the document of identity `identity`, its imports
/// `imports` written relative to `base_dir`, `added` the aliases of those an
/// instance added for its arguments.
fn scoped_record_at(
    identity: String,
    schema: &crate::forge::model::EventSchemaModel,
    imports: &[ForgeImport],
    base_dir: &Path,
    added: &[String],
    walk: &mut ScopeWalk,
) -> ScopedRecord {
    walk.marks.note(identity.clone(), schema);
    walk.documents.note_record(&identity, schema, |alias| {
        enum_model_in(imports, base_dir, alias)
    });
    let scope = type_scope_at(imports, base_dir, added, walk);
    ScopedRecord {
        identity,
        name: schema.name.clone(),
        fields: schema
            .fields
            .iter()
            .map(|f| (f.id.clone(), f.sce_type.clone()))
            .collect(),
        blobs: blob_bounds(&schema.fields, &scope),
        scope,
        added: added_fields(&schema.fields),
        lineage: scoped_lineage(schema, |alias| enum_model_in(imports, base_dir, alias)),
    }
}

/// The bound of the blobs the references of each of `fields` name, by field id,
/// for each whose own type, its aliases read in `scope`, names the record of a
/// reference (docs/adr/0153, D7). The reader of the schema refused such a field
/// with no bound or no name for it.
fn blob_bounds(
    fields: &[crate::forge::model::SchemaField],
    scope: &TypeScope,
) -> std::collections::BTreeMap<String, crate::forge::value_type::BlobBound> {
    fields
        .iter()
        .filter(|field| crate::forge::blob_ref::names_reference(scope, &field.sce_type))
        .filter_map(|field| {
            let bound = crate::forge::value_type::BlobBound {
                max: field.max_size?,
                limit: field.limit.clone()?,
            };
            Some((field.id.clone(), bound))
        })
        .collect()
}

/// The identity and revisions a saved state names a record of `schema` by
/// (docs/adr/0112, D5), the enum each field is of read by `enum_of` from the
/// schema's own imports.
pub fn scoped_lineage(
    schema: &crate::forge::model::EventSchemaModel,
    enum_of: impl Fn(&str) -> Option<crate::forge::model::EnumModel>,
) -> crate::forge::value_type::ScopedLineage {
    use crate::forge::model::SceType;
    use crate::forge::value_type::ValueType;
    let enum_alias = |ty: &ValueType| match ty {
        ValueType::Scalar(SceType::Enum(reference)) => Some(reference.alias.clone()),
        ValueType::Optional { elem } => match &**elem {
            ValueType::Scalar(SceType::Enum(reference)) => Some(reference.alias.clone()),
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Optional { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => None,
        },
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => None,
    };
    crate::forge::value_type::ScopedLineage {
        event: schema.event_name.clone(),
        revision: schema.revision(),
        optional_since: schema
            .fields
            .iter()
            .filter_map(|f| Some((f.id.clone(), f.optional_since?)))
            .collect(),
        first_variants: schema
            .fields
            .iter()
            .filter_map(|f| {
                let model = enum_of(&enum_alias(&f.sce_type)?)?;
                let mut names: Vec<String> = model
                    .variants
                    .iter()
                    .filter(|v| v.since.is_none())
                    .map(|v| v.name.clone())
                    .collect();
                names.sort_unstable();
                Some((f.id.clone(), names))
            })
            .collect(),
    }
}

/// The fields of `fields`, an event schema's, that a revision after its first
/// added (`sce:since`), each with its `sce:default` (docs/adr/0044): what a
/// reader of a record of the schema reads where a record written before the
/// field existed lacks it.
pub fn added_fields(
    fields: &[crate::forge::model::SchemaField],
) -> std::collections::BTreeMap<String, AddedField> {
    fields
        .iter()
        .filter_map(|f| {
            f.since.map(|since| {
                (
                    f.id.clone(),
                    AddedField {
                        since,
                        default: f.default.clone(),
                    },
                )
            })
        })
        .collect()
}

/// Each enum, event schema and union `imports` (written relative to
/// `base_dir`) names, by alias, each record and union with the scope of its own
/// document at every depth: the scope a document's types are read in
/// (docs/adr/0086, sections 2 and 6.2; docs/adr/0092, section 1.1). Silent as
/// [`parse_quietly`] is, for the same reason.
///
/// The scope of the fact [`imported_types`]: a lookup, never a walk of its own.
pub fn type_scope(imports: &[ForgeImport], base_dir: &Path) -> TypeScope {
    imported_types(imports, base_dir).scope
}

/// What one walk of a statechart's imports reads ([`imported_types`]).
#[derive(Debug, Clone)]
pub struct ImportedTypes {
    /// The scope the statechart's types are read in ([`type_scope`]).
    pub scope: TypeScope,
    /// The marks (`sce:sensitivity`, docs/adr/0109, D14) of every record the
    /// scope reaches, by the record's identity: what a statechart's `<log>` of a
    /// marked value is judged by ([`crate::forge::sensitivity`]).
    pub marks: crate::forge::sensitivity::Marks,
    /// Every event schema the walk read, at any depth, with the enums its fields
    /// hold, and the tag enum of every union it read, each by the identity of
    /// its document ([`ScopedRecord::identity`]): what a record the statechart
    /// holds through a schema it imports, and does not import itself, is held
    /// as (docs/adr/0086, section 1.8, amended 2026-12-03,
    /// [`crate::forge::event_schema_check::name_schema_records`]), and what the
    /// revision rule reads a record or a union a field holds by (section 10.3,
    /// [`crate::forge::schema_revision::scoped_divergence`]).
    pub documents: crate::forge::schema_revision::RecordDocuments,
}

/// [`type_scope`], with the marks of every record it reaches and every event
/// schema it reads, each read in the same walk ([`ImportedTypes`]).
///
/// The fact `type_scope` of docs/adr/0189 (D3): keyed by the imports and the
/// directory they are written relative to, computed once by one walk and given
/// again while what the walk read holds. The walk reads each document through
/// the fact [`imported`], so the files and limits of every document it reached
/// are its reads, and an edit of any of them makes it walk again.
pub fn imported_types(imports: &[ForgeImport], base_dir: &Path) -> ImportedTypes {
    let key = (base_dir.to_path_buf(), format!("{imports:?}"));
    let walked = crate::query::get(TYPE_SCOPE, key, || {
        let mut walk = ScopeWalk::default();
        let scope = type_scope_at(imports, base_dir, &[], &mut walk);
        Ok::<_, std::convert::Infallible>(ImportedTypes {
            scope,
            marks: walk.marks,
            documents: walk.documents,
        })
    });
    walked.unwrap_or_else(|never| match never {})
}

/// Each enum and event schema `imports` names (written relative to
/// `base_dir`), read as a size reads it. Silent as [`parse_quietly`] is: an
/// import that cannot be read is left out, and a type that names it has no
/// size, refused where the size is asked. A schema already on the way down is
/// not read again ([`ScopeWalk::holds`]): a record that holds itself through
/// its documents is an import cycle, refused where the imports are walked
/// (`crate::forge::cross_kind_check`). `added` names the imports an
/// instance added for its arguments (docs/adr/0166, D5).
fn type_scope_at(
    imports: &[ForgeImport],
    base_dir: &Path,
    added: &[String],
    walk: &mut ScopeWalk,
) -> TypeScope {
    let mut scope = TypeScope::default();
    for import in imports {
        let by_instance = added.contains(&import.alias);
        match import.kind {
            // An enum is its document, as a record and a union are: every
            // alias of one document names one enum (docs/adr/0086, section 5.1).
            ForgeKind::Enum => {
                let Ok(Imported {
                    source,
                    parsed: Some(parsed),
                }) = imported(base_dir, import)
                else {
                    continue;
                };
                if let ForgeDocument::Enum(model) = &parsed.document {
                    scope.enums.insert(
                        import.alias.clone(),
                        scoped_enum_of(model, source.identity()),
                    );
                }
            }
            ForgeKind::EventSchema => {
                let Ok(Imported {
                    source,
                    parsed: Some(parsed),
                }) = imported(base_dir, import)
                else {
                    continue;
                };
                if walk.holds(&source, by_instance) {
                    continue;
                }
                let ForgeDocument::EventSchema(schema) = &parsed.document else {
                    continue;
                };
                let dir = source.path.parent().unwrap_or(base_dir);
                walk.enter(&source);
                let record = scoped_record_at(
                    source.identity(),
                    schema,
                    &parsed.imports,
                    dir,
                    source.added(),
                    walk,
                );
                walk.on_path.pop();
                scope.records.insert(import.alias.clone(), record);
            }
            // docs/adr/0092, section 1.1: a union, with its own document's
            // scope, read as a record is.
            ForgeKind::Union => {
                let Ok(Imported {
                    source,
                    parsed: Some(parsed),
                }) = imported(base_dir, import)
                else {
                    continue;
                };
                if walk.holds(&source, by_instance) {
                    continue;
                }
                let ForgeDocument::Union(model) = &parsed.document else {
                    continue;
                };
                let dir = source.path.parent().unwrap_or(base_dir);
                walk.enter(&source);
                let union = scoped_union_at(
                    source.identity(),
                    model,
                    &parsed.imports,
                    dir,
                    source.added(),
                    walk,
                );
                walk.on_path.pop();
                if let Some(union) = union {
                    scope.unions.insert(import.alias.clone(), union);
                }
            }
            // docs/adr/0164, D1: the member an import of an inductive document
            // names, with what a use of it is judged by (D3), and its document
            // with the scope its own imports name its types in, which the
            // folds over a value of it read (D4).
            ForgeKind::Inductive => {
                let Some(member) = &import.member else {
                    continue;
                };
                let Ok(Imported {
                    source,
                    parsed: Some(parsed),
                }) = imported(base_dir, import)
                else {
                    continue;
                };
                if walk.holds(&source, by_instance) {
                    continue;
                }
                let ForgeDocument::Inductive(model) = &parsed.document else {
                    continue;
                };
                let dir = source.path.parent().unwrap_or(base_dir);
                walk.enter(&source);
                let own = type_scope_at(&parsed.imports, dir, source.added(), walk);
                walk.on_path.pop();
                if let Some(scoped) =
                    crate::forge::inductive::scoped_member(&source.path, model, member, own)
                {
                    scope.members.insert(import.alias.clone(), scoped);
                }
            }
            _ => {}
        }
    }
    scope
}

/// The union a union document is, as a type that holds it is sized
/// (docs/adr/0092, sections 1.1 and 5.1): its identity, its tag's key, each
/// case in its tag enum's declaration order with the variant's declared name
/// and number, and the scope its own imports name the enum and the cases'
/// records in. `None` when its tag's enum cannot be read, which the import
/// pass reports: a type that names the union then has no size.
///
/// The union is named by the identity of the document `source` holds, as
/// [`scoped_record`] names a record.
pub fn scoped_union(
    source: &ImportSource,
    model: &crate::forge::model::UnionModel,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> Option<ScopedUnion> {
    let identity = source.identity();
    let mut walk = ScopeWalk::starting_at(&source.path, identity.clone());
    scoped_union_at(
        identity,
        model,
        imports,
        base_dir,
        source.added(),
        &mut walk,
    )
}

/// [`scoped_union`] of the union document written at `path`, read as itself
/// and not through an import: no instance, so its identity is its file's.
pub fn scoped_written_union(
    path: &Path,
    model: &crate::forge::model::UnionModel,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> Option<ScopedUnion> {
    let identity = crate::forge::stdlib::identity(path);
    let mut walk = ScopeWalk::starting_at(path, identity.clone());
    scoped_union_at(identity, model, imports, base_dir, &[], &mut walk)
}

/// The union `model` is, the document of identity `identity`, read as
/// [`scoped_record_at`] reads a record.
fn scoped_union_at(
    identity: String,
    model: &crate::forge::model::UnionModel,
    imports: &[ForgeImport],
    base_dir: &Path,
    added: &[String],
    walk: &mut ScopeWalk,
) -> Option<ScopedUnion> {
    walk.documents.note_union(&identity, || {
        enum_model_in(imports, base_dir, &model.tag_enum)
    });
    let scope = type_scope_at(imports, base_dir, added, walk);
    union_in_scope(identity, model, scope)
}

/// The cases of `model` in its tag enum `tag_enum`'s declaration order, each
/// with its variant's declared name and number and the record it holds: how a
/// union document's cases and a union member's (docs/adr/0164, D1) are read.
/// A variant with no case is refused where the union is checked
/// (`crate::forge::union_check`), so it holds no case here.
pub fn cases_in_order(
    model: &crate::forge::model::UnionModel,
    tag_enum: &ScopedEnum,
) -> Vec<ScopedCase> {
    tag_enum
        .variants
        .iter()
        .filter_map(|variant| {
            model.case(&variant.name).map(|case| ScopedCase {
                variant: variant.clone(),
                record: case.record.clone(),
            })
        })
        .collect()
}

/// The union `model` is, read in `scope`, the scope its own imports name its
/// tag's enum and its cases' records in, under `identity`: each case in its tag
/// enum's declaration order, with the variant's declared name and number.
/// `None` when `scope` holds no tag enum by the alias `model` names. What
/// [`scoped_union`] makes of a document it reads, and what a backend makes of
/// a union document whose imports it already holds as a scope.
pub fn union_in_scope(
    identity: String,
    model: &crate::forge::model::UnionModel,
    scope: TypeScope,
) -> Option<ScopedUnion> {
    let cases = cases_in_order(model, scope.enums.get(&model.tag_enum)?);
    Some(ScopedUnion {
        identity,
        name: model.name.clone(),
        tag: model.tag.clone(),
        tag_enum: model.tag_enum.clone(),
        cases,
        scope,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCXML_HEAD: &str =
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext""#;

    /// A test component is a statechart (docs/SCE_TEST_PROFILE.md §11.5): an
    /// import of one reads it with the statechart parser, with the profile's
    /// record of what it declares; a forge document is no test component.
    #[test]
    fn a_test_component_is_read_by_the_statechart_parser() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            dir.path().join("probe_component.scxml"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} version=\"1.0\" \
                 sce:kind=\"test-component\" name=\"probe_component\" \
                 datamodel=\"sce-static\" initial=\"waiting\">\n  <sce:test-timer id=\"wait\" \
                 duration=\"1s\"/>\n  <state id=\"waiting\">\n    <invoke \
                 type=\"http://sce.dev/ext/test-component\" src=\"probe_component.scxml\" \
                 id=\"again\"/>\n    <onentry>\n      <sce:start-timer timer=\"wait\"/>\n    \
                 </onentry>\n    <transition sce:timeout=\"wait\" target=\"done\"/>\n  \
                 </state>\n  <final id=\"done\"/>\n</scxml>\n"
            ),
        )
        .expect("write the component");
        std::fs::write(
            dir.path().join("probe_features.scxml"),
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} version=\"1.0\" \
                 sce:kind=\"feature-model\" name=\"probe_features\">\n  <sce:feature \
                 name=\"probe\"/>\n</scxml>\n"
            ),
        )
        .expect("write the feature model");

        let component =
            ImportSource::read_src(dir.path(), "probe_component.scxml").expect("it reads");
        assert!(component.is_test_component());
        assert!(
            component
                .parse()
                .unwrap_or_else(|e| panic!("{e:?}"))
                .is_none(),
            "the forge parser leaves a statechart to the statechart parser"
        );
        let model = component
            .parse_test_component()
            .unwrap_or_else(|e| panic!("the component parses: {e:?}"))
            .expect("a test component");
        let profile = model.test_component.as_ref().expect("its profile");
        assert_eq!(profile.timers.len(), 1);
        assert_eq!(profile.invocations.len(), 1);
        assert_eq!(profile.invocations[0].id.as_deref(), Some("again"));

        let features =
            ImportSource::read_src(dir.path(), "probe_features.scxml").expect("it reads");
        assert!(!features.is_test_component());
        assert!(features
            .parse_test_component()
            .unwrap_or_else(|e| panic!("{e:?}"))
            .is_none());
    }

    /// An enum document named `name` whose variants are `variants`, each with
    /// its position as its value.
    fn enum_document(name: &str, variants: &[&str]) -> String {
        let variants: String = variants
            .iter()
            .enumerate()
            .map(|(value, variant)| format!(r#"<sce:variant name="{variant}" value="{value}"/>"#))
            .collect();
        format!(
            "{SCXML_HEAD} version=\"1.0\" sce:kind=\"enum\" name=\"{name}\" \
             sce:underlying-type=\"uint8\">\n  <datamodel><data id=\"variants\">{variants}\
             </data></datamodel>\n</scxml>\n"
        )
    }

    /// An event schema whose one field is bytes bounded by the named limit
    /// `cose_sealed`, written as 4480.
    fn sealed_document() -> String {
        format!(
            "{SCXML_HEAD} version=\"1.0\" sce:kind=\"event-schema\" name=\"sealed\" \
             sce:event-name=\"service.request.seal\">\n  <datamodel>\n    <data id=\"cose\" \
             sce:type=\"bytes[cose_sealed=4480]\" sce:direction=\"in\"/>\n  </datamodel>\n\
             </scxml>\n"
        )
    }

    /// The imports of a document that names the enum `phase.scxml` as `Phase`
    /// and the event schema `sealed.scxml` as `Sealed`.
    fn holder_imports() -> Vec<ForgeImport> {
        crate::forge::parser::parse_imports_only(
            &format!(
                "{SCXML_HEAD} version=\"1.0\"><sce:import kind=\"enum\" src=\"phase.scxml\" \
                 as=\"Phase\"/><sce:import kind=\"event-schema\" src=\"sealed.scxml\" \
                 as=\"Sealed\"/></scxml>"
            ),
            "holder.scxml",
        )
        .unwrap_or_else(|e| panic!("the imports read: {e:?}"))
    }

    /// The variant names of the enum `phase.scxml` in `dir`, read by the fact
    /// `imports`.
    fn phase_variants(dir: &Path) -> Vec<String> {
        let imported = imported_src(dir, "phase.scxml", &Default::default())
            .unwrap_or_else(|e| panic!("the enum is imported: {e:?}"));
        match imported.parsed.map(|parsed| parsed.document) {
            Some(ForgeDocument::Enum(model)) => {
                model.variants.into_iter().map(|v| v.name).collect()
            }
            _ => panic!("phase.scxml is read as an enum"),
        }
    }

    /// Turns red if the fact `imports` is given again after the document it
    /// read was edited (docs/adr/0189, D2): a build script that edits a
    /// document between two generations would get the first one's parse.
    #[test]
    fn an_imported_document_edited_between_asks_is_read_again() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("phase.scxml");
        std::fs::write(&path, enum_document("phase", &["todo"])).expect("write the enum");
        assert_eq!(phase_variants(dir.path()), ["todo"]);
        assert_eq!(phase_variants(dir.path()), ["todo"]);
        std::fs::write(&path, enum_document("phase", &["todo", "done"])).expect("rewrite it");
        assert_eq!(phase_variants(dir.path()), ["todo", "done"]);
    }

    /// Turns red if the fact `imports` is given again under a deployment that
    /// resolves a bound its document names to another number.
    #[test]
    fn an_imported_document_is_parsed_again_under_another_limit() {
        use crate::limits::{self, Limits};
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("sealed.scxml"), sealed_document()).expect("write it");
        let sealed = || {
            let imported = imported_src(dir.path(), "sealed.scxml", &Default::default())
                .unwrap_or_else(|e| panic!("the schema is imported: {e:?}"));
            format!("{:?}", imported.parsed)
        };
        let as_written = {
            let _scope = limits::scope(&Limits::none());
            sealed()
        };
        let larger = {
            let _scope = limits::scope(&Limits::parse(["cose_sealed=9000"]).unwrap());
            sealed()
        };
        assert!(as_written.contains("4480"), "{as_written}");
        assert!(larger.contains("9000"), "{larger}");
    }

    /// Turns red if the fact `imports`, given again, stops making the reads it
    /// made when it was computed: the file it read and the limit its parse
    /// resolved, so the facts that ask it are verified by them and the run
    /// reports the limit as read.
    #[test]
    fn an_imported_document_given_again_makes_its_reads() {
        use crate::limits::{self, Limits};
        use crate::query::{reads_of, Read};
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("sealed.scxml"), sealed_document()).expect("write it");
        let limits = Limits::parse(["cose_sealed=9000"]).unwrap();
        let ask = || imported_src(dir.path(), "sealed.scxml", &Default::default()).is_ok();
        let (first, computed) = {
            let _scope = limits::scope(&limits);
            reads_of(ask)
        };
        assert!(first);
        let _scope = limits::scope(&limits);
        assert_eq!(limits::unused(), ["cose_sealed"]);
        let (again, given) = reads_of(ask);
        assert!(again);
        assert_eq!(given, computed, "given again, the same reads");
        assert!(given.as_slice().iter().any(|read| matches!(
            read,
            Read::File { path, digest: Some(_) } if path.ends_with("sealed.scxml")
        )));
        assert!(given.as_slice().iter().any(|read| matches!(
            read,
            Read::Limit { name, value: 9000, .. } if name == "cose_sealed"
        )));
        assert!(limits::unused().is_empty(), "the replay took the limit");
    }

    /// Turns red if the fact `type_scope` is given again after a document its
    /// walk read was edited: a record or an enum would be sized as it was.
    #[test]
    fn a_type_scope_walks_again_when_a_document_it_read_changed() {
        let dir = tempfile::tempdir().expect("temp dir");
        let phase = dir.path().join("phase.scxml");
        std::fs::write(&phase, enum_document("phase", &["todo"])).expect("write the enum");
        std::fs::write(dir.path().join("sealed.scxml"), sealed_document()).expect("write it");
        let imports = holder_imports();
        let variants = |scope: &TypeScope| -> Vec<String> {
            scope.enums["Phase"]
                .variants
                .iter()
                .map(|v| v.name.clone())
                .collect()
        };
        assert_eq!(variants(&type_scope(&imports, dir.path())), ["todo"]);
        assert_eq!(variants(&type_scope(&imports, dir.path())), ["todo"]);
        std::fs::write(&phase, enum_document("phase", &["todo", "done"])).expect("rewrite it");
        assert_eq!(
            variants(&type_scope(&imports, dir.path())),
            ["todo", "done"]
        );
    }

    /// Turns red if the fact `type_scope` is given again under a deployment
    /// that moves a bound of a record it holds.
    #[test]
    fn a_type_scope_walks_again_under_another_limit() {
        use crate::limits::{self, Limits};
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            dir.path().join("phase.scxml"),
            enum_document("phase", &["todo"]),
        )
        .expect("write the enum");
        std::fs::write(dir.path().join("sealed.scxml"), sealed_document()).expect("write it");
        let imports = holder_imports();
        let sealed = || format!("{:?}", type_scope(&imports, dir.path()).records["Sealed"]);
        let as_written = {
            let _scope = limits::scope(&Limits::none());
            sealed()
        };
        let larger = {
            let _scope = limits::scope(&Limits::parse(["cose_sealed=9000"]).unwrap());
            sealed()
        };
        assert!(as_written.contains("4480"), "{as_written}");
        assert!(larger.contains("9000"), "{larger}");
    }

    /// Turns red if the fact `type_scope`, given again, stops making the reads
    /// of the facts it asked: a fact that asks it would not be verified by the
    /// documents the walk read.
    #[test]
    fn a_type_scope_given_again_makes_the_reads_of_its_walk() {
        use crate::query::{reads_of, Read};
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            dir.path().join("phase.scxml"),
            enum_document("phase", &["todo"]),
        )
        .expect("write the enum");
        std::fs::write(dir.path().join("sealed.scxml"), sealed_document()).expect("write it");
        let imports = holder_imports();
        let _scope = crate::limits::scope(&crate::limits::Limits::none());
        let (_, computed) = reads_of(|| type_scope(&imports, dir.path()));
        let (_, given) = reads_of(|| type_scope(&imports, dir.path()));
        assert_eq!(given, computed, "given again, the same reads");
        for file in ["phase.scxml", "sealed.scxml"] {
            assert!(
                given.as_slice().iter().any(|read| matches!(
                    read,
                    Read::File { path, .. } if path.ends_with(file)
                )),
                "{file} is a read of the walk: {given:?}"
            );
        }
    }
}
