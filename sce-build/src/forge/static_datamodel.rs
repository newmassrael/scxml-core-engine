// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The static data model's expressions, judged (docs/SCE_ACCEPTED_SUBSET.md
// §2.15).
//
// Under `datamodel="sce-static"` every expression is written in the forge
// expression language against a closed scope — the declared variables, the
// triggering event's typed payload, each record variable's fields, the
// imported enums, `In()` — gathered by [`crate::forge::type_ctx::StaticScope`]. This pass judges each one
// where it lands: a `<data>` initialiser and an `<assign>` against the
// variable's type, a condition as `bool`, a logged or sent value as whatever
// it is. A refusal is placed at the expression's own range.
//
// An expression attribute the model has no typed form for is refused rather
// than passed on: every backend's templates read one as script-engine text,
// so admitting it would evaluate part of a document in a language it never
// declared — the failure the `datamodel` attribute exists to prevent.

use crate::forge::error::{ForgeError, Located};
use crate::forge::expr::{judge_into, Expected};
use crate::forge::expression_site::ExpressionSite;
use crate::forge::narrowing;
use crate::forge::type_ctx::{StaticEnum, StaticScope};
use crate::forge::types::{InferredType, TypeCtx};
use crate::model::{Action, Datamodel, DoneDataParam, Invoke, Param, SCXMLModel, Variable};
use crate::scxml_semantic::ScxmlSemanticError;

mod decimal;
mod graph;
mod json_object;
mod origin_stores;
mod page_call;

pub use origin_stores::{origin_stores, OriginStore};

/// `ctx` with `facts` the subjects proven present where an expression of it is
/// read (docs/adr/0055): `ctx` itself when they are the ones it holds, so a
/// document that tests no optional value judges in the context it was given.
/// The lowering reads expressions in the same contexts
/// ([`crate::forge::static_lowering`]).
pub(crate) fn proving<'r, 'c>(
    ctx: &'r TypeCtx<'c>,
    facts: &narrowing::Facts,
) -> std::borrow::Cow<'r, TypeCtx<'c>> {
    if ctx.proven == *facts {
        std::borrow::Cow::Borrowed(ctx)
    } else {
        std::borrow::Cow::Owned(ctx.proving(facts.clone()))
    }
}

/// A `<param>` whose value crosses as data — a `<send>`'s, a host-run
/// `<invoke>`'s, a `<donedata>`'s — as the judge and the lowering both read
/// it, so the three elements are held to one rule and lowered by one routine.
///
/// A `location` names a variable, and reading one is reading it as an
/// expression: `written` is whichever of the two the param has.
pub struct WireParam<'a> {
    pub name: &'a str,
    /// A string literal is folded at build time and crosses as written.
    pub is_static_literal: bool,
    /// The expression, or the location read as one; empty when the param has
    /// neither, which is a run-time error of its own.
    pub written: &'a str,
    pub spelling: Option<&'a crate::attribute_spelling::AttributeSpelling>,
    pub source_location: Option<&'a crate::forge::error::SourceLocation>,
    /// The `<content expr>` whose record holds this pair as a field, as written;
    /// `None` for a pair written as a `<param>` or a `namelist` name. What a
    /// refusal of it names ([`Self::construct`]).
    pub within: Option<&'a str>,
}

impl<'a> WireParam<'a> {
    /// A pair a `<send>`, a host-run `<invoke>` or a Mesh request carries, read
    /// as the element it was written in ([`Param::origin`]): its own `<param>`,
    /// a name of the `namelist` placed at its word of the attribute, or a field
    /// of the record the `<content expr>` names ([`Action::payload_pairs`]),
    /// placed at that attribute. The same before the pairs are folded into the
    /// element's params and after.
    pub(crate) fn of_param(param: &'a Param) -> Self {
        match &param.origin {
            crate::model::PairOrigin::Param => Self::of_written_param(param),
            crate::model::PairOrigin::Namelist => {
                Self::of_namelist_name(&param.name, param.name_spelling.as_ref(), None)
            }
            crate::model::PairOrigin::Content { expr, spelling } => {
                Self::of_content_field(&param.name, &param.expr, expr.trim(), spelling.as_ref())
            }
        }
    }

    /// A `<param>` the element writes, its value the expression or the location.
    fn of_written_param(param: &'a Param) -> Self {
        let (written, spelling) = if param.expr.trim().is_empty() {
            (param.location.as_str(), param.location_spelling.as_ref())
        } else {
            (param.expr.as_str(), param.expr_spelling.as_ref())
        };
        Self {
            name: &param.name,
            is_static_literal: param.is_static_literal,
            written,
            spelling,
            source_location: param.source_location.as_ref(),
            within: None,
        }
    }

    /// The field `name` of the record the `<content expr>` `content` names, read
    /// as `written` (`content.name`): the `<param>` it abbreviates, held to the
    /// rule one is, and placed at the attribute the content is written in.
    pub(crate) fn of_content_field(
        name: &'a str,
        written: &'a str,
        content: &'a str,
        spelling: Option<&'a crate::attribute_spelling::AttributeSpelling>,
    ) -> Self {
        Self {
            name,
            is_static_literal: false,
            written,
            spelling,
            source_location: None,
            within: Some(content),
        }
    }

    /// The element a refusal of this pair names, `element` the one it is
    /// carried by: the `<param>` written, or the `<content expr>` whose record
    /// holds it as a field.
    pub(crate) fn construct(&self, element: &str) -> String {
        match self.within {
            Some(content) => format!(
                "<content expr=\"{content}\"> of {element}, its field `{}`",
                self.name
            ),
            None => format!("<param name=\"{}\"> of {element}", self.name),
        }
    }

    /// What a refusal of this pair's value names where the element it is
    /// carried by is not named (a lowering's): the `<param>` written and its
    /// value, the `<content expr>` whose record holds it as a field, or the
    /// `<content expr>` that is the one value the event carries, with its value.
    pub(crate) fn described(&self) -> String {
        match self.within {
            Some(content) => format!("<content expr=\"{content}\">, its field `{}`", self.name),
            None if self.name.is_empty() => format!("<content expr> `{}`", self.written),
            None => format!("<param name=\"{}\"> `{}`", self.name, self.written),
        }
    }

    /// Where a refusal of this pair is placed (SCE_ERROR_CONTRACT.md §2.2): the
    /// element's own position where the model records one, and otherwise the
    /// attribute its value is written in, a `namelist`'s word or a `<content
    /// expr>`. The row and the column are what a refusal is placed by
    /// ([`crate::model::SCXMLModel::locate`]), which labels it with the
    /// document's own file, so none is named here.
    pub fn location(&self) -> Option<crate::forge::error::SourceLocation> {
        self.source_location.cloned().or_else(|| {
            self.spelling
                .map(|spelling| crate::forge::error::SourceLocation {
                    file: String::new(),
                    line: Some(spelling.row()),
                    col: Some(spelling.col()),
                })
        })
    }

    /// A name of a `namelist`, of a `<send>` or of an `<invoke>` a host runs:
    /// the variable it names, read as the expression it is. The model records
    /// no position for a name, so a refusal is placed at the attribute when
    /// the element records one (`spelling`), and at the element when it does
    /// not (`at`).
    pub(crate) fn of_namelist_name(
        name: &'a str,
        spelling: Option<&'a crate::attribute_spelling::AttributeSpelling>,
        at: Option<&'a crate::forge::error::SourceLocation>,
    ) -> Self {
        Self {
            name,
            is_static_literal: false,
            written: name,
            spelling,
            source_location: at,
            within: None,
        }
    }

    /// The `<content expr>` of a `<send>` that names a single value: the one
    /// value the event carries, read as a `<param>` of no name is, so it is held
    /// to the rule a param's value is. The attribute it is written in places a
    /// refusal.
    pub(crate) fn of_content(
        written: &'a str,
        spelling: Option<&'a crate::attribute_spelling::AttributeSpelling>,
    ) -> Self {
        Self {
            name: "",
            is_static_literal: false,
            written,
            spelling,
            source_location: None,
            within: None,
        }
    }

    /// A pair a `<donedata>` hands the done event
    /// ([`crate::model::DoneData::payload_pairs`]), read as [`Self::of_param`]
    /// reads a `<send>`'s: its own `<param>`, or a field of the record the
    /// `<content expr>` names, placed at that attribute.
    ///
    /// §scxml-5.7 admits exactly one of `expr` and `location` on a donedata
    /// `<param>`; an `expr` that is empty is no expression, and falls to the
    /// `location` the same way [`Self::of_param`] does.
    pub fn of_done_param(param: &'a DoneDataParam) -> Self {
        if let crate::model::PairOrigin::Content { expr, spelling } = &param.origin {
            return Self::of_content_field(
                &param.name,
                param.expr.as_deref().unwrap_or_default(),
                expr.trim(),
                spelling.as_ref(),
            );
        }
        let (written, spelling) = match (&param.expr, &param.location) {
            (Some(expr), _) if !expr.trim().is_empty() => {
                (expr.as_str(), param.expr_spelling.as_ref())
            }
            (_, Some(location)) => (location.as_str(), param.location_spelling.as_ref()),
            _ => ("", None),
        };
        Self {
            name: &param.name,
            is_static_literal: false,
            written,
            spelling,
            source_location: param.source_location.as_ref(),
            within: None,
        }
    }
}

/// A `<content expr>` as the judge reads it: where it is written, and what may
/// be named by it there.
#[derive(Clone, Copy)]
struct ContentExpr<'a> {
    /// The element it is written in (`<send>`, `<donedata>`), which a refusal
    /// names.
    element: &'a str,
    /// The expression, as written.
    written: &'a str,
    spelling: Option<&'a crate::attribute_spelling::AttributeSpelling>,
    /// How the element carries the value ([`Carrier`]).
    carrier: Carrier,
    /// The event whose data the content is, where the element names one: a
    /// `<send event>`'s. `None` for a `<donedata>`, and for a send whose event an
    /// expression computes.
    event: Option<&'a str>,
}

/// The record a `<content expr>` names whole, which the element carries as the
/// pairs of its fields ([`crate::model::Action::payload_pairs`]).
pub struct ContentRecord {
    /// The ids of the record's fields, in the order its schema declares them.
    pub fields: Vec<String>,
    /// The place that holds the record, typed; `None` for the item of a
    /// `<foreach>` over a list of records, which the scope types by its schema.
    pub(crate) place: Option<crate::forge::value_path::Place>,
}

/// The record the `<content expr>` `written` names, as the judge and the
/// lowering both read it, so the pairs a send carries are one list for both: a
/// place that holds a record (docs/adr/0086, section 5.2, amended 2026-12-03) —
/// a record variable, a field of one, the payload of the event the transition is
/// on (`_event.data`) or a record within it — typed through `ctx`, whose
/// records `base` declares; or the item of a `<foreach>` over a list of records
/// (`loop_records`, each item with the alias of the schema `schemas` holds it
/// by). `None` for an expression that names no record.
pub fn content_record_of(
    ctx: &TypeCtx<'_>,
    base: &crate::forge::value_type::TypeScope,
    loop_records: &[(String, String)],
    schemas: &std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    written: &str,
) -> Option<ContentRecord> {
    let written = written.trim();
    if let Some(place) =
        crate::forge::expr::written_place(written).and_then(|path| ctx.value_of(&path))
    {
        let crate::forge::value_type::ValueType::Record { alias } = &place.ty else {
            return None;
        };
        let record = crate::forge::value_path::scope_at(base, &place.scope)?
            .records
            .get(alias)?;
        let fields = record.fields.iter().map(|(id, _)| id.clone()).collect();
        return Some(ContentRecord {
            fields,
            place: Some(place),
        });
    }
    let (_, alias) = loop_records.iter().find(|(item, _)| item == written)?;
    let schema = schemas.get(alias)?;
    Some(ContentRecord {
        fields: schema.fields.iter().map(|f| f.id.clone()).collect(),
        place: None,
    })
}

/// The most bytes of the id a machine generates for a `<send idlocation>`:
/// `_auto_send_` and the twenty digits of the largest `u64` count. The number
/// every runtime's `AUTO_SEND_ID_MAX_LEN` states
/// (`backends/rust/runtime/src/helpers/unique_id_generator.rs`), which a test
/// holds this one to.
pub const AUTO_SEND_ID_MAX_BYTES: u32 = 31;

/// The standard enum an `<sce:put>` writes its outcome as (docs/adr/0108, D4),
/// by the identity every reader of a document names it with
/// ([`crate::forge::stdlib::identity`]): `inserted`, `replaced` or `full`.
pub const PUT_OUTCOME_DOCUMENT: &str = "sce:std/collection/put_outcome.scxml";

/// The standard enum an `<sce:remove>` writes its outcome as (docs/adr/0108,
/// D4): `removed` or `absent`.
pub const REMOVE_OUTCOME_DOCUMENT: &str = "sce:std/collection/remove_outcome.scxml";

/// The standard enum an `<sce:append>` writes its outcome as (docs/adr/0157,
/// D4): `appended`, `full`, `dropped` or `evicted`.
pub const APPEND_OUTCOME_DOCUMENT: &str = "sce:std/collection/append_outcome.scxml";

/// Why a statement whose text no expression states is refused `location`, a place
/// of `ty`, a regular expression supplied at run time (docs/adr/0149, D3).
fn regexp_written_unchecked(location: &str, ty: &impl std::fmt::Display) -> String {
    format!(
        "`{location}` is a `{ty}`, which holds only a regular expression: the text written here is \
         held to no check, so write it to a string and give `{location}` the `regexp(t)` of that \
         text by an <assign> (docs/adr/0149, D3)"
    )
}

/// Why an `idlocation` that names no string variable the document declares is
/// refused, a `<send>`'s or an `<invoke>`'s.
const IDLOCATION_NAMES_A_STRING_VARIABLE: &str =
    "an idlocation names a string variable the document declares: the id is a string, and \
     the place it is written to is one variable, not a record's field, a list's element or \
     what a <foreach> binds";

/// The most bytes of the id a start of the child session the `<invoke>`
/// `invoke_id` of state `state` starts is started under: `<state>.<start>.<id>`
/// (docs/adr/0045), the start a `u64` count of up to twenty digits.
pub fn invoke_id_max_bytes(state: &str, invoke_id: &str) -> u32 {
    let start_digits = u64::MAX.to_string().len();
    u32::try_from(state.len() + 1 + start_digits + 1 + invoke_id.len()).unwrap_or(u32::MAX)
}

/// Judge every expression of a `sce-static` document; a document under any
/// other data model is not this pass's to judge.
///
/// `enums` are the document's imported enums
/// ([`StaticEnum::from_imports`]); empty for a document read with no
/// directory to resolve its imports against.
pub fn check(
    model: &SCXMLModel,
    enums: &[StaticEnum],
    diag_label: &str,
) -> Result<(), Located<ForgeError>> {
    judged(model, enums, diag_label, None)
}

/// [`check`], and what `watch`, when it is given, keeps of the document on the way
/// ([`origin_stores()`]).
fn judged(
    model: &SCXMLModel,
    enums: &[StaticEnum],
    diag_label: &str,
    watch: Option<&origin_stores::Watch>,
) -> Result<(), Located<ForgeError>> {
    let Some(scope) = StaticScope::of(model) else {
        return Ok(());
    };
    // docs/adr/0114, D1: a value held to the journal's facts is written only
    // where a fact is applied.
    crate::forge::journal::refuse_journal_values_written_elsewhere(model, diag_label)?;
    // docs/adr/0151, D9: a variable that holds a view is written by no
    // statement.
    crate::forge::view::held::refuse_assigned(model, diag_label)?;
    // docs/adr/0116, D3: the record the document reads a person as takes its
    // fields from the fixed list, each of its type.
    crate::forge::principal::check_declaration(model, diag_label)?;
    let held_enums = model.held_enums();
    // The schemas read one entry per field: every use of one that holds a
    // composition was refused where the document was parsed
    // ([`crate::forge::event_schema_check::check_composed_uses`]), but a
    // variable of the record itself, which is judged from the imports
    // ([`Judge::composed_record`]).
    let records = model.entry_records();
    let event_schemas = model.entry_event_schemas();
    let received = model.received_events();
    let judge = Judge {
        scope: &scope,
        enums,
        held_enums: &held_enums,
        schemas: &records,
        loop_records: Default::default(),
        loop_names: Default::default(),
        enum_vars: enum_variables(&scope, &model.imported_records),
        loop_enum_paths: Default::default(),
        payload_enum_paths: Default::default(),
        payload_schema: Default::default(),
        payload_place: Default::default(),
        payload_declared: Default::default(),
        diag_label,
        document: &model.name,
        views: &model.views,
        read: Default::default(),
        whole_state_call_ok: Default::default(),
        whole_text_call_ok: Default::default(),
        in_place_call_ok: Default::default(),
        walked_maps: Default::default(),
        walk_state: Default::default(),
        receivers: Receivers::of(model, &held_enums, &event_schemas),
        lift_schemas: &model.imported_records,
        type_scope: crate::forge::value_path::statechart_scope(model),
        text_templates: &model.imported_text_templates,
        text_codecs: &model.imported_text_codecs,
        link_kinds: &model.link_kinds,
        enum_documents: &model.enum_documents.by_alias,
        marks: crate::forge::sensitivity::Marks::of_statechart(model),
        codec_aliases: model
            .forge_imports
            .iter()
            .filter(|import| import.kind == crate::forge::model::ForgeKind::Codec)
            .map(|import| import.alias.clone())
            .collect(),
        graphs: Default::default(),
        watch,
    };
    // Every record variable's fields, readable everywhere; a transition adds
    // its payload to these.
    let record_paths = scope.paths(None);
    let plain = judge.ctx(&record_paths);

    for var in &scope.variables {
        // An input has no initial value of the document's to judge
        // (docs/adr/0172, D1): its type was held to the ones the host hands by
        // value where it was parsed, and it is read as a value of that type.
        if var.is_input() {
            continue;
        }
        // Nor has an open value (docs/adr/0206, D1): its opener gives it, and
        // its type and range were held to its rules where it was parsed.
        if var.from_open {
            continue;
        }
        // A variable's initial value is computed while the machine is being
        // built, before any turn opens, so it reads neither an input nor the
        // turn's instant (docs/adr/0172, D2 and D3).
        judge.start_reads_no_turn_sample(var)?;
        // A map or a set (docs/adr/0108) starts empty and takes no value where
        // it is declared: its type is judged, and its reads, statements and
        // loop where each is written.
        if let Some(ty) = var.value_type.as_ref() {
            if judge.map_variable(var, ty, &records)? && !var.from_deployment {
                continue;
            }
        }
        // A value the deployment supplies has no initial value of the
        // document's to judge (docs/adr/0109, D12): its type is judged as the
        // one its reader reads, which a map or a set, its key judged above,
        // has none of.
        if var.from_deployment {
            judge.deployment_value(var)?;
            continue;
        }
        if let Some(alias) = var
            .value_type
            .as_ref()
            .and_then(crate::forge::model::AlgorithmValueType::record_alias)
        {
            judge.record(&plain, var, alias, &records)?;
            continue;
        }
        if let Some(alias) = var
            .value_type
            .as_ref()
            .and_then(crate::forge::model::AlgorithmValueType::optional_elem)
            .and_then(crate::forge::model::AlgorithmValueType::record_alias)
        {
            judge.optional_record(&plain, var, alias, &records)?;
            continue;
        }
        // A union is built at its declaration, or starts absent (docs/adr/0092,
        // amendment of 2026-11-07).
        match var.value_type.as_ref() {
            Some(crate::forge::model::AlgorithmValueType::Union { alias }) => {
                judge.union_variable(&plain, var, alias, &records)?;
                continue;
            }
            Some(ty)
                if matches!(
                    ty.optional_elem(),
                    Some(crate::forge::model::AlgorithmValueType::Union { .. })
                ) =>
            {
                judge.optional_union_variable(&plain, var)?;
                continue;
            }
            // Nothing in a document writes a JSON object of no schema, so a
            // variable of one starts absent (docs/adr/0163, "Amendment
            // (2026-12-25)", A1).
            Some(ty) if ty.json_object().is_some() => {
                judge.json_object_variable(&plain, var)?;
                continue;
            }
            _ => {}
        }
        if let Some(alias) = judge.enum_vars.get(&var.id) {
            judge.enum_variable(
                &plain,
                var,
                alias,
                &model.imported_enums,
                EnumHolding::Present,
            )?;
            continue;
        }
        if let Some(alias) = judge.optional_enum_of(&plain, &var.id) {
            judge.enum_variable(
                &plain,
                var,
                &alias,
                &model.imported_enums,
                EnumHolding::Optional,
            )?;
            continue;
        }
        if let Some(alias) = var
            .value_type
            .as_ref()
            .and_then(crate::forge::model::AlgorithmValueType::list_elem)
            .and_then(crate::forge::model::AlgorithmValueType::record_alias)
        {
            // A list starts empty, so it names no variant of an enum field of its
            // records, and holds one the document does not import (docs/adr/0054);
            // the enum it holds is closed all the same.
            if let Some(schema) = records.get(alias) {
                judge.schema_enums_closed(var, alias, schema)?;
                judge.schema_strings_bounded(var, alias, schema)?;
            }
        }
        if var.expr.trim().is_empty() {
            continue;
        }
        let slot = variable_type(var);
        judge.expr(
            &plain,
            &var.expr,
            var.expr_spelling.as_ref(),
            Expected::Slot(slot),
        )?;
        judge.string_start(var)?;
    }
    // docs/adr/0165, D1: each graph is judged once, in the scope of the
    // variables, before any statement that names it.
    judge.judge_graphs(&plain, model)?;
    judge.actions(&plain, &model.global_scripts, "")?;

    let blocks = model.content_blocks();
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by_key(|s| s.document_order);
    for state in states {
        *judge.walk_state.borrow_mut() = state.id.clone();
        // The state's eventless content, which no event's payload is in scope
        // of: its `<onentry>`s, `<onexit>`s, `<initial>` and the default
        // transition of each `<history>` it holds.
        for block in blocks
            .iter()
            .filter(|block| block.state == state.id && block.site.is_eventless())
        {
            judge.actions(&plain, block.actions(), &state.id)?;
        }
        for transition in &state.transitions {
            // The payload is the triggering event's, so each transition
            // judges against its own: the event it names, or the message a
            // receive branch of a test component takes.
            let trigger = transition.payload_event(&received);
            let schema = event_schemas.get(trigger);
            // `_event.data` is a record of the schema whole, whatever its
            // fields hold, and is read at any depth (docs/adr/0086, section 6).
            let whole = model.imported_event_schemas.get(trigger);
            let paths = scope.event_data(Some(trigger));
            let ctx = judge.ctx(&paths);
            // An enum field of the payload is a value of the enum the schema
            // names, as a record's field is, and the payload taken whole is a
            // record of its schema.
            judge.open_payload(
                schema,
                whole,
                paths
                    .iter()
                    .find(|(name, _)| name == crate::forge::event_schema_check::EVENT_DATA_PATH)
                    .map(|(_, place)| place),
            );
            if !transition.cond.trim().is_empty()
                && !transition.is_cpp_condition
                && !transition.is_kt_condition
            {
                judge.expr(
                    &ctx,
                    &transition.cond,
                    transition.cond_spelling.as_ref(),
                    Expected::Slot(InferredType::Bool),
                )?;
            }
            // A test of a field of the payload in the `cond` proves it in the
            // transition's content, which reads the same payload; a test of a
            // variable proves nothing there (docs/adr/0055, section 3).
            let guarded = if transition.is_cpp_condition || transition.is_kt_condition {
                narrowing::Facts::none()
            } else {
                narrowing::proves_written(&transition.cond, true).of_payload()
            };
            judge.actions(&proving(&ctx, &guarded), &transition.actions, &state.id)?;
        }
        judge.open_payload(None, None, None);
        for invoke in &state.invokes {
            judge.invoke(&plain, invoke, &state.id)?;
        }
        if let Some(done) = &state.donedata {
            // The record it names crosses as the pairs of its fields, and any
            // other expression as the one value it computes, read when the state
            // is entered, where no event's payload is in scope.
            let content = match &done.content {
                crate::model::DoneDataContent::Expression(expr) => judge.content_payload(
                    &plain,
                    &ContentExpr {
                        element: "<donedata>",
                        written: expr,
                        spelling: done.content_spelling.as_ref(),
                        carrier: Carrier::Json,
                        event: None,
                    },
                    &state.id,
                )?,
                crate::model::DoneDataContent::None
                | crate::model::DoneDataContent::InlineText(_) => None,
            };
            let pairs = done.payload_pairs(content.as_deref());
            for pair in &pairs {
                judge.wire_param(
                    &plain,
                    &WireParam::of_done_param(pair),
                    "<donedata>",
                    Carrier::Json,
                    &state.id,
                )?;
            }
        }
    }
    // An imported algorithm — or a transform, condition, lookup, interpolation or
    // validator (docs/adr/0048) — is imported to be called. One nothing calls is
    // refused rather than dropped in silence — a statechart keeps no import
    // for later, and a stale one would outlive the call it was for.
    //
    // The comparison a map's type names as its order is the document's use of
    // it (docs/adr/0207, D2), read where the type is judged (`map_variable`).
    //
    // A `<sce:convert>` of a declared migration calls the algorithm it names, on
    // the value a state an earlier version saved holds (docs/adr/0109, D11): the
    // document's call of it, though no expression spells it.
    judge.read.borrow_mut().extend(
        model
            .migrations
            .iter()
            .flat_map(|migration| &migration.changes)
            .filter_map(|change| match &change.op {
                crate::forge::saved_migration::MigrationOp::Convert { algorithm, .. } => {
                    Some(algorithm.clone())
                }
                _ => None,
            }),
    );
    let read = judge.read.borrow();
    // docs/adr/0172, D2: a turn asks the host for every input the document
    // declares, so one no expression reads is a host call for nothing.
    if let Some(unread) = scope
        .variables
        .iter()
        .find(|v| v.is_input() && !read.contains(&v.id))
    {
        let at = unread.source_location.as_ref();
        return Err(Located::new(
            crate::forge::error::ValidationError::InputUnread {
                input: unread.id.clone(),
            }
            .into(),
            diag_label,
            at.and_then(|at| at.line),
            at.and_then(|at| at.col),
        ));
    }
    // docs/adr/0172, D4: an input is a method of the host interface beside
    // each act, so no backend may spell the two alike.
    crate::forge::declared_names::reject_input_named_as_an_act(model, diag_label)?;
    if let Some(unused) = scope.callees.iter().find(|c| !read.contains(&c.alias)) {
        let kind = unused.kind.forge_kind();
        return Err(Located::new(
            ScxmlSemanticError::StaticDatamodelRule {
                construct: format!("<sce:import kind=\"{kind}\" as=\"{}\">", unused.alias),
                datamodel: Datamodel::SceStatic.as_str().to_string(),
                rule: format!(
                    "an imported {kind} is called by the document, and nothing calls `{}`",
                    unused.alias
                ),
                state: String::new(),
                observed: Some(unused.alias.clone()),
            }
            .into(),
            diag_label,
            unused.line,
            None,
        ));
    }
    Ok(())
}

/// What `callee` returns as a refusal names it: "byte string" for a `bytes[N]`
/// return, "text" for a `string[N]` one (docs/adr/0184, D1).
fn returned_text_kind(callee: &crate::forge::type_ctx::StaticCallee) -> &'static str {
    match callee.returned_text() {
        Some(crate::forge::model::SceType::Bytes) => "byte string",
        _ => "text",
    }
}

/// The refusal of a list variable read as a value
/// ([`StaticScope::list_read_as_value`]) — one wording wherever it is found.
pub(crate) fn list_read_refusal(list: &str) -> crate::forge::expr::Refusal {
    crate::forge::error::ExprError::UnsupportedConstruct {
        construct: format!(
            "reading the list `{list}` as a value (a list is filled by <sce:append>, \
             emptied by <sce:clear>, measured by len({list}), and read by the host \
             through the snapshot)"
        ),
        observed: Some(list.to_string()),
    }
    .at(None)
}

/// The refusal of a map or set variable read as a value
/// ([`StaticScope::map_read_as_value`], docs/adr/0108, D2 and D3) — one wording
/// wherever it is found.
pub(crate) fn map_read_refusal(map: &str) -> crate::forge::expr::Refusal {
    crate::forge::error::ExprError::UnsupportedConstruct {
        construct: format!(
            "reading the map or set `{map}` as a value (a map is written by <sce:put>, \
             <sce:remove> and <sce:clear>, read by len({map}), has({map}, k) and {map}[k], \
             walked by a <foreach>, and taken whole only by an <assign> to a map variable \
             or to a field of a record variable whose type it fits, docs/adr/0223, D1)"
        ),
        observed: Some(map.to_string()),
    }
    .at(None)
}

/// `days[0]` or `days[len(days) - 1]`: the name of a list and the text of the index
/// an element of it is read at, whole — nothing follows the bracket that closes the
/// index, so `days[0].frame` is a field's read and not this. `None` for any other
/// spelling.
pub(crate) fn indexed_element(written: &str) -> Option<(&str, &str)> {
    let text = written.trim();
    let open = text.find('[')?;
    let list = text[..open].trim();
    let is_name = !list.is_empty()
        && !list.starts_with(|c: char| c.is_ascii_digit())
        && list.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !is_name {
        return None;
    }
    let mut depth = 0usize;
    for (at, c) in text[open..].char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    // The bracket opened first closes last, or the text goes on past it.
                    let close = open + at;
                    let index = text[open + 1..close].trim();
                    return (close + 1 == text.len() && !index.is_empty()).then_some((list, index));
                }
            }
            _ => {}
        }
    }
    None
}

/// The place `written` reads when it is a field of a record, at any depth, that
/// holds a whole record or a whole optional record (`_event.data.payload`,
/// `_event.data.kept`), with the path it is read at
/// ([`crate::forge::expr::written_place`]): every place it is read through on the
/// way is a record (the payload, a record variable, a field of one), so no element
/// and no present value is read on the way, and the place holds `record:R` or
/// `optional<record:R>`. Taken whole into a record variable or an optional record
/// variable as a list a place holds is taken into a list variable (docs/adr/0086,
/// section 6.1). `None` for anything else, `_event.data` itself among them, which
/// is a record named whole.
pub(crate) fn record_field_place(
    ctx: &TypeCtx<'_>,
    written: &str,
) -> Option<(String, crate::forge::value_path::Place)> {
    use crate::forge::value_type::ValueType;
    let path = crate::forge::expr::written_place(written)?;
    if path.contains(crate::forge::value_path::ELEMENT) {
        return None;
    }
    // Each place on the way that holds a value is a record, from the first one
    // (a variable, or `_event.data`, whose own name holds a dot) to the holder
    // of the field.
    let mut through_records = false;
    for (at, _) in path.match_indices('.') {
        match ctx.value_of(&path[..at]) {
            Some(held) if matches!(held.ty, ValueType::Record { .. }) => through_records = true,
            Some(_) => return None,
            None if through_records => return None,
            None => {}
        }
    }
    if !through_records {
        return None;
    }
    let place = ctx.value_of(&path)?;
    let holds_a_record = match &place.ty {
        ValueType::Record { .. } => true,
        ValueType::Optional { elem } => matches!(**elem, ValueType::Record { .. }),
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => false,
    };
    holds_a_record.then_some((path, place))
}

/// Each place `action` writes itself, as the element and the attribute that
/// names it, and the place as written: what an `<assign>`, an `<sce:append>`,
/// an `<sce:clear>`, an `<sce:render>` and an `<sce:lift>` replace, the id a
/// `<send>` writes, the item and index a `<foreach>` binds, the target and
/// outcome of a map's `<sce:put>` and `<sce:remove>`, and each result of a
/// statement over a graph with the tables a `<sce:prune>` removes from
/// ([`crate::forge::graph::written_places`]). The one list the rules of
/// what a statement may write read: a value the deployment supplies
/// (docs/adr/0109, D12) and a value held to the journal's facts
/// (docs/adr/0114, D1).
pub fn places_written(action: &Action) -> Vec<(&'static str, &'static str, &str)> {
    match action.action_type.as_str() {
        "assign" => vec![("<assign>", "location", action.location.as_str())],
        // docs/adr/0157, D4: an append writes its list, and the outcome it
        // names.
        "sce_append" => vec![
            ("<sce:append>", "target", action.location.as_str()),
            ("<sce:append>", "outcome", action.outcome.as_str()),
        ],
        "sce_clear" => vec![("<sce:clear>", "target", action.location.as_str())],
        "sce_render" => vec![("<sce:render>", "location", action.location.as_str())],
        "sce_lift" => vec![
            ("<sce:lift>", "location", action.location.as_str()),
            ("<sce:lift>", "refusal", action.lift_refusal.as_str()),
        ],
        // docs/adr/0185, D1: a print writes its text, and its refusal where it
        // names one.
        "sce_print" => std::iter::once(("<sce:print>", "location", action.location.as_str()))
            .chain((!action.print_refusal.is_empty()).then_some((
                "<sce:print>",
                "refusal",
                action.print_refusal.as_str(),
            )))
            .collect(),
        "send" => vec![("<send>", "idlocation", action.idlocation.as_str())],
        "foreach" => vec![
            ("<foreach>", "item", action.item.as_str()),
            ("<foreach>", "index", action.index.as_str()),
        ],
        // docs/adr/0108, D3 and D4: a map write, into its target, and the
        // outcome it writes.
        "sce_put" => vec![
            ("<sce:put>", "target", action.location.as_str()),
            ("<sce:put>", "outcome", action.outcome.as_str()),
        ],
        "sce_remove" => vec![
            ("<sce:remove>", "target", action.location.as_str()),
            ("<sce:remove>", "outcome", action.outcome.as_str()),
        ],
        // docs/adr/0165, D3: a statement over a graph writes each result it
        // names, and a prune the tables of its graph; any other action writes
        // nothing here.
        _ => crate::forge::graph::written_places(action),
    }
}

/// The conditions of `action`'s `<if>` chain in order — its own, then each
/// `<elseif>`'s — as [`narrowing::Chain`] reads them; a native condition, which
/// proves nothing, as empty text. Empty for any other action. The lowering reads
/// the same conditions ([`crate::forge::static_lowering`]).
pub(crate) fn chain_conds(action: &Action) -> Vec<&str> {
    if action.action_type != "if" {
        return Vec::new();
    }
    let own = if action.is_cpp_condition || action.is_kt_condition {
        ""
    } else {
        action.cond.as_str()
    };
    std::iter::once(own)
        .chain(
            action
                .nested_blocks()
                .into_iter()
                .filter(|block| block.role == crate::model::BlockRole::ElseIf)
                .map(|block| {
                    if block.cond_is_native {
                        ""
                    } else {
                        block.cond.unwrap_or_default()
                    }
                }),
        )
        .collect()
}

/// A block an action nests, with the facts proven where its condition is read
/// and where it runs ([`nested_blocks_proving`]).
pub type ProvenBlock<'a> = (
    crate::model::NestedBlock<'a>,
    narrowing::Facts,
    narrowing::Facts,
);

/// Each block `action` nests, through the model's one definition of what lies
/// inside an action ([`Action::nested_blocks`]), with the facts proven where its
/// condition is read and where it runs, `proven` holding where the action
/// stands. Each condition of an `<if>` chain is read where every earlier one is
/// false, each block where its own is true besides, and the `<else>` where all
/// are false ([`narrowing::Chain`]). One reading for the judge and for the check
/// of a host action's arguments ([`crate::forge::native_action`]), so a call in
/// a branch is typed under the facts the judge reads the branch under.
pub fn nested_blocks_proving<'a>(
    proven: &narrowing::Facts,
    action: &'a Action,
) -> Vec<ProvenBlock<'a>> {
    let chain = narrowing::Chain::of(proven, &chain_conds(action));
    let mut elseif = 0;
    action
        .nested_blocks()
        .into_iter()
        .map(|block| {
            let (cond_facts, block_facts) = match block.role {
                crate::model::BlockRole::Body => (proven.clone(), proven.clone()),
                crate::model::BlockRole::Then => (chain.cond(0), chain.block(0)),
                crate::model::BlockRole::ElseIf => {
                    elseif += 1;
                    (chain.cond(elseif), chain.block(elseif))
                }
                crate::model::BlockRole::Else => (chain.otherwise(), chain.otherwise()),
            };
            (block, cond_facts, block_facts)
        })
        .collect()
}

/// What a `<foreach>` of this data model walks (§scxml-4.6): a list a variable,
/// the payload or an enclosing loop's item holds, or a map or a set variable, or
/// one held at a key of a map. One reading for the judge and for the check of a
/// host action's arguments ([`crate::forge::native_action`]), so a call inside a
/// loop is typed over the variables the judge binds there.
pub struct LoopWalk {
    /// The map or set variable the loop walks, and whether it walks a map or a
    /// set held at a key of it; `None` for a loop over a list.
    pub map: Option<(String, bool)>,
    /// What each pass's item holds: an element of the list, the value of a
    /// map's entry, or a set's key. `None` for an `array` that names none of
    /// them, which the judge refuses.
    pub element: Option<crate::forge::value_path::Place>,
    /// The key of a map's entry, which `sce:key` binds beside the item; `None`
    /// for a list or a set.
    pub key: Option<crate::forge::value_path::Place>,
}

/// The [`LoopWalk`] of a loop whose `array` attribute is `array`, read in `ctx`.
pub fn loop_walk(scope: &StaticScope, ctx: &TypeCtx<'_>, array: &str) -> LoopWalk {
    let array = array.trim();
    // The list is a place a value holds, at any depth: a list variable, a
    // list the payload holds, or one an enclosing loop's item holds
    // (docs/adr/0086, section 6.1), written as an expression reads it, an
    // index into a list on the way included (`_event.data.items[0].tags`).
    let held = crate::forge::expr::written_place(array).and_then(|path| ctx.value_of(&path));
    // A map or a set variable is walked in the order its keys were first
    // put (docs/adr/0108, D2 and D5): the item is the value of each entry
    // and the key, `sce:key`, its key; a set's item is the key, and it
    // binds no other.
    // ... and so is a map or a set held at a key of one, `m[k]`
    // (docs/adr/0108, D12 rule 8), the variable it is held in the one a
    // body that writes it along any path writes.
    let walked_root = match scope.map_place(array) {
        Some(Ok(place)) => Some((place.variable.id.clone(), !place.steps.is_empty())),
        Some(Err(_)) | None => None,
    };
    let keyed = held.as_ref().filter(|place| place.is_keyed());
    let map = walked_root.filter(|_| keyed.is_some());
    let (element, key) = match keyed.filter(|_| map.is_some()) {
        Some(walked) => match walked.map_value() {
            Some(value) => (Some(value), walked.map_key()),
            None => (walked.map_key(), None),
        },
        None => (held.as_ref().and_then(|list| list.element()), None),
    };
    LoopWalk { map, element, key }
}

/// The variables a `<foreach>` binds in its body (§scxml-4.6): its `item`, a
/// value of `element`, its `index` where one is written, and the key `key_place`
/// holds where `sce:key` is written over a map (docs/adr/0108, D5). A record
/// item or key is read one entry per field of its schema among `records`, the
/// document's records by alias. One binding for the judge and for the check of a
/// host action's arguments ([`crate::forge::native_action`]).
pub fn foreach_variables(
    scope: &StaticScope,
    records: &std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    action: &Action,
    element: &crate::forge::value_path::Place,
    key_place: Option<&crate::forge::value_path::Place>,
) -> crate::forge::type_ctx::LoopVariables {
    let index = action.index.trim();
    let key = action.key.trim();
    let variables = crate::forge::type_ctx::LoopVariables::of_place(
        action.item.trim(),
        (!index.is_empty()).then_some(index),
        Some(element.clone()),
        record_schema(scope, records, element),
    );
    match key_place.filter(|_| !key.is_empty()) {
        Some(at) => variables.with_key(crate::forge::type_ctx::LoopVariables::of_place(
            key,
            None,
            Some(at.clone()),
            record_schema(scope, records, at),
        )),
        None => variables,
    }
}

/// The schema among `records` of the record `place` holds, by the alias the
/// statechart names it by ([`statechart_record_alias`]); `None` for a value
/// that is no record, or a record the statechart does not import.
fn record_schema<'r>(
    scope: &StaticScope,
    records: &'r std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    place: &crate::forge::value_path::Place,
) -> Option<&'r crate::forge::model::EntrySchema> {
    statechart_record_alias(&scope.type_scope, place).and_then(|alias| records.get(&alias))
}

/// The alias this statechart names the record `place` holds by: the alias
/// the place names it by where the place is read in the statechart's own
/// scope, `base`, and otherwise the alias of the statechart's import of the
/// same record document. `None` for a value that is no record, or a record
/// the statechart does not import.
pub fn statechart_record_alias(
    base: &crate::forge::value_type::TypeScope,
    place: &crate::forge::value_path::Place,
) -> Option<String> {
    let crate::forge::value_type::ValueType::Record { alias } = &place.ty else {
        return None;
    };
    if place.scope.is_empty() {
        return Some(alias.clone());
    }
    let identity = crate::forge::value_path::record_identity(Some(base), place)?;
    base.records
        .iter()
        .find(|(_, record)| record.identity == identity)
        .map(|(alias, _)| alias.clone())
}

/// Whether `written` is the literal `null`, an absent optional value
/// (docs/adr/0055), however it is parenthesised: what the lowering gives a
/// place of a known optional type whole as its absent value
/// ([`crate::forge::static_lowering::StaticTarget::optional_none`]).
pub fn is_null_literal(written: &str) -> bool {
    crate::forge::expr::parse_to_ast(written.trim())
        .is_ok_and(|ast| matches!(ast.kind, crate::forge::expr::ExprKind::NullLit))
}

/// Whether the expression `text` reads the variable `name`, whole or a part of
/// it: `last` in `last.n + 1` and `len(last)`, and neither in `lasting` nor in
/// `other.last`, a field of another value
/// ([`crate::forge::field_walk::free_names`]).
fn names_identifier(text: &str, name: &str) -> bool {
    crate::forge::field_walk::free_names(text)
        .iter()
        .any(|free| free == name)
}

/// A variable's declared type; `Unknown` for an enum, whose width the
/// inference layer declines to claim ([`InferredType::from_sce_type`]), and an
/// optional value of its element for an optional variable (docs/adr/0055).
fn variable_type(var: &Variable) -> InferredType {
    let Some(value_type) = var.value_type.as_ref() else {
        return InferredType::Unknown;
    };
    if let Some(elem) = value_type.optional_elem() {
        return InferredType::Optional(crate::forge::types::OptionalElem::of_value(elem));
    }
    InferredType::of_place(value_type).unwrap_or(InferredType::Unknown)
}

/// Whether every backend writes a value of `ty` as the text a `<log>` shows:
/// a bool, a string, an integer, a real, a decimal (its canonical text, on the
/// backends that serve one), a value of an enum (`enum_value`,
/// which the lattice types `Unknown`), and an optional value of one of those,
/// shown as `null` where it is absent. A byte string and a record have no
/// text a C or C++ machine writes — the C++ log writes a value through its
/// `operator<<` and the C one through a `printf` conversion — and the other
/// backends print each its own way, so a value of either, a value of no
/// type, and `null` itself are not among them. A list is refused before its
/// type is asked ([`list_read_refusal`]).
fn logged_alike(ty: InferredType, enum_value: bool) -> bool {
    use crate::forge::types::OptionalElem;
    match ty.strip_quantity() {
        InferredType::Bool
        | InferredType::Str
        | InferredType::Int { .. }
        | InferredType::Float { .. }
        | InferredType::Decimal(_)
        | InferredType::UntypedInt
        | InferredType::UntypedFloat => true,
        InferredType::Optional(elem) => !matches!(
            elem,
            OptionalElem::Bytes
                | OptionalElem::Record
                | OptionalElem::List(_)
                | OptionalElem::JsonObject
        ),
        InferredType::Unknown => enum_value,
        InferredType::Bytes
        | InferredType::BytesBuffer
        | InferredType::TextBuffer
        | InferredType::List(_)
        | InferredType::ListBuffer(_)
        | InferredType::JsonObject
        | InferredType::Record(_)
        | InferredType::Null
        | InferredType::Quantity { .. } => false,
    }
}

/// A `<param>` of a host-run invoke that is a record the invoke names the
/// schema of, rather than a text the request's field types.
struct RecordParam<'a> {
    /// The alias of the record's schema.
    alias: &'a str,
    /// The attribute that names it.
    attribute: &'static str,
    /// What the param is, as a refusal opens.
    what: &'static str,
    /// The form the record crosses to the host in.
    form: &'static str,
}

/// The record `param` is, if it is one: the `entry` of an audit append that
/// names its entry's schema (docs/adr/0109, D14), which crosses as its JSON
/// payload, as the `form` of an exchange that names its schema does
/// (docs/adr/0150, D4), or the `payload` of a signing or the `plaintext` of a seal that
/// names its record (docs/adr/0109, D9), which crosses as its deterministic
/// CBOR.
fn record_param_of<'a>(
    info: &'a crate::model::UnsupportedInvokeInfo,
    param: &Param,
) -> Option<RecordParam<'a>> {
    if info.invoke_type == crate::forge::audit_entry::AUDIT_APPEND
        && !info.entry_schema.is_empty()
        && param.name == crate::forge::audit_entry::ENTRY_FIELD
    {
        return Some(RecordParam {
            alias: &info.entry_schema,
            attribute: "sce:entry",
            what: "the entry of an audit append",
            form: "JSON payload",
        });
    }
    if info.invoke_type == crate::forge::standard_host::HTTP_EXCHANGE
        && !info.form_schema.is_empty()
        && param.name == crate::forge::http_form::FORM_FIELD
    {
        return Some(RecordParam {
            alias: &info.form_schema,
            attribute: "sce:form",
            what: "the form of an exchange",
            form: "JSON payload",
        });
    }
    let op = crate::forge::payload_record::operation(&info.invoke_type)?;
    (op.side == crate::forge::payload_record::Side::Request
        && !info.payload_schema.is_empty()
        && param.name == op.field)
        .then_some(RecordParam {
            alias: &info.payload_schema,
            attribute: "sce:payload",
            what: if op.field == "plaintext" {
                "the plaintext of a seal"
            } else {
                "the payload of a signing"
            },
            form: "deterministic CBOR (docs/adr/0101, section 2)",
        })
}

/// Whether a value of `ty` is a whole union, present or optional
/// (docs/adr/0092): what no carrier of a statechart's values takes yet.
pub(crate) fn holds_whole_union(ty: &crate::forge::value_type::ValueType) -> bool {
    use crate::forge::value_type::ValueType;
    match ty {
        ValueType::Union { .. } => true,
        ValueType::Optional { elem } => matches!(**elem, ValueType::Union { .. }),
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Record { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => false,
    }
}

/// Whether a value of `ty` is a list, a map or a set, present or optional: a
/// collection, which crosses as a field of an event's record and is never an
/// event's data whole (docs/adr/0086, section 5.2, amended 2026-12-03).
fn holds_a_collection(ty: &crate::forge::value_type::ValueType) -> bool {
    use crate::forge::value_type::ValueType;
    match ty {
        ValueType::List { .. } | ValueType::Map { .. } | ValueType::Set { .. } => true,
        ValueType::Optional { elem } => holds_a_collection(elem),
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => false,
    }
}

/// The top-level `<data>` of a hybrid `<invoke>`'s `candidate` named `name`,
/// when the candidate is a `sce-static` document this build read and declares
/// one.
pub(crate) fn candidate_variable<'a>(
    candidate: &'a crate::model::InvokeCandidate,
    name: &str,
) -> Option<&'a Variable> {
    candidate
        .child_static_variables
        .as_deref()?
        .iter()
        .find(|v| v.id == name)
}

/// The expression an argument of an `<invoke>` hands its child, and where it is
/// written: its `expr`, or, failing that, the `location` read as one.
pub(crate) fn argument_written(
    param: &crate::model::Param,
) -> (&str, Option<&crate::attribute_spelling::AttributeSpelling>) {
    if param.expr.trim().is_empty() {
        (param.location.as_str(), param.location_spelling.as_ref())
    } else {
        (param.expr.as_str(), param.expr_spelling.as_ref())
    }
}

/// The type a value handed to the child's variable `var` is held to
/// (§scxml-6.4.1), or `None` for a variable no value can be handed to — a
/// list, a record, an enum or bytes, and an optional value of an enum, bytes or
/// a record. A variable of `optional<T>` over a bool, a number, a decimal or a
/// text is handed an `optional<T>` (docs/adr/0055, step 10): a value of `T` is present,
/// `null` is absent, and an optional value of the invoking machine is handed as
/// it is. The one rule the judge and the lowering of a child's arguments share.
pub(crate) fn seed_slot(var: &Variable) -> Option<InferredType> {
    let value_type = var.value_type.as_ref()?;
    let optional = value_type.optional_elem();
    let present = optional.unwrap_or(value_type);
    let held = match present.decimal() {
        Some(decimal) => InferredType::Decimal(decimal),
        None => match present.scalar()? {
            crate::forge::model::SceType::Bytes | crate::forge::model::SceType::Enum(_) => {
                return None
            }
            scalar => InferredType::from_sce_type(scalar),
        },
    };
    Some(match optional {
        Some(elem) => InferredType::Optional(crate::forge::types::OptionalElem::of_value(elem)),
        None => held,
    })
}

/// The refusal of a `<param>` handed to the child's variable `var`, which
/// [`seed_slot`] answers no type for, `whose` naming the child as a refusal does
/// (`the child's`).
fn unseedable_variable(var: &Variable, whose: &str) -> String {
    let declared = var
        .value_type
        .as_ref()
        .map(crate::forge::model::AlgorithmValueType::as_attr)
        .unwrap_or_default();
    format!(
        "{whose} `{}` is {declared}, and a value is handed only to a bool, a string, an \
         integer, a decimal or a real, or to an optional value of one of them: a list, a \
         record, a union, an enum, bytes and an optional value of an enum, bytes, a record or \
         a union are not seeded",
        var.id
    )
}

/// Whether the child's variable `var` starts absent, `expr="null"`: the state a
/// variable of `optional<T>` that is not handed a value is in
/// (docs/adr/0055, section 2).
fn starts_absent(var: &Variable) -> bool {
    is_null_literal(&var.expr)
}

/// The rule that refuses a `<param>` whose value may be absent (of type `ty`),
/// handed to the child's optional variable `var` when `var` starts at a value
/// (docs/adr/0055, step 10); `None` for any other variable or value. What a
/// child is started with spells a variable not handed as absent, so an absent
/// value stands for no value handed, and the child keeps the one its `<data>`
/// gave it: the same state as "handed absent" only where the variable starts
/// absent. Where it starts at a value, the value handed must be one that is
/// never absent, and the refusal names the two ways to write it.
fn absent_handed_to_a_present_start(
    var: &Variable,
    ty: InferredType,
    whose: &str,
) -> Option<String> {
    let value_type = var.value_type.as_ref()?;
    value_type.optional_elem()?;
    if starts_absent(var) || !(ty.is_optional() || ty == InferredType::Null) {
        return None;
    }
    Some(format!(
        "{whose} `{}` is {} and starts at `{}`, and a <param> hands a name not handed as \
         absent: a value that may be absent would leave the child that start, which is no \
         value handed. Start it at `null`, or hand it a value that is never absent (a value \
         of the element, or `<value> ?? <default>`)",
        var.id,
        value_type.as_attr(),
        var.expr.trim()
    ))
}

/// The enum each variable declared `enum:<alias>` holds, by the variable's id,
/// and each enum field of a record variable, by its `<id>.<field>` path —
/// what [`crate::forge::static_enum`] asks to tell an enum value from a number
/// that happens to share its inferred type.
///
/// `records` are the imported records whole
/// ([`crate::model::SCXMLModel::imported_records`]), a record that holds a
/// list, a record or a union included: an enum field of one is a value of its
/// enum whatever its sibling fields hold ([`enum_field_aliases`]).
pub(crate) fn enum_variables(
    scope: &StaticScope,
    records: &std::collections::BTreeMap<String, crate::forge::model::EventSchemaModel>,
) -> std::collections::BTreeMap<String, String> {
    let mut held = std::collections::BTreeMap::new();
    for var in &scope.variables {
        let Some(value_type) = var.value_type.as_ref() else {
            continue;
        };
        if let Some(crate::forge::model::SceType::Enum(reference)) = value_type.scalar() {
            held.insert(var.id.clone(), reference.alias.clone());
        }
        // An optional enum variable's present value is a value of the enum
        // (docs/adr/0055): `status.value`, and not `status`, holds it.
        if let Some(crate::forge::model::SceType::Enum(reference)) = value_type
            .optional_elem()
            .and_then(crate::forge::model::AlgorithmValueType::scalar)
        {
            held.insert(
                crate::forge::static_enum::present_value_path(&var.id),
                reference.alias.clone(),
            );
        }
        if let Some(schema) = value_type.record_alias().and_then(|a| records.get(a)) {
            held.extend(enum_fields(&var.id, schema));
        }
        // The enum field of an optional record is read under its present value,
        // `<id>.value.<field>` (docs/adr/0055, step 9).
        if let Some(schema) = value_type
            .optional_elem()
            .and_then(crate::forge::model::AlgorithmValueType::record_alias)
            .and_then(|a| records.get(a))
        {
            held.extend(enum_fields(
                &crate::forge::static_enum::present_value_path(&var.id),
                schema,
            ));
        }
        // The enum field of the element a list of records is indexed at, held
        // under `<list>[].<field>` whatever the index is.
        if let Some(alias) = value_type
            .list_elem()
            .and_then(crate::forge::model::AlgorithmValueType::record_alias)
        {
            if let Some(schema) = records.get(alias) {
                held.extend(enum_field_aliases(schema).map(|(field, alias)| {
                    (
                        format!(
                            "{}{}{field}",
                            var.id,
                            crate::forge::type_ctx::INDEXED_ELEMENT
                        ),
                        alias.to_string(),
                    )
                }));
            }
        }
    }
    held
}

/// Each enum field of a record of `schema`, by the path of the field's value
/// below the record and the alias of the enum it holds: the field's id, and for
/// an optional enum field the path of its present value (`status.value`), since
/// a value of it may be absent and its present value is the value of the enum
/// (docs/adr/0055, [`crate::forge::static_enum::present_value_path`]).
///
/// `schema` is read whole, each field by its own type: an enum field is the
/// same value of its enum beside a field that holds a list, a record or a
/// union (docs/adr/0086, section 1) as beside fields of one entry each, so a
/// schema that holds a composition keeps its enum fields. The one place both
/// a record variable's fields ([`enum_variables`]) and the payload's
/// ([`Judge::open_payload`], and the lowering's) are answered from, with the
/// alias the statechart names each field's enum by
/// ([`crate::forge::event_schema_check::name_schema_enums`]).
fn enum_field_aliases(
    schema: &crate::forge::model::EventSchemaModel,
) -> impl Iterator<Item = (String, &str)> {
    use crate::forge::value_type::ValueType;
    /// The alias of the enum `ty` is, where it is one.
    fn enum_alias(ty: &crate::forge::value_type::ValueType) -> Option<&str> {
        match ty {
            crate::forge::value_type::ValueType::Scalar(crate::forge::model::SceType::Enum(
                reference,
            )) => Some(reference.alias.as_str()),
            crate::forge::value_type::ValueType::Scalar(_)
            | crate::forge::value_type::ValueType::Text { .. }
            | crate::forge::value_type::ValueType::Regexp { .. }
            | crate::forge::value_type::ValueType::Bytes { .. }
            | crate::forge::value_type::ValueType::Optional { .. }
            | crate::forge::value_type::ValueType::Record { .. }
            | crate::forge::value_type::ValueType::Union { .. }
            | crate::forge::value_type::ValueType::List { .. }
            | crate::forge::value_type::ValueType::Map { .. }
            | crate::forge::value_type::ValueType::Set { .. }
            | crate::forge::value_type::ValueType::Decimal(_)
            | crate::forge::value_type::ValueType::Param { .. }
            | crate::forge::value_type::ValueType::JsonObject(_)
            | crate::forge::value_type::ValueType::Inductive { .. } => None,
        }
    }
    schema
        .fields
        .iter()
        .filter_map(|field| match &field.sce_type {
            ValueType::Optional { elem } => enum_alias(elem).map(|alias| {
                (
                    crate::forge::static_enum::present_value_path(&field.id),
                    alias,
                )
            }),
            ty @ (ValueType::Scalar(_)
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
            | ValueType::Inductive { .. }) => enum_alias(ty).map(|alias| (field.id.clone(), alias)),
        })
}

/// Each enum field of a record of `schema` held under the name `holder`, by
/// its `<holder>.<field>` path and the alias of the enum it holds.
pub(crate) fn enum_fields(
    holder: &str,
    schema: &crate::forge::model::EventSchemaModel,
) -> Vec<(String, String)> {
    enum_field_aliases(schema)
        .map(|(field, alias)| (format!("{holder}.{field}"), alias.to_string()))
        .collect()
}

/// The alias the statechart names the enum of the value at `path` by, where
/// `path` is a place the walk of the one value type reaches (docs/adr/0086,
/// section 6.2): an enum field of a record, of an element of a list or of a
/// union's case at any depth (`_event.data.lines[].color`), and a union's tag
/// (`when.kind`, `_event.data.shapes[].kind`, docs/adr/0092, section 6.1), each
/// a value of its enum wherever it is, compared with a variant of it and
/// assigned to a variable of it as a value of the enum is. The places a
/// variable's record of entries and a loop's record item hold are answered
/// before this by the paths [`enum_variables`] and the loop register. `None`
/// for a path no place starts, one that holds no value of an enum, or one
/// whose enum the statechart does not import.
fn place_enum(ctx: &TypeCtx<'_>, path: &str) -> Option<String> {
    let place = ctx.value_of(path)?;
    crate::forge::value_path::enum_alias(ctx.value_scope?, &place)
}

/// The names one statechart gives the records, enums and unions it imports,
/// each read in its scope `scope`: two are one type when their aliases name
/// one document, whatever the aliases are ([`ScopedNames`] of one scope,
/// docs/adr/0086, section 5.1). Two aliases the scope reads no document of
/// are one type where they are one alias, since each alias names one
/// document; `scope` is `None` where the statechart's types are not read.
struct StatechartNames<'s> {
    scope: Option<&'s crate::forge::value_type::TypeScope>,
}

impl StatechartNames<'_> {
    /// [`ScopedNames`] from the statechart's scope to itself.
    fn names(&self) -> ScopedNames<'_> {
        ScopedNames {
            from: self.scope,
            to: self.scope,
        }
    }

    /// Whether the scope reads a document of neither alias, by `read`.
    fn unread(&self, from: &str, to: &str, read: impl Fn(&str) -> bool) -> bool {
        self.scope.is_none() || (!read(from) && !read(to))
    }
}

impl crate::forge::value_type::TypeIdentity for StatechartNames<'_> {
    fn same_record(&self, from: &str, to: &str) -> bool {
        let read = |alias: &str| self.scope.is_some_and(|s| s.records.contains_key(alias));
        if self.unread(from, to, read) {
            return from == to;
        }
        crate::forge::value_type::TypeIdentity::same_record(&self.names(), from, to)
    }
    fn same_enum(&self, from: &str, to: &str) -> bool {
        let read = |alias: &str| self.scope.is_some_and(|s| s.enums.contains_key(alias));
        if self.unread(from, to, read) {
            return from == to;
        }
        crate::forge::value_type::TypeIdentity::same_enum(&self.names(), from, to)
    }
    fn same_union(&self, from: &str, to: &str) -> bool {
        let read = |alias: &str| self.scope.is_some_and(|s| s.unions.contains_key(alias));
        if self.unread(from, to, read) {
            return from == to;
        }
        crate::forge::value_type::TypeIdentity::same_union(&self.names(), from, to)
    }
    fn same_member(&self, from: &str, to: &str) -> bool {
        let read = |alias: &str| self.scope.is_some_and(|s| s.members.contains_key(alias));
        if self.unread(from, to, read) {
            return from == to;
        }
        crate::forge::value_type::TypeIdentity::same_member(&self.names(), from, to)
    }
}

/// The names a value read through a record of another document gives the
/// records and enums it holds, beside the statechart's own (docs/adr/0086,
/// section 5.1): `from` is the scope the value's aliases are read in
/// ([`crate::forge::value_path::Place::scope`]), `to` the statechart's. Two
/// records, two enums or two unions are one type when their aliases resolve to
/// one document ([`crate::forge::value_type::same_declaration`]), whatever
/// the aliases are; two enums where neither scope reads the enum when the
/// aliases are one. A test template's positions are told apart by the same
/// reading (`crate::forge::test_template_check`).
pub struct ScopedNames<'s> {
    pub from: Option<&'s crate::forge::value_type::TypeScope>,
    pub to: Option<&'s crate::forge::value_type::TypeScope>,
}

impl crate::forge::value_type::TypeIdentity for ScopedNames<'_> {
    fn same_record(&self, from: &str, to: &str) -> bool {
        let identity = |scope: Option<&crate::forge::value_type::TypeScope>, alias: &str| {
            scope
                .and_then(|scope| scope.records.get(alias))
                .map(|record| record.identity.clone())
        };
        matches!(
            (identity(self.from, from), identity(self.to, to)),
            (Some(a), Some(b)) if a == b
        )
    }
    // Two enums are one type when their aliases resolve to one enum document,
    // as two records are (docs/adr/0086, section 5.1).
    fn same_enum(&self, from: &str, to: &str) -> bool {
        let held = |scope: Option<&crate::forge::value_type::TypeScope>, alias: &str| {
            scope.and_then(|scope| scope.enums.get(alias)).cloned()
        };
        match (held(self.from, from), held(self.to, to)) {
            (Some(a), Some(b)) => a.is(&b),
            (None, None) => from == to,
            _ => false,
        }
    }
    // Two unions are one type when their aliases resolve to one union
    // document, as two records are (docs/adr/0092, section 6.1, item 7).
    fn same_union(&self, from: &str, to: &str) -> bool {
        let identity = |scope: Option<&crate::forge::value_type::TypeScope>, alias: &str| {
            scope
                .and_then(|scope| scope.unions.get(alias))
                .map(|union| union.identity.clone())
        };
        matches!(
            (identity(self.from, from), identity(self.to, to)),
            (Some(a), Some(b)) if a == b
        )
    }
    // Two members are one type when their aliases resolve to one member of one
    // inductive document (docs/adr/0164, D1).
    fn same_member(&self, from: &str, to: &str) -> bool {
        let identity = |scope: Option<&crate::forge::value_type::TypeScope>, alias: &str| {
            scope
                .and_then(|scope| scope.members.get(alias))
                .map(|member| member.identity.clone())
        };
        matches!(
            (identity(self.from, from), identity(self.to, to)),
            (Some(a), Some(b)) if a == b
        )
    }
}

/// Whether a list of the type `returned` may be taken whole into the list
/// variable `target`: the relation "fits" (docs/adr/0086, section 5.1), its
/// element the variable's own and its bound at most the variable's, each record
/// and enum told apart by `names`. A variable whose type states no bound holds
/// nothing: it is judged as a bound of 0, so its element is still judged first.
fn list_fits(
    returned: &crate::forge::value_type::ValueType,
    target: &Variable,
    names: &dyn crate::forge::value_type::TypeIdentity,
) -> Result<(), crate::forge::value_type::Misfit> {
    let held = target.value_type.clone().map(|ty| {
        if ty.stated_outer_bound().is_some() {
            ty
        } else {
            ty.clone()
                .with_outer_bound(crate::forge::value_type::Bound::of(0))
                .unwrap_or(ty)
        }
    });
    match held.map(|ty| ty.bounded()) {
        Some(Ok(to)) => crate::forge::value_type::fits(returned, &to, names),
        Some(Err(_)) | None => Err(crate::forge::value_type::Misfit {
            path: String::new(),
            from: returned.to_string(),
            to: target
                .value_type
                .as_ref()
                .map_or_else(String::new, ToString::to_string),
            why: crate::forge::value_type::MisfitReason::Bound,
        }),
    }
}

/// How a refusal of a string's (or a byte string's) initial value names what
/// holds it: a variable by its `sce:capacity`, a record's field by the
/// `sce:max-size` its schema declares.
struct StringHolder<'a> {
    holder: &'a str,
    bound: &'a str,
    declarer: &'a str,
    /// What the bound counts: `UTF-8 bytes` of a string, `bytes` of a byte string.
    unit: &'a str,
    /// A byte string starts at printable ASCII, the one literal every engine
    /// spells the same bytes for ([`crate::forge::expr::decode_bytes_literal`]).
    printable_ascii: bool,
}

impl<'a> StringHolder<'a> {
    /// A string variable, bounded by its `sce:capacity`.
    const STRING_VARIABLE: Self = Self {
        holder: "a string variable",
        bound: "sce:capacity",
        declarer: "the variable",
        unit: "UTF-8 bytes",
        printable_ascii: false,
    };
    /// A byte string variable, bounded by its `sce:capacity`.
    const BYTES_VARIABLE: Self = Self {
        holder: "a bytes variable",
        bound: "sce:capacity",
        declarer: "the variable",
        unit: "bytes",
        printable_ascii: true,
    };
    /// A record's string field, bounded by the `sce:max-size` its schema declares.
    const STRING_FIELD: Self = Self {
        holder: "a record's string field",
        bound: "sce:max-size",
        declarer: "its schema",
        unit: "UTF-8 bytes",
        printable_ascii: false,
    };
    /// A record's byte-string field, bounded likewise.
    const BYTES_FIELD: Self = Self {
        holder: "a record's bytes field",
        bound: "sce:max-size",
        declarer: "its schema",
        unit: "bytes",
        printable_ascii: true,
    };
}

/// How the value of a `<param>` crosses (docs/adr/0055, section 4): as JSON,
/// the event data a `<send>`, a `<donedata>` and a Mesh request carry, where an
/// absent value is `null`; or as text alone, a BasicHTTP form and the `params`
/// of an `<invoke>` the host runs, which has no spelling for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Carrier {
    Json,
    Text,
}

impl Carrier {
    /// The carrier of a `<send>`'s data: text alone when the send may go
    /// through the BasicHTTP processor, which posts a form, and JSON otherwise.
    fn of_send(action: &Action) -> Self {
        let basic_http = crate::host_processor_analyzer::BASIC_HTTP_EVENT_PROCESSOR_TYPE;
        if action.send_type == basic_http || action.types.iter().any(|t| t == basic_http) {
            Self::Text
        } else {
            Self::Json
        }
    }
}

/// Whether a variable of an enum holds a value of it always, or an optional
/// value of it (docs/adr/0055).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnumHolding {
    Present,
    Optional,
}

struct Judge<'a> {
    scope: &'a StaticScope,
    enums: &'a [StaticEnum],
    /// Every enum the document holds a value of, by the name it holds each by
    /// ([`SCXMLModel::held_enums`]): the ones it imports, which `enums` holds as
    /// its text names them, and the ones a field of its schemas holds that it
    /// does not import (docs/adr/0054).
    held_enums: &'a std::collections::BTreeMap<String, crate::forge::model::EnumModel>,
    /// The schemas the document imports, by alias — the fields of a record a
    /// loop walks are read from them.
    schemas: &'a std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    /// The record items of the `<foreach>`es the walk is inside, each with the
    /// alias of the schema it holds — a record an append may take by name.
    loop_records: std::cell::RefCell<Vec<(String, String)>>,
    /// The enum fields of the record items of the `<foreach>`es the walk is
    /// inside, by `<item>.<field>` path with the alias of the enum each holds.
    loop_enum_paths: std::cell::RefCell<Vec<(String, String)>>,
    /// The enum fields of the payload of the transition the walk is in, by
    /// `_event.data.<field>` path with the alias of the enum each holds: the ones
    /// that cross as data ([`Self::enum_of_wire_value`]).
    payload_enum_paths: std::cell::RefCell<Vec<(String, String)>>,
    /// The schema of the payload of the transition the walk is in, which
    /// `_event.data` taken whole is a record of.
    payload_schema: std::cell::RefCell<Option<crate::forge::model::EntrySchema>>,
    /// The place `_event.data` names on the transition the walk is in, a record of
    /// the schema its event declares whatever the schema's fields hold
    /// ([`StaticScope::paths`]), the one the walk's `TypeCtx` holds; `None` where no
    /// payload is in scope.
    payload_place: std::cell::RefCell<Option<crate::forge::value_path::Place>>,
    /// Whether the event of the transition the walk is in declares a schema
    /// at all, whatever its fields hold: what puts its payload in scope for a
    /// value a `<param>` reads ([`Self::wire_param`]), as for an `<assign>` or
    /// an `<if>`. [`Self::payload_schema`] is the schema seen as one entry per
    /// field, which a schema that holds a composed field has none of, though a
    /// scalar field of it is a typed scalar like any other.
    payload_declared: std::cell::Cell<bool>,
    /// Every item and index of the `<foreach>`es the walk is inside: values
    /// the loop binds and the body reads, and does not write.
    loop_names: std::cell::RefCell<Vec<String>>,
    /// Each enum-typed variable's id and the alias of the enum it holds.
    enum_vars: std::collections::BTreeMap<String, String>,
    diag_label: &'a str,
    /// The statechart's name, which a refusal of a send held to a schema says.
    document: &'a str,
    /// The views its variables hold: what tells the read of a page of one, and a
    /// read no document makes, from any other (docs/adr/0194, D6).
    views: &'a [crate::model::HeldView],
    /// Every name an expression of the document reads or calls, so an
    /// imported algorithm nothing calls is found.
    read: std::cell::RefCell<std::collections::BTreeSet<String>>,
    /// Set by the `<assign>` that takes what an algorithm returns as a record or a
    /// list, around the judging of its right side: a call that returns one is a value
    /// there and nowhere else.
    whole_state_call_ok: std::cell::Cell<bool>,
    /// Set by the `<assign>` that takes what an algorithm returns as a text or a
    /// byte string, around the judging of its right side: a call that returns one
    /// is a value there and nowhere else (docs/adr/0184, D1).
    whole_text_call_ok: std::cell::Cell<bool>,
    /// Set by a `<sce:call>` around the judging of its `expr`: a call of an
    /// algorithm that writes a map in place is that statement's whole call and
    /// no other expression's value (docs/adr/0108, D6 item 2).
    in_place_call_ok: std::cell::Cell<bool>,
    /// The map and set variables the `<foreach>`es the walk is inside walk:
    /// maps no `<sce:call>` in their bodies hands an algorithm to write in
    /// place (docs/adr/0108, D6 item 2).
    walked_maps: std::cell::RefCell<Vec<String>>,
    /// The id of the state whose content the walk is in, empty at document
    /// scope: where a refusal of an expression by a rule of the data model is
    /// placed, for an expression judged without its action.
    walk_state: std::cell::RefCell<String>,
    /// Who reads the payload of a `<send>`, where the build knows ([`Receivers`]).
    receivers: Receivers<'a>,
    /// Every record schema the document imports, by alias, whole: what a
    /// `<sce:lift>` reads a text as (docs/adr/0087), a schema that holds a list
    /// or a record included, which [`Self::schemas`] leaves out.
    lift_schemas: &'a std::collections::BTreeMap<String, crate::forge::model::EventSchemaModel>,
    /// The scope the document names its types in, each record with the
    /// document it is: what tells a lift's refusal record from another, and
    /// what the depth and the longest pointer of a record are folded in.
    type_scope: crate::forge::value_type::TypeScope,
    /// The text templates the document imports, by alias: what a
    /// `<sce:render>` renders (docs/adr/0087, section 3.1, item 6).
    text_templates:
        &'a std::collections::BTreeMap<String, crate::forge::text_template::ImportedTextTemplate>,
    /// The text codecs the document imports, by alias: what a
    /// `<sce:lift codec>` reads a text by (docs/adr/0163, D12).
    text_codecs: &'a std::collections::BTreeMap<String, crate::forge::text_lift::ImportedTextCodec>,
    /// The links the document imports ([`SCXMLModel::link_kinds`]): what a send
    /// over one reads the fields of the value its row encodes from
    /// (docs/adr/0111, D3).
    link_kinds: &'a [crate::model::LinkKind],
    /// The enum documents the document imports, by alias: what tells a value of
    /// an enum hole's enum from a value of another document's.
    enum_documents:
        &'a std::collections::BTreeMap<String, crate::forge::schema_revision::EnumDocument>,
    /// The marks of every record the document's types reach
    /// ([`crate::forge::sensitivity::Marks::of_statechart`]): what tells a
    /// read of a field a schema marks secret, the one value a secret field of
    /// a host request takes (docs/adr/0193, D6).
    marks: crate::forge::sensitivity::Marks,
    /// The aliases of the codecs the document imports: a call of the decode or
    /// the encode of one is refused by name where an expression is judged
    /// (docs/adr/0205, D7).
    codec_aliases: std::collections::BTreeSet<String>,
    /// What the judge proved of each graph the document declares
    /// (docs/adr/0165, D1), in document order: what a statement that names
    /// one is judged against.
    graphs: std::cell::RefCell<Vec<graph::JudgedGraph>>,
    /// What keeps the places too short for an address of an origin, where the
    /// document is judged for them ([`origin_stores::origin_stores`]).
    watch: Option<&'a origin_stores::Watch>,
}

/// The documents that read the payload of a `<send>` of this document, where the
/// build knows them: the document itself, which reads an event by the schema it
/// imports for it (a send to `#_internal`, and the schema a send declares its
/// payload by whatever its target), and each child session it starts, by the id
/// a `<send target="#_<id>">` names it by, which reads an event by the schema it
/// declares for it (docs/SCE_ACCEPTED_SUBSET.md §2.15, "Child sessions").
struct Receivers<'a> {
    /// The schemas this document imports, by the event each declares.
    own_schemas: &'a std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    /// The enums this document holds values of, by the name it holds each by
    /// ([`SCXMLModel::held_enums`]): what an enum field of one of its own schemas
    /// holds, and what an enum value of it is.
    own_enums: &'a std::collections::BTreeMap<String, crate::forge::model::EnumModel>,
    /// Each child session's id, with each document it may be (one, or a hybrid
    /// invoke's candidates) by name and what that document reads.
    children: std::collections::BTreeMap<String, Vec<(&'a str, &'a crate::model::ChildReceives)>>,
}

impl<'a> Receivers<'a> {
    fn of(
        model: &'a SCXMLModel,
        held_enums: &'a std::collections::BTreeMap<String, crate::forge::model::EnumModel>,
        own_schemas: &'a std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    ) -> Self {
        let mut children: std::collections::BTreeMap<String, Vec<_>> = Default::default();
        for invoke in model.states.values().flat_map(|s| s.invokes.iter()) {
            match invoke {
                Invoke::Scxml(info) => {
                    if let Some(receives) = &info.common.child_receives {
                        children
                            .entry(info.common.base.invoke_id.clone())
                            .or_default()
                            .push((info.common.child_name.as_str(), receives));
                    }
                }
                Invoke::Hybrid(info) => {
                    for candidate in &info.candidates {
                        if let Some(receives) = &candidate.child_receives {
                            children
                                .entry(info.common.base.invoke_id.clone())
                                .or_default()
                                .push((candidate.stem.as_str(), receives));
                        }
                    }
                }
                Invoke::MeshRpc(_) | Invoke::Unsupported(_) => {}
            }
        }
        Self {
            own_schemas,
            own_enums: held_enums,
            children,
        }
    }

    /// The child sessions a `<send>` to `target` (as written) is delivered to: a
    /// `#_<id>` that names the id of an invoke of this document. `#_internal`,
    /// `#_parent` and `#_scxml_<session>` name no child.
    fn children_of(&self, target: &str) -> &[(&'a str, &'a crate::model::ChildReceives)] {
        let id = target.trim().strip_prefix("#_").unwrap_or_default();
        if id.is_empty() || id == "internal" || id == "parent" || id.starts_with("scxml_") {
            return &[];
        }
        self.children.get(id).map(Vec::as_slice).unwrap_or(&[])
    }
}

/// A value a `<send>` carries, as a field that reads it holds it to: a value of an
/// enum, by the enum the sender holds it in, or a value of another type, with the
/// most bytes a text or a byte string can hold where a declaration states it
/// ([`declared_text_bound`]).
enum SentValue<'m> {
    Enum {
        alias: String,
        model: Option<&'m crate::forge::model::EnumModel>,
        /// An optional value of the enum (docs/adr/0055), which may be absent.
        optional: bool,
    },
    Typed {
        ty: InferredType,
        bound: Option<u32>,
    },
}

/// Why a field cannot hold a value a `<send>` carries ([`SentValue::misfit`]).
enum Misfit {
    /// The value is of a kind the field never holds: no delivery of it fits.
    Kind(String),
    /// The value is a text or a byte string whose declared bound is past the field's:
    /// a delivery past the field's bound is refused where it arrives.
    Bound(String),
}

impl SentValue<'_> {
    /// Why `field`, whose enum (when it holds one) is `field_enum`, cannot hold this
    /// value as it crosses — as text, a number or a truth value, an enum's value as
    /// the name its variant declares — or `None` when it can. The width of a number
    /// is held when the delivery is read, as every payload is; the kind of a value
    /// is the sender's to get right, since no delivery of it ever fits. So is the
    /// bound of a text or a byte string whose own bound is declared: a source that
    /// may hold more than the field is a send that is refused whenever it does, and
    /// the narrowing is the sender's to write (docs/adr/0050).
    fn misfit(
        &self,
        field: &crate::forge::model::EntryField,
        field_enum: Option<&crate::forge::model::EnumModel>,
    ) -> Option<Misfit> {
        use crate::forge::model::SceType;
        let declared = field.sce_type.as_attr();
        // A value of `T` sent to a field of `optional<T>` is present
        // (docs/adr/0055): it fits the field as it fits a field of `T`. An
        // optional value fits a field of `optional<T>` as its present value
        // fits one of `T`, and no field of `T`, which refuses an absent one.
        let present = field.sce_type.present_type();
        let sent_optional = match self {
            SentValue::Enum { optional, .. } => *optional,
            SentValue::Typed { ty, .. } => ty.is_optional(),
        };
        if sent_optional && field.sce_type.optional_elem().is_none() {
            let sent = match self {
                SentValue::Enum { alias, .. } => format!("an optional value of the enum `{alias}`"),
                SentValue::Typed { ty, .. } => ty.describe(),
            };
            return Some(Misfit::Kind(format!(
                "the value is {sent}, which may be absent, and the field is {declared}, which \
                 holds no absent value (send it with a default, `?? <value>`, or send its \
                 `.value` where a `!== null` test proves it present)"
            )));
        }
        match (self, present) {
            (SentValue::Enum { model, .. }, SceType::Enum(_)) => {
                let (Some(sent), Some(read)) = (model, field_enum) else {
                    return None;
                };
                crate::forge::schema_revision::enum_divergence(sent, read).map(|_| {
                    Misfit::Kind(format!(
                        "the value is of the enum `{}`, and the field holds `{}`, which does not \
                         declare the same variants with the same values (a value crosses as the \
                         name its variant declares, and a name the field's enum does not declare \
                         is refused when it arrives)",
                        sent.name, read.name
                    ))
                })
            }
            (SentValue::Enum { alias, .. }, _) => Some(Misfit::Kind(format!(
                "the value is of the enum `{alias}`, which crosses as the name its variant \
                 declares, and the field is {declared} (`{alias}.toNumber(value)` is the number \
                 its variant declares)"
            ))),
            (SentValue::Typed { ty, bound }, _) => {
                let ty = &ty.unwrap_optional();
                let want = InferredType::from_sce_type(present);
                // A text or a byte string the sender declares a bound for, past the
                // bound the field declares: refused unless the sender narrows it. A
                // text that lands in a field of bytes is its UTF-8 bytes, which its
                // bound counts (SCE_FORGE.md §3.4, "Typing convention").
                if let (InferredType::Str | InferredType::Bytes, Some(held), Some(max)) =
                    (want, *bound, field.max_size)
                {
                    let held_as_field =
                        *ty == want || (want == InferredType::Bytes && *ty == InferredType::Str);
                    if held_as_field && held > max {
                        let unit = if *ty == InferredType::Str {
                            "UTF-8 bytes"
                        } else {
                            "bytes"
                        };
                        return Some(Misfit::Bound(format!(
                            "the value may hold {held} {unit}, the bound its declaration states, \
                             and the field holds at most {max} (its sce:max-size)"
                        )));
                    }
                }
                let fits = match (want, *ty) {
                    (_, InferredType::Unknown) => true,
                    // An enum field reads the name of a variant, which no value of
                    // another type is.
                    (InferredType::Unknown, _) => !matches!(present, SceType::Enum(_)),
                    (want, got) if want.is_integer_like() => got.is_integer_like(),
                    (want, got) if want.is_numeric() => got.is_numeric(),
                    (InferredType::Bool, got) => got == InferredType::Bool,
                    (InferredType::Str, got) => got == InferredType::Str,
                    // A text stands as its UTF-8 bytes; a byte string stands for no
                    // text, since not every one is UTF-8.
                    (InferredType::Bytes, got) => {
                        matches!(got, InferredType::Bytes | InferredType::Str)
                    }
                    _ => true,
                };
                (!fits).then(|| {
                    Misfit::Kind(format!(
                        "the value is {}, and the field is {declared}",
                        ty.describe()
                    ))
                })
            }
        }
    }
}

impl<'a> Judge<'a> {
    /// The alias this document imports the schema of the event the transition is on
    /// under, which `_event.data` taken whole is a record of, whatever its fields hold.
    fn payload_alias(&self) -> Option<String> {
        let payload = self.payload_place.borrow();
        self.statechart_record_alias(payload.as_ref()?)
    }

    /// Whether `written` is the payload of the event the transition is on, taken
    /// whole, and the payload is of the schema `alias` names, which holds a
    /// composition: a value of the very record a map keeps at a key (docs/adr/0108,
    /// D12 rule 9). One of another schema is no such record whatever fields it
    /// declares, and one of entries is judged by them ([`Self::record_named`]).
    fn payload_is_composed(&self, written: &str, alias: &str) -> bool {
        written == crate::forge::event_schema_check::EVENT_DATA_PATH
            && !self.schemas.contains_key(alias)
            && self.payload_alias().as_deref() == Some(alias)
    }

    /// `expr` with each call of an algorithm that takes a record or a list rewritten
    /// into the call the rest of the judge reads ([`StaticScope::rewrite_state_calls`]).
    fn rewrite_state(
        &self,
        expr: &str,
    ) -> Result<crate::forge::type_ctx::StateRewrite, crate::forge::type_ctx::StateCallRefusal>
    {
        let loops = self.loop_records.borrow();
        let payload = self.payload_place.borrow();
        self.scope.rewrite_state_calls(
            expr,
            &crate::forge::type_ctx::StateContext::of(
                &self.scope.type_scope,
                &loops,
                payload.as_ref(),
            ),
        )
    }

    /// The alias of an imported algorithm that writes a map in place
    /// ([`crate::forge::type_ctx::StaticValueSignature::writes_in_place`]) that
    /// `expr` calls where no call of one stands: anywhere inside it, and as the
    /// whole of it but where a `<sce:call>` judges its `expr`
    /// ([`Self::in_place_call_ok`]). `None` for an expression that calls none,
    /// and for one that does not parse, which the judge refuses in its own
    /// words.
    fn in_place_call_in(&self, expr: &str) -> Option<String> {
        let (whole, others) = crate::forge::expr::called_names(expr).ok()?;
        let writes = |name: &str| {
            self.scope
                .value_callee(name)
                .and_then(|callee| callee.value.as_ref())
                .is_some_and(crate::forge::type_ctx::StaticValueSignature::writes_in_place)
        };
        others
            .into_iter()
            .find(|name| writes(name.as_str()))
            .or_else(|| whole.filter(|name| !self.in_place_call_ok.get() && writes(name.as_str())))
    }

    fn ctx<'c>(&self, payload: &'c [(String, crate::forge::value_path::Place)]) -> TypeCtx<'c>
    where
        'a: 'c,
    {
        self.scope.ctx(payload, self.enums)
    }

    /// `expr` judged against `expected`, refused at its own range.
    ///
    /// A `list<T>` variable is not a value an expression reads: it is filled
    /// by `<sce:append>`, emptied by `<sce:clear>`, measured by `len(…)`, and
    /// read by the host through the snapshot. Anything but the measure is
    /// refused here, the one place every expression of the document passes,
    /// before the scope — which types it as a list — is asked.
    fn expr(
        &self,
        ctx: &TypeCtx<'_>,
        expr: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
        expected: Expected,
    ) -> Result<InferredType, Located<ForgeError>> {
        self.expr_held(ctx, expr, spelling, expected)
            .map(|(ty, _)| ty)
    }

    /// [`Self::expr`], with the enum `expr` is a present value of, when it is
    /// one ([`Self::value_enum`]): the lattice types an enum value `Unknown`,
    /// so a place that tells it from a value of no type reads it here, off the
    /// expression as it was judged.
    fn expr_held(
        &self,
        ctx: &TypeCtx<'_>,
        expr: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
        expected: Expected,
    ) -> Result<(InferredType, Option<String>), Located<ForgeError>> {
        let place = |refusal: crate::forge::expr::Refusal| {
            Located::in_file(
                ExpressionSite::new(expr, spelling).place(refusal),
                self.diag_label,
            )
        };
        self.record_reads(expr);
        // A read of a view that has no one value, and of a page of one but where
        // an `<assign>` takes it whole (docs/adr/0194, D6).
        self.view_misread(expr, spelling)?;
        // A call of the decode or the encode of an imported codec, which no
        // backend lowers in a statechart yet, is refused by name before the
        // scope, which names no codec, is asked (docs/adr/0205, D7).
        crate::forge::codec_call::refuse_in_statechart(expr, &self.codec_aliases).map_err(place)?;
        // `_event.data` is the payload of the event the transition is on, read
        // through the schema that event declares. Everywhere else it names no
        // value of the machine: the data of an event without a schema (the
        // failure code of an `error.*` event, a refusal's reason) is text this
        // model has no type for, and an entry or an exit has no event. Such a
        // read was judged a value of no type, which fits every place, and
        // written into the generated machine as the author wrote it.
        if !self.payload_declared.get() && crate::forge::expr::references_event_data_lexically(expr)
        {
            return Err(self.rule_at(
                format!(
                    "a read of `_event.data` in the expression `{}`",
                    expr.trim()
                ),
                "no payload is in scope: `_event.data` is the payload of the event a transition \
                 is on, read there through the schema an import declares for that event, and an \
                 entry, an exit or a transition on an event no imported schema declares has none. \
                 Import a schema whose sce:event-name is the event's, or branch on the event's \
                 name",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                &self.walk_state.borrow(),
                expr.trim(),
            ));
        }
        // A call of an algorithm that writes a map in place is the statement
        // `<sce:call>`, the whole of its `expr`, and no value of any other
        // expression, which has no effect (docs/adr/0108, D6 item 2).
        if let Some(callee) = self.in_place_call_in(expr) {
            return Err(self.rule_at(
                format!("a call of `{callee}` in the expression `{}`", expr.trim()),
                &format!(
                    "`{callee}` writes a map in place, and an algorithm that does is called by \
                     the statement <sce:call expr=\"{callee}(…)\"/>, the whole of its expr, never \
                     in an expression, which has no effect"
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                &self.walk_state.borrow(),
                &callee,
            ));
        }
        // A record or a list a statechart hands an algorithm is named at the call, and
        // the call is judged with each such name replaced by a placeholder, once the
        // name is known to be a variable of the type the algorithm takes. What is
        // judged below is that rewritten expression; the author's is the one a refusal
        // is placed in.
        let state = self.rewrite_state(expr).map_err(|refusal| {
            place(
                crate::forge::error::ExprError::UnsupportedConstruct {
                    construct: format!("a call of `{}`: {}", refusal.callee, refusal.reason),
                    observed: Some(refusal.callee),
                }
                .at(None),
            )
        })?;
        // A record or a list an algorithm returns is the right side of the assignment
        // that holds it, and is no value anywhere else.
        let unfit = |callee: &str| {
            place(
                crate::forge::error::ExprError::UnsupportedConstruct {
                    construct: format!(
                        "the record or list `{callee}` returns, used as a value (it is taken \
                         whole by an <assign> to a variable of its type)"
                    ),
                    observed: Some(callee.to_string()),
                }
                .at(None),
            )
        };
        if let Some(callee) = self.scope.state_returning_call_used_as_value(expr) {
            return Err(unfit(&callee));
        }
        if !self.whole_state_call_ok.get() {
            if let Some(callee) = self
                .scope
                .whole_value_call(expr)
                .filter(|c| StaticScope::returns_state(c))
            {
                return Err(unfit(&callee.alias));
            }
        }
        // ... and so is a text or a byte string an algorithm returns
        // (docs/adr/0184, D1), judged by the call the author wrote, which an
        // adapter's rewrite names apart.
        let unheld_text = |callee: &crate::forge::type_ctx::StaticCallee| {
            place(
                crate::forge::error::ExprError::UnsupportedConstruct {
                    construct: format!(
                        "the {} `{}` returns, used as a value (it is taken whole by an \
                         <assign> to a variable of its type)",
                        returned_text_kind(callee),
                        callee.alias
                    ),
                    observed: Some(callee.alias.clone()),
                }
                .at(None),
            )
        };
        if let Some(callee) = self.scope.text_returning_call_used_as_value(expr) {
            return Err(unheld_text(callee));
        }
        if !self.whole_text_call_ok.get() {
            if let Some(callee) = self.scope.whole_text_call(expr) {
                return Err(unheld_text(callee));
            }
        }
        // A list, a map or a set named as an argument of an algorithm no
        // statechart calls is what a call that crossed would take whole
        // (docs/adr/0108, D6 item 4; docs/adr/0207, D6). The call is refused by
        // the slot the statechart cannot fill, in the words every call of such
        // an algorithm is refused in, before the name is judged as a value read
        // where none is: no call takes it, and that is why.
        if let Some((callee, why)) = self.scope.state_handed_to_no_callee(expr) {
            return Err(place(
                crate::forge::expr::host_only_call(&callee.alias, why, Some(callee.alias.clone()))
                    .at(None),
            ));
        }
        let expr = state.text.as_str();
        if let Some(list) = self.scope.list_read_as_value(expr) {
            return Err(place(list_read_refusal(&list)));
        }
        if let Some(map) = self.scope.map_read_as_value(expr) {
            return Err(place(map_read_refusal(&map)));
        }
        // A list an imported algorithm returns is taken whole into a list
        // variable and is no value anywhere else.
        if let Some(callee) = self.scope.list_returning_call_used_as_value(expr) {
            return Err(place(
                crate::forge::error::ExprError::UnsupportedConstruct {
                    construct: format!(
                        "the list `{callee}` returns, used as a value (it is taken whole by an \
                         <assign> to a list variable)"
                    ),
                    observed: Some(callee),
                }
                .at(None),
            ));
        }
        let ty = judge_into(expr, ctx, expected).map_err(place)?;
        // A whole union is typed `Unknown` too, so the slot cannot refuse it a
        // value's place either (docs/adr/0092, section 6.1): it is read through
        // its tag and the fields its tests prove, and taken whole only into a
        // variable of its union, which no place of a value type is.
        if let Expected::Slot(slot) = expected {
            let union = self
                .whole_place(ctx, expr)
                .filter(|held| holds_whole_union(&held.ty));
            if let Some(union) = union.filter(|_| slot != InferredType::Unknown) {
                return Err(place(
                    crate::forge::error::ExprError::UnsupportedConstruct {
                        construct: format!(
                            "`{}`, a value of `{}`, where a value of {} is expected (a union is \
                             read through its tag and the fields its tests prove, and is taken \
                             whole only into a variable of its union)",
                            expr.trim(),
                            union.ty,
                            slot.describe()
                        ),
                        observed: Some(expr.trim().to_string()),
                    }
                    .at(None),
                ));
            }
        }
        // An enum value is typed `Unknown`, so the slot cannot refuse it a
        // number's place: say here where it may stand and where it may not.
        let held = self.value_enum(ctx, expr).map_err(place)?;
        if let Some(alias) = &held {
            if let Expected::Slot(slot) = expected {
                // A place of an optional enum takes a value of the enum, which
                // [`Self::expr_of_optional_enum`] holds to the one it declares.
                if !matches!(
                    slot,
                    InferredType::Unknown
                        | InferredType::Optional(crate::forge::types::OptionalElem::Enum)
                ) {
                    return Err(place(
                        crate::forge::error::ExprError::UnsupportedConstruct {
                            construct: format!(
                                "a value of the enum `{alias}` where a number or a bool is expected \
                                 (`{alias}.toNumber(value)` is the number its variant declares)"
                            ),
                            observed: Some(expr.trim().to_string()),
                        }
                        .at(None),
                    ));
                }
            }
        }
        Ok((ty, held))
    }

    /// The enum `expr` is a value of ([`crate::forge::static_enum`]), refused
    /// when it uses one for what an enum value is not for.
    fn value_enum(
        &self,
        ctx: &TypeCtx<'_>,
        expr: &str,
    ) -> Result<Option<String>, crate::forge::expr::Refusal> {
        Ok(self.value_held(ctx, expr)?.present_enum())
    }

    /// The alias of the enum the variable, record field or loop's record item's
    /// field at `path` holds, if it holds one. A field of the payload is a place
    /// the one value type reaches ([`place_enum`]).
    fn enum_of(&self, path: &str) -> Option<String> {
        self.enum_vars.get(path).cloned().or_else(|| {
            self.loop_enum_paths
                .borrow()
                .iter()
                .find(|(held, _)| held == path)
                .map(|(_, alias)| alias.clone())
        })
    }

    /// The alias of the enum the optional variable, record field or loop's record
    /// item's field at `path` holds an optional value of
    /// (docs/adr/0055): the enum its present value, `<path>.value`, is a value
    /// of, for a path `ctx` types optional.
    fn optional_enum_of(&self, ctx: &TypeCtx<'_>, path: &str) -> Option<String> {
        if !ctx.lookup_var(path).is_optional() {
            return None;
        }
        self.enum_of(&crate::forge::static_enum::present_value_path(path))
    }

    /// What `expr` is as far as an enum goes ([`crate::forge::static_enum::Held`]),
    /// refused when it uses an enum value for what an enum value is not for.
    fn value_held(
        &self,
        ctx: &TypeCtx<'_>,
        expr: &str,
    ) -> Result<crate::forge::static_enum::Held, crate::forge::expr::Refusal> {
        crate::forge::static_enum::value_held(
            expr,
            ctx,
            &crate::forge::static_enum::EnumReading {
                var_alias: &|name| self.enum_of(name).or_else(|| place_enum(ctx, name)),
                calls: &|name| self.scope.call_enums(name),
            },
        )
    }

    /// The alias of the enum the variable, record field or payload field at
    /// `path` holds, for a value that crosses as data: [`Self::enum_of`] but
    /// for a record item of a loop, which has no wire spelling yet.
    fn enum_of_wire_value(&self, path: &str) -> Option<String> {
        self.enum_vars.get(path).cloned().or_else(|| {
            self.payload_enum_paths
                .borrow()
                .iter()
                .find(|(held, _)| held == path)
                .map(|(_, alias)| alias.clone())
        })
    }

    /// Opens the walk of a transition, whose event's payload `schema` is
    /// declared, to the payload: the enum fields it holds, each a value of the
    /// enum the schema names, and the schema itself, which `_event.data` taken
    /// whole is a record of. Each field names its enum as this document holds
    /// the enum document the schema imports (docs/adr/0054), so a value of it is
    /// compared and assigned with a value of that same document's enum alone.
    /// `whole` is the schema the event declares, if it declares one, whatever
    /// its fields hold, which the enum fields are read from
    /// ([`enum_field_aliases`]); `schema` is its view of one entry per field,
    /// absent for a schema that holds a composed field; `place` is the place
    /// `_event.data` names, as the walk's `TypeCtx` holds it ([`StaticScope::paths`]).
    fn open_payload(
        &self,
        schema: Option<&crate::forge::model::EntrySchema>,
        whole: Option<&crate::forge::model::EventSchemaModel>,
        place: Option<&crate::forge::value_path::Place>,
    ) {
        *self.payload_enum_paths.borrow_mut() = whole
            .map(|whole| enum_fields(crate::forge::event_schema_check::EVENT_DATA_PATH, whole))
            .unwrap_or_default();
        *self.payload_schema.borrow_mut() = schema.cloned();
        *self.payload_place.borrow_mut() = place.cloned();
        self.payload_declared.set(whole.is_some());
    }

    /// `expr`, which a variable declared `enum:<alias>` is to hold: a variant
    /// of that enum, another variable of it, or a conditional of the two.
    fn expr_of_enum(
        &self,
        ctx: &TypeCtx<'_>,
        expr: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
        alias: &str,
    ) -> Result<(), Located<ForgeError>> {
        let place = |refusal: crate::forge::expr::Refusal| {
            Located::in_file(
                ExpressionSite::new(expr, spelling).place(refusal),
                self.diag_label,
            )
        };
        use crate::forge::static_enum::Held;
        self.expr(ctx, expr, spelling, Expected::Hint(InferredType::Unknown))?;
        let observed = Some(expr.trim().to_string());
        match self.value_held(ctx, expr).map_err(place)? {
            Held::Enum(held) if held == alias => Ok(()),
            // A value that may be absent, or none, where one that never is is
            // declared (docs/adr/0055): what the place would hold has no answer.
            Held::Optional(held) => Err(place(
                crate::forge::error::ExprError::TypeMismatch {
                    expected: format!("a value of the enum `{alias}`"),
                    got: format!(
                        "an optional value of the enum `{held}`, which may be absent (read it \
                         with `??` and a default, or with `.value` where a `!== null` test \
                         proves it present)"
                    ),
                    observed,
                }
                .at(None),
            )),
            Held::Null => Err(place(
                crate::forge::error::ExprError::TypeMismatch {
                    expected: format!("a value of the enum `{alias}`"),
                    got: InferredType::Null.describe(),
                    observed,
                }
                .at(None),
            )),
            Held::Enum(_) | Held::Neither => Err(place(
                crate::forge::error::ExprError::UnsupportedConstruct {
                    construct: format!(
                        "a value that is not of the enum `{alias}` for a variable declared \
                         enum:{alias} (write `{alias}.<variant>`, or another variable of that enum)"
                    ),
                    observed,
                }
                .at(None),
            )),
        }
    }

    /// `expr`, which a place declared `optional<enum:<alias>>` is to hold
    /// (docs/adr/0055): `null`, a value of that enum, which is present, or an
    /// optional value of it.
    fn expr_of_optional_enum(
        &self,
        ctx: &TypeCtx<'_>,
        expr: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
        alias: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::static_enum::Held;
        let place = |refusal: crate::forge::expr::Refusal| {
            Located::in_file(
                ExpressionSite::new(expr, spelling).place(refusal),
                self.diag_label,
            )
        };
        self.expr(ctx, expr, spelling, Expected::Hint(InferredType::Unknown))?;
        match self.value_held(ctx, expr).map_err(place)? {
            Held::Null => Ok(()),
            Held::Enum(held) | Held::Optional(held) if held == alias => Ok(()),
            Held::Enum(_) | Held::Optional(_) | Held::Neither => Err(place(
                crate::forge::error::ExprError::UnsupportedConstruct {
                    construct: format!(
                        "a value that is neither `null` nor of the enum `{alias}` for a place \
                         declared optional<enum:{alias}> (write `{alias}.<variant>`, `null`, or \
                         another value of that enum)"
                    ),
                    observed: Some(expr.trim().to_string()),
                }
                .at(None),
            )),
        }
    }

    /// A variable declared `enum:<alias>`, or `optional<enum:<alias>>` as
    /// `holding` says: the enum is a closed set the document imports, and the
    /// variable starts at one of its variants, or absent where it is optional.
    fn enum_variable(
        &self,
        ctx: &TypeCtx<'_>,
        var: &Variable,
        alias: &str,
        enums: &std::collections::BTreeMap<String, crate::forge::model::EnumModel>,
        holding: EnumHolding,
    ) -> Result<(), Located<ForgeError>> {
        // An alias the parser admitted names an import; without sibling files
        // it has no enum here, and nothing to judge against.
        if let Some(model) = enums.get(alias) {
            // A machine holds a declared variant and nothing else; the open
            // set's value that no variant names has no type to be held in.
            if !model.strict_variants {
                let spelling = var.value_type_spelling.as_ref();
                let declared = var
                    .value_type
                    .as_ref()
                    .map_or_else(|| format!("enum:{alias}"), |t| t.as_attr());
                return Err(self.rule_at(
                    format!("<data id=\"{}\" sce:type=\"{declared}\">", var.id),
                    "a variable holds a closed enum: the enum declares \
                     sce:strict-variants=\"false\", which admits values no variant names",
                    spelling.map(|s| s.row()),
                    spelling.map(|s| s.col()),
                    "",
                    alias,
                ));
            }
        }
        // The parser refuses a `<data>` with no `expr` but for a test
        // component's module parameter, whose value is the suite's
        // (docs/SCE_TEST_PROFILE.md §11.5, §11.8): it starts at no value of the
        // document's, so there is no start to judge, as for a variable of any
        // other type; the enum it holds is held closed above all the same.
        if var.expr.trim().is_empty() {
            return Ok(());
        }
        let (expr, spelling) = (&var.expr, var.expr_spelling.as_ref());
        match holding {
            EnumHolding::Present => self.expr_of_enum(ctx, expr, spelling, alias),
            EnumHolding::Optional => self.expr_of_optional_enum(ctx, expr, spelling, alias),
        }
    }

    /// Note every name `expr` reads or calls ([`Judge::read`]).
    fn record_reads(&self, expr: &str) {
        if let Ok(names) = crate::forge::expr::read_identifiers(expr) {
            self.read.borrow_mut().extend(names);
        }
    }

    /// A string variable starts at a string literal that fits its bound. The
    /// machine is built with no error to raise (§scxml-4.9: there is no block
    /// to end yet), so a value that could fail to fit is refused where it is
    /// written, not carried over from another variable at run time.
    ///
    /// A variable whose bound is an open value starts at a literal the least
    /// that value admits holds (docs/adr/0206, D5 item 6): no guard runs before
    /// a variable starts, and an open must not fail on the document's own
    /// literal.
    fn string_start(&self, var: &Variable) -> Result<(), Located<ForgeError>> {
        let Some(capacity) = var.proved_capacity() else {
            return Ok(());
        };
        let Some(value_type) = var.value_type.as_ref() else {
            return Ok(());
        };
        // An optional text starts absent, or present at a literal that fits, as
        // a text does (docs/adr/0055).
        let present = match value_type.optional_elem() {
            Some(_) if is_null_literal(&var.expr) => return Ok(()),
            Some(elem) => elem.scalar(),
            None => value_type.scalar(),
        };
        let holder = match present {
            Some(crate::forge::model::SceType::String) => StringHolder::STRING_VARIABLE,
            // A byte string starts the same way, at a literal that fits.
            Some(crate::forge::model::SceType::Bytes) => StringHolder::BYTES_VARIABLE,
            _ => return Ok(()),
        };
        let declarer = var
            .open_bound()
            .map(|open| format!("the sce:range-min of `{}`", open.name));
        let holder = match &declarer {
            Some(declarer) => StringHolder {
                holder: holder.holder,
                bound: "least",
                declarer,
                unit: holder.unit,
                printable_ascii: holder.printable_ascii,
            },
            None => holder,
        };
        self.string_literal_fits(
            format!("<data id=\"{}\" expr=\"{}\">", var.id, var.expr),
            &var.expr,
            var.expr_spelling.as_ref(),
            capacity,
            holder,
        )?;
        if !value_type.is_regexp() {
            return Ok(());
        }
        // A regular expression starts at one (docs/adr/0149, D3): the literal is
        // read by RFC 9485's grammar and counted as `regexp(t)` of it is.
        crate::forge::expr::parse_to_ast(var.expr.trim())
            .and_then(|literal| match &literal.kind {
                crate::forge::expr::ExprKind::StringLit { value } => {
                    crate::forge::expr::judge_regexp_text(value, &literal, var.expr.trim())
                }
                _ => unreachable!("a text variable was held to start at a string literal"),
            })
            .map_err(|refusal| {
                Located::in_file(
                    ExpressionSite::new(&var.expr, var.expr_spelling.as_ref()).place(refusal),
                    self.diag_label,
                )
            })
    }

    /// A record's string (or byte-string) field starts at a literal that fits the
    /// `sce:max-size` its schema declares, for the reason a variable's does
    /// ([`Self::string_start`]).
    fn string_field_start(
        &self,
        construct: String,
        init: &crate::forge::model::RecordFieldInit,
        max_size: u32,
        holder: StringHolder<'_>,
    ) -> Result<(), Located<ForgeError>> {
        self.string_literal_fits(
            construct,
            &init.expr,
            init.expr_spelling.as_ref(),
            max_size,
            holder,
        )
    }

    /// `expr` is a string literal of at most `bound` UTF-8 bytes: the value a
    /// machine is built with, before there is a block to end or an error to
    /// raise for a value that does not fit.
    fn string_literal_fits(
        &self,
        construct: String,
        expr: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
        bound: u32,
        holder: StringHolder<'_>,
    ) -> Result<(), Located<ForgeError>> {
        let literal = match crate::forge::expr::parse_to_ast(expr).map(|ast| ast.kind) {
            Ok(crate::forge::expr::ExprKind::StringLit { value, .. }) => value,
            _ => {
                return Err(self.rule_at(
                    construct,
                    &format!(
                        "{} starts at a string literal: the machine is built with no error to \
                         raise for a value that does not fit its {}",
                        holder.holder, holder.bound
                    ),
                    spelling.map(|s| s.row()),
                    spelling.map(|s| s.col()),
                    "",
                    expr,
                ));
            }
        };
        // A byte string starts at printable ASCII, so that its bytes are the
        // literal's bytes on every engine.
        if holder.printable_ascii && crate::forge::expr::decode_bytes_literal(&literal).is_none() {
            return Err(self.rule_at(
                construct,
                &format!(
                    "{} starts at a literal of printable ASCII with no backslash, the one \
                     literal whose bytes every engine spells alike",
                    holder.holder
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                expr,
            ));
        }
        if literal.len() > bound as usize {
            return Err(self.rule_at(
                construct,
                &format!(
                    "the initial value is {} {}, past the {} of {bound} {} declares",
                    literal.len(),
                    holder.unit,
                    holder.bound,
                    holder.declarer
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                expr,
            ));
        }
        Ok(())
    }

    /// A record whose schema has a `string` or a `bytes` field holds it within the
    /// `sce:max-size` the schema writes, as a variable is held within its
    /// `sce:capacity` (docs/adr/0005, decisions 1 and 2); a field that declares
    /// none has no bound for the machine to keep, and no default stands in for
    /// one. Judged where the record is declared, in a variable or in the elements
    /// of a list.
    fn schema_strings_bounded(
        &self,
        var: &Variable,
        alias: &str,
        schema: &crate::forge::model::EntrySchema,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::model::SceType;
        // An optional text is bounded as the value it holds when present is
        // (docs/adr/0055).
        let Some(field) = schema.fields.iter().find(|f| {
            matches!(f.sce_type.present_type(), SceType::String | SceType::Bytes)
                && f.max_size.is_none()
        }) else {
            return Ok(());
        };
        let kind = match field.sce_type.present_type() {
            SceType::Bytes => "a byte string",
            _ => "a string",
        };
        let spelling = var.value_type_spelling.as_ref();
        Err(self.rule_at(
            format!("<data id=\"{}\"> of record:{alias}", var.id),
            &format!(
                "the field `{}` of record:{alias} is {kind} its schema does not bound: a \
                 record holds it within a bound, written as sce:max-size=\"N\" on the field",
                field.id
            ),
            spelling.map(|s| s.row()),
            spelling.map(|s| s.col()),
            "",
            &field.id,
        ))
    }

    /// An `<assign>` of `callee`'s list to the list variable `list`: the call's
    /// arguments are judged against the scalars it takes, its element is the
    /// list's own, and the list can hold as many as it may return — a machine
    /// holds the same list wherever it runs, so a bound that could be passed is
    /// refused when the document is built and not by an overflow later.
    fn list_from_call(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        list: &Variable,
        callee: &crate::forge::type_ctx::StaticCallee,
    ) -> Result<(), Located<ForgeError>> {
        let returned = callee
            .list_return
            .as_ref()
            .expect("whole_list_call answers a callee that returns a list");
        let place = |construct: String| {
            Located::in_file(
                ExpressionSite::new(&action.expr, action.spellings.get("expr")).place(
                    crate::forge::error::ExprError::UnsupportedConstruct {
                        construct,
                        observed: Some(action.expr.trim().to_string()),
                    }
                    .at(None),
                ),
                self.diag_label,
            )
        };
        // The list is taken whole, so the type the call returns fits the
        // variable's (docs/adr/0086, section 5.1): its element is the list's own,
        // and the list can hold as many as it may return.
        let returned_ty = crate::forge::value_type::ValueType::List {
            elem: Box::new(crate::forge::value_type::ValueType::Scalar(
                returned.elem.clone(),
            )),
            max: crate::forge::value_type::Bound::of(returned.max_size),
        };
        let names = StatechartNames {
            scope: Some(&self.scope.type_scope),
        };
        match list_fits(&returned_ty, list, &names) {
            Ok(()) => {}
            Err(misfit) if misfit.why == crate::forge::value_type::MisfitReason::OpenUnproved => {
                let written = action.expr.trim();
                return Err(self.open_bound_unproved(
                    format!("<assign location=\"{}\">", list.id),
                    "expr",
                    written,
                    misfit.sentence(written),
                    action.spellings.get("expr"),
                ));
            }
            Err(misfit) if misfit.why == crate::forge::value_type::MisfitReason::Bound => {
                return Err(place(format!(
                    "`{}` may return at most {} of {}, and `{}` holds at most {} (its \
                     sce:capacity)",
                    callee.alias,
                    returned.max_size,
                    returned.elem.as_attr(),
                    list.id,
                    list.capacity().unwrap_or(0)
                )));
            }
            Err(_) => {
                let held = list
                    .value_type
                    .as_ref()
                    .and_then(crate::forge::model::AlgorithmValueType::list_elem);
                return Err(place(match held {
                    Some(crate::forge::model::AlgorithmValueType::Scalar(held)) => format!(
                        "`{}` returns a list of {}, and `{}` holds {}",
                        callee.alias,
                        returned.elem.as_attr(),
                        list.id,
                        held.as_attr()
                    ),
                    _ => format!(
                        "`{}` returns a list of {}, and `{}` holds records",
                        callee.alias,
                        returned.elem.as_attr(),
                        list.id
                    ),
                }));
            }
        }
        let Some(elem) = crate::forge::types::ListElem::of(&returned.elem) else {
            return Err(place(format!(
                "`{}` returns a list of {}, which a list variable does not hold",
                callee.alias,
                returned.elem.as_attr()
            )));
        };
        self.expr(
            ctx,
            &action.expr,
            action.spellings.get("expr"),
            Expected::Slot(InferredType::List(elem)),
        )?;
        Ok(())
    }

    /// An `<assign>` of what `callee` returns, a record, a list or a map, to the
    /// variable `target` that holds a value of that type. The call is the whole of the right
    /// side; its arguments are judged by the rewrite every expression passes through
    /// ([`Self::expr`]), and the type returned has to be the variable's own.
    fn state_from_call(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        target: &Variable,
        callee: &crate::forge::type_ctx::StaticCallee,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::model::AlgorithmValueType;
        use crate::forge::type_ctx::StaticSlot;
        let value = callee
            .value
            .as_ref()
            .expect("whole_value_call answers a callee with a value signature");
        let place = |construct: String| {
            Located::in_file(
                ExpressionSite::new(&action.expr, action.spellings.get("expr")).place(
                    crate::forge::error::ExprError::UnsupportedConstruct {
                        construct,
                        observed: Some(action.expr.trim().to_string()),
                    }
                    .at(None),
                ),
                self.diag_label,
            )
        };
        let held = target.value_type.as_ref();
        let held_record = held.and_then(AlgorithmValueType::record_alias);
        let held_optional_record = held
            .and_then(AlgorithmValueType::optional_elem)
            .and_then(AlgorithmValueType::record_alias);
        let held_list = held.and_then(AlgorithmValueType::list_elem);
        let held_union = held.and_then(AlgorithmValueType::union_alias);
        let expected = match &value.ret {
            Some(StaticSlot::Record(returned)) if held_record == Some(returned.as_str()) => {
                InferredType::Unknown
            }
            // A union a call answers is taken whole into a union variable of the
            // same document (docs/adr/0092, section 6.1 item 7).
            Some(StaticSlot::Union(returned)) if held_union == Some(returned.alias.as_str()) => {
                InferredType::Unknown
            }
            // A map or a set a call answers is taken whole into a map variable
            // whose entries are its own (docs/adr/0108, D5); its bound is judged
            // below.
            Some(StaticSlot::Map(returned))
                if self.scope.map_argument(returned, &target.id).is_ok() =>
            {
                InferredType::Unknown
            }
            // An optional record a call answers is taken whole into an optional
            // record variable of its schema, and a record into one as a present
            // value (docs/adr/0055, step 9).
            Some(StaticSlot::OptionalRecord(returned))
                if held_optional_record == Some(returned.as_str()) =>
            {
                InferredType::Optional(crate::forge::types::OptionalElem::Record)
            }
            Some(StaticSlot::Record(returned))
                if held_optional_record == Some(returned.as_str()) =>
            {
                InferredType::Unknown
            }
            Some(StaticSlot::ScalarList(returned)) if matches!(held_list, Some(AlgorithmValueType::Scalar(elem)) if elem == returned) => {
                match crate::forge::types::ListElem::of(returned) {
                    Some(elem) => InferredType::List(elem),
                    None => {
                        return Err(place(format!(
                            "`{}` returns a list of {}, which a list variable does not hold",
                            callee.alias,
                            returned.as_attr()
                        )))
                    }
                }
            }
            Some(StaticSlot::RecordList(returned))
                if held_list.and_then(AlgorithmValueType::record_alias)
                    == Some(returned.as_str()) =>
            {
                InferredType::List(crate::forge::types::ListElem::of_value(
                    &crate::forge::value_type::ValueType::Record {
                        alias: returned.clone(),
                    },
                ))
            }
            Some(slot) => {
                return Err(place(format!(
                    "`{}` returns {}, which `{}` does not hold",
                    callee.alias,
                    match slot {
                        StaticSlot::Record(alias) => format!("a record of `{alias}`"),
                        StaticSlot::OptionalRecord(alias) => {
                            format!("an optional record of `{alias}`")
                        }
                        StaticSlot::ScalarList(t) => format!("a list of {}", t.as_attr()),
                        StaticSlot::RecordList(alias) => format!("a list of `{alias}`"),
                        StaticSlot::TextList(bound) => format!("a list of string[{bound}]"),
                        StaticSlot::Scalar(t) => format!("a {}", t.as_attr()),
                        StaticSlot::Optional(t) => {
                            format!("a value of optional<{}>", t.as_attr())
                        }
                        StaticSlot::Decimal(t) => format!("a {t}"),
                        StaticSlot::OptionalDecimal(t) => format!("a value of optional<{t}>"),
                        StaticSlot::Union(union) => format!("a union of `{}`", union.alias),
                        StaticSlot::Map(map) => format!("a {}", map.ty.as_attr()),
                    },
                    target.id
                )))
            }
            None => {
                return Err(place(format!("`{}` returns nothing", callee.alias)));
            }
        };
        // A machine holds the same list wherever it runs: a bound it could pass is
        // refused when the document is built and not by an overflow later.
        // The list the call returns is judged as the type it is, in the
        // statechart's names, against the variable's (docs/adr/0086, section 5.1);
        // its element was judged above, so what is left to refuse is its bound. A
        // bound is declared only beside a list return (`StaticValueSignature`).
        let returned = match (&value.ret, value.max_size) {
            (Some(StaticSlot::ScalarList(t)), Some(max)) => {
                Some((crate::forge::value_type::ValueType::Scalar(t.clone()), max))
            }
            (Some(StaticSlot::RecordList(alias)), Some(max)) => Some((
                crate::forge::value_type::ValueType::Record {
                    alias: alias.clone(),
                },
                max,
            )),
            _ => None,
        };
        if let Some((elem, max)) = returned {
            let returned = crate::forge::value_type::ValueType::List {
                elem: Box::new(elem),
                max: crate::forge::value_type::Bound::of(max),
            };
            let names = StatechartNames {
                scope: Some(&self.scope.type_scope),
            };
            if let Err(misfit) = list_fits(&returned, target, &names) {
                if misfit.why == crate::forge::value_type::MisfitReason::OpenUnproved {
                    let written = action.expr.trim();
                    return Err(self.open_bound_unproved(
                        format!("<assign location=\"{}\">", target.id),
                        "expr",
                        written,
                        misfit.sentence(written),
                        action.spellings.get("expr"),
                    ));
                }
                return Err(place(format!(
                    "`{}` may return at most {max}, and `{}` holds at most {} (its \
                     sce:capacity)",
                    callee.alias,
                    target.id,
                    target.capacity().unwrap_or(0)
                )));
            }
        }
        // ... and a map's the same way: the variable holds every entry the map
        // returned may hold, so a bound it could pass is refused here
        // (docs/adr/0108, D5).
        if let Some(StaticSlot::Map(returned)) = &value.ret {
            // docs/adr/0206, D5 item 1: a variable whose bound is an open value
            // holds on every open only as many as the least that value admits.
            if let Some(open) = target.open_bound() {
                if let Some(max) = returned.bound().filter(|max| *max > open.least) {
                    let written = action.expr.trim();
                    return Err(self.open_bound_unproved(
                        format!("<assign location=\"{}\">", target.id),
                        "expr",
                        written,
                        format!(
                            "`{}` may return a map of {max} entries, and `{}` holds at most \
                             `@{}`, which an open may give as few as {}",
                            callee.alias, target.id, open.name, open.least
                        ),
                        action.spellings.get("expr"),
                    ));
                }
            }
            let holds = target.capacity().unwrap_or(0);
            if let Some(max) = returned.bound().filter(|max| *max > holds) {
                return Err(place(format!(
                    "`{}` may return a map of {max} entries, and `{}` holds at most {holds} \
                     (its bound): declare it at least {max}",
                    callee.alias, target.id
                )));
            }
        }
        self.whole_state_call_ok.set(true);
        let judged = self.expr(
            ctx,
            &action.expr,
            action.spellings.get("expr"),
            Expected::Hint(expected),
        );
        self.whole_state_call_ok.set(false);
        judged.map(|_| ())
    }

    /// An `<assign>` of what `callee` returns, a text or a byte string, to the
    /// variable its location names (docs/adr/0184, D1): the variable holds a value
    /// of the same kind, and as many bytes as the call may return, since a machine
    /// holds the same text wherever it runs and a bound that could be passed is
    /// refused where the document is built, as a list's is
    /// ([`Self::list_from_call`]). The call's arguments are judged as any call's.
    fn text_from_call(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        callee: &crate::forge::type_ctx::StaticCallee,
    ) -> Result<(), Located<ForgeError>> {
        let location = action.location.trim();
        let returned = callee
            .returned_text()
            .expect("whole_text_call answers a callee that returns a text or a byte string");
        let kind = returned_text_kind(callee);
        let place = |construct: String| {
            Located::in_file(
                ExpressionSite::new(&action.expr, action.spellings.get("expr")).place(
                    crate::forge::error::ExprError::UnsupportedConstruct {
                        construct,
                        observed: Some(action.expr.trim().to_string()),
                    }
                    .at(None),
                ),
                self.diag_label,
            )
        };
        let held = self.scope.variables.iter().find(|v| {
            v.id == location
                && v.value_type
                    .as_ref()
                    .and_then(crate::forge::model::AlgorithmValueType::scalar)
                    .is_some_and(|ty| ty == returned)
        });
        let Some(variable) = held else {
            return Err(place(format!(
                "the {kind} `{}` returns, assigned to `{location}`, which is no {kind} \
                 variable (it is taken whole by an <assign> to a variable of its type)",
                callee.alias
            )));
        };
        if let (Some(max), Some(holds)) = (callee.ret_bound, variable.capacity()) {
            if max > holds {
                return Err(place(format!(
                    "`{}` may return a {kind} of {max} bytes, and `{location}` holds at most \
                     {holds}: declare it at least {max}",
                    callee.alias
                )));
            }
        }
        let slot = match returned {
            crate::forge::model::SceType::Bytes => InferredType::Bytes,
            _ => InferredType::Str,
        };
        self.whole_text_call_ok.set(true);
        let judged = self.expr(
            ctx,
            &action.expr,
            action.spellings.get("expr"),
            Expected::Slot(slot),
        );
        self.whole_text_call_ok.set(false);
        judged.map(|_| ())
    }

    /// The `list<T>` variable `name` names, if it names one.
    fn list_var(&self, name: &str) -> Option<&Variable> {
        self.scope.variables.iter().find(|v| {
            v.id == name.trim()
                && v.value_type
                    .as_ref()
                    .and_then(crate::forge::model::AlgorithmValueType::list_elem)
                    .is_some()
        })
    }

    /// The refusal of an `<sce:append>` whose `target` names no list variable,
    /// placed on `target` and naming the lists there are.
    fn not_a_list(&self, action: &Action, state: &str) -> Located<ForgeError> {
        self.no_target(
            action,
            state,
            "a list variable",
            &|ty: &crate::forge::model::AlgorithmValueType| ty.list_elem().is_some(),
        )
    }

    /// What an `<sce:append>` declares beside its value (docs/adr/0157, D4):
    /// `on-full`, when written, `refuse`, `drop-newest` or `evict-oldest`;
    /// `limit`, when written, an integer expression, the list's capacity for
    /// this append, read where the statement runs; and `outcome`, when written,
    /// a variable of the standard append outcome ([`APPEND_OUTCOME_DOCUMENT`]).
    /// A limit outside one to the list's bound is the run's to answer: it
    /// appends nothing and raises `error.execution`.
    fn append_policy(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let target = action.location.trim();
        let on_full = action.on_full.trim();
        if !on_full.is_empty() && crate::forge::model::QueueOnFull::from_word(on_full).is_none() {
            let spelling = action.spellings.get("on-full");
            return Err(self.rule_at(
                format!("<sce:append target=\"{target}\" on-full=\"{on_full}\">"),
                "on-full is what an append to a full list does: refuse (the default), which \
                 appends nothing, drop-newest, which drops the value, or evict-oldest, which \
                 removes the oldest elements to make room for it (docs/adr/0157, D4)",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                on_full,
            ));
        }
        let limit = action.limit.trim();
        if !limit.is_empty() {
            let spelling = action.spellings.get("limit");
            let ty = self.expr(ctx, limit, spelling, Expected::Hint(InferredType::Unknown))?;
            if !matches!(ty, InferredType::Int { .. } | InferredType::UntypedInt) {
                return Err(self.rule_at(
                    format!("<sce:append target=\"{target}\" limit=\"{limit}\">"),
                    &format!(
                        "limit is an integer expression, the most elements the list holds \
                         after this append, from one to its bound (docs/adr/0157, D4), and \
                         `{limit}` is a value of {}",
                        self.spelled_type(ctx, limit, ty)
                    ),
                    spelling.map(|s| s.row()),
                    spelling.map(|s| s.col()),
                    state,
                    limit,
                ));
            }
        }
        self.map_outcome(
            action,
            APPEND_OUTCOME_DOCUMENT,
            "appended, full, dropped, evicted",
            state,
        )
    }

    /// An `<sce:append>` whose `target` is no list variable: a list held at a
    /// key of a map, or in a field of a record held there (docs/adr/0108, D12
    /// rule 1, [`Self::written_through`]), `m[k]` and `m[k].tags`, takes the
    /// value appended as a list variable does: a record whole by the name of a
    /// record of its schema, and any other element as a scalar expression of its
    /// type. A `target` that names no list at all is refused naming the list
    /// variables there are.
    fn nested_append(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::value_type::ValueType;
        let place = match self.written_through(ctx, action, state) {
            Some(place) => place?,
            None => return Err(self.not_a_list(action, state)),
        };
        let element = match place.place.element() {
            Some(element) if !place.steps.is_empty() => element,
            _ => return Err(self.not_a_list(action, state)),
        };
        let spelling = action.spellings.get("expr");
        match &element.ty {
            ValueType::Record { alias } => {
                self.record_of("sce:append", &action.expr, spelling, alias, state)
            }
            other @ (ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Optional { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. }) => {
                let slot = other
                    .scalar()
                    .map_or(InferredType::Unknown, InferredType::from_sce_type);
                self.expr(ctx, &action.expr, spelling, Expected::Slot(slot))
                    .map(|_| ())
            }
        }
    }

    /// The refusal of an `<sce:put>` or an `<sce:remove>` whose `target` names
    /// no map or set variable (docs/adr/0108, D11).
    fn not_a_map(&self, action: &Action, state: &str) -> Located<ForgeError> {
        self.no_target(
            action,
            state,
            "a map or a set variable",
            &|ty: &crate::forge::model::AlgorithmValueType| ty.map_key().is_some(),
        )
    }

    /// The refusal of a statement whose `target` names no variable `holds`
    /// takes, `what` (`a list variable`), placed on `target` and naming the
    /// variables there are that it takes: an `<sce:append>`'s list, an
    /// `<sce:clear>`'s list, map or set, an `<sce:put>`'s or an
    /// `<sce:remove>`'s map or set (docs/adr/0108, D3).
    fn no_target(
        &self,
        action: &Action,
        state: &str,
        what: &str,
        holds: &dyn Fn(&crate::forge::model::AlgorithmValueType) -> bool,
    ) -> Located<ForgeError> {
        let held: Vec<&str> = self
            .scope
            .variables
            .iter()
            .filter(|v| v.value_type.as_ref().is_some_and(holds))
            .map(|v| v.id.as_str())
            .collect();
        let spelling = action.spellings.get("target");
        let element = action.action_type.trim_start_matches("sce_");
        Located::new(
            ScxmlSemanticError::StaticDatamodelRule {
                construct: format!("<sce:{element} target=\"{}\">", action.location),
                datamodel: Datamodel::SceStatic.as_str().to_string(),
                rule: if held.is_empty() {
                    format!("target names {what}, and this document declares none")
                } else {
                    format!("target names {what}: one of {}", held.join(", "))
                },
                state: state.to_string(),
                observed: (!action.location.is_empty()).then(|| action.location.clone()),
            }
            .into(),
            self.diag_label,
            spelling.map(|s| s.row()),
            spelling.map(|s| s.col()),
        )
    }

    /// An `<assign>` whose location is a map or set variable or a part of one
    /// (docs/adr/0108, D2 and D3); `None` for any other. An entry is written by
    /// `<sce:put>`, so a location that reads one (`faces[k]`,
    /// `faces[k].open`) is refused, naming the statement. The whole map takes
    /// only the whole of another map or set variable whose type it fits, a
    /// copy that cannot fail ([`list_fits`], the relation "fits" of
    /// docs/adr/0086, section 5.1), or the map an imported algorithm returns,
    /// the call the whole of the right side, when its entries are the
    /// variable's and the variable holds its bound (D5,
    /// [`Self::state_from_call`]); anything else is refused.
    fn map_assign(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
    ) -> Option<Result<(), Located<ForgeError>>> {
        let location = action.location.trim();
        let root = location.split(['.', '[']).next().unwrap_or(location).trim();
        let (map, _) = self.scope.map_variable(root)?;
        let refuse = |attr: &str, construct: String, observed: &str| {
            let text = if attr == "location" {
                &action.location
            } else {
                &action.expr
            };
            Located::in_file(
                ExpressionSite::new(text, action.spellings.get(attr)).place(
                    crate::forge::error::ExprError::UnsupportedConstruct {
                        construct,
                        observed: Some(observed.to_string()),
                    }
                    .at(None),
                ),
                self.diag_label,
            )
        };
        if root != location {
            return Some(Err(refuse(
                "location",
                format!(
                    "an assignment to `{location}`, a part of an entry of the map `{root}` (an \
                     entry is written whole by <sce:put> and removed by <sce:remove>)"
                ),
                location,
            )));
        }
        let written = action.expr.trim();
        let whole = |why: String| {
            refuse(
                "expr",
                format!(
                    "an assignment to the whole map `{location}` from `{written}`{why} (a map \
                     takes whole only another map variable whose type it fits, and is written \
                     by <sce:put> and <sce:remove> and emptied by <sce:clear>)"
                ),
                written,
            )
        };
        if let Some(callee) = self
            .scope
            .whole_value_call(written)
            .filter(|c| StaticScope::returns_state(c))
        {
            return Some(self.state_from_call(ctx, action, map, callee));
        }
        let Some(held) = self
            .scope
            .map_variable(written)
            .and_then(|(source, _)| crate::forge::value_path::variable_place(source))
        else {
            // A map or a set held at a key (`m[k]`), or bound by a loop over a
            // map of them, is taken whole only into a variable of exactly its
            // type (docs/adr/0108, D12 rule 6): widening a nested value between
            // two bounds is not decided.
            let Some(at) = self
                .whole_place(ctx, written)
                .filter(crate::forge::value_path::Place::is_keyed)
            else {
                return Some(Err(whole(String::new())));
            };
            let exact =
                crate::forge::value_path::variable_place(map).is_some_and(|to| to.ty == at.ty);
            if !exact {
                return Some(Err(whole(format!(
                    ": `{written}` is a value of `{}`, and a map or a set held at a key is taken \
                     whole only into a variable of exactly its type (docs/adr/0108, D12 rule 6)",
                    at.ty
                ))));
            }
            return Some(
                self.expr(
                    ctx,
                    written,
                    action.spellings.get("expr"),
                    Expected::Hint(InferredType::Unknown),
                )
                .map(|_| ()),
            );
        };
        Some(
            list_fits(
                &held.ty,
                map,
                &StatechartNames {
                    scope: Some(&self.scope.type_scope),
                },
            )
            .map_err(|misfit| {
                if misfit.why == crate::forge::value_type::MisfitReason::OpenUnproved {
                    self.open_bound_unproved(
                        format!("<assign location=\"{location}\">"),
                        "expr",
                        written,
                        misfit.sentence(written),
                        action.spellings.get("expr"),
                    )
                } else {
                    whole(format!(": {}", misfit.sentence(written)))
                }
            }),
        )
    }

    /// A `<sce:call>` (docs/adr/0108, D6 item 2): `expr` is one call, written
    /// whole, of an imported algorithm that writes a map in place; each argument
    /// it writes in place is the name of a map or a set variable whose entries
    /// are the parameter's ([`StaticScope::map_argument`]), and not the map a
    /// `<foreach>` around the call walks; no map is named twice in the call; and
    /// `location`, when written, takes what the algorithm returns by the rule an
    /// `<assign>` of that value follows, judged by the `<assign>`'s own judge. A
    /// `location` on an algorithm that returns nothing is refused, and a call
    /// with none drops the value. Each refusal here is
    /// `scxml/static-datamodel-rule`; what the `<assign>` judge and the
    /// expression judge refuse is refused in their words.
    fn call(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::expr::ArgShape;
        use crate::forge::type_ctx::StaticSlot;
        let written = action.expr.trim();
        let location = action.location.trim();
        let refused = |attr: &str, rule: &str, observed: &str| {
            let spelling = action
                .spellings
                .get(attr)
                .or_else(|| action.spellings.get("expr"));
            self.rule_at(
                format!("<sce:call expr=\"{written}\">"),
                rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                observed,
            )
        };
        let one_call = "a <sce:call> calls one algorithm the document imports, and its expr is \
                        that call written whole: `Algorithm(a, b)`";
        let Ok((Some(alias), _)) = crate::forge::expr::called_names(written) else {
            return Err(refused("expr", one_call, written));
        };
        let Some(callee) = self
            .scope
            .callees
            .iter()
            .find(|c| c.alias == alias && c.kind.is_algorithm())
        else {
            return Err(refused("expr", one_call, &alias));
        };
        let Some(value) = callee.value.as_ref().filter(|v| v.writes_in_place()) else {
            let why = match &callee.host_only {
                Some(why) => format!("`{alias}` is no algorithm a statechart calls: {why}"),
                None => format!(
                    "a <sce:call> calls an algorithm that writes a map in place (an inout \
                     parameter), and `{alias}` writes none: call it in an expression, as the \
                     value of an <assign> or a guard"
                ),
            };
            return Err(refused("expr", &why, &alias));
        };
        // A call of the wrong number of arguments is refused by the expression
        // judge below, in its own words.
        let site = crate::forge::expr::call_sites(written, &|name| name == alias)
            .ok()
            .and_then(|sites| sites.into_iter().next())
            .filter(|site| site.args.len() == value.params.len());
        if let Some(site) = site {
            let walked = self.walked_maps.borrow();
            let mut maps_named: Vec<&str> = Vec::new();
            for (slot, arg) in value.params.iter().zip(&site.args) {
                let name = match &arg.shape {
                    ArgShape::Name(name) => Some(name.as_str()),
                    _ => None,
                };
                if let StaticSlot::Map(map) = slot {
                    if map.inout {
                        let Some(name) = name else {
                            let argument = written[arg.span.clone()].trim();
                            return Err(refused(
                                "expr",
                                &format!(
                                    "each argument `{alias}` writes in place is the name of a map \
                                     or a set variable, and `{argument}` is not one"
                                ),
                                argument,
                            ));
                        };
                        // docs/adr/0206, D5 item 5: the algorithm's writes into the
                        // map were proved at the bounds of its own instance, which a
                        // bound inside the map that is an open value is none of; the
                        // map's own count, at which its puts answer `full`, is lent
                        // as any map's is.
                        if let Some((variable, ty)) = self.scope.map_variable(name) {
                            let own = usize::from(variable.open_bound().is_some());
                            let inner = ty.open_values_named().get(own).map(|n| n.to_string());
                            if let Some(inner) = inner {
                                let spelling = action.spellings.get("expr");
                                return Err(Located::new(
                                    crate::forge::error::ValidationError::OpenBoundMisplaced {
                                        element: format!("<sce:call expr=\"{written}\">"),
                                        attr: "expr".to_string(),
                                        value: name.to_string(),
                                        rule: format!(
                                            "`{name}` holds values bounded by the open value \
                                             `@{inner}`, and `{alias}` writes the map in place \
                                             at the bounds its own instance proves, which an \
                                             open value is none of (docs/adr/0206, D5)"
                                        ),
                                    }
                                    .into(),
                                    self.diag_label,
                                    spelling.map(|s| s.row()),
                                    spelling.map(|s| s.col()),
                                ));
                            }
                        }
                        self.scope.map_argument(map, name).map_err(|why| {
                            refused(
                                "expr",
                                &format!(
                                    "each argument `{alias}` writes in place is a map or a set \
                                     variable whose key and value are the parameter's: {why}"
                                ),
                                name,
                            )
                        })?;
                        if walked.iter().any(|walked_map| walked_map == name) {
                            return Err(refused(
                                "expr",
                                &format!(
                                    "a <foreach> around the call walks `{name}` as it was when \
                                     the loop began, and a call that wrote it in place would \
                                     change it under the walk: hand the algorithm a map no loop \
                                     around the call walks"
                                ),
                                name,
                            ));
                        }
                    }
                }
                if let Some(name) = name.filter(|name| self.scope.map_variable(name).is_some()) {
                    if maps_named.contains(&name) {
                        return Err(refused(
                            "expr",
                            &format!(
                                "no map or set is named twice in one call, since a map the \
                                 algorithm writes in place is no view another of its arguments \
                                 may hold: `{name}` is named twice"
                            ),
                            name,
                        ));
                    }
                    maps_named.push(name);
                }
            }
        }
        // What the call returns is taken as an `<assign>` takes that value, or
        // dropped; either way the call is the one expression that may call it.
        self.in_place_call_ok.set(true);
        let judged = if location.is_empty() {
            // An algorithm that returns nothing is no value of an expression,
            // so the call is judged where each way of making it answers what
            // the statement drops ([`crate::forge::type_ctx::statement_sig`]).
            let mut statement = ctx.clone();
            if value.ret.is_none() {
                if let Some(sig) = crate::forge::type_ctx::statement_sig(callee) {
                    for made in self
                        .scope
                        .state_calls()
                        .iter()
                        .filter(|made| made.alias == alias)
                    {
                        statement.insert_func(made.name.as_str(), sig.clone());
                    }
                }
            }
            self.whole_state_call_ok.set(true);
            let judged = self
                .expr(
                    &statement,
                    written,
                    action.spellings.get("expr"),
                    Expected::Hint(InferredType::Unknown),
                )
                .map(|_| ());
            self.whole_state_call_ok.set(false);
            judged
        } else if value.ret.is_none() {
            Err(refused(
                "location",
                &format!(
                    "location takes what the algorithm returns, and `{alias}` returns nothing: \
                     write the call with no location"
                ),
                location,
            ))
        } else {
            let assign = Action {
                action_type: "assign".to_string(),
                ..action.clone()
            };
            self.action(ctx, &assign, state)
        };
        self.in_place_call_ok.set(false);
        judged
    }

    /// An `<sce:put>` (docs/adr/0108, D3, D4 and D12): `target` a map or set
    /// variable, or a map or a set held at a key of one
    /// ([`Self::written_map`]); `key` a key of it ([`Self::key_of`]); `expr`
    /// the value put at the key, required of a map of a value of one entry and
    /// refused on a set, whose entries carry none: a scalar expression for a
    /// value of a number, a bool, a text or a byte string, a value of the enum
    /// for an enum, and the name of a record of the schema for a record, as
    /// `<sce:append>` takes a record. A value that is a map, a set or a list
    /// (D12 rule 4) is the empty one where `expr` is left out, which replaces
    /// the value at a key that is present, and otherwise the variable `expr`
    /// names, of exactly the value's type, copied whole. `outcome`, when
    /// written, is a variable of the standard put outcome
    /// ([`PUT_OUTCOME_DOCUMENT`]), what the inner map did for a put through a
    /// nested place (D12 rule 5).
    fn put(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::value_type::ValueType;
        let place = self.written_map(ctx, action, state)?;
        let target = action.location.trim();
        let spelling = action.spellings.get("expr");
        let written = action.expr.trim();
        let rule = |rule: String| {
            self.rule_at(
                format!("<sce:put target=\"{target}\">"),
                &rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            )
        };
        match place.place.map_value() {
            Some(value) if value.ty.is_container() => {
                let exact = written.is_empty()
                    || self
                        .scope
                        .variables
                        .iter()
                        .find(|v| v.id == written)
                        .and_then(crate::forge::value_path::variable_place)
                        .is_some_and(|held| held.ty == value.ty);
                if !exact {
                    return Err(rule(format!(
                        "a put into `{target}`, whose value is `{ty}`, names no expr to put the \
                         empty one, or a variable of exactly `{ty}`, copied whole \
                         (docs/adr/0108, D12 rule 4)",
                        ty = value.ty
                    )));
                }
            }
            Some(value) => {
                if written.is_empty() {
                    return Err(rule(format!(
                        "a put into the map `{target}` names the value it puts at the key: expr, \
                         a value of `{}`",
                        value.ty
                    )));
                }
                match &value.ty {
                    // A record that holds a composition, whose schema is of no
                    // entries, is the payload where the event's schema is the
                    // record's own.
                    ValueType::Record { alias } if self.payload_is_composed(written, alias) => {}
                    ValueType::Record { alias } => {
                        self.record_named("sce:put", "expr", written, spelling, alias, state)?;
                    }
                    ValueType::Scalar(crate::forge::model::SceType::Enum(reference)) => {
                        self.expr_of_enum(ctx, written, spelling, &reference.alias)?;
                    }
                    other @ (ValueType::Scalar(_)
                    | ValueType::Text { .. }
                    | ValueType::Regexp { .. }
                    | ValueType::Bytes { .. }
                    | ValueType::Optional { .. }
                    | ValueType::Union { .. }
                    | ValueType::List { .. }
                    | ValueType::Map { .. }
                    | ValueType::Set { .. }
                    | ValueType::Decimal(_)
                    | ValueType::Param { .. }
                    | ValueType::JsonObject(_)
                    | ValueType::Inductive { .. }) => {
                        let slot = other
                            .scalar()
                            .map_or(InferredType::Unknown, InferredType::from_sce_type);
                        self.expr(ctx, written, spelling, Expected::Slot(slot))?;
                    }
                }
            }
            None if !written.is_empty() => {
                return Err(rule(format!(
                    "the set `{target}` holds keys that carry no value, so a put into it names the \
                     key alone and takes no expr"
                )));
            }
            None => {}
        }
        self.map_outcome(
            action,
            PUT_OUTCOME_DOCUMENT,
            "inserted, replaced, full",
            state,
        )
    }

    /// An `<sce:remove>` (docs/adr/0108, D3, D4 and D12): `target` a map or set
    /// variable, or a map or a set held at a key of one
    /// ([`Self::written_map`]), `key` a key of it ([`Self::key_of`]), no
    /// value, and `outcome`, when written, a variable of the standard remove
    /// outcome ([`REMOVE_OUTCOME_DOCUMENT`]).
    fn remove(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        self.written_map(ctx, action, state)?;
        let target = action.location.trim();
        let written = action.expr.trim();
        if !written.is_empty() {
            let spelling = action.spellings.get("expr");
            return Err(self.rule_at(
                format!("<sce:remove target=\"{target}\">"),
                &format!(
                    "a remove from `{target}` names the key of the entry it removes, and takes no \
                     expr"
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            ));
        }
        self.map_outcome(action, REMOVE_OUTCOME_DOCUMENT, "removed, absent", state)
    }

    /// The map or the set an `<sce:put>` or an `<sce:remove>` writes
    /// ([`Self::written_through`]), and its `key` judged as a key of it
    /// ([`Self::key_of`]). A `target` that starts at no map or set variable is
    /// refused naming the variables there are ([`Self::not_a_map`]), and one that
    /// reaches a value that is no map or set, naming that value's type.
    fn written_map(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<crate::forge::type_ctx::MapPlace<'_>, Located<ForgeError>> {
        let Some(place) = self.written_through(ctx, action, state) else {
            return Err(self.not_a_map(action, state));
        };
        let place = place?;
        let Some(key) = place.place.map_key() else {
            let element = action.action_type.trim_start_matches("sce_");
            let target = action.location.trim();
            let at = action.spellings.get("target");
            return Err(self.rule_at(
                format!("<sce:{element} target=\"{target}\">"),
                &format!(
                    "target names a map or a set, and `{target}` is a value of `{}`, which holds \
                     no entry at a key",
                    place.place.ty
                ),
                at.map(|s| s.row()),
                at.map(|s| s.col()),
                state,
                target,
            ));
        };
        self.key_of(
            ctx,
            action,
            &action.key,
            action.spellings.get("key"),
            &key,
            state,
        )?;
        Ok(place)
    }

    /// The place a statement's `target` writes through a map or set variable
    /// (docs/adr/0108, D12 rule 1, [`StaticScope::map_place`]): the variable
    /// itself, or a value held at a key of one and a field of a record held
    /// there, `m[k]`, `m[k][k2]`, `m[k].tags`. Each key on the way is judged
    /// as a key of the map it keys ([`Self::key_of`]), and none may read the
    /// variable the statement writes through: each key is evaluated once,
    /// before anything is written, as the key of a record's copy may not name
    /// the record being written. A step that reaches nothing a statement writes
    /// through (an index of a list, a key of a set) is refused, saying which.
    /// `None` for a `target` that starts at no map or set variable.
    fn written_through(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Option<Result<crate::forge::type_ctx::MapPlace<'_>, Located<ForgeError>>> {
        let element = action.action_type.trim_start_matches("sce_");
        let target = action.location.trim();
        let spelling = action.spellings.get("target");
        let refuse = |rule: &str| {
            self.rule_at(
                format!("<sce:{element} target=\"{target}\">"),
                rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                target,
            )
        };
        let place = match self.scope.map_place(target)? {
            Ok(place) => place,
            Err(why) => return Some(Err(refuse(&why))),
        };
        let root = place.variable.id.as_str();
        for step in &place.steps {
            let crate::forge::type_ctx::PlaceStep::Key { key, map } = step else {
                continue;
            };
            if names_identifier(key, root) {
                return Some(Err(refuse(&format!(
                    "the key `{key}` reads `{root}`, which the statement writes through: each \
                     key of a target is evaluated once, before anything is written, and reads \
                     no part of the variable written (docs/adr/0108, D12 rule 1): take the key \
                     into a variable first"
                ))));
            }
            let Some(keyed) = map.map_key() else {
                continue;
            };
            if let Err(refusal) = self.key_of(ctx, action, key, spelling, &keyed, state) {
                return Some(Err(refusal));
            }
        }
        Some(Ok(place))
    }

    /// The key `written` of a statement's entry, or of a step of its target,
    /// judged as a value of the key `key` of a map or a set (docs/adr/0108, D3)
    /// is, as an assignment to a place of the key's type is: a scalar
    /// expression for a number, a bool, a text or a byte string, a value of the
    /// enum for an enum, and the name of a record of the schema (a record
    /// variable, the item or key of a `<foreach>`, the payload) for a record,
    /// which nothing in an expression makes. A statement that names no key is
    /// refused at its `target`.
    fn key_of(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        written: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
        key: &crate::forge::value_path::Place,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::value_type::ValueType;
        let element = format!("sce:{}", action.action_type.trim_start_matches("sce_"));
        let written = written.trim();
        if written.is_empty() {
            let target = action.location.trim();
            let at = action.spellings.get("target");
            return Err(self.rule_at(
                format!("<{element} target=\"{target}\">"),
                &format!(
                    "a <{element}> names the key of the entry it writes: key, a value of `{}`",
                    key.ty
                ),
                at.map(|s| s.row()),
                at.map(|s| s.col()),
                state,
                target,
            ));
        }
        match &key.ty {
            ValueType::Record { alias } => {
                self.record_named(&element, "key", written, spelling, alias, state)
            }
            ValueType::Scalar(crate::forge::model::SceType::Enum(reference)) => {
                self.expr_of_enum(ctx, written, spelling, &reference.alias)
            }
            other @ (ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Bytes { .. }
            | ValueType::Optional { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. }) => {
                let slot = other
                    .scalar()
                    .map_or(InferredType::Unknown, InferredType::from_sce_type);
                self.expr(ctx, written, spelling, Expected::Slot(slot))
                    .map(|_| ())
            }
        }
    }

    /// The `outcome` of an `<sce:put>` or an `<sce:remove>` (docs/adr/0108,
    /// D4), or of an `<sce:append>` (docs/adr/0157, D4): none, or the name of a
    /// variable of the standard enum `document`, imported as any enum is, whose
    /// variants are `variants`. The statement writes what it did there, a full
    /// map or list among it, and raises nothing.
    fn map_outcome(
        &self,
        action: &Action,
        document: &str,
        variants: &str,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let written = action.outcome.trim();
        if written.is_empty() {
            return Ok(());
        }
        let alias = self
            .scope
            .variables
            .iter()
            .find(|v| v.id == written)
            .and_then(|v| v.value_type.as_ref())
            .and_then(crate::forge::model::AlgorithmValueType::scalar)
            .and_then(|t| match t {
                crate::forge::model::SceType::Enum(reference) => Some(reference.alias.as_str()),
                _ => None,
            });
        let standard = alias
            .and_then(|alias| self.enum_documents.get(alias))
            .is_some_and(|held| held.key == document);
        if standard {
            return Ok(());
        }
        let element = format!("sce:{}", action.action_type.trim_start_matches("sce_"));
        let named = match self.scope.variables.iter().find(|v| v.id == written) {
            Some(var) => format!(
                "`{written}` is a variable of `{}`",
                var.value_type
                    .as_ref()
                    .map(crate::forge::model::AlgorithmValueType::as_attr)
                    .unwrap_or_default()
            ),
            None => format!("`{written}` names no variable of the document"),
        };
        let spelling = action.spellings.get("outcome");
        Err(self.rule_at(
            format!("<{element} outcome=\"{written}\">"),
            &format!(
                "{named}, and outcome names a variable of the standard enum {document} \
                 ({variants}), imported as any enum is (<sce:import kind=\"enum\" \
                 src=\"{document}\" as=\"…\"/>) and declared sce:type=\"enum:…\""
            ),
            spelling.map(|s| s.row()),
            spelling.map(|s| s.col()),
            state,
            written,
        ))
    }

    /// A `<sce:lift>` (docs/adr/0087, section 2.1): `schema` an imported event
    /// schema whose fields are each one entry; `location` a variable of
    /// `record:R` or `optional<record:R>`, `R` the document `schema` names;
    /// `refusal` another variable, of `optional<record:L>`, `L` the standard
    /// refusal document; `text` the name of a bounded text, present where it is
    /// read; and the longest pointer into `R` no longer than the refusal's
    /// `path` holds. Each refusal is placed on the attribute that breaks it.
    fn lift(&self, ctx: &TypeCtx<'_>, action: &Action) -> Result<(), Located<ForgeError>> {
        use crate::forge::error::ValidationError;
        use crate::forge::value_type::ValueType;
        let located = |error: ForgeError, attr: &str| {
            let spelling = action.spellings.get(attr);
            Located::new(
                error,
                self.diag_label,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
            )
        };
        let variable = |name: &str| self.scope.variables.iter().find(|v| v.id == name);
        let type_of = |var: &Variable| {
            var.value_type
                .as_ref()
                .map(|t| t.as_attr())
                .unwrap_or_default()
        };

        // What reads the text: the grammar of an imported text codec
        // (docs/adr/0163, D12), or an event schema or a union the document
        // imports (docs/adr/0087, section 2.1); the parser refused a lift that
        // names both.
        let codec_alias = action.lift_codec.trim();
        let text_codec = if codec_alias.is_empty() {
            None
        } else {
            match self.text_codecs.get(codec_alias) {
                Some(imported) => Some(imported),
                None => {
                    return Err(located(
                        ValidationError::InvalidAttribute {
                            element: "<sce:lift>".to_string(),
                            attr: "codec".to_string(),
                            value: codec_alias.to_string(),
                            allowed: self.text_codecs.keys().cloned().collect(),
                        }
                        .into(),
                        "codec",
                    ))
                }
            }
        };
        let location = action.location.trim();
        let schema = action.lift_schema.trim();
        // docs/adr/0153, D3: a text grants nothing, so a handle read off one
        // names no blob its reader holds.
        let taken = variable(location).and_then(crate::forge::value_path::variable_place);
        if let Some(place) = taken {
            if crate::forge::blob_ref::reaches(&self.scope.type_scope, &place.ty) {
                return Err(located(
                    ValidationError::BlobReference {
                        element: "<sce:lift>".into(),
                        attr: "location".into(),
                        value: location.into(),
                        rule: format!(
                            "its type {} reaches a reference, and a text grants none: a machine \
                             holds a reference a client, a host operation or another session \
                             handed it",
                            place.ty
                        ),
                    }
                    .into(),
                    "location",
                ));
            }
        }
        if let Some(imported) = text_codec {
            // The location: a variable of the type the codec reads, or of an
            // optional one, that type named in the codec's own document and
            // the variable's in this one.
            let read_type = |t: &crate::forge::model::AlgorithmValueType| -> bool {
                use crate::forge::model::AlgorithmValueType as Written;
                let named = match t {
                    Written::Record { alias } => ValueType::Record {
                        alias: alias.clone(),
                    },
                    Written::Union { alias } => ValueType::Union {
                        alias: alias.clone(),
                    },
                    Written::Scalar(scalar @ crate::forge::model::SceType::Enum(_)) => {
                        ValueType::Scalar(scalar.clone())
                    }
                    _ => return false,
                };
                crate::forge::grammar::same_type(
                    &named,
                    &self.type_scope,
                    &imported.value_type,
                    &imported.scope,
                )
            };
            let location_fits = variable(location)
                .and_then(|var| var.value_type.as_ref())
                .is_some_and(|t| read_type(t.optional_elem().unwrap_or(t)));
            if !location_fits {
                let wanted = format!(
                    "the type codec '{}' reads ({}, as its document names it) or an optional \
                     of it",
                    imported.model.name, imported.value_type
                );
                let detail = match variable(location) {
                    Some(var) => format!(
                        "names a variable of {}, and a lift replaces a variable of {wanted} whole",
                        type_of(var)
                    ),
                    None => format!(
                        "names no variable of the document, and a lift replaces a variable of \
                         {wanted} whole"
                    ),
                };
                return Err(located(
                    ValidationError::LiftLocation {
                        attr: "location".to_string(),
                        value: location.to_string(),
                        detail,
                    }
                    .into(),
                    "location",
                ));
            }
        } else {
            // The schema: an event schema the document imports, or a union it
            // imports, whose value a lift puts into a union variable whole
            // (docs/adr/0092, section 6.1 item 5). A backend that holds no union
            // variable refuses the location's variable by its own name.
            let union = self.type_scope.unions.contains_key(schema);
            if !union && !self.lift_schemas.contains_key(schema) {
                return Err(located(
                    ValidationError::InvalidAttribute {
                        element: "<sce:lift>".to_string(),
                        attr: "schema".to_string(),
                        value: schema.to_string(),
                        allowed: self
                            .lift_schemas
                            .keys()
                            .chain(self.type_scope.unions.keys())
                            .cloned()
                            .collect(),
                    }
                    .into(),
                    "schema",
                ));
            }
            // A schema one of whose fields holds a list or a record is read as any
            // other is (docs/adr/0087, "Landing order" item 8): its depth and its
            // longest pointer are the type's, below. Whether a backend holds the
            // variable it is lifted into is the one table of what each lowers
            // ([`crate::forge::event_schema_check::ComposedLowering::records`]),
            // which refuses it by name where it does not.

            // The location: a variable of the record or the union, or of an
            // optional one.
            let kind = if union { "union" } else { "record" };
            let wanted = format!("{kind}:{schema} or optional<{kind}:{schema}>");
            let union_alias = |t: &crate::forge::model::AlgorithmValueType| -> Option<String> {
                match t {
                    crate::forge::model::AlgorithmValueType::Union { alias } => Some(alias.clone()),
                    crate::forge::model::AlgorithmValueType::Scalar(_)
                    | crate::forge::model::AlgorithmValueType::Text { .. }
                    | crate::forge::model::AlgorithmValueType::Regexp { .. }
                    | crate::forge::model::AlgorithmValueType::Bytes { .. }
                    | crate::forge::model::AlgorithmValueType::Optional { .. }
                    | crate::forge::model::AlgorithmValueType::Record { .. }
                    | crate::forge::model::AlgorithmValueType::List { .. }
                    | crate::forge::model::AlgorithmValueType::Map { .. }
                    | crate::forge::model::AlgorithmValueType::Set { .. }
                    | crate::forge::model::AlgorithmValueType::Decimal(_)
                    | crate::forge::model::AlgorithmValueType::Param { .. }
                    | crate::forge::model::AlgorithmValueType::JsonObject(_)
                    | crate::forge::model::AlgorithmValueType::Inductive { .. } => None,
                }
            };
            let location_fits = variable(location).is_some_and(|var| {
                let Some(t) = var.value_type.as_ref() else {
                    return false;
                };
                if union {
                    union_alias(t)
                        .or_else(|| t.optional_elem().and_then(union_alias))
                        .is_some_and(|alias| {
                            crate::forge::lift::same_union(&alias, schema, &self.type_scope)
                        })
                } else {
                    t.record_alias()
                        .or_else(|| t.optional_elem().and_then(|elem| elem.record_alias()))
                        .is_some_and(|alias| {
                            crate::forge::lift::same_record(alias, schema, &self.type_scope)
                        })
                }
            });
            if !location_fits {
                let detail = match variable(location) {
                    Some(var) => format!(
                        "names a variable of {}, and a lift replaces a variable of {wanted} whole",
                        type_of(var)
                    ),
                    None => format!(
                        "names no variable of the document, and a lift replaces a variable of \
                         {wanted} whole"
                    ),
                };
                return Err(located(
                    ValidationError::LiftLocation {
                        attr: "location".to_string(),
                        value: location.to_string(),
                        detail,
                    }
                    .into(),
                    "location",
                ));
            }
        }

        // The refusal: another variable, of the optional refusal record.
        let refusal = action.lift_refusal.trim();
        let refusal_wanted = format!(
            "optional<record:L>, L the document {}",
            crate::forge::lift::REFUSAL_DOCUMENT
        );
        let refusal_alias = variable(refusal)
            .and_then(|var| var.value_type.as_ref())
            .and_then(|t| t.optional_elem())
            .and_then(|elem| elem.record_alias())
            .filter(|alias| crate::forge::lift::is_refusal_record(alias, &self.type_scope));
        let refusal_detail = if refusal == location {
            Some(
                "names the variable `location` names too, and a lift writes the record and the \
                 refusal to two variables, one of them absent after it"
                    .to_string(),
            )
        } else if refusal_alias.is_some() {
            None
        } else {
            Some(match variable(refusal) {
                Some(var) => format!(
                    "names a variable of {}, and a lift keeps its refusal in a variable of \
                     {refusal_wanted}",
                    type_of(var)
                ),
                None => format!(
                    "names no variable of the document, and a lift keeps its refusal in a \
                     variable of {refusal_wanted}"
                ),
            })
        };
        if let Some(detail) = refusal_detail {
            return Err(located(
                ValidationError::LiftLocation {
                    attr: "refusal".to_string(),
                    value: refusal.to_string(),
                    detail,
                }
                .into(),
                "refusal",
            ));
        }
        let refusal_alias = refusal_alias.expect("the refusal was held to its record above");

        // The text: the name of a bounded text, present where it is read.
        let text = action.lift_text.trim();
        let lift_text = |detail: String| {
            located(
                ValidationError::LiftText {
                    text: text.to_string(),
                    detail,
                }
                .into(),
                "text",
            )
        };
        let named = crate::forge::expr::parse_to_ast(text)
            .ok()
            .and_then(|ast| crate::forge::expr::dotted_path(&ast));
        if named.is_none() {
            return Err(lift_text(
                "is not a name, and a lift reads the text a variable, a field of a record \
                 variable or a field of the event's payload holds, in place"
                    .to_string(),
            ));
        }
        let ty = self.expr(
            ctx,
            text,
            action.spellings.get("text"),
            Expected::Hint(InferredType::Unknown),
        )?;
        match ty {
            InferredType::Str => {}
            InferredType::Optional(crate::forge::types::OptionalElem::Str) => {
                return Err(lift_text(format!(
                    "names a text that may be absent: test it first (`{text} !== null`) and \
                     lift its present value (`{text}.value`), or lift a text that is always \
                     present"
                )));
            }
            other => {
                return Err(lift_text(format!(
                    "names a value of {}, and a lift reads a text: a value of string[N]",
                    self.spelled_type(ctx, text, other)
                )));
            }
        }
        if declared_text_bound(ctx, text).is_none() {
            return Err(lift_text(
                "names a text with no bound, and a lift reads a text of string[N]".to_string(),
            ));
        }

        // A text codec's scanners hold Reps's tables of a size that grows with
        // the text, so the bound of the text read is what check 4 of
        // docs/adr/0163, D2 is judged at.
        if let (Some(imported), Some(text_bound)) = (text_codec, declared_text_bound(ctx, text)) {
            let bits = imported.plan.scan_table_bits(u64::from(text_bound));
            let most = crate::forge::grammar::scan_table_bound();
            if bits > most {
                return Err(located(
                    ValidationError::Grammar {
                        check: crate::forge::grammar::Check::ScanTableTooLarge,
                        codec: imported.model.name.clone(),
                        element: "codec".to_string(),
                        name: imported.model.name.clone(),
                        detail: format!(
                            "reads `{text}`, a text of up to {text_bound} bytes, with Reps's \
                             tables of {bits} bits, past the {most} bits of {}: raise the \
                             bound with --limit {}=N, or read a text of a smaller bound",
                            crate::forge::grammar::SCAN_TABLE_BITS.0,
                            crate::forge::grammar::SCAN_TABLE_BITS.0,
                        ),
                    }
                    .into(),
                    "text",
                ));
            }
        }

        // Every refusal names a place the type read declares, so the refusal's
        // path holds each one whole when it holds the longest.
        let (longest, read_attr, read_name) = match text_codec {
            Some(imported) => (
                crate::forge::value_type::longest_pointer(&imported.value_type, &imported.scope),
                "codec",
                codec_alias,
            ),
            None => (
                crate::forge::lift::longest_pointer(schema, &self.type_scope),
                "schema",
                schema,
            ),
        };
        let bound = crate::forge::lift::path_bound(refusal_alias, &self.type_scope);
        if let (Ok((pointer, length)), Some(bound)) = (longest, bound) {
            if length > u64::from(bound) {
                return Err(located(
                    ValidationError::LiftPathBound {
                        element: "sce:lift",
                        attr: read_attr,
                        schema: read_name.to_string(),
                        pointer,
                        length,
                        bound,
                    }
                    .into(),
                    read_attr,
                ));
            }
        }
        Ok(())
    }

    /// A `<sce:print>` (docs/adr/0185, D6): `schema` an imported event schema
    /// or union; `expr` a place that holds a value of it whole (a variable, a
    /// field of a record, a `<foreach>` item, `_event.data`); `location` a
    /// variable of `string[N]`, or a `string[N]` field of a record variable that
    /// is never absent; `refusal`, where the print may be refused, a variable of
    /// `optional<record:L>`, `L` the standard refusal document, and none where
    /// the build proves it total (D4); and the longest pointer to a float of
    /// the schema no longer than the refusal's `path` holds. Neither place it
    /// writes is inside the value it prints. Each refusal is placed on the
    /// attribute that breaks it.
    fn print(&self, ctx: &TypeCtx<'_>, action: &Action) -> Result<(), Located<ForgeError>> {
        use crate::forge::error::ValidationError;
        use crate::forge::value_type::ValueType;
        let located = |error: ForgeError, attr: &str| {
            let spelling = action.spellings.get(attr);
            Located::new(
                error,
                self.diag_label,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
            )
        };
        let variable = |name: &str| self.scope.variables.iter().find(|v| v.id == name);
        let root = |path: &str| path.split('.').next().unwrap_or(path).trim().to_string();

        // The schema: an event schema or a union the document imports.
        let schema = action.print_schema.trim();
        let union = self.type_scope.unions.contains_key(schema);
        if !union && !self.lift_schemas.contains_key(schema) {
            return Err(located(
                ValidationError::InvalidAttribute {
                    element: "<sce:print>".to_string(),
                    attr: "schema".to_string(),
                    value: schema.to_string(),
                    allowed: self
                        .lift_schemas
                        .keys()
                        .chain(self.type_scope.unions.keys())
                        .cloned()
                        .collect(),
                }
                .into(),
                "schema",
            ));
        }
        let kind = if union { "union" } else { "record" };

        // The value: a place that holds a value of the schema whole, read in
        // place. A value that may be absent is no value of the schema.
        let written = action.expr.trim();
        let at_expr = action.spellings.get("expr");
        let ty = self.expr(ctx, written, at_expr, Expected::Hint(InferredType::Unknown))?;
        let base = &self.scope.type_scope;
        let of_schema = |place: &crate::forge::value_path::Place| -> bool {
            let names = ScopedNames {
                from: crate::forge::value_path::scope_at(base, &place.scope),
                to: Some(base),
            };
            match &place.ty {
                ValueType::Record { alias } if !union => {
                    crate::forge::value_type::TypeIdentity::same_record(&names, alias, schema)
                }
                ValueType::Union { alias } if union => {
                    crate::forge::value_type::TypeIdentity::same_union(&names, alias, schema)
                }
                _ => false,
            }
        };
        if !self
            .whole_place(ctx, written)
            .is_some_and(|place| of_schema(&place))
        {
            return Err(Located::in_file(
                ExpressionSite::new(written, at_expr).place(
                    crate::forge::error::ExprError::TypeMismatch {
                        expected: format!(
                            "a value of {kind}:{schema} a place holds whole (a variable, a field \
                             of a record, a <foreach> item, _event.data), present where it is read"
                        ),
                        got: self.spelled_type(ctx, written, ty),
                        observed: Some(written.to_string()),
                    }
                    .at(None),
                ),
                self.diag_label,
            ));
        }

        // The location: a text variable, or a text field of a record variable
        // that is never absent, and no place inside the value printed.
        let location = action.location.trim();
        let print_location = |attr: &str, value: &str, detail: String| {
            located(
                ValidationError::PrintLocation {
                    attr: attr.to_string(),
                    value: value.to_string(),
                    detail,
                }
                .into(),
                attr,
            )
        };
        let text_place = "a print writes its text into a variable of string[N], or into a \
                          string[N] field of a record variable that is never absent";
        let (holder, field) = match location.split_once('.') {
            Some((holder, field)) => (holder, Some(field)),
            None => (location, None),
        };
        let Some(var) = variable(holder) else {
            return Err(print_location(
                "location",
                location,
                format!("names no variable of the document, and {text_place}"),
            ));
        };
        let held_record = var
            .value_type
            .as_ref()
            .is_some_and(|t| t.record_alias().is_some());
        if field.is_some_and(|field| field.contains('.') || !held_record) {
            return Err(print_location(
                "location",
                location,
                format!(
                    "names a place inside `{holder}`, a variable of {}, and {text_place}",
                    var.value_type
                        .as_ref()
                        .map(crate::forge::model::AlgorithmValueType::as_attr)
                        .unwrap_or_default()
                ),
            ));
        }
        let bound = match ctx.value_of(location).map(|place| place.ty) {
            Some(ValueType::Text { max } | ValueType::Regexp { max }) => max.max,
            other => {
                return Err(print_location(
                    "location",
                    location,
                    format!(
                        "names a place of {}, and {text_place}",
                        other.map(|t| t.to_string()).unwrap_or_default()
                    ),
                ));
            }
        };
        if root(location) == root(written) {
            return Err(print_location(
                "location",
                location,
                format!(
                    "names a place inside `{}`, the value the statement prints, and a print \
                     reads its value whole while it writes its text",
                    root(written)
                ),
            ));
        }

        // The refusal, where the statement names one: another variable, of
        // the optional refusal record, outside the value printed.
        let refusal = action.print_refusal.trim();
        let refusal_alias = if refusal.is_empty() {
            None
        } else {
            let wanted = format!(
                "optional<record:L>, L the document {}",
                crate::forge::lift::REFUSAL_DOCUMENT
            );
            let alias = variable(refusal)
                .and_then(|var| var.value_type.as_ref())
                .and_then(|t| t.optional_elem())
                .and_then(|elem| elem.record_alias())
                .filter(|alias| crate::forge::lift::is_refusal_record(alias, &self.type_scope));
            let detail = if refusal == root(written) {
                Some(format!(
                    "names `{refusal}`, the value the statement prints, and a print reads its \
                     value whole while it writes its refusal"
                ))
            } else if alias.is_some() {
                None
            } else {
                Some(match variable(refusal) {
                    Some(var) => format!(
                        "names a variable of {}, and a print keeps its refusal in a variable \
                         of {wanted}",
                        var.value_type
                            .as_ref()
                            .map(crate::forge::model::AlgorithmValueType::as_attr)
                            .unwrap_or_default()
                    ),
                    None => format!(
                        "names no variable of the document, and a print keeps its refusal in a \
                         variable of {wanted}"
                    ),
                })
            };
            if let Some(detail) = detail {
                return Err(print_location("refusal", refusal, detail));
            }
            alias
        };

        // D4: a print the build proves total names no refusal, and one it does
        // not names one. A type with no JSON binding is refused by name where
        // the statement is lowered.
        let Ok(binding) = crate::forge::print::binding(schema, &self.type_scope) else {
            return Ok(());
        };
        let totality = crate::forge::print::Totality::of(&binding, bound);
        let print_refusal = |attr: &str, value: &str, detail: String| {
            located(
                ValidationError::PrintRefusal {
                    attr: attr.to_string(),
                    value: value.to_string(),
                    detail,
                }
                .into(),
                attr,
            )
        };
        match (totality.is_total(), refusal_alias) {
            (true, None) => Ok(()),
            (true, Some(_)) => Err(print_refusal(
                "refusal",
                refusal,
                format!(
                    "the print of {schema} is total: {}, so it is never refused: write no \
                     refusal",
                    totality.reason()
                ),
            )),
            (false, None) => Err(print_refusal(
                "schema",
                schema,
                format!(
                    "the print of {schema} into `{location}` may be refused: {}; keep its \
                     refusal in a variable of optional<record:L>, L the document {}, named by \
                     refusal",
                    totality.reason(),
                    crate::forge::lift::REFUSAL_DOCUMENT
                ),
            )),
            // A refusal of a float names the place of it, so the refusal's
            // path holds each such pointer whole when it holds the longest.
            (false, Some(alias)) => {
                let bound = crate::forge::lift::path_bound(alias, &self.type_scope);
                match (totality.float, bound) {
                    (Some(pointer), Some(bound)) if pointer.len() as u64 > u64::from(bound) => {
                        Err(located(
                            ValidationError::LiftPathBound {
                                element: "sce:print",
                                attr: "schema",
                                schema: schema.to_string(),
                                length: pointer.len() as u64,
                                pointer,
                                bound,
                            }
                            .into(),
                            "schema",
                        ))
                    }
                    _ => Ok(()),
                }
            }
        }
    }

    /// A `record:<alias>` variable built whole: one `<sce:set>` per field
    /// of the schema `alias` names ([`crate::forge::algorithm_types::order_record_fields`],
    /// the rule an algorithm's record local keeps), each value judged against
    /// its field's type.
    fn record(
        &self,
        ctx: &TypeCtx<'_>,
        var: &Variable,
        alias: &str,
        records: &std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    ) -> Result<(), Located<ForgeError>> {
        // A record that holds a composition is read whole from the imports, as
        // no record of entries describes it. An alias the parser admitted names
        // an import; without sibling files to read it has no schema here, and
        // nothing to judge against.
        let Some(schema) = records.get(alias) else {
            return match self.lift_schemas.get(alias) {
                Some(composed) => self.composed_record(ctx, var, alias, composed),
                None => Ok(()),
            };
        };
        let declared: Vec<&str> = schema.fields.iter().map(|f| f.id.as_str()).collect();
        let ordered = crate::forge::algorithm_types::order_record_fields(
            &var.record_fields,
            &declared,
            alias,
            format!("<data id=\"{}\">", var.id),
            "sce:type",
            &var.value_type
                .as_ref()
                .map(|t| t.as_attr())
                .unwrap_or_default(),
            var.value_type_spelling.as_ref(),
        )
        .map_err(|error| Located::in_file(error, self.diag_label))?;
        self.schema_enums_closed(var, alias, schema)?;
        self.schema_enums_named(var, alias, schema)?;
        self.schema_strings_bounded(var, alias, schema)?;
        self.record_starts(ctx, schema, ordered)
    }

    /// A `record:<alias>` variable whose record holds a composition, built where
    /// it is declared by definite assignment (docs/adr/0087, "Decided while
    /// landing item 8", decision 10): each field of one entry given by one
    /// `<sce:set>`, judged as a field of a record of entries is
    /// ([`Self::record_starts`]), and each composed field starting at the one
    /// value its type has without a writer ([`SchemaField::start`]): absent for
    /// an optional one, empty for a list of no lower count, a map and a set
    /// (docs/adr/0108, D13 item 2). A `<sce:set>` of a
    /// composed field is refused by name, since no expression of the language
    /// builds a list, a union or a record, and so is a field with no such
    /// value, naming the repair: `optional<record:R>`, which starts absent and
    /// a lift writes whole.
    ///
    /// [`SchemaField::start`]: crate::forge::model::SchemaField::start
    fn composed_record(
        &self,
        ctx: &TypeCtx<'_>,
        var: &Variable,
        alias: &str,
        schema: &crate::forge::model::EventSchemaModel,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::model::FieldStart;
        let written_type = var
            .value_type
            .as_ref()
            .map(|t| t.as_attr())
            .unwrap_or_default();
        let element = format!("<data id=\"{}\" sce:type=\"{written_type}\">", var.id);
        // A `<sce:set>` that names a composed field first: it names no field a
        // `<sce:set>` gives, and the reason is the language's, not a typo. One
        // of a field with no start is refused below with the variable, which
        // names the repair.
        for init in &var.record_fields {
            let Some(field) = schema.fields.iter().find(|f| f.id == init.name) else {
                continue;
            };
            let starts = match field.start() {
                FieldStart::Given | FieldStart::Unstarted(_) => continue,
                FieldStart::Absent => "absent",
                FieldStart::Empty => "empty",
            };
            let spelling = init.name_spelling.as_ref();
            // A map and a set have no wire form, so no lift writes the record
            // (docs/adr/0108, D13 item 2): the field is written where a map
            // holds the record, through its place.
            let rule = if field.sce_type.map_key().is_some() {
                format!(
                    "the field `{}` of record:{alias} holds `{}`, and no expression of the \
                     language builds a map or a set: it starts {starts} where the record is \
                     declared, and is written where a map holds the record, through its place \
                     (`m[k].{}`, {})",
                    field.id,
                    field.sce_type,
                    field.id,
                    crate::forge::value_type::HELD_RECORD_LANDING
                )
            } else {
                format!(
                    "the field `{}` of record:{alias} holds `{}`, and no expression of the \
                     language builds a list, a union or a record: it starts {starts} where \
                     the record is declared, and a lift writes the record whole",
                    field.id, field.sce_type
                )
            };
            return Err(self.rule_at(
                format!("<sce:set name=\"{}\" expr=\"{}\">", init.name, init.expr),
                &rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                &init.name,
            ));
        }
        // A composed field with no value without a writer leaves the record
        // nothing to start at: no type has a zero (docs/adr/0099).
        if let Some((field, what)) = schema.fields.iter().find_map(|field| match field.start() {
            FieldStart::Unstarted(what) => Some((field, what)),
            FieldStart::Given | FieldStart::Absent | FieldStart::Empty => None,
        }) {
            let spelling = var.value_type_spelling.as_ref();
            return Err(self.rule_at(
                element,
                &format!(
                    "the field `{}` of record:{alias} holds `{}`, {what}, which has no value \
                     before something writes one, and no <sce:set> builds one: a record is \
                     built where it is declared only when each of its composed fields is \
                     optional or a list of no lower count. Declare \
                     optional<record:{alias}>, which starts absent and a lift writes whole",
                    field.id, field.sce_type
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                &written_type,
            ));
        }
        // Every other field holds one entry, and is given as a field of a
        // record of entries is.
        let given = schema.given_fields();
        let declared: Vec<&str> = given.fields.iter().map(|f| f.id.as_str()).collect();
        let ordered = crate::forge::algorithm_types::order_record_fields(
            &var.record_fields,
            &declared,
            alias,
            format!("<data id=\"{}\">", var.id),
            "sce:type",
            &written_type,
            var.value_type_spelling.as_ref(),
        )
        .map_err(|error| Located::in_file(error, self.diag_label))?;
        self.schema_enums_closed(var, alias, &given)?;
        self.schema_enums_named(var, alias, &given)?;
        self.schema_strings_bounded(var, alias, &given)?;
        self.record_starts(ctx, &given, ordered)
    }

    /// Each field of a record built whole starts at the value its `<sce:set>`
    /// writes (`ordered`, in the schema's order), judged against the field's
    /// type: a record variable's, and the record of the case a union variable
    /// is built in.
    fn record_starts(
        &self,
        ctx: &TypeCtx<'_>,
        schema: &crate::forge::model::EntrySchema,
        ordered: Vec<&crate::forge::model::RecordFieldInit>,
    ) -> Result<(), Located<ForgeError>> {
        for (field, init) in schema.fields.iter().zip(ordered) {
            use crate::forge::model::{EntryType, SceType};
            // A field of an enum starts at one of its variants, as a variable
            // of it does.
            match &field.sce_type {
                EntryType::Scalar(SceType::Enum(reference)) => {
                    self.expr_of_enum(
                        ctx,
                        &init.expr,
                        init.expr_spelling.as_ref(),
                        &reference.alias,
                    )?;
                    continue;
                }
                EntryType::Optional {
                    elem: SceType::Enum(reference),
                } => {
                    self.expr_of_optional_enum(
                        ctx,
                        &init.expr,
                        init.expr_spelling.as_ref(),
                        &reference.alias,
                    )?;
                    continue;
                }
                EntryType::Scalar(_) | EntryType::Optional { .. } => {}
            }
            self.expr(
                ctx,
                &init.expr,
                init.expr_spelling.as_ref(),
                Expected::Slot(InferredType::of_field(&field.sce_type)),
            )?;
            // A string field starts at a literal that fits its bound; one
            // that declares none was refused above. An optional one starts
            // absent, or at such a literal (docs/adr/0055).
            let holder = match &field.sce_type {
                EntryType::Scalar(SceType::String) => Some(StringHolder::STRING_FIELD),
                EntryType::Scalar(SceType::Bytes) => Some(StringHolder::BYTES_FIELD),
                EntryType::Optional {
                    elem: SceType::String,
                } if !is_null_literal(&init.expr) => Some(StringHolder::STRING_FIELD),
                EntryType::Optional {
                    elem: SceType::Bytes,
                } if !is_null_literal(&init.expr) => Some(StringHolder::BYTES_FIELD),
                EntryType::Scalar(_) | EntryType::Optional { .. } => None,
            };
            if let (Some(holder), Some(max_size)) = (holder, field.max_size) {
                self.string_field_start(
                    format!("<sce:set name=\"{}\" expr=\"{}\">", field.id, init.expr),
                    init,
                    max_size,
                    holder,
                )?;
            }
        }
        Ok(())
    }

    /// An `optional<record:<alias>>` variable (docs/adr/0055, step 9). It starts
    /// absent: a record is built whole from one `<sce:set>` per field, which a
    /// variable that may hold none has no use for, so its `expr` is `null` and a
    /// record is put into it by name where the machine runs. What its schema holds
    /// is held as a record variable's is: each enum field of a closed enum, each
    /// text field bounded.
    fn optional_record(
        &self,
        ctx: &TypeCtx<'_>,
        var: &Variable,
        alias: &str,
        records: &std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = var.expr_spelling.as_ref();
        if !is_null_literal(&var.expr) {
            return Err(self.rule_at(
                format!(
                    "<data id=\"{}\" sce:type=\"{}\" expr=\"{}\">",
                    var.id,
                    var.value_type
                        .as_ref()
                        .map(|t| t.as_attr())
                        .unwrap_or_default(),
                    var.expr
                ),
                "an optional record starts absent, so its expr is `null`: a record is built \
                 whole from one <sce:set> per field, which a variable that may hold none has \
                 no use for, and a record is put into it by name where the machine runs",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                var.expr.trim(),
            ));
        }
        if let Some(schema) = records.get(alias) {
            self.schema_enums_closed(var, alias, schema)?;
            self.schema_strings_bounded(var, alias, schema)?;
        }
        self.expr(
            ctx,
            &var.expr,
            var.expr_spelling.as_ref(),
            Expected::Slot(variable_type(var)),
        )?;
        Ok(())
    }

    /// A variable whose type holds a map or a set at any depth
    /// (docs/adr/0108): every key is judged against the records the document
    /// imports, through every record a field names, and one that is no key is
    /// refused on the type (`validation/map-key-type`, D1), what the reader of
    /// the type could not ask without the records. Each order a map's or a
    /// set's type names, at any depth, is judged against the comparison it
    /// names, an algorithm the document imports of two keys that answers
    /// `bool` (`validation/map-order-comparison`, docs/adr/0207, D2), and is
    /// the document's use of that import.
    ///
    /// A variable that is itself a map or a set, starting empty (D3), is then
    /// accepted, its reads, statements and loop judged where they are written,
    /// when its value is one an entry's read reads: a number, a bool, an enum,
    /// a text, a byte string or a record, and (D12) a list of numbers, bools or
    /// records, a set, or a map of such a value
    /// ([`crate::forge::model::AlgorithmValueType::held_at_a_key`]), each record
    /// of its keys and values closed and bounded as a list's records are. A map
    /// held inside another type (a list's element, an optional value) and a map
    /// of any other value are the language's, and no judgment reads them yet:
    /// each is refused by name (`generate/unsupported-feature`, D10). A key that
    /// is none is refused in a type that is no map too, where a record it
    /// names holds the map (D13 item 3). Whether a
    /// lane generates a map is that lane's to say
    /// ([`crate::forge::event_schema_check::ComposedLowering::maps`]), and a map
    /// of a nested value
    /// ([`crate::forge::event_schema_check::ComposedLowering::map_values`]).
    ///
    /// `Ok(true)` for a map or set variable accepted here, `Ok(false)` for a
    /// type that holds none.
    fn map_variable(
        &self,
        var: &Variable,
        ty: &crate::forge::model::AlgorithmValueType,
        records: &std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    ) -> Result<bool, Located<ForgeError>> {
        let spelling = var.value_type_spelling.as_ref();
        let (line, col) = (spelling.map(|s| s.row()), spelling.map(|s| s.col()));
        let element = format!("<data id=\"{}\">", var.id);
        // A key is judged by one rule at every depth a map is held, the maps
        // and sets of a record the type names among them (docs/adr/0108, D13
        // item 3), so a type that is itself no map is judged too.
        if let Some(refusal) = crate::forge::value_type::map_key_refusal(ty, &self.type_scope) {
            // The type as the document spells it, the record's `actual`.
            let value = spelling
                .and_then(|s| s.value())
                .map_or_else(|| ty.as_attr(), |written| written.text.to_string());
            return Err(Located::new(
                crate::forge::error::ValidationError::MapKeyType {
                    element,
                    attr: "sce:type".into(),
                    value,
                    rule: refusal.rule(),
                }
                .into(),
                self.diag_label,
                line,
                col,
            ));
        }
        let Some(keyed) = ty.keyed() else {
            return Ok(false);
        };
        // docs/adr/0207, D2: each order a map's type names is a comparison of
        // its key, judged here, where the type is declared, and not where the
        // map is walked.
        for ordered in ty.ordered_maps() {
            let alias = ordered.comparison;
            self.read.borrow_mut().insert(alias.to_string());
            let why = match self.scope.callees.iter().find(|c| c.alias == alias) {
                None => Some(crate::forge::map_order::UNIMPORTED.to_string()),
                Some(callee) => crate::forge::map_order::refusal(
                    &comparison_of(callee, ordered.key),
                    ordered.key,
                ),
            };
            if let Some(why) = why {
                let value = spelling
                    .and_then(|s| s.value())
                    .map_or_else(|| ty.as_attr(), |written| written.text.to_string());
                return Err(Located::new(
                    crate::forge::error::ValidationError::MapOrderComparison {
                        element,
                        attr: "sce:type".into(),
                        value,
                        rule: crate::forge::map_order::rule(alias, ordered.map, ordered.key, &why),
                    }
                    .into(),
                    self.diag_label,
                    line,
                    col,
                ));
            }
        }
        let unread = |sentence: String| {
            Located::new(
                crate::forge::error::GenerateError::unsupported(format!("{element}: {sentence}"))
                    .into(),
                self.diag_label,
                line,
                col,
            )
        };
        // A map inside another type is no variable a statement names.
        let (key, value) = match ty {
            crate::forge::model::AlgorithmValueType::Map { key, value, .. } => {
                (&**key, Some(&**value))
            }
            crate::forge::model::AlgorithmValueType::Set { key, .. } => (&**key, None),
            crate::forge::model::AlgorithmValueType::Scalar(_)
            | crate::forge::model::AlgorithmValueType::Text { .. }
            | crate::forge::model::AlgorithmValueType::Regexp { .. }
            | crate::forge::model::AlgorithmValueType::Bytes { .. }
            | crate::forge::model::AlgorithmValueType::Optional { .. }
            | crate::forge::model::AlgorithmValueType::Record { .. }
            | crate::forge::model::AlgorithmValueType::Union { .. }
            | crate::forge::model::AlgorithmValueType::List { .. }
            | crate::forge::model::AlgorithmValueType::Decimal(_)
            | crate::forge::model::AlgorithmValueType::Param { .. }
            | crate::forge::model::AlgorithmValueType::JsonObject(_)
            | crate::forge::model::AlgorithmValueType::Inductive { .. } => {
                return Err(unread(crate::forge::value_type::map_unlowered(
                    &keyed.to_string(),
                )))
            }
        };
        // docs/adr/0149, D6: what a put writes as a key is held to no check of a
        // regular expression, so a map is keyed by none.
        if key.is_regexp() {
            return Err(unread(format!(
                "`{key}` as a key of `{ty}`: an entry's key is written by a statement that holds \
                 no text to the check of a regular expression ({})",
                crate::forge::value_type::REGEXP_LANDING
            )));
        }
        if let Some(value) = value.filter(|v| !v.held_at_a_key()) {
            return Err(unread(crate::forge::value_type::map_value_unread(
                &value.to_string(),
                &ty.to_string(),
            )));
        }
        // A record key or value is held to what a list's record element is:
        // the enums it holds closed and the texts it holds bounded, at every
        // depth of a map held at a key (docs/adr/0108, D12).
        let mut aliases = vec![key.record_alias()];
        let mut held = value;
        while let Some(at) = held {
            aliases.push(at.record_alias());
            aliases.push(at.list_elem().and_then(|elem| elem.record_alias()));
            aliases.push(at.map_key().and_then(|inner| inner.record_alias()));
            held = at.map_value();
        }
        for alias in aliases.into_iter().flatten() {
            if let Some(schema) = records.get(alias) {
                self.schema_enums_closed(var, alias, schema)?;
                self.schema_strings_bounded(var, alias, schema)?;
            }
        }
        Ok(true)
    }

    /// A value the deployment supplies (docs/adr/0109, D12), read when the
    /// machine starts from the JSON its deployment's configuration is written
    /// in, by the reader of its type: so its type states every bound, and is
    /// one a payload schema states (docs/adr/0087, section 1), which is what
    /// the deployment's value is checked by where the deployment is read. A
    /// map or a set, which has no wire form, was refused before this.
    fn deployment_value(&self, var: &Variable) -> Result<(), Located<ForgeError>> {
        let spelling = var.value_type_spelling.as_ref();
        let (line, col) = (spelling.map(|s| s.row()), spelling.map(|s| s.col()));
        let written = var
            .value_type
            .as_ref()
            .map(|t| t.as_attr())
            .unwrap_or_default();
        let refuse = |rule: String| {
            self.rule_at(
                format!("<data id=\"{}\" sce:from=\"deployment\">", var.id),
                &rule,
                line,
                col,
                "",
                &written,
            )
        };
        let Some(ty) = var.value_type.clone().and_then(|t| t.bounded().ok()) else {
            return Err(refuse(
                "a value the deployment supplies states every bound of its type, which its \
                 reader holds the deployment's value to"
                    .to_string(),
            ));
        };
        let mut defs = crate::forge::value_type::SchemaDefs::default();
        crate::forge::value_type::json_schema_of(&ty, &self.type_scope, &mut defs)
            .map(|_| ())
            .map_err(|why| {
                refuse(format!(
                    "a value the deployment supplies is read from JSON by the reader of its \
                     type and checked by the type's payload schema, and `{written}` has none: \
                     {why}"
                ))
            })
    }

    /// docs/adr/0109, D12: the refusal of a statement that writes `location`,
    /// the attribute `attr` of `element`, written at `line` and `col`, where it
    /// names a value the deployment supplies or a place inside one, which the
    /// machine reads and never writes; and docs/adr/0172, D1: where it names an
    /// input or a place inside one, which the machine reads as the turn opened
    /// it and never writes either; and docs/adr/0206, D1: where it names an open
    /// value, which the machine reads as its opener gave it and never writes;
    /// and where it names a place under `_x`, the
    /// platform's, which no statement writes. `None` for a location rooted at any
    /// other name.
    fn deployment_value_written(
        &self,
        element: &str,
        attr: &str,
        location: &str,
        line: Option<u32>,
        col: Option<u32>,
    ) -> Option<Located<ForgeError>> {
        let location = location.trim();
        let root = location.split(['.', '[']).next().unwrap_or("").trim();
        // `_x` holds the platform's variables, `_x.now_ms` among them (docs/adr/0172,
        // D3), which an expression reads and no statement writes.
        if root == crate::forge::principal::SYSTEM_VARIABLE {
            return Some(self.rule_at(
                format!("{element} {attr}=\"{location}\""),
                "`_x` holds the platform's variables (`_x.now_ms`, `_x.position`, \
                 `_x.limits`, `_x.principal`), which an expression reads and no statement \
                 writes (docs/adr/0172, D3)",
                line,
                col,
                "",
                location,
            ));
        }
        let value = self.scope.variables.iter().find(|v| {
            (v.from_deployment || v.from_open || v.is_input()) && !root.is_empty() && v.id == root
        })?;
        let refusal = if value.from_deployment {
            crate::forge::error::ValidationError::DeploymentValueAssigned {
                element: element.to_string(),
                attr: attr.to_string(),
                location: location.to_string(),
                value: value.id.clone(),
            }
        } else if value.from_open {
            crate::forge::error::ValidationError::OpenValueAssigned {
                element: element.to_string(),
                attr: attr.to_string(),
                location: location.to_string(),
                value: value.id.clone(),
            }
        } else {
            crate::forge::error::ValidationError::InputAssigned {
                element: element.to_string(),
                attr: attr.to_string(),
                location: location.to_string(),
                value: value.id.clone(),
            }
        };
        Some(Located::new(refusal.into(), self.diag_label, line, col))
    }

    /// docs/adr/0172, D2 and D3: refuse an initial value of `var` that reads
    /// an input or the turn's instant, `_x.now_ms`. The machine computes its
    /// variables' initial values while it is being built, before any turn
    /// opens, so there is no sample for such a read to see. Nor has the session
    /// taken in an entry yet, so one that reads `_x.position` is refused as well
    /// (docs/adr/0116, "Amendment of 2026-12-25", item 10).
    fn start_reads_no_turn_sample(&self, var: &Variable) -> Result<(), Located<ForgeError>> {
        let starts = std::iter::once((var.expr.as_str(), var.expr_spelling.as_ref())).chain(
            var.record_fields
                .iter()
                .map(|field| (field.expr.as_str(), field.expr_spelling.as_ref())),
        );
        for (written, spelling) in starts {
            if written.trim().is_empty() {
                continue;
            }
            let names = crate::forge::expr::read_identifiers(written).unwrap_or_default();
            let instant = crate::forge::expr::TURN_INSTANT;
            if crate::forge::expr::reads_platform_variable(
                written,
                crate::forge::expr::SESSION_POSITION,
            ) {
                return Err(self.rule_at(
                    format!("<data id=\"{}\">", var.id),
                    &format!(
                        "a variable's initial value is computed while the machine is built, \
                         before its session has taken in an entry of a journal, and `{}` is the \
                         greatest position it has taken in (docs/adr/0116, \"Amendment of \
                         2026-12-25\"): start the variable at `0` and assign it on the entry's \
                         event",
                        crate::forge::expr::SESSION_POSITION
                    ),
                    spelling.map(|s| s.row()),
                    spelling.map(|s| s.col()),
                    "",
                    written.trim(),
                ));
            }
            let read = if crate::forge::expr::reads_platform_variable(written, instant) {
                Some(instant.to_string())
            } else {
                names.into_iter().find(|name| {
                    self.scope
                        .variables
                        .iter()
                        .any(|v| v.is_input() && v.id == *name)
                })
            };
            if let Some(read) = read {
                return Err(self.rule_at(
                    format!("<data id=\"{}\">", var.id),
                    &format!(
                        "a variable's initial value is computed while the machine is built, \
                         before any turn opens, and `{read}` is sampled when a turn opens \
                         (docs/adr/0172, D2 and D3): assign it in an <onentry> of the initial \
                         state, which the start's turn runs"
                    ),
                    spelling.map(|s| s.row()),
                    spelling.map(|s| s.col()),
                    "",
                    written.trim(),
                ));
            }
        }
        Ok(())
    }

    /// Each place `action` writes itself, as the attribute that names it,
    /// held to [`Self::deployment_value_written`]: what an `<assign>`, an
    /// `<sce:append>`, an `<sce:clear>`, an `<sce:render>` and an
    /// `<sce:lift>` replace, the id a `<send>` writes, and the item and index
    /// a `<foreach>` binds.
    fn deployment_values_unwritten(&self, action: &Action) -> Result<(), Located<ForgeError>> {
        let places = places_written(action);
        for (element, attr, location) in places {
            let spelling = action.spellings.get(attr);
            if let Some(refusal) = self.deployment_value_written(
                element,
                attr,
                location,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
            ) {
                return Err(refusal);
            }
        }
        Ok(())
    }

    /// The value `written`, given to `place`, a place of type `ty`, held to the
    /// one rule of what stands where a regular expression is held
    /// ([`crate::forge::regexp_value`], docs/adr/0149, D3); nothing for a place
    /// of any other type. Every statement that gives a place a value an
    /// expression states asks it here, beside the judgments of a text the value
    /// is stored as.
    fn regexp_held(
        &self,
        ctx: &TypeCtx<'_>,
        ty: Option<&crate::forge::value_type::ValueType>,
        place: &str,
        written: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::regexp_value::{judge_written, Held};
        let Some(held) = ty.and_then(|ty| Held::of_value(ty, place)) else {
            return Ok(());
        };
        judge_written(written, ctx, &held).map_err(|refusal| {
            Located::in_file(
                ExpressionSite::new(written, spelling).place(refusal),
                self.diag_label,
            )
        })
    }

    /// A statement that writes a text no expression states, the text a render or
    /// a print makes and the id a `<send>` is sent under, writes no place that
    /// holds a regular expression (docs/adr/0149, D3): what it writes is held to
    /// no check. Every place an action writes is read from the one list of them
    /// ([`places_written`]), but an `<assign>`'s, whose value is judged where it
    /// is written ([`Self::regexp_held`]), and the names a `<foreach>` binds,
    /// each the element it read.
    fn regexps_unwritten(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        if matches!(action.action_type.as_str(), "assign" | "foreach") {
            return Ok(());
        }
        for (element, attr, location) in places_written(action) {
            let location = location.trim();
            let Some(place) = crate::forge::expr::written_place(location)
                .and_then(|path| ctx.value_of(&path))
                .filter(|place| place.ty.is_regexp())
            else {
                continue;
            };
            let spelling = action.spellings.get(attr);
            return Err(self.rule_at(
                format!("{element} {attr}=\"{location}\""),
                &regexp_written_unchecked(location, &place.ty),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                location,
            ));
        }
        Ok(())
    }

    /// A `union:<alias>` variable (docs/adr/0092, section 6.1 item 5, and its
    /// amendment of 2026-11-07): a sum type has no default value, so the
    /// variable is built at its declaration, from one `<sce:set>` naming the
    /// tag with a variant literal of the tag's enum and one naming each field
    /// of that case's record, exactly once, and takes no `expr`. One with no
    /// `<sce:set>` is refused on its `sce:type`, naming both repairs: build a
    /// case, or declare `optional<union:<alias>>`, which starts absent. The
    /// case's record is held to what a record variable of it is.
    fn union_variable(
        &self,
        ctx: &TypeCtx<'_>,
        var: &Variable,
        alias: &str,
        records: &std::collections::BTreeMap<String, crate::forge::model::EntrySchema>,
    ) -> Result<(), Located<ForgeError>> {
        // An alias the parser admitted names an import; without sibling files
        // to read it has no document here, and nothing to judge against.
        let Some(union) = self.type_scope.unions.get(alias) else {
            return Ok(());
        };
        let written_type = var
            .value_type
            .as_ref()
            .map(|t| t.as_attr())
            .unwrap_or_default();
        let element = format!("<data id=\"{}\" sce:type=\"{written_type}\">", var.id);
        let type_spelling = var.value_type_spelling.as_ref();
        if !var.expr.trim().is_empty() {
            let spelling = var.expr_spelling.as_ref();
            return Err(self.rule_at(
                element,
                "a union variable is built whole from <sce:set> children, one naming the tag \
                 and one naming each field of its case, and takes no expr: no expression \
                 makes a union",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                var.expr.trim(),
            ));
        }
        let tag_alias = crate::forge::value_path::tag_enum_alias(&self.type_scope, union);
        let literal = format!(
            "{}.<variant>",
            tag_alias.as_deref().unwrap_or(union.tag_enum.as_str())
        );
        if var.record_fields.is_empty() {
            return Err(self.rule_at(
                element,
                &format!(
                    "a union has no default value: no case is the zero of the others. Build \
                     one case where it is declared (<sce:set name=\"{}\" expr=\"{literal}\"/> \
                     and one <sce:set> per field of that case), or declare \
                     optional<union:{alias}>, which starts absent",
                    union.tag
                ),
                type_spelling.map(|s| s.row()),
                type_spelling.map(|s| s.col()),
                "",
                &written_type,
            ));
        }
        let mut tags = var.record_fields.iter().filter(|f| f.name == union.tag);
        let Some(tag) = tags.next() else {
            return Err(self.rule_at(
                element,
                &format!(
                    "a union is built from one <sce:set name=\"{}\" expr=\"{literal}\"/> that \
                     names its case, and none of its <sce:set> names the tag `{}`",
                    union.tag, union.tag
                ),
                type_spelling.map(|s| s.row()),
                type_spelling.map(|s| s.col()),
                "",
                &written_type,
            ));
        };
        if let Some(again) = tags.next() {
            let spelling = again.name_spelling.as_ref();
            return Err(self.rule_at(
                format!("<sce:set name=\"{}\" expr=\"{}\">", again.name, again.expr),
                &format!(
                    "the tag `{}` is given once: a union holds one case",
                    union.tag
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                &again.name,
            ));
        }
        let Some(case) =
            crate::forge::value_path::case_of_tag_literal(&self.type_scope, union, &tag.expr)
        else {
            let spelling = tag.expr_spelling.as_ref();
            let rule = match &tag_alias {
                Some(_) => format!(
                    "the tag of a union is a variant of its enum written as a literal \
                     ({literal}, one of {}): the build must know the case to know which \
                     fields follow",
                    union
                        .cases
                        .iter()
                        .map(|case| case.variant.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None => format!(
                    "the tag of a union is a variant of its enum written as a literal, and \
                     the statechart imports no enum of the tag's: import the enum the union \
                     `{}` tags its cases with",
                    union.name
                ),
            };
            return Err(self.rule_at(
                format!("<sce:set name=\"{}\" expr=\"{}\">", tag.name, tag.expr),
                &rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                tag.expr.trim(),
            ));
        };
        let fields: Vec<crate::forge::model::RecordFieldInit> = var
            .record_fields
            .iter()
            .filter(|f| f.name != union.tag)
            .cloned()
            .collect();
        if case.record.is_none() {
            return match fields.first() {
                None => Ok(()),
                Some(stray) => {
                    let spelling = stray.name_spelling.as_ref();
                    Err(self.rule_at(
                        format!("<sce:set name=\"{}\" expr=\"{}\">", stray.name, stray.expr),
                        &format!(
                            "the case `{}` of union:{alias} is empty, its tag alone: no field \
                             follows it",
                            case.variant.name
                        ),
                        spelling.map(|s| s.row()),
                        spelling.map(|s| s.col()),
                        "",
                        &stray.name,
                    ))
                }
            };
        }
        let held = crate::forge::value_path::case_record_alias(&self.type_scope, union, case);
        let Some((record, schema)) = held
            .as_deref()
            .and_then(|record| records.get_key_value(record))
        else {
            let spelling = tag.expr_spelling.as_ref();
            return Err(self.rule_at(
                format!("<sce:set name=\"{}\" expr=\"{}\">", tag.name, tag.expr),
                &format!(
                    "the case `{}` holds a record the statechart builds as a record variable \
                     of it is built: import its event schema, one whose every field is one \
                     entry, as a record variable's is",
                    case.variant.name
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                tag.expr.trim(),
            ));
        };
        let declared: Vec<&str> = schema.fields.iter().map(|f| f.id.as_str()).collect();
        let ordered = crate::forge::algorithm_types::order_record_fields(
            &fields,
            &declared,
            record,
            element,
            "sce:type",
            &written_type,
            type_spelling,
        )
        .map_err(|error| Located::in_file(error, self.diag_label))?;
        self.schema_enums_closed(var, record, schema)?;
        self.schema_enums_named(var, record, schema)?;
        self.schema_strings_bounded(var, record, schema)?;
        self.record_starts(ctx, schema, ordered)
    }

    /// An `<assign>` that writes a union whole or writes its tag
    /// (docs/adr/0092, section 6.1 items 5 and 6); `None` for any other, a
    /// write of a case's field among them, which is judged as a write of a
    /// field is, where the read of it must stand.
    ///
    /// The tag alone is refused: it would leave the fields of the old case
    /// under the new tag, and the case changes by a whole assignment. A union
    /// variable takes `null` where it may be absent, and otherwise a union a
    /// place holds by its name (a variable, a payload field, a `<foreach>`
    /// item, the present value of an optional one) of the same union, or, into
    /// an optional one, an optional value of it; nothing in an expression
    /// makes a union.
    fn union_assign(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Option<Result<(), Located<ForgeError>>> {
        use crate::forge::value_type::ValueType;
        let location = action.location.trim();
        let at_location = action.spellings.get("location");
        if let Some((holder, member)) = location.rsplit_once('.') {
            let place = ctx.value_of(holder)?;
            let (union, _) = crate::forge::value_path::union_of(ctx.value_scope, &place)?;
            if member.trim() != union.tag {
                return None;
            }
            return Some(Err(self.rule_at(
                format!("<assign location=\"{location}\">"),
                &format!(
                    "the tag of a union is never written alone: it would leave the fields of \
                     the old case under the new tag. Change the case by a whole assignment of \
                     `{holder}`"
                ),
                at_location.map(|s| s.row()),
                at_location.map(|s| s.col()),
                state,
                location,
            )));
        }
        let var = self.scope.variables.iter().find(|v| v.id == location)?;
        let (alias, optional) = match var.value_type.as_ref()? {
            crate::forge::model::AlgorithmValueType::Union { alias } => (alias, false),
            crate::forge::model::AlgorithmValueType::Optional { elem } => match &**elem {
                crate::forge::model::AlgorithmValueType::Union { alias } => (alias, true),
                crate::forge::model::AlgorithmValueType::Scalar(_)
                | crate::forge::model::AlgorithmValueType::Text { .. }
                | crate::forge::model::AlgorithmValueType::Regexp { .. }
                | crate::forge::model::AlgorithmValueType::Bytes { .. }
                | crate::forge::model::AlgorithmValueType::Optional { .. }
                | crate::forge::model::AlgorithmValueType::Record { .. }
                | crate::forge::model::AlgorithmValueType::List { .. }
                | crate::forge::model::AlgorithmValueType::Map { .. }
                | crate::forge::model::AlgorithmValueType::Set { .. }
                | crate::forge::model::AlgorithmValueType::Decimal(_)
                | crate::forge::model::AlgorithmValueType::Param { .. }
                | crate::forge::model::AlgorithmValueType::JsonObject(_)
                | crate::forge::model::AlgorithmValueType::Inductive { .. } => return None,
            },
            crate::forge::model::AlgorithmValueType::Scalar(_)
            | crate::forge::model::AlgorithmValueType::Text { .. }
            | crate::forge::model::AlgorithmValueType::Regexp { .. }
            | crate::forge::model::AlgorithmValueType::Bytes { .. }
            | crate::forge::model::AlgorithmValueType::Record { .. }
            | crate::forge::model::AlgorithmValueType::List { .. }
            | crate::forge::model::AlgorithmValueType::Map { .. }
            | crate::forge::model::AlgorithmValueType::Set { .. }
            | crate::forge::model::AlgorithmValueType::Decimal(_)
            | crate::forge::model::AlgorithmValueType::Param { .. }
            | crate::forge::model::AlgorithmValueType::JsonObject(_)
            | crate::forge::model::AlgorithmValueType::Inductive { .. } => return None,
        };
        let at_expr = action.spellings.get("expr");
        let written = action.expr.trim();
        let refused = |rule: &str| {
            self.rule_at(
                format!("<assign location=\"{location}\" expr=\"{written}\">"),
                rule,
                at_expr.map(|s| s.row()),
                at_expr.map(|s| s.col()),
                state,
                written,
            )
        };
        if is_null_literal(written) {
            return Some(if optional {
                Ok(())
            } else {
                Err(refused(&format!(
                    "`{location}` holds union:{alias}, which is never absent: declare it \
                     optional<union:{alias}> to hold `null`"
                )))
            });
        }
        // ... or what an imported algorithm returns as a union of the same
        // document, the call being the whole of the right side (section 6.1
        // item 7), as a record variable takes a record one returns.
        if let Some(callee) = self
            .scope
            .whole_value_call(written)
            .filter(|c| StaticScope::returns_state(c))
        {
            return Some(self.state_from_call(ctx, action, var, callee));
        }
        if let Err(refusal) =
            self.expr(ctx, written, at_expr, Expected::Hint(InferredType::Unknown))
        {
            return Some(Err(refusal));
        }
        let takes = |held: &crate::forge::value_path::Place| -> bool {
            let from = match (&held.ty, optional) {
                (ValueType::Union { alias }, _) => alias,
                (ValueType::Optional { elem }, true) => match &**elem {
                    ValueType::Union { alias } => alias,
                    ValueType::Scalar(_)
                    | ValueType::Text { .. }
                    | ValueType::Regexp { .. }
                    | ValueType::Bytes { .. }
                    | ValueType::Optional { .. }
                    | ValueType::Record { .. }
                    | ValueType::List { .. }
                    | ValueType::Map { .. }
                    | ValueType::Set { .. }
                    | ValueType::Decimal(_)
                    | ValueType::Param { .. }
                    | ValueType::JsonObject(_)
                    | ValueType::Inductive { .. } => return false,
                },
                _ => return false,
            };
            let base = &self.scope.type_scope;
            let names = ScopedNames {
                from: crate::forge::value_path::scope_at(base, &held.scope),
                to: Some(base),
            };
            crate::forge::value_type::TypeIdentity::same_union(&names, from, alias)
        };
        Some(match self.whole_place(ctx, written) {
            Some(held) if takes(&held) => match self.taken_past_an_element(written) {
                None => Ok(()),
                Some(why) => Err(refused(&why)),
            },
            _ => Err(refused(&format!(
                "a union is put into one whole from another value of union:{alias} by its \
                 name (a variable, a payload field, a <foreach> item, the present value of an \
                 optional one{}); nothing in an expression makes a union",
                if optional { ", or `null`" } else { "" }
            ))),
        })
    }

    /// An `optional<union:<alias>>` variable (docs/adr/0092, amendment of
    /// 2026-11-07): it starts absent, as an optional record does, so its `expr`
    /// is `null`, and a union is put into it whole where the machine runs.
    fn optional_union_variable(
        &self,
        ctx: &TypeCtx<'_>,
        var: &Variable,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = var.expr_spelling.as_ref();
        if !is_null_literal(&var.expr) {
            return Err(self.rule_at(
                format!(
                    "<data id=\"{}\" sce:type=\"{}\" expr=\"{}\">",
                    var.id,
                    var.value_type
                        .as_ref()
                        .map(|t| t.as_attr())
                        .unwrap_or_default(),
                    var.expr
                ),
                "an optional union starts absent, so its expr is `null`: a union is put into \
                 it whole where the machine runs",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                var.expr.trim(),
            ));
        }
        self.expr(
            ctx,
            &var.expr,
            var.expr_spelling.as_ref(),
            Expected::Slot(variable_type(var)),
        )?;
        Ok(())
    }

    /// The alias of the schema the optional record variable `name` is of, if
    /// `name` is one (docs/adr/0055, step 9).
    fn optional_record_alias(&self, name: &str) -> Option<&str> {
        self.scope
            .variables
            .iter()
            .find(|v| v.id == name.trim())
            .and_then(|v| v.value_type.as_ref())
            .and_then(crate::forge::model::AlgorithmValueType::optional_elem)
            .and_then(crate::forge::model::AlgorithmValueType::record_alias)
    }

    /// An `<assign>` of a whole value to the optional record variable at the
    /// action's location, of the schema `alias` (docs/adr/0055, step 9): `null`
    /// makes it absent, and a record of its schema makes it present — by the name
    /// of a record variable or of an optional record of the same schema, a loop's
    /// record item, `_event.data` when the event's schema is the record's, the
    /// element of a list of its schema at an index, or what an imported algorithm
    /// returns as a record or an optional record of it, or a field of a record that
    /// holds a record or an optional record of it ([`Self::record_field_copy`]).
    /// Nothing in an expression makes a record, so any other value is refused,
    /// naming what is taken.
    fn optional_record_assign(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        alias: &str,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        if is_null_literal(&action.expr) {
            return Ok(());
        }
        let location = action.location.trim();
        if let Some(callee) = self
            .scope
            .whole_value_call(&action.expr)
            .filter(|c| StaticScope::returns_state(c))
        {
            let target = self
                .scope
                .variables
                .iter()
                .find(|v| v.id == location)
                .expect("the location names an optional record variable");
            return self.state_from_call(ctx, action, target, callee);
        }
        if let Some((list, index)) = indexed_element(&action.expr) {
            return self.element_copy(ctx, action, alias, list, index, state);
        }
        let written = action.expr.trim();
        if let Some(held) = self.optional_record_alias(written) {
            if held == alias {
                return Ok(());
            }
            let spelling = action.spellings.get("expr");
            return Err(self.rule_at(
                "<assign>".to_string(),
                &format!(
                    "`{written}` is an optional record of the schema {held}, and `{location}` \
                     holds one of the schema {alias}"
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            ));
        }
        if let Some(judged) = self.record_field_copy(ctx, action, alias, true, state) {
            return judged;
        }
        self.record_of(
            "assign",
            &action.expr,
            action.spellings.get("expr"),
            alias,
            state,
        )
    }

    /// `<assign location="note" expr="_event.data.payload"/>`: the record variable,
    /// or the optional record variable (`optional`), of the schema `alias` at the
    /// action's location takes whole what a field of a record holds
    /// ([`record_field_place`]), copied as a list a place holds is taken whole
    /// (docs/adr/0086, section 6.1): the completion of a verification or an opening
    /// that names a record among them, whose `payload` (`plaintext`) is an
    /// `optional<record:R>` of the record `sce:payload` names (docs/adr/0109, D9).
    /// The field holds a record of the variable's schema, the same record document
    /// whichever alias names it where the field is declared; a field that may be
    /// absent goes only into an optional record, since a record variable always
    /// holds one. `None` for a value that is no such field, which the rule of a
    /// record named whole judges ([`Self::record_of`]).
    fn record_field_copy(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        alias: &str,
        optional: bool,
        state: &str,
    ) -> Option<Result<(), Located<ForgeError>>> {
        use crate::forge::value_type::ValueType;
        let written = action.expr.trim();
        let (_, held) = record_field_place(ctx, written)?;
        let spelling = action.spellings.get("expr");
        // Its names are judged as any expression's are.
        if let Err(refusal) = self.expr(
            ctx,
            written,
            spelling,
            Expected::Hint(InferredType::Unknown),
        ) {
            return Some(Err(refusal));
        }
        let location = action.location.trim();
        let refused = |rule: String| {
            self.rule_at(
                "<assign>".to_string(),
                &rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            )
        };
        let (ty, may_be_absent) = match held.ty {
            ValueType::Optional { elem } => (*elem, true),
            present @ (ValueType::Scalar(_)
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
            | ValueType::Inductive { .. }) => (present, false),
        };
        let record = crate::forge::value_path::Place {
            ty,
            scope: held.scope,
            blob: held.blob,
        };
        let base = &self.scope.type_scope;
        let same_record = crate::forge::value_path::record_identity(Some(base), &record)
            .is_some_and(|identity| {
                base.records
                    .get(alias)
                    .is_some_and(|wanted| wanted.identity == identity)
            });
        if !same_record {
            let named = self
                .statechart_record_alias(&record)
                .unwrap_or_else(|| record.ty.to_string());
            return Some(Err(refused(format!(
                "`{written}` holds a record of the schema {named}, and `{location}` holds one \
                 of the schema {alias}"
            ))));
        }
        if may_be_absent && !optional {
            return Some(Err(refused(format!(
                "`{written}` holds optional<record:{alias}>, which may be absent, and \
                 `{location}` holds record:{alias}, which always holds one: declare \
                 `{location}` optional<record:{alias}> to take it"
            ))));
        }
        Some(Ok(()))
    }

    /// A record of `schema` — a variable, or the element of a list — holds each enum
    /// field in the machine's own type for the enum document the schema imports,
    /// whether or not the document imports it (docs/adr/0054), and that type is a
    /// closed set: an enum that declares `sce:strict-variants="false"` admits values
    /// no variant names, which it has no member for and which no declared name
    /// crosses to an algorithm by. Refused where the record is declared, as a
    /// variable of such an enum is ([`Self::enum_variable`]).
    fn schema_enums_closed(
        &self,
        var: &Variable,
        alias: &str,
        schema: &crate::forge::model::EntrySchema,
    ) -> Result<(), Located<ForgeError>> {
        for field in &schema.fields {
            let crate::forge::model::SceType::Enum(reference) = field.sce_type.present_type()
            else {
                continue;
            };
            let Some(held) = self.held_enums.get(&reference.alias) else {
                continue;
            };
            if held.strict_variants {
                continue;
            }
            let spelling = var.value_type_spelling.as_ref();
            return Err(self.rule_at(
                format!("<data id=\"{}\"> of record:{alias}", var.id),
                &format!(
                    "the field `{}` of record:{alias} holds the enum `{}`, which declares \
                     sce:strict-variants=\"false\": a statechart holds a closed enum, and a \
                     value no variant names has no type to be held in",
                    field.id, held.name
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                &reference.alias,
            ));
        }
        Ok(())
    }

    /// A record variable starts each field at the value its `<sce:set>` writes,
    /// which for an enum field is a variant, and a variant is named through an
    /// enum the document imports. The field holds the enum document its schema
    /// imports whether or not the document imports it too (docs/adr/0054), so a
    /// list of the records, or the payload, needs no import; a record variable
    /// does, and is refused here, before its `<sce:set>` is read as a value of an
    /// enum no name of the document's text stands for. Judged only when the
    /// imports were read: without sibling files there is no schema either.
    fn schema_enums_named(
        &self,
        var: &Variable,
        alias: &str,
        schema: &crate::forge::model::EntrySchema,
    ) -> Result<(), Located<ForgeError>> {
        for field in &schema.fields {
            let crate::forge::model::SceType::Enum(reference) = field.sce_type.present_type()
            else {
                continue;
            };
            if self.enums.iter().any(|e| e.alias == reference.alias) {
                continue;
            }
            let spelling = var.value_type_spelling.as_ref();
            return Err(self.rule_at(
                format!("<data id=\"{}\"> of record:{alias}", var.id),
                &format!(
                    "the field `{}` of record:{alias} holds the enum `{}`, which this document \
                     does not import: a record variable starts the field at a variant, and a \
                     variant is named through the document's own import of the enum document \
                     the schema imports (<sce:import kind=\"enum\">, under any alias). An enum \
                     is the document it is declared in, not the alias another document imports \
                     it under",
                    field.id, reference.alias
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                "",
                &reference.alias,
            ));
        }
        Ok(())
    }

    /// A `<log expr>`: its value is judged as whatever it is, since nothing is
    /// declared where it lands, and is then held to the values every backend
    /// writes as text ([`logged_alike`]). A value of any other type is refused
    /// for every target, where the value is written: the document is compiled
    /// once per target (docs/adr/0003), so a value one backend cannot log is
    /// not accepted for the rest.
    fn log_value(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = action.spellings.get("expr");
        let (ty, held_enum) = self.expr_held(
            ctx,
            &action.expr,
            spelling,
            Expected::Hint(InferredType::Unknown),
        )?;
        if logged_alike(ty, held_enum.is_some()) {
            return Ok(());
        }
        let written = action.expr.trim();
        // At the value as the document spells it, which stands on the
        // `<log>`'s own row; at the element where no spelling was recorded.
        let (line, col, observed) = match spelling.and_then(|s| s.value()) {
            Some(value) => (
                Some(value.row),
                Some(value.col),
                value.on_one_row().map(str::to_string),
            ),
            None => match action.source_location.as_ref() {
                Some(at) => (at.line, at.col, None),
                None => (None, None, None),
            },
        };
        Err(Located::new(
            ScxmlSemanticError::StaticLogUnloggableValue {
                expr: written.to_string(),
                ty: self.spelled_type(ctx, written, ty),
                state: state.to_string(),
                observed,
            }
            .into(),
            self.diag_label,
            line,
            col,
        ))
    }

    /// The type of the value `written` computes, as a `sce:type` spells it,
    /// every bound in its bracket (docs/adr/0086, section 1.2): the type the
    /// variable it names declares, the record a loop's item or the payload taken
    /// whole is of, the type of the field, element or present value a place
    /// holds at the path it writes, and the type it was judged to otherwise.
    fn spelled_type(&self, ctx: &TypeCtx<'_>, written: &str, ty: InferredType) -> String {
        if let Some(value_type) = self
            .scope
            .variables
            .iter()
            .find(|v| v.id == written)
            .and_then(|v| v.value_type.as_ref())
        {
            return value_type.as_attr();
        }
        let record = |alias: &str| {
            format!(
                "{}{alias}",
                crate::forge::model::AlgorithmValueType::RECORD_PREFIX
            )
        };
        if let Some((_, alias)) = self
            .loop_records
            .borrow()
            .iter()
            .find(|(item, _)| item == written)
        {
            return record(alias);
        }
        if written == crate::forge::event_schema_check::EVENT_DATA_PATH {
            if let Some(alias) = self.payload_alias() {
                return record(&alias);
            }
        }
        // A field of a record, at any depth: the judged type has no bound, and
        // the place's type states every one its schema declares.
        if let Some(place) = self.whole_place(ctx, written) {
            return match self.statechart_record_alias(&place) {
                Some(alias) => record(&alias),
                None => place.ty.to_string(),
            };
        }
        ty.describe()
    }

    /// docs/adr/0206, D5 item 1: the refusal of a whole list, map or set,
    /// `written` in the attribute `attr` of `element`, into a place whose bound
    /// is an open value the build does not prove it fits on every open; `rule`
    /// says why, and the refusal is placed on `spelling`.
    fn open_bound_unproved(
        &self,
        element: String,
        attr: &str,
        written: &str,
        rule: String,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
    ) -> Located<ForgeError> {
        Located::new(
            crate::forge::error::ValidationError::OpenBoundUnproved {
                element,
                attr: attr.to_string(),
                value: written.to_string(),
                rule,
            }
            .into(),
            self.diag_label,
            spelling.map(|s| s.row()),
            spelling.map(|s| s.col()),
        )
    }

    /// A refusal under the rule `rule`, placed at `line`/`col`: the one shape
    /// every refusal of this pass takes, whatever the rule says.
    fn rule_at(
        &self,
        construct: String,
        rule: &str,
        line: Option<u32>,
        col: Option<u32>,
        state: &str,
        value: &str,
    ) -> Located<ForgeError> {
        Located::new(
            ScxmlSemanticError::StaticDatamodelRule {
                construct,
                datamodel: Datamodel::SceStatic.as_str().to_string(),
                rule: rule.to_string(),
                state: state.to_string(),
                observed: (!value.is_empty()).then(|| value.to_string()),
            }
            .into(),
            self.diag_label,
            line,
            col,
        )
    }

    /// A `<send>` carries its data one way, as content or as pairs, so a
    /// `namelist` beside its `<content expr>` is refused. A
    /// `<param>` beside it never comes here: the content model of `<send>`
    /// admits no such child ([`crate::scxml_content_model`]).
    fn no_namelist_beside_content(
        &self,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        if action.namelist.trim().is_empty() {
            return Ok(());
        }
        let written = action.contentexpr.trim();
        let spelling = action.contentexpr_spelling.as_ref();
        Err(self.rule_at(
            format!("<content expr=\"{written}\">"),
            "a <send> carries its data as <content> or as a `namelist`, and never as both",
            spelling.map(|s| s.row()),
            spelling.map(|s| s.col()),
            state,
            written,
        ))
    }

    /// A `<send>`'s `delayexpr`: a string, the CSS2 time the delay is written
    /// in (`5s`, `100ms`), computed from the machine's fields when the send
    /// runs — `wait + 'ms'` for an integer `wait`. A number alone is no time and
    /// is refused where it is written, as the type of any other string slot is;
    /// the delay's own text is read as a time when the send runs, and one that
    /// is none is an argument that cannot be evaluated. The element takes one
    /// delay, a written one or an expression, so a `delay` beside it is refused.
    fn delay_expr(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = action.spellings.get("delayexpr");
        if !action.delay.trim().is_empty() {
            return Err(self.rule_at(
                format!("delayexpr=\"{}\"", action.delayexpr),
                "a <send> carries its delay as `delay` or as `delayexpr`, and never as both",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                &action.delayexpr,
            ));
        }
        self.expr(
            ctx,
            &action.delayexpr,
            spelling,
            Expected::Slot(InferredType::Str),
        )?;
        if let Some(why) = unbounded_delay(&action.delayexpr, ctx) {
            return Err(self.rule_at(
                format!("delayexpr=\"{}\"", action.delayexpr),
                &format!(
                    "a `delayexpr` is a text the data model bounds, as every text a \
                     machine holds is, so an engine with no heap can hold it \
                     (docs/adr/0134): {why}"
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                &action.delayexpr,
            ));
        }
        Ok(())
    }

    /// A `<send>`'s `eventexpr`: a string, the name of the event the send
    /// delivers, computed from the machine's fields when the send runs. A name
    /// that is empty names no event and is an argument that cannot be
    /// evaluated, as it is under every data model. The element names its event
    /// one way, a written one or an expression, so an `event` beside it is
    /// refused.
    fn event_expr(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = action.spellings.get("eventexpr");
        if !action.event.trim().is_empty() {
            return Err(self.rule_at(
                format!("eventexpr=\"{}\"", action.eventexpr),
                "a <send> names its event as `event` or as `eventexpr`, and never as both",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                &action.eventexpr,
            ));
        }
        self.expr(
            ctx,
            &action.eventexpr,
            spelling,
            Expected::Slot(InferredType::Str),
        )?;
        Ok(())
    }

    /// A `<send>`'s `sce:answers` (docs/adr/0240, D1): a string, the `_event.invokeid` of the
    /// request the reply answers, which the document kept when the request arrived, computed
    /// from the machine's fields when the send runs. Held to a send of an event its target's
    /// peer table lists as a reply: a written event of the `service.response` pattern
    /// (SCE_MESH.md section 8.1) sent to a Mesh peer, since a peer's table lists as replies
    /// exactly the events of that pattern the machine sends it (`crate::mesh::codegen`). The
    /// peer is one the document writes (`target="#peer"`), or an instance of an open machine a
    /// computed target names by the one kind of route that reaches one
    /// (`sce:targets="mesh://machine/{instance}"`). Any other send has no request to answer, and
    /// one whose event is computed names no entry of a table, so each is refused where it is
    /// written.
    fn answers(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = action.answers_spelling.as_ref();
        let reply = action.eventexpr.trim().is_empty()
            && crate::communication_pattern::detect_pattern(&action.event)
                == Some(crate::communication_pattern::CommunicationPattern::ServiceResponse);
        let peer = crate::host_processor_analyzer::is_static_mesh_send(action)
            || crate::host_processor_analyzer::is_static_instance_send(action)
            || (crate::host_processor_analyzer::may_name_a_mesh_peer(action)
                && !action.targets.is_empty()
                && action
                    .targets
                    .iter()
                    .all(|route| crate::host_processor_analyzer::instance_route(route).is_some()));
        if !(reply && peer) {
            return Err(self.rule_at(
                format!("sce:answers=\"{}\"", action.answers),
                "`sce:answers` names the request a reply answers, so it belongs only on a send \
                 whose event its target's peer table lists as a reply: a written \
                 `service.response.*` event sent to a Mesh peer, by a written `target=\"#peer\"` \
                 or to an instance of an open machine by `sce:targets=\"mesh://machine/{instance}\"`",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                &action.answers,
            ));
        }
        self.expr(
            ctx,
            &action.answers,
            spelling,
            Expected::Slot(InferredType::Str),
        )?;
        Ok(())
    }

    /// The `sce:origin` and `sce:version` of a `<send>` (docs/adr/0238, step 8): two strings
    /// computed from the machine's fields when the send runs, the thing an observation is of and
    /// the version it says of it. Held to a `<send type="sce:journal">`, the one send that makes an
    /// entry, and written together: the pair names the entry, so an origin with no version would
    /// have every later observation of its thing taken for a repeat of the first, and a version of
    /// no thing names nothing.
    fn observation(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let written = [
            (
                "sce:origin",
                action.observed_origin.as_str(),
                action.observed_origin_spelling.as_ref(),
            ),
            (
                "sce:version",
                action.observed_version.as_str(),
                action.observed_version_spelling.as_ref(),
            ),
        ];
        let rule = if !crate::forge::journal::is_journal_send(action) {
            Some(
                "`sce:origin` and `sce:version` name what an entry of an observed stream is of, \
                 and only a <send type=\"sce:journal\"> makes an entry",
            )
        } else if written.iter().any(|(_, value, _)| value.is_empty()) {
            Some(
                "an observation is named by the thing it is of and by the version it says of it, \
                 so `sce:origin` and `sce:version` are written together",
            )
        } else {
            None
        };
        for (attribute, value, spelling) in written {
            if value.is_empty() {
                continue;
            }
            if let Some(rule) = rule {
                return Err(self.rule_at(
                    format!("{attribute}=\"{value}\""),
                    rule,
                    spelling.map(|s| s.row()),
                    spelling.map(|s| s.col()),
                    state,
                    value,
                ));
            }
            self.expr(ctx, value, spelling, Expected::Slot(InferredType::Str))?;
        }
        Ok(())
    }

    /// A `<send>`'s `targetexpr`: a string, the target the send is routed to,
    /// computed from the machine's fields when the send runs and chosen among
    /// the values the document declares as `sce:targets`
    /// (docs/adr/0005, decision 3) — a generated machine has no script engine to
    /// learn where it can send, so the routes it can ever use are written down. An
    /// expression with no declared set is refused where it is written, naming the
    /// attribute to add. The element takes one target, a written one or an
    /// expression, so a `target` beside it is refused.
    fn target_expr(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = action.spellings.get("targetexpr");
        if !action.target.trim().is_empty() {
            return Err(self.rule_at(
                format!("targetexpr=\"{}\"", action.targetexpr),
                "a <send> names its target as `target` or as `targetexpr`, and never as both",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                &action.targetexpr,
            ));
        }
        if action.targets.is_empty() {
            return Err(self.rule_at(
                format!("targetexpr=\"{}\"", action.targetexpr),
                "a computed target is chosen among the routes the document declares, since \
                 this data model has no engine to learn them when the send runs: add \
                 `sce:targets` naming each value the expression can take",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                &action.targetexpr,
            ));
        }
        self.expr(
            ctx,
            &action.targetexpr,
            spelling,
            Expected::Slot(InferredType::Str),
        )?;
        Ok(())
    }

    /// A `<send>`'s `typeexpr`: a string, the Event I/O Processor the send is
    /// delivered through, computed from the machine's fields when the send runs
    /// and chosen among the types the document declares as `sce:types`
    /// (docs/adr/0005, decision 3). An expression with no declared set is refused
    /// where it is written, naming the attribute to add. The element takes one
    /// type, a written one or an expression, so a `type` beside it is refused; and
    /// a computed target beside a computed type is refused, since a target chosen
    /// among `#_` locations is no address for the HTTP processor the type may name.
    fn type_expr(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = action.spellings.get("typeexpr");
        let refuse = |rule: &str| {
            self.rule_at(
                format!("typeexpr=\"{}\"", action.typeexpr),
                rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                &action.typeexpr,
            )
        };
        if !action.send_type.trim().is_empty() {
            return Err(refuse(
                "a <send> names its type as `type` or as `typeexpr`, and never as both",
            ));
        }
        if !action.targetexpr.trim().is_empty() {
            return Err(refuse(
                "a <send> computes its type or its target, not both: a target chosen among \
                 `#_` locations is no address for the HTTP processor the type may name",
            ));
        }
        if action.types.is_empty() {
            return Err(refuse(
                "a computed type is chosen among the processors the document declares, since \
                 this data model has no engine to learn them when the send runs: add \
                 `sce:types` naming each value the expression can take",
            ));
        }
        self.expr(
            ctx,
            &action.typeexpr,
            spelling,
            Expected::Slot(InferredType::Str),
        )?;
        Ok(())
    }

    /// A `<cancel>`'s `sendidexpr`: a string, the id of the send to cancel,
    /// computed from the machine's fields when the cancel runs. An id no send
    /// holds cancels nothing, as it does under every data model. The element
    /// names the send one way, a written id or an expression, so a `sendid`
    /// beside it is refused.
    fn sendid_expr(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = action.spellings.get("sendidexpr");
        if !action.sendid.trim().is_empty() {
            return Err(self.rule_at(
                format!("sendidexpr=\"{}\"", action.sendidexpr),
                "a <cancel> names its send as `sendid` or as `sendidexpr`, and never as both",
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                &action.sendidexpr,
            ));
        }
        self.expr(
            ctx,
            &action.sendidexpr,
            spelling,
            Expected::Slot(InferredType::Str),
        )?;
        Ok(())
    }

    /// A `<send>`'s `idlocation`: the string variable the machine writes the id
    /// it generates for the send to, so that a later `<cancel>` can name it. The
    /// id is written before any other argument is read, and is the send's own,
    /// so the element takes one id, a written one or a generated one.
    ///
    /// The machine is built with no error to raise for a write that does not fit
    /// (§scxml-4.9), so a variable that declares a bound declares one the id
    /// always fits: [`AUTO_SEND_ID_MAX_BYTES`] plus the terminator a C buffer
    /// holds, 32. And the place is a variable the document declares — not a
    /// record's field, a list's element, or what a `<foreach>` binds, which
    /// would be a copy no one reads.
    fn send_idlocation(&self, action: &Action, state: &str) -> Result<(), Located<ForgeError>> {
        let spelling = action.spellings.get("idlocation");
        let refuse = |rule: &str| {
            self.rule_at(
                format!("idlocation=\"{}\"", action.idlocation),
                rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                &action.idlocation,
            )
        };
        if !action.id.trim().is_empty() {
            return Err(refuse(
                "a <send> carries its id as `id` or has the machine generate one for \
                 `idlocation`, and never both",
            ));
        }
        let Some(variable) = self.idlocation_variable(&action.idlocation) else {
            return Err(refuse(IDLOCATION_NAMES_A_STRING_VARIABLE));
        };
        match variable.capacity() {
            Some(capacity) if capacity <= AUTO_SEND_ID_MAX_BYTES => Err(refuse(&format!(
                "the id a machine generates is up to {AUTO_SEND_ID_MAX_BYTES} UTF-8 bytes, \
                 and the variable it is written to declares an sce:capacity of {capacity}: \
                 a bound the id fits, with room for a C buffer's terminator, is at least {}",
                AUTO_SEND_ID_MAX_BYTES + 1
            ))),
            _ => Ok(()),
        }
    }

    /// The variable an `idlocation` (`location`, as written) names, when it is
    /// one the place an id is written to can be: a string variable the document
    /// declares, and not a record's field, a list's element, or what a
    /// `<foreach>` binds, which would be a copy no one reads. `None` otherwise,
    /// refused with [`IDLOCATION_NAMES_A_STRING_VARIABLE`]. One answer for a
    /// `<send>`'s and an `<invoke>`'s.
    fn idlocation_variable(&self, location: &str) -> Option<&crate::model::Variable> {
        let location = location.trim();
        let variable = self
            .scope
            .variables
            .iter()
            .find(|v| v.id == location)
            .filter(|_| !self.loop_names.borrow().iter().any(|name| name == location));
        // An `optional<string>` takes the id as a string, which is present
        // (docs/adr/0055).
        let is_string = variable.and_then(|v| v.value_type.as_ref()).and_then(|t| {
            t.scalar()
                .or_else(|| t.optional_elem().and_then(|elem| elem.scalar()))
        }) == Some(&crate::forge::model::SceType::String);
        variable.filter(|_| is_string)
    }

    /// An `<invoke>`'s `idlocation`: the string variable the machine writes the
    /// id each start of a child session is started under to, `<state>.<start>.<id>`
    /// (docs/adr/0045), the id the child's events carry as `_event.invokeid`
    /// and a saved tree holds as the child's `invokeid`. Only a child session's
    /// start generates an id; a host-run invocation and a Mesh request are
    /// started under the one the build wrote, which `id` names.
    ///
    /// The variable is one the document declares, a string, and of a bound the
    /// longest id fits: the start count is a `u64`, up to twenty digits, and a
    /// C buffer holds a terminator beside it. The write then has nothing to
    /// fail at, so the machine needs no error to raise for it.
    fn invoke_idlocation(
        &self,
        invoke: &Invoke,
        state: &str,
        line: Option<u32>,
        col: Option<u32>,
    ) -> Result<(), Located<ForgeError>> {
        let base = invoke.base();
        let refuse = |rule: &str| {
            self.rule_at(
                format!("idlocation=\"{}\"", base.idlocation),
                rule,
                line,
                col,
                state,
                &base.idlocation,
            )
        };
        if !matches!(invoke, Invoke::Scxml(_) | Invoke::Hybrid(_)) {
            return Err(refuse(
                "an idlocation stores the id a start of a child session generates; a \
                 host-run invocation or a Mesh request is started under the id the build \
                 wrote, so write `id` where the document must name it",
            ));
        }
        // docs/adr/0109, D12: the id is written, and a value the deployment
        // supplies is never written.
        if let Some(refusal) =
            self.deployment_value_written("<invoke>", "idlocation", &base.idlocation, line, col)
        {
            return Err(refusal);
        }
        let Some(variable) = self.idlocation_variable(&base.idlocation) else {
            return Err(refuse(IDLOCATION_NAMES_A_STRING_VARIABLE));
        };
        if let Some(ty) = variable.value_type.as_ref().filter(|ty| ty.is_regexp()) {
            return Err(refuse(&regexp_written_unchecked(&variable.id, ty)));
        }
        let longest = invoke_id_max_bytes(state, &base.invoke_id);
        match variable.capacity() {
            Some(capacity) if capacity <= longest => Err(refuse(&format!(
                "the id a start of this invoke is started under is up to {longest} UTF-8 \
                 bytes (`{state}.<start>.{}`, the start a count of up to twenty digits), \
                 and the variable it is written to declares an sce:capacity of {capacity}: \
                 a bound the id fits, with room for a C buffer's terminator, is at least {}",
                base.invoke_id,
                longest + 1
            ))),
            _ => Ok(()),
        }
    }

    /// The `<content expr>` of a `<send>` or of a `<final>`'s `<donedata>`
    /// (`element`): the data of the event it is written for, whole: the
    /// receiver's `_event.data` is the value `<content>` gave (docs/adr/0086,
    /// section 5.2, amended 2026-12-03).
    ///
    /// A place that holds a record ([`content_record_of`]) is that data, a record
    /// of the event's schema: where the build knows the schema, the record is held
    /// to it as one value ([`Self::content_fits_schema`]). It crosses as the pairs
    /// of its fields, each the `<param name="f" expr="record.f"/>` it abbreviates
    /// and held to the rule that param is, a composed field included, which the
    /// element's pairs carry ([`crate::model::Action::payload_pairs`]): the
    /// fields are what this answers.
    ///
    /// A place that holds a list, a map or a set is no event's data: a typed
    /// event is a record of the fields its schema declares, and such a value
    /// crosses as one of them, by name. Any other expression is the one value the
    /// event carries, judged as a param's value is ([`WireParam::of_content`]),
    /// and answers `None`; where the event's schema declares a field every
    /// delivery carries, one value gives it none and is refused
    /// ([`Self::content_gives_every_field`]).
    fn content_payload(
        &self,
        ctx: &TypeCtx<'_>,
        content: &ContentExpr<'_>,
        state: &str,
    ) -> Result<Option<Vec<String>>, Located<ForgeError>> {
        let ContentExpr {
            element,
            written,
            spelling,
            carrier,
            event,
        } = *content;
        let written = written.trim();
        let (line, col) = (spelling.map(|s| s.row()), spelling.map(|s| s.col()));
        let construct = format!("<content expr=\"{written}\">");
        let record = content_record_of(
            ctx,
            &self.scope.type_scope,
            &self.loop_records.borrow(),
            self.schemas,
            written,
        );
        if let Some(record) = record {
            match (event, &record.place) {
                (Some(event), Some(place)) => {
                    self.content_fits_schema(event, place, &record.fields, content, state)?;
                }
                // The item of a `<foreach>` over a list of records is read field
                // by field, each held to the schema as a param is.
                (Some(event), None) => {
                    self.content_gives_every_field(event, &record.fields, content)?;
                }
                (None, _) => {}
            }
            return Ok(Some(record.fields));
        }
        if let Some(place) = crate::forge::expr::written_place(written)
            .and_then(|path| ctx.value_of(&path))
            .filter(|place| holds_a_collection(&place.ty))
        {
            return Err(self.rule_at(
                construct,
                &format!(
                    "`{written}` holds `{}`, and the data of an event of this data model is a \
                     record of the fields its schema declares: a list, a map or a set crosses as \
                     a field of that record, by the name of the place that holds it \
                     (<param name=\"f\" expr=\"{written}\"/>)",
                    place.ty
                ),
                line,
                col,
                state,
                written,
            ));
        }
        // One value is no record of the event's fields, so it gives none of
        // them, as a `<send>` of no pair gives none.
        if let Some(event) = event {
            self.content_gives_every_field(event, &[], content)?;
        }
        // Anything else is the one value the element carries: what the
        // expression computes is the event's data as it is, held to the rule a
        // param's value is.
        self.wire_param(
            ctx,
            &WireParam::of_content(written, spelling),
            element,
            carrier,
            state,
        )?;
        Ok(None)
    }

    /// The record `place` holds, which the `<content expr>` `content` names, is
    /// the data of `event` whole, so it is held to the schema this document
    /// imports for that event as one value (docs/adr/0086, section 5.2, amended
    /// 2026-12-03). It fits where it is a record of that schema (section 5.1: one
    /// document, or two revisions of one schema). A record of another document is
    /// the object of its `fields`, as the same pairs written as params are: it
    /// fits where it holds no field the schema does not declare and every field
    /// the schema's first revision declares (a field a later revision added is
    /// read where a delivery lacks it), and each field is then held to the
    /// schema's field of its name as that param is ([`Self::composed_param`],
    /// [`Self::received`]). One that does not fit is refused once, naming the
    /// schema, the record and the field. An event this document imports no
    /// schema for has nothing to hold it to.
    fn content_fits_schema(
        &self,
        event: &str,
        place: &crate::forge::value_path::Place,
        fields: &[String],
        content: &ContentExpr<'_>,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::value_type::ValueType;
        let Some((alias, schema)) = self
            .lift_schemas
            .iter()
            .find(|(_, schema)| schema.event_name == event)
        else {
            return Ok(());
        };
        let base = &self.scope.type_scope;
        let names = ScopedNames {
            from: crate::forge::value_path::scope_at(base, &place.scope),
            to: Some(base),
        };
        let whole = ValueType::Record {
            alias: alias.clone(),
        };
        if crate::forge::value_type::fits(&place.ty, &whole, &names).is_ok() {
            return Ok(());
        }
        let Some(declared) = base.records.get(alias) else {
            return Ok(());
        };
        let written = content.written.trim();
        let spelling = content.spelling;
        let refuse = |why: String| {
            self.rule_at(
                format!("<content expr=\"{written}\"> of <send event=\"{event}\">"),
                &format!(
                    "the schema `{}` this document declares `{event}` by reads the content as \
                     the event's data whole, and `{written}` is a `{}`, {why}: the content is a \
                     record of that schema's fields, so no delivery of it fits that schema, and \
                     each would be refused where it arrives",
                    schema.name, place.ty
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            )
        };
        if let Some(stray) = fields
            .iter()
            .find(|field| !declared.fields.iter().any(|(id, _)| id == *field))
        {
            return Err(refuse(format!(
                "which holds the field `{stray}` that schema does not declare"
            )));
        }
        self.content_gives_every_field(event, fields, content)
    }

    /// Refuse the `<content expr>` `content` of a `<send>` of `event` whose
    /// `fields` leave out one every delivery of the event carries (docs/adr/0086,
    /// section 10.1): what the send is refused as where its `<param>`s leave it
    /// out ([`crate::forge::event_schema_check::fields_left_out`]). An event this
    /// document imports no schema for has no field to give.
    fn content_gives_every_field(
        &self,
        event: &str,
        fields: &[String],
        content: &ContentExpr<'_>,
    ) -> Result<(), Located<ForgeError>> {
        let written = content.written.trim();
        let refusal = self
            .lift_schemas
            .values()
            .find(|schema| schema.event_name == event)
            .and_then(|schema| {
                crate::forge::event_schema_check::fields_left_out(
                    self.document,
                    event,
                    schema,
                    |field| fields.iter().any(|given| given == field),
                    Some(&format!("<content expr=\"{written}\">")),
                    Some(written.to_string()),
                )
            });
        match refusal {
            None => Ok(()),
            Some(refusal) => Err(Located::new(
                refusal.into(),
                self.diag_label,
                content.spelling.map(|s| s.row()),
                content.spelling.map(|s| s.col()),
            )),
        }
    }

    /// A `<param>` of a `<send>`, of an `<invoke>` the host runs or of a
    /// `<donedata>`, judged as the value that crosses as data (SCE Accepted
    /// Subset §2.15): to the host, or on the event a `<final>` raises.
    ///
    /// Its expression is read from the machine's fields when the element runs,
    /// and lowered to native code that makes the value both the text the
    /// pair crosses as and the JSON value in the event's data. That holds for
    /// the values every backend spells alike
    /// ([`InferredType::wire_param_slot`]); any other is refused where it is
    /// written rather than dropped, or carried differently by two backends. A
    /// value read from the triggering event's payload is carried on as any
    /// other, where the walk is in a transition on an event that declares the
    /// schema the payload is read through: the transition's content then runs
    /// only for a delivery that carried one, as an `<assign>` that reads it
    /// does. Anywhere else (an entry, an exit, an invoke, a `<final>`, an event
    /// with no schema) no payload is in scope, and the read is refused.
    ///
    /// `element` names the element a refusal places the param in. A `location`
    /// is read as an expression naming a variable, which is what it is.
    fn wire_param(
        &self,
        ctx: &TypeCtx<'_>,
        param: &WireParam<'_>,
        element: &str,
        carrier: Carrier,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        if param.is_static_literal {
            return Ok(());
        }
        let (written, spelling) = (param.written, param.spelling);
        if written.trim().is_empty() {
            // Every place of this data model is declared and typed, so a
            // `<param>` whose `location` (or `expr`) is empty is known here to
            // name no value, and is refused by the build rather than left out
            // when its element runs, as a `location` that names no declared
            // variable is by the expression it is read as (docs/adr/0167,
            // "Decided while building"). A `<content expr>` has no name and no
            // `location`, and is not this.
            if param.name.is_empty() {
                return Ok(());
            }
            return Err(Located::in_file(
                ExpressionSite::new(written, spelling).place(
                    crate::forge::error::ExprError::Empty {
                        what: "<param> location",
                    }
                    .at(None),
                ),
                self.diag_label,
            ));
        }
        // A param is placed at its own element, a `namelist` name (which has
        // none) at the attribute it is written in.
        let (line, col) = match (param.source_location, spelling) {
            (Some(at), _) => (at.line, at.col),
            (None, Some(spelling)) => (Some(spelling.row()), Some(spelling.col())),
            (None, None) => (None, None),
        };
        // A value of no name is the `<content expr>` a `<send>` carries whole.
        let (construct, what) = if param.name.is_empty() {
            (
                format!("<content expr=\"{written}\"> of {element}"),
                "a <content expr>",
            )
        } else if param.within.is_some() {
            (param.construct(element), "a field of a <content expr>")
        } else {
            (param.construct(element), "a <param>")
        };
        if crate::forge::expr::references_event_data_lexically(written)
            && !self.payload_declared.get()
        {
            return Err(self.rule_at(
                construct,
                &format!(
                    "{what} of this data model is read from the machine's fields when its \
                     element runs; the triggering event's payload is read only in a transition \
                     on an event that declares a schema, so copy the value into a variable \
                     there first"
                ),
                line,
                col,
                state,
                written,
            ));
        }
        let ty = self.expr(
            ctx,
            written,
            spelling,
            Expected::Hint(InferredType::Unknown),
        )?;
        // A JSON object of no schema crosses as the object it is where the
        // element carries JSON, and as no text (docs/adr/0163, "Amendment
        // (2026-12-25)", A6).
        self.json_object_crosses(ctx, param, element, carrier)?;
        if matches!(
            ty,
            InferredType::JsonObject
                | InferredType::Optional(crate::forge::types::OptionalElem::JsonObject)
        ) {
            self.carried_through_an_index(param, || construct.clone(), state)?;
        }
        if ty == InferredType::JsonObject {
            return Ok(());
        }
        // A whole union crosses only as a field of an event schema's union, by
        // its name (docs/adr/0092, section 6.1 item 7), which no lowering
        // spells yet: one carried here is refused by its type, for every
        // backend, rather than as a value of no wire spelling.
        if let Some(held) = self
            .whole_place(ctx, written)
            .filter(|place| holds_whole_union(&place.ty))
        {
            return Err(self.rule_at(
                construct,
                &format!(
                    "`{}` holds `{}`, and a whole union crosses only as a field of an event \
                     schema's union, which no backend lowers yet (docs/adr/0092, section 6.1 \
                     item 7): {what} carries its tag or a field its tests prove instead",
                    written.trim(),
                    held.ty
                ),
                line,
                col,
                state,
                written,
            ));
        }
        match self.wire_value_enum(ctx, written) {
            Ok(Some(_)) => return Ok(()),
            Ok(None) => {}
            Err(refusal) => {
                return Err(Located::in_file(
                    ExpressionSite::new(written, spelling).place(refusal),
                    self.diag_label,
                ))
            }
        }
        // An optional value crosses as JSON, `null` when absent and its value
        // when present; a carrier that is text alone has no spelling for an
        // absent one (docs/adr/0055, section 4).
        if let InferredType::Optional(elem) = ty {
            let rule = match carrier {
                Carrier::Text => Some(format!(
                    "{what} of {element} crosses as text alone, which has no spelling for an \
                     absent value, and `{}` is {}: read it with a default (`{} ?? <value>`), or \
                     carry its `.value` where a `!== null` test proves it present",
                    written.trim(),
                    ty.describe(),
                    written.trim()
                )),
                Carrier::Json => {
                    let crosses = match elem {
                        crate::forge::types::OptionalElem::Enum => matches!(
                            self.wire_value_held(ctx, written),
                            Ok(crate::forge::static_enum::Held::Optional(_))
                        ),
                        crate::forge::types::OptionalElem::Record => false,
                        crate::forge::types::OptionalElem::JsonObject => true,
                        present => present.present().wire_param_slot().is_some(),
                    };
                    (!crosses).then(|| {
                        format!(
                            "{what} crosses as a JSON value, `null` when absent and the value \
                             when present, and {} has no such spelling yet: an optional record, \
                             and an optional enum value of a loop's item, cross no value",
                            ty.describe()
                        )
                    })
                }
            };
            return match rule {
                None => Ok(()),
                Some(rule) => Err(self.rule_at(construct, &rule, line, col, state, written)),
            };
        }
        if ty.wire_param_slot().is_none() {
            return Err(self.rule_at(
                construct,
                &format!(
                    "{what} crosses as text and as a JSON value, which every \
                     backend spells alike for a bool, a string, a byte string (as its \
                     Latin-1 text), an integer (a 64-bit one as the text of its digits), a \
                     decimal (as its canonical text), a real, and an enum value held by a \
                     variable or by a field of a record variable (as the name its enum \
                     declares); a list, a record and an enum value of a loop's item have no \
                     such spelling yet"
                ),
                line,
                col,
                state,
                written,
            ));
        }
        Ok(())
    }

    /// The enum `written`, a value that crosses as data, is a value of.
    ///
    /// An enum value crosses as the name its enum declares for it, a string as a
    /// saved state holds one, so every backend spells it alike. Only a variable, a
    /// field of a record variable or a field of the payload is read that way: a
    /// value of a loop's record item has no lowering here yet.
    fn wire_value_enum(
        &self,
        ctx: &TypeCtx<'_>,
        written: &str,
    ) -> Result<Option<String>, crate::forge::expr::Refusal> {
        Ok(self.wire_value_held(ctx, written)?.present_enum())
    }

    /// [`Self::wire_value_enum`]'s reading of `written` as an enum value,
    /// present or optional ([`crate::forge::static_enum::Held`]).
    fn wire_value_held(
        &self,
        ctx: &TypeCtx<'_>,
        written: &str,
    ) -> Result<crate::forge::static_enum::Held, crate::forge::expr::Refusal> {
        let held_by_a_variable = |name: &str| self.enum_of_wire_value(name);
        let reading = crate::forge::static_enum::EnumReading {
            var_alias: &held_by_a_variable,
            calls: &|name| self.scope.call_enums(name),
        };
        crate::forge::static_enum::value_held(written, ctx, &reading)
    }

    /// A `<sce:render>` (docs/adr/0087, section 3.1, item 6): `template` a text
    /// template the document imports; `location` a `string[N]` variable whose
    /// bound is at least the template's `MAX_LEN`; and one `<sce:set>` for each
    /// hole and no other, each value fitting its hole (docs/adr/0086, section
    /// 5.1): a text of a bound at most the hole's, an integer of the hole's own
    /// type, a value of the enum document the hole's enum is. Each refusal is
    /// placed on the attribute that breaks it.
    fn render(&self, ctx: &TypeCtx<'_>, action: &Action) -> Result<(), Located<ForgeError>> {
        use crate::forge::error::ValidationError;
        use crate::forge::model::{HoleKind, SceType};
        let at =
            |error: ForgeError, spelling: Option<&crate::attribute_spelling::AttributeSpelling>| {
                Located::new(
                    error,
                    self.diag_label,
                    spelling.map(|s| s.row()),
                    spelling.map(|s| s.col()),
                )
            };
        let alias = action.render_template.trim();
        let Some(template) = self.text_templates.get(alias) else {
            return Err(at(
                ValidationError::InvalidAttribute {
                    element: "<sce:render>".to_string(),
                    attr: "template".to_string(),
                    value: alias.to_string(),
                    allowed: self.text_templates.keys().cloned().collect(),
                }
                .into(),
                action.spellings.get("template"),
            ));
        };

        // The location: a string variable, whose bound holds every rendering.
        let location = action.location.trim();
        let is_text = |var: &&Variable| {
            var.value_type
                .as_ref()
                .and_then(|t| t.scalar())
                .is_some_and(|s| matches!(s, SceType::String))
        };
        let bound = self
            .scope
            .variables
            .iter()
            .filter(is_text)
            .find(|v| v.id == location)
            .and_then(Variable::capacity);
        let Some(bound) = bound else {
            return Err(at(
                ValidationError::InvalidAttribute {
                    element: "<sce:render>".to_string(),
                    attr: "location".to_string(),
                    value: location.to_string(),
                    allowed: self
                        .scope
                        .variables
                        .iter()
                        .filter(is_text)
                        .map(|v| v.id.clone())
                        .collect(),
                }
                .into(),
                action.spellings.get("location"),
            ));
        };
        if u64::from(bound) < template.max_len {
            return Err(at(
                ValidationError::RenderBound {
                    template: alias.to_string(),
                    location: location.to_string(),
                    bound,
                    max_len: template.max_len,
                }
                .into(),
                action.spellings.get("location"),
            ));
        }

        // The holes: each given once, each value fitting its hole.
        let holes =
            |hole: &str,
             detail: String,
             spelling: Option<&crate::attribute_spelling::AttributeSpelling>| {
                at(
                    ValidationError::RenderHoles {
                        template: alias.to_string(),
                        hole: hole.to_string(),
                        detail,
                    }
                    .into(),
                    spelling,
                )
            };
        let mut given: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for set in &action.render_sets {
            let name = set.name.trim();
            let spelling = set.expr_spelling.as_ref();
            let Some(hole) = template.model.hole(name) else {
                let declared: Vec<&str> =
                    template.model.holes.iter().map(|h| h.id.as_str()).collect();
                return Err(holes(
                    name,
                    format!(
                        "is given by a <sce:set> and is no hole of the template: its holes are {}",
                        declared.join(", ")
                    ),
                    spelling,
                ));
            };
            if !given.insert(name) {
                return Err(holes(
                    name,
                    "is given twice: a <sce:render> gives each hole of its template once"
                        .to_string(),
                    spelling,
                ));
            }
            match &hole.kind {
                HoleKind::Text { max, .. } => {
                    let ty =
                        self.expr(ctx, &set.expr, spelling, Expected::Hint(InferredType::Str))?;
                    if ty != InferredType::Str {
                        return Err(holes(
                            name,
                            format!(
                                "is a text of string[{}], and is given a value of {}",
                                max.max,
                                self.spelled_type(ctx, &set.expr, ty)
                            ),
                            spelling,
                        ));
                    }
                    match declared_text_bound(ctx, &set.expr) {
                        Some(given_bound) if given_bound <= max.max => {}
                        Some(given_bound) => {
                            return Err(holes(
                                name,
                                format!(
                                    "is a text of string[{}], and is given a text of up to \
                                     {given_bound} bytes: a value fits a hole whose bound is at \
                                     least its own (docs/adr/0086, section 5.1)",
                                    max.max
                                ),
                                spelling,
                            ));
                        }
                        None => {
                            return Err(holes(
                                name,
                                format!(
                                    "is a text of string[{}], and is given a text whose bound \
                                     nothing declares: give a variable, a field or a literal of \
                                     at most {} bytes",
                                    max.max, max.max
                                ),
                                spelling,
                            ));
                        }
                    }
                }
                HoleKind::Integer(integer) => {
                    let slot = InferredType::from_sce_type(integer);
                    let ty = self.expr(ctx, &set.expr, spelling, Expected::Hint(slot))?;
                    // A literal takes the hole's type where it holds the value,
                    // which the expression's own judge says of it in that slot.
                    if ty == InferredType::UntypedInt {
                        self.expr(ctx, &set.expr, spelling, Expected::Slot(slot))?;
                    } else if ty != slot {
                        return Err(holes(
                            name,
                            format!(
                                "is a {}, and is given a value of {}: a number fits only its own \
                                 type (docs/adr/0086, section 5.1)",
                                integer.as_attr(),
                                self.spelled_type(ctx, &set.expr, ty)
                            ),
                            spelling,
                        ));
                    }
                }
                HoleKind::Enum(reference) => {
                    let (_, held) = self.expr_held(
                        ctx,
                        &set.expr,
                        spelling,
                        Expected::Hint(InferredType::Unknown),
                    )?;
                    let same_document = held
                        .as_deref()
                        .and_then(|a| self.enum_documents.get(a))
                        .zip(template.enums.get(&hole.id))
                        .is_some_and(|(value, hole)| value.key == hole.key);
                    if !same_document {
                        let got = match &held {
                            Some(alias) => format!(
                                "a value of enum:{alias}, which is not the enum document the \
                                 template's is"
                            ),
                            None => "a value of no enum this document imports".to_string(),
                        };
                        return Err(holes(
                            name,
                            format!(
                                "is a value of enum:{} (as the template imports it), and is \
                                 given {got}",
                                reference.alias
                            ),
                            spelling,
                        ));
                    }
                }
            }
        }
        if let Some(missing) = template
            .model
            .holes
            .iter()
            .find(|h| !given.contains(h.id.as_str()))
        {
            return Err(holes(
                &missing.id,
                "is not given: a <sce:render> gives each hole of its template once, with one \
                 <sce:set>"
                    .to_string(),
                action.spellings.get("template"),
            ));
        }
        Ok(())
    }

    /// The field `name` of the schema this document imports for `event`, as the
    /// schema declares it and typed in the scope of the schema's own document,
    /// with that schema. `None` for an event no imported schema declares, and
    /// for a name its schema has no field of.
    fn declared_field(
        &self,
        event: &str,
        name: &str,
    ) -> Option<(
        &crate::forge::model::EventSchemaModel,
        crate::forge::value_path::Place,
    )> {
        use crate::forge::value_path::{walk, Place, Step};
        if event.is_empty() || name.is_empty() {
            return None;
        }
        let (alias, schema) = self
            .lift_schemas
            .iter()
            .find(|(_, schema)| schema.event_name == event)?;
        let whole = Place::of(crate::forge::value_type::ValueType::Record {
            alias: alias.clone(),
        });
        let field = walk(Some(&self.scope.type_scope), &whole, &[Step::Field(name)])?;
        Some((schema, field))
    }

    /// A `<param>` of a `<send>` that gives a field of a composed type, a list,
    /// a record or a union or an optional one, of the schema this document
    /// imports for the event (docs/adr/0086, section 5.2): it names a place
    /// that holds the value whole (a variable, a field of a record variable, or
    /// a part of the payload of the event the transition is on, forwarded),
    /// and is accepted when that place's type fits the field's (section 5.1),
    /// so the send checks nothing of it when it runs, or fits it but for the
    /// lower count of the list itself, which a list filled by appends cannot
    /// prove and the send holds when it runs (section 15.6,
    /// [`crate::forge::value_type::fits_but_for_count`]). A value that does not
    /// fit is refused naming the field, the schema that reads it and the first
    /// place, by path, where it may not fit; a value that names no place is
    /// judged as the expression it is, and refused when it is one.
    ///
    /// `false` for a param that gives no such field, which the rules of a
    /// scalar take ([`Self::wire_param`], [`Self::received`]).
    fn composed_param(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        param: &WireParam<'_>,
        state: &str,
    ) -> Result<bool, Located<ForgeError>> {
        use crate::forge::value_path::scope_at;
        let written = param.written;
        if action.event.is_empty()
            || param.is_static_literal
            || param.name.is_empty()
            || written.trim().is_empty()
        {
            return Ok(false);
        }
        let base = &self.scope.type_scope;
        let Some((schema, field)) = self
            .declared_field(&action.event, param.name)
            .filter(|(_, field)| field.is_composed())
        else {
            return Ok(false);
        };
        let (line, col) = match (param.source_location, param.spelling) {
            (Some(at), _) => (at.line, at.col),
            (None, Some(spelling)) => (Some(spelling.row()), Some(spelling.col())),
            (None, None) => (None, None),
        };
        let construct = param.construct(&format!("<send event=\"{}\">", action.event));
        let reader = format!(
            "the schema `{}` this document declares `{}` by reads it as its field `{}`",
            schema.name, action.event, param.name
        );
        // A list variable is no value an expression reads, so its name alone
        // is the place; anything else is judged as the expression it is
        // first, its names and indices as any expression's are.
        if self.scope.list_read_as_value(written).is_none() {
            self.expr(
                ctx,
                written,
                param.spelling,
                Expected::Hint(InferredType::Unknown),
            )?;
        }
        let Some(place) =
            crate::forge::expr::written_place(written).and_then(|path| ctx.value_of(&path))
        else {
            return Err(self.rule_at(
                construct,
                &format!(
                    "{reader}, a `{}`: a <send> carries a composed value by the name of the \
                     place that holds it whole (a variable, a field of a record variable, or a \
                     part of the payload of the event the transition is on), and `{}` names no \
                     such place",
                    field.ty,
                    written.trim()
                ),
                line,
                col,
                state,
                written,
            ));
        };
        let names = ScopedNames {
            from: scope_at(base, &place.scope),
            to: scope_at(base, &field.scope),
        };
        // A list filled by appends fits but for its own lower count, which no
        // variable states (docs/adr/0086, sections 15.6 and 15.7): the send
        // holds that count when it runs, and the lowering writes the check
        // (`composed_wire_value`). Everything else is proven here or refused.
        let least = match crate::forge::value_type::fits_but_for_count(&place.ty, &field.ty, &names)
        {
            Ok(least) => least,
            Err(misfit) => {
                return Err(self.rule_at(
                    construct,
                    &format!(
                        "{reader}, and {}: a delivery of it may not fit that schema, so the send \
                         is refused here rather than where it arrives",
                        misfit.sentence(written.trim())
                    ),
                    line,
                    col,
                    state,
                    written,
                ))
            }
        };
        // A field of a `<content expr>` is sent with the record that holds it,
        // the event's data whole, which holds no count of a part of it when it
        // runs: a list whose count the place does not prove is sent as the
        // `<param>` whose send holds it (docs/adr/0086, sections 5.2 and 15.6).
        if let (Some(least), Some(content)) = (least, param.within) {
            return Err(self.rule_at(
                construct,
                &format!(
                    "{reader}, which asks at least {least} elements, and `{}` is a `{}`, which \
                     states no such count: a field of the record `{content}` names crosses with \
                     the record whole, where no count is held, so send the list as \
                     <param name=\"{}\" expr=\"{}\"/>, whose send holds it",
                    written.trim(),
                    place.ty,
                    param.name,
                    written.trim()
                ),
                line,
                col,
                state,
                written,
            ));
        }
        Ok(true)
    }

    /// A value a `<send>` carries into a field of the schema this document
    /// imports for the event whose type is `regexp[N]`, or an optional one
    /// (docs/adr/0149, D3), held where it is written, as the receiver's decode
    /// would hold it where it arrives. A string literal is read by RFC 9485's
    /// grammar and counted as a value of the field's type is where it is made:
    /// at most `N` UTF-8 bytes, and an automaton of at most the build's
    /// `regexp_nfa_states` states. Any other value names a place whose type
    /// fits the field's (docs/adr/0086, section 5.1), a `regexp[M]` of `M` at
    /// most `N`: a text is no regular expression, and none crosses into one
    /// that was not made one. The value is lowered as a text is, by the rules
    /// that follow ([`Self::wire_param`], [`Self::received`]).
    fn regexp_param(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        pair: &Param,
        param: &WireParam<'_>,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::value_path::scope_at;
        use crate::forge::value_type::ValueType;
        let written = param.written;
        if action.event.is_empty() || param.name.is_empty() || written.trim().is_empty() {
            return Ok(());
        }
        let base = &self.scope.type_scope;
        // The bound of a field of `regexp[N]`, present or optional.
        let bound = |ty: &ValueType| match ty {
            ValueType::Regexp { max } => Some(max.max),
            ValueType::Optional { elem } => match &**elem {
                ValueType::Regexp { max } => Some(max.max),
                _ => None,
            },
            _ => None,
        };
        let Some((schema, field, max)) = self
            .declared_field(&action.event, param.name)
            .and_then(|(schema, field)| bound(&field.ty).map(|max| (schema, field, max)))
        else {
            return Ok(());
        };
        let (line, col) = match (param.source_location, param.spelling) {
            (Some(at), _) => (at.line, at.col),
            (None, Some(spelling)) => (Some(spelling.row()), Some(spelling.col())),
            (None, None) => (None, None),
        };
        let construct = param.construct(&format!("<send event=\"{}\">", action.event));
        let reader = format!(
            "the schema `{}` this document declares `{}` by reads it as its field `{}`, a `{}`",
            schema.name, action.event, param.name, field.ty
        );
        let refused =
            |why: String| self.rule_at(construct.clone(), &why, line, col, state, written);
        if param.is_static_literal {
            let text = pair.static_value.as_str();
            if text.len() > max as usize {
                return Err(refused(format!(
                    "{reader}, and the literal is {} UTF-8 bytes, past the {max} its type holds",
                    text.len()
                )));
            }
            let states = crate::forge::regexp_literal::nfa_state_bound() as usize;
            // A frame for each byte: as many as the text has is always enough.
            let mut frames = vec![sce_rust_regexp::Frame::VACANT; text.len()];
            return match sce_rust_regexp::check(text, states, &mut frames) {
                Ok(_) => Ok(()),
                Err(sce_rust_regexp::Error::Invalid { offset, .. }) => Err(refused(format!(
                    "{reader}, and the literal is no I-Regexp (RFC 9485): its grammar stops at \
                     byte {offset}"
                ))),
                Err(sce_rust_regexp::Error::TooLarge { states, bound }) => Err(refused(format!(
                    "{reader}, and the literal is a regular expression of {states} states, past \
                     the {bound} its type holds"
                ))),
                Err(sce_rust_regexp::Error::Storage(shortage)) => {
                    unreachable!("a check over a frame for each byte ran short of {shortage:?}")
                }
            };
        }
        // A value no place holds whole is one by the rule of every place that
        // holds a regular expression: `regexp(t)`, a call of an algorithm that
        // returns one, a choice between two.
        let Some(place) =
            crate::forge::expr::written_place(written).and_then(|path| ctx.value_of(&path))
        else {
            let held = format!("the field `{}` of `{}`", param.name, action.event);
            return self.regexp_held(ctx, Some(&field.ty), &held, written, param.spelling);
        };
        let names = ScopedNames {
            from: scope_at(base, &place.scope),
            to: scope_at(base, &field.scope),
        };
        match crate::forge::value_type::fits_but_for_count(&place.ty, &field.ty, &names) {
            Ok(_) => Ok(()),
            Err(misfit) => Err(refused(format!(
                "{reader}, and {}: a delivery of it may not be a regular expression of that \
                 type, so the send is refused here rather than where it arrives",
                misfit.sentence(written.trim())
            ))),
        }
    }

    /// A value a `<send>` carries under the name `param.name`, held to each field
    /// that reads it where the build knows the reader ([`Receivers`]): the field
    /// of the schema this document imports for the event, and the field of the
    /// schema each child the send is delivered to declares for it. A value of a
    /// kind the field cannot hold — a value of an enum, which crosses as its
    /// variant's declared name, where the field is a number — never fits the
    /// schema, and is refused here rather than each time it arrives.
    fn received(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        param: &WireParam<'_>,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::model::{EntryField, EnumModel, SceType};
        let written = param.written;
        if action.event.is_empty() || param.name.is_empty() || written.trim().is_empty() {
            return Ok(());
        }
        let mut readers: Vec<(String, &EntryField, Option<&EnumModel>)> = Vec::new();
        if let Some(schema) = self.receivers.own_schemas.get(&action.event) {
            if let Some(field) = schema.fields.iter().find(|f| f.id == param.name) {
                let held = match field.sce_type.present_type() {
                    SceType::Enum(reference) => self.receivers.own_enums.get(&reference.alias),
                    _ => None,
                };
                readers.push((
                    format!(
                        "the schema `{}` this document declares `{}` by",
                        schema.name, action.event
                    ),
                    field,
                    held,
                ));
            }
        }
        for (child, receives) in self.receivers.children_of(&action.target) {
            let Some(schema) = receives.schemas.get(&action.event) else {
                continue;
            };
            let Some(field) = schema.fields.iter().find(|f| f.id == param.name) else {
                continue;
            };
            let held = receives
                .enums
                .get(&action.event)
                .and_then(|fields| fields.get(&field.id));
            readers.push((
                format!(
                    "the schema `{}` the child `{child}` reads `{}` by",
                    schema.name, action.event
                ),
                field,
                held,
            ));
        }
        if readers.is_empty() {
            return Ok(());
        }
        // The value as it crosses: an enum value by the enum the sender holds it
        // in, anything else by its type. A value [`Self::wire_param`] refuses was
        // refused before this is asked.
        let value = match self.wire_value_held(ctx, written) {
            Ok(crate::forge::static_enum::Held::Enum(alias)) => SentValue::Enum {
                model: self.receivers.own_enums.get(&alias),
                alias,
                optional: false,
            },
            Ok(crate::forge::static_enum::Held::Optional(alias)) => SentValue::Enum {
                model: self.receivers.own_enums.get(&alias),
                alias,
                optional: true,
            },
            Ok(
                crate::forge::static_enum::Held::Neither | crate::forge::static_enum::Held::Null,
            ) => {
                let ty = self.expr(
                    ctx,
                    written,
                    param.spelling,
                    Expected::Hint(InferredType::Unknown),
                )?;
                let bound = if matches!(
                    ty.unwrap_optional(),
                    InferredType::Str | InferredType::Bytes
                ) {
                    declared_text_bound(ctx, written)
                } else {
                    None
                };
                SentValue::Typed { ty, bound }
            }
            Err(_) => return Ok(()),
        };
        let (line, col) = match (param.source_location, param.spelling) {
            (Some(at), _) => (at.line, at.col),
            (None, Some(spelling)) => (Some(spelling.row()), Some(spelling.col())),
            (None, None) => (None, None),
        };
        for (reader, field, held) in readers {
            // A literal lands in the field and takes its type (SCE_FORGE.md,
            // "Typing convention"), as a literal of a request typed by
            // `sce:request` does, so one the field's range does not hold is
            // refused where it is written (`expression/literal-out-of-range`).
            if let SentValue::Typed {
                ty: InferredType::UntypedInt | InferredType::UntypedFloat,
                ..
            } = &value
            {
                let want = InferredType::of_field(&field.sce_type);
                if matches!(want, InferredType::Int { .. } | InferredType::Float { .. }) {
                    self.expr(ctx, written, param.spelling, Expected::Hint(want))?;
                }
            }
            if let Some(misfit) = value.misfit(field, held) {
                let consequence = match misfit {
                    Misfit::Kind(why) => format!(
                        "{why}: no delivery of it fits that schema, so each would be refused \
                         where it arrives"
                    ),
                    Misfit::Bound(why) => format!(
                        "{why}: a delivery past it is refused where it arrives, so the narrowing \
                         is the sender's (assign the value to a variable declared with \
                         sce:capacity of {} or less, where an assignment past it fails as \
                         error.execution, and send that variable)",
                        field.max_size.unwrap_or_default()
                    ),
                };
                return Err(self.rule_at(
                    param.construct(&format!("<send event=\"{}\">", action.event)),
                    &format!(
                        "{reader} reads it as its field `{}`, and {consequence}",
                        field.id
                    ),
                    line,
                    col,
                    state,
                    written,
                ));
            }
        }
        Ok(())
    }

    /// A `<param>` of an `<invoke>` typed by `sce:request` (SCE Accepted Subset
    /// §2.12), held to the field of the record it supplies.
    ///
    /// The host was promised the whole record, so a value the field cannot hold
    /// is not left out as an untyped `<param>`'s is: it is refused where it is
    /// written. This model knows the type of every value before it runs, so the
    /// check is made here and the invocation has nothing to check when it
    /// starts:
    ///
    /// - an integer of a width the field's range holds whole (the same
    ///   signedness and no wider, or an unsigned value into a wider signed
    ///   field), never narrowed; a literal takes the field's type, and is
    ///   refused where the field's range does not hold it;
    /// - a real no wider than the field's;
    /// - a bool into a `bool` field;
    /// - a string or byte string whose bound by its type is no more than the
    ///   field's `sce:max-size` ([`request_text_within`], docs/adr/0086,
    ///   section 8.6 (c)): a variable's `sce:capacity`, a field's `string[B]`
    ///   or `bytes[B]` of a record it reads, a join's sum of its parts, a
    ///   call's bound its callee declares; a string also where the field is
    ///   `bytes`, which it stands for as its UTF-8 bytes (SCE_FORGE.md §3.4,
    ///   "Typing convention"), its bound counting those bytes, and never a byte
    ///   string where the field is `string`;
    /// - a value of the field's own enum, a variant or a variable of it, which
    ///   crosses as the name the enum declares for it
    ///   ([`Self::request_enum_value`]).
    ///
    /// A literal was held to its field at parse time, and an empty `<param>` is
    /// judged where it is lowered. `text_for_bytes` says whether a text the
    /// machine computes stands where the field is `bytes`: it does not in the
    /// request of a call of a seam, which converts nothing between the two.
    fn request_field_value(
        &self,
        ctx: &TypeCtx<'_>,
        param: &Param,
        request: &crate::forge::model::EntrySchema,
        element: &str,
        state: &str,
        text_for_bytes: TextForBytes,
    ) -> Result<(), Located<ForgeError>> {
        let wire = WireParam::of_param(param);
        if wire.is_static_literal || wire.written.trim().is_empty() {
            return Ok(());
        }
        let Some(field) = request.fields.iter().find(|f| f.id == param.name) else {
            return Ok(());
        };
        let written = wire.written;
        let verdict =
            if let crate::forge::model::SceType::Enum(reference) = field.sce_type.present_type() {
                self.request_enum_value(ctx, written, wire.spelling, &reference.alias)?
            } else {
                // A typed request holds no optional field (`typed_invoke::validate`
                // refuses one by name, docs/adr/0055), so the field is read as it is.
                let want = InferredType::of_field(&field.sce_type);
                // The field is the place the value lands in, so a literal in it takes
                // the field's type, as a literal takes the type of the variable an
                // `<assign>` writes, and one the field's type cannot hold is refused
                // where it is written (`expression/literal-out-of-range`).
                let ty = self.expr(ctx, written, wire.spelling, Expected::Hint(want))?;
                let given = match (ty, want) {
                    (
                        InferredType::UntypedInt,
                        InferredType::Int { .. } | InferredType::Float { .. },
                    )
                    | (InferredType::UntypedFloat, InferredType::Float { .. }) => want,
                    _ => ty.wire_param_slot().unwrap_or(ty),
                };
                self.request_scalar_value(ctx, written, field.max_size, want, given, text_for_bytes)
            };
        match verdict {
            Ok(()) => Ok(()),
            Err(why) => {
                let at = wire.source_location;
                Err(self.rule_at(
                    format!("<param name=\"{}\"> of {element}", param.name),
                    &format!(
                        "a request typed by sce:request is held to the record its schema names, \
                         and {why}: a field takes a value its type holds, never a narrowed one"
                    ),
                    at.and_then(|l| l.line),
                    at.and_then(|l| l.col),
                    state,
                    written,
                ))
            }
        }
    }

    /// A `<param>` of a call of a seam whose site hands the operation the
    /// argument in the parameter's own type, `ty`
    /// ([`crate::forge::seam_call::handed`]; docs/adr/0170, the amendment for a
    /// value that may be absent): a value that may be absent, which the text a
    /// request crosses as has no spelling for, and a list of a count, which no
    /// expression reads as a value. A value that may be absent is held to
    /// `ty` where it is written, as the place an `<assign>` writes holds its
    /// value and as an `<sce:arg>` of a call written as an action is held to
    /// its parameter: a present value is lifted, `null` is the absent one, and
    /// a value of another type is refused at its own range. An argument whose
    /// evaluation can fail is refused as `validation/seam-call`, as an
    /// action's is: a call of a seam is made whole or not at all. A list, and
    /// a byte string that may be absent, is given by the name of a variable
    /// whose type fits `ty` ([`crate::forge::seam_call::named_argument`]),
    /// and any other argument is refused as `validation/seam-call` too.
    fn handed_param(
        &self,
        ctx: &TypeCtx<'_>,
        info: &crate::model::UnsupportedInvokeInfo,
        param: &Param,
        ty: &crate::forge::value_type::ValueType,
    ) -> Result<(), Located<ForgeError>> {
        let wire = WireParam::of_param(param);
        let written = wire.written;
        let refused = |detail: String| -> Located<ForgeError> {
            let at = wire.source_location;
            Located::new(
                crate::forge::error::ValidationError::SeamCall {
                    construct: format!(
                        "<invoke type=\"{}\" id=\"{}\">",
                        crate::forge::seam_call::SEAM_INVOKE_TYPE,
                        info.base.invoke_id
                    ),
                    observed: written.trim().to_string(),
                    detail,
                }
                .into(),
                self.diag_label,
                at.and_then(|l| l.line),
                at.and_then(|l| l.col),
            )
        };
        if crate::forge::seam_call::given_by_name(ty) {
            return crate::forge::seam_call::named_argument(self.scope, written, &param.name, ty)
                .map(|_| ())
                .map_err(refused);
        }
        let want = InferredType::of_value(ty);
        self.expr(ctx, written, wire.spelling, Expected::Slot(want))?;
        let lowered = crate::forge::expr::transpile_into_receiving(
            written,
            crate::forge::expr::ExprTarget::Rust,
            ctx,
            &std::collections::HashMap::new(),
            want,
        )
        .map_err(|refusal| {
            Located::in_file(
                ExpressionSite::new(written, wire.spelling).place(refusal),
                self.diag_label,
            )
        })?;
        if !lowered.can_fail {
            return Ok(());
        }
        Err(refused(format!(
            "the argument '{}' of the parameter '{}' can fail as it is evaluated, and a call of \
             a seam is made whole or not at all: assign it to a variable first, and pass the \
             variable",
            written.trim(),
            param.name
        )))
    }

    /// A `<param>` of a field the request record marks secret (docs/adr/0193,
    /// D6): a read of a place whose last step is a field an event schema marks
    /// secret, at any depth ([`crate::forge::sensitivity::read_field_mark`]),
    /// or the empty literal, which holds nothing. Anything else, a literal of
    /// the secret, a variable of no mark, a value computed from a marked field,
    /// is refused where it is written as
    /// `validation/secret-request-field-unmarked`: the secret would reach its
    /// host as a value a `<log>` writes in the clear. The rule reads the
    /// boundary every secret of a host request crosses, before any lowering, so
    /// it holds on every lane; it follows no mark through an assignment, which
    /// leaves a value carried out of a marked field unmarked from there on.
    fn secret_request_field(
        &self,
        ctx: &TypeCtx<'_>,
        info: &crate::model::UnsupportedInvokeInfo,
        param: &Param,
        request: &crate::forge::model::EntrySchema,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::model::Sensitivity;
        let secret = request
            .fields
            .iter()
            .any(|f| f.id == param.name && f.sensitivity == Some(Sensitivity::Secret));
        if !secret {
            return Ok(());
        }
        if param.is_static_literal && param.static_value.is_empty() {
            return Ok(());
        }
        let wire = WireParam::of_param(param);
        let marked = !param.is_static_literal
            && crate::forge::sensitivity::read_field_mark(wire.written, ctx, &self.marks)
                == Some(Sensitivity::Secret);
        if marked {
            return Ok(());
        }
        let at = wire.source_location;
        Err(Located::new(
            crate::forge::error::ValidationError::SecretRequestFieldUnmarked {
                invoke_id: info.base.invoke_id.clone(),
                alias: info.request_schema.clone(),
                field: param.name.clone(),
                expr: wire.written.trim().to_string(),
            }
            .into(),
            self.diag_label,
            at.and_then(|l| l.line),
            at.and_then(|l| l.col),
        ))
    }

    /// A `<param>` that is a record the invoke names its schema of
    /// ([`RecordParam`]): a variable, or a field of a record variable, of the
    /// very record `alias`, which crosses to the host in the form the
    /// attribute that names it gives. Anything else (a literal, a text, a
    /// record of another schema) is refused where it is written.
    fn record_param_value(
        &self,
        ctx: &TypeCtx<'_>,
        param: &Param,
        named: &RecordParam<'_>,
        element: &str,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::value_type::ValueType;
        let alias = named.alias;
        let wire = WireParam::of_param(param);
        let written = wire.written;
        let held = crate::forge::expr::written_place(written)
            .filter(|_| !wire.is_static_literal)
            .and_then(|path| ctx.value_of(&path));
        let held = held
            .filter(|place| place.scope.is_empty())
            .map(|place| place.ty);
        let is_the_record =
            |ty: &ValueType| matches!(ty, ValueType::Record { alias: of } if of == alias);
        if held.as_ref().is_some_and(is_the_record) {
            return Ok(());
        }
        // A record that may be absent is no value of the schema, and what a
        // variable of the record itself needs is that each field has a start.
        let may_be_absent =
            matches!(&held, Some(ValueType::Optional { elem }) if is_the_record(elem));
        let repair = if may_be_absent {
            format!(
                ": it may be absent. Declare `record:{alias}`, each composed field of whose \
                 schema is optional or a list of no lower count"
            )
        } else {
            String::new()
        };
        let at = wire.source_location;
        Err(self.rule_at(
            format!("<param name=\"{}\"> of {element}", param.name),
            &format!(
                "{} is a variable, or a field of a record variable, of the record {} names \
                 (`record:{alias}`), which crosses as its {}, and `{}` is no such place{repair}",
                named.what,
                named.attribute,
                named.form,
                written.trim()
            ),
            at.and_then(|l| l.line),
            at.and_then(|l| l.col),
            state,
            written,
        ))
    }

    /// A `<param>` of a host-run `<invoke>` whose field of the request is a reference
    /// to a blob (docs/adr/0150, D2): a place of the machine that holds one, whose
    /// blob is no larger than the field's may be (docs/adr/0153, D7). The host is
    /// handed the blob in transit, so nothing else can stand for one: no text, and
    /// no reference that may be absent, which a test proves present first.
    fn reference_param_value(
        &self,
        ctx: &TypeCtx<'_>,
        info: &crate::model::UnsupportedInvokeInfo,
        param: &Param,
        element: &str,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::blob_ref::{is_reference, Narrowing};
        use crate::forge::value_path::{scope_at, walk, Place, Step};
        use crate::forge::value_type::ValueType;
        let wire = WireParam::of_param(param);
        let written = wire.written;
        let held = self.whole_place(ctx, written).filter(|place| {
            scope_at(&self.type_scope, &place.scope)
                .is_some_and(|scope| is_reference(scope, &place.ty))
        });
        let request = Place::of(ValueType::Record {
            alias: info.request_record().to_string(),
        });
        let field = walk(
            Some(&self.type_scope),
            &request,
            &[Step::Field(&param.name)],
        );
        let why = match (held, field) {
            (Some(from), Some(to)) => match Narrowing::of(&from, &to) {
                None => {
                    let construct = || format!("<param name=\"{}\"> of {element}", param.name);
                    return self.carried_through_an_index(&wire, construct, state);
                }
                Some(narrowing) => narrowing.sentence(written.trim()),
            },
            _ => format!(
                "the field is a reference to a blob (`record:BlobRef`), and `{}` is no place \
                 of the machine that holds one: give a variable of that record, or a field of it \
                 in a record variable; one that may be absent is assigned to such a variable \
                 first, where a test proves it present",
                written.trim()
            ),
        };
        let at = wire.source_location;
        Err(self.rule_at(
            format!("<param name=\"{}\"> of {element}", param.name),
            &why,
            at.and_then(|l| l.line),
            at.and_then(|l| l.col),
            state,
            written,
        ))
    }

    /// A send over a link (`<send type="sce:link">`, docs/adr/0111, D3): the
    /// value of each `<param>`, held to the field of the value its row encodes
    /// that it names, as a field of a typed request is held
    /// ([`Self::request_scalar_value`]): an integer of a width the field's range
    /// holds whole, a real no wider than the field's, a truth value into a
    /// `bool`, and never a narrowed one, since the codec writes the field as
    /// its type and what a narrowing dropped would be sent.
    ///
    /// Which link the statement sends over, that the link declares the row and
    /// that the `<param>`s name every field of its value once, were held where
    /// the document's imports were resolved
    /// ([`crate::forge::link_send::resolve`]), which wrote the link on the
    /// statement; a statement that names none is left to that refusal.
    fn link_send(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        self.record_reads(&action.targetexpr);
        let Some(value) = action
            .link_send
            .and_then(|kind| self.link_kinds.get(kind))
            .and_then(|kind| kind.transmit.row(&action.event))
            .and_then(|row| row.value.as_ref().ok())
        else {
            return Ok(());
        };
        for param in &action.params {
            let Some((_, field)) = value.fields.iter().find(|(id, _)| *id == param.name) else {
                continue;
            };
            let wire = WireParam::of_param(param);
            let written = wire.written;
            let want = InferredType::from_sce_type(field);
            // The field is the place the value lands in, so a literal in it
            // takes the field's type, and one the field's type cannot hold is
            // refused where it is written.
            let ty = self.expr(ctx, written, wire.spelling, Expected::Hint(want))?;
            let given = match (ty, want) {
                (
                    InferredType::UntypedInt,
                    InferredType::Int { .. } | InferredType::Float { .. },
                )
                | (InferredType::UntypedFloat, InferredType::Float { .. }) => want,
                _ => ty.wire_param_slot().unwrap_or(ty),
            };
            if let Err(why) =
                self.request_scalar_value(ctx, written, None, want, given, TextForBytes::Refused)
            {
                let at = wire.source_location;
                return Err(self.rule_at(
                    format!(
                        "<param name=\"{}\"> of {}",
                        param.name,
                        crate::forge::link_send::construct(&action.event)
                    ),
                    &format!(
                        "a send over a link says the value its row encodes field by field, and \
                         {why}: a field takes a value its type holds, never a narrowed one \
                         (docs/adr/0111, D3)"
                    ),
                    at.and_then(|l| l.line),
                    at.and_then(|l| l.col),
                    state,
                    written,
                ));
            }
        }
        Ok(())
    }

    /// [`Self::request_field_value`]'s judgement of a value `given` for a field
    /// whose type is the scalar `want` and whose bound is `max_size`: why the
    /// field cannot hold it, if it cannot.
    fn request_scalar_value(
        &self,
        ctx: &TypeCtx<'_>,
        written: &str,
        max_size: Option<u32>,
        want: InferredType,
        given: InferredType,
        text_for_bytes: TextForBytes,
    ) -> Result<(), String> {
        match (want, given) {
            (
                InferredType::Int {
                    signed: want_signed,
                    bits: want_bits,
                },
                InferredType::Int {
                    signed: given_signed,
                    bits: given_bits,
                },
            ) => {
                let holds = (want_signed == given_signed && given_bits <= want_bits)
                    || (want_signed && !given_signed && given_bits < want_bits);
                holds.then_some(()).ok_or_else(|| {
                    format!(
                        "the value is {}, which the field's {} does not hold whole",
                        given.describe(),
                        want.describe()
                    )
                })
            }
            (InferredType::Float { bits: want_bits }, InferredType::Float { bits: given_bits }) => {
                (given_bits <= want_bits).then_some(()).ok_or_else(|| {
                    format!(
                        "the value is {}, which the field's {} does not hold whole",
                        given.describe(),
                        want.describe()
                    )
                })
            }
            (InferredType::Bool, InferredType::Bool) => Ok(()),
            (InferredType::Str, InferredType::Str) | (InferredType::Bytes, InferredType::Bytes) => {
                request_text_within(written, ctx, want, max_size)
            }
            // A text stands where bytes are declared, as its UTF-8 bytes
            // (SCE_FORGE.md §3.4, "Typing convention"), held to the field's
            // bound by the bound of its own type, which counts those bytes
            // (docs/adr/0086, section 2) ...
            (InferredType::Bytes, InferredType::Str) if text_for_bytes == TextForBytes::Stands => {
                request_text_within(written, ctx, given, max_size)
            }
            // ... but in the request of a call of a seam, whose parameter is a
            // byte string or a text and never the one for the other: the seam
            // reads the type it declares, and the call converts nothing.
            (InferredType::Bytes, InferredType::Str) => Err(format!(
                "the value is {}, and the field is {}, the parameter of a seam a call converts \
                 no text into: pass a byte string, or declare the parameter a text",
                given.describe(),
                want.describe()
            )),
            // Never the other way: not every byte string is UTF-8, so a byte
            // string is no text.
            (InferredType::Str, InferredType::Bytes) => Err(format!(
                "the value is {}, and the field is {}, which a byte string does not stand \
                 for: not every byte string is UTF-8 text",
                given.describe(),
                want.describe()
            )),
            _ => Err(format!(
                "the value is {}, and the field is {}",
                given.describe(),
                want.describe()
            )),
        }
    }

    /// [`Self::request_field_value`]'s judgement of `written` for a field that
    /// holds a value of the enum `alias` (docs/adr/0109, step 4 of its order of
    /// work): a value of that very enum, a variant or a variable of it, which
    /// crosses to the host as the name the enum declares for it and is read
    /// back into the enum by that name. Why the field cannot hold it, if it
    /// cannot; a use of an enum value the expression rules refuse is refused as
    /// they refuse it.
    fn request_enum_value(
        &self,
        ctx: &TypeCtx<'_>,
        written: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
        alias: &str,
    ) -> Result<Result<(), String>, Located<ForgeError>> {
        use crate::forge::static_enum::Held;
        self.expr(
            ctx,
            written,
            spelling,
            Expected::Hint(InferredType::Unknown),
        )?;
        // The field holds the enum document the record imports whether or not
        // this document imports it (docs/adr/0054); a value of it is named
        // through the document's own import, so without one there is none.
        if !self.enums.iter().any(|e| e.alias == alias) {
            let document = self
                .held_enums
                .get(alias)
                .map_or(alias, |model| model.name.as_str());
            return Ok(Err(format!(
                "the field holds a value of the enum `{document}` the record imports, which this \
                 document does not import: import it (<sce:import kind=\"enum\">, under any \
                 alias) and write one of its variants"
            )));
        }
        let held = self.wire_value_held(ctx, written).map_err(|refusal| {
            Located::in_file(
                ExpressionSite::new(written, spelling).place(refusal),
                self.diag_label,
            )
        })?;
        Ok(match held {
            Held::Enum(of) if of == alias => Ok(()),
            Held::Enum(of) => Err(format!(
                "the value is of the enum `{of}`, and the field holds a value of the enum \
                 `{alias}`"
            )),
            Held::Optional(of) => Err(format!(
                "the value is an optional value of the enum `{of}`, which may be absent, and a \
                 request has no spelling for an absent value (read it with `??` and a default of \
                 the enum `{alias}`)"
            )),
            Held::Null => Err(format!(
                "the value is `null`, and the field holds a value of the enum `{alias}`"
            )),
            Held::Neither => Err(format!(
                "the value is no value of an enum, and the field holds a value of the enum \
                 `{alias}` (write `{alias}.<variant>`, or a variable of that enum)"
            )),
        })
    }

    /// A block of executable content, each action judged with the subjects
    /// proven present where it stands (docs/adr/0055, section 3): those the
    /// block was entered with, less each one an action before it may write
    /// ([`narrowing::Facts::after`]). Nothing in a statechart's content proves
    /// a fact for the actions after it: an `<if>` proves its facts inside its
    /// own blocks only.
    fn actions(
        &self,
        ctx: &TypeCtx<'_>,
        actions: &[Action],
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let mut proven = ctx.proven.clone();
        for action in actions {
            let here = proving(ctx, &proven);
            self.action(&here, action, state)?;
            self.blobs_held(&here, action, state)?;
            proven = proven.after(&narrowing::Writes::of(action));
        }
        Ok(())
    }

    /// Each reference to a blob `action` writes, judged to fit its place by its
    /// types already, held to the bound of the blobs the place may name
    /// (docs/adr/0153, D7), as a text is held to the bound of its field
    /// (docs/adr/0050): one taken from a place of a larger bound, or of none, is
    /// refused where it is written, naming both. The narrowing is an `<assign>`
    /// of one reference, which asks its `size` when it runs
    /// ([`crate::forge::blob_ref::Narrowing::test`]).
    fn blobs_held(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        use crate::forge::blob_ref::Narrowing;
        use crate::forge::value_path::Place;
        let held = |written: &str| self.whole_place(ctx, written);
        // Each value written: as the document writes it, the place it goes to,
        // the statement and where a refusal of it stands.
        type Written<'w> = (
            &'w str,
            Option<Place>,
            String,
            Option<(Option<u32>, Option<u32>)>,
        );
        let at = |attribute: &str| {
            action
                .spellings
                .get(attribute)
                .map(|s| (Some(s.row()), Some(s.col())))
        };
        let pairs;
        let written: Vec<Written<'_>> = match action.action_type.as_str() {
            "assign" => vec![(
                action.expr.as_str(),
                held(&action.location),
                format!("<assign location=\"{}\">", action.location.trim()),
                at("expr"),
            )],
            "sce_append" => vec![(
                action.expr.as_str(),
                held(&action.location).and_then(|list| list.element()),
                format!("<sce:append target=\"{}\">", action.location.trim()),
                at("expr"),
            )],
            "sce_put" => {
                let map = held(&action.location);
                let construct = format!("<sce:put target=\"{}\">", action.location.trim());
                vec![
                    (
                        action.expr.as_str(),
                        map.as_ref().and_then(Place::map_value),
                        construct.clone(),
                        at("expr"),
                    ),
                    (
                        action.key.as_str(),
                        map.as_ref().and_then(Place::map_key),
                        construct,
                        at("key"),
                    ),
                ]
            }
            "send" => {
                let content = content_record_of(
                    ctx,
                    &self.scope.type_scope,
                    &self.loop_records.borrow(),
                    self.schemas,
                    &action.contentexpr,
                )
                .map(|record| record.fields);
                pairs = action.payload_pairs(content.as_deref());
                pairs
                    .iter()
                    .map(|pair| {
                        let wire = WireParam::of_param(pair);
                        let place = wire.location();
                        (
                            wire.written,
                            self.declared_field(&action.event, wire.name)
                                .map(|(_, field)| field),
                            wire.construct(&format!("<send event=\"{}\">", action.event)),
                            place.map(|at| (at.line, at.col)),
                        )
                    })
                    .collect()
            }
            _ => Vec::new(),
        };
        for (written, to, construct, at) in written {
            let Some((from, narrowing)) = to.and_then(|to| {
                let from = held(written)?;
                let narrowing = Narrowing::of(&from, &to)?;
                Some((from, narrowing))
            }) else {
                continue;
            };
            if action.action_type == "assign" && narrowing.test(written, &from.ty).is_some() {
                continue;
            }
            let (line, col) = at.unwrap_or_default();
            return Err(self.rule_at(
                construct,
                &format!(
                    "{}: narrow it first, an <assign> of the one reference, read through no \
                     index, to a variable whose sce:max-size is the smaller bound, which raises \
                     error.execution for a blob past it, and write that variable (docs/adr/0153, \
                     D7)",
                    narrowing.sentence(written.trim())
                ),
                line,
                col,
                state,
                written,
            ));
        }
        Ok(())
    }

    fn action(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        // docs/adr/0109, D12: a value the deployment supplies is read and
        // never written, whatever statement would write it; so is an input and
        // a place under `_x` (docs/adr/0172, D1 and D3).
        self.deployment_values_unwritten(action)?;
        self.regexps_unwritten(ctx, action, state)?;
        self.watch_origin_stores(ctx, action, state);
        let kind = action.action_type.as_str();
        match kind {
            "assign" => {
                // A record is built whole and updated a field at a time
                // (SCE_FORGE.md §4.12): assigning one whole is refused, as it
                // is to an algorithm's record local.
                let location = action.location.trim();
                // A loop's item and index are bound by the loop: its item is
                // an element of the list as it was, and writing a field of a
                // record item would change a copy no one reads.
                let root = location.split('.').next().unwrap_or(location).trim();
                if self.loop_names.borrow().iter().any(|name| name == root) {
                    return Err(Located::in_file(
                        ExpressionSite::new(&action.location, action.spellings.get("location"))
                            .place(
                                crate::forge::error::ExprError::UnsupportedConstruct {
                                    construct: format!(
                                        "an assignment to `{location}`, which a <foreach> \
                                         binds (its item and index are read, not written)"
                                    ),
                                    observed: Some(location.to_string()),
                                }
                                .at(None),
                            ),
                        self.diag_label,
                    ));
                }
                // A page of a view is taken whole into a variable of the view's
                // page record (docs/adr/0194, D6).
                if let Some(judged) = self.page_assign(ctx, action) {
                    return judged;
                }
                // A map is written by its statements, and taken whole only from
                // another map (docs/adr/0108, D2 and D3).
                if let Some(judged) = self.map_assign(ctx, action) {
                    return judged;
                }
                // A union is put into one whole, and its tag is never written
                // alone (docs/adr/0092, section 6.1 items 5 and 6); a field of
                // one is a write judged below, where its case must be proven.
                if let Some(judged) = self.union_assign(ctx, action, state) {
                    return judged;
                }
                // A JSON object of no schema is taken whole from a place whose
                // value fits by its three bounds (docs/adr/0163, "Amendment
                // (2026-12-25)", A1).
                if let Some(judged) = self.json_object_assign(ctx, action, state) {
                    return judged;
                }
                // Nothing in an expression makes a record, so a whole record is
                // assigned from one that exists, by its name: a record
                // variable of its schema, or a loop's record item.
                if let Some(alias) = self
                    .scope
                    .variables
                    .iter()
                    .find(|v| v.id == location)
                    .and_then(|v| v.value_type.as_ref())
                    .and_then(crate::forge::model::AlgorithmValueType::record_alias)
                {
                    // ... or from what an imported algorithm returns as a record of its
                    // schema, the call being the whole of the right side.
                    if let Some(callee) = self
                        .scope
                        .whole_value_call(&action.expr)
                        .filter(|c| StaticScope::returns_state(c))
                    {
                        let target = self
                            .scope
                            .variables
                            .iter()
                            .find(|v| v.id == location)
                            .expect("the location names a record variable");
                        return self.state_from_call(ctx, action, target, callee);
                    }
                    // ... or from the element of a list of its schema, by an index:
                    // the element is copied field by field, as a field of it is read.
                    if let Some((list, index)) = indexed_element(&action.expr) {
                        return self.element_copy(ctx, action, alias, list, index, state);
                    }
                    // ... or from a field of a record that holds a record of its
                    // schema, copied whole.
                    if let Some(judged) = self.record_field_copy(ctx, action, alias, false, state) {
                        return judged;
                    }
                    return self.record_of(
                        "assign",
                        &action.expr,
                        action.spellings.get("expr"),
                        alias,
                        state,
                    );
                }
                // An optional record takes `null`, or a whole record by the same
                // rule a record variable takes one (docs/adr/0055, step 9).
                if let Some(alias) = self.optional_record_alias(location) {
                    return self.optional_record_assign(ctx, action, alias, state);
                }
                // A place that holds a regular expression is given one
                // (docs/adr/0149, D3), and is then written as a text is.
                self.regexp_held(
                    ctx,
                    crate::forge::expr::written_place(location)
                        .and_then(|path| ctx.value_of(&path))
                        .as_ref()
                        .map(|place| &place.ty),
                    &format!("`{location}`"),
                    &action.expr,
                    action.spellings.get("expr"),
                )?;
                // A text or a byte string an imported algorithm returns, the call
                // being the whole of the right side (docs/adr/0184, D1).
                if let Some(callee) = self.scope.whole_text_call(&action.expr) {
                    return self.text_from_call(ctx, action, callee);
                }
                if let Some(list) = self.list_var(location) {
                    // The lists a statechart takes whole: what an imported
                    // algorithm returns, when the variable can hold all it may.
                    if let Some(callee) = self.scope.whole_list_call(&action.expr) {
                        return self.list_from_call(ctx, action, list, callee);
                    }
                    if let Some(callee) = self
                        .scope
                        .whole_value_call(&action.expr)
                        .filter(|c| StaticScope::returns_state(c))
                    {
                        return self.state_from_call(ctx, action, list, callee);
                    }
                    // A list a place holds, at any depth, taken whole: a copy that
                    // cannot fail when its type fits the variable's
                    // (docs/adr/0086, section 6.1), and one read through an index
                    // or at a key of a map, whose read can, refused
                    // ([`Self::taken_through_an_index`]).
                    if let Some(held) = self.whole_place(ctx, &action.expr) {
                        return self.list_copy(ctx, action, list, &held, state);
                    }
                    // A call of an algorithm that does return a list, refused for a
                    // reason the author can act on: say which, rather than that a list
                    // "takes what an imported algorithm returns" when this one does not.
                    let construct = match self.scope.refused_list_call(&action.expr) {
                        Some((callee, reason)) => format!(
                            "an assignment to the whole list `{location}` from the algorithm \
                             `{}`, which a statechart cannot take a list from: {reason}",
                            callee.alias
                        ),
                        None => format!(
                            "an assignment to the whole list `{location}` (a list \
                             is filled by <sce:append> and emptied by <sce:clear>, \
                             or takes what an imported algorithm returns as a list)"
                        ),
                    };
                    return Err(Located::in_file(
                        ExpressionSite::new(&action.location, action.spellings.get("location"))
                            .place(
                                crate::forge::error::ExprError::UnsupportedConstruct {
                                    construct,
                                    observed: Some(location.to_string()),
                                }
                                .at(None),
                            ),
                        self.diag_label,
                    ));
                }
                // A map, a set or a list held at a key of a map is no value of
                // one entry (docs/adr/0108, D12 rule 6): it is read through `len`,
                // `has`, a further key and a <foreach>, and a map or a set is
                // taken whole into a variable of exactly its type, which the
                // branches above take.
                if let Some(Ok(held)) = self.scope.map_place(&action.expr) {
                    if !held.steps.is_empty() && held.place.ty.is_container() {
                        let written = action.expr.trim();
                        return Err(Located::in_file(
                            ExpressionSite::new(&action.expr, action.spellings.get("expr")).place(
                                crate::forge::error::ExprError::UnsupportedConstruct {
                                    construct: format!(
                                        "an assignment to `{location}` of `{written}`, a value of \
                                         `{}` held at a key of the map `{}` (a map, a set or a \
                                         list held at a key is read through len, has, a further \
                                         key and a <foreach>, and a map or a set is taken whole \
                                         only into a variable of exactly its type, \
                                         docs/adr/0108, D12 rule 6)",
                                        held.place.ty, held.variable.id
                                    ),
                                    observed: Some(written.to_string()),
                                }
                                .at(None),
                            ),
                            self.diag_label,
                        ));
                    }
                }
                // A field of a record variable, or of the present value of an
                // optional record variable, that holds a composition (a list, a
                // record, a union, or an optional value of one) takes one a
                // place holds whole, by the rule a list variable takes one by:
                // a copy that cannot fail where the value's type fits the
                // field's (docs/adr/0086, sections 5.1 and 6.1).
                if let Some(to) = self.composed_field(ctx, location) {
                    return self.composed_field_copy(ctx, action, &to, state);
                }
                // The location is a declared variable; its type is the slot.
                // Typing it reads it as an expression, which an index read
                // is, so its shape is held first: a variable, or a field of
                // one — an element of a list is never written.
                //
                // A field of the present value of an optional record,
                // `pick.value.count`, is the one place a path of three names is
                // written (docs/adr/0055, step 9): where a test proves the record
                // present, and nowhere else, since an absent record has no field
                // to write and no write makes one.
                let present_field = narrowing::present_record_of(location)
                    .filter(|holder| self.optional_record_alias(holder).is_some());
                if let Some(holder) = present_field {
                    if !ctx.proven.holds(holder) {
                        return Err(Located::in_file(
                            ExpressionSite::new(&action.location, action.spellings.get("location"))
                                .place(
                                    crate::forge::error::ExprError::UnsupportedConstruct {
                                        construct: format!(
                                            "a write to `{location}`, a field of the value of the \
                                         optional record `{holder}`, where no test proves \
                                         `{holder}` present (test it first: `{holder} !== \
                                         null` around the write)"
                                        ),
                                        observed: Some(location.to_string()),
                                    }
                                    .at(None),
                                ),
                            self.diag_label,
                        ));
                    }
                } else {
                    crate::forge::expr::judge_lvalue_shape(&action.location).map_err(
                        |refusal| {
                            Located::in_file(
                                ExpressionSite::new(
                                    &action.location,
                                    action.spellings.get("location"),
                                )
                                .place(refusal),
                                self.diag_label,
                            )
                        },
                    )?;
                    // An optional value is written whole: `null` makes it absent
                    // and a value present (docs/adr/0055). Its `.value` is a read.
                    if let Some(holder) = crate::forge::static_enum::present_value_of(location)
                        .filter(|holder| ctx.lookup_var(holder.trim()).is_optional())
                    {
                        return Err(Located::in_file(
                            ExpressionSite::new(&action.location, action.spellings.get("location"))
                                .place(
                                    crate::forge::error::ExprError::UnsupportedConstruct {
                                        construct: format!(
                                            "an assignment to `{location}`, the value of an \
                                         optional value (an optional value is assigned whole: \
                                         <assign location=\"{}\"> writes `null` or a value)",
                                            holder.trim()
                                        ),
                                        observed: Some(location.to_string()),
                                    }
                                    .at(None),
                                ),
                            self.diag_label,
                        ));
                    }
                }
                let slot = self.expr(
                    ctx,
                    &action.location,
                    action.spellings.get("location"),
                    Expected::Hint(InferredType::Unknown),
                )?;
                // An enum variable's slot is its enum, which no inferred type
                // names: the value must be one of that enum's.
                if let Some(alias) = self.enum_of(location) {
                    self.expr_of_enum(ctx, &action.expr, action.spellings.get("expr"), &alias)?;
                } else if let Some(alias) = self.optional_enum_of(ctx, location) {
                    self.expr_of_optional_enum(
                        ctx,
                        &action.expr,
                        action.spellings.get("expr"),
                        &alias,
                    )?;
                } else {
                    self.expr(
                        ctx,
                        &action.expr,
                        action.spellings.get("expr"),
                        Expected::Slot(slot),
                    )?;
                }
            }
            "if" if !action.is_cpp_condition && !action.is_kt_condition => {
                self.expr(
                    ctx,
                    &action.cond,
                    action.spellings.get("cond"),
                    Expected::Slot(InferredType::Bool),
                )?;
            }
            "log" if !action.expr.trim().is_empty() => {
                self.log_value(ctx, action, state)?;
            }
            "send" => {
                let carrier = Carrier::of_send(action);
                // The record a `<content expr>` names is the event's data whole,
                // judged as one value, and crosses as the pairs of its fields.
                let content = if action.contentexpr.trim().is_empty() {
                    None
                } else {
                    self.no_namelist_beside_content(action, state)?;
                    self.content_payload(
                        ctx,
                        &ContentExpr {
                            element: "<send>",
                            written: &action.contentexpr,
                            spelling: action.contentexpr_spelling.as_ref(),
                            carrier,
                            event: (!action.event.is_empty()).then_some(action.event.as_str()),
                        },
                        state,
                    )?
                };
                // Every pair the send carries, as every reader of it reads them
                // ([`Action::payload_pairs`]): a `<param>`, a `namelist` name
                // (placed at the attribute) and a field of the content's record
                // (placed at the `<content expr>`), each held to the rule a param
                // is, a composed value by its name.
                let pairs = action.payload_pairs(content.as_deref());
                for pair in &pairs {
                    let wire = WireParam::of_param(pair);
                    self.regexp_param(ctx, action, pair, &wire, state)?;
                    self.json_object_crosses(ctx, &wire, "<send>", carrier)?;
                    let decimal = self.decimal_param(ctx, action, &wire, state)?;
                    if !decimal
                        && (self.json_object_param(ctx, action, &wire)?
                            || self.composed_param(ctx, action, &wire, state)?)
                    {
                        let construct =
                            || wire.construct(&format!("<send event=\"{}\">", action.event));
                        self.carried_through_an_index(&wire, construct, state)?;
                        continue;
                    }
                    self.wire_param(ctx, &wire, "<send>", carrier, state)?;
                    if !decimal {
                        self.received(ctx, action, &wire, state)?;
                    }
                }
                if !action.eventexpr.is_empty() {
                    self.event_expr(ctx, action, state)?;
                }
                if !action.targetexpr.is_empty() {
                    self.target_expr(ctx, action, state)?;
                }
                if !action.typeexpr.is_empty() {
                    self.type_expr(ctx, action, state)?;
                }
                if !action.delayexpr.is_empty() {
                    self.delay_expr(ctx, action, state)?;
                }
                if !action.idlocation.is_empty() {
                    self.send_idlocation(action, state)?;
                }
                if !action.answers.is_empty() {
                    self.answers(ctx, action, state)?;
                }
                if !action.observed_origin.is_empty() || !action.observed_version.is_empty() {
                    self.observation(ctx, action, state)?;
                }
            }
            "cancel" => {
                if !action.sendidexpr.is_empty() {
                    self.sendid_expr(ctx, action, state)?;
                }
            }
            // SCE Accepted Subset §2.15: the value appended is judged
            // against the list's element, as a typed assignment is judged
            // against its variable — the rule E8 holds an algorithm's list to.
            "sce_append" => {
                // What it does when its list is full, wherever the list is held
                // (docs/adr/0157, D4).
                self.append_policy(ctx, action, state)?;
                // A list held at a key of a map, or in a field of a record held
                // there, is appended to through its place (docs/adr/0108, D12
                // rule 1).
                let Some(list) = self.list_var(&action.location) else {
                    return self.nested_append(ctx, action, state);
                };
                match list
                    .value_type
                    .as_ref()
                    .and_then(crate::forge::model::AlgorithmValueType::list_elem)
                {
                    // A record is appended whole, by the name of a record of
                    // the list's schema: nothing computes one in an expression.
                    Some(crate::forge::model::AlgorithmValueType::Record { alias }) => {
                        self.record_of(
                            "sce:append",
                            &action.expr,
                            action.spellings.get("expr"),
                            alias,
                            state,
                        )?;
                    }
                    elem => {
                        let elem = elem
                            .and_then(crate::forge::model::AlgorithmValueType::scalar)
                            .map_or(InferredType::Unknown, InferredType::from_sce_type);
                        self.expr(
                            ctx,
                            &action.expr,
                            action.spellings.get("expr"),
                            Expected::Slot(elem),
                        )?;
                    }
                }
            }
            "sce_render" => self.render(ctx, action)?,
            // docs/SCE_TEST_PROFILE.md §11.5: the `reason` of a test
            // component's `<sce:setverdict>` is an expression of this data
            // model of type string, read where the statement runs.
            "sce_setverdict" => {
                if let Some(crate::test_component::TestStatement::Setverdict {
                    reason: Some(reason),
                    ..
                }) = &action.test_statement
                {
                    self.expr(
                        ctx,
                        reason,
                        action.spellings.get("reason"),
                        Expected::Slot(InferredType::Str),
                    )?;
                }
            }
            // A list, a map or a set is emptied whole (docs/adr/0108, D3).
            "sce_clear" => {
                // ... and so is a list, a map or a set held at a key of a map
                // (docs/adr/0108, D12 rule 1).
                let names_one = self.list_var(&action.location).is_some()
                    || self.scope.map_variable(&action.location).is_some()
                    || match self.written_through(ctx, action, state) {
                        Some(Ok(place)) => place.place.ty.is_container(),
                        Some(Err(refusal)) => return Err(refusal),
                        None => false,
                    };
                if !names_one {
                    return Err(self.no_target(
                        action,
                        state,
                        "a list, a map or a set variable",
                        &|ty: &crate::forge::model::AlgorithmValueType| {
                            ty.list_elem().is_some() || ty.map_key().is_some()
                        },
                    ));
                }
            }
            "sce_link_send" => self.link_send(ctx, action, state)?,
            // docs/adr/0111, D3, as amended 2026-12-14: what a close of a link
            // names was held where the document's imports were resolved
            // (`crate::forge::link_close::resolve`); its handle is read.
            "sce_link_close" => self.record_reads(&action.location),
            "sce_put" => self.put(ctx, action, state)?,
            "sce_remove" => self.remove(ctx, action, state)?,
            "sce_call" => self.call(ctx, action, state)?,
            "sce_lift" => self.lift(ctx, action)?,
            "sce_print" => self.print(ctx, action)?,
            // A host action's arguments are judged by
            // `native_action::validate`; what they call still counts as a
            // call of an imported algorithm.
            "native_action" => {
                for arg in &action.params {
                    self.record_reads(&arg.expr);
                }
            }
            // The body is judged in the scope the loop's variables are added
            // to, so nothing below it is asked of this one.
            "foreach" => return self.foreach(ctx, action, state),
            // docs/adr/0165, D3: a statement over a graph, judged against the
            // graph it names; any other action is judged by what lies inside
            // it.
            other => {
                if let Some(search) = crate::forge::graph::Search::of_action_type(other) {
                    self.graph_statement(ctx, action, search)?;
                }
            }
        }
        // Everything nested inside, through the model's one definition of
        // what lies inside an action. An `<elseif>`'s condition travels with
        // its block. Each condition of an `<if>` chain is read where every
        // earlier one is false, each block where its own is true besides, and
        // the `<else>` where all are false ([`narrowing::Chain`]).
        for (block, cond_facts, block_facts) in nested_blocks_proving(&ctx.proven, action) {
            if let Some(cond) = block.cond.filter(|_| !block.cond_is_native) {
                self.expr(
                    &proving(ctx, &cond_facts),
                    cond,
                    block.cond_spelling,
                    Expected::Slot(InferredType::Bool),
                )?;
            }
            self.actions(&proving(ctx, &block_facts), block.actions, state)?;
        }
        Ok(())
    }

    /// A `<foreach>` over a list (§scxml-4.6) a variable, the payload or an
    /// enclosing loop's item holds: `item` is each element, a value of the
    /// list's element type, and `index` — when written — its position,
    /// a `uint32` as `len` is. Both are local to the body, so each is a name
    /// nothing in scope already means, a name the generated code can declare in
    /// every backend (it is spelled as written), and not the other's.
    ///
    /// A `<foreach>` over a map or a set variable (docs/adr/0108, D5) walks its
    /// entries in the order their keys were first put: `item` is the value of
    /// each, `sce:key` (which may be left out) its key and `index` its position;
    /// over a set `item` is each key, and `sce:key` is refused. The key is
    /// held to the rules the item and the index are, read and never written.
    fn foreach(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let array = action.array.trim();
        let place = |attr: &str, rule: String, value: &str| {
            let spelling = action
                .spellings
                .get(attr)
                .or_else(|| action.spellings.get("array"));
            self.rule_at(
                format!("<foreach {attr}=\"{value}\">"),
                &rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                value,
            )
        };
        // What the loop walks: a list, a map or a set, wherever it is held
        // ([`loop_walk`]).
        let walk = loop_walk(self.scope, ctx, array);
        let map = walk.map.as_ref();
        let Some(element) = walk.element.as_ref() else {
            return Err(place(
                "array",
                "a <foreach> of this data model walks a list variable, a map or a set variable, \
                 or a list the event's payload or an enclosing loop's item holds: array names \
                 one of them"
                    .to_string(),
                array,
            ));
        };
        // A place past a name is an expression: its names and its indices are
        // judged as any expression's are. A list, a map or a set variable is no
        // value an expression reads ([`StaticScope::list_read_as_value`],
        // [`StaticScope::map_read_as_value`]), and holds none.
        if self.list_var(array).is_none() && map.is_none_or(|(_, nested)| *nested) {
            self.expr(
                ctx,
                array,
                action.spellings.get("array"),
                Expected::Hint(InferredType::Unknown),
            )?;
        }
        // A list held at a key of a map is walked where it is held
        // (docs/adr/0108, D12 rule 8), and no other one read through an index.
        if !matches!(self.scope.map_place(array), Some(Ok(_))) {
            if let Some(why) = self.taken_through_an_index(array) {
                return Err(place("array", why, array));
            }
        }
        let item = action.item.trim();
        let index = action.index.trim();
        let key = action.key.trim();
        if item.is_empty() {
            return Err(place(
                "item",
                "a <foreach> names the variable that holds each element".to_string(),
                item,
            ));
        }
        // Only a map's entry has a key apart from its item.
        if !key.is_empty() && walk.key.is_none() {
            let walks = match map {
                Some(_) => format!(
                    "the set `{array}` holds keys that carry no value: its item is each key, \
                     and sce:key names nothing more"
                ),
                None => "a <foreach> over a list binds each element and its index: sce:key \
                         names the key of a map's entry, in a <foreach> over a map"
                    .to_string(),
            };
            return Err(place("sce:key", walks, key));
        }
        for (attr, name) in [("item", item), ("sce:key", key), ("index", index)] {
            if name.is_empty() {
                continue;
            }
            // A loop's variable is held to what a declared one is
            // (`scxml_identifier::Grammar::VariableIdentifier`): a name that
            // begins with `_` is SCXML's, for the system variables.
            let why = if !crate::scxml_identifier::is_variable_identifier(name) {
                Some(
                    "a name a variable can take: a letter, then letters, digits or `_` (SCXML \
                     keeps a name that begins with `_` for the system variables of a session)",
                )
            } else if name.starts_with("sce_") {
                Some(
                    "a name that does not begin `sce_`, which the generated code keeps for its own",
                )
            } else if crate::language::Language::ALL
                .iter()
                .any(|l| crate::reader_names::is_reserved_word(*l, name))
            {
                Some("a name no backend reserves as a keyword")
            } else if crate::reader_names::is_ecmascript_reserved_word(name) {
                // The Interpreter holds a loop's variable under the name
                // written, as it does a declared one (docs/adr/0213, D11).
                Some(
                    "a name ECMAScript does not reserve: the Interpreter holds a loop's \
                     variable under the name written",
                )
            } else if ctx.declares(name) {
                Some(
                    "a name nothing in scope already means: a variable, an enum, an imported \
                     algorithm or an enclosing loop's variable, which this one would hide",
                )
            } else if attr != "item" && name == item {
                Some("a name other than the item's")
            } else if attr == "index" && name == key {
                Some("a name other than the key's")
            } else {
                None
            };
            if let Some(why) = why {
                return Err(place(attr, format!("a <foreach> {attr} is {why}"), name));
            }
        }
        // A record item is a record an append in the body may take by name,
        // under the alias the statechart names its schema by; so is a record
        // key of a map's entry (docs/adr/0108, D5).
        let record_item = self.statechart_record_alias(element);
        let record_key = walk
            .key
            .as_ref()
            .filter(|_| !key.is_empty())
            .and_then(|at| self.statechart_record_alias(at));
        let loop_variables =
            foreach_variables(self.scope, self.schemas, action, element, walk.key.as_ref());
        let mut inner = loop_variables.bind(ctx);
        // A fact proven before the loop holds in its body only if nothing in
        // the body ends it: a turn follows the end of the one before
        // (docs/adr/0055, section 3).
        inner.proven = narrowing::loop_entry(&ctx.proven, &action.actions);
        // The item's and the key's enum fields are read from their records
        // whole, as a record variable's are ([`enum_field_aliases`]).
        let mut enum_paths = record_item
            .as_deref()
            .and_then(|alias| self.lift_schemas.get(alias))
            .map(|schema| enum_fields(item, schema))
            .unwrap_or_default();
        if let Some(schema) = record_key
            .as_deref()
            .and_then(|alias| self.lift_schemas.get(alias))
        {
            enum_paths.extend(enum_fields(key, schema));
        }
        let enum_paths_bound = enum_paths.len();
        let mut records_bound = 0;
        for (name, alias) in [(item, &record_item), (key, &record_key)] {
            if let Some(alias) = alias {
                self.loop_records
                    .borrow_mut()
                    .push((name.to_string(), alias.clone()));
                records_bound += 1;
            }
        }
        self.loop_enum_paths.borrow_mut().extend(enum_paths);
        let names_bound: Vec<&str> = [item, key, index]
            .into_iter()
            .filter(|name| !name.is_empty())
            .collect();
        self.loop_names
            .borrow_mut()
            .extend(names_bound.iter().map(|name| name.to_string()));
        // The map the body walks is no map a `<sce:call>` in it writes in place
        // ([`Self::call`]).
        let walks_a_map = map.is_some();
        if let Some((root, _)) = map {
            self.walked_maps.borrow_mut().push(root.clone());
        }
        let judged = self.actions(&inner, &action.actions, state);
        if walks_a_map {
            self.walked_maps.borrow_mut().pop();
        }
        let kept = self.loop_names.borrow().len() - names_bound.len();
        self.loop_names.borrow_mut().truncate(kept);
        let kept = self.loop_enum_paths.borrow().len() - enum_paths_bound;
        self.loop_enum_paths.borrow_mut().truncate(kept);
        let kept = self.loop_records.borrow().len() - records_bound;
        self.loop_records.borrow_mut().truncate(kept);
        judged
    }

    /// The alias this statechart names the record `place` holds by: the alias
    /// the place names it by where the place is read in the statechart's own
    /// scope, and otherwise the alias of the statechart's import of the same
    /// record document. `None` for a value that is no record, or a record the
    /// statechart does not import.
    fn statechart_record_alias(&self, place: &crate::forge::value_path::Place) -> Option<String> {
        statechart_record_alias(&self.scope.type_scope, place)
    }

    /// The place `written` names, when it is one taken whole: a name a value
    /// is held under and the fields, elements and present values read after it
    /// ([`TypeCtx::value_of`]), and a list, map or set variable named whole by
    /// its bare name ([`Self::whole_variable`], docs/adr/0223, D1). `None` for
    /// an expression that is no place, and for one that reads a list variable
    /// any other way, which is no value an expression reads
    /// ([`StaticScope::list_read_as_value`]).
    fn whole_place(
        &self,
        ctx: &TypeCtx<'_>,
        written: &str,
    ) -> Option<crate::forge::value_path::Place> {
        if let Some(variable) = self.whole_variable(written) {
            return crate::forge::value_path::variable_place(variable);
        }
        if self.scope.list_read_as_value(written).is_some() {
            return None;
        }
        ctx.value_of(&crate::forge::expr::written_place(written)?)
    }

    /// The list, map or set variable `written` names whole, by its bare name: no
    /// operand of an expression ([`StaticScope::list_read_as_value`],
    /// [`StaticScope::map_read_as_value`]), and a value an `<assign>` takes whole
    /// into a place whose type it fits, as it takes one a field holds
    /// (docs/adr/0223, D1). `None` for any other text.
    fn whole_variable(&self, written: &str) -> Option<&Variable> {
        let name = written.trim();
        self.scope.variables.iter().find(|v| {
            v.id == name
                && v.value_type
                    .as_ref()
                    .is_some_and(|ty| ty.list_elem().is_some() || ty.map_key().is_some())
        })
    }

    /// Judges `written`, a value an `<assign>` takes whole, as any expression's
    /// names and indices are judged. A list, map or set variable named whole
    /// ([`Self::whole_variable`]) holds nothing to judge, and is read as no
    /// operand.
    fn judge_whole_source(
        &self,
        ctx: &TypeCtx<'_>,
        written: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
    ) -> Result<(), Located<ForgeError>> {
        if self.whole_variable(written).is_some() {
            return Ok(());
        }
        self.expr(
            ctx,
            written,
            spelling,
            Expected::Hint(InferredType::Unknown),
        )
        .map(|_| ())
    }

    /// Why a composed value `written` names through an index of a list or at a
    /// key of a map (`rows[i].tags`, `lists[k]`) is not taken whole where it is
    /// written, and what takes it; `None` for a value nothing indexes. A whole
    /// copy, the head of a loop and a pair of a `<send>` each read a place that
    /// is there, while the read of an element or of an entry can fail, which none
    /// of them says, so no backend lowers one (docs/adr/0086, section 7.3;
    /// docs/adr/0108, D12 rule 6). This is the one judgement of it, made where the
    /// document is read, so that a document accepted here is refused by no backend
    /// for it. A `<sce:print>` is not asked: its `expr` is a path of names, so an
    /// index in it is refused as no name (`scxml_identifier`).
    ///
    /// What a statement does take through an index is asked before this: an
    /// element of a list of records, unions or JSON objects of no schema
    /// (docs/adr/0099, section 5.3; [`Self::taken_past_an_element`]), a map or a
    /// set held at a key, and a loop over a list held at one (docs/adr/0108, D12
    /// rules 6 and 8).
    fn taken_through_an_index(&self, written: &str) -> Option<String> {
        let path = crate::forge::expr::written_place(written)?;
        if !path.contains(crate::forge::value_path::ELEMENT) {
            return None;
        }
        let written = written.trim();
        let walked = matches!(
            self.scope.map_place(written),
            Some(Ok(at)) if at.place.list_bound().is_some()
        );
        let repair = if walked {
            format!(
                "fill a list variable from it instead, an <sce:append> of each element in a \
                 <foreach> over `{written}`"
            )
        } else {
            "take it from the item of a <foreach> over the list or the map that holds it, which \
             is such a place"
                .to_string()
        };
        Some(format!(
            "`{written}` is read through an index or at a key, and a composed value is taken \
             whole only from a place that is there, since the read of an element can fail and the \
             statement has no way to say so (docs/adr/0086, section 7.3): {repair}"
        ))
    }

    /// [`Self::taken_through_an_index`] for a variable of a union or of a JSON
    /// object of no schema, which takes the element of a list whole
    /// (`<assign location="u" expr="us[i]"/>`) and nothing read past one
    /// (`us[i].inner`; docs/adr/0099, section 5.3).
    fn taken_past_an_element(&self, written: &str) -> Option<String> {
        match crate::forge::expr::written_elements(written) {
            Some(_) => None,
            None => self.taken_through_an_index(written),
        }
    }

    /// Refuses the pair `param` an element carries, `construct` naming it, where
    /// it gives a composed value read through an index
    /// ([`Self::taken_through_an_index`]). Asked of a composed value alone: a
    /// value of one entry is read there as any expression is.
    fn carried_through_an_index(
        &self,
        param: &WireParam<'_>,
        construct: impl FnOnce() -> String,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let Some(why) = self.taken_through_an_index(param.written) else {
            return Ok(());
        };
        let at = param.location();
        Err(self.rule_at(
            construct(),
            &why,
            at.as_ref().and_then(|at| at.line),
            at.as_ref().and_then(|at| at.col),
            state,
            param.written.trim(),
        ))
    }

    /// The place `location` names where it is a field of a record variable, or of
    /// the present value of an optional record variable where a test proves it
    /// present (`pick.value.tags`, docs/adr/0055, step 9), whose type is a
    /// composition, a list, a record, a union, or an optional value of one
    /// ([`crate::forge::value_type::ValueType::entry`]): what an `<assign>` to it
    /// takes whole ([`Self::composed_field_copy`]). `None` for any other place, a
    /// field of one entry among them, and a field of a present value no test
    /// proves, which the write of a field of one refuses by name.
    fn composed_field(
        &self,
        ctx: &TypeCtx<'_>,
        location: &str,
    ) -> Option<crate::forge::value_path::Place> {
        match narrowing::present_record_of(location)
            .filter(|holder| self.optional_record_alias(holder).is_some())
        {
            Some(holder) => {
                if !ctx.proven.holds(holder) {
                    return None;
                }
            }
            None => {
                let (var, field) = location.split_once('.')?;
                if field.contains('.') {
                    return None;
                }
                self.scope
                    .variables
                    .iter()
                    .find(|v| v.id == var.trim())?
                    .value_type
                    .as_ref()?
                    .record_alias()?;
            }
        }
        ctx.value_of(location).filter(|to| to.ty.entry().is_err())
    }

    /// `<assign location="last.tags" expr="_event.data.tags"/>`: the field of a
    /// record variable, or of the present value of an optional record variable,
    /// at the place `to`, which holds a composition
    /// ([`Self::composed_field`]), takes a whole value of its type
    /// (docs/adr/0223, D1): the value a place holds (docs/adr/0086, section 6.1),
    /// a list, map or set variable named whole among them, a copy that cannot
    /// fail where the value's type fits the field's (section 5.1), as a list
    /// variable takes one ([`Self::list_copy`]); or what an imported algorithm
    /// returns, the call the whole of the right side
    /// ([`Self::composed_field_from_call`]). Any other value is refused, since
    /// no other expression makes a composed value, and so is one that may not
    /// fit, naming the first place where it may not.
    fn composed_field_copy(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        to: &crate::forge::value_path::Place,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let location = action.location.trim();
        let written = action.expr.trim();
        let spelling = action.spellings.get("expr");
        let refused = |rule: String| {
            self.rule_at(
                format!("<assign location=\"{location}\" expr=\"{written}\">"),
                &rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            )
        };
        if let Some(judged) = self.composed_field_from_call(ctx, action, to, state) {
            return judged;
        }
        let Some(held) = self.whole_place(ctx, written) else {
            return Err(refused(format!(
                "`{location}` holds `{}`, which is taken whole from a place that holds one \
                 (a variable, a variable's field, a payload's field or a loop's item) or from \
                 a call of an imported algorithm that returns one: no other expression makes \
                 a composed value",
                to.ty
            )));
        };
        self.judge_whole_source(ctx, written, spelling)?;
        if let Some(why) = self.taken_through_an_index(written) {
            return Err(refused(why));
        }
        let base = &self.scope.type_scope;
        let names = ScopedNames {
            from: crate::forge::value_path::scope_at(base, &held.scope),
            to: crate::forge::value_path::scope_at(base, &to.scope),
        };
        crate::forge::value_type::fits(&held.ty, &to.ty, &names)
            .map_err(|misfit| refused(misfit.sentence(written)))
    }

    /// `<assign location="entry.required" expr="codeBits(codes, slots)"/>`: the
    /// field `to` of a record variable, which holds a composition
    /// ([`Self::composed_field`]), takes whole what an imported algorithm
    /// returns, the call the whole of the right side, by the rule a variable of
    /// the type takes it ([`Self::list_from_call`], [`Self::state_from_call`]):
    /// the type the call returns, a list, a record, a union, a map or a set,
    /// read in the statechart's names, fits the field's (docs/adr/0086, section
    /// 5.1; docs/adr/0223, D1 and D3). A call that fails raises
    /// `error.execution` and leaves the field as it was (docs/adr/0223, D3), as
    /// it leaves a variable. `None` where the right side is no such call.
    fn composed_field_from_call(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        to: &crate::forge::value_path::Place,
        state: &str,
    ) -> Option<Result<(), Located<ForgeError>>> {
        use crate::forge::type_ctx::StaticSlot;
        use crate::forge::types::ListElem;
        use crate::forge::value_type::{Bound, ValueType};
        let location = action.location.trim();
        let written = action.expr.trim();
        let spelling = action.spellings.get("expr");
        let unheld = |construct: String| {
            Located::in_file(
                ExpressionSite::new(&action.expr, spelling).place(
                    crate::forge::error::ExprError::UnsupportedConstruct {
                        construct,
                        observed: Some(written.to_string()),
                    }
                    .at(None),
                ),
                self.diag_label,
            )
        };
        let scalar_list = |elem: &crate::forge::model::SceType, max: u32| {
            ListElem::of(elem).map(|listed| {
                (
                    ValueType::List {
                        elem: Box::new(ValueType::Scalar(elem.clone())),
                        max: Bound::of(max),
                    },
                    InferredType::List(listed),
                )
            })
        };
        // What the call returns, as the type it is in the statechart's names,
        // with what its expression is judged against, and whether it is a call
        // of an adapter, which takes or gives back state.
        let (callee, returned, expected, adapted) = match self.scope.whole_list_call(written) {
            Some(callee) => {
                let list = callee
                    .list_return
                    .as_ref()
                    .expect("whole_list_call answers a callee that returns a list");
                let Some((returned, listed)) = scalar_list(&list.elem, list.max_size) else {
                    return Some(Err(unheld(format!(
                        "`{}` returns a list of {}, which a record's field does not hold",
                        callee.alias,
                        list.elem.as_attr()
                    ))));
                };
                (callee, returned, Expected::Slot(listed), false)
            }
            None => {
                let callee = self
                    .scope
                    .whole_value_call(written)
                    .filter(|c| StaticScope::returns_state(c))?;
                let value = callee.value.as_ref()?;
                let (returned, expected) = match (value.ret.as_ref()?, value.max_size) {
                    (StaticSlot::Record(alias), _) => (
                        ValueType::Record {
                            alias: alias.clone(),
                        },
                        InferredType::Unknown,
                    ),
                    (StaticSlot::Union(union), _) => (
                        ValueType::Union {
                            alias: union.alias.clone(),
                        },
                        InferredType::Unknown,
                    ),
                    (StaticSlot::Map(map), _) => match map.ty.clone().bounded() {
                        Ok(returned) => (returned, InferredType::Unknown),
                        Err(_) => {
                            return Some(Err(unheld(format!(
                                "`{}` returns a {} that states no bound, which a record's \
                                 field does not hold",
                                callee.alias,
                                map.ty.as_attr()
                            ))))
                        }
                    },
                    (StaticSlot::ScalarList(elem), Some(max)) => match scalar_list(elem, max) {
                        Some(judged) => judged,
                        None => {
                            return Some(Err(unheld(format!(
                                "`{}` returns a list of {}, which a record's field does not \
                                 hold",
                                callee.alias,
                                elem.as_attr()
                            ))))
                        }
                    },
                    (StaticSlot::RecordList(alias), Some(max)) => {
                        let elem = ValueType::Record {
                            alias: alias.clone(),
                        };
                        let listed = ListElem::of_value(&elem);
                        (
                            ValueType::List {
                                elem: Box::new(elem),
                                max: Bound::of(max),
                            },
                            InferredType::List(listed),
                        )
                    }
                    // An optional record a call answers is taken whole only into an
                    // optional record variable (docs/adr/0055, step 9), which reads
                    // its presence where it is held.
                    (StaticSlot::OptionalRecord(alias), _) => {
                        return Some(Err(unheld(format!(
                            "`{}` returns an optional record of `{alias}`, which is taken \
                             whole only into an optional record variable, and `{location}` is \
                             a record's field",
                            callee.alias
                        ))))
                    }
                    (StaticSlot::ScalarList(_) | StaticSlot::RecordList(_), None)
                    | (
                        StaticSlot::Scalar(_)
                        | StaticSlot::Optional(_)
                        | StaticSlot::Decimal(_)
                        | StaticSlot::OptionalDecimal(_)
                        | StaticSlot::TextList(_),
                        _,
                    ) => return None,
                };
                (callee, returned, Expected::Hint(expected), true)
            }
        };
        let base = &self.scope.type_scope;
        let names = ScopedNames {
            from: Some(base),
            to: crate::forge::value_path::scope_at(base, &to.scope),
        };
        if let Err(misfit) = crate::forge::value_type::fits(&returned, &to.ty, &names) {
            if misfit.why == crate::forge::value_type::MisfitReason::OpenUnproved {
                return Some(Err(self.open_bound_unproved(
                    format!("<assign location=\"{location}\">"),
                    "expr",
                    written,
                    misfit.sentence(written),
                    spelling,
                )));
            }
            return Some(Err(self.rule_at(
                format!("<assign location=\"{location}\" expr=\"{written}\">"),
                &format!(
                    "`{location}` takes what `{}` returns whole only where its type fits the \
                     field's `{}`: {}",
                    callee.alias,
                    to.ty,
                    misfit.sentence(written)
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            )));
        }
        self.whole_state_call_ok.set(adapted);
        let judged = self.expr(ctx, written, spelling, expected);
        self.whole_state_call_ok.set(false);
        Some(judged.map(|_| ()))
    }

    /// `<assign location="kept" expr="_event.data.items"/>`: the list variable
    /// `list` takes the value `held` holds whole (docs/adr/0086, section 6.1),
    /// a copy that cannot fail where the value's type fits the variable's
    /// (section 5.1). One that may not fit is refused, naming the first place
    /// where it may not and the narrowing that takes it: an `<sce:append>` of
    /// each element in a `<foreach>` over it.
    fn list_copy(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        list: &Variable,
        held: &crate::forge::value_path::Place,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = action.spellings.get("expr");
        // Its names and indices are judged as any expression's are.
        self.judge_whole_source(ctx, &action.expr, spelling)?;
        if let Some(why) = self.taken_through_an_index(&action.expr) {
            let written = action.expr.trim();
            return Err(self.rule_at(
                format!("<assign location=\"{}\" expr=\"{written}\">", list.id),
                &why,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            ));
        }
        let base = &self.scope.type_scope;
        let names = ScopedNames {
            from: crate::forge::value_path::scope_at(base, &held.scope),
            to: Some(base),
        };
        list_fits(&held.ty, list, &names).map_err(|misfit| {
            let written = action.expr.trim();
            if misfit.why == crate::forge::value_type::MisfitReason::OpenUnproved {
                return self.open_bound_unproved(
                    format!("<assign location=\"{}\">", list.id),
                    "expr",
                    written,
                    misfit.sentence(written),
                    spelling,
                );
            }
            self.rule_at(
                format!("<assign location=\"{}\" expr=\"{written}\">", list.id),
                &format!(
                    "{}: `{}` takes it only element by element, an <sce:append> of each in a \
                     <foreach> over `{written}`",
                    misfit.sentence(written),
                    list.id
                ),
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            )
        })
    }

    /// A record variable of the schema `alias` takes the element of a list of that
    /// schema at `index` whole (`<assign location="last" expr="days[0]"/>`).
    ///
    /// Nothing in an expression makes a record, so no backend reads an element
    /// whole: the copy is the element's fields read one by one, each as
    /// `days[0].<field>` is, and each field is judged here as that read is. An index
    /// outside the list fails the first read, writes nothing and ends the block
    /// (§scxml-4.9), as it does for a field. The index is read once per field, so
    /// it may not name the record being written: its own fields change under it.
    ///
    /// The value at a key of a map of records is taken whole the same way
    /// (`<assign location="last" expr="faces[peer]"/>`, docs/adr/0108, D3): a
    /// key that is absent fails the first read as an index outside a list does,
    /// and the key, read once per field, may not name the record being written.
    fn element_copy(
        &self,
        ctx: &TypeCtx<'_>,
        action: &Action,
        alias: &str,
        list: &str,
        index: &str,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let spelling = action.spellings.get("expr");
        let location = action.location.trim();
        let written = action.expr.trim();
        let refuse = |rule: String| {
            self.rule_at(
                "<assign>".to_string(),
                &rule,
                spelling.map(|s| s.row()),
                spelling.map(|s| s.col()),
                state,
                written,
            )
        };
        let map_value = self.scope.map_variable(list).and_then(|(_, ty)| match ty {
            crate::forge::model::AlgorithmValueType::Map { value, .. } => Some(&**value),
            crate::forge::model::AlgorithmValueType::Scalar(_)
            | crate::forge::model::AlgorithmValueType::Text { .. }
            | crate::forge::model::AlgorithmValueType::Regexp { .. }
            | crate::forge::model::AlgorithmValueType::Bytes { .. }
            | crate::forge::model::AlgorithmValueType::Optional { .. }
            | crate::forge::model::AlgorithmValueType::Record { .. }
            | crate::forge::model::AlgorithmValueType::Union { .. }
            | crate::forge::model::AlgorithmValueType::List { .. }
            | crate::forge::model::AlgorithmValueType::Set { .. }
            | crate::forge::model::AlgorithmValueType::Decimal(_)
            | crate::forge::model::AlgorithmValueType::Param { .. }
            | crate::forge::model::AlgorithmValueType::JsonObject(_)
            | crate::forge::model::AlgorithmValueType::Inductive { .. } => None,
        });
        let (held, part, at) = match map_value {
            Some(value) => (Some(value), format!("a value of the map `{list}`"), "key"),
            None => (
                self.list_var(list)
                    .and_then(|v| v.value_type.as_ref())
                    .and_then(crate::forge::model::AlgorithmValueType::list_elem),
                format!("an element of the list `{list}`"),
                "index",
            ),
        };
        match held {
            Some(crate::forge::model::AlgorithmValueType::Record { alias: held })
                if held == alias => {}
            Some(crate::forge::model::AlgorithmValueType::Record { alias: held }) => {
                return Err(refuse(format!(
                    "{part} is a record of the schema {held}, and `{location}` holds one of the \
                     schema {alias}"
                )));
            }
            _ => return self.record_of("assign", written, spelling, alias, state),
        }
        let Some(schema) = self.schemas.get(alias) else {
            // A record that carries JSON objects of no schema has no field
            // copy: it is read whole out of the map or the list, as the value
            // it is (docs/adr/0163, "Amendment (2027-01-01)"). A record that
            // holds any other composition is refused, as before it.
            if self
                .lift_schemas
                .get(alias)
                .is_some_and(|schema| schema.carried_json_objects().is_some())
            {
                return self.judge_whole_source(ctx, written, spelling);
            }
            return self.record_of("assign", written, spelling, alias, state);
        };
        if names_identifier(index, location) {
            return Err(refuse(format!(
                "the {at} of the {} reads `{location}`, which the copy writes a field at a time, \
                 so the {at} would change under it: take the {at} into a variable first",
                if map_value.is_some() {
                    "entry"
                } else {
                    "element"
                }
            )));
        }
        for field in &schema.fields {
            // An enum is untyped to an expression: the schema holds it to the enum.
            let slot = match &field.sce_type {
                crate::forge::model::EntryType::Scalar(crate::forge::model::SceType::Enum(_)) => {
                    InferredType::Unknown
                }
                declared => InferredType::of_field(declared),
            };
            self.expr(
                ctx,
                &format!("{list}[{index}].{}", field.id),
                spelling,
                Expected::Slot(slot),
            )?;
        }
        Ok(())
    }

    /// `expr`, which an `<sce:append>` to a list of `record:<alias>` or an
    /// `<assign>` to a record variable of it takes (`element`), is the name of
    /// a record of that schema — a record variable declared `record:<alias>`,
    /// or the record item of a `<foreach>` over a list of it: a record is built
    /// by its `<sce:set>`s and updated a field at a time, so nothing in an
    /// expression makes one.
    fn record_of(
        &self,
        element: &str,
        expr: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
        alias: &str,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        self.record_named(element, "expr", expr, spelling, alias, state)
    }

    /// [`Self::record_of`] for the attribute `attr` of `element`: a record
    /// named whole where a record of the schema `alias` is taken, a map's
    /// record key among them (docs/adr/0108, D3).
    fn record_named(
        &self,
        element: &str,
        attr: &str,
        expr: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
        alias: &str,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let written = expr.trim();
        let names_one = self.scope.variables.iter().any(|v| {
            v.id == written
                && v.value_type
                    .as_ref()
                    .and_then(crate::forge::model::AlgorithmValueType::record_alias)
                    == Some(alias)
        }) || self
            .loop_records
            .borrow()
            .iter()
            .any(|(item, held)| item == written && held == alias);
        if names_one {
            return Ok(());
        }
        // The payload of the event the transition is on is a record of its
        // schema, taken whole as `_event.data` — when that schema declares the
        // fields the record's does, each of the type it does.
        if written == crate::forge::event_schema_check::EVENT_DATA_PATH {
            let payload = self.payload_schema.borrow();
            let record = self.schemas.get(alias);
            if let (Some(payload), Some(record)) = (payload.as_ref(), record) {
                let shape = |schema: &crate::forge::model::EntrySchema| {
                    let mut fields: Vec<_> = schema
                        .fields
                        .iter()
                        .map(|f| (f.id.clone(), f.sce_type.clone()))
                        .collect();
                    fields.sort_by(|a, b| a.0.cmp(&b.0));
                    fields
                };
                if shape(payload) == shape(record) {
                    return Ok(());
                }
                return Err(self.rule_at(
                    format!("<{element} {attr}=\"{written}\">"),
                    &format!(
                        "the payload of the event is not a record of the schema {alias}: it \
                         declares other fields, or the same fields of other types"
                    ),
                    spelling.map(|s| s.row()),
                    spelling.map(|s| s.col()),
                    state,
                    written,
                ));
            }
        }
        Err(self.rule_at(
            format!("<{element} {attr}=\"{written}\">"),
            &format!(
                "a whole record of the schema {alias} is taken by name: a record variable \
                 declared record:{alias}, the item of a <foreach> over a list of it, or the \
                 payload of an event whose schema it is (`_event.data`)"
            ),
            spelling.map(|s| s.row()),
            spelling.map(|s| s.col()),
            state,
            written,
        ))
    }

    /// §scxml-6.4.1: each `<param>` and `namelist` name of an `<invoke
    /// type="scxml">` is bound, in the child session it starts, to the child's
    /// variable of the same name. Under this model that variable is a native
    /// field, which only the child's own code sets, so a value is accepted only
    /// where the child hands it one: the child must be a `sce-static` document
    /// this build read, must declare the name as a top-level `<data>`, and the
    /// value must be of that variable's type — the check an `<assign>` to it
    /// would get. A name the child does not declare would be dropped, as would
    /// a value handed to a list, a record, an enum or bytes, so each is refused
    /// where it is written rather than accepted and never delivered. A variable
    /// of `optional<T>` over a bool, a number, a decimal or a text is handed an optional
    /// value ([`seed_slot`]); one that starts at a value takes no value that may
    /// be absent ([`absent_handed_to_a_present_start`]).
    fn child_arguments(
        &self,
        ctx: &TypeCtx<'_>,
        info: &crate::model::ScxmlInvokeInfo,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let base = &info.common.base;
        let element = format!("<invoke id=\"{}\">", base.invoke_id);
        let mut handed = std::collections::BTreeSet::new();
        for param in info.arguments() {
            let (written, spelling) = argument_written(&param);
            let refuse = |rule: &str| self.argument_rule(&element, &param, rule, state);
            self.argument_is_given_once(&param, &mut handed, &refuse)?;
            let Some(declared) = info.common.child_static_variables.as_deref() else {
                return Err(refuse(
                    "the child of this invoke is not a datamodel=\"sce-static\" document this \
                     build read, so the value has no typed variable to arrive in: write the \
                     child inline or beside this document, under the same data model",
                ));
            };
            let Some(variable) = declared.iter().find(|v| v.id == param.name) else {
                return Err(refuse(&format!(
                    "the child declares no top-level <data id=\"{}\">, so the value would be \
                     dropped: declare it in the child, or hand a name it does declare",
                    param.name
                )));
            };
            let Some(slot) = seed_slot(variable) else {
                return Err(refuse(&unseedable_variable(variable, "the child's")));
            };
            let ty = self.expr(ctx, written, spelling, Expected::Slot(slot))?;
            self.regexp_argument(ctx, variable, "the child's", written, spelling)?;
            self.watch_origin_store(
                ctx,
                state,
                format!("the <param name=\"{}\"> of {element}", param.name),
                variable.capacity(),
                written,
            );
            if let Some(rule) = absent_handed_to_a_present_start(variable, ty, "the child's") {
                return Err(refuse(&rule));
            }
        }
        Ok(())
    }

    /// The value `written` an `<invoke>` hands the variable `variable` of a child,
    /// `whose` (`the child's`), held to [`Self::regexp_held`]: the child starts
    /// with it, and checks none it is handed.
    fn regexp_argument(
        &self,
        ctx: &TypeCtx<'_>,
        variable: &Variable,
        whose: &str,
        written: &str,
        spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
    ) -> Result<(), Located<ForgeError>> {
        let place = crate::forge::value_path::variable_place(variable);
        self.regexp_held(
            ctx,
            place.as_ref().map(|place| &place.ty),
            &format!("{whose} `{}`", variable.id),
            written,
            spelling,
        )
    }

    /// The refusal of one argument an `<invoke>` hands a child, placed at the
    /// `<param>` — or, for a `namelist` name, at the `<invoke>`, the only
    /// position the model records for it — and saying `rule`.
    fn argument_rule(
        &self,
        element: &str,
        param: &crate::model::Param,
        rule: &str,
        state: &str,
    ) -> Located<ForgeError> {
        let (written, _) = argument_written(param);
        let at = param.source_location.as_ref();
        self.rule_at(
            format!("<param name=\"{}\"> of {element}", param.name),
            rule,
            at.and_then(|l| l.line),
            at.and_then(|l| l.col),
            state,
            written,
        )
    }

    /// The two rules every argument of an `<invoke>` is held to whichever
    /// child it is handed to: it names a value, and the name is handed once.
    fn argument_is_given_once(
        &self,
        param: &crate::model::Param,
        handed: &mut std::collections::BTreeSet<String>,
        refuse: &dyn Fn(&str) -> Located<ForgeError>,
    ) -> Result<(), Located<ForgeError>> {
        let (written, _) = argument_written(param);
        if written.trim().is_empty() {
            return Err(refuse(
                "a <param> hands the child a value, and this one names none: give it an \
                 expr or a location",
            ));
        }
        if !handed.insert(param.name.clone()) {
            return Err(refuse(
                "the child is handed this name twice, and one value would hide the other: \
                 hand it once",
            ));
        }
        Ok(())
    }

    /// §scxml-6.4: a hybrid `<invoke>` names its child by the `srcexpr` it
    /// computes when it starts, and under this model the child is one of the
    /// documents `sce:candidates` declares: the value names one by its document
    /// stem, and the build has generated each. So the `srcexpr` is a string the
    /// machine computes from its fields, every candidate is a
    /// `datamodel="sce-static"` document this build read, and a `<content expr>`,
    /// which PRODUCES the document, has no finite set to lower.
    ///
    /// The invoke's arguments are the same for whichever child is chosen, but
    /// what each candidate KEEPS of them is its own (§scxml-6.4.3): a name it
    /// declares is typed against that variable, and one it does not is
    /// evaluated and left out. A name no candidate declares would be dropped by
    /// every one, which is refused as a static invoke's is.
    fn hybrid_invoke(
        &self,
        ctx: &TypeCtx<'_>,
        info: &crate::model::HybridInvokeInfo,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let base = &info.common.base;
        let element = format!("<invoke id=\"{}\">", base.invoke_id);
        let at = base.source_location.as_ref();
        let (line, col) = (at.and_then(|l| l.line), at.and_then(|l| l.col));
        if !info.contentexpr.is_empty() {
            let spelling = info.contentexpr_spelling.as_ref();
            return Err(self.rule_at(
                format!("contentexpr=\"{}\"", info.contentexpr),
                "a hybrid <invoke> whose <content expr> produces the document its child runs \
                 has no finite set of documents to lower: name the child by `srcexpr` and \
                 declare the documents it may start in `sce:candidates`",
                spelling.map(|s| s.row()).or(line),
                spelling.map(|s| s.col()).or(col),
                state,
                &info.contentexpr,
            ));
        }
        let spelling = info.srcexpr_spelling.as_ref();
        if info.candidates.is_empty() {
            return Err(self.rule_at(
                format!("srcexpr=\"{}\"", info.srcexpr),
                "a hybrid <invoke> of this data model starts the child its `srcexpr` names \
                 among the documents `sce:candidates` declares: with none declared there is no \
                 child to start, so declare them",
                spelling.map(|s| s.row()).or(line),
                spelling.map(|s| s.col()).or(col),
                state,
                &info.srcexpr,
            ));
        }
        self.expr(
            ctx,
            &info.srcexpr,
            spelling,
            Expected::Slot(InferredType::Str),
        )?;
        for candidate in &info.candidates {
            if candidate.child_static_variables.is_none() {
                return Err(self.rule_at(
                    format!("sce:candidates=\"{}\"", candidate.path),
                    "the candidate is not a datamodel=\"sce-static\" document this build read, \
                     so a value has no typed variable to arrive in: write the candidate under \
                     the same data model, beside this document",
                    line,
                    col,
                    state,
                    &candidate.path,
                ));
            }
        }
        let mut handed = std::collections::BTreeSet::new();
        for param in info.arguments() {
            let (written, spelling) = argument_written(&param);
            let refuse = |rule: &str| self.argument_rule(&element, &param, rule, state);
            self.argument_is_given_once(&param, &mut handed, &refuse)?;
            if info
                .candidates
                .iter()
                .all(|candidate| candidate_variable(candidate, &param.name).is_none())
            {
                return Err(refuse(&format!(
                    "no candidate declares a top-level <data id=\"{}\">, so every one would \
                     drop the value: declare it in a candidate, or hand a name one declares",
                    param.name
                )));
            }
            for candidate in &info.candidates {
                let Some(variable) = candidate_variable(candidate, &param.name) else {
                    continue;
                };
                let whose = format!("the candidate `{}`'s", candidate.stem);
                let Some(slot) = seed_slot(variable) else {
                    return Err(refuse(&unseedable_variable(variable, &whose)));
                };
                let ty = self.expr(ctx, written, spelling, Expected::Slot(slot))?;
                self.regexp_argument(ctx, variable, &whose, written, spelling)?;
                self.watch_origin_store(
                    ctx,
                    state,
                    format!(
                        "the <param name=\"{}\"> of {element} to the candidate `{}`",
                        param.name, candidate.stem
                    ),
                    variable.capacity(),
                    written,
                );
                if let Some(rule) = absent_handed_to_a_present_start(variable, ty, &whose) {
                    return Err(refuse(&rule));
                }
            }
            // A candidate that declares no such variable evaluates the value
            // and leaves it out, so it must be one that can be evaluated to a
            // value every backend spells alike.
            if info
                .candidates
                .iter()
                .any(|candidate| candidate_variable(candidate, &param.name).is_none())
            {
                self.wire_param(
                    ctx,
                    &WireParam::of_param(&param),
                    &element,
                    Carrier::Json,
                    state,
                )?;
            }
        }
        Ok(())
    }

    fn invoke(
        &self,
        ctx: &TypeCtx<'_>,
        invoke: &Invoke,
        state: &str,
    ) -> Result<(), Located<ForgeError>> {
        let base = invoke.base();
        let at = base.source_location.as_ref();
        let (line, col) = (at.and_then(|l| l.line), at.and_then(|l| l.col));
        // The `namelist` of a child session is judged with its `<param>`s
        // ([`Self::child_arguments`]), and the `namelist` and `srcexpr` of a
        // host-run invoke, and the `<param>`s and `srcexpr` of a Mesh request,
        // with the request they hand, below.
        if !base.idlocation.is_empty() {
            self.invoke_idlocation(invoke, state, line, col)?;
        }
        // docs/adr/0109, D12: a value the deployment supplies is read when the
        // host starts the machine, from the configuration of the machine the
        // deployment names; a child session is started by its parent, which
        // has no such value to give it.
        let children: Vec<&[Variable]> = match invoke {
            Invoke::Scxml(info) => info
                .common
                .child_static_variables
                .iter()
                .map(Vec::as_slice)
                .collect(),
            Invoke::Hybrid(info) => info
                .candidates
                .iter()
                .filter_map(|candidate| candidate.child_static_variables.as_deref())
                .collect(),
            _ => Vec::new(),
        };
        // docs/adr/0172, D1: nor has it a host whose inputs a child would
        // sample: the parent hands a child its values as <param>s.
        if let Some(input) = children
            .iter()
            .flat_map(|variables| variables.iter())
            .find(|variable| variable.is_input())
        {
            return Err(self.rule_at(
                format!("<invoke id=\"{}\">", base.invoke_id),
                &format!(
                    "the child declares `{}`, an input its host provides, and a child session \
                     is started by its parent, which hands it values as <param>s to variables \
                     of its own (docs/adr/0172, D1)",
                    input.id
                ),
                line,
                col,
                state,
                &input.id,
            ));
        }
        // docs/adr/0206, D1: nor has a parent storage to lend a child that
        // declares an open value: the host opens such a machine.
        if let Some(value) = children
            .iter()
            .flat_map(|variables| variables.iter())
            .find(|variable| variable.from_open)
        {
            return Err(self.rule_at(
                format!("<invoke id=\"{}\">", base.invoke_id),
                &format!(
                    "the child declares `{}`, a value whoever opens the machine gives, and a \
                     child session is started by its parent, which opens it with no such value \
                     and no storage to lend it: hand the value as a <param> to a variable of \
                     the child's own, or open the machine from the host (docs/adr/0206, D1)",
                    value.id
                ),
                line,
                col,
                state,
                &value.id,
            ));
        }
        if let Some(value) = children
            .into_iter()
            .flatten()
            .find(|variable| variable.from_deployment)
        {
            return Err(self.rule_at(
                format!("<invoke id=\"{}\">", base.invoke_id),
                &format!(
                    "the child declares `{}`, a value its deployment supplies, and a child \
                     session is started by its parent, which has no deployment value to give \
                     it: hand the value as a <param> to a variable of the child's own, or \
                     start the machine from the host",
                    value.id
                ),
                line,
                col,
                state,
                &value.id,
            ));
        }
        // A hybrid invoke names its child by an expression evaluated when it
        // starts, among the documents it declares.
        if let Invoke::Hybrid(info) = invoke {
            return self.hybrid_invoke(ctx, info, state);
        }
        // A host-run invoke's `<param>` is part of the request the host
        // receives, and is judged below.
        if let Invoke::Scxml(info) = invoke {
            self.child_arguments(ctx, info, state)?;
            // §scxml-6.5: a `<finalize>` runs in the invoking machine before an
            // event from the child is processed. The generated code runs its
            // body as one script text, which no type rule reaches, and hands
            // that text to a script engine this model never builds
            // (the Rust body is an empty block; Kotlin finds no engine). A body
            // written here would be accepted and never run. The model also
            // synthesizes a body for an empty `<finalize>` from `namelist` and
            // `<param>`, so a `<finalize/>` beside either reaches this refusal
            // as well. The model records the `<invoke>`, not the `<finalize>`,
            // so that is where the refusal sits.
            if info.finalizes() {
                return Err(self.rule_at(
                    format!("<finalize> of <invoke id=\"{}\">", base.invoke_id),
                    "a machine of this data model runs no <finalize>: its body is script \
                     text for an engine this model does not build, so it would be accepted \
                     and never run; take what the child sent in a transition of the \
                     invoking state instead",
                    line,
                    col,
                    state,
                    "",
                ));
            }
        }
        // A host-run invoke's `<param>`s are the request the host receives, and
        // are lowered to native code like a `<send>`'s, as are the names of its
        // `namelist`, which are the `<param name="x" expr="x"/>`s it abbreviates
        // ([`crate::model::UnsupportedInvokeInfo::fold_namelist_into_params`]).
        // One typed by `sce:request` holds the host to the whole record its
        // schema names, so each value is held to the field it supplies: a
        // literal where it is written (`validation/typed-invoke-request`), and
        // a value the machine computes by its type, below — this model knows
        // every type before it runs, so there is nothing left to check when the
        // invocation starts. It takes no `namelist` at all: the parser refuses
        // one beside a typed request, under every data model.
        if let Invoke::Unsupported(info) = invoke {
            let element = format!("<invoke id=\"{}\">", base.invoke_id);
            // The `src` the host is handed is a string computed from the
            // machine's fields when the invocation starts. The element names its
            // source one way, written or computed, so a `src` beside it is
            // refused.
            if !info.srcexpr.is_empty() {
                let spelling = info.srcexpr_spelling.as_ref();
                if !info.src.trim().is_empty() {
                    return Err(self.rule_at(
                        format!("srcexpr=\"{}\"", info.srcexpr),
                        "an <invoke> names its source as `src` or as `srcexpr`, and never as both",
                        spelling.map(|s| s.row()).or(line),
                        spelling.map(|s| s.col()).or(col),
                        state,
                        &info.srcexpr,
                    ));
                }
                self.expr(
                    ctx,
                    &info.srcexpr,
                    spelling,
                    Expected::Slot(InferredType::Str),
                )?;
            }
            // The `content` the host is handed — the body the service runs — is a
            // string computed from the machine's fields when the invocation
            // starts, as the `src` is: a value the host reads as text, not event
            // data, so it is held to a string and no other type.
            if !info.contentexpr.is_empty() {
                self.expr(
                    ctx,
                    &info.contentexpr,
                    info.contentexpr_spelling.as_ref(),
                    Expected::Slot(InferredType::Str),
                )?;
            }
            // The host is handed the pairs as text, with no spelling for an
            // absent value (docs/adr/0055). The entry of an audit append is a
            // record, which crosses as its JSON payload (docs/adr/0109, D14),
            // and the payload of a signing and the plaintext of a seal that
            // name their record are one, which crosses as its deterministic
            // CBOR (docs/adr/0109, D9). A secret of the request is judged first
            // by where it is read from (docs/adr/0193, D6): a value that may not
            // reach the host at all is refused before its type is.
            let request = crate::forge::typed_invoke::request_entries(self.lift_schemas, info);
            if let Some(request) = &request {
                for param in &base.params {
                    self.secret_request_field(ctx, info, param, request)?;
                }
            }
            let references =
                crate::forge::blob_ref::reference_fields(&self.type_scope, info.request_record());
            for param in &base.params {
                if let Some(named) = record_param_of(info, param) {
                    self.record_param_value(ctx, param, &named, &element, state)?;
                    continue;
                }
                if references.contains(&param.name.as_str()) {
                    self.reference_param_value(ctx, info, param, &element, state)?;
                    continue;
                }
                // A parameter the site of a call of a seam hands the operation
                // in its own type crosses as no text, and is held to that type.
                if let Some(ty) = info
                    .seam_call
                    .as_deref()
                    .and_then(|call| call.handed(&param.name))
                {
                    self.handed_param(ctx, info, param, ty)?;
                    continue;
                }
                self.wire_param(
                    ctx,
                    &WireParam::of_param(param),
                    &element,
                    Carrier::Text,
                    state,
                )?;
            }
            for name in info.namelist.split_whitespace() {
                let pair = WireParam::of_namelist_name(name, None, at);
                self.wire_param(ctx, &pair, &element, Carrier::Text, state)?;
            }
            if let Some(request) = &request {
                let text_for_bytes =
                    if info.invoke_type == crate::forge::seam_call::SEAM_INVOKE_TYPE {
                        TextForBytes::Refused
                    } else {
                        TextForBytes::Stands
                    };
                for param in base
                    .params
                    .iter()
                    .filter(|p| record_param_of(info, p).is_none())
                {
                    self.request_field_value(ctx, param, request, &element, state, text_for_bytes)?;
                }
            }
            return Ok(());
        }
        // A Mesh request's `<param>`s are the request its router is handed, read
        // from the machine's fields when the invocation starts and lowered to
        // native code like a host-run invoke's (docs/adr/0005, decision 5). Its
        // event name and deadline are constants the parser has already taken out.
        // Its peer is a string computed the same way when the invocation starts
        // (docs/adr/0005, decision 7), among the bindings the deployment declares:
        // a name that matches none is `error.execution` when the request is made.
        if let Invoke::MeshRpc(info) = invoke {
            if let crate::model::MeshRpcTarget::SrcExpr { srcexpr } = &info.target {
                self.expr(ctx, srcexpr, None, Expected::Slot(InferredType::Str))?;
            }
            let element = format!("<invoke id=\"{}\">", base.invoke_id);
            for param in &base.params {
                self.wire_param(
                    ctx,
                    &WireParam::of_param(param),
                    &element,
                    Carrier::Json,
                    state,
                )?;
            }
            return Ok(());
        }
        for param in &base.params {
            if !param.expr.trim().is_empty() {
                self.expr(
                    ctx,
                    &param.expr,
                    param.expr_spelling.as_ref(),
                    Expected::Hint(InferredType::Unknown),
                )?;
            }
        }
        Ok(())
    }
}

/// What a statechart reads of the callee a map's order names, as the
/// comparison of the key `key` (docs/adr/0207, D2,
/// [`crate::forge::map_order::refusal`]). An algorithm that takes or returns a
/// record, a list, a map or an enum states its slots in the statechart's
/// reading of them, one of scalars only as scalars, and one with a slot a
/// statechart cannot pass states why. A slot written in place is a map's,
/// which is no key: the parameters' types refuse it.
fn comparison_of<'a>(
    callee: &'a crate::forge::type_ctx::StaticCallee,
    key: &crate::forge::model::AlgorithmValueType,
) -> crate::forge::map_order::Comparison<'a> {
    use crate::forge::map_order::ComparisonSlots;
    use crate::forge::model::SceType;
    use crate::forge::type_ctx::StaticSlot;
    let slots = match (&callee.value, &callee.host_only) {
        (Some(value), _) => Ok(ComparisonSlots {
            takes_key: value
                .params
                .iter()
                .map(|slot| slot_holds_key(slot, key))
                .collect(),
            answers_bool: value.ret == Some(StaticSlot::Scalar(SceType::Bool)),
        }),
        (None, Some(why)) => Err(format!("no statechart calls it: {why}")),
        (None, None) => Ok(ComparisonSlots {
            takes_key: callee
                .params
                .iter()
                .map(|taken| key.scalar() == Some(taken))
                .collect(),
            answers_bool: callee.ret == Some(SceType::Bool),
        }),
    };
    crate::forge::map_order::Comparison {
        other_kind: (!callee.kind.is_algorithm()).then(|| callee.kind.forge_kind().to_string()),
        may_fail: callee.may_fail,
        slots,
        param_bounds: callee.param_bounds.iter().map(Option::as_ref).collect(),
        least: None,
    }
}

/// Whether the parameter `slot` of an algorithm takes a key of the type
/// `key` (docs/adr/0207, D2): the same scalar, enum, text or byte string,
/// or a record of the schema the statechart imports under the same alias.
fn slot_holds_key(
    slot: &crate::forge::type_ctx::StaticSlot,
    key: &crate::forge::model::AlgorithmValueType,
) -> bool {
    use crate::forge::type_ctx::StaticSlot;
    match slot {
        StaticSlot::Scalar(taken) => key.scalar() == Some(taken),
        StaticSlot::Record(alias) => key.record_alias() == Some(alias.as_str()),
        StaticSlot::Decimal(taken) => key.decimal() == Some(*taken),
        StaticSlot::ScalarList(_)
        | StaticSlot::RecordList(_)
        | StaticSlot::TextList(_)
        | StaticSlot::Optional(_)
        | StaticSlot::OptionalDecimal(_)
        | StaticSlot::OptionalRecord(_)
        | StaticSlot::Union(_)
        | StaticSlot::Map(_) => false,
    }
}

/// The most bytes the text or byte string `written` can hold where it is present, where
/// a declaration states it: the one analysis of text bounds every lowering reads
/// ([`crate::forge::text_bound::present_bound_of`]). A literal's own length; the
/// bound of the `string[B]` or `bytes[B]` a place holds, typed by the one walk of
/// its value type in `ctx` ([`TypeCtx::value_of`]) whatever it is read through (a
/// variable, a field at any depth of a record that holds a list, a record or a union,
/// an element of a list, the item of a `<foreach>`, the payload of the event the
/// transition is on); the bound of the element of an optional value, an absent value
/// carrying no bytes (docs/adr/0055, section 1); the larger of a conditional's two
/// values, the sum of a join's, a number's longest text, and the bound a call's callee
/// declares on what it returns. `None` for a value whose length nothing declares,
/// which a field holds to its bound where it arrives.
fn declared_text_bound(ctx: &TypeCtx<'_>, written: &str) -> Option<u32> {
    let bound = crate::forge::text_bound::present_bound_of(written, ctx).ok()?;
    u32::try_from(bound.bounded()?).ok()
}

/// Why the text of the `delayexpr` `written` has no bound the data model
/// declares, naming the subexpression that has none; `None` for a text it
/// bounds (docs/adr/0134, decision 2). A text with a bound is the one a machine
/// with no heap writes into a buffer of that bound, as every text it holds is.
fn unbounded_delay(written: &str, ctx: &TypeCtx<'_>) -> Option<String> {
    match crate::forge::text_bound::text_bound_of(written, ctx) {
        Ok(crate::forge::text_bound::TextBound::Unbounded(why)) => {
            Some(why.describe(written.trim()))
        }
        _ => None,
    }
}

/// Whether a text the machine computes stands where a request's field is
/// `bytes`, as its UTF-8 bytes (SCE_FORGE.md §3.4, "Typing convention").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextForBytes {
    /// It does: the request of a host-run `<invoke>`.
    Stands,
    /// It does not: the request of a call of a seam, whose parameter a seam
    /// reads in the type it declares, so the call converts nothing between a
    /// text and a byte string. A quoted literal is the one constant both are
    /// written with (SCE_FORGE.md §3.4), and was held to its field where it is
    /// written.
    Refused,
}

/// Why the text or byte string `written`, a value of `of` (a string or a byte
/// string), is not shown to fit the field of a typed request that holds at
/// most `max_size` bytes; `Ok` for one that is, and for a field of no bound.
/// The value's bound is the one its type gives it (docs/adr/0086, section
/// 8.6 (c); [`crate::forge::text_bound`]): a variable's `sce:capacity`, the
/// `string[B]` or `bytes[B]` of a field of a record it reads or of a loop
/// item, a literal's bytes, a join's sum of its parts, a call's bound its
/// callee declares. A value no type bounds is a run-time fact, and is refused
/// naming the part of it that has none.
fn request_text_within(
    written: &str,
    ctx: &TypeCtx<'_>,
    of: InferredType,
    max_size: Option<u32>,
) -> Result<(), String> {
    use crate::forge::text_bound::{byte_string_bound_of, text_bound_of, TextBound};
    let Some(max) = max_size else {
        return Ok(());
    };
    let bound = if of == InferredType::Bytes {
        byte_string_bound_of(written, ctx)
    } else {
        text_bound_of(written, ctx)
    };
    let value = written.trim();
    match bound {
        Ok(TextBound::Bounded(bytes)) if bytes <= u64::from(max) => Ok(()),
        Ok(TextBound::Bounded(bytes)) => Err(format!(
            "`{value}` holds up to {bytes} bytes, past the {max} the field holds"
        )),
        Ok(TextBound::Unbounded(why)) => Err(format!(
            "{}, so no type says how long the value is, and the field holds {max} bytes at \
             most",
            why.describe(value)
        )),
        Err(refusal) => Err(format!("`{value}` {}", refusal.error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::{AlgorithmValueType, SceType};
    use crate::forge::types::OptionalElem;

    /// docs/adr/0134, decision 2: a delay whose text the data model bounds is
    /// accepted, and one that reads a call whose callee declares no bound on
    /// what it returns is refused, naming that call.
    #[test]
    fn a_delay_whose_text_has_no_bound_is_refused() {
        use crate::forge::types::FuncSig;
        let mut ctx = TypeCtx::new();
        ctx.insert_var(
            "wait",
            InferredType::Int {
                signed: false,
                bits: 32,
            },
        );
        ctx.insert_var("name", InferredType::Str);
        ctx.insert_string_capacity("name", 8);
        ctx.insert_func("Free", FuncSig::new(Vec::new(), InferredType::Str));
        for bounded in [
            "wait + 'ms'",
            "name + 's'",
            "'5s'",
            "wait > 1 ? '1s' : name",
        ] {
            assert_eq!(unbounded_delay(bounded, &ctx), None, "{bounded}");
        }
        let why = unbounded_delay("Free() + 'ms'", &ctx).expect("a call with no bound has none");
        assert!(why.starts_with("`Free()`"), "{why}");
    }

    /// docs/adr/0086, section 8.6 (c): a text or a byte string a typed request's
    /// field takes is held to the field's bound by the bound its type gives it,
    /// whichever place it reads or expression computes it; one no type bounds
    /// is refused naming the part of it that has none.
    #[test]
    fn a_request_text_is_held_to_its_field_by_the_bound_of_its_type() {
        use crate::forge::types::FuncSig;
        use crate::forge::value_path::Place;
        use crate::forge::value_type::{Bound, ValueType};
        let mut ctx = TypeCtx::new();
        ctx.insert_value("note", Place::of(ValueType::Text { max: Bound::of(8) }));
        ctx.insert_var("key", InferredType::Bytes);
        ctx.insert_value("key", Place::of(ValueType::Bytes { max: Bound::of(32) }));
        ctx.insert_func("Free", FuncSig::new(Vec::new(), InferredType::Str));
        let within = |written: &str, of: InferredType, max: u32| {
            request_text_within(written, &ctx, of, Some(max))
        };
        assert_eq!(within("note", InferredType::Str, 8), Ok(()));
        // 8 + 2: a join is the sum of its parts.
        assert_eq!(within("note + 'ab'", InferredType::Str, 10), Ok(()));
        let past = within("note + 'ab'", InferredType::Str, 9).expect_err("10 bytes past 9");
        assert_eq!(
            past,
            "`note + 'ab'` holds up to 10 bytes, past the 9 the field holds"
        );
        assert_eq!(within("key", InferredType::Bytes, 32), Ok(()));
        let past = within("key", InferredType::Bytes, 31).expect_err("32 bytes past 31");
        assert_eq!(
            past,
            "`key` holds up to 32 bytes, past the 31 the field holds"
        );
        // A text is no byte string, whatever bounds it.
        assert!(within("note", InferredType::Bytes, 64).is_err());
        let unbounded =
            within("note + Free()", InferredType::Str, 64).expect_err("a call no type bounds");
        assert!(
            unbounded.starts_with("`Free()` is a call whose callee declares no bound"),
            "{unbounded}"
        );
        // A field of no bound holds any text.
        assert_eq!(
            request_text_within("note + Free()", &ctx, InferredType::Str, None),
            Ok(())
        );
    }

    /// The type of one value of the scalar `t`.
    fn scalar(t: SceType) -> AlgorithmValueType {
        AlgorithmValueType::of_scalar(t)
    }

    /// A child's top-level `<data>` of `value_type`, starting at `expr`.
    fn variable(value_type: AlgorithmValueType, expr: &str) -> Variable {
        Variable {
            id: "x".to_string(),
            expr: expr.to_string(),
            value_type: Some(value_type),
            ..Variable::default()
        }
    }

    /// A list a call returns is taken whole into a list variable exactly when
    /// its element is the variable's and its bound at most the variable's; the
    /// refusal names the element first and the bound after, as "fits" judges
    /// them (docs/adr/0086, section 5.1). Every element against every element,
    /// every returned bound against every variable bound and none.
    #[test]
    fn a_returned_list_fits_a_variable_by_its_element_and_its_bound() {
        use crate::forge::value_type::{Bound, MisfitReason, ValueType};
        let elements = ["uint8", "int64", "record:Item"];
        let elem_of = |text: &str| match text.strip_prefix("record:") {
            Some(alias) => ValueType::Record {
                alias: alias.to_string(),
            },
            None => ValueType::Scalar(SceType::from_attr(text).expect("a scalar")),
        };
        for from_elem in elements {
            for to_elem in elements {
                for returned_max in [2u32, 4] {
                    for held_max in [Some(2u32), Some(4), None] {
                        let returned = ValueType::List {
                            elem: Box::new(elem_of(from_elem)),
                            max: Bound::of(returned_max),
                        };
                        let to = AlgorithmValueType::List {
                            elem: Box::new(elem_of(to_elem).written()),
                            max: held_max.map(Bound::of),
                        };
                        let target = variable(to, "");
                        let got = list_fits(&returned, &target, &StatechartNames { scope: None })
                            .map_err(|m| (m.why, m.path));
                        let expected = if from_elem != to_elem {
                            Err((MisfitReason::Constructor, "/*".to_string()))
                        } else if held_max.is_some_and(|held| returned_max <= held) {
                            Ok(())
                        } else {
                            Err((MisfitReason::Bound, String::new()))
                        };
                        assert_eq!(
                            got, expected,
                            "list<{from_elem}>[{returned_max}] into list<{to_elem}>[{held_max:?}]"
                        );
                    }
                }
            }
        }
    }

    /// docs/adr/0086, section 5.1: an enum and a union are each their
    /// document, so a list of one fits a list variable that names its
    /// document by another of the statechart's aliases, and a list of one of
    /// another document of the same values does not; two aliases the
    /// statechart reads no document of are one type where they are one
    /// alias. Turns red if `StatechartNames` compares the aliases again
    /// where its scope reads their documents.
    #[test]
    fn a_returned_list_fits_by_the_document_its_element_names() {
        use crate::forge::value_type::{
            Bound, ScopedEnum, ScopedUnion, ScopedVariant, TypeIdentity, TypeScope, ValueType,
        };
        let level = |identity: &str| ScopedEnum {
            identity: identity.to_string(),
            name: "level".to_string(),
            variants: vec![ScopedVariant {
                name: "low".to_string(),
                value: 0,
            }],
            underlying: SceType::Uint8,
            strict: true,
        };
        let result = |identity: &str| ScopedUnion {
            identity: identity.to_string(),
            name: "result".to_string(),
            ..ScopedUnion::default()
        };
        let mut scope = TypeScope::default();
        scope
            .enums
            .insert("Kind".to_string(), level("/here/level.scxml"));
        scope
            .enums
            .insert("Mark".to_string(), level("/here/level.scxml"));
        scope
            .enums
            .insert("Copy".to_string(), level("/there/level.scxml"));
        scope
            .unions
            .insert("Outcome".to_string(), result("/here/result.scxml"));
        scope
            .unions
            .insert("Result".to_string(), result("/here/result.scxml"));
        scope
            .unions
            .insert("Other".to_string(), result("/there/result.scxml"));
        let names = StatechartNames {
            scope: Some(&scope),
        };
        assert!(names.same_enum("Kind", "Mark"));
        assert!(!names.same_enum("Kind", "Copy"));
        assert!(!names.same_enum("Kind", "Unread"));
        assert!(names.same_union("Outcome", "Result"));
        assert!(!names.same_union("Outcome", "Other"));
        let unread = StatechartNames { scope: None };
        assert!(unread.same_enum("Kind", "Kind"));
        assert!(!unread.same_enum("Kind", "Mark"));
        let union = |alias: &str| ValueType::Union {
            alias: alias.to_string(),
        };
        let list = |elem: ValueType| ValueType::List {
            elem: Box::new(elem),
            max: Bound::of(2),
        };
        let target = variable(
            AlgorithmValueType::List {
                elem: Box::new(union("Outcome").written()),
                max: Some(Bound::of(2)),
            },
            "",
        );
        assert_eq!(
            list_fits(&list(union("Result")), &target, &names).map_err(|m| m.why),
            Ok(())
        );
        assert!(list_fits(&list(union("Other")), &target, &names).is_err());
    }

    fn optional(elem: AlgorithmValueType) -> AlgorithmValueType {
        AlgorithmValueType::Optional {
            elem: Box::new(elem),
        }
    }

    /// A value is handed to a bool, a number, a decimal or a text, and to an optional
    /// value of one, which takes the optional value (docs/adr/0055, step 10); a byte
    /// string, an enum, a record and a list take none, nor does an optional one of
    /// the first three.
    #[test]
    fn a_child_variable_is_handed_a_value_of_its_own_optional_type() {
        let slot = |value_type| seed_slot(&variable(value_type, "null"));
        assert_eq!(
            slot(optional(scalar(SceType::Int64))),
            Some(InferredType::Optional(OptionalElem::of(&SceType::Int64)))
        );
        assert_eq!(
            slot(optional(scalar(SceType::String))),
            Some(InferredType::Optional(OptionalElem::of(&SceType::String)))
        );
        assert_eq!(
            slot(optional(scalar(SceType::Bool))),
            Some(InferredType::Optional(OptionalElem::of(&SceType::Bool)))
        );
        assert_eq!(
            slot(scalar(SceType::Int64)),
            Some(InferredType::from_sce_type(&SceType::Int64))
        );
        assert_eq!(
            slot(scalar(SceType::String)),
            Some(InferredType::from_sce_type(&SceType::String))
        );
        let amount = AlgorithmValueType::read("decimal(9, 2)").expect("a type");
        assert_eq!(
            slot(amount.clone()),
            amount.decimal().map(InferredType::Decimal)
        );
        assert_eq!(
            slot(optional(amount.clone())),
            Some(InferredType::Optional(OptionalElem::of_value(&amount)))
        );
        assert_eq!(slot(optional(scalar(SceType::Bytes))), None);
        assert_eq!(
            slot(optional(AlgorithmValueType::Record {
                alias: "Item".to_string()
            })),
            None
        );
        assert_eq!(slot(scalar(SceType::Bytes)), None);
    }

    /// docs/adr/0108, D12 rule 1: a statement's target that starts at a map or a
    /// set variable is read step by step, each key of a map keeping its text and
    /// the map it keys, the place reached typed by walking the variable's type;
    /// a step that reaches nothing a statement writes through is refused saying
    /// which (an index of a list, a key of a set or of a value of one entry, a
    /// field of a value that is no record); and a target that starts at no map
    /// or set variable is none of these places.
    #[test]
    fn a_target_is_read_step_by_step_from_the_map_it_starts_at() {
        use crate::forge::type_ctx::PlaceStep;
        let declared = |id: &str, ty: &str| Variable {
            id: id.to_string(),
            value_type: Some(AlgorithmValueType::read(ty).expect("a type")),
            ..Variable::default()
        };
        let model = SCXMLModel {
            datamodel: Datamodel::SceStatic,
            variables: vec![
                declared("m", "map<uint32, map<uint32, uint32>[2]>[3]"),
                declared("lists", "map<uint32, list<uint8>[2]>[2]"),
                declared("seen", "set<uint32>[2]"),
                declared("total", "uint32"),
                declared("order", "list<uint32>[4]"),
            ],
            ..SCXMLModel::default()
        };
        let scope = StaticScope::of(&model).expect("a sce-static scope");
        let reached = |target: &str| {
            scope
                .map_place(target)
                .unwrap_or_else(|| panic!("`{target}` starts at a map"))
                .unwrap_or_else(|why| panic!("`{target}` is a place: {why}"))
        };
        let refused = |target: &str| {
            scope
                .map_place(target)
                .unwrap_or_else(|| panic!("`{target}` starts at a map"))
                .expect_err("a step reaches nothing written through")
        };

        // The variable itself, of no step.
        let whole = reached("m");
        assert_eq!(whole.variable.id, "m");
        assert!(whole.steps.is_empty());
        assert_eq!(
            whole.place.ty.to_string(),
            "map<uint32, map<uint32, uint32>[2]>[3]"
        );
        // The map held at a key of it: the key as written, and the map it keys.
        let inner = reached("m[k]");
        assert_eq!(inner.variable.id, "m");
        assert_eq!(
            inner.steps,
            [PlaceStep::Key {
                key: "k".to_string(),
                map: Box::new(whole.place.clone()),
            }]
        );
        assert_eq!(inner.place.ty.to_string(), "map<uint32, uint32>[2]");
        // Two keys reach a value of one entry, each key in the order written.
        let deep = reached("m[k][j]");
        assert_eq!(deep.keys().collect::<Vec<_>>(), ["k", "j"]);
        assert_eq!(deep.place.ty.to_string(), "uint32");
        // A list held at a key.
        assert_eq!(reached("lists[3]").place.ty.to_string(), "list<uint8>[2]");

        // A list has no index step in a target, so a map in a list stays refused.
        let why = refused("lists[3][0]");
        assert!(
            why.contains("`lists[3]` is a list, which has no index step in a target"),
            "{why}"
        );
        let why = refused("seen[3]");
        assert!(why.contains("`seen` is a set"), "{why}");
        let why = refused("m[k][j][i]");
        assert!(
            why.contains("`m[k][j]` is a value of `uint32`, which holds no entry at a key"),
            "{why}"
        );
        let why = refused("m[k].tags");
        assert!(
            why.contains(
                "`m[k]` is a value of `map<uint32, uint32>[2]`, which has no field `tags`"
            ),
            "{why}"
        );

        // A target that starts at no map or set variable is no such place.
        for target in ["total", "order", "order[0]", "len(m)", "nothing[1]"] {
            assert!(scope.map_place(target).is_none(), "`{target}`");
        }
    }

    /// A value that may be absent stands for no value handed, so a child whose
    /// optional variable starts at a value is refused it, and one that starts at
    /// `null` takes it; a value that is never absent is taken by both.
    #[test]
    fn an_absent_value_is_handed_only_to_a_variable_that_starts_absent() {
        let int64 = || optional(scalar(SceType::Int64));
        let maybe = InferredType::Optional(OptionalElem::of(&SceType::Int64));
        let rule = |var: &Variable, ty| absent_handed_to_a_present_start(var, ty, "the child's");
        let present_start = variable(int64(), "3");
        let absent_start = variable(int64(), "null");
        let refusal = rule(&present_start, maybe).expect("an optional value is refused");
        assert!(refusal.contains("starts at `3`"), "{refusal}");
        assert!(
            rule(&present_start, InferredType::Null).is_some(),
            "`null` is an absent value"
        );
        assert!(rule(&absent_start, maybe).is_none());
        assert!(rule(&absent_start, InferredType::Null).is_none());
        assert!(rule(&present_start, InferredType::from_sce_type(&SceType::Int64)).is_none());
        // A variable that is not optional has no start to keep apart from absence.
        let plain = variable(scalar(SceType::Int64), "3");
        assert!(rule(&plain, maybe).is_none());
    }
}
