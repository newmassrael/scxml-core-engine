// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A machine that holds a view (docs/adr/0151, D9): a `sce-static` statechart's
//! `<data id sce:view="Alias">`, the value of the view it imports under `Alias`
//! over the map and set variables its `<sce:bind>` children name.
//!
//! - **The value is a variable** of a record the build derives for it
//!   ([`value_alias`]): `rows`, the first rows of the result in its order, each
//!   the statechart's record of the result's schema, at most the result's bound,
//!   and `total`, the count of them all, an unsigned integer of the width the
//!   plan proves. So every expression reads it, and a saved state and a
//!   snapshot carry it, as they do any record variable.
//! - **Its bindings cover the tables** of the view and of the views it reads,
//!   each once, each with a map or a set variable of the type the view
//!   declares, every record by its document and every enum by its document and
//!   its values ([`ViewIdentity`]); anything else is refused
//!   (`view/binding-mismatch`).
//! - **Nothing else writes it** ([`refuse_assigned`], `view/assigned`).
//! - **A lane keeps it** where it prints the view's circuit, the Rust lane
//!   ([`refuse_unkept`]); every other lane refuses it by name
//!   (`view/backend-unsupported`). A view with a viewer is kept there for each
//!   viewer a host holds, at most `max_viewers` of them ([`max_viewers`]), a
//!   bound with no default that the build gives; its value is no variable of
//!   the machine, and an expression that reads it is refused
//!   (`forge::view::flows`).

use std::path::Path;

use super::plan::{PlanBody, PlanBound, PlanVisibility, ViewPlan};
use super::Typing;
use crate::forge::error::{
    ForgeError, GenerateError, ImportError, Located, SourceLocation, ValidationError,
};
use crate::forge::import_source;
use crate::forge::model::{EventSchemaModel, ForgeDocument, ForgeKind, SceType, ViewerOf};
use crate::forge::standard_host::HostLane;
use crate::forge::value_type::{fits, Bound, ScopedRecord, TypeIdentity, TypeScope, ValueType};
use crate::language::Language;
use crate::model::{ContentBlock, ContentSite, HeldView, SCXMLModel};

/// A record the build derives, by its alias: its schema and its scoped
/// description ([`crate::forge::seam_call::record`]).
type DerivedRecord = (String, EventSchemaModel, ScopedRecord);

/// The field of a view's value that holds its first rows.
pub const ROWS: &str = "rows";

/// The field of a view's value that holds the count of its rows.
pub const TOTAL: &str = "total";

/// The alias of the record the build derives for the value of the view a
/// statechart imports under `view`: `<View>Value`.
pub fn value_alias(view: &str) -> String {
    format!(
        "{}Value",
        crate::letter_case::to_pascal_case(view.to_string())
    )
}

/// A view a machine holds, as the build resolved it against the imports
/// ([`resolve`]): what a lane that keeps it is generated from.
#[derive(Debug, Clone)]
pub struct ResolvedView {
    /// The name of the view's document, which names its unit.
    pub document: String,
    /// The alias of the record derived for its value ([`value_alias`]).
    pub value: String,
    /// The alias the statechart imports the record a row of its result under.
    pub row: String,
    /// Who a viewer of it is, where its value is one per viewer (D6).
    pub viewer: Option<ViewerOf>,
    /// The columns of a row that key the view's rows, in the order the result
    /// names them: what the cursor of a subscription to the value names a row
    /// by (docs/adr/0152, D3).
    pub key: Vec<String>,
    /// Whether the view declares parameters (docs/adr/0194, D1): a value per
    /// binding of them, which no subscription names (D10).
    pub parameters: bool,
    /// How the view is read by pages (docs/adr/0194, D4), which a host asks of
    /// the machine by the values, the seek key and the limit it names (D6);
    /// `None` for a view that declares no page.
    pub page: Option<ResolvedPage>,
    /// The type of a viewer's identity, where it has a viewer: a tuple's
    /// `subject_id` in the first document of relations it or a view it reads
    /// reads ([`viewer_identity`]); `None` where it has none, and where it
    /// reads no relations.
    pub viewer_identity: Option<ValueType>,
    /// Each table of the view and of the views it reads, in the order the
    /// documents declare them, with the variable bound to it.
    pub tables: Vec<BoundTable>,
    /// The view's plan in the reference evaluator's form
    /// ([`super::reference::plan`]), or why it has none: what the machine's
    /// model translates the view from (docs/adr/0151, step 4 of its order).
    pub reference: Result<sce_view_reference::plan::Plan, String>,
}

impl ResolvedView {
    /// Whether the view has one value, which the variable that holds it is: it has
    /// no viewer, whose value is one per viewer kept (docs/adr/0151, D9), and
    /// no parameter, whose value is one per binding (docs/adr/0194, D1).
    pub fn has_one_value(&self) -> bool {
        self.viewer.is_none() && !self.parameters
    }
}

/// How a view a machine holds is read by pages (docs/adr/0194, D4): what a request
/// for one, and the answer to it, are held to where a deployment lists the view
/// `readable:` (D7, [`super::readable`]).
#[derive(Debug, Clone)]
pub struct ResolvedPage {
    /// The record a page is.
    pub record: ScopedRecord,
    /// The record of the seek key a page is read after.
    pub after: ScopedRecord,
    /// The parameters whose values a read supplies, by name, in the order the
    /// view declares them, each of a type written in [`Self::scope`].
    pub parameters: Vec<(String, ValueType)>,
    /// The scope of the view's document.
    pub scope: TypeScope,
}

/// A table of a view a machine holds and the variable bound to it.
#[derive(Debug, Clone)]
pub struct BoundTable {
    /// The aliases from the view held to the view that declares the table,
    /// each a view the one before it reads; none for a table of the view held.
    pub reads: Vec<String>,
    /// The name of the table.
    pub table: String,
    /// The variable of the machine bound to it.
    pub variable: String,
    /// Whether the table is a set, whose rows are its keys.
    pub set: bool,
    /// Who the view that declares the table shows its rows to (D6).
    pub shown: Shown,
}

/// Who a view shows the rows of a table it declares to (D6): what makes the
/// variable bound to it a point where a value leaves the machine, or a
/// filtered table (D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// `public="true"`: every viewer is shown every row, so the variable is a
    /// point where a value leaves the machine.
    Public,
    /// `<sce:visible>`: a viewer is shown the rows its relations let through,
    /// so the variable is a filtered table.
    Filtered,
    /// A table of a document of relations: a filter reads its rows, and no
    /// viewer is shown them.
    Never,
}

/// Read the view each variable of `model` holds from the files beside it in
/// `base_dir`, hold the variable's bindings to its tables, and derive the
/// record of its value into `model.imported_records` and its type scope. Run
/// where the imports resolve, once every record the statechart imports is
/// read, before the document's expressions are judged.
pub fn resolve(
    model: &mut SCXMLModel,
    base_dir: &Path,
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    if model.views.is_empty() {
        return Ok(());
    }
    let scope = crate::forge::value_path::statechart_scope(model);
    let mut derived: Vec<DerivedRecord> = Vec::new();
    let mut resolved = Vec::with_capacity(model.views.len());
    for held in &model.views {
        let (view, record) = resolve_one(model, &scope, held, base_dir, diag_label)?;
        if !derived.iter().any(|(alias, ..)| *alias == record.0) {
            derived.push(record);
        }
        resolved.push(view);
    }
    for (alias, schema, scoped) in derived {
        model.imported_records.insert(alias.clone(), schema);
        model.imported_type_scope.records.insert(alias, scoped);
    }
    for (held, view) in model.views.iter_mut().zip(resolved) {
        held.resolved = Some(view);
    }
    Ok(())
}

/// The refusal of a variable that holds a view, placed at `at`.
fn mismatch(
    held: &HeldView,
    subject: &str,
    reason: String,
    at: Option<&SourceLocation>,
    diag_label: &str,
) -> Located<ForgeError> {
    Located::new(
        ValidationError::ViewBindingMismatch {
            variable: held.id.clone(),
            view: held.view.clone(),
            subject: subject.to_string(),
            reason,
        }
        .into(),
        diag_label,
        at.and_then(|at| at.line),
        at.and_then(|at| at.col),
    )
}

/// One variable's view, resolved, and the record of its value.
fn resolve_one(
    model: &SCXMLModel,
    scope: &TypeScope,
    held: &HeldView,
    base_dir: &Path,
    diag_label: &str,
) -> Result<(ResolvedView, DerivedRecord), Located<ForgeError>> {
    let at_data = held.source_location.as_ref();
    let refused = |subject: &str, reason: String, at: Option<&SourceLocation>| {
        mismatch(held, subject, reason, at, diag_label)
    };
    let import = model
        .forge_imports
        .iter()
        .find(|import| import.alias == held.view)
        .ok_or_else(|| {
            refused(
                &held.view,
                format!("the document imports nothing under '{}'", held.view),
                at_data,
            )
        })?;
    if import.kind != ForgeKind::View {
        return Err(refused(
            &held.view,
            format!(
                "'{}' imports a document of kind {}, which is no view",
                held.view, import.kind
            ),
            at_data,
        ));
    }
    let at_import = |error: ForgeError| Located::new(error, diag_label, import.line, None);
    let import_source::Imported { source, parsed } = import_source::imported(base_dir, import)
        .map_err(|failure| failure.located(|e| at_import(e.into())))?;
    let parsed = parsed.ok_or_else(|| {
        at_import(
            ImportError::NotForge {
                src: import.src.clone(),
            }
            .into(),
        )
    })?;
    let not_a_view = || {
        at_import(
            ImportError::KindMismatch {
                src: import.src.clone(),
                declared: ForgeKind::View.to_string(),
                actual: parsed.document.kind().to_string(),
            }
            .into(),
        )
    };
    let ForgeDocument::View(view) = &parsed.document else {
        return Err(not_a_view());
    };
    let read_dir = source.path.parent().unwrap_or(base_dir).to_path_buf();
    let label = source.label();
    let typed =
        super::typed_plan(&parsed, &read_dir, label.diagnostic_label)?.ok_or_else(not_a_view)?;
    let PlanBody::Query(query) = &typed.plan.body else {
        return Err(refused(
            &held.view,
            format!(
                "the view '{}' is a document of relations, which has no rows to hold",
                view.name
            ),
            at_data,
        ));
    };
    let result = typed.typing.result.as_ref().ok_or_else(|| {
        refused(
            &query.result.record,
            format!(
                "the record of the view's result, '{}', is one the view imports under no alias",
                query.result.record
            ),
            at_data,
        )
    })?;
    // The statechart's own record of the result's schema, which a row the
    // variable holds is.
    let row = scope
        .records
        .iter()
        .find(|(alias, record)| {
            record.identity == result.identity && model.imported_records.contains_key(*alias)
        })
        .map(|(alias, record)| (alias.clone(), record.clone()))
        .ok_or_else(|| {
            refused(
                &result.name,
                format!(
                    "a row of the view is a record of '{}', which the statechart imports under no \
                     alias: a row the variable holds is a record of the statechart's, so import \
                     the schema with <sce:import kind=\"event-schema\">",
                    result.name
                ),
                at_data,
            )
        })?;
    let tables = bind(model, scope, held, &typed.plan, &typed.typing, diag_label)?;
    let page = query
        .page
        .as_ref()
        .map(|page| {
            let record = |alias: &str| {
                typed
                    .typing
                    .types
                    .records
                    .get(alias)
                    .cloned()
                    .ok_or_else(|| {
                        refused(
                            alias,
                            format!(
                                "the view's page names the record '{alias}', which the view \
                                 imports under no alias"
                            ),
                            at_data,
                        )
                    })
            };
            Ok::<_, Located<ForgeError>>(ResolvedPage {
                record: record(&page.record)?,
                after: record(&page.after)?,
                parameters: typed.typing.params.clone(),
                scope: typed.typing.types.clone(),
            })
        })
        .transpose()?;

    let value = value_alias(&held.view);
    if model.imported_records.contains_key(&value) {
        return Err(refused(
            &value,
            format!(
                "the statechart imports a record under '{value}', the name the value of the view \
                 is given: rename the import"
            ),
            at_data,
        ));
    }
    let record = crate::forge::seam_call::record(
        &value,
        format!(
            "view_{}",
            crate::letter_case::to_snake_case(held.view.clone())
        ),
        format!("sce.view.{}", held.view),
        format!("sce:view#{value}"),
        vec![
            (
                ROWS.to_string(),
                ValueType::List {
                    elem: Box::new(ValueType::Record {
                        alias: row.0.clone(),
                    }),
                    max: bound_of(&query.result.bound),
                },
            ),
            (
                TOTAL.to_string(),
                ValueType::Scalar(count_type(query.result.total_bits)),
            ),
        ],
        // The value's own two fields are the build's; a field of a row keeps
        // the mark its schema declares, under the row's own identity.
        &crate::forge::sensitivity::FieldMarks::new(),
        TypeScope {
            records: [(row.0.clone(), row.1)].into_iter().collect(),
            ..TypeScope::default()
        },
    );
    Ok((
        ResolvedView {
            document: view.name.clone(),
            value,
            row: row.0,
            viewer: typed.plan.viewer.clone(),
            key: query.result.key.clone(),
            parameters: !query.parameters.is_empty(),
            page,
            viewer_identity: typed
                .plan
                .viewer
                .as_ref()
                .and_then(|_| viewer_identity(&typed.plan, &typed.typing)),
            tables,
            reference: super::reference::plan(&typed.plan),
        },
        record,
    ))
}

/// The name of the bound of the viewers a machine keeps of one view with a
/// viewer (D8; docs/adr/0152, D8).
pub const MAX_VIEWERS: &str = "max_viewers";

/// The most viewers a machine keeps of one view with a viewer, as the build
/// gives it (`--limit max_viewers=N`), or `None` where it gives none: the
/// bound has no default, a deployment writes it (D8).
pub fn max_viewers() -> Option<u32> {
    match crate::limits::resolve(MAX_VIEWERS, 0) {
        0 => None,
        given => Some(given),
    }
}

/// The viewers a machine keeps of one view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeptViewers {
    /// The most kept at once (D8).
    pub max: u32,
    /// How long one that reads the view's pages is kept past its last read, in
    /// milliseconds (docs/adr/0194, D7); `None` where the machine's host answers
    /// no request for one.
    pub read_hold_ms: Option<u64>,
}

/// The viewers `model`'s machine keeps of the view its variable `id` holds: as the
/// deployment writes them where it lets clients read the view by pages
/// (docs/adr/0194, D7), and otherwise as the build gives them ([`max_viewers`]).
/// `None` where neither says how many.
pub fn kept_viewers(model: &SCXMLModel, id: &str) -> Option<KeptViewers> {
    model
        .readable
        .iter()
        .filter(|readable| readable.value == id)
        .find_map(|readable| readable.viewer.as_ref())
        .map(|viewer| KeptViewers {
            max: viewer.max_viewers,
            read_hold_ms: Some(viewer.read_hold_ms),
        })
        .or_else(|| {
            max_viewers().map(|max| KeptViewers {
                max,
                read_hold_ms: None,
            })
        })
}

/// The type of a viewer's identity of the view `plan`: a tuple's `subject_id`
/// in the first document of relations it, or a view it reads, reads (D5).
fn viewer_identity(plan: &ViewPlan, typing: &Typing) -> Option<ValueType> {
    plan.reads.iter().find_map(|read| {
        let read_typing = typing
            .reads
            .iter()
            .find(|(alias, _)| *alias == read.alias)
            .map(|(_, typing)| typing)?;
        match &read.plan.body {
            PlanBody::Relations(relations) => read_typing
                .types
                .records
                .get(&relations.tuples.record)?
                .fields
                .iter()
                .find(|(name, _)| name == "subject_id")
                .map(|(_, ty)| ty.clone()),
            PlanBody::Query(_) => viewer_identity(&read.plan, read_typing),
        }
    })
}

/// The bound a plan names, as a type states it.
fn bound_of(bound: &PlanBound) -> Bound {
    match &bound.name {
        Some(name) => Bound::named(name, bound.max),
        None => Bound::of(bound.max),
    }
}

/// The unsigned integer of `bits` bits a view's `total` is held in (D2).
fn count_type(bits: u8) -> SceType {
    match bits {
        8 => SceType::Uint8,
        16 => SceType::Uint16,
        32 => SceType::Uint32,
        _ => SceType::Uint64,
    }
}

/// A table of a type of a view: the aliases that lead to the view that
/// declares it, its name, its declared type, and the scope that view names its
/// types in.
struct Declared<'t> {
    reads: Vec<String>,
    name: &'t str,
    ty: &'t ValueType,
    scope: &'t TypeScope,
}

/// Each table of the view `typing` types and of the views it reads, at any
/// depth; a table of another view's rows is that view's, and no table here.
fn tables_of<'t>(typing: &'t Typing, reads: &[String], out: &mut Vec<Declared<'t>>) {
    for table in &typing.tables {
        if let Some(ty) = &table.declared {
            out.push(Declared {
                reads: reads.to_vec(),
                name: &table.name,
                ty,
                scope: &typing.types,
            });
        }
    }
    for (alias, read) in &typing.reads {
        let mut path = reads.to_vec();
        path.push(alias.clone());
        tables_of(read, &path, out);
    }
}

/// Who the view `reads` leads to from `plan` shows the rows of its table `table`
/// to. A table the plans do not hold, which a table `tables_of` found always
/// is, would be read as filtered, the label that refuses the most.
fn shown_in(plan: &ViewPlan, reads: &[String], table: &str) -> Shown {
    let mut plan = plan;
    for alias in reads {
        match plan.reads.iter().find(|read| read.alias == *alias) {
            Some(read) => plan = &read.plan,
            None => return Shown::Filtered,
        }
    }
    match &plan.body {
        PlanBody::Query(query) => match query.tables.iter().find(|t| t.name == table) {
            Some(declared) => match declared.visibility {
                PlanVisibility::Public => Shown::Public,
                // A table of another view's rows has no declared type, so no
                // variable is bound to one passed on.
                PlanVisibility::Relation { .. } | PlanVisibility::PassedOn { .. } => {
                    Shown::Filtered
                }
            },
            None => Shown::Filtered,
        },
        PlanBody::Relations(_) => Shown::Never,
    }
}

/// How a table is named in a refusal: by itself, or with the path of the view
/// that declares it.
fn table_named(reads: &[String], table: &str) -> String {
    if reads.is_empty() {
        format!("the table '{table}' of the view")
    } else {
        format!("the table '{table}' of the view '{}'", reads.join("."))
    }
}

/// The variable `held`'s bindings, each held to a table of the view `plan`
/// plans and `typing` types, every table bound once.
fn bind(
    model: &SCXMLModel,
    scope: &TypeScope,
    held: &HeldView,
    plan: &ViewPlan,
    typing: &Typing,
    diag_label: &str,
) -> Result<Vec<BoundTable>, Located<ForgeError>> {
    let mut tables = Vec::new();
    tables_of(typing, &[], &mut tables);
    let mut bound: Vec<Option<BoundTable>> = vec![None; tables.len()];
    for binding in &held.bindings {
        let at = binding
            .source_location
            .as_ref()
            .or(held.source_location.as_ref());
        let refused =
            |subject: &str, reason: String| mismatch(held, subject, reason, at, diag_label);
        let reads: Vec<String> = binding
            .view
            .as_deref()
            .map(|path| {
                path.split('.')
                    .map(|alias| alias.trim().to_string())
                    .collect()
            })
            .unwrap_or_default();
        let named = table_named(&reads, binding.table.trim());
        if let Some(stream) = &binding.follows {
            return Err(refused(
                binding.table.trim(),
                format!(
                    "{named} follows '{stream}': a binding follows the stream its relations are \
                     folded from for a filter of a viewer, and this view has none to filter"
                ),
            ));
        }
        let Some(at_table) = tables
            .iter()
            .position(|table| table.reads == reads && table.name == binding.table.trim())
        else {
            return Err(refused(
                binding.table.trim(),
                format!("{named} is declared by no view the variable holds or reads"),
            ));
        };
        if bound[at_table].is_some() {
            return Err(refused(
                binding.table.trim(),
                format!("{named} is bound twice"),
            ));
        }
        let Declared {
            name,
            ty: declared,
            scope: view_scope,
            ..
        } = &tables[at_table];
        let variable = binding.expr.trim();
        let held_type = model
            .variables
            .iter()
            .find(|var| var.id == variable)
            .and_then(|var| var.value_type.clone())
            .and_then(|ty| ty.bounded().ok());
        let Some(held_type) = held_type else {
            return Err(refused(
                variable,
                format!("{named} is bound to '{variable}', which is no variable of a stated type"),
            ));
        };
        let identity = ViewIdentity {
            machine: scope,
            view: view_scope,
        };
        let same = fits(&held_type, declared, &identity).is_ok()
            && fits(
                declared,
                &held_type,
                &ViewIdentity {
                    machine: view_scope,
                    view: scope,
                },
            )
            .is_ok();
        if !same {
            return Err(refused(
                variable,
                format!(
                    "{named} is of `{declared}`, and '{variable}' is of `{held_type}`: a table is \
                     bound to a variable of its type, every record and enum one document and \
                     every bound one number"
                ),
            ));
        }
        let shown = shown_in(plan, &reads, name);
        bound[at_table] = Some(BoundTable {
            reads,
            table: name.to_string(),
            variable: variable.to_string(),
            set: matches!(declared, ValueType::Set { .. }),
            shown,
        });
    }
    tables
        .iter()
        .zip(bound)
        .map(|(table, bound)| {
            bound.ok_or_else(|| {
                mismatch(
                    held,
                    table.name,
                    format!(
                        "{} is bound to no variable",
                        table_named(&table.reads, table.name)
                    ),
                    held.source_location.as_ref(),
                    diag_label,
                )
            })
        })
        .collect()
}

/// Whether a type a machine's variable is written in (`machine`'s aliases) is
/// one the view declares (`view`'s aliases), as [`fits`] asks: a record, a
/// union and a member of an inductive document by the document it is, and an
/// enum by its document's name and its values, since a lane names an enum's
/// type by its document and a view and a machine name one type.
pub(super) struct ViewIdentity<'s> {
    pub(super) machine: &'s TypeScope,
    pub(super) view: &'s TypeScope,
}

impl ViewIdentity<'_> {
    fn names(&self) -> crate::forge::static_datamodel::ScopedNames<'_> {
        crate::forge::static_datamodel::ScopedNames {
            from: Some(self.machine),
            to: Some(self.view),
        }
    }
}

impl TypeIdentity for ViewIdentity<'_> {
    fn same_record(&self, from: &str, to: &str) -> bool {
        self.names().same_record(from, to)
    }
    fn same_enum(&self, from: &str, to: &str) -> bool {
        let named = matches!(
            (self.machine.enums.get(from), self.view.enums.get(to)),
            (Some(a), Some(b)) if a.name == b.name
        );
        named && self.names().same_enum(from, to)
    }
    fn same_union(&self, from: &str, to: &str) -> bool {
        self.names().same_union(from, to)
    }
    fn same_member(&self, from: &str, to: &str) -> bool {
        self.names().same_member(from, to)
    }
}

/// Refuse a statement of `model` that writes a variable that holds a view, or
/// a place inside one, wherever it stands (`view/assigned`): its value is the
/// query of the tables it binds.
pub fn refuse_assigned(model: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    let held: Vec<&crate::model::Variable> = model
        .variables
        .iter()
        .filter(|var| model.views.iter().any(|view| view.id == var.id))
        .collect();
    if held.is_empty() {
        return Ok(());
    }
    for block in model.content_blocks_in_document_order() {
        let site = site_named(&block);
        crate::forge::journal::unwritten(block.actions(), &held, &site, diag_label, |write| {
            ValidationError::ViewAssigned {
                element: write.element,
                attr: write.attr,
                location: write.location,
                value: write.value,
                site: write.site,
            }
        })?;
    }
    Ok(())
}

/// Where the content `block` stands, as a refusal of a statement in it names
/// the place: the transition of a state on its event, a transition that takes
/// none, an `<onentry>`, an `<onexit>`, an initial transition, or a history's
/// default transition.
pub(crate) fn site_named(block: &ContentBlock<'_>) -> String {
    let state = block.state;
    match (block.site, block.transition()) {
        (ContentSite::Transition(_), Some(transition)) if !transition.event.trim().is_empty() => {
            format!(
                "the transition of state '{state}' on '{}'",
                transition.event.trim()
            )
        }
        (ContentSite::Transition(_), _) => {
            format!("a transition of state '{state}' that takes no event")
        }
        (ContentSite::Entry(_), _) => format!("the <onentry> of state '{state}'"),
        (ContentSite::Exit(_), _) => format!("the <onexit> of state '{state}'"),
        (ContentSite::Initial, _) => format!("the initial transition of state '{state}'"),
        (ContentSite::HistoryDefault(history), _) => {
            format!("the default transition of <history> '{history}' of state '{state}'")
        }
    }
}

/// Refuse `model` on `lane` where it holds a view the lane does not keep: a
/// view with a viewer on every lane, whose value is published to each viewer
/// kept (D9) and whose viewers are persons (docs/adr/0116); a view on any lane
/// but Rust's, the one that prints a view's circuit (D11); and a view the build
/// did not resolve, read without its imports.
pub fn refuse_unkept(model: &SCXMLModel, lane: HostLane) -> Result<(), GenerateError> {
    model
        .views
        .iter()
        .try_for_each(|held| unkept(model, held, lane))
}

/// Why `lane` does not keep the view `held` holds, if it does not.
fn unkept(model: &SCXMLModel, held: &HeldView, lane: HostLane) -> Result<(), GenerateError> {
    let construct = format!("<data id=\"{}\" sce:view=\"{}\">", held.id, held.view);
    let Some(view) = &held.resolved else {
        return Err(GenerateError::unsupported_at(
            format!(
                "{construct}: the view was not resolved, so the build has no description of its \
                 tables: read the document with its imports (docs/adr/0151, D9)"
            ),
            held.source_location.clone(),
        ));
    };
    if lane != HostLane::Generated(Language::Rust) {
        return Err(GenerateError::ViewBackendUnsupported {
            view: view.document.clone(),
            language: lane.wire_name().to_string(),
        });
    }
    if view.viewer.is_none() {
        return Ok(());
    }
    // D8 and D9: the value is one per viewer a host holds, named by its
    // identity, at most `max_viewers` of them.
    let why = if view.viewer_identity.is_none() {
        format!(
            "the view '{}' has a viewer and reads no document of relations, whose tuples' \
             subject is of the type a viewer's identity is (docs/adr/0151, D5 and D9)",
            view.document
        )
    } else if kept_viewers(model, &held.id).is_none() {
        format!(
            "the view '{}' has a viewer, and a machine keeps at most `{MAX_VIEWERS}` of them, \
             a bound with no default that the build gives (`--limit {MAX_VIEWERS}=N`; \
             docs/adr/0151, D8) or the deployment writes where it lists the view `readable:` \
             (docs/adr/0194, D7)",
            view.document
        )
    } else {
        return Ok(());
    };
    Err(GenerateError::unsupported_at(
        format!("{construct}: {why}"),
        held.source_location.clone(),
    ))
}
