// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The algorithms a `sce-static` statechart imports (SCE Accepted Subset
// §2.15), resolved where the document is parsed — and the transforms,
// conditions, lookups, interpolations and validators it imports, which it calls
// the same way as the functions of their inputs they are (docs/adr/0048).
//
// An expression of the document calls one as `Alias(args)`, the spelling a
// forge kind calls an imported algorithm by, and it is judged against the
// signature the forge import pass discovers (`discover_stateless_signature`)
// — one reading of a callee, not a second. Unlike the event-schema and enum
// siblings, which the parser reads quietly because a schema it cannot read
// only leaves an event untyped, an algorithm import is read loudly: nothing
// else speaks for it, and a call to a callee nobody resolved would be refused
// as an unknown name, pointing at the call rather than at the import.

use crate::forge::stateless_function::StatelessFunction;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::forge::error::{ForgeError, ImportError, Located};

use crate::forge::model::{
    AlgorithmModel, AlgorithmSignature, AlgorithmValueType, CodecModel, EntryType, EnumRef,
    ForgeDocument, ForgeField, ForgeImport, ForgeKind, OutOfBounds, ParsedForge, SceType,
};
use crate::forge::type_ctx::{CalleeKind, MapSlot, StaticCallee, StaticSlot, StaticValueSignature};
use crate::forge::types::{CallReading, RecordId};
use crate::model::{Datamodel, SCXMLModel};
use crate::scxml_semantic::ScxmlSemanticError;

/// The document a `record:<alias>` of `imports` names, as the identity every
/// reader of that document derives (SCE_FORGE.md §4.12): two imports of one file,
/// by whatever alias or path, name one record, and two schemas that agree field for
/// field but live in two files are two. `None` for an alias no event-schema import
/// of `imports` carries, or a document that cannot be read.
fn record_identity(imports: &[ForgeImport], base_dir: &Path, alias: &str) -> Option<RecordId> {
    record_schema(imports, base_dir, alias).map(|(id, _)| id)
}

/// An enum document as an import of it reads it: the identity every reader of the
/// document derives, by which a record is named too (SCE_FORGE.md §4.12) — two
/// imports of one file, by whatever alias or path, name one enum, and two enums that
/// agree variant for variant but live in two files are two — and whether its
/// variants are a closed set.
#[derive(Debug, Clone)]
struct EnumDocument {
    identity: String,
    strict: bool,
}

/// The identity of the enum document the import `alias` of `imports` names, read
/// from `base_dir` — the name every reader of an enum names it by (SCE_FORGE.md
/// §4.12). `None` for an alias no enum import of `imports` carries, or a document
/// that cannot be read.
pub fn enum_identity(imports: &[ForgeImport], base_dir: &Path, alias: &str) -> Option<String> {
    let import = imports
        .iter()
        .find(|i| i.alias == alias && i.kind == ForgeKind::Enum)?;
    let imported = crate::forge::import_source::imported(base_dir, import).ok()?;
    Some(imported.source.identity())
}

/// The enum document the import `alias` of `imports` names, read from `base_dir`;
/// `None` for an alias no enum import of `imports` carries, or a document that
/// cannot be read.
fn enum_document(imports: &[ForgeImport], base_dir: &Path, alias: &str) -> Option<EnumDocument> {
    let import = imports
        .iter()
        .find(|i| i.alias == alias && i.kind == ForgeKind::Enum)?;
    let crate::forge::import_source::Imported { source, parsed } =
        crate::forge::import_source::imported(base_dir, import).ok()?;
    let parsed = parsed?;
    let ForgeDocument::Enum(model) = &parsed.document else {
        return None;
    };
    Some(EnumDocument {
        identity: source.identity(),
        strict: model.strict_variants,
    })
}

/// A field of a record schema, as a record handed to an algorithm is judged by it.
struct SchemaField {
    id: String,
    ty: EntryType,
    /// The `sce:max-size` the schema declares on it, if any.
    max_size: Option<u32>,
    /// The enum document an enum field holds a value of, read from the schema's
    /// own imports; `None` for any other field, or one whose document cannot be
    /// read.
    enum_document: Option<EnumDocument>,
    /// For an enum field, why the Swift backend writes no unit for the enum it holds
    /// a value of (`None` when it writes one, and for any other field).
    swift_enum_unlowered: Option<String>,
}

/// Why the Swift backend writes no unit for the enum the import `alias` of `imports`
/// names, read from `base_dir` (`crate::forge::swift_unlowered::swift_enum_unlowered`), or
/// `None` when it writes one. An alias no enum import carries, and a document that
/// cannot be read, are refused: a field naming one has no type to hold.
pub fn swift_enum_field_unlowered(
    imports: &[ForgeImport],
    base_dir: &Path,
    alias: &str,
) -> Option<String> {
    let Some(import) = imports
        .iter()
        .find(|i| i.alias == alias && i.kind == ForgeKind::Enum)
    else {
        return Some("an enum it does not import".to_string());
    };
    let parsed = crate::forge::import_source::imported(base_dir, import)
        .ok()
        .and_then(|imported| imported.parsed);
    match parsed.as_ref().map(|p| &p.document) {
        Some(ForgeDocument::Enum(model)) => {
            crate::forge::swift_unlowered::swift_enum_unlowered(model)
        }
        _ => Some("an enum document that cannot be read".to_string()),
    }
}

/// [`record_identity`], and the fields of the schema it names, each with the
/// `sce:max-size` the schema declares on it and the enum document an enum field
/// holds; or, in place of the fields, the refusal of a schema whose field is a
/// list, a record or an optional over either, which a record crossing between a
/// statechart and an algorithm does not hold yet (docs/adr/0086, section 7.3).
fn record_schema(
    imports: &[ForgeImport],
    base_dir: &Path,
    alias: &str,
) -> Option<(RecordId, Result<Vec<SchemaField>, String>)> {
    let import = imports
        .iter()
        .find(|i| i.alias == alias && i.kind == ForgeKind::EventSchema)?;
    let crate::forge::import_source::Imported { source, parsed } =
        crate::forge::import_source::imported(base_dir, import).ok()?;
    let parsed = parsed?;
    let ForgeDocument::EventSchema(schema) = &parsed.document else {
        return None;
    };
    let id = RecordId::intern(&source.identity(), &schema.name);
    let schema = match schema.entry_schema() {
        Ok(schema) => schema,
        // A JSON object of no schema a record carries crosses whole beside its
        // entries, which alone are judged here (docs/adr/0163, "Amendment
        // (2027-01-01)").
        Err(_) if schema.carried_json_objects().is_some() => schema.given_fields(),
        Err(composed) => {
            return Some((
                id,
                Err(composed.sentence(&schema.name, "a record a statechart hands to a call")),
            ))
        }
    };
    // The schema's own imports are written relative to the schema.
    let schema_base = source.path.parent().unwrap_or(base_dir);
    Some((
        id,
        Ok(schema
            .fields
            .iter()
            .map(|f| SchemaField {
                id: f.id.clone(),
                ty: f.sce_type.clone(),
                max_size: f.max_size,
                enum_document: match f.sce_type.present_type() {
                    SceType::Enum(reference) => {
                        enum_document(&parsed.imports, schema_base, &reference.alias)
                    }
                    _ => None,
                },
                swift_enum_unlowered: match f.sce_type.present_type() {
                    SceType::Enum(reference) => {
                        swift_enum_field_unlowered(&parsed.imports, schema_base, &reference.alias)
                    }
                    _ => None,
                },
            })
            .collect()),
    ))
}

/// How many algorithms deep a callee's refusal is read through the algorithms it calls
/// in turn: past it the callee is refused, where a cycle of imports would otherwise be
/// read without end.
const CALLEE_DEPTH: usize = 16;

/// Whether the document `document`, an algorithm whose own imports are `imports`,
/// written relative to `base_dir`, takes the seed its own maps are keyed under
/// from its caller (docs/adr/0108, D8,
/// [`crate::forge::model::AlgorithmModel::takes_map_seed`]): the one answer a
/// statechart's callee ([`StaticCallee::takes_map_seed`]) and an algorithm's
/// import ([`crate::forge::import_context::ImportContext::takes_map_seed`]) carry.
/// `false` for any other document.
///
/// Whether it takes one turns on whether an algorithm it calls does, so the
/// answer is the least fixed point over the algorithms the call reaches: each
/// callee it names is answered first, read from where it is, and a callee the
/// walk is already inside answers `false`, as a cycle of calls adds no map
/// none of its algorithms builds.
pub fn takes_map_seed(document: &ForgeDocument, imports: &[ForgeImport], base_dir: &Path) -> bool {
    takes_map_seed_within(document, imports, base_dir, &mut Vec::new())
}

/// Whether the algorithm `document` calls an algorithm that takes its caller's
/// seed ([`takes_map_seed`]): what a lane that holds an algorithm's maps in its
/// caller's storage holds a callee's storage for too (docs/adr/0108, D4
/// "Storage"). `false` for any other document.
pub(crate) fn calls_one_that_takes_map_seed(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> bool {
    calls_one_that_takes_map_seed_within(document, imports, base_dir, &mut Vec::new())
}

/// Whether the `sce-static` statechart `model` imports an algorithm that takes
/// its caller's map seed ([`takes_map_seed`]), read from `base_dir`: a machine
/// keeps a seed for such a callee where it is started, whether or not it holds
/// a map of its own (docs/adr/0108, D8), as the callees
/// [`resolve`] reads answer it too.
pub(crate) fn imports_one_that_takes_map_seed(model: &SCXMLModel, base_dir: &Path) -> bool {
    model.datamodel == Datamodel::SceStatic
        && model
            .forge_imports
            .iter()
            .filter(|import| import.kind == ForgeKind::Algorithm)
            .any(|import| imported_takes_map_seed(import, base_dir, &mut Vec::new()))
}

/// Whether the algorithm `import` names, read relative to `base_dir`, takes
/// its caller's map seed ([`takes_map_seed`]), read from where it is; `false`
/// for one the walk is already inside (`within`) and for one that cannot be
/// read, which the resolution of its import refuses.
fn imported_takes_map_seed(
    import: &ForgeImport,
    base_dir: &Path,
    within: &mut Vec<std::path::PathBuf>,
) -> bool {
    let Ok(crate::forge::import_source::Imported {
        source,
        parsed: Some(parsed),
    }) = crate::forge::import_source::imported(base_dir, import)
    else {
        return false;
    };
    if within.contains(&source.path) {
        return false;
    }
    let callee_base = source.path.parent().unwrap_or(base_dir);
    within.push(source.path.clone());
    let takes = takes_map_seed_within(&parsed.document, &parsed.imports, callee_base, within);
    within.pop();
    takes
}

/// [`takes_map_seed`], with `within` the documents the walk is inside.
fn takes_map_seed_within(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
    within: &mut Vec<std::path::PathBuf>,
) -> bool {
    let ForgeDocument::Algorithm(algorithm) = document else {
        return false;
    };
    algorithm.takes_map_seed(|| {
        calls_one_that_takes_map_seed_within(document, imports, base_dir, within)
    })
}

/// [`calls_one_that_takes_map_seed`], with `within` the documents the walk is
/// inside. The callees are the algorithms the document names
/// ([`crate::forge::import_use::named_aliases`]), the ones its generated unit
/// calls; one that cannot be read is one the resolution of its import refuses.
fn calls_one_that_takes_map_seed_within(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
    within: &mut Vec<std::path::PathBuf>,
) -> bool {
    if !matches!(document, ForgeDocument::Algorithm(_)) {
        return false;
    }
    let named = crate::forge::import_use::named_aliases(document, &[], imports).unwrap_or_default();
    imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Algorithm && named.contains(&import.alias))
        .any(|import| imported_takes_map_seed(import, base_dir, within))
}

/// Whether the document `document`, an algorithm whose own imports are
/// `imports`, written relative to `base_dir`, takes a `<symbol>_work_t` from its
/// C11 caller (docs/adr/0082, sections 7 and 8): it builds working lists or
/// takes a list whole from a call ([`AlgorithmModel::holds_work`]), or calls an
/// algorithm that holds work, whose work it holds in its own. The one answer a
/// statechart's callee ([`StaticCallee::holds_work`]), an algorithm's import
/// ([`crate::forge::import_context::ImportContext::holds_work`]) and the
/// conformance harness carry, and the one the generator gives from the imports
/// it renders with (`forge::generator::c11_holds_work`). `false` for
/// any other document.
///
/// Whether it holds work turns on whether an algorithm it calls does, so the
/// answer is the least fixed point over the algorithms the call reaches, as
/// [`takes_map_seed`]'s is: each callee it names is answered first, read from
/// where it is, and a callee the walk is already inside answers `false`.
pub fn holds_work(document: &ForgeDocument, imports: &[ForgeImport], base_dir: &Path) -> bool {
    holds_work_within(document, imports, base_dir, &mut Vec::new())
}

/// [`holds_work`], with `within` the documents the walk is inside. The
/// callees are the algorithms the document names
/// ([`crate::forge::import_use::named_aliases`]), the ones its generated unit
/// calls.
fn holds_work_within(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
    within: &mut Vec<std::path::PathBuf>,
) -> bool {
    let ForgeDocument::Algorithm(algorithm) = document else {
        return false;
    };
    if algorithm.holds_work() {
        return true;
    }
    let named = crate::forge::import_use::named_aliases(document, &[], imports).unwrap_or_default();
    imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Algorithm && named.contains(&import.alias))
        .any(|import| imported_holds_work(import, base_dir, within))
}

/// Whether the algorithm `import` names, read relative to `base_dir`, holds
/// work ([`holds_work`]), read from where it is; `false` for one the walk is
/// already inside (`within`) and for one that cannot be read, which the
/// resolution of its import refuses.
fn imported_holds_work(
    import: &ForgeImport,
    base_dir: &Path,
    within: &mut Vec<std::path::PathBuf>,
) -> bool {
    let Ok(crate::forge::import_source::Imported {
        source,
        parsed: Some(parsed),
    }) = crate::forge::import_source::imported(base_dir, import)
    else {
        return false;
    };
    if within.contains(&source.path) {
        return false;
    }
    let callee_base = source.path.parent().unwrap_or(base_dir);
    within.push(source.path.clone());
    let holds = holds_work_within(&parsed.document, &parsed.imports, callee_base, within);
    within.pop();
    holds
}

/// The return, as written, of the algorithm `document` (whose own imports are
/// `imports`, written relative to `base_dir`) where a C11 body of it builds the
/// value it returns where its caller's place stands (docs/adr/0175, D11): a
/// local of its own built there
/// ([`crate::forge::built_in_place::c11_returned_in_place`]), or a call it returns
/// whole, which it hands that place on to, of an algorithm that does. `None`
/// for any other document: a call made for nothing but its failure hands such
/// an algorithm no place ([`crate::forge::import_context::ImportContext::c11_builds_in_place`]).
///
/// The answer turns on the algorithms its returns call, so it is the least
/// fixed point over them, each read from where it is, as
/// [`takes_map_seed`] is: a callee the walk is already inside answers `None`.
pub fn c11_builds_in_place(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> Option<String> {
    c11_builds_in_place_within(document, imports, base_dir, &mut Vec::new())
}

/// [`c11_builds_in_place`], with `within` the documents the walk is inside.
fn c11_builds_in_place_within(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
    within: &mut Vec<std::path::PathBuf>,
) -> Option<String> {
    let ForgeDocument::Algorithm(algorithm) = document else {
        return None;
    };
    let returned = algorithm.signature.return_type.as_ref()?.as_attr();
    if !crate::forge::built_in_place::c11_returned_in_place(algorithm).is_empty() {
        return Some(returned);
    }
    let handed_on = algorithm.returned_calls();
    imports
        .iter()
        .filter(|import| import.kind == ForgeKind::Algorithm && handed_on.contains(&import.alias))
        .any(|import| imported_builds_in_place(import, base_dir, within))
        .then_some(returned)
}

/// Whether the algorithm `import` names, read relative to `base_dir`, builds
/// its value where its caller's place stands ([`c11_builds_in_place`]);
/// `false` for one the walk is already inside (`within`) and for one that
/// cannot be read, which the resolution of its import refuses.
fn imported_builds_in_place(
    import: &ForgeImport,
    base_dir: &Path,
    within: &mut Vec<std::path::PathBuf>,
) -> bool {
    let Ok(crate::forge::import_source::Imported {
        source,
        parsed: Some(parsed),
    }) = crate::forge::import_source::imported(base_dir, import)
    else {
        return false;
    };
    if within.contains(&source.path) {
        return false;
    }
    let callee_base = source.path.parent().unwrap_or(base_dir);
    within.push(source.path.clone());
    let builds = c11_builds_in_place_within(&parsed.document, &parsed.imports, callee_base, within)
        .is_some();
    within.pop();
    builds
}

/// What of the algorithm `document` (whose own imports are `imports`, written relative
/// to `base_dir`) the Swift backend does not write, as the clause a caller's refusal
/// names it by — `holds a <sce:return> of …` — or `None` when it writes all of it.
/// The algorithm is read through the algorithms it calls, each of which is a unit the
/// Swift backend must write for the call to name one.
pub fn swift_callee_unlowered(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> Option<String> {
    swift_callee_unlowered_at(document, imports, base_dir, 0)
}

fn swift_callee_unlowered_at(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
    depth: usize,
) -> Option<String> {
    // An enum is the type a value of it is held in, a unit when the enum is closed and
    // named for no reserved word: the construct itself, which the caller's refusal
    // names as `an enum with …`.
    if let ForgeDocument::Enum(model) = document {
        return crate::forge::swift_unlowered::swift_enum_unlowered(model);
    }
    let ForgeDocument::Algorithm(algorithm) = document else {
        return None;
    };
    if depth >= CALLEE_DEPTH {
        return Some("calls algorithms nested too deeply to read".to_string());
    }
    crate::forge::swift_unlowered::swift_unlowered_construct(
        algorithm,
        imports,
        &|imp| {
            let fields = record_schema(imports, base_dir, &imp.alias)?.1.ok()?;
            Some(
                fields
                    .into_iter()
                    .map(|f| (f.id, f.ty, f.swift_enum_unlowered))
                    .collect(),
            )
        },
        &|imp| swift_imported_algorithm_unlowered(imp, base_dir, depth + 1),
    )
    .map(|construct| format!("holds {construct}"))
}

/// What of the codec `codec` (whose own imports are `imports`, written relative to `base_dir`)
/// the Swift backend does not write, as the construct a caller's refusal names it by, or `None`
/// when it writes all of it. The codec is read through the codecs its lists hold entries of, each
/// of which is a unit the Swift backend must write for the list to name its type.
pub fn swift_codec_through_imports(
    codec: &CodecModel,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> Option<String> {
    swift_codec_through_imports_at(codec, imports, base_dir, 0)
}

fn swift_codec_through_imports_at(
    codec: &CodecModel,
    imports: &[ForgeImport],
    base_dir: &Path,
    depth: usize,
) -> Option<String> {
    if depth >= CALLEE_DEPTH {
        return Some("lists nested too deeply to read".to_string());
    }
    crate::forge::swift_codec_unlowered::swift_codec_unlowered(codec, &|alias| {
        // An entry codec that cannot be read is one the resolution of the import has already
        // refused.
        let import = imports
            .iter()
            .find(|i| i.alias == alias && i.kind == ForgeKind::Codec)?;
        // A dispatch the importer declares writes the arm into a flag of its own at encode, which
        // an embed does and the entries of a list or a chain do not.
        if import.embed_dispatch.is_some() {
            if let Some(why) =
                crate::forge::swift_codec_unlowered::swift_dispatch_outside_an_embed(codec, alias)
            {
                return Some(why);
            }
        }
        let crate::forge::import_source::Imported { source, parsed } =
            crate::forge::import_source::imported(base_dir, import).ok()?;
        let parsed = parsed?;
        let ForgeDocument::Codec(entry) = &parsed.document else {
            return None;
        };
        let entry_base = source.path.parent().unwrap_or(base_dir);
        swift_codec_through_imports_at(entry, &parsed.imports, entry_base, depth + 1)
    })
}

/// [`swift_callee_unlowered`] of the algorithm or enum `import` names, found relative
/// to `base_dir`, `depth` algorithms down; `None` for one that cannot be read, which
/// the resolution of the import has already refused.
pub(crate) fn swift_imported_algorithm_unlowered(
    import: &ForgeImport,
    base_dir: &Path,
    depth: usize,
) -> Option<String> {
    let crate::forge::import_source::Imported { source, parsed } =
        crate::forge::import_source::imported(base_dir, import).ok()?;
    let parsed = parsed?;
    let callee_base = source.path.parent().unwrap_or(base_dir);
    swift_callee_unlowered_at(&parsed.document, &parsed.imports, callee_base, depth)
}

/// The alias `model` imports each event-schema under, by the document's identity —
/// what a record slot of an imported algorithm is named by in the statechart.
fn own_record_aliases(model: &SCXMLModel, base_dir: &Path) -> HashMap<RecordId, String> {
    let mut aliases = HashMap::new();
    for import in model
        .forge_imports
        .iter()
        .filter(|i| i.kind == ForgeKind::EventSchema)
    {
        if let Some(id) = record_identity(&model.forge_imports, base_dir, &import.alias) {
            aliases.entry(id).or_insert_with(|| import.alias.clone());
        }
    }
    aliases
}

/// The alias `model` imports each union document under, by the document's
/// identity (docs/adr/0092, section 6.1 item 7): what a union slot of an imported
/// algorithm is named by in the statechart, as a record slot is
/// ([`own_record_aliases`]). A union document that cannot be read is left out, and
/// a slot of it is refused where it is read.
fn own_union_aliases(model: &SCXMLModel, base_dir: &Path) -> HashMap<String, String> {
    let mut aliases = HashMap::new();
    for import in model
        .forge_imports
        .iter()
        .filter(|i| i.kind == ForgeKind::Union)
    {
        if let Ok(imported) = crate::forge::import_source::imported(base_dir, import) {
            aliases
                .entry(imported.source.identity())
                .or_insert_with(|| import.alias.clone());
        }
    }
    aliases
}

/// The alias `model` imports each algorithm document under, by the document's
/// identity (docs/adr/0207, D1 and D6): what the order of a map slot of an
/// imported algorithm is named by in the statechart, since two orders are one
/// when both name one comparison document. An algorithm document that cannot
/// be read is left out, and an order that names it is refused where the slot
/// is read.
fn own_algorithm_aliases(model: &SCXMLModel, base_dir: &Path) -> HashMap<String, String> {
    let mut aliases = HashMap::new();
    for import in model
        .forge_imports
        .iter()
        .filter(|i| i.kind == ForgeKind::Algorithm)
    {
        if let Ok(imported) = crate::forge::import_source::imported(base_dir, import) {
            aliases
                .entry(imported.source.identity())
                .or_insert_with(|| import.alias.clone());
        }
    }
    aliases
}

/// The alias the statechart imports the record `alias` of `imports` (written
/// relative to `base_dir`) under, when the record is one a call copies field by
/// field into the algorithm's own type and back: every field a number, a truth
/// value, a string the schema bounds, a value of a closed enum, or an optional
/// value of one of those. `Err` names the field that is none, and a record whose
/// document the statechart does not import, which it holds no variable of. The one
/// reading of a record slot and of the record a union slot's case holds.
fn crossing_record(
    imports: &[ForgeImport],
    base_dir: &Path,
    alias: &str,
    own: &HashMap<RecordId, String>,
) -> Result<String, String> {
    let (id, fields) = record_schema(imports, base_dir, alias)
        .ok_or_else(|| format!("its record `{alias}` is a schema this call cannot resolve"))?;
    let fields = fields?;
    // A record is copied into the algorithm's own type and back, field by field; the
    // fields of a number or a truth value copy the same way on every backend, a
    // string the schema bounds is held within the same bound on both sides, and an
    // enum field crosses by the declared name of its variant.
    for field in &fields {
        // An optional field is held in the same optional type on both sides,
        // and copies as it is (docs/adr/0055); the present value of an optional
        // value of an enum crosses by the declared name of its variant, as an
        // enum field does.
        let ty = match &field.ty {
            EntryType::Scalar(ty) => ty,
            EntryType::Optional { elem } => {
                if let SceType::Enum(reference) = elem {
                    let what = format!("the field `{}` of its record `{alias}`", field.id);
                    crossable_enum(&what, &reference.alias, field.enum_document.as_ref())?;
                }
                continue;
            }
        };
        if crate::forge::static_lowering::record_field_copies(ty, field.max_size) {
            if let SceType::Enum(reference) = ty {
                let what = format!("the field `{}` of its record `{alias}`", field.id);
                // The machine holds the field in its own type for the enum
                // document the schema imports, whether or not the statechart
                // imports it too (docs/adr/0054), so that is the document the
                // value crosses from and back to, and it needs no import here.
                crossable_enum(&what, &reference.alias, field.enum_document.as_ref())?;
            }
            continue;
        }
        return Err(match (ty, field.max_size) {
            (SceType::String, None) => format!(
                "its record `{alias}` has a string field with no `sce:max-size`, which \
                 bounds the text an algorithm's record holds"
            ),
            (held, _) => format!(
                "its record `{alias}` has a field of type {}, and only records of numbers, \
                 truth values, bounded strings and enums are handed to an algorithm",
                held.as_attr()
            ),
        });
    }
    own.get(&id).cloned().ok_or_else(|| {
        format!(
            "it names a record of the schema `{alias}` stands for, and the statechart \
             does not import that document as an event-schema"
        )
    })
}

/// The union `alias` of `imports` (written relative to `base_dir`) as a statechart
/// hands it to an algorithm or takes it back (docs/adr/0092, section 6.1 item 7): the
/// statechart's own import of the same union document (`own_unions`, by identity),
/// and each case's record the statechart's own import of the same schema document,
/// copied field by field as a record slot is ([`crossing_record`]). A union crosses
/// case by case, so every case's record is one a call copies; one that is not, and
/// a union or a record the statechart does not import, are refused naming the case.
fn crossing_union(
    imports: &[ForgeImport],
    base_dir: &Path,
    alias: &str,
    own: &HashMap<RecordId, String>,
    own_unions: &HashMap<String, String>,
) -> Result<crate::forge::type_ctx::UnionSlot, String> {
    let unreadable = || format!("its union `{alias}` is a document this call cannot resolve");
    let import = union_import(imports, alias).ok_or_else(unreadable)?;
    let crate::forge::import_source::Imported { source, parsed } =
        crate::forge::import_source::imported(base_dir, import).map_err(|_| unreadable())?;
    let parsed = parsed.ok_or_else(unreadable)?;
    let ForgeDocument::Union(union) = &parsed.document else {
        return Err(unreadable());
    };
    // The union's own imports are written relative to it.
    let union_base = source.path.parent().unwrap_or(base_dir);
    let cases = union
        .cases
        .iter()
        .map(|case| {
            let record = case
                .record
                .as_deref()
                .map(|record| {
                    crossing_record(&parsed.imports, union_base, record, own).map_err(|why| {
                        format!(
                            "its union `{alias}` holds in its case `{}` a record a call does not \
                             copy: {why}",
                            case.variant
                        )
                    })
                })
                .transpose()?;
            Ok(crate::forge::type_ctx::UnionSlotCase {
                variant: case.variant.clone(),
                record,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let own_alias = own_unions.get(&source.identity()).cloned().ok_or_else(|| {
        format!(
            "it names a union of the document `{alias}` stands for, and the statechart \
                 does not import that document as a union"
        )
    })?;
    Ok(crate::forge::type_ctx::UnionSlot {
        alias: own_alias,
        document: union.name.clone(),
        tag: union.tag.clone(),
        cases,
    })
}

/// What names the key, the value and the order of a map or a set an algorithm
/// is lent (docs/adr/0108, D6 item 4; docs/adr/0207, D6) as the statechart
/// that lends it names them: the algorithm's own imports (`imports`, written
/// relative to `base`), and the statechart's imports of records (`own`),
/// unions (`own_unions`) and algorithms (`own_algorithms`) by document, and of
/// enums by `enum_alias`. `what` says where the algorithm holds the map, for
/// a refusal.
struct LentNames<'a> {
    what: &'a str,
    imports: &'a [ForgeImport],
    base: &'a Path,
    own: &'a HashMap<RecordId, String>,
    own_unions: &'a HashMap<String, String>,
    own_algorithms: &'a HashMap<String, String>,
    enum_alias: &'a dyn Fn(&str) -> Result<SceType, String>,
}

impl LentNames<'_> {
    /// `order`, the order a map or a set of the algorithm's names by its own
    /// import of the comparison, as the statechart names it (docs/adr/0207, D1
    /// and D6): by the alias the statechart imports the same document under,
    /// which is what the crossing holds the two orders to be one by. The order
    /// each key was first put in is the same on both sides. A comparison the
    /// statechart does not import orders no variable of its own to lend or to
    /// take the map into, and is refused naming it.
    fn order_of(
        &self,
        order: &crate::forge::value_type::MapOrder,
    ) -> Result<crate::forge::value_type::MapOrder, String> {
        let Some(alias) = order.comparison() else {
            return Ok(order.clone());
        };
        self.imports
            .iter()
            .find(|i| i.alias == alias && i.kind == ForgeKind::Algorithm)
            .and_then(|import| crate::forge::import_source::imported(self.base, import).ok())
            .and_then(|imported| {
                self.own_algorithms
                    .get(&imported.source.identity())
                    .cloned()
            })
            .map(crate::forge::value_type::MapOrder::By)
            .ok_or_else(|| {
                format!(
                    "its {} is walked in the order of the comparison `{alias}` stands for, and \
                     the statechart does not import that document as an algorithm",
                    self.what
                )
            })
    }

    /// `ty`, a type the algorithm writes in its own names, in the statechart's:
    /// a record, a union and an enum by the alias the statechart imports the
    /// same document under, at any depth, the order of a map or a set
    /// likewise ([`Self::order_of`]), and every other type as it is. A map
    /// is lent whole, so a record in it is the one its document declares on
    /// both sides and crosses no field, and is held to no rule of what a call
    /// copies ([`crossing_record`]); a document the statechart does not import
    /// holds no variable of its own to lend, and is refused naming it.
    fn type_of(&self, ty: &AlgorithmValueType) -> Result<AlgorithmValueType, String> {
        let inner = |part: &AlgorithmValueType| self.type_of(part).map(Box::new);
        Ok(match ty {
            AlgorithmValueType::Scalar(SceType::Enum(reference)) => {
                AlgorithmValueType::Scalar((self.enum_alias)(&reference.alias)?)
            }
            AlgorithmValueType::Scalar(_)
            | AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Bytes { .. }
            | AlgorithmValueType::Decimal(_) => ty.clone(),
            AlgorithmValueType::Record { alias } => AlgorithmValueType::Record {
                alias: record_identity(self.imports, self.base, alias)
                    .and_then(|id| self.own.get(&id).cloned())
                    .ok_or_else(|| {
                        format!(
                            "its {} holds a record of the schema `{alias}` stands for, and the \
                             statechart does not import that document as an event-schema",
                            self.what
                        )
                    })?,
            },
            AlgorithmValueType::Union { alias } => AlgorithmValueType::Union {
                alias: union_source(self.imports, self.base, alias)
                    .and_then(|source| self.own_unions.get(&source.identity()).cloned())
                    .ok_or_else(|| {
                        format!(
                            "its {} holds a union of the document `{alias}` stands for, and the \
                             statechart does not import that document as a union",
                            self.what
                        )
                    })?,
            },
            AlgorithmValueType::Optional { elem } => {
                AlgorithmValueType::Optional { elem: inner(elem)? }
            }
            AlgorithmValueType::List { elem, max } => AlgorithmValueType::List {
                elem: inner(elem)?,
                max: max.clone(),
            },
            AlgorithmValueType::Map {
                key,
                value,
                max,
                order,
                lookup,
            } => AlgorithmValueType::Map {
                key: inner(key)?,
                value: inner(value)?,
                max: max.clone(),
                order: self.order_of(order)?,
                lookup: *lookup,
            },
            AlgorithmValueType::Set {
                key,
                max,
                order,
                lookup,
            } => AlgorithmValueType::Set {
                key: inner(key)?,
                max: max.clone(),
                order: self.order_of(order)?,
                lookup: *lookup,
            },
            AlgorithmValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
            // No parameter and no return of an algorithm holds a JSON object of
            // no schema (docs/adr/0163, "Amendment (2026-12-25)", A1).
            AlgorithmValueType::JsonObject(_) => {
                return Err(format!(
                    "its {} holds {}",
                    self.what,
                    crate::forge::value_type::json_object_unlowered(&ty.to_string())
                ))
            }
            // docs/adr/0164, D13: no call crosses a tree of a member of an
            // inductive document yet.
            AlgorithmValueType::Inductive { .. } => {
                return Err(format!(
                    "its {} holds {}",
                    self.what,
                    crate::forge::value_type::inductive_unlowered(&ty.to_string())
                ))
            }
        })
    }
}

/// The import of `imports` that names the union document `alias` stands for,
/// or `None` when no union import carries the alias.
fn union_import<'a>(imports: &'a [ForgeImport], alias: &str) -> Option<&'a ForgeImport> {
    imports
        .iter()
        .find(|i| i.alias == alias && i.kind == ForgeKind::Union)
}

/// The source of the union document `imports` (written relative to `base_dir`)
/// names `alias`, as its import reads it: the instance its arguments make where
/// it passes any (docs/adr/0166, D5), so the union is named by that instance's
/// identity. `None` when no union import carries the alias or its document
/// cannot be read.
fn union_source(
    imports: &[ForgeImport],
    base_dir: &Path,
    alias: &str,
) -> Option<crate::forge::import_source::ImportSource> {
    let import = union_import(imports, alias)?;
    crate::forge::import_source::imported(base_dir, import)
        .ok()
        .map(|imported| imported.source)
}

/// Each enum `model` imports, by the alias it imports it under: what an enum a
/// record's field or a slot of an imported algorithm holds is matched against.
fn own_enum_documents(model: &SCXMLModel, base_dir: &Path) -> BTreeMap<String, EnumDocument> {
    model
        .forge_imports
        .iter()
        .filter(|i| i.kind == ForgeKind::Enum)
        .filter_map(|import| {
            let document = enum_document(&model.forge_imports, base_dir, &import.alias)?;
            Some((import.alias.clone(), document))
        })
        .collect()
}

/// What the statechart is told an algorithm's enum is, when it is not one it can
/// hand over or take back by its declared name. `what` says where the algorithm
/// holds it; `held` is the document, `None` when it cannot be read.
fn crossable_enum<'d>(
    what: &str,
    alias: &str,
    held: Option<&'d EnumDocument>,
) -> Result<&'d EnumDocument, String> {
    let held = held.ok_or_else(|| {
        format!("{what} holds the enum `{alias}`, whose document this call cannot read")
    })?;
    if !held.strict {
        return Err(format!(
            "{what} holds the enum `{alias}`, which declares sce:strict-variants=\"false\": a \
             statechart holds a closed enum, and a value no variant names has no declared name \
             to cross by"
        ));
    }
    Ok(held)
}

/// The documents a statechart imports, each kind by what a slot of an imported
/// algorithm names it by: what the slot is named by in the statechart
/// ([`value_signature`]).
struct OwnImports {
    /// Each event-schema's alias, by its record ([`own_record_aliases`]).
    records: HashMap<RecordId, String>,
    /// Each enum document, by its alias ([`own_enum_documents`]).
    enums: BTreeMap<String, EnumDocument>,
    /// Each union document's alias, by its identity ([`own_union_aliases`]).
    unions: HashMap<String, String>,
    /// Each algorithm document's alias, by its identity
    /// ([`own_algorithm_aliases`]).
    algorithms: HashMap<String, String>,
}

/// The signature of `algorithm` as a statechart calls it, when it takes or returns a
/// record, a list or a value of an enum: `Ok(None)` for one with only scalar slots
/// that are no enum (the list of numbers a statechart takes whole, which has its own
/// reading, is among them; a decimal is not, and has a slot here), and `Err` with the reason when a slot cannot be one a
/// statechart passes or takes.
///
/// A record slot is the statechart's own import of the same schema document; one
/// the statechart does not import has no variable of that type to be passed, and is
/// refused naming the schema. An enum crosses the same way, by document: an enum
/// slot is the statechart's own import of the enum document the algorithm imports,
/// and an enum field of a record is held by the statechart in its type for the
/// enum document the schema imports (docs/adr/0054), which is the record's own and
/// so the algorithm's — the value crosses by the variant's declared name, which
/// only one document gives both sides. A union crosses by document too
/// (docs/adr/0092, section 6.1 item 7): a union slot is the statechart's own import
/// of the union document (`own_unions`), and each case's record its own import of
/// the record's schema ([`crossing_union`]). A list
/// returned is held to `may-fail` and `returns-max-size`, the two things that let a
/// statechart receive a list that could not be built and know how much room it needs
/// (the rule a list of numbers is already held to). `calls_seeded` is whether the
/// algorithm calls one that takes its caller's map seed
/// ([`calls_one_that_takes_map_seed`]), whose storage its own holds.
fn value_signature(
    algorithm: &AlgorithmModel,
    callee_imports: &[ForgeImport],
    callee_base: &Path,
    own: &OwnImports,
    calls_seeded: bool,
) -> Result<Option<StaticValueSignature>, String> {
    let OwnImports {
        records: own,
        enums: own_enums,
        unions: own_unions,
        algorithms: own_algorithms,
    } = own;
    let signature = &algorithm.signature;
    let holds_enum = |t: &AlgorithmValueType| matches!(t.scalar(), Some(SceType::Enum(_)));
    let state_param = signature
        .params
        .iter()
        .any(|p| p.sce_type.scalar().is_none() || holds_enum(&p.sce_type));
    let state_return = signature.return_type.as_ref().is_some_and(|t| {
        holds_enum(t)
            || (t.scalar().is_none()
                && !matches!(t.list_elem(), Some(AlgorithmValueType::Scalar(_)) if !state_param))
    });
    if !state_param && !state_return {
        return Ok(None);
    }
    let record = |alias: &str| crossing_record(callee_imports, callee_base, alias, own);
    // An enum slot is named, as a record slot is, by the alias the statechart imports
    // the same document under: the type of a value of that enum, which a slot of an
    // optional value of it holds too.
    let enum_slot = |name: &str, alias: &str| -> Result<SceType, String> {
        let what = format!("its {name}");
        let held = crossable_enum(
            &what,
            alias,
            enum_document(callee_imports, callee_base, alias).as_ref(),
        )?
        .clone();
        let own_alias = own_enums
            .iter()
            .find(|(_, own)| own.identity == held.identity)
            .map(|(own_alias, _)| own_alias.clone())
            .ok_or_else(|| {
                format!(
                    "{what} holds the enum `{alias}` of {}, which the statechart does not \
                     import as an enum",
                    held.identity
                )
            })?;
        Ok(SceType::Enum(EnumRef { alias: own_alias }))
    };
    let slot = |name: &str, ty: &AlgorithmValueType| -> Result<StaticSlot, String> {
        // A composition no call of a statechart hands over yet, refused by the
        // part of the type it stops at (docs/adr/0086, section 7.3), a map and a
        // set by the record that lands them (docs/adr/0108, D10).
        let composed = |part: &AlgorithmValueType| {
            let basis = crate::forge::value_type::Composition::of(part)
                .landing()
                .unwrap_or("docs/adr/0086, section 7.3");
            format!(
                "its {name} is of type {}, and a statechart does not hand an algorithm the {} \
                 `{part}` yet ({basis})",
                ty.as_attr(),
                part.constructor()
            )
        };
        match ty {
            AlgorithmValueType::Scalar(SceType::Enum(reference)) => {
                enum_slot(name, &reference.alias).map(StaticSlot::Scalar)
            }
            AlgorithmValueType::Scalar(t) => Ok(StaticSlot::Scalar(t.clone())),
            AlgorithmValueType::Text { .. } | AlgorithmValueType::Regexp { .. } => {
                Ok(StaticSlot::Scalar(SceType::String))
            }
            AlgorithmValueType::Bytes { .. } => Ok(StaticSlot::Scalar(SceType::Bytes)),
            AlgorithmValueType::Record { alias } => Ok(StaticSlot::Record(record(alias)?)),
            // A union crosses as a record does (docs/adr/0092, section 6.1 item
            // 7): by the statechart's own import of the same document, mapped
            // case by case where a lane lowers the crossing, and refused by name
            // where the statechart is rendered on any other.
            AlgorithmValueType::Union { alias } => Ok(StaticSlot::Union(crossing_union(
                callee_imports,
                callee_base,
                alias,
                own,
                own_unions,
            )?)),
            AlgorithmValueType::List { elem, .. } => match &**elem {
                AlgorithmValueType::Scalar(t) => {
                    if crate::forge::types::ListElem::of(t).is_none() {
                        return Err(format!(
                            "a list of {} is not one a statechart holds",
                            t.as_attr()
                        ));
                    }
                    Ok(StaticSlot::ScalarList(t.clone()))
                }
                AlgorithmValueType::Record { alias } => Ok(StaticSlot::RecordList(record(alias)?)),
                // A list of texts, which a parameter alone holds, is lent by
                // the name of a list variable of the same element (docs/adr/0223,
                // D6).
                AlgorithmValueType::Text { max: Some(bound) } => {
                    Ok(StaticSlot::TextList(bound.max))
                }
                other @ (AlgorithmValueType::Text { .. }
                | AlgorithmValueType::Regexp { .. }
                | AlgorithmValueType::Bytes { .. }
                | AlgorithmValueType::Optional { .. }
                | AlgorithmValueType::Union { .. }
                | AlgorithmValueType::List { .. }
                | AlgorithmValueType::Map { .. }
                | AlgorithmValueType::Set { .. }
                | AlgorithmValueType::Decimal(_)
                | AlgorithmValueType::Param { .. }
                | AlgorithmValueType::JsonObject(_)
                | AlgorithmValueType::Inductive { .. }) => Err(composed(other)),
            },
            // A decimal is one type on both sides, handed over and taken back as
            // it is, present or not (docs/adr/0162).
            AlgorithmValueType::Decimal(decimal) => Ok(StaticSlot::Decimal(*decimal)),
            AlgorithmValueType::Map { .. }
            | AlgorithmValueType::Set { .. }
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Inductive { .. } => Err(composed(ty)),
            AlgorithmValueType::Optional { elem } => match &**elem {
                // A value that may be absent, of a number, a `bool` or a text: the
                // same type on both sides, handed over and taken back as it is
                // (docs/adr/0055).
                //
                // One of an enum is named, as an enum slot is, by the alias the
                // statechart imports the document under, and crosses by the
                // declared name of its variant where it is present, as a value of
                // the enum does.
                AlgorithmValueType::Scalar(SceType::Enum(reference)) => {
                    enum_slot(name, &reference.alias).map(StaticSlot::Optional)
                }
                AlgorithmValueType::Bytes { .. } => Err(format!(
                    "its {name} is of type {}, and a byte string an algorithm holds is not the \
                     one a statechart's variable holds, so no call crosses an optional one \
                     (docs/adr/0055)",
                    ty.as_attr()
                )),
                AlgorithmValueType::Scalar(t) => Ok(StaticSlot::Optional(t.clone())),
                AlgorithmValueType::Text { .. } | AlgorithmValueType::Regexp { .. } => {
                    Ok(StaticSlot::Optional(SceType::String))
                }
                // An optional record is named, as a record is, by the alias the
                // statechart imports the same schema under (docs/adr/0055, step 9).
                AlgorithmValueType::Record { alias } => {
                    Ok(StaticSlot::OptionalRecord(record(alias)?))
                }
                AlgorithmValueType::Decimal(decimal) => Ok(StaticSlot::OptionalDecimal(*decimal)),
                other @ (AlgorithmValueType::Optional { .. }
                | AlgorithmValueType::Union { .. }
                | AlgorithmValueType::List { .. }
                | AlgorithmValueType::Map { .. }
                | AlgorithmValueType::Set { .. }
                | AlgorithmValueType::Param { .. }
                | AlgorithmValueType::JsonObject(_)
                | AlgorithmValueType::Inductive { .. }) => Err(composed(other)),
            },
            AlgorithmValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        }
    };
    // A map or a set parameter is lent whole, the map itself where the
    // algorithm writes it in place, and never copied (docs/adr/0108, D6 items 1,
    // 2 and 4): its key and value name the statechart's own imports of the same
    // documents, by identity, whatever their records hold, since nothing of it
    // crosses field by field. A map returned is named the same way and taken
    // whole into a map variable of the same entries (D5), which holds the
    // bound the return states, and declares may-fail, which the parser holds
    // it to; a map nested in another slot stays refused by `slot` above.
    let map_slot =
        |name: &str, ty: &AlgorithmValueType, inout: bool| -> Result<StaticSlot, String> {
            let enum_alias = |alias: &str| enum_slot(name, alias);
            let lent = LentNames {
                what: name,
                imports: callee_imports,
                base: callee_base,
                own,
                own_unions,
                own_algorithms,
                enum_alias: &enum_alias,
            };
            Ok(StaticSlot::Map(MapSlot {
                ty: lent.type_of(ty)?,
                inout,
            }))
        };
    let params = signature
        .params
        .iter()
        .map(|p| {
            let name = format!("parameter `{}`", p.name);
            match &p.sce_type {
                AlgorithmValueType::Map { .. } | AlgorithmValueType::Set { .. } => {
                    map_slot(&name, &p.sce_type, p.written_in_place())
                }
                ty @ (AlgorithmValueType::Scalar(_)
                | AlgorithmValueType::Text { .. }
                | AlgorithmValueType::Regexp { .. }
                | AlgorithmValueType::Bytes { .. }
                | AlgorithmValueType::Optional { .. }
                | AlgorithmValueType::Record { .. }
                | AlgorithmValueType::Union { .. }
                | AlgorithmValueType::List { .. }
                | AlgorithmValueType::Decimal(_)
                | AlgorithmValueType::Param { .. }
                | AlgorithmValueType::JsonObject(_)
                | AlgorithmValueType::Inductive { .. }) => slot(&name, ty),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let ret = signature
        .return_type
        .as_ref()
        .map(|t| match t {
            AlgorithmValueType::Map { .. } | AlgorithmValueType::Set { .. } => {
                map_slot("return", t, false)
            }
            t @ (AlgorithmValueType::Scalar(_)
            | AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Bytes { .. }
            | AlgorithmValueType::Optional { .. }
            | AlgorithmValueType::Record { .. }
            | AlgorithmValueType::Union { .. }
            | AlgorithmValueType::List { .. }
            | AlgorithmValueType::Decimal(_)
            | AlgorithmValueType::Param { .. }
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Inductive { .. }) => slot("return", t),
        })
        .transpose()?;
    let max_size = match &ret {
        Some(StaticSlot::ScalarList(_) | StaticSlot::RecordList(_)) => {
            if !signature.may_fail {
                return Err("it returns a list and does not declare may-fail on its \
                            <sce:return>, which is how a statechart receives the failure of a \
                            list that cannot be built"
                    .to_string());
            }
            Some(signature.returns_max_size().ok_or_else(|| {
                "it returns a list and declares no returns-max-size, and the list variable \
                 it is assigned to must be able to hold all the algorithm may return"
                    .to_string()
            })?)
        }
        _ => None,
    };
    Ok(Some(StaticValueSignature {
        params,
        ret,
        max_size,
        map_storage: crate::forge::algorithm_types::algorithm_map_storage(algorithm, calls_seeded),
    }))
}

/// The bound `signature` states on the text, regular expression or byte string it returns, the
/// present value's for an optional one (docs/adr/0086, section 8.6 (c)): what
/// the text of a call of the algorithm is bounded by. `None` for a return of
/// any other type, a list among them, whose bound counts elements, and for
/// none.
fn returned_length(signature: &AlgorithmSignature) -> Option<u32> {
    let present = match signature.return_type.as_ref()? {
        AlgorithmValueType::Optional { elem } => elem.as_ref(),
        returned @ (AlgorithmValueType::Scalar(_)
        | AlgorithmValueType::Text { .. }
        | AlgorithmValueType::Regexp { .. }
        | AlgorithmValueType::Bytes { .. }
        | AlgorithmValueType::Record { .. }
        | AlgorithmValueType::Union { .. }
        | AlgorithmValueType::List { .. }
        | AlgorithmValueType::Map { .. }
        | AlgorithmValueType::Set { .. }
        | AlgorithmValueType::Decimal(_)
        | AlgorithmValueType::Param { .. }
        | AlgorithmValueType::JsonObject(_)
        | AlgorithmValueType::Inductive { .. }) => returned,
    };
    if !matches!(
        present,
        AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Bytes { .. }
    ) {
        return None;
    }
    signature.returns_max_size()
}

/// The kinds a `sce-static` statechart calls as `Alias(args)` (docs/adr/0048): the
/// algorithm, and the kinds that are functions of their inputs — a transform, a
/// condition, a lookup, an interpolation and a validator. Every other kind keeps
/// state or declares a type, and is not called.
pub(crate) const CALLED_KINDS: [ForgeKind; 6] = [
    ForgeKind::Algorithm,
    ForgeKind::Transform,
    ForgeKind::Condition,
    ForgeKind::Lookup,
    ForgeKind::Interpolation,
    ForgeKind::Validator,
];

/// Each import of `model` of a kind a statechart calls ([`CALLED_KINDS`]),
/// resolved against the files beside it in `base_dir`.
///
/// Refused: an algorithm import under any data model but `sce-static`, which
/// is the only one that lowers a call; an import whose file is missing, is
/// not a forge document, or is a document of another kind; and an import of
/// another kind a statechart cannot call as it is declared ([`function_callee`]).
/// An import of another kind under any other data model is not read here.
pub(crate) fn resolve(
    model: &SCXMLModel,
    base_dir: &Path,
    diag_label: &str,
) -> Result<Vec<StaticCallee>, Located<ForgeError>> {
    let mut callees = Vec::new();
    let own = OwnImports {
        records: own_record_aliases(model, base_dir),
        enums: own_enum_documents(model, base_dir),
        unions: own_union_aliases(model, base_dir),
        algorithms: own_algorithm_aliases(model, base_dir),
    };
    for import in model
        .forge_imports
        .iter()
        .filter(|i| CALLED_KINDS.contains(&i.kind))
    {
        if model.datamodel != Datamodel::SceStatic {
            if import.kind != ForgeKind::Algorithm {
                continue;
            }
            return Err(Located::new(
                ScxmlSemanticError::StaticDatamodelRule {
                    construct: format!("<sce:import kind=\"algorithm\" as=\"{}\">", import.alias),
                    datamodel: model.datamodel.as_str().to_string(),
                    rule: "a statechart calls an imported algorithm only under \
                           datamodel=\"sce-static\", the one data model that lowers the call"
                        .to_string(),
                    state: String::new(),
                    observed: Some(import.alias.clone()),
                }
                .into(),
                diag_label,
                import.line,
                None,
            ));
        }
        let crate::forge::import_source::Imported { source, parsed } =
            crate::forge::import_source::imported(base_dir, import).map_err(|failure| {
                failure.located(|e| Located::new(e.into(), diag_label, import.line, None))
            })?;
        let not_forge = || {
            Located::new(
                ForgeError::Import(ImportError::NotForge {
                    src: import.src.clone(),
                }),
                diag_label,
                import.line,
                None,
            )
        };
        let parsed = parsed.ok_or_else(not_forge)?;
        if parsed.document.kind() != import.kind {
            return Err(Located::new(
                ImportError::KindMismatch {
                    src: import.src.clone(),
                    declared: import.kind.to_string(),
                    actual: parsed.document.kind().to_string(),
                }
                .into(),
                diag_label,
                import.line,
                None,
            ));
        }
        let ForgeDocument::Algorithm(algorithm) = &parsed.document else {
            // A transform, a condition, a lookup, an interpolation or a validator:
            // called with the arguments as they are, or refused where it is
            // imported, naming why. Its own imports are written relative to it.
            let function_base = source.path.parent().unwrap_or(base_dir);
            let callee =
                function_callee(import, &parsed, function_base, &own.enums).map_err(|reason| {
                    Located::new(
                        ScxmlSemanticError::StaticDatamodelRule {
                            construct: format!(
                                "<sce:import kind=\"{}\" as=\"{}\">",
                                import.kind, import.alias
                            ),
                            datamodel: model.datamodel.as_str().to_string(),
                            rule: format!(
                                "a statechart calls an imported {} as a function of its \
                             arguments, and `{}` is not one: {reason}",
                                import.kind, import.alias
                            ),
                            state: String::new(),
                            observed: Some(import.alias.clone()),
                        }
                        .into(),
                        diag_label,
                        import.line,
                        None,
                    )
                })?;
            callees.push(callee);
            continue;
        };
        let signature =
            crate::forge::stateless_function::discover_stateless_signature(&parsed.document);
        // An algorithm that takes or returns a record or a list is called with the
        // statechart's own variables named at the call; the signature it is called by
        // is the statechart's reading of that, and replaces the host-only refusal
        // when it holds. When it does not, the reason is added to the refusal.
        let callee_base = source.path.parent().unwrap_or(base_dir);
        // docs/adr/0108, D4 "Storage" and D8: whether it calls an algorithm that
        // takes its caller's seed, whose storage a lane that holds an algorithm's
        // maps in its caller's storage holds too, and so whether it takes one.
        let calls_seeded =
            calls_one_that_takes_map_seed(&parsed.document, &parsed.imports, callee_base);
        let (value, host_only, refused_why) =
            match value_signature(algorithm, &parsed.imports, callee_base, &own, calls_seeded) {
                Ok(Some(value)) => (Some(value), None, None),
                Ok(None) => (None, signature.host_only, None),
                Err(reason) => (
                    None,
                    Some(format!(
                        "{}: {reason}",
                        signature
                            .host_only
                            .unwrap_or_else(|| "has a slot a statechart cannot pass".to_string())
                    )),
                    Some(reason),
                ),
            };
        callees.push(StaticCallee {
            alias: import.alias.clone(),
            document_name: parsed.document.name().to_string(),
            kind: CalleeKind::Function(StatelessFunction::Algorithm {
                name: algorithm.name.clone(),
            }),
            reading: CallReading::Value,
            params: signature.params,
            param_bounds: algorithm
                .signature
                .params
                .iter()
                .map(|param| param.bound.clone())
                .collect(),
            regexps: crate::forge::regexp_value::RegexpSlots::of(&algorithm.signature),
            ret: signature.ret,
            ret_bound: returned_length(&algorithm.signature),
            host_only,
            may_fail: signature.may_fail,
            takes_map_seed: algorithm.takes_map_seed(|| calls_seeded),
            holds_work: holds_work(&parsed.document, &parsed.imports, callee_base),
            stands: crate::forge::stack_sum::call_stands(
                &parsed.document,
                &parsed.imports,
                callee_base,
            ),
            // A list of numbers returned by an algorithm that takes a value of an enum
            // is taken through the adapter that maps the enum, by the signature above,
            // and not as the scalars-only list it would otherwise be.
            list_return: signature
                .list_return
                .filter(|_| value.is_none())
                .map(|returned| crate::forge::type_ctx::StaticListReturn {
                    params: returned.params,
                    elem: returned.elem,
                    max_size: returned.max_size,
                }),
            // A list the statechart now takes with a record in the signature is not
            // a refused one.
            // ... and one the statechart cannot take says why, in place of the general
            // reason that a statechart hands an algorithm scalars only.
            list_refusal: if value.is_some() {
                None
            } else {
                match (signature.list_refusal, refused_why) {
                    (Some(_), Some(why)) => Some(why),
                    (general, _) => general,
                }
            },
            value,
            line: import.line,
            // The schema an import of the algorithm names is read where the algorithm
            // is, as its own generation reads it.
            unlowered_by: crate::forge::swift_unlowered::unlowered_in_part(
                &parsed.document,
                &parsed.imports,
                &|imp| {
                    let fields = record_schema(&parsed.imports, callee_base, &imp.alias)?
                        .1
                        .ok()?;
                    Some(
                        fields
                            .into_iter()
                            .map(|f| (f.id, f.ty, f.swift_enum_unlowered))
                            .collect(),
                    )
                },
                // The algorithms it calls in turn are read where it is.
                &|imp| swift_imported_algorithm_unlowered(imp, callee_base, 1),
            ),
            decimal: crate::forge::decimal_lanes::first_in(&parsed.document),
        });
    }
    Ok(callees)
}

/// Each `<sce:call>` of `model` given the arguments its algorithm writes in
/// place ([`crate::model::Action::in_place_arguments`]), read from the callees
/// [`resolve`] answered (docs/adr/0108, D6 items 2 and 3): the one reading of
/// which argument a call writes, so that what the judge and every lowering
/// take the statement to write is the callee's own. A call of no callee the
/// document imports is given none, and is refused where it is judged.
pub(crate) fn name_in_place_arguments(model: &mut SCXMLModel) {
    fn walk(actions: &mut [crate::model::Action], callees: &[StaticCallee]) {
        for action in actions {
            if action.action_type == "sce_call" {
                let whole = crate::forge::expr::called_names(&action.expr)
                    .ok()
                    .and_then(|(whole, _)| whole);
                action.in_place_arguments = callees
                    .iter()
                    .find(|callee| whole.as_deref() == Some(callee.alias.as_str()))
                    .map(|callee| callee.in_place_arguments(&action.expr))
                    .unwrap_or_default();
            }
            for block in action.nested_blocks_mut() {
                walk(block, callees);
            }
        }
    }
    let callees = &model.imported_callees;
    for mut block in crate::model::content_blocks_mut(&mut model.states, &mut model.history_states)
    {
        walk(block.actions(), callees);
    }
}

/// The callee `import` is to a statechart when it names a transform, a condition, a
/// lookup, an interpolation or a validator (docs/adr/0048), `parsed` being the
/// document it names (its own imports read from `callee_base`): the function the
/// document emits, called with the statechart's values and answering one, with the
/// signature a forge kind that imports the document calls it by
/// ([`crate::forge::stateless_function::discover_stateless_signature`]) — a validator's check takes its inputs
/// and answers whether they are valid. A slot is a number or a truth value, a value
/// of an enum the statechart imports from the same document (`own_enums`), which
/// crosses by the name its variant declares, or, for an input, a string
/// (docs/adr/0051). `Err` says why a statechart cannot call it as the document
/// declares it:
///
/// - a transform of more than one output, which no one call names the value of, and
///   one that reads `previous()`, which keeps a value from one activation to the next
///   that a call keeps nowhere;
/// - a lookup whose output is a string, which it answers as a type of its own that no
///   statechart variable holds, and one keyed by a string, which no backend's table
///   compares alike;
/// - an interpolation whose `sce:out-of-bounds` is not `clamp`, which its generated
///   function does not do on any backend;
/// - a validator that keeps state — a rate-of-change rule, a stateful import — which a
///   validator built for each call would forget;
/// - a slot of an enum the statechart does not import from the same document, or of
///   an open enum; an output that is a string, which a call answers with no bound;
///   and a slot that is a byte string.
///
/// A lookup whose miss is an error may fail: a key its table does not hold is the
/// call's `out-of-range` failure ([`CallReading::Found`]), received as any call's.
fn function_callee(
    import: &ForgeImport,
    parsed: &ParsedForge,
    callee_base: &Path,
    own_enums: &BTreeMap<String, EnumDocument>,
) -> Result<StaticCallee, String> {
    let document = &parsed.document;
    // The slots, by the names the document gives them, for a refusal to name.
    let (inputs, output): (Vec<&ForgeField>, Option<&ForgeField>) = match document {
        ForgeDocument::Transform(m) => {
            if m.outputs.len() != 1 {
                return Err(format!(
                    "it computes {} outputs, and a call is the value of one",
                    m.outputs.len()
                ));
            }
            if let Some(read) = crate::forge::previous_value::first_read(m, |_| true) {
                return Err(format!(
                    "its output `{}` reads `previous({})`, a value it keeps from one \
                     activation to the next, and a call keeps nothing",
                    read.output, read.field
                ));
            }
            (m.inputs.iter().collect(), m.outputs.first())
        }
        ForgeDocument::Condition(m) => (m.inputs.iter().collect(), None),
        ForgeDocument::Lookup(m) => {
            if m.output_is_string() {
                return Err(format!(
                    "its output `{}` is a string, which a lookup answers as a type of its \
                     own that no statechart variable holds",
                    m.output.id
                ));
            }
            (vec![&m.input], Some(&m.output))
        }
        ForgeDocument::Interpolation(m) => {
            if !matches!(m.out_of_bounds, OutOfBounds::Clamp) {
                return Err(format!(
                    "it declares sce:out-of-bounds=\"{}\", and the function generated for \
                     it clamps on every backend",
                    m.out_of_bounds.as_str()
                ));
            }
            (m.inputs.iter().collect(), Some(&m.output))
        }
        ForgeDocument::Validator(m) => {
            if let Some(rule) = m.rules.rate_of_changes.first() {
                return Err(format!(
                    "its input `{}` declares a rate of change, which compares a value with \
                     the one read before it, and a validator a statechart calls is built \
                     for the call",
                    rule.id
                ));
            }
            if let Some(held) = parsed.imports.iter().find(|i| i.kind.needs_instance()) {
                return Err(format!(
                    "it imports the {} `{}`, which keeps state from one check to the next, \
                     and a validator a statechart calls is built for the call",
                    held.kind, held.alias
                ));
            }
            (m.inputs.iter().collect(), None)
        }
        other => {
            return Err(format!(
                "it is a document of the kind {}, which a statechart does not call",
                other.kind()
            ))
        }
    };
    // Each slot as the statechart holds it: a value of an enum by the alias the
    // statechart imports the same document under, any other slot as it is.
    let is_lookup = matches!(document, ForgeDocument::Lookup(_));
    let slot = |what: &str, field: &ForgeField| -> Result<SceType, String> {
        match &field.sce_type {
            SceType::Enum(reference) => {
                let what = format!("its {what} `{}`", field.id);
                let read = enum_document(&parsed.imports, callee_base, &reference.alias);
                let held = crossable_enum(&what, &reference.alias, read.as_ref())?;
                let own = own_enums
                    .iter()
                    .find(|(_, own)| own.identity == held.identity)
                    .map(|(own_alias, _)| own_alias.clone())
                    .ok_or_else(|| {
                        format!(
                            "{what} holds the enum `{}` of {}, which the statechart does not \
                             import as an enum",
                            reference.alias, held.identity
                        )
                    })?;
                Ok(SceType::Enum(EnumRef { alias: own }))
            }
            SceType::String if what == "input" && is_lookup => Err(format!(
                "its input `{}` is a string, and a lookup's table is keyed by numbers or by \
                 the variants of an enum, which every backend compares alike (key it by an \
                 enum)",
                field.id
            )),
            SceType::String if what == "input" => Ok(SceType::String),
            SceType::String => Err(format!(
                "its output `{}` is a string, which a call answers with no bound a statechart \
                 holds it within",
                field.id
            )),
            SceType::Bytes => Err(format!(
                "its {what} `{}` is a byte string, which a statechart hands such a document \
                 on no backend alike",
                field.id
            )),
            other => Ok(other.clone()),
        }
    };
    let params = inputs
        .iter()
        .map(|field| slot("input", field))
        .collect::<Result<Vec<_>, _>>()?;
    let output = output.map(|field| slot("output", field)).transpose()?;
    let (kind, ret, may_fail, reading) = match document {
        ForgeDocument::Validator(_) => (
            CalleeKind::Validator,
            SceType::Bool,
            false,
            CallReading::Validity,
        ),
        _ => {
            let function = StatelessFunction::of(document)
                .ok_or_else(|| "it emits no function a caller is named".to_string())?;
            // A condition answers its truth value; every other kind its one output.
            let ret = match (document, output) {
                (ForgeDocument::Condition(_), _) => SceType::Bool,
                (_, Some(ty)) => ty,
                (_, None) => return Err("it answers no value".to_string()),
            };
            let misses = matches!(document, ForgeDocument::Lookup(m) if m.miss_policy.is_error());
            let reading = if misses {
                CallReading::Found
            } else {
                CallReading::Value
            };
            (CalleeKind::Function(function), ret, misses, reading)
        }
    };
    Ok(StaticCallee {
        alias: import.alias.clone(),
        document_name: document.name().to_string(),
        kind,
        reading,
        params,
        // Only an algorithm's parameter states a bound (docs/adr/0192, D3).
        param_bounds: Vec::new(),
        // ... and only an algorithm's slot holds a regular expression.
        regexps: Default::default(),
        ret: Some(ret),
        // Its output is a number, a truth value or a value of an enum: a text
        // or byte string output is refused above.
        ret_bound: None,
        host_only: None,
        may_fail,
        // Only an algorithm builds a map local, and this is not one.
        takes_map_seed: false,
        // ... or a working list.
        holds_work: false,
        stands: crate::forge::stack_sum::call_stands(document, &parsed.imports, callee_base),
        line: import.line,
        list_return: None,
        list_refusal: None,
        value: None,
        // Only an algorithm is written in part for a language, and this is not one.
        unlowered_by: crate::forge::swift_unlowered::unlowered_in_part(
            document,
            &parsed.imports,
            &|_| None,
            &|_| None,
        ),
        decimal: crate::forge::decimal_lanes::first_in(document),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::Bound;

    fn returning(return_type: Option<AlgorithmValueType>) -> AlgorithmSignature {
        AlgorithmSignature {
            params: Vec::new(),
            return_type,
            may_fail: false,
            evaluated_at_build: false,
            ensures: Vec::new(),
            budget: None,
            exemptions: Vec::new(),
        }
    }

    #[test]
    fn a_call_is_bounded_by_the_text_or_byte_string_its_algorithm_returns() {
        let text = AlgorithmValueType::Text {
            max: Some(Bound::of(40)),
        };
        assert_eq!(returned_length(&returning(Some(text.clone()))), Some(40));
        assert_eq!(
            returned_length(&returning(Some(AlgorithmValueType::Bytes {
                max: Some(Bound::of(16)),
            }))),
            Some(16)
        );
        // The present value of an optional text is bounded as the text is.
        assert_eq!(
            returned_length(&returning(Some(AlgorithmValueType::Optional {
                elem: Box::new(text),
            }))),
            Some(40)
        );
    }

    #[test]
    fn a_return_of_no_length_or_a_list_bounds_no_text() {
        assert_eq!(
            returned_length(&returning(Some(AlgorithmValueType::Scalar(SceType::Int32)))),
            None
        );
        // A list's bound counts its elements, not the bytes of a text.
        assert_eq!(
            returned_length(&returning(Some(AlgorithmValueType::List {
                elem: Box::new(AlgorithmValueType::Scalar(SceType::Uint8)),
                max: Some(Bound::of(8)),
            }))),
            None
        );
        assert_eq!(returned_length(&returning(None)), None);
    }
}
