// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A view (docs/adr/0151): a read model, a relational query over a machine's
//! bounded keyed tables, read where its document is read into one typed plan,
//! or a document of relations, the rewrites a viewer's relations are derived by.
//!
//! [`plan()`] reads a view document, and every view it imports, into a
//! [`ViewPlan`]: plain data a reference evaluator, the translator of a model and the
//! lane that prints the maintenance circuit each take whole, none reading the
//! document again, so none of them depends on code generation. Every refusal of
//! the kind that reads more than the document alone is made here, each by its
//! code (D12): a result key the build does not infer, a cut with no order, a
//! cycle of views, a relation that depends on its own exclusion, a table that
//! says nobody may read it, a view that reads rows its viewer may not, an
//! expression the build does not prove total, and an aggregate its type may not
//! hold. The parser holds the document to its shape first ([`crate::forge::parser`]).
//!
//! [`mod@reference`] lowers a plan into the form of the reference evaluator,
//! `sce-view-reference` (D11), which `sce-codegen view eval` answers a view by,
//! and whose rule, proved by Verus with T1 (D7), [`plan::ViewPlan::verify`]
//! holds every plan to.
//!
//! [`mod@rust`] prints a view's maintenance circuit for the Rust lane (D4,
//! D11) from the plan and what [`typed_plan()`] types its rows by; every other
//! backend and the Interpreter refuse a view by name ([`backend_unsupported`]).
//!
//! [`mod@held`] resolves a view a statechart holds in a variable (D9): the
//! record of its value, the variables bound to its tables, and the refusals of
//! a binding, of a write of the value, and of a lane that keeps no circuit.
//!
//! [`mod@page_call`] reads a page of a view a machine holds where the machine's
//! own document reads one (docs/adr/0194, D6).
//!
//! [`mod@readable`] holds a request for a page of a view a machine holds, and the
//! answer to it, to the view's own documents (docs/adr/0194, D7).
//!
//! [`mod@flows`] certifies that no value that leaves a machine depends on a
//! row of a filtered table (D10).

pub mod flows;
pub mod held;
pub mod identity;
pub mod page_call;
pub mod plan;
pub mod readable;
pub mod reference;
pub mod rust;

mod build;
mod relations;
pub(crate) mod scope;

#[cfg(test)]
mod documents;

use std::path::{Path, PathBuf};

use crate::forge::error::{ForgeError, GenerateError, ImportError, Located, ValidationError};
use crate::forge::import_source;
use crate::forge::model::{
    ForgeDocument, ForgeImport, ForgeKind, ParsedForge, ViewBody, ViewModel, ViewTableSource,
};
use crate::forge::value_type::{ScopedRecord, TypeScope, ValueType};
use crate::language::Language;
use plan::{PlanBody, PlanColumn, ReadView, ViewPlan};

/// The plan of a view document, with what the lane that prints its circuit
/// types its rows by ([`Typing`]).
#[derive(Debug, Clone)]
pub struct TypedPlan {
    pub plan: ViewPlan,
    pub typing: Typing,
}

/// What the rows of a plan are, as the document's imports type them: the plan
/// is plain data a reference evaluator reads with no type of a document, and a
/// lane that holds a row in a type of its language reads this beside it.
#[derive(Debug, Clone)]
pub struct Typing {
    /// The records and enums the document imports, by alias.
    pub types: TypeScope,
    /// The key and the row of each table, in the order the document declares
    /// them.
    pub tables: Vec<TableTyping>,
    /// The record a row of the result is; `None` for a document of relations.
    pub result: Option<ScopedRecord>,
    /// The parameters a read supplies, by name, in the order the document
    /// declares them (docs/adr/0194, D1).
    pub params: Vec<(String, ValueType)>,
    /// The same of each view the document reads, by the alias it imports it
    /// under, in the order of [`ViewPlan::reads`].
    pub reads: Vec<(String, Typing)>,
}

/// The key and the row of a table: a map's key and value, a set's key, and a
/// record of another view's result, read in that view's own scope (D3).
#[derive(Debug, Clone)]
pub struct TableTyping {
    pub name: String,
    pub key: Option<ValueType>,
    pub row: Option<TableRow>,
    /// The type the document declares the table of, with its bound: a map or
    /// a set; `None` for a table of another view's rows. What a machine's
    /// variable bound to the table is held to (D9).
    pub declared: Option<ValueType>,
}

/// What a row of a table is.
#[derive(Debug, Clone)]
pub enum TableRow {
    /// A value of a type of the document.
    Value(ValueType),
    /// A record of the result of another view, in that view's scope.
    Record(ScopedRecord),
}

/// The plan of `parsed`, read from `base_dir` under the label `document`, and of
/// every view it imports; `None` for a document of another kind.
///
/// An imported view is planned first, and a refusal of it is placed in its own
/// document. A view that reads itself, through any number of views, is refused
/// (`view/cycle`) where the cycle closes.
pub fn plan(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<Option<ViewPlan>, Located<ForgeError>> {
    typed_plan(parsed, base_dir, document).map(|typed| typed.map(|typed| typed.plan))
}

/// [`plan()`], with what its rows are typed by: what the Rust lane prints the
/// circuit of the view from (D11).
pub fn typed_plan(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<Option<TypedPlan>, Located<ForgeError>> {
    let ForgeDocument::View(view) = &parsed.document else {
        return Ok(None);
    };
    let mut planner = Planner {
        stack: vec![(entry_identity(document, base_dir), view.name.clone())],
    };
    planner
        .plan(view, &parsed.imports, base_dir, document)
        .map(|planned| {
            Some(TypedPlan {
                plan: planned.plan,
                typing: planned.typing,
            })
        })
}

/// The refusal of a view document on `language` (docs/adr/0151, D11):
/// `view/backend-unsupported`, by name, after the document is read and its plan
/// made.
pub fn backend_unsupported(view: &ViewModel, language: Language) -> GenerateError {
    GenerateError::ViewBackendUnsupported {
        view: view.name.clone(),
        language: crate::forge::codegen_matrix::language_wire_name(language).to_string(),
    }
}

/// A view a view reads, planned, with what the view that reads it types its
/// rows and its relations' objects by.
struct Read {
    alias: String,
    plan: ViewPlan,
    /// The record a row of its result is, in its own document's scope.
    result: Option<ScopedRecord>,
    /// The type of a tuple's object, where it is a document of relations.
    tuple_object: Option<ValueType>,
    typing: Typing,
}

/// One view planned, and what a view that reads it needs of it.
struct Planned {
    plan: ViewPlan,
    result: Option<ScopedRecord>,
    tuple_object: Option<ValueType>,
    typing: Typing,
}

/// The views being planned, each by the path it was read from, from the one
/// asked for to the one being read: a view met again on the way is a cycle.
struct Planner {
    stack: Vec<(PathBuf, String)>,
}

impl Planner {
    fn plan(
        &mut self,
        view: &ViewModel,
        imports: &[ForgeImport],
        base_dir: &Path,
        document: &str,
    ) -> Result<Planned, Located<ForgeError>> {
        let mut reads: Vec<Read> = Vec::new();
        for import in imports.iter().filter(|i| i.kind == ForgeKind::View) {
            let at = |error: ForgeError| Located::new(error, document, import.line, None);
            let import_source::Imported { source, parsed } =
                import_source::imported(base_dir, import)
                    .map_err(|failure| failure.located(|e| at(e.into())))?;
            let identity =
                crate::confine::canonicalize(&source.path).unwrap_or_else(|_| source.path.clone());
            if let Some(start) = self.stack.iter().position(|(seen, _)| *seen == identity) {
                let mut cycle: Vec<String> = self.stack[start..]
                    .iter()
                    .map(|(_, name)| name.clone())
                    .collect();
                cycle.push(self.stack[start].1.clone());
                return Err(at(ValidationError::ViewCycle {
                    view: self.stack[start].1.clone(),
                    cycle,
                }
                .into()));
            }
            let parsed = parsed.ok_or_else(|| {
                at(ImportError::NotForge {
                    src: import.src.clone(),
                }
                .into())
            })?;
            let ForgeDocument::View(read) = &parsed.document else {
                return Err(at(ImportError::KindMismatch {
                    src: import.src.clone(),
                    declared: ForgeKind::View.to_string(),
                    actual: parsed.document.kind().to_string(),
                }
                .into()));
            };
            let read_dir = source.path.parent().unwrap_or(base_dir).to_path_buf();
            let label = source.label();
            self.stack.push((identity, read.name.clone()));
            let planned = self.plan(read, &parsed.imports, &read_dir, label.diagnostic_label);
            self.stack.pop();
            let planned = planned?;
            reads.push(Read {
                alias: import.alias.clone(),
                plan: planned.plan,
                result: planned.result,
                tuple_object: planned.tuple_object,
                typing: planned.typing,
            });
        }

        let types = import_source::type_scope(imports, base_dir);
        let (body, result, tuple_object) = match &view.body {
            ViewBody::Query(query) => {
                let built = build::query(view, query, &reads, &types, document)?;
                (
                    PlanBody::Query(Box::new(built)),
                    types.records.get(&query.result.record).cloned(),
                    None,
                )
            }
            ViewBody::Relations { relations } => {
                let planned = relations::plan(view, relations, &types, document)?;
                (
                    PlanBody::Relations(planned),
                    None,
                    tuple_object_type(view, &types),
                )
            }
        };
        let tables = view
            .tables
            .iter()
            .map(|table| {
                let (key, row) = match &table.source {
                    ViewTableSource::Type(ValueType::Map { key, value, .. }) => (
                        Some((**key).clone()),
                        Some(TableRow::Value((**value).clone())),
                    ),
                    ViewTableSource::Type(ValueType::Set { key, .. }) => {
                        (Some((**key).clone()), None)
                    }
                    ViewTableSource::Type(_) => (None, None),
                    ViewTableSource::View(alias) => (
                        None,
                        reads
                            .iter()
                            .find(|read| read.alias == *alias)
                            .and_then(|read| read.result.clone())
                            .map(TableRow::Record),
                    ),
                };
                TableTyping {
                    name: table.name.clone(),
                    key,
                    row,
                    declared: match &table.source {
                        ViewTableSource::Type(ty) => Some(ty.clone()),
                        ViewTableSource::View(_) => None,
                    },
                }
            })
            .collect();
        let read_typings: Vec<(String, Typing)> = reads
            .iter()
            .map(|read| (read.alias.clone(), read.typing.clone()))
            .collect();
        let typing = Typing {
            types: types.clone(),
            tables,
            result: result.clone(),
            params: view
                .params
                .iter()
                .map(|param| (param.name.clone(), param.ty.clone()))
                .collect(),
            reads: read_typings,
        };
        let plan = ViewPlan {
            view: view.name.clone(),
            viewer: view.viewer.as_ref().map(|viewer| viewer.of.clone()),
            records: types
                .records
                .iter()
                .map(|(alias, record)| {
                    let fields = record
                        .fields
                        .iter()
                        .map(|(name, ty)| PlanColumn {
                            name: name.clone(),
                            ty: ty.to_string(),
                        })
                        .collect();
                    (alias.clone(), fields)
                })
                .collect(),
            reads: reads
                .into_iter()
                .map(|read| ReadView {
                    alias: read.alias,
                    plan: read.plan,
                })
                .collect(),
            body,
        };
        if let Err(defect) = plan.verify() {
            unreachable!("the build made a plan it refuses: {defect}");
        }
        Ok(Planned {
            plan,
            result,
            tuple_object,
            typing,
        })
    }
}

/// The type of a tuple's object in the document of relations `view`.
fn tuple_object_type(view: &ViewModel, types: &TypeScope) -> Option<ValueType> {
    let table = view.tables.first()?;
    let ViewTableSource::Type(ValueType::Set { key, .. }) = &table.source else {
        return None;
    };
    let ValueType::Record { alias } = key.as_ref() else {
        return None;
    };
    types
        .records
        .get(alias)?
        .fields
        .iter()
        .find(|(name, _)| name == "object_id")
        .map(|(_, ty)| ty.clone())
}

/// The path the document asked for is read from: the file its label names,
/// beside `base_dir`, as the import graph's walk names it.
fn entry_identity(document: &str, base_dir: &Path) -> PathBuf {
    let file = Path::new(document)
        .file_name()
        .map_or_else(|| PathBuf::from(document), |name| base_dir.join(name));
    crate::confine::canonicalize(&file).unwrap_or(file)
}
