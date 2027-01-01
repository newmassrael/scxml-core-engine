// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The reference to a blob a document holds (docs/adr/0153, D1, D3, D7 and D9):
//! a record of the standard document [`BLOB_REF_DOCUMENT`], which the build
//! knows by the document it is, as it knows the record a lift keeps its refusal
//! in ([`crate::forge::lift`]).
//!
//! - **Where a reference may stand.** In a field of an event schema and in a
//!   variable of a `sce-static` statechart, at any depth of its type
//!   ([`may_import`]), each of which states the most bytes the blob may hold
//!   ([`BlobBound`], read by `crate::forge::parser::read_blob_bound`). Every
//!   other kind of document has no place to state the bound in, so an import of
//!   the record by one is refused.
//! - **What no machine holds.** A statechart under another data model has no type
//!   to find a reference by, so the build could not list the references its state
//!   reaches (D4); and no holder granted a reference the deployment supplies
//!   (D3). Both are refused where the document is read ([`check_statechart`]).
//! - **The lanes that hold one** ([`BLOB_LANES`]): a document whose types reach a
//!   reference is refused for any other ([`refuse_unserved`]).

use std::path::Path;

use crate::forge::error::{
    ForgeError, GenerateError, Located, NotServed, SourceLocation, ValidationError,
};
use crate::forge::model::{ForgeImport, ForgeKind};
use crate::forge::standard_host::{HostLane, BLOB_MAX_BYTES};
use crate::forge::value_path::Place;
use crate::forge::value_type::{
    BlobBound, GroupBody, ScopedCase, ScopedGroup, ScopedRecord, TypeScope, ValueType,
};
use crate::language::Language;
use crate::model::{Action, Datamodel, SCXMLModel, DEPLOYMENT_SOURCE};

/// The document a reference to a blob is a record of, by the identity every
/// reader of a document names it with ([`crate::forge::stdlib::identity`]).
pub const BLOB_REF_DOCUMENT: &str = "sce:std/host/blob_ref.scxml";

/// The lanes whose platform holds blobs (docs/adr/0153, D9).
pub const BLOB_LANES: &[HostLane] = &[HostLane::Generated(Language::Rust)];

/// The bound named `limit` whose document writes `written`, at the number this
/// build gives the name; `Err` with the rule it breaks where that is no number
/// of bytes a blob may hold.
pub fn resolved_bound(limit: String, written: u32) -> Result<BlobBound, String> {
    let max = crate::limits::resolve(&limit, written);
    if max <= BLOB_MAX_BYTES {
        return Ok(BlobBound { max, limit });
    }
    let given = if max == written {
        String::new()
    } else {
        format!(", and this build gives '{limit}' the number {max}")
    };
    Err(format!(
        "a blob holds at most {BLOB_MAX_BYTES} bytes (2^30), the most the blob store is \
         tested to keep{given}"
    ))
}

/// Whether `src`, as an import writes it, names the standard document of a
/// reference. A file of the same text is a record of its own.
pub fn is_reference_source(src: &str) -> bool {
    crate::forge::stdlib::names_standard(Path::new(src))
        && crate::forge::stdlib::identity(Path::new(src)) == BLOB_REF_DOCUMENT
}

/// Whether a document whose root writes `kind` as its `sce:kind` (none for a
/// statechart) may import the record of a reference: one with a place that states
/// its bound.
pub fn may_import(kind: Option<&str>) -> bool {
    match kind.and_then(ForgeKind::from_attr) {
        None => kind.is_none(),
        Some(kind) => kind == ForgeKind::EventSchema || kind.reads_as_statechart(),
    }
}

/// Whether a value of `ty`, its aliases read in `scope`, may hold a reference at
/// any depth.
pub fn reaches(scope: &TypeScope, ty: &ValueType) -> bool {
    Reach::of(&mut |record| record.identity == BLOB_REF_DOCUMENT).ty(scope, ty)
}

/// The largest bound of the references a value of the record imported as `alias`
/// in `scope` may hold, at any depth; `None` where it holds none.
pub fn largest_bound(scope: &TypeScope, alias: &str) -> Option<u32> {
    let mut largest = None;
    Reach::of(&mut |record| {
        largest = largest.max(record.blobs.values().map(|bound| bound.max).max());
        false
    })
    .record(scope, alias);
    largest
}

/// The walk down the types a value may hold: each record is shown to `found`,
/// which ends the walk by answering that it is what was looked for. A document met
/// again holds nothing more.
struct Reach<'f> {
    found: &'f mut dyn FnMut(&ScopedRecord) -> bool,
    seen: Vec<String>,
}

impl<'f> Reach<'f> {
    fn of(found: &'f mut dyn FnMut(&ScopedRecord) -> bool) -> Self {
        Self {
            found,
            seen: Vec::new(),
        }
    }

    fn ty(&mut self, scope: &TypeScope, ty: &ValueType) -> bool {
        match ty {
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Decimal(_)
            | ValueType::JsonObject(_)
            // docs/adr/0166, D5: a parameter is its argument once the instance
            // is made, and every lowering reads the instance.
            | ValueType::Param { .. } => false,
            ValueType::Optional { elem } | ValueType::List { elem, .. } => self.ty(scope, elem),
            ValueType::Set { key, .. } => self.ty(scope, key),
            ValueType::Map { key, value, .. } => self.ty(scope, key) || self.ty(scope, value),
            ValueType::Record { alias } => self.record(scope, alias),
            ValueType::Union { alias } => scope
                .unions
                .get(alias)
                .is_some_and(|union| self.cases(&union.scope, &union.cases)),
            ValueType::Inductive { alias, .. } => scope
                .members
                .get(alias)
                .is_some_and(|member| self.group(&member.group)),
        }
    }

    fn record(&mut self, scope: &TypeScope, alias: &str) -> bool {
        let Some(record) = scope.records.get(alias) else {
            return false;
        };
        if (self.found)(record) {
            return true;
        }
        self.enter(&record.identity, |walk| {
            record
                .fields
                .iter()
                .any(|(_, field)| walk.ty(&record.scope, field))
        })
    }

    fn cases(&mut self, scope: &TypeScope, cases: &[ScopedCase]) -> bool {
        cases
            .iter()
            .filter_map(|case| case.record.as_deref())
            .any(|record| self.record(scope, record))
    }

    /// A value of one member of an inductive document may hold any other member
    /// it reaches, so the document is asked whole.
    fn group(&mut self, group: &ScopedGroup) -> bool {
        self.enter(&group.identity, |walk| {
            group.members.iter().any(|member| match &member.body {
                GroupBody::Record { fields } => {
                    fields.iter().any(|(_, field)| walk.ty(&group.scope, field))
                }
                GroupBody::Union { cases, .. } => walk.cases(&group.scope, cases),
            })
        })
    }

    fn enter(&mut self, identity: &str, walk: impl FnOnce(&mut Self) -> bool) -> bool {
        if self.seen.iter().any(|seen| seen == identity) {
            return false;
        }
        self.seen.push(identity.to_string());
        walk(self)
    }
}

/// Whether `ty`, its aliases read in `scope`, names the record of a reference
/// itself: a place of such a type states the bound of the blobs, and one whose
/// record holds a reference in a field does not.
pub fn names_reference(scope: &TypeScope, ty: &ValueType) -> bool {
    ty.record_aliases().into_iter().any(|alias| {
        scope
            .records
            .get(alias)
            .is_some_and(|record| record.identity == BLOB_REF_DOCUMENT)
    })
}

/// Whether `ty`, its aliases read in `scope`, is the record of a reference itself,
/// neither one that may be absent nor a list of them: what a field of the request or
/// the result of a host-run `<invoke>` holds one as (docs/adr/0150, D2).
pub fn is_reference(scope: &TypeScope, ty: &ValueType) -> bool {
    matches!(ty, ValueType::Record { .. }) && names_reference(scope, ty)
}

/// The fields of the record `alias` of `scope` that are a reference each
/// ([`is_reference`]), in the document's order.
pub fn reference_fields<'s>(scope: &'s TypeScope, alias: &str) -> Vec<&'s str> {
    let Some(record) = scope.records.get(alias) else {
        return Vec::new();
    };
    record
        .fields
        .iter()
        .filter(|(_, ty)| is_reference(&record.scope, ty))
        .map(|(field, _)| field.as_str())
        .collect()
}

/// The bound of the blobs of every field a value of a type of `scope` may reach,
/// at any depth, each document read once: the names a machine whose types these
/// are declares (docs/adr/0153, D7), beside its own variables'.
pub fn bounds_reached(scope: &TypeScope) -> Vec<&BlobBound> {
    fn of<'s>(scope: &'s TypeScope, seen: &mut Vec<&'s str>, found: &mut Vec<&'s BlobBound>) {
        for record in scope.records.values() {
            if seen.contains(&record.identity.as_str()) {
                continue;
            }
            seen.push(&record.identity);
            found.extend(record.blobs.values());
            of(&record.scope, seen, found);
        }
        for union in scope.unions.values() {
            if !seen.contains(&union.identity.as_str()) {
                seen.push(&union.identity);
                of(&union.scope, seen, found);
            }
        }
        for member in scope.members.values() {
            if !seen.contains(&member.group.identity.as_str()) {
                seen.push(&member.group.identity);
                of(&member.group.scope, seen, found);
            }
        }
    }
    let mut found = Vec::new();
    of(scope, &mut Vec::new(), &mut found);
    found
}

/// The field that holds a reference to a blob, at any depth of its type, and that
/// the `<send>` `action` of `model` carries; `None` for a send that carries
/// none. A reference crosses only in a field of the schema the document declares
/// for the event, by its name, so the schema says which of a send's values is
/// one. A `<content expr>` carries each field of its record.
pub fn carried_by<'m>(model: &'m SCXMLModel, action: &Action) -> Option<&'m str> {
    if model.datamodel != Datamodel::SceStatic || action.event.is_empty() {
        return None;
    }
    let (alias, _) = model
        .imported_records
        .iter()
        .find(|(_, schema)| schema.event_name == action.event)?;
    let data = model.imported_type_scope.records.get(alias)?;
    let whole = !action.contentexpr.trim().is_empty();
    let pairs = action.payload_pairs(None);
    data.fields
        .iter()
        .filter(|(field, _)| whole || pairs.iter().any(|pair| pair.name == *field))
        .find(|(_, ty)| reaches(&data.scope, ty))
        .map(|(field, _)| field.as_str())
}

/// A value taken from a place whose blobs may be larger than those of the place
/// it is written to (docs/adr/0153, D7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Narrowing {
    /// The bound of the place the value is taken from; `None` for the data of an
    /// event that is a reference itself, which states none.
    pub held: Option<BlobBound>,
    pub taken: BlobBound,
}

impl Narrowing {
    /// The narrowing of a value of `from` written to `to`; `None` where the
    /// bounds prove that it fits, and where `to` names no reference.
    pub fn of(from: &Place, to: &Place) -> Option<Self> {
        let taken = to.blob.clone()?;
        let most = from.blob.as_ref().map_or(BLOB_MAX_BYTES, |held| held.max);
        (most > taken.max).then(|| Self {
            held: from.blob.clone(),
            taken,
        })
    }

    /// Both bounds, as a refusal says them.
    pub fn sentence(&self, written: &str) -> String {
        let held = match &self.held {
            Some(held) => format!(
                "names a blob of at most {} bytes ('{}')",
                held.max, held.limit
            ),
            None => "names a blob no declaration bounds".to_string(),
        };
        format!(
            "`{written}` {held}, and the place it is written to holds one of at most {} bytes \
             ('{}')",
            self.taken.max, self.taken.limit
        )
    }

    /// The expression that is true for a reference in `written`, a place of the
    /// type `ty`, whose blob is past the bound: what an `<assign>` asks before it
    /// writes. `None` for a type that is neither the record nor an optional one
    /// (a list of them is taken an element at a time), and for a place read
    /// through an index or a key, whose read can fail.
    pub fn test(&self, written: &str, ty: &ValueType) -> Option<String> {
        let written = written.trim();
        if written.contains('[') {
            return None;
        }
        match ty {
            ValueType::Record { .. } => Some(format!("{written}.size > {}", self.taken.max)),
            ValueType::Optional { elem } if matches!(**elem, ValueType::Record { .. }) => {
                Some(format!(
                    "{written} !== null && {written}.value.size > {}",
                    self.taken.max
                ))
            }
            _ => None,
        }
    }
}

/// The type the import `import` gives a name to, as a type of the document writes
/// it; `None` for an import that names no type a value is of.
fn imported_type(import: &ForgeImport, scope: &TypeScope) -> Option<ValueType> {
    let alias = import.alias.clone();
    match import.kind {
        ForgeKind::EventSchema => Some(ValueType::Record { alias }),
        ForgeKind::Union => Some(ValueType::Union { alias }),
        ForgeKind::Inductive => {
            let member = scope.members.get(&alias)?;
            Some(ValueType::Inductive {
                sort: member.sort,
                alias,
                nodes: Box::new(crate::forge::value_type::Bound::of(1)),
                depth: None,
            })
        }
        _ => None,
    }
}

/// The first of `imports`, whose types are resolved as `scope`, whose values may
/// hold a reference.
fn reaching_import<'a>(imports: &'a [ForgeImport], scope: &TypeScope) -> Option<&'a ForgeImport> {
    imports
        .iter()
        .find(|import| imported_type(import, scope).is_some_and(|ty| reaches(scope, &ty)))
}

/// Hold the statechart `model`, its imports read, to what docs/adr/0153 says of a
/// reference in one: under any data model but `sce-static` no value has a type a
/// reference is found by (D9), so an import that reaches one is refused, and no
/// value the deployment supplies reaches one (D3).
pub fn check_statechart(model: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    if model.datamodel != Datamodel::SceStatic {
        let Some(import) = reaching_import(&model.forge_imports, &model.imported_type_scope) else {
            return Ok(());
        };
        return Err(Located::new(
            ValidationError::BlobReference {
                element: format!("<sce:import kind=\"{}\">", import.kind),
                attr: "src".into(),
                value: import.src.clone(),
                rule: format!(
                    "the document reaches record {BLOB_REF_DOCUMENT}, and under \
                     datamodel=\"{}\" no value has a type, so the build cannot list the \
                     references a state holds, which is what keeps their blobs: a machine \
                     that holds one is datamodel=\"sce-static\"",
                    model.datamodel.as_str()
                ),
            }
            .into(),
            diag_label,
            import.line,
            None,
        ));
    }
    let variables = model.variables.iter().chain(
        model
            .states
            .values()
            .flat_map(|state| state.datamodel.iter()),
    );
    for variable in variables.filter(|variable| variable.from_deployment) {
        let Some(place) = crate::forge::value_path::variable_place(variable) else {
            continue;
        };
        if !reaches(&model.imported_type_scope, &place.ty) {
            continue;
        }
        let at = variable.source_location.as_ref();
        return Err(Located::new(
            ValidationError::BlobReference {
                element: format!("<data id=\"{}\">", variable.id),
                attr: "sce:from".into(),
                value: DEPLOYMENT_SOURCE.into(),
                rule: format!(
                    "its type {} reaches a reference, and no store granted the deployment one: \
                     a machine holds a reference a client, a host operation or another session \
                     handed it",
                    place.ty
                ),
            }
            .into(),
            diag_label,
            at.and_then(|at| at.line),
            at.and_then(|at| at.col),
        ));
    }
    Ok(())
}

/// Refuse a document for `lane` when a type it imports, resolved as `scope`,
/// reaches a reference and the lane is none of [`BLOB_LANES`], at the first
/// `<sce:import>` of `file` that reaches one (docs/adr/0153, D9). Asked where a
/// unit is written for a lane, as [`crate::forge::standard_host::refuse_unserved`]
/// is, since the parse does not know the lane.
pub fn refuse_unserved(
    imports: &[ForgeImport],
    scope: &TypeScope,
    file: &str,
    lane: HostLane,
) -> Result<(), GenerateError> {
    if BLOB_LANES.contains(&lane) {
        return Ok(());
    }
    let Some(import) = reaching_import(imports, scope) else {
        return Ok(());
    };
    Err(GenerateError::CodegenStandardHostTypeNotServed {
        what: NotServed::Record {
            alias: import.alias.clone(),
            document: BLOB_REF_DOCUMENT,
        },
        lane,
        served_by: BLOB_LANES,
        at: Some(SourceLocation {
            file: file.to_string(),
            line: import.line,
            col: None,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::WrittenType;

    fn ty(text: &str) -> ValueType {
        WrittenType::read(text)
            .expect("a type")
            .bounded()
            .expect("every bound stated")
    }

    fn record(identity: &str, fields: &[(&str, &str)], scope: TypeScope) -> ScopedRecord {
        ScopedRecord {
            identity: identity.into(),
            name: "probe".into(),
            fields: fields
                .iter()
                .map(|(id, text)| ((*id).to_string(), ty(text)))
                .collect(),
            scope,
            ..ScopedRecord::default()
        }
    }

    /// A scope that imports the reference as `File`, and as `Album` a record
    /// that holds a list of them under the name `Photo` its own document gives.
    fn scope() -> TypeScope {
        let mut inner = TypeScope::default();
        inner.records.insert(
            "Photo".into(),
            record(BLOB_REF_DOCUMENT, &[], TypeScope::default()),
        );
        let mut scope = TypeScope::default();
        scope.records.insert(
            "File".into(),
            record(BLOB_REF_DOCUMENT, &[], TypeScope::default()),
        );
        scope.records.insert(
            "Album".into(),
            record(
                "/here/album.scxml",
                &[("title", "string[8]"), ("photos", "list<record:Photo>[3]")],
                inner,
            ),
        );
        scope.records.insert(
            "Plain".into(),
            record(
                "/here/plain.scxml",
                &[("size", "uint64")],
                TypeScope::default(),
            ),
        );
        scope
    }

    /// A reference is found by the document it is a record of, through every
    /// type that may hold one. Red where the walk reads an alias's name, or
    /// stops at a list, an optional value or a map.
    #[test]
    fn a_type_reaches_a_reference_at_any_depth() {
        let scope = scope();
        for text in [
            "record:File",
            "optional<record:File>",
            "list<record:File>[2]",
            "map<uint32, record:File>[2]",
            "map<uint32, record:Album>[2]",
            "list<record:Album>[2]",
        ] {
            assert!(reaches(&scope, &ty(text)), "{text} holds a reference");
        }
        for text in [
            "record:Plain",
            "list<record:Plain>[2]",
            "string[64]",
            "map<uint32, bool>[2]",
        ] {
            assert!(!reaches(&scope, &ty(text)), "{text} holds none");
        }
    }

    /// The bound an upload is held to is the largest of the references the event
    /// may hold, its own and those of the records in it. Red where the walk stops at
    /// the first record with a bound, or reads the bounds of a record the event does
    /// not hold.
    #[test]
    fn the_largest_bound_is_of_every_reference_a_record_holds() {
        let bounded = |max| BlobBound {
            max,
            limit: "bytes".into(),
        };
        let mut scope = scope();
        for (alias, field, max) in [("Album", "photos", 30), ("Plain", "size", 90)] {
            let record = scope.records.get_mut(alias).expect("a record");
            record.blobs.insert(field.into(), bounded(max));
        }
        assert_eq!(largest_bound(&scope, "Album"), Some(30));
        let mut act = record(
            "/here/act.scxml",
            &[
                ("one", "optional<record:File>"),
                ("all", "list<record:Album>[2]"),
            ],
            scope.clone(),
        );
        for (max, largest) in [(20, 30), (40, 40)] {
            act.blobs.insert("one".into(), bounded(max));
            let mut event = TypeScope::default();
            event.records.insert("Act".into(), act.clone());
            assert_eq!(largest_bound(&event, "Act"), Some(largest));
        }
        assert_eq!(
            largest_bound(&scope, "File"),
            None,
            "the reference itself states none"
        );
    }

    /// The largest bound is the ceiling, for the number written and for the
    /// one a build gives its name.
    #[test]
    fn a_bound_is_held_to_the_ceiling() {
        let bound = resolved_bound("photo".into(), BLOB_MAX_BYTES).expect("the ceiling");
        assert_eq!(bound.max, BLOB_MAX_BYTES);
        let refused = resolved_bound("photo".into(), BLOB_MAX_BYTES + 1).expect_err("above");
        assert!(!refused.contains("this build gives"), "{refused}");
        let limits = crate::limits::Limits::none()
            .with("photo", BLOB_MAX_BYTES + 1)
            .expect("a limit");
        let _scope = crate::limits::scope(&limits);
        let refused = resolved_bound("photo".into(), 10).expect_err("moved above");
        assert!(
            refused.contains("gives 'photo' the number 1073741825"),
            "{refused}"
        );
    }

    /// Only the standard document is a reference, however its import spells the
    /// path, and only a document with a place for the bound imports it.
    #[test]
    fn a_reference_is_its_document() {
        assert!(is_reference_source("sce:std/host/blob_ref.scxml"));
        assert!(is_reference_source("sce:std/auth/../host/./blob_ref.scxml"));
        assert!(!is_reference_source("blob_ref.scxml"));
        assert!(!is_reference_source("sce:std/host/handle_end.scxml"));
        assert!(may_import(None) && may_import(Some("event-schema")));
        assert!(may_import(Some("statechart")));
        assert!(!may_import(Some("union")) && !may_import(Some("algorithm")));
        assert!(!may_import(Some("no-kind")));
    }
}
