// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The maintenance circuit of a view on the Rust lane (docs/adr/0151, D4 and
//! D11), printed from its plan and what its rows are typed by
//! ([`super::TypedPlan`]), over the operators of the forge runtime
//! (`sce_forge_runtime::view_maintenance`), which are written once there.
//!
//! The unit of a view `v` declares:
//!
//! - `<V>Value`, the value (D2): the first rows of the result in its total
//!   order, each the record the result is of, at most its bound, and `total`,
//!   the count of them all.
//! - `<V>`, the circuit: the state of each operator that holds one (a join, a
//!   group and the cut of the order), the circuit of each view a table of it
//!   reads (D3), and the work it has done. Each table of a type is a method
//!   that takes the change of one key, its row before and after, carries it
//!   through the operators it reaches in the order of the plan, and returns
//!   the change of the first rows. A table of a view it reads changes through
//!   that view's methods, each named here after the alias the view is
//!   imported under. `value` reads the value and `work` the work.
//!
//! A row an operator holds is an atom: a record of the row of each alias
//! before a projection, each a record of its table's key and row, and a
//! record of the columns after one. A name of a row is read by its positions,
//! resolved here from the plan's columns and the types of the document, so the
//! unit reads no name. An expression is printed as calls of the runtime's
//! operations on atoms, each of the meaning the reference evaluator gives it,
//! and a value of a type of the document is converted to its atom where a
//! table's row comes in, and back where the value is read.
//!
//! A join indexes each side by the values its condition equates where the two
//! are of one kind, whose equality is the equality of their atoms; the
//! condition, whole, decides each pair the index meets.
//!
//! A view with a viewer is lifted over its viewers (D6, D9): every row after a
//! filter carries its viewer as its first part, a filter gives a table's rows
//! to the viewers kept that may read them, a join indexes each side by the
//! viewer first, a group groups by it first and the order is cut for each
//! viewer apart. Its unit declares, beside the methods of its tables, `keep`
//! and `release`, which add a viewer to the viewers it computes for and take
//! one away, each giving the change of that viewer's first rows; `follow_<a>`
//! for each document of relations `a` a filter reads with a position, which
//! gives the position the relations were followed to; `viewer_atom`, the atom
//! of a viewer's identity, a value of the type a tuple's subject is, a text or
//! bytes lent; `viewer_of_subject`, the atom of the viewer a principal's subject
//! names, where that type is one a subject is read as ([`SubjectIdentity`]); and
//! a `value` of one viewer. A viewer of no row is given the empty value. Where a
//! viewer is a principal of one of several kinds (docs/adr/0194, A2), the unit
//! names them, `VIEWER_KINDS`, and a viewer is one of them beside its identity.
//!
//! A document of relations (D5) is a unit of its own, `<R>`: its rules and
//! strata as constants, and the method of its table of tuples, which gives the
//! change of what the relations derive ([`render_relations`]). A circuit that
//! reads it holds it, and grants and refuses its filters' viewers the objects
//! the change names.
//!
//! A view read by pages (docs/adr/0194) keeps its rows of every binding uncut in
//! an arrangement, the field of its order, in place of a cut, and its unit
//! declares `page`, which reads the page after a seek key of the rows the values
//! of the parameters select, given as a `<V>Params` where the view declares any,
//! as the record of the document's `<sce:page>`. A view with parameters has no
//! value but its pages, so its unit declares no `<V>Value` and no `value`; one
//! without has its first page as its value.
//!
//! A route that compiles the document alone, which has no plan, is refused by
//! name.

use crate::forge::import_context::ImportContext;
use crate::forge::lang_ctx::LangCtx;
use crate::forge::local_spelling::event_schema_field_ident;
use crate::{language_words, letter_case, literal_escape};
use std::collections::{BTreeMap, BTreeSet};

use sce_view_reference::expr::{BinaryOp, Expr, LatticeOp, RingOp, RoundOp, ShiftOp, UnaryOp};
use sce_view_reference::Value;

use super::identity::SubjectIdentity;
use super::plan::{
    Accumulator, EveryoneRows, Operator, OperatorId, ParameterRole, PlanAggregate, PlanBody,
    PlanExpr, PlanNode, PlanOrderKey, PlanPage, PlanParameter, PlanTable, PlanVisibility,
    QueryPlan, RelationsPlan, SeekOp, TableSource, ViewPlan, VIEWER,
};
use super::{TableRow, TableTyping, Typing};

use crate::forge::error::{ForgeError, GenerateError};

use crate::forge::model::{
    RelationRewrite, RewriteCombine, RewriteTerm, SceType, ViewJoinKind, ViewModel, ViewerOf,
};
use crate::forge::schema_unit_type::{
    holds_storage, record_holds_storage, rust_enum_type, rust_payload_path, rust_record_type,
    rust_scope_type, rust_unit_module,
};
use crate::forge::value_type::{ScopedRecord, TypeScope, ValueType};
use crate::language::Language;
use crate::rust_derive_policy::RustDeriveCategory;

/// The names of a circuit's own methods, which no table's method may take.
const OWN_METHODS: &[&str] = &[
    "new",
    "default",
    "value",
    "work",
    "record_of_row",
    "keep",
    "release",
    "viewer_atom",
    "viewer_of_subject",
];

/// The name of the method that reads a page, which no table's method of a view
/// read by pages may take.
const PAGE_METHOD: &str = "page";

/// The names of a document of relations' own methods, which its table's
/// method may not take.
const RELATIONS_METHODS: &[&str] = &["new", "default", "work", "relations"];

/// The unit of the view `view`, from the plan `options` carries
/// ([`crate::compile_options::ForgeCompileOptions::view_plan`]).
pub fn render(
    env: &minijinja::Environment,
    view: &ViewModel,
    imports: &[ImportContext],
    options: &crate::compile_options::ForgeCompileOptions,
) -> Result<String, ForgeError> {
    let refused = |why: String| -> ForgeError {
        GenerateError::unsupported_at(
            format!("view '{}': {why}", view.name),
            view.source_location.clone(),
        )
        .into()
    };
    let Some(typed) = options
        .view_plan
        .as_ref()
        .filter(|typed| typed.plan.view == view.name)
    else {
        return Err(refused(
            "its circuit is printed from its plan, which reads every view it imports, and \
             this route compiles the document alone"
                .to_string(),
        ));
    };
    let mut converters = Converters::new(options);
    let lang = LangCtx::new(Language::Rust, imports);
    let mut ctx = lang.base_context(&view.name);
    let template = match &typed.plan.body {
        PlanBody::Relations(relations) => {
            let unit = RelationsUnit {
                view: &view.name,
                plan: relations,
                typing: &typed.typing,
            };
            render_relations(&unit, options, &mut ctx, &mut converters).map_err(&refused)?;
            "view_relations"
        }
        PlanBody::Query(_) => {
            let circuit = Circuit::new(&typed.plan, &typed.typing, options).map_err(&refused)?;
            circuit.fill(&mut ctx, &mut converters).map_err(&refused)?;
            "view"
        }
    };
    ctx.insert(
        "converters".into(),
        serde_json::to_value(&converters.defs).map_err(|e| refused(e.to_string()))?,
    );
    ctx.insert("view_name".into(), view.name.clone().into());
    ctx.insert(
        "value_derives_attr".into(),
        RustDeriveCategory::ViewValue.derives_attr().into(),
    );
    ctx.insert(
        "circuit_derives_attr".into(),
        RustDeriveCategory::ViewCircuit.derives_attr().into(),
    );
    lang.render(env, template, ctx)
}

/// Put in `ctx` what the template prints the unit of a document of relations
/// from (D5): its rules and strata as constants, the names of the enums a
/// tuple's fields name a type or a relation by, and the method of its table of
/// tuples, which gives the change of what the relations derive.
fn render_relations(
    unit: &RelationsUnit<'_>,
    options: &crate::compile_options::ForgeCompileOptions,
    ctx: &mut serde_json::Map<String, serde_json::Value>,
    converters: &mut Converters<'_>,
) -> Result<(), String> {
    let plan = unit.plan;
    let signature = unit.signature(options)?;
    let record = unit.record()?;
    let key = unit
        .tuples()?
        .key
        .as_ref()
        .ok_or_else(|| format!("the table '{}' has no key", plan.tuples.name))?;
    let key_atom =
        converters.atom_expr(key, &unit.typing.types, Place::Ref("key".to_string()), 0)?;
    let part = |field: &str| -> Result<usize, String> {
        record
            .fields
            .iter()
            .position(|(name, _)| name == field)
            .ok_or_else(|| format!("a tuple of '{}' has no field {field}", unit.view))
    };
    // A field that names a type or a relation, by its text or by the
    // variant of its enum.
    let mut names = Vec::new();
    let mut named = |field: &str| -> Result<String, String> {
        let at = part(field)?;
        Ok(match plan.tuples.names.get(field) {
            Some(variants) => {
                let constant = format!("{}_NAMES", field.to_ascii_uppercase());
                names.push(serde_json::json!({
                    "name": constant,
                    "items": variants
                        .iter()
                        .map(|(number, name)| format!(
                            "({number}, \"{}\")",
                            literal_escape::escape_rust(name.clone())
                        ))
                        .collect::<Vec<_>>()
                        .join(", "),
                }));
                format!("vm::name_of(tuple.part({at}), {constant})")
            }
            None => format!("vm::name_of(tuple.part({at}), &[])"),
        })
    };
    let lines = vec![
        format!("let tuple = {key_atom};"),
        format!(
            "let tuple = vm::Tuple {{ object_type: {}, object_id: tuple.part({}).clone(), \
             relation: {}, subject_type: {}, subject_id: tuple.part({}).clone(), \
             subject_relation: {} }};",
            named("object_type")?,
            part("object_id")?,
            named("relation")?,
            named("subject_type")?,
            part("subject_id")?,
            named("subject_relation")?
        ),
        "let removed: &[vm::Tuple] = if was && !is { core::slice::from_ref(&tuple) } else { &[] };"
            .to_string(),
        "let added: &[vm::Tuple] = if is && !was { core::slice::from_ref(&tuple) } else { &[] };"
            .to_string(),
        "self.relations.apply(removed, added, &mut self.work)".to_string(),
    ];
    let method = Method {
        doc: format!(
            "The change of the table '{}' at one tuple, whether it was there and whether it \
             is; gives the change of what the relations derive, each fact that moves once.",
            plan.tuples.name
        ),
        name: signature.name.clone(),
        generic: signature.generic,
        params: signature
            .params
            .iter()
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect::<Vec<_>>()
            .join(", "),
        returns: "vm::PairChanges".to_string(),
        lines,
    };
    let rules: Vec<String> = plan
        .relations
        .iter()
        .map(|rule| {
            format!(
                "vm::RelationRule {{ object: \"{}\", name: \"{}\", rewrite: {} }}",
                literal_escape::escape_rust(rule.object.clone()),
                literal_escape::escape_rust(rule.name.clone()),
                rewrite_code(&rule.rewrite)
            )
        })
        .collect();
    let strata = plan
        .strata
        .iter()
        .map(|stratum| {
            let places = stratum
                .iter()
                .map(|id| {
                    unit.place(&id.object, &id.name)
                        .map(|place| place.to_string())
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(format!("&[{}]", places.join(", ")))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let json =
        |value: Result<serde_json::Value, serde_json::Error>| value.map_err(|e| e.to_string());
    ctx.insert("methods".into(), json(serde_json::to_value([&method]))?);
    ctx.insert("rules".into(), rules.into());
    ctx.insert("strata".into(), strata.join(", ").into());
    ctx.insert("names".into(), names.into());
    Ok(())
}

/// The constant of the rewrite `rewrite`, over the runtime's types.
fn rewrite_code(rewrite: &RelationRewrite) -> String {
    let terms: Vec<String> = rewrite.terms.iter().map(term_code).collect();
    let excluded = match &rewrite.excluded {
        Some(excluded) => format!("Some(&{})", rewrite_code(excluded)),
        None => "None".to_string(),
    };
    format!(
        "vm::Rewrite {{ intersect: {}, terms: &[{}], excluded: {excluded} }}",
        matches!(rewrite.combine, RewriteCombine::Intersection),
        terms.join(", ")
    )
}

/// The constant of the term `term` of a rewrite.
fn term_code(term: &RewriteTerm) -> String {
    let quoted = |text: &str| format!("\"{}\"", literal_escape::escape_rust(text.to_string()));
    match term {
        RewriteTerm::Direct { subjects, everyone } => format!(
            "vm::RewriteTerm::Direct {{ subjects: &[{}], everyone: {everyone} }}",
            subjects
                .iter()
                .map(|set| format!("({}, {})", quoted(&set.object), quoted(&set.relation)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        RewriteTerm::Computed { relation } => {
            format!(
                "vm::RewriteTerm::Computed {{ relation: {} }}",
                quoted(relation)
            )
        }
        RewriteTerm::Through { relation, then } => format!(
            "vm::RewriteTerm::Through {{ relation: {}, then: {} }}",
            quoted(relation),
            quoted(then)
        ),
        RewriteTerm::All(inner) => format!("vm::RewriteTerm::All({})", rewrite_code(inner)),
    }
}

/// The query of `plan`, or why no circuit of it is printed.
fn query_of(plan: &ViewPlan) -> Result<&QueryPlan, String> {
    match &plan.body {
        PlanBody::Query(query) if query.lifted != plan.viewer.is_some() => Err(format!(
            "the plan of '{}' is lifted where the view has no viewer, or not where it has one \
             (docs/adr/0151, D6)",
            plan.view
        )),
        PlanBody::Query(query) => Ok(Box::as_ref(query)),
        PlanBody::Relations(_) => Err(format!(
            "'{}' is a document of relations, whose unit is no circuit of a query",
            plan.view
        )),
    }
}

/// Where a value a converter reads is: a place of its type, or a reference to
/// one.
enum Place {
    Value(String),
    Ref(String),
}

impl Place {
    /// The value, copied out: a number, a truth or an enum.
    fn copied(&self) -> String {
        match self {
            Place::Value(place) => place.clone(),
            Place::Ref(reference) => format!("*{reference}"),
        }
    }

    /// What a method of the value is called on.
    fn receiver(&self) -> &str {
        match self {
            Place::Value(place) | Place::Ref(place) => place,
        }
    }

    /// A reference to the value.
    fn borrowed(&self) -> String {
        match self {
            Place::Value(place) => format!("&{place}"),
            Place::Ref(reference) => reference.clone(),
        }
    }
}

/// A function of the unit that converts a record of a type of a document to
/// its atom, or back.
#[derive(serde::Serialize)]
struct Converter {
    name: String,
    doc: String,
    generic: bool,
    param: String,
    ret: String,
    body: String,
}

/// The converters a unit declares, each once, by the identity of its record.
struct Converters<'o> {
    options: &'o crate::compile_options::ForgeCompileOptions,
    to_atom: BTreeMap<String, String>,
    from_atom: BTreeMap<String, String>,
    names: BTreeSet<String>,
    defs: Vec<Converter>,
}

impl<'o> Converters<'o> {
    fn new(options: &'o crate::compile_options::ForgeCompileOptions) -> Self {
        Self {
            options,
            to_atom: BTreeMap::new(),
            from_atom: BTreeMap::new(),
            names: BTreeSet::new(),
            defs: Vec::new(),
        }
    }

    /// `wanted`, or `wanted` with the least number after it no converter is
    /// named by.
    fn fresh(&mut self, wanted: String) -> String {
        let mut name = wanted.clone();
        let mut n = 2;
        while self.names.contains(&name) {
            name = format!("{wanted}_{n}");
            n += 1;
        }
        self.names.insert(name.clone());
        name
    }

    /// The converter of a record of `record` to its atom, declared the first
    /// time it is asked for.
    fn atom_of(&mut self, record: &ScopedRecord) -> Result<String, String> {
        if let Some(name) = self.to_atom.get(&record.identity) {
            return Ok(name.clone());
        }
        let name = self.fresh(format!(
            "atom_of_{}",
            letter_case::to_snake_case(record.name.clone())
        ));
        self.to_atom.insert(record.identity.clone(), name.clone());
        let mut fields = Vec::with_capacity(record.fields.len());
        for (field, ty) in &record.fields {
            let place = Place::Value(format!(
                "record.{}",
                event_schema_field_ident(field, Language::Rust)
            ));
            fields.push(self.atom_expr(ty, &record.scope, place, 0)?);
        }
        self.defs.push(Converter {
            name: name.clone(),
            doc: format!(
                "The atom of a record of '{}': its fields in the order its schema declares them.",
                record.name
            ),
            generic: record_holds_storage(record),
            param: format!("record: &{}", rust_record_type(record, self.options)),
            ret: "Atom".to_string(),
            body: record_of(&fields),
        });
        Ok(name)
    }

    /// The converter of the atom of a record of `record` back to the record,
    /// declared the first time it is asked for.
    fn of_atom(&mut self, record: &ScopedRecord) -> Result<String, String> {
        if let Some(name) = self.from_atom.get(&record.identity) {
            return Ok(name.clone());
        }
        let name = self.fresh(format!(
            "{}_of_atom",
            letter_case::to_snake_case(record.name.clone())
        ));
        self.from_atom.insert(record.identity.clone(), name.clone());
        let mut fields = Vec::with_capacity(record.fields.len());
        for (at, (field, ty)) in record.fields.iter().enumerate() {
            let value = self.value_expr(ty, &record.scope, &format!("atom.part({at})"), 0)?;
            fields.push(format!(
                "{}: {value}",
                event_schema_field_ident(field, Language::Rust)
            ));
        }
        let param = if fields.is_empty() { "_atom" } else { "atom" };
        self.defs.push(Converter {
            name: name.clone(),
            doc: format!(
                "The record of '{}' an atom is, each field of the type the build proved it.",
                record.name
            ),
            generic: record_holds_storage(record),
            param: format!("{param}: &Atom"),
            ret: rust_record_type(record, self.options),
            body: format!(
                "{} {{ {} }}",
                rust_payload_path(record, self.options),
                fields.join(", ")
            ),
        });
        Ok(name)
    }

    /// The atom of the value at `place`, of `ty` read in `scope`; `depth` tells
    /// apart the bindings it is printed inside.
    fn atom_expr(
        &mut self,
        ty: &ValueType,
        scope: &TypeScope,
        place: Place,
        depth: usize,
    ) -> Result<String, String> {
        Ok(match ty {
            ValueType::Scalar(SceType::Bool) => format!("Atom::Truth({})", place.copied()),
            ValueType::Scalar(SceType::Float32) => format!("Atom::float32({})", place.copied()),
            ValueType::Scalar(SceType::Float64) => format!("Atom::float64({})", place.copied()),
            ValueType::Decimal(_) => format!("Atom::decimal({})", place.copied()),
            ValueType::Scalar(SceType::Enum(_)) => format!(
                "Atom::Integer(i128::from({}.to_underlying()))",
                place.receiver()
            ),
            ValueType::Scalar(SceType::String | SceType::Bytes) => {
                return Err(format!("a value of the type {ty}, which bounds none of it"))
            }
            ValueType::Scalar(_) => format!("Atom::Integer(i128::from({}))", place.copied()),
            // A JSON object of no schema is its canonical text (docs/adr/0163,
            // "Amendment (2026-12-27)").
            ValueType::Text { .. } | ValueType::Regexp { .. } | ValueType::JsonObject(_) => {
                format!("Atom::text({}.as_str())", place.receiver())
            }
            ValueType::Bytes { .. } => format!("Atom::bytes({}.as_slice())", place.receiver()),
            ValueType::Optional { elem } => {
                let present = format!("present{depth}");
                let inner = self.atom_expr(elem, scope, Place::Ref(present.clone()), depth + 1)?;
                format!(
                    "match {} {{ Some({present}) => {inner}, None => Atom::Absent }}",
                    place.borrowed()
                )
            }
            ValueType::List { elem, .. } => {
                let each = match elem.as_ref() {
                    ValueType::Record { alias } => self.atom_of(record_in(scope, alias)?)?,
                    _ => {
                        let item = format!("item{depth}");
                        let inner =
                            self.atom_expr(elem, scope, Place::Ref(item.clone()), depth + 1)?;
                        format!("|{item}| {inner}")
                    }
                };
                format!(
                    "Atom::list({}.as_slice().iter().map({each}))",
                    place.receiver()
                )
            }
            ValueType::Record { alias } => {
                let convert = self.atom_of(record_in(scope, alias)?)?;
                format!("{convert}({})", place.borrowed())
            }
            other => {
                return Err(format!(
                    "a value of the type {other}, which no atom of a view holds"
                ))
            }
        })
    }

    /// The value of `ty`, read in `scope`, that the atom `atom` (a reference to
    /// it) is.
    fn value_expr(
        &mut self,
        ty: &ValueType,
        scope: &TypeScope,
        atom: &str,
        depth: usize,
    ) -> Result<String, String> {
        Ok(match ty {
            ValueType::Scalar(SceType::Bool) => format!("{atom}.as_truth()"),
            ValueType::Scalar(SceType::Float32) => format!("{atom}.as_float32()"),
            ValueType::Scalar(SceType::Float64) => format!("{atom}.as_float64()"),
            ValueType::Decimal(_) => format!("{atom}.as_decimal()"),
            ValueType::Scalar(SceType::Enum(reference)) => {
                let declared = scope.enums.get(&reference.alias).ok_or_else(|| {
                    format!("the enum '{}' is imported by no document", reference.alias)
                })?;
                let read = format!(
                    "{}::from_underlying({atom}.as_integer())",
                    rust_enum_type(declared, self.options)
                );
                if declared.strict {
                    format!("::sce_forge_runtime::optional::proven({read})")
                } else {
                    read
                }
            }
            ValueType::Scalar(SceType::String | SceType::Bytes) => {
                return Err(format!("a value of the type {ty}, which bounds none of it"))
            }
            ValueType::Scalar(_) => format!("{atom}.as_integer()"),
            ValueType::Text { .. } | ValueType::Regexp { .. } => format!("vm::text_in({atom})"),
            ValueType::JsonObject(_) => format!("vm::json_object_in({atom})"),
            ValueType::Bytes { .. } => format!("vm::bytes_in({atom})"),
            ValueType::Optional { elem } => {
                let held = format!("held{depth}");
                let inner = self.value_expr(elem, scope, &held, depth + 1)?;
                format!(
                    "{{ let {held} = {atom}; if {held}.is_present() {{ Some({inner}) }} else {{ None }} }}"
                )
            }
            ValueType::List { elem, .. } => {
                let each = match elem.as_ref() {
                    ValueType::Record { alias } => self.of_atom(record_in(scope, alias)?)?,
                    _ => {
                        let item = format!("item{depth}");
                        let inner = self.value_expr(elem, scope, &item, depth + 1)?;
                        format!("|{item}| {inner}")
                    }
                };
                format!("vm::list_in({atom}.parts(), {each})")
            }
            ValueType::Record { alias } => {
                let convert = self.of_atom(record_in(scope, alias)?)?;
                format!("{convert}({atom})")
            }
            other => {
                return Err(format!(
                    "a value of the type {other}, which no atom of a view holds"
                ))
            }
        })
    }
}

/// The record `alias` names in `scope`.
fn record_in<'s>(scope: &'s TypeScope, alias: &str) -> Result<&'s ScopedRecord, String> {
    scope
        .records
        .get(alias)
        .ok_or_else(|| format!("the record '{alias}' is imported by no document"))
}

/// The type of what a name of a row reads.
#[derive(Clone, Copy)]
enum Typed<'t> {
    /// A value of a type of a document, its aliases read in the scope.
    Value(&'t ValueType, &'t TypeScope),
    /// A record of the result of a view a table reads (D3).
    Record(&'t ScopedRecord),
    /// The viewer a row of a lifted plan carries (D6).
    Viewer,
}

/// The kinds of value whose equality in an expression, D2's comparison of two
/// values of one kind, is the equality of their atoms: what a join may index
/// a side by.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Integer,
    Truth,
    Float32,
    Float64,
    /// A decimal of any scale: an atom of one is compared by its number
    /// (docs/adr/0162, D2).
    Decimal,
    Text,
    Bytes,
}

impl<'t> Typed<'t> {
    /// The record it is, through an optional.
    fn record(self) -> Option<&'t ScopedRecord> {
        match self {
            Typed::Record(record) => Some(record),
            Typed::Value(ValueType::Optional { elem }, scope) => {
                Typed::Value(elem.as_ref(), scope).record()
            }
            Typed::Value(ValueType::Record { alias }, scope) => scope.records.get(alias),
            Typed::Value(..) | Typed::Viewer => None,
        }
    }

    /// Its kind, through an optional; none for a record, a list and any
    /// other value whose atoms are compared otherwise.
    fn kind(self) -> Option<Kind> {
        match self {
            Typed::Value(ValueType::Optional { elem }, scope) => {
                Typed::Value(elem.as_ref(), scope).kind()
            }
            Typed::Value(ValueType::Scalar(scalar), _) => match scalar {
                SceType::Bool => Some(Kind::Truth),
                SceType::Float32 => Some(Kind::Float32),
                SceType::Float64 => Some(Kind::Float64),
                SceType::String | SceType::Bytes => None,
                _ => Some(Kind::Integer),
            },
            Typed::Value(ValueType::Text { .. } | ValueType::Regexp { .. }, _) => Some(Kind::Text),
            Typed::Value(ValueType::Bytes { .. }, _) => Some(Kind::Bytes),
            Typed::Value(ValueType::Decimal(_), _) => Some(Kind::Decimal),
            _ => None,
        }
    }
}

/// The parts of the row of one alias: its table's key and row, each with
/// its type.
type AliasParts<'t> = Vec<(String, Typed<'t>)>;

/// How the rows of an operator are named, apart from the viewer.
enum Names<'t> {
    /// Before a projection: each alias, in order, with the parts of its row.
    Aliases(Vec<(String, AliasParts<'t>)>),
    /// After one: each column, in order, a field of the result's record.
    Columns(Vec<(String, Typed<'t>)>),
}

/// How the rows of an operator are named: the viewer first where they carry
/// it (D6), then its names.
struct Shape<'t> {
    viewer: bool,
    names: Names<'t>,
}

impl<'t> Shape<'t> {
    /// The parts a row holds before its names: one, the viewer, where it
    /// carries one.
    fn offset(&self) -> usize {
        usize::from(self.viewer)
    }

    /// The positions the name `path` reads in a row, and the type of what it
    /// reads.
    fn resolve(&self, path: &[String]) -> Result<(Vec<usize>, Typed<'t>), String> {
        if self.viewer && path.len() == 1 && path[0] == VIEWER {
            return Ok((vec![0], Typed::Viewer));
        }
        let (mut at, ty) = self.resolve_name(path)?;
        at[0] += self.offset();
        Ok((at, ty))
    }

    /// [`Shape::resolve`] among the names, the viewer apart.
    fn resolve_name(&self, path: &[String]) -> Result<(Vec<usize>, Typed<'t>), String> {
        let named = || path.join(".");
        let (mut at, mut ty, rest) = match &self.names {
            Names::Aliases(aliases) => {
                let [alias, part, rest @ ..] = path else {
                    return Err(format!("the name {} reads no part of a row", named()));
                };
                let a = aliases
                    .iter()
                    .position(|(name, _)| name == alias)
                    .ok_or_else(|| format!("the name {} reads no alias of the row", named()))?;
                let parts = &aliases[a].1;
                let p = parts
                    .iter()
                    .position(|(name, _)| name == part)
                    .ok_or_else(|| format!("the name {} reads no part of its alias", named()))?;
                (vec![a, p], parts[p].1, rest)
            }
            Names::Columns(columns) => {
                let [column, rest @ ..] = path else {
                    return Err("an empty name reads nothing".to_string());
                };
                let c = columns
                    .iter()
                    .position(|(name, _)| name == column)
                    .ok_or_else(|| format!("the name {} reads no column of the row", named()))?;
                (vec![c], columns[c].1, rest)
            }
        };
        for field in rest {
            let record = ty
                .record()
                .ok_or_else(|| format!("the name {} reads a field of no record", named()))?;
            let f = record
                .fields
                .iter()
                .position(|(name, _)| name == field)
                .ok_or_else(|| {
                    format!("the name {} reads no field of '{}'", named(), record.name)
                })?;
            at.push(f);
            ty = Typed::Value(&record.fields[f].1, &record.scope);
        }
        Ok((at, ty))
    }

    /// The count of aliases of a row before a projection.
    fn aliases(&self) -> usize {
        match &self.names {
            Names::Aliases(aliases) => aliases.len(),
            Names::Columns(_) => 0,
        }
    }
}

/// A printer of expressions over the rows of one shape, as the body of a
/// closure of the row `row`.
struct Printer<'p, 't> {
    shape: &'p Shape<'t>,
    reads_row: bool,
}

impl<'p, 't> Printer<'p, 't> {
    fn new(shape: &'p Shape<'t>) -> Self {
        Self {
            shape,
            reads_row: false,
        }
    }

    /// The closure of the row whose body is `body`; its parameter unread
    /// where the body reads no name.
    fn closure(&self, body: &str) -> String {
        let row = if self.reads_row { "row" } else { "_row" };
        format!("|{row}: &Atom| {body}")
    }

    /// A reference to the value the name `path` reads.
    fn name(&mut self, path: &[String]) -> Result<String, String> {
        let (at, _) = self.shape.resolve(path)?;
        self.reads_row = true;
        Ok(match at.as_slice() {
            [one] => format!("row.part({one})"),
            many => format!(
                "row.at(&[{}])",
                many.iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        })
    }

    /// A reference to the value of `expr`.
    fn borrowed(&mut self, expr: &Expr) -> Result<String, String> {
        match expr {
            Expr::Name { path } => self.name(path),
            other => Ok(format!("&{}", self.atom(other)?)),
        }
    }

    /// The truth of `expr`, a `bool`; parenthesized where it is an operand of
    /// another `&&` or `||`.
    fn truth(&mut self, expr: &Expr, operand: bool) -> Result<String, String> {
        match expr {
            Expr::Binary {
                op: BinaryOp::And,
                left,
                right,
            } => self.junction("&&", left, right, operand),
            Expr::Binary {
                op: BinaryOp::Or,
                left,
                right,
            } => self.junction("||", left, right, operand),
            other => Ok(format!("vm::expr::truth({})", self.borrowed(other)?)),
        }
    }

    /// `left` and `right` joined by `&&` or `||`, each evaluated only where
    /// it is reached, as the reference evaluator evaluates them.
    fn junction(
        &mut self,
        op: &str,
        left: &Expr,
        right: &Expr,
        operand: bool,
    ) -> Result<String, String> {
        let joined = format!(
            "{} {op} {}",
            self.truth(left, true)?,
            self.truth(right, true)?
        );
        Ok(if operand {
            format!("({joined})")
        } else {
            joined
        })
    }

    /// The atom of `expr`, owned.
    fn atom(&mut self, expr: &Expr) -> Result<String, String> {
        Ok(match expr {
            Expr::Literal { value } => literal(value),
            Expr::Name { path } => format!("{}.clone()", self.name(path)?),
            Expr::Unary { op, operand } => {
                let operand = self.atom(operand)?;
                match op {
                    UnaryOp::Pos => operand,
                    UnaryOp::Neg => format!("vm::expr::negate({operand})"),
                    UnaryOp::Not => format!("vm::expr::not({operand})"),
                    UnaryOp::BitNot => format!("vm::expr::bit_not({operand})"),
                }
            }
            Expr::Binary { op, left, right } => match op {
                BinaryOp::And | BinaryOp::Or => {
                    format!("Atom::Truth({})", self.truth(expr, false)?)
                }
                BinaryOp::Coalesce => format!(
                    "{{ let held = {}; if held.is_present() {{ held }} else {{ {} }} }}",
                    self.atom(left)?,
                    self.atom(right)?
                ),
                BinaryOp::Eq
                | BinaryOp::Ne
                | BinaryOp::Lt
                | BinaryOp::Gt
                | BinaryOp::Le
                | BinaryOp::Ge => format!(
                    "vm::expr::compared(vm::expr::Comparison::{}, {}, {})",
                    comparison(*op),
                    self.atom(left)?,
                    self.atom(right)?
                ),
                arith => format!(
                    "vm::expr::arith(vm::expr::Arith::{}, {}, {})",
                    arithmetic(*arith),
                    self.atom(left)?,
                    self.atom(right)?
                ),
            },
            Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => format!(
                "if {} {{ {} }} else {{ {} }}",
                self.truth(condition, false)?,
                self.atom(consequent)?,
                self.atom(alternate)?
            ),
            Expr::Shift {
                op,
                signed,
                bits,
                left,
                right,
            } => format!(
                "vm::expr::shift(vm::expr::Shift::{}, {signed}, {bits}, {}, {})",
                match op {
                    ShiftOp::Shl => "Shl",
                    ShiftOp::Shr => "Shr",
                    ShiftOp::UShr => "UShr",
                },
                self.atom(left)?,
                self.atom(right)?
            ),
            Expr::Float { bits, operand } => {
                format!("vm::expr::float({bits}, {})", self.atom(operand)?)
            }
            Expr::Decimal {
                precision,
                scale,
                operand,
            } => format!(
                "vm::expr::decimal({precision}, {scale}, {})",
                self.atom(operand)?
            ),
            Expr::Integer { operand } => {
                format!("vm::expr::integer({})", self.atom(operand)?)
            }
            Expr::Round {
                op,
                precision,
                scale,
                mode,
                left,
                right,
            } => {
                let mode = self.atom(mode)?;
                let left = self.atom(left)?;
                let right = match right {
                    Some(right) => format!("Some({})", self.atom(right)?),
                    None => "None".to_string(),
                };
                let op = match op {
                    RoundOp::Quantize => "Quantize",
                    RoundOp::Product => "Product",
                    RoundOp::Quotient => "Quotient",
                    RoundOp::OfFloat => "OfFloat",
                };
                format!(
                    "vm::expr::round(vm::expr::Round::{op}, {precision}, {scale}, {mode}, {left}, {right})"
                )
            }
            Expr::Ring {
                op,
                saturating,
                signed,
                bits,
                left,
                right,
            } => {
                let left = self.atom(left)?;
                let right = match right {
                    Some(right) => format!("Some({})", self.atom(right)?),
                    None => "None".to_string(),
                };
                let op = match op {
                    RingOp::Add => "Add",
                    RingOp::Sub => "Sub",
                    RingOp::Mul => "Mul",
                    RingOp::Neg => "Neg",
                };
                format!(
                    "vm::expr::ring(vm::expr::Ring::{op}, {saturating}, {signed}, {bits}, {left}, {right})"
                )
            }
            Expr::Lattice { op, left, right } => format!(
                "vm::expr::lattice({}, {}, {})",
                *op == LatticeOp::Max,
                self.atom(left)?,
                self.atom(right)?
            ),
        })
    }

    /// The record of the atoms of `exprs`, in order.
    fn record<'e>(&mut self, exprs: impl IntoIterator<Item = &'e Expr>) -> Result<String, String> {
        Ok(record_of(&self.atoms(exprs)?))
    }

    /// The atoms of `exprs`, in order.
    fn atoms<'e>(
        &mut self,
        exprs: impl IntoIterator<Item = &'e Expr>,
    ) -> Result<Vec<String>, String> {
        exprs.into_iter().map(|expr| self.atom(expr)).collect()
    }

    /// The viewer the row carries, owned (D6).
    fn viewer(&mut self) -> String {
        self.reads_row = true;
        "row.part(0).clone()".to_string()
    }

    /// The record of the atoms of `exprs`, in order, after the viewer where
    /// the rows carry one: a row of a select, or a key of a group, of a plan
    /// lifted over its viewers (D6).
    fn lifted_record<'e>(
        &mut self,
        exprs: impl IntoIterator<Item = &'e Expr>,
    ) -> Result<String, String> {
        let mut parts = Vec::new();
        if self.shape.viewer {
            parts.push(self.viewer());
        }
        parts.extend(self.atoms(exprs)?);
        Ok(record_of(&parts))
    }

    /// The place of a row in the order `keys` (D2).
    fn order(&mut self, keys: &[PlanOrderKey]) -> Result<String, String> {
        let terms = keys
            .iter()
            .map(|key| Ok(term_of(key, &self.atom(&key.expr.tree)?)))
            .collect::<Result<Vec<_>, String>>()?;
        Ok(format!("vm::SortKey::of([{}])", terms.join(", ")))
    }
}

/// The key `key` of an order whose value is the atom `atom`, as the runtime
/// compares it (D2).
fn term_of(key: &PlanOrderKey, atom: &str) -> String {
    format!(
        "vm::Term::new({atom}, {}, {})",
        key.descending, key.absent_first
    )
}

/// The column of the result the key `key` of an order reads, where it reads one.
fn column_of(key: &PlanOrderKey) -> Result<&str, String> {
    match &key.expr.tree {
        Expr::Name { path } if path.len() == 1 => Ok(&path[0]),
        _ => Err(format!(
            "the key `{}` of the order of a view read by pages is no column of its result \
             (docs/adr/0194, D4)",
            key.expr.text
        )),
    }
}

/// The record of the atoms `parts`, in order.
fn record_of(parts: &[String]) -> String {
    if parts.is_empty() {
        "Atom::Record(Default::default())".to_string()
    } else {
        format!("Atom::record([{}])", parts.join(", "))
    }
}

/// The comparison `op` is, one of the six.
fn comparison(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Eq => "Eq",
        BinaryOp::Ne => "Ne",
        BinaryOp::Lt => "Lt",
        BinaryOp::Gt => "Gt",
        BinaryOp::Le => "Le",
        _ => "Ge",
    }
}

/// The operation of two numbers `op` is, one of the eight.
fn arithmetic(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "Add",
        BinaryOp::Sub => "Sub",
        BinaryOp::Mul => "Mul",
        BinaryOp::Div => "Div",
        BinaryOp::Rem => "Rem",
        BinaryOp::BitAnd => "BitAnd",
        BinaryOp::BitOr => "BitOr",
        _ => "BitXor",
    }
}

/// The atom of the literal `value`.
fn literal(value: &Value) -> String {
    match value {
        Value::Absent => "Atom::Absent".to_string(),
        Value::Bool(b) => format!("Atom::Truth({b})"),
        Value::Int(n) if *n == i128::MIN => "Atom::Integer(i128::MIN)".to_string(),
        Value::Int(n) => format!("Atom::Integer({n})"),
        Value::F32(bits) => format!("Atom::Float32({bits:#010x})"),
        Value::F64(bits) => format!("Atom::Float64({bits:#018x})"),
        Value::Decimal { coefficient, scale } => {
            format!("Atom::Decimal {{ coefficient: {coefficient}, scale: {scale} }}")
        }
        Value::Text(text) => format!(
            "Atom::text(\"{}\")",
            literal_escape::escape_rust(text.clone())
        ),
        Value::Bytes(bytes) => format!(
            "Atom::bytes(&[{}])",
            bytes
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::List(items) => {
            let items: Vec<String> = items.iter().map(literal).collect();
            if items.is_empty() {
                "Atom::List(Default::default())".to_string()
            } else {
                format!("Atom::list([{}])", items.join(", "))
            }
        }
        Value::Record(fields) => {
            let fields: Vec<String> = fields.iter().map(|(_, value)| literal(value)).collect();
            record_of(&fields)
        }
    }
}

/// The names a join's condition `on` equates, each a left one with a right
/// one, two values of one kind: what each side is indexed by. `joined` names
/// the joined rows, whose first `left_aliases` aliases are the left side's.
fn equated(on: &Expr, joined: &Shape<'_>, left_aliases: usize) -> Vec<(Vec<String>, Vec<String>)> {
    let mut conjuncts = Vec::new();
    let mut stack = vec![on];
    while let Some(expr) = stack.pop() {
        match expr {
            Expr::Binary {
                op: BinaryOp::And,
                left,
                right,
            } => {
                stack.push(right.as_ref());
                stack.push(left.as_ref());
            }
            other => conjuncts.push(other),
        }
    }
    let side = |path: &[String]| -> Option<(bool, Kind)> {
        let (at, ty) = joined.resolve(path).ok()?;
        Some((at[0] < joined.offset() + left_aliases, ty.kind()?))
    };
    conjuncts
        .into_iter()
        .filter_map(|expr| {
            let Expr::Binary {
                op: BinaryOp::Eq,
                left,
                right,
            } = expr
            else {
                return None;
            };
            let (Expr::Name { path: a }, Expr::Name { path: b }) = (left.as_ref(), right.as_ref())
            else {
                return None;
            };
            let (a_left, a_kind) = side(a.as_slice())?;
            let (b_left, b_kind) = side(b.as_slice())?;
            if a_kind != b_kind || a_left == b_left {
                return None;
            }
            Some(if a_left {
                (a.clone(), b.clone())
            } else {
                (b.clone(), a.clone())
            })
        })
        .collect()
}

/// A method of a circuit that takes the change of one key of a table.
#[derive(Clone)]
struct Signature {
    name: String,
    generic: bool,
    /// Each parameter's name and type.
    params: Vec<(String, String)>,
}

impl Signature {
    /// The arguments a method of the same parameters passes them on as.
    fn arguments(&self) -> String {
        self.params
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The method of a table of a type, named after it: its key, and its row
/// before and after for a map, whether the key was there and is for a set.
fn table_signature(
    typing: &TableTyping,
    types: &TypeScope,
    options: &crate::compile_options::ForgeCompileOptions,
) -> Result<Signature, String> {
    let key = typing
        .key
        .as_ref()
        .ok_or_else(|| format!("the table '{}' has no key", typing.name))?;
    let mut generic = holds_storage(key, types);
    let mut params = vec![(
        "key".to_string(),
        format!("&{}", rust_scope_type(key, types, options)?),
    )];
    match &typing.row {
        Some(TableRow::Value(value)) => {
            let value_type = rust_scope_type(value, types, options)?;
            generic |= holds_storage(value, types);
            params.push(("old".to_string(), format!("Option<&{value_type}>")));
            params.push(("new".to_string(), format!("Option<&{value_type}>")));
        }
        Some(TableRow::Record(_)) => {
            return Err(format!(
                "the table '{}' of a type holds the rows of a view",
                typing.name
            ))
        }
        None => {
            params.push(("was".to_string(), "bool".to_string()));
            params.push(("is".to_string(), "bool".to_string()));
        }
    }
    Ok(Signature {
        name: letter_case::to_snake_case(typing.name.clone()),
        generic,
        params,
    })
}

/// Where the change a method takes comes from.
enum Source<'a> {
    /// A table of a type, of the view itself, by name.
    Own(&'a str),
    /// The tables of the view read under `alias`, changed through the method
    /// `method` of its circuit, or the tuples of the document of relations
    /// read under it, through the method of its table.
    Read { alias: &'a str, method: String },
    /// The position the relations read under the alias were followed to (D9).
    Follow(&'a str),
    /// A viewer kept from now on (D6, D9).
    Keep,
    /// A viewer no longer kept.
    Release,
}

/// What `keep` says of itself.
const KEEP_DOC: &str = "Compute for `viewer` from now on (docs/adr/0151, D9): it is given the \
                        rows of each table it may read, and of each view of the same viewer \
                        read; gives the change of the first rows of the view, the first rows \
                        of `viewer` where it was not kept, and no change where it was.";

/// What `release` says of itself.
const RELEASE_DOC: &str = "Stop computing for `viewer` (docs/adr/0151, D9): every row it was \
                           given is taken from it, so it holds nothing; gives the change of the \
                           first rows of the view, none where it was not kept.";

/// A method of a circuit, as its template prints it.
#[derive(serde::Serialize)]
struct Method {
    doc: String,
    name: String,
    generic: bool,
    params: String,
    /// What it gives: the change of the first rows of a view, or of what a
    /// document of relations derives.
    returns: String,
    lines: Vec<String>,
}

/// A field of a circuit: the state of an operator, the circuit of a view it
/// reads, or its work.
#[derive(serde::Serialize)]
struct Field {
    name: String,
    ty: String,
    init: String,
}

/// How a view's value is read of its state, as its template prints it.
#[derive(serde::Serialize)]
struct ValueRead {
    /// The first page, bound as `shown`, of a view read by pages.
    first_page: Option<String>,
    rows: String,
    total: String,
}

/// The read of a page, as its template prints it (docs/adr/0194, D4).
#[derive(serde::Serialize)]
struct PageRead {
    /// The parameters, each a field of the struct a read supplies them in.
    params: Vec<ParamField>,
    /// Whether that struct holds storage.
    generic: bool,
    /// The record a page is, and the one of the seek key it is read after.
    record: String,
    after: String,
    /// The most rows a read looks at, of a view searched by the members of an object.
    examines: Option<u32>,
    lines: Vec<String>,
}

/// The search of a view by the members of a JSON object (docs/adr/0194, the
/// amendment of 2026-12-31).
struct Search<'a> {
    /// The object whose members are asked for.
    parameter: &'a PlanParameter,
    /// The column of the result's rows that carries the object searched.
    carried: &'a str,
    /// The most rows a read looks at.
    examines: u32,
}

/// A parameter of a view, as a field.
#[derive(serde::Serialize)]
struct ParamField {
    name: String,
    ident: String,
    ty: String,
}

/// What a circuit reads under an alias, and holds as a field: the circuit of a
/// view a table of it reads (D3), or the unit of a document of relations a
/// filter of it reads (D5).
struct ReadCircuit<'a> {
    alias: &'a str,
    /// The field that holds it.
    field: String,
    /// Its type, through its document's module.
    ty: String,
    kind: ReadKind<'a>,
}

/// What a read is.
enum ReadKind<'a> {
    Query(Circuit<'a>),
    Relations(RelationsUnit<'a>),
}

/// A document of relations, as a circuit that reads it and its own unit see it.
struct RelationsUnit<'a> {
    view: &'a str,
    plan: &'a RelationsPlan,
    typing: &'a Typing,
}

impl<'a> RelationsUnit<'a> {
    /// The typing of its table of tuples.
    fn tuples(&self) -> Result<&'a TableTyping, String> {
        self.typing
            .tables
            .iter()
            .find(|table| table.name == self.plan.tuples.name)
            .ok_or_else(|| format!("the table '{}' is not typed", self.plan.tuples.name))
    }

    /// The method of its table of tuples, named after it.
    fn signature(
        &self,
        options: &crate::compile_options::ForgeCompileOptions,
    ) -> Result<Signature, String> {
        let signature = table_signature(self.tuples()?, &self.typing.types, options)?;
        if RELATIONS_METHODS.contains(&signature.name.as_str())
            || language_words::RUST_KEYWORDS.contains(&signature.name.as_str())
        {
            return Err(format!(
                "the table '{}' of the document of relations '{}' is changed by the method \
                 '{}', which the unit declares for itself or Rust reserves",
                self.plan.tuples.name, self.view, signature.name
            ));
        }
        Ok(signature)
    }

    /// The place of the relation `relation` of the objects of `object` among
    /// its rules, the order the unit's constant declares them in.
    fn place(&self, object: &str, relation: &str) -> Result<usize, String> {
        self.plan
            .relations
            .iter()
            .position(|rule| rule.object == object && rule.name == relation)
            .ok_or_else(|| {
                format!(
                    "the document of relations '{}' declares no relation {relation} of {object}",
                    self.view
                )
            })
    }

    /// The record a tuple is.
    fn record(&self) -> Result<&'a ScopedRecord, String> {
        record_in(&self.typing.types, &self.plan.tuples.record)
    }

    /// The type of a principal's identity: a tuple's `subject_id`.
    fn identity(&self) -> Result<&'a ValueType, String> {
        self.record()?
            .fields
            .iter()
            .find(|(name, _)| name == "subject_id")
            .map(|(_, ty)| ty)
            .ok_or_else(|| format!("a tuple of '{}' has no subject_id", self.view))
    }
}

/// The variable that holds each operator's change in a method, and the uses
/// of it left: the last use takes it, and every one before takes a copy.
struct Flow {
    holder: Vec<OperatorId>,
    uses: BTreeMap<OperatorId, usize>,
}

impl Flow {
    /// The change of the operator `at`, as its next use takes it.
    fn take(&mut self, at: OperatorId) -> String {
        let holder = self.holder[at];
        let left = self.uses.entry(holder).or_default();
        *left = left.saturating_sub(1);
        if *left > 0 {
            format!("d{holder}.clone()")
        } else {
            format!("d{holder}")
        }
    }
}

/// The circuit of one view, as its plan and its typing give it.
struct Circuit<'a> {
    plan: &'a ViewPlan,
    query: &'a QueryPlan,
    typing: &'a Typing,
    options: &'a crate::compile_options::ForgeCompileOptions,
    /// Each view a table reads, once, in the order its first table names it.
    reads: Vec<ReadCircuit<'a>>,
}

impl<'a> Circuit<'a> {
    fn new(
        plan: &'a ViewPlan,
        typing: &'a Typing,
        options: &'a crate::compile_options::ForgeCompileOptions,
    ) -> Result<Self, String> {
        let query = query_of(plan)?;
        let mut reads: Vec<ReadCircuit<'a>> = Vec::new();
        // Each view a table reads, and each document of relations a filter
        // reads, once, in the order of the tables, then each a parameter's
        // values are named under.
        let read_aliases = query.tables.iter().filter_map(|table| match &table.source {
            TableSource::View { view, .. } => Some(view),
            _ => match &table.visibility {
                PlanVisibility::Relation { relations, .. } => Some(relations),
                _ => None,
            },
        });
        let named_under = query
            .parameters
            .iter()
            .filter_map(|parameter| Some(&parameter.visible.as_ref()?.relations));
        for alias in read_aliases.chain(named_under) {
            if reads.iter().any(|read| read.alias == alias.as_str()) {
                continue;
            }
            let read = plan
                .reads
                .iter()
                .find(|read| read.alias == *alias)
                .ok_or_else(|| format!("the view read as '{alias}' is not planned"))?;
            let read_typing = typing
                .reads
                .iter()
                .find(|(name, _)| name == alias)
                .map(|(_, typing)| typing)
                .ok_or_else(|| format!("the view read as '{alias}' is not typed"))?;
            let kind = match &read.plan.body {
                PlanBody::Relations(relations) => ReadKind::Relations(RelationsUnit {
                    view: &read.plan.view,
                    plan: relations,
                    typing: read_typing,
                }),
                PlanBody::Query(_) => ReadKind::Query(
                    Circuit::new(&read.plan, read_typing, options)
                        .map_err(|why| format!("the view it reads as '{alias}': {why}"))?,
                ),
            };
            reads.push(ReadCircuit {
                alias: alias.as_str(),
                field: format!("read_{}", letter_case::to_snake_case(alias.clone())),
                ty: format!(
                    "{}::{}",
                    rust_unit_module(&read.plan.view, options),
                    letter_case::to_pascal_case(read.plan.view.clone())
                ),
                kind,
            });
        }
        Ok(Self {
            plan,
            query,
            typing,
            options,
            reads,
        })
    }

    /// The plan of the table `name`.
    fn plan_table(&self, name: &str) -> Result<&'a PlanTable, String> {
        self.query
            .tables
            .iter()
            .find(|table| table.name == name)
            .ok_or_else(|| format!("the table '{name}' is not planned"))
    }

    /// Whether the operator `at` hands its input's change on as it is: an order,
    /// whose cut keeps it, and a filter of a plan not lifted, which passes every
    /// row (D6). The order of a view read by pages is the arrangement its plan
    /// ends at, which keeps its rows (docs/adr/0194, D5).
    fn hands_on(&self, at: OperatorId) -> bool {
        let node = &self.query.operators[at];
        match node.op {
            Operator::Order { .. } => !self.arranged(at),
            Operator::Filter { .. } => !node.carries_viewer,
            _ => false,
        }
    }

    /// Whether the operator `at` is the arrangement of a view read by pages.
    fn arranged(&self, at: OperatorId) -> bool {
        self.query.page.is_some() && at == self.query.output
    }

    /// The type of the parameter `parameter`.
    fn param_type(&self, parameter: &PlanParameter) -> Result<&'a ValueType, String> {
        self.typing
            .params
            .iter()
            .find(|(name, _)| *name == parameter.name)
            .map(|(_, ty)| ty)
            .ok_or_else(|| format!("the parameter '{}' is not typed", parameter.name))
    }

    /// The type of the column `name` that a parameter has the rows carry after a
    /// projection, where it is one: a lookup's its parameter's own (docs/adr/0194,
    /// D3), and a search's that of the object searched, which holds more than the
    /// object that names its members (the amendment of 2026-12-31).
    fn carried_type(&self, name: &str) -> Result<Option<Typed<'a>>, String> {
        if let Some(parameter) = self.carried_by(name) {
            let ty = self.param_type(parameter)?;
            return Ok(Some(Typed::Value(ty, &self.typing.types)));
        }
        let searched = self.query.parameters.iter().find(
            |parameter| matches!(&parameter.role, ParameterRole::Contains { carried } if carried == name),
        );
        let Some(parameter) = searched else {
            return Ok(None);
        };
        let Expr::Name { path } = &parameter.column.tree else {
            return Err(format!(
                "the parameter '{}' searches `{}`, which names no column",
                parameter.name, parameter.column.text
            ));
        };
        let (_, ty) = self
            .shape(&self.query.operators[parameter.at])?
            .resolve(path)?;
        Ok(Some(ty))
    }

    /// The parameter whose lookup's column the column `name` carries
    /// (docs/adr/0194, D3).
    fn carried_by(&self, name: &str) -> Option<&'a PlanParameter> {
        self.query.parameters.iter().find(
            |parameter| matches!(&parameter.role, ParameterRole::Lookup { carried } if carried == name),
        )
    }

    /// The search of the view by the members of a JSON object, where it has one
    /// (docs/adr/0194, the amendment of 2026-12-31).
    fn search(&self) -> Result<Option<Search<'a>>, String> {
        let query: &'a QueryPlan = self.query;
        let search = query.parameters.iter().find_map(|parameter| {
            let ParameterRole::Contains { carried } = &parameter.role else {
                return None;
            };
            Some((parameter, carried.as_str()))
        });
        let Some((parameter, carried)) = search else {
            return Ok(None);
        };
        let examines = query
            .page
            .as_ref()
            .and_then(|page| page.examines.as_ref())
            .ok_or_else(|| {
                format!(
                    "the parameter '{}' searches the members of a JSON object, and the page of \
                     the view '{}' states no bound of the rows a read looks at",
                    parameter.name, self.plan.view
                )
            })?;
        Ok(Some(Search {
            parameter,
            carried,
            examines: examines.max,
        }))
    }

    /// Whether the plan is lifted over its viewers (D6).
    fn lifted(&self) -> bool {
        self.query.lifted
    }

    /// Whether the circuit keeps the rows every viewer may read once, under the
    /// viewer that is everyone (docs/adr/0194, the amendment of 2026-12-27, A3).
    fn shares_everyones(&self) -> bool {
        self.query.everyone == Some(EveryoneRows::Once)
    }

    /// The filters of the plan's tables, each with who may read its table's
    /// rows, where it is lifted; none where it is not, whose filters pass
    /// every row.
    fn filters(&self) -> Result<Vec<(OperatorId, &'a PlanVisibility)>, String> {
        if !self.lifted() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for (at, node) in self.query.operators.iter().enumerate() {
            if let Operator::Filter { table, .. } = &node.op {
                out.push((at, &self.plan_table(table)?.visibility));
            }
        }
        Ok(out)
    }

    /// The filter whose input is the scan `scan`.
    fn filter_of(&self, scan: OperatorId) -> Result<OperatorId, String> {
        self.query
            .operators
            .iter()
            .position(|node| matches!(node.op, Operator::Filter { input, .. } if input == scan))
            .ok_or_else(|| format!("no filter reads the scan {scan}"))
    }

    /// The lines that bind the rule of the filter `at` as `rule{n}`, beside
    /// what it reads a row's object by, `object{n}`, its position, `at{n}`,
    /// where its table names one, and the key of a row it gives, `key{n}`
    /// (D6, D9). `n` tells apart the rules of one scope.
    fn filter_rule(&self, at: OperatorId, n: &str) -> Result<Vec<String>, String> {
        let Operator::Filter { input, table } = &self.query.operators[at].op else {
            return Err(format!("the operator {at} is no filter"));
        };
        let scanned = self.shape(&self.query.operators[*input])?;
        let parts = match &scanned.names {
            Names::Aliases(aliases) if aliases.len() == 1 => aliases[0].1.clone(),
            _ => return Err(format!("the filter {at} reads no scan of one table")),
        };
        // What a filter reads of a row is its own `key` and `row`: the parts
        // of the one alias of a scan's row.
        let own = Shape {
            viewer: false,
            names: Names::Columns(parts),
        };
        let read = |expr: &PlanExpr, wrap: &dyn Fn(String) -> String| -> Result<String, String> {
            let mut printer = Printer::new(&own);
            let body = wrap(printer.atom(&expr.tree)?);
            Ok(if printer.reads_row {
                format!("|row: &Atom| {{ let row = row.part(0); {body} }}")
            } else {
                format!("|_row: &Atom| {body}")
            })
        };
        let (object, position) = match &self.plan_table(table)?.visibility {
            PlanVisibility::Relation { object, at, .. } => (
                read(object, &|atom| atom)?,
                at.as_ref()
                    .map(|at| {
                        read(at, &|atom| {
                            format!(
                                "match {atom} {{ Atom::Integer(position) => position, _ => \
                                 vm::unproven(\"a position an integer\") }}"
                            )
                        })
                    })
                    .transpose()?,
            ),
            PlanVisibility::Public => ("|_row: &Atom| Atom::Absent".to_string(), None),
            PlanVisibility::PassedOn { .. } => {
                return Err(format!(
                    "the filter {at} passes on the rows of a view of the same viewer, and \
                     reads no rule"
                ))
            }
        };
        let mut lines = vec![
            format!("let object{n} = {object};"),
            format!("let key{n} = {};", self.key(at)?),
        ];
        let at_field = match position {
            Some(position) => {
                lines.push(format!("let at{n} = {position};"));
                format!("Some(&at{n})")
            }
            None => "None".to_string(),
        };
        lines.push(format!(
            "let rule{n} = vm::FilterRule {{ object: &object{n}, at: {at_field}, key: &key{n} }};"
        ));
        Ok(lines)
    }

    /// The typing of the table `name`.
    fn table(&self, name: &str) -> Result<&'a TableTyping, String> {
        self.typing
            .tables
            .iter()
            .find(|table| table.name == name)
            .ok_or_else(|| format!("the table '{name}' is not typed"))
    }

    /// The record of the result.
    fn result(&self) -> Result<&'a ScopedRecord, String> {
        self.typing
            .result
            .as_ref()
            .ok_or_else(|| format!("the result of '{}' is not typed", self.plan.view))
    }

    /// How the rows of `node` are named: the viewer first where they carry it
    /// (D6), then by alias where every other column is a part of an alias, and
    /// by the result's fields, after the columns its lookups carry, after a
    /// projection.
    fn shape(&self, node: &PlanNode) -> Result<Shape<'a>, String> {
        let viewer = node.carries_viewer;
        let own = if viewer {
            match node.columns.split_first() {
                Some((first, rest)) if first.name == VIEWER => rest,
                _ => {
                    return Err(format!(
                        "a row of a lifted plan does not carry the viewer as its first column \
                         {VIEWER}"
                    ))
                }
            }
        } else {
            node.columns.as_slice()
        };
        if !own.iter().all(|column| column.name.contains('.')) {
            let result = self.result()?;
            let columns = own
                .iter()
                .map(|column| {
                    if let Some(ty) = self.carried_type(&column.name)? {
                        return Ok((column.name.clone(), ty));
                    }
                    result
                        .fields
                        .iter()
                        .find(|(name, _)| *name == column.name)
                        .map(|(name, ty)| (name.clone(), Typed::Value(ty, &result.scope)))
                        .ok_or_else(|| {
                            format!("the column {} is no field of the result", column.name)
                        })
                })
                .collect::<Result<Vec<_>, String>>()?;
            return Ok(Shape {
                viewer,
                names: Names::Columns(columns),
            });
        }
        let mut aliases: Vec<(String, AliasParts<'a>)> = Vec::new();
        for column in own {
            let (alias, part) = column
                .name
                .split_once('.')
                .ok_or_else(|| format!("the column {} names no alias", column.name))?;
            let table = self
                .query
                .operators
                .iter()
                .find_map(|other| match &other.op {
                    Operator::Scan {
                        table,
                        alias: scanned,
                    } if scanned == alias => Some(table.as_str()),
                    _ => None,
                })
                .ok_or_else(|| format!("no scan reads the alias {alias}"))?;
            let typing = self.table(table)?;
            let types = &self.typing.types;
            let ty = match (part, &typing.key, &typing.row) {
                ("key", Some(key), _) => Typed::Value(key, types),
                ("row", _, Some(TableRow::Value(row))) => Typed::Value(row, types),
                ("row", _, Some(TableRow::Record(record))) => Typed::Record(record),
                _ => {
                    return Err(format!(
                        "the column {} is no part of its table",
                        column.name
                    ))
                }
            };
            match aliases.last_mut() {
                Some((last, parts)) if last == alias => parts.push((part.to_string(), ty)),
                _ => aliases.push((alias.to_string(), vec![(part.to_string(), ty)])),
            }
        }
        Ok(Shape {
            viewer,
            names: Names::Aliases(aliases),
        })
    }

    /// The closure that reads the key of a row of the operator `at` (D2): what
    /// a change of its rows is carried by.
    fn key(&self, at: OperatorId) -> Result<String, String> {
        let node = &self.query.operators[at];
        if node.key.is_empty() {
            return Err(format!(
                "the build inferred no key of the rows of the operator {at}, which a change \
                 of them is carried by"
            ));
        }
        let shape = self.shape(node)?;
        let mut printer = Printer::new(&shape);
        let parts = node
            .key
            .iter()
            .map(|name| {
                let path: Vec<String> = name.split('.').map(str::to_string).collect();
                Ok(format!("{}.clone()", printer.name(&path)?))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(printer.closure(&record_of(&parts)))
    }

    /// The method of each table: of each table of a type of this view, named
    /// after it, and of each table of each view it reads, named after the
    /// alias it reads the view under. Two methods of one name, a method named
    /// as one the circuit declares, and a name Rust reserves are refused.
    fn signatures(&self) -> Result<Vec<(Signature, Source<'a>)>, String> {
        let mut out = Vec::new();
        for table in &self.query.tables {
            if matches!(table.source, TableSource::View { .. }) {
                continue;
            }
            let typing = self.table(&table.name)?;
            out.push((
                table_signature(typing, &self.typing.types, self.options)?,
                Source::Own(table.name.as_str()),
            ));
        }
        for alias in self.follows()? {
            out.push((
                Signature {
                    name: format!("follow_{}", letter_case::to_snake_case(alias.to_string())),
                    generic: false,
                    params: vec![("position".to_string(), "u64".to_string())],
                },
                Source::Follow(alias),
            ));
        }
        for read in &self.reads {
            let inner = match &read.kind {
                ReadKind::Query(circuit) => circuit
                    .signatures()?
                    .into_iter()
                    .map(|(signature, _)| signature)
                    .collect(),
                ReadKind::Relations(unit) => vec![unit.signature(self.options)?],
            };
            for signature in inner {
                out.push((
                    Signature {
                        name: format!(
                            "{}_{}",
                            letter_case::to_snake_case(read.alias.to_string()),
                            signature.name
                        ),
                        ..signature.clone()
                    },
                    Source::Read {
                        alias: read.alias,
                        method: signature.name,
                    },
                ));
            }
        }
        let mut seen: BTreeSet<&str> = OWN_METHODS.iter().copied().collect();
        if self.query.page.is_some() {
            seen.insert(PAGE_METHOD);
        }
        for (signature, _) in &out {
            if language_words::RUST_KEYWORDS.contains(&signature.name.as_str()) {
                return Err(format!(
                    "a table is changed by the method '{}', a word Rust reserves",
                    signature.name
                ));
            }
            if !seen.insert(signature.name.as_str()) {
                return Err(format!(
                    "two tables, or a table and the circuit itself, are named by the one \
                     method '{}'",
                    signature.name
                ));
            }
        }
        Ok(out)
    }

    /// The scans of the table `name`.
    fn scans(&self, name: &str) -> Vec<OperatorId> {
        self.query
            .operators
            .iter()
            .enumerate()
            .filter(|(_, node)| matches!(&node.op, Operator::Scan { table, .. } if table == name))
            .map(|(at, _)| at)
            .collect()
    }

    /// What is read under `alias`.
    fn read(&self, alias: &str) -> Result<&ReadCircuit<'a>, String> {
        self.reads
            .iter()
            .find(|read| read.alias == alias)
            .ok_or_else(|| format!("nothing is read as '{alias}'"))
    }

    /// Who a viewer of the view is, as the operators over the relations are given
    /// it: the type its principal is of (`person` or `instance`, D6), or the kinds
    /// it is one of.
    fn viewer_is(&self) -> Result<String, String> {
        match &self.plan.viewer {
            Some(of @ (ViewerOf::Person | ViewerOf::Instance)) => {
                Ok(format!("\"{}\"", of.as_attr()))
            }
            Some(ViewerOf::Principal { .. }) => Ok("&Self::VIEWER_KINDS".to_string()),
            None => Err(format!("the view '{}' has no viewer", self.plan.view)),
        }
    }

    /// The document of relations the circuit, or a circuit of a view it reads,
    /// reads first: whose tuples' subject is of the type a viewer's identity
    /// is.
    fn identity(&self) -> Option<&RelationsUnit<'a>> {
        self.reads.iter().find_map(|read| match &read.kind {
            ReadKind::Relations(unit) => Some(unit),
            ReadKind::Query(circuit) => circuit.identity(),
        })
    }

    /// Each document of relations a filter reads with a position, once, in
    /// the order of the filters: the relations a host follows (D9).
    fn follows(&self) -> Result<Vec<&'a str>, String> {
        let mut out: Vec<&'a str> = Vec::new();
        for (_, visibility) in self.filters()? {
            let followed = match visibility {
                PlanVisibility::Relation {
                    relations,
                    at: Some(_),
                    ..
                } => relations.as_str(),
                _ => continue,
            };
            if !out.contains(&followed) {
                out.push(followed);
            }
        }
        Ok(out)
    }

    /// Whether the scan `scan` reads a table whose rows a view of the same
    /// viewer passes on (D3, D6).
    fn passes_on(&self, scan: OperatorId) -> Result<bool, String> {
        let Operator::Scan { table, .. } = &self.query.operators[scan].op else {
            return Err(format!("the operator {scan} is no scan"));
        };
        Ok(matches!(
            self.plan_table(table)?.visibility,
            PlanVisibility::PassedOn { .. }
        ))
    }

    /// The lines that give the change `call` gives of the rows of the view
    /// `read` to each scan of its tables, or to the filter of each where the
    /// view passes its viewer's rows on, which carry that viewer already; and
    /// the operators they give it to.
    fn read_rows(
        &self,
        read: &ReadCircuit<'a>,
        call: &str,
        lines: &mut Vec<String>,
    ) -> Result<Vec<OperatorId>, String> {
        let scans = self.scans_of_read(read.alias);
        if scans.is_empty() {
            lines.push(format!("{call};"));
            return Ok(Vec::new());
        }
        lines.push(format!("let inner = {call};"));
        let record = format!("Atom::record([{}::record_of_row(row)])", read.ty);
        let mut starts = Vec::new();
        for (n, &scan) in scans.iter().enumerate() {
            let inner = if n + 1 < scans.len() {
                "inner.clone()"
            } else {
                "inner"
            };
            if self.passes_on(scan)? {
                let f = self.filter_of(scan)?;
                lines.push(format!(
                    "let d{f} = vm::map({inner}, |row: &Atom| Some(Atom::record([row.part(0).clone(), {record}])), {}, &mut self.work);",
                    self.key(f)?
                ));
                starts.push(f);
            } else {
                lines.push(format!(
                    "let d{scan} = vm::map({inner}, |row: &Atom| Some(Atom::record([{record}])), {}, &mut self.work);",
                    self.key(scan)?
                ));
                starts.push(scan);
            }
        }
        Ok(starts)
    }

    /// The lines that give each filter that reads the relations under
    /// `alias` the change `call` gives of what they derive: each viewer kept is
    /// granted each object it now stands in the filter's relation to, and
    /// refused each it no longer does (D6); and the filters they give it to.
    /// Relations only a parameter's values are named under change no row.
    fn relation_changes(
        &self,
        alias: &str,
        unit: &RelationsUnit<'a>,
        call: &str,
        lines: &mut Vec<String>,
    ) -> Result<Vec<OperatorId>, String> {
        let viewer_is = self.viewer_is()?;
        let mut by_relation: BTreeMap<usize, Vec<OperatorId>> = BTreeMap::new();
        let mut rules = Vec::new();
        for (f, visibility) in self.filters()? {
            let (relation, object_type) = match visibility {
                PlanVisibility::Relation {
                    relations,
                    relation,
                    object_type,
                    ..
                } if relations == alias => (relation, object_type),
                _ => continue,
            };
            by_relation
                .entry(unit.place(object_type, relation)?)
                .or_default()
                .push(f);
            rules.extend(self.filter_rule(f, &f.to_string())?);
            rules.push(format!("let mut out{f} = vm::Changes::new();"));
        }
        if by_relation.is_empty() {
            lines.push(format!("{call};"));
            return Ok(Vec::new());
        }
        lines.push(format!("let changes = {call};"));
        lines.extend(rules);
        // Everyone is one viewer of the filters where its rows are kept once.
        // Where they are kept for each viewer, a change of everyone's reaches every
        // viewer kept, and one of a viewer's own takes nothing everyone may read
        // (docs/adr/0194, the amendment of 2026-12-27, A3).
        let field = &self.read(alias)?.field;
        let standing = if self.shares_everyones() {
            format!(
                "if let Some((viewer, stands)) = vm::viewer_of(&change, {viewer_is}, &self.viewers)"
            )
        } else {
            format!(
                "for (viewer, stands) in self.{field}.relations().standing(&change, {viewer_is}, &self.viewers, &mut self.work)"
            )
        };
        lines.push("for change in changes {".to_string());
        for (place, filters) in &by_relation {
            lines.push(format!("    if change.relation == {place} {{"));
            lines.push(format!("        {standing} {{"));
            for f in filters {
                lines.push("            if stands {".to_string());
                lines.push(format!(
                    "                self.op{f}.grant(change.object.clone(), viewer.clone(), &rule{f}, &mut out{f}, &mut self.work);"
                ));
                lines.push("            } else {".to_string());
                lines.push(format!(
                    "                self.op{f}.revoke(&change.object, &viewer, &rule{f}, &mut out{f}, &mut self.work);"
                ));
                lines.push("            }".to_string());
            }
            lines.push("        }".to_string());
            lines.push("    }".to_string());
        }
        lines.push("}".to_string());
        let mut starts: Vec<OperatorId> = by_relation.into_values().flatten().collect();
        starts.sort_unstable();
        for f in &starts {
            lines.push(format!("let d{f} = out{f}.into_updates(&mut self.work);"));
        }
        Ok(starts)
    }

    /// The lines of `keep`, where `keep`, or of `release`: the viewer is
    /// granted, or refused, the rows of each public table, of each object it
    /// stands in a filter's relation to, and of each view of the same viewer
    /// read (D6, D9); and the operators they give a change to.
    fn keep_lines(&self, keep: bool, lines: &mut Vec<String>) -> Result<Vec<OperatorId>, String> {
        let viewer_is = self.viewer_is()?;
        lines.push(
            if keep {
                "if !self.viewers.insert(viewer.clone()) {"
            } else {
                "if !self.viewers.remove(viewer) {"
            }
            .to_string(),
        );
        lines.push("    return vm::Updates::new();".to_string());
        lines.push("}".to_string());
        let mut starts = Vec::new();
        for (f, visibility) in self.filters()? {
            let object = match visibility {
                PlanVisibility::PassedOn { .. } => continue,
                // Everyone's rows, kept once, are there already.
                PlanVisibility::Public if self.shares_everyones() => continue,
                PlanVisibility::Public => None,
                PlanVisibility::Relation {
                    relations,
                    relation,
                    object_type,
                    ..
                } => {
                    let read = self.read(relations)?;
                    let ReadKind::Relations(unit) = &read.kind else {
                        return Err(format!(
                            "the filter {f} reads '{relations}', which is no document of \
                             relations"
                        ));
                    };
                    Some((read.field.as_str(), unit.place(object_type, relation)?))
                }
            };
            lines.extend(self.filter_rule(f, &f.to_string())?);
            lines.push(format!("let mut out{f} = vm::Changes::new();"));
            let (grant, refuse) = (
                format!("self.op{f}.grant({{}}, viewer.clone(), &rule{f}, &mut out{f}, &mut self.work);"),
                format!("self.op{f}.revoke({{}}, viewer, &rule{f}, &mut out{f}, &mut self.work);"),
            );
            let each = |object: &str| {
                if keep {
                    grant.replace("{}", object)
                } else {
                    refuse.replace("{}", &format!("&{object}"))
                }
            };
            match object {
                None => lines.push(each("Atom::Absent")),
                Some((field, place)) => {
                    let viewer = if keep { "&viewer" } else { "viewer" };
                    let objects = if self.shares_everyones() {
                        "own_objects"
                    } else {
                        "objects"
                    };
                    lines.push(format!(
                        "for object in self.{field}.relations().{objects}({place}, &vm::principal({viewer_is}, {viewer}), &mut self.work) {{"
                    ));
                    lines.push(format!("    {}", each("object")));
                    lines.push("}".to_string());
                }
            }
            lines.push(format!("let d{f} = out{f}.into_updates(&mut self.work);"));
            starts.push(f);
        }
        for read in &self.reads {
            let ReadKind::Query(circuit) = &read.kind else {
                continue;
            };
            if !circuit.lifted() {
                continue;
            }
            let call = if keep {
                format!("self.{}.keep(viewer.clone())", read.field)
            } else {
                format!("self.{}.release(viewer)", read.field)
            };
            starts.extend(self.read_rows(read, &call, lines)?);
        }
        starts.sort_unstable();
        Ok(starts)
    }

    /// The scans of the tables of the view read under `alias`.
    fn scans_of_read(&self, alias: &str) -> Vec<OperatorId> {
        let mut scans = Vec::new();
        for table in &self.query.tables {
            if matches!(&table.source, TableSource::View { view, .. } if view == alias) {
                scans.extend(self.scans(&table.name));
            }
        }
        scans.sort_unstable();
        scans
    }

    /// The method of a table: its first lines give the change of each scan
    /// of the table, and the rest carry them through the circuit.
    fn method(
        &self,
        signature: &Signature,
        source: &Source<'a>,
        converters: &mut Converters<'_>,
    ) -> Result<Method, String> {
        let mut lines = Vec::new();
        let mut params = signature.params.clone();
        let (scans, doc) = match source {
            Source::Own(name) => {
                let typing = self.table(name)?;
                let types = &self.typing.types;
                let scans = self.scans(name);
                let doc = match &typing.row {
                    Some(_) => format!(
                        "The change of the table '{name}' under one key, its row before and \
                         after, absent where the key held none; gives the change of the \
                         first rows of the view."
                    ),
                    None => format!(
                        "The change of the table '{name}' at one key, whether the key was \
                         there and whether it is; gives the change of the first rows of the \
                         view."
                    ),
                };
                if scans.is_empty() {
                    // A table the query never reads changes nothing.
                    for (param, _) in &mut params {
                        *param = format!("_{param}");
                    }
                } else {
                    let key = typing
                        .key
                        .as_ref()
                        .ok_or_else(|| format!("the table '{name}' has no key"))?;
                    let key_atom =
                        converters.atom_expr(key, types, Place::Ref("key".to_string()), 0)?;
                    let (old, new) = match &typing.row {
                        Some(TableRow::Value(value)) => {
                            let value_type = rust_scope_type(value, types, self.options)?;
                            let value_atom = converters.atom_expr(
                                value,
                                types,
                                Place::Ref("value".to_string()),
                                0,
                            )?;
                            lines.push(format!("let key = {key_atom};"));
                            lines.push(format!(
                                "let entry = |value: &{value_type}| Atom::record([Atom::record([key.clone(), {value_atom}])]);"
                            ));
                            ("old.map(entry)", "new.map(entry)")
                        }
                        _ => {
                            lines.push(format!(
                                "let row = Atom::record([Atom::record([{key_atom}])]);"
                            ));
                            ("was.then(|| row.clone())", "is.then(|| row.clone())")
                        }
                    };
                    for &scan in &scans {
                        lines.push(format!(
                            "let d{scan} = vm::scan({old}, {new}, {});",
                            self.key(scan)?
                        ));
                    }
                }
                (scans, doc)
            }
            Source::Read { alias, method } => {
                let read = self.read(alias)?;
                let call = format!("self.{}.{method}({})", read.field, signature.arguments());
                match &read.kind {
                    ReadKind::Query(circuit) => {
                        let doc = format!(
                            "The change of a table of the view '{}', read as '{alias}', \
                             through its method '{method}'; gives the change of the first rows \
                             of this view.",
                            circuit.plan.view
                        );
                        (self.read_rows(read, &call, &mut lines)?, doc)
                    }
                    ReadKind::Relations(unit) => {
                        let doc = format!(
                            "The change of the tuples of the document of relations '{}', read \
                             as '{alias}', through its method '{method}': each viewer kept is \
                             given the rows of each object it now stands in a relation to, and \
                             refused those of each object it no longer does; gives the change \
                             of the first rows of this view.",
                            unit.view
                        );
                        (self.relation_changes(alias, unit, &call, &mut lines)?, doc)
                    }
                }
            }
            Source::Follow(alias) => {
                let mut starts = Vec::new();
                for (f, visibility) in self.filters()? {
                    let PlanVisibility::Relation {
                        relations,
                        at: Some(_),
                        ..
                    } = visibility
                    else {
                        continue;
                    };
                    if relations != alias {
                        continue;
                    }
                    lines.extend(self.filter_rule(f, &f.to_string())?);
                    lines.push(format!("let mut out{f} = vm::Changes::new();"));
                    lines.push(format!(
                        "self.op{f}.follow(position, &rule{f}, &mut out{f}, &mut self.work);"
                    ));
                    lines.push(format!("let d{f} = out{f}.into_updates(&mut self.work);"));
                    starts.push(f);
                }
                let doc = format!(
                    "The relations read as '{alias}' are followed to `position` (D9): each \
                     viewer is given the rows written under a position the move reaches and \
                     refused those it leaves; gives the change of the first rows of the view."
                );
                (starts, doc)
            }
            Source::Keep => (self.keep_lines(true, &mut lines)?, KEEP_DOC.to_string()),
            Source::Release => (self.keep_lines(false, &mut lines)?, RELEASE_DOC.to_string()),
        };
        let last = self.propagate(&scans, &mut lines)?;
        // The change the last line binds is returned as that line's value.
        let binding = format!("let {last} = ");
        match lines.last().and_then(|line| line.strip_prefix(&binding)) {
            Some(value) if !value.ends_with('{') => {
                let value = value.trim_end_matches(';').to_string();
                lines.pop();
                lines.push(value);
            }
            _ => lines.push(last),
        }
        Ok(Method {
            doc,
            name: signature.name.clone(),
            generic: signature.generic,
            returns: "vm::Updates".to_string(),
            params: params
                .iter()
                .map(|(name, ty)| format!("{name}: {ty}"))
                .collect::<Vec<_>>()
                .join(", "),
            lines,
        })
    }

    /// Whether the record the nest `name` of the result is held in declares
    /// its rows before its total.
    fn rows_first(&self, name: &str) -> Result<bool, String> {
        let result = self.result()?;
        let held = result
            .fields
            .iter()
            .find(|(field, _)| field == name)
            .and_then(|(_, ty)| match ty {
                ValueType::Record { alias } => result.scope.records.get(alias),
                _ => None,
            })
            .ok_or_else(|| format!("the nest '{name}' is held in no record of the result"))?;
        Ok(held
            .fields
            .first()
            .is_some_and(|(field, _)| field == "rows"))
    }

    /// The lines that carry the changes of the scans `starts` through every
    /// operator they reach, in the order of the plan, each an operator of the
    /// runtime; the last gives the change of the first rows, which the method
    /// returns.
    fn propagate(&self, starts: &[OperatorId], lines: &mut Vec<String>) -> Result<String, String> {
        let operators = &self.query.operators;
        let mut affected = vec![false; operators.len()];
        let mut flow = Flow {
            holder: (0..operators.len()).collect(),
            uses: BTreeMap::new(),
        };
        for &start in starts {
            affected[start] = true;
        }
        for (at, node) in operators.iter().enumerate() {
            if affected[at] || !node.op.inputs().iter().any(|input| affected[*input]) {
                continue;
            }
            affected[at] = true;
            // A filter of a view with no viewer passes every row (D6), and an
            // order is the cut's to keep: each hands its input's change on.
            if let Operator::Filter { input, .. } | Operator::Order { input, .. } = &node.op {
                if self.hands_on(at) {
                    flow.holder[at] = flow.holder[*input];
                }
            }
        }
        for (at, node) in operators.iter().enumerate() {
            if !affected[at] || starts.contains(&at) || self.hands_on(at) {
                continue;
            }
            for input in node.op.inputs() {
                if affected[input] {
                    *flow.uses.entry(flow.holder[input]).or_default() += 1;
                }
            }
        }
        let output = self.query.output;
        if affected[output] {
            *flow.uses.entry(flow.holder[output]).or_default() += 1;
        }
        for (at, node) in operators.iter().enumerate() {
            if !affected[at] || starts.contains(&at) {
                continue;
            }
            match &node.op {
                Operator::Scan { .. } => {}
                Operator::Order { .. } if self.hands_on(at) => {}
                Operator::Order { input, by } => {
                    lines.push(self.kept_in_order(at, by, &flow.take(*input))?);
                }
                Operator::Filter { .. } if self.hands_on(at) => {}
                // D6: the rows of the table go to the viewers kept that may
                // read them, each carrying its viewer.
                Operator::Filter { input, .. } => {
                    lines.push(format!("let d{at} = {{"));
                    for line in self.filter_rule(at, "")? {
                        lines.push(format!("    {line}"));
                    }
                    lines.push("    let mut out = vm::Changes::new();".to_string());
                    lines.push(format!(
                        "    self.op{at}.rows({}, &rule, &mut out, &mut self.work);",
                        flow.take(*input)
                    ));
                    lines.push("    out.into_updates(&mut self.work)".to_string());
                    lines.push("};".to_string());
                }
                Operator::Where { input, cond } => {
                    let shape = self.shape(node)?;
                    let mut printer = Printer::new(&shape);
                    let truth = printer.truth(&cond.tree, false)?;
                    lines.push(format!(
                        "let d{at} = vm::map({}, |row: &Atom| if {truth} {{ Some(row.clone()) }} else {{ None }}, {}, &mut self.work);",
                        flow.take(*input),
                        self.key(at)?
                    ));
                }
                Operator::Select { input, fields } => {
                    let shape = self.shape(&operators[*input])?;
                    let mut printer = Printer::new(&shape);
                    let record =
                        printer.lifted_record(fields.iter().map(|field| &field.expr.tree))?;
                    lines.push(format!(
                        "let d{at} = vm::map({}, {}, {}, &mut self.work);",
                        flow.take(*input),
                        printer.closure(&format!("Some({record})")),
                        self.key(at)?
                    ));
                }
                Operator::Join {
                    left,
                    right,
                    on,
                    on_viewers,
                    ..
                } => {
                    let joined = self.shape(node)?;
                    let left_shape = self.shape(&operators[*left])?;
                    let right_shape = self.shape(&operators[*right])?;
                    if *on_viewers != (left_shape.viewer && right_shape.viewer) {
                        return Err(format!(
                            "the join {at} joins on equal viewers where its sides do not both \
                             carry one, or not where they do (D6)"
                        ));
                    }
                    let pairs = equated(&on.tree, &joined, left_shape.aliases());
                    let (left_on, right_on) = if pairs.is_empty() && !*on_viewers {
                        let none = "|_row: &Atom| Atom::Absent".to_string();
                        (none.clone(), none)
                    } else {
                        let mut lp = Printer::new(&left_shape);
                        let mut rp = Printer::new(&right_shape);
                        let mut lparts = Vec::new();
                        let mut rparts = Vec::new();
                        // A lifted join meets the rows of one viewer alone:
                        // each side is indexed by its viewer first (D6), or last
                        // where everyone's rows meet each viewer's, which then
                        // stand together under the values the condition equates.
                        let viewer_first = *on_viewers && !self.shares_everyones();
                        if viewer_first {
                            lparts.push(lp.viewer());
                            rparts.push(rp.viewer());
                        }
                        for (l, r) in &pairs {
                            lparts.push(format!("{}.clone()", lp.name(l)?));
                            rparts.push(format!("{}.clone()", rp.name(r)?));
                        }
                        if *on_viewers && !viewer_first {
                            lparts.push(lp.viewer());
                            rparts.push(rp.viewer());
                        }
                        (
                            lp.closure(&record_of(&lparts)),
                            rp.closure(&record_of(&rparts)),
                        )
                    };
                    let mut onp = Printer::new(&joined);
                    let on_truth = onp.truth(&on.tree, false)?;
                    lines.push(format!("let d{at} = {{"));
                    lines.push(format!("    let left_on = {left_on};"));
                    lines.push(format!("    let right_on = {right_on};"));
                    lines.push(format!("    let on = {};", onp.closure(&on_truth)));
                    lines.push(format!("    let key = {};", self.key(at)?));
                    lines.push(
                        "    let rule = vm::JoinRule { left_on: &left_on, right_on: &right_on, on: &on, key: &key };"
                            .to_string(),
                    );
                    lines.push("    let mut out = vm::Changes::new();".to_string());
                    // The left side's change meets the right side as it was,
                    // and the right side's the left as it is: DBSP's delta of
                    // a join, each pair once.
                    if affected[*left] {
                        lines.push(format!(
                            "    self.op{at}.left({}, &rule, &mut out, &mut self.work);",
                            flow.take(*left)
                        ));
                    }
                    if affected[*right] {
                        lines.push(format!(
                            "    self.op{at}.right({}, &rule, &mut out, &mut self.work);",
                            flow.take(*right)
                        ));
                    }
                    lines.push("    out.into_updates(&mut self.work)".to_string());
                    lines.push("};".to_string());
                }
                Operator::Group { input, by, outputs } => {
                    let shape = self.shape(&operators[*input])?;
                    let mut by_printer = Printer::new(&shape);
                    let by_record = by_printer.lifted_record(by.iter().map(|by| &by.tree))?;
                    lines.push(format!("let d{at} = {{"));
                    lines.push(format!("    let by = {};", by_printer.closure(&by_record)));
                    let mut aggregates = Vec::with_capacity(outputs.len() + 1);
                    // A group of a lifted plan is one viewer's, and its row
                    // carries that viewer first (D6).
                    if shape.viewer {
                        lines
                            .push("    let viewer = |row: &Atom| row.part(0).clone();".to_string());
                        aggregates.push("vm::Aggregate::Field(&viewer)".to_string());
                    }
                    for (k, output) in outputs.iter().enumerate() {
                        match output {
                            PlanAggregate::Field(field)
                            | PlanAggregate::Min(field)
                            | PlanAggregate::Max(field) => {
                                let mut printer = Printer::new(&shape);
                                let value = printer.atom(&field.expr.tree)?;
                                lines.push(format!(
                                    "    let value{k} = {};",
                                    printer.closure(&value)
                                ));
                                let which = match output {
                                    PlanAggregate::Field(_) => "Field",
                                    PlanAggregate::Min(_) => "Min",
                                    _ => "Max",
                                };
                                aggregates.push(format!("vm::Aggregate::{which}(&value{k})"));
                            }
                            PlanAggregate::Count { .. } => {
                                aggregates.push("vm::Aggregate::Count".to_string());
                            }
                            PlanAggregate::Sum(sum) => {
                                let mut printer = Printer::new(&shape);
                                let value = printer.atom(&sum.expr.tree)?;
                                lines.push(format!(
                                    "    let value{k} = {};",
                                    printer.closure(&value)
                                ));
                                let of = match sum.accumulator {
                                    Accumulator::Floating { format, .. } => format!(
                                        "Floating(vm::Format::Binary{})",
                                        if format == 32 { 32 } else { 64 }
                                    ),
                                    Accumulator::Integer { .. } => "Integer".to_string(),
                                    Accumulator::Decimal { scale, .. } => {
                                        format!("Decimal({scale})")
                                    }
                                };
                                aggregates.push(format!(
                                    "vm::Aggregate::Sum {{ value: &value{k}, of: vm::Summed::{of} }}"
                                ));
                            }
                            PlanAggregate::Nest(nest) => {
                                let mut place_printer = Printer::new(&shape);
                                let place = place_printer.order(&nest.order)?;
                                lines.push(format!(
                                    "    let place{k} = {};",
                                    place_printer.closure(&place)
                                ));
                                // A nest's row is a record of its fields in the
                                // order its schema declares them.
                                let declared = record_in(&self.typing.types, &nest.record)?;
                                let exprs: Vec<&Expr> = declared
                                    .fields
                                    .iter()
                                    .filter_map(|(name, _)| {
                                        nest.fields
                                            .iter()
                                            .find(|field| field.name == *name)
                                            .map(|field| &field.expr.tree)
                                    })
                                    .collect();
                                let mut row_printer = Printer::new(&shape);
                                let row = row_printer.record(exprs)?;
                                lines.push(format!(
                                    "    let nested{k} = {};",
                                    row_printer.closure(&row)
                                ));
                                aggregates.push(format!(
                                    "vm::Aggregate::Nest {{ place: &place{k}, row: &nested{k}, bound: {}, rows_first: {} }}",
                                    nest.bound.max,
                                    self.rows_first(&nest.name)?
                                ));
                            }
                        }
                    }
                    lines.push(format!("    let outputs = [{}];", aggregates.join(", ")));
                    lines.push(format!(
                        "    self.op{at}.apply({}, by, &outputs, {}, &mut self.work)",
                        flow.take(*input),
                        self.key(at)?
                    ));
                    lines.push("};".to_string());
                }
                Operator::Cut { input, .. } => {
                    let Operator::Order { by, .. } = &operators[*input].op else {
                        return Err(format!("the cut {at} is of no order"));
                    };
                    lines.push(self.kept_in_order(at, by, &flow.take(*input))?);
                }
            }
        }
        Ok(if affected[output] {
            flow.take(output)
        } else {
            "vm::Updates::new()".to_string()
        })
    }

    /// The keys of the order `by` an arrangement keeps its rows in, each the
    /// column of a row that holds it (docs/adr/0194, D5).
    fn order_keys(&self, node: &PlanNode, by: &[PlanOrderKey]) -> Result<String, String> {
        let mut keys = Vec::with_capacity(by.len());
        for key in by {
            let at = self.place_of(node, column_of(key)?)?;
            keys.push(format!(
                "vm::OrderKey {{ column: {at}, descending: {}, absent_first: {} }}",
                key.descending, key.absent_first
            ));
        }
        Ok(format!("&[{}]", keys.join(", ")))
    }

    /// The place of the column `column` in a row `node` gives.
    fn place_of(&self, node: &PlanNode, column: &str) -> Result<usize, String> {
        let (at, _) = self.shape(node)?.resolve(&[column.to_string()])?;
        let [at] = at[..] else {
            return Err(format!(
                "the column '{column}' of an arrangement is a part of a column"
            ));
        };
        Ok(at)
    }

    /// The line that gives the change `input` to the operator `at`, which keeps
    /// its rows in the order `by`: a cut, which is given their places, or an
    /// arrangement, which holds the keys of its order.
    fn kept_in_order(
        &self,
        at: OperatorId,
        by: &[PlanOrderKey],
        input: &str,
    ) -> Result<String, String> {
        if self.arranged(at) && self.search()?.is_some() {
            return Ok(format!(
                "let d{at} = self.op{at}.apply({input}, &mut self.work);"
            ));
        }
        if self.arranged(at) {
            return Ok(format!(
                "let d{at} = self.op{at}.apply({input}, {}, &mut self.work);",
                self.key(at)?
            ));
        }
        let shape = self.shape(&self.query.operators[at])?;
        let mut printer = Printer::new(&shape);
        let order = printer.order(by)?;
        Ok(format!(
            "let d{at} = self.op{at}.apply({input}, {}, {}, &mut self.work);",
            printer.closure(&order),
            self.key(at)?
        ))
    }

    /// The fields of the circuit: the state of each join, group and cut, by
    /// the operator it is, the circuit of each view it reads, and its work.
    fn fields(&self) -> Result<Vec<Field>, String> {
        let mut fields = Vec::new();
        for (at, node) in self.query.operators.iter().enumerate() {
            let (ty, init) = match &node.op {
                Operator::Join {
                    right,
                    kind,
                    on_viewers,
                    ..
                } if *on_viewers && self.shares_everyones() => {
                    if matches!(kind, ViewJoinKind::Left) {
                        return Err(format!(
                            "the left join {at} is of a plan that keeps everyone's rows once \
                             (docs/adr/0194, the amendment of 2026-12-27, A3)"
                        ));
                    }
                    let aliases = self.shape(&self.query.operators[*right])?.aliases();
                    ("vm::Join", format!("vm::Join::shared({aliases})"))
                }
                Operator::Join {
                    right,
                    kind,
                    on_viewers,
                    ..
                } => (
                    "vm::Join",
                    format!(
                        "vm::Join::{}({}, {})",
                        if *on_viewers { "lifted" } else { "new" },
                        matches!(kind, ViewJoinKind::Left),
                        self.shape(&self.query.operators[*right])?.aliases()
                    ),
                ),
                Operator::Group { .. } => ("vm::Group", "vm::Group::new()".to_string()),
                Operator::Cut { bound, .. } if node.carries_viewer => {
                    ("vm::Cuts", format!("vm::Cuts::new({})", bound.max))
                }
                Operator::Cut { bound, .. } => ("vm::Cut", format!("vm::Cut::new({})", bound.max)),
                // Without parameters its value is its first page, whose change
                // it gives; with them, or where that page is a merge of
                // everyone's rows, it gives the change of its rows
                // (docs/adr/0194, D4).
                Operator::Order { by, .. } if self.arranged(at) => {
                    let keys = self.order_keys(node, by)?;
                    if let Some(search) = self.search()? {
                        let object = self.place_of(node, search.carried)?;
                        fields.push(Field {
                            name: format!("op{at}"),
                            ty: "vm::Searched".to_string(),
                            init: format!("vm::Searched::new({keys}, {object})"),
                        });
                        continue;
                    }
                    let fixed = self.query.page.as_ref().map_or(0, |page| page.fixed);
                    let first = if self.query.parameters.is_empty() && !self.shares_everyones() {
                        self.query.result.bound.max.to_string()
                    } else {
                        "usize::MAX".to_string()
                    };
                    (
                        "vm::Arrangement",
                        format!("vm::Arrangement::new({keys}, {fixed}, {first})"),
                    )
                }
                // The filter of a table of a view of the same viewer holds
                // nothing: the rows it passes on are that view's (D3).
                Operator::Filter { table, .. }
                    if node.carries_viewer
                        && !matches!(
                            self.plan_table(table)?.visibility,
                            PlanVisibility::PassedOn { .. }
                        ) =>
                {
                    let public =
                        matches!(self.plan_table(table)?.visibility, PlanVisibility::Public);
                    let init = if public && self.shares_everyones() {
                        "vm::Filter::of_everyone()"
                    } else {
                        "vm::Filter::new()"
                    };
                    ("vm::Filter", init.to_string())
                }
                _ => continue,
            };
            fields.push(Field {
                name: format!("op{at}"),
                ty: ty.to_string(),
                init,
            });
        }
        for read in &self.reads {
            fields.push(Field {
                name: read.field.clone(),
                ty: read.ty.clone(),
                init: format!("{}::new()", read.ty),
            });
        }
        if self.lifted() {
            fields.push(Field {
                name: "viewers".to_string(),
                ty: "vm::KeptViewers".to_string(),
                init: "vm::KeptViewers::new()".to_string(),
            });
        }
        fields.push(Field {
            name: "work".to_string(),
            ty: "vm::ViewWork".to_string(),
            init: "vm::ViewWork::default()".to_string(),
        });
        Ok(fields)
    }

    /// The page of the arrangement the expression `asked` asks: where everyone's rows
    /// are kept once, of those and the viewer's, and of neither to a viewer that is
    /// not kept. Of a view searched by the members of an object, those that have the
    /// ones of `members`.
    fn shown(&self, asked: &str, search: Option<&Search<'_>>) -> String {
        let output = self.query.output;
        let (of_members, none) = match search {
            Some(search) => (format!(", &members, {}", search.examines), "Found"),
            None => (String::new(), "Shown"),
        };
        if self.shares_everyones() {
            format!(
                "if self.viewers.contains(viewer) {{ self.op{output}.read(&{asked}.and_everyones(){of_members}) }} else {{ vm::{none}::none() }}"
            )
        } else {
            format!("self.op{output}.read(&{asked}{of_members})")
        }
    }

    /// The atom of the value a read supplies of `parameter`.
    fn param_atom(
        &self,
        parameter: &PlanParameter,
        converters: &mut Converters<'_>,
    ) -> Result<String, String> {
        let place = Place::Value(format!(
            "params.{}",
            event_schema_field_ident(&parameter.name, Language::Rust)
        ));
        converters.atom_expr(self.param_type(parameter)?, &self.typing.types, place, 0)
    }

    /// The lookup that fixes the column `name` of the result, the projection
    /// `projection` giving it the lookup's own column (docs/adr/0194, D2).
    fn fixing(&self, name: &str, projection: OperatorId) -> Option<&'a PlanParameter> {
        let field = match &self.query.operators[projection].op {
            Operator::Select { fields, .. } => fields.iter().find(|field| field.name == name),
            Operator::Group { outputs, .. } => outputs.iter().find_map(|output| match output {
                PlanAggregate::Field(field) if field.name == name => Some(field),
                _ => None,
            }),
            _ => None,
        }?;
        self.query.parameters.iter().find(|parameter| {
            matches!(parameter.role, ParameterRole::Lookup { .. })
                && parameter.column.tree == field.expr.tree
        })
    }

    /// The read of the page `page` of the rows `projection` gives, kept in the
    /// order `by` (docs/adr/0194, D4 and D5): a row of them is read by `shape`,
    /// and its record converted by `row_converter`.
    fn page(
        &self,
        page: &PlanPage,
        projection: OperatorId,
        by: &[PlanOrderKey],
        shape: &Shape<'a>,
        row_converter: &str,
        converters: &mut Converters<'_>,
    ) -> Result<PageRead, String> {
        let types = &self.typing.types;
        let (fixed, seek_key) = by.split_at_checked(page.fixed).ok_or_else(|| {
            format!(
                "a binding of the view '{}' fixes more keys than its order has",
                self.plan.view
            )
        })?;
        let mut binding = Vec::with_capacity(fixed.len());
        for key in fixed {
            let column = column_of(key)?;
            let atom = if column == VIEWER {
                "viewer.clone()".to_string()
            } else {
                let parameter = self.carried_by(column).ok_or_else(|| {
                    format!("the key '{column}' a binding fixes is the column of no lookup")
                })?;
                self.param_atom(parameter, converters)?
            };
            binding.push(term_of(key, &atom));
        }
        let bound = self.query.result.bound.max;
        let mut lines = vec![
            format!("let limit = usize::try_from(limit).unwrap_or(usize::MAX).min({bound});"),
            format!(
                "let asked = vm::Asked::first([{}], limit);",
                binding.join(", ")
            ),
        ];
        for parameter in &self.query.parameters {
            let ParameterRole::Seek { op, seek } = &parameter.role else {
                continue;
            };
            let mut before = Vec::new();
            let mut bounded = None;
            for key in seek_key {
                let column = column_of(key)?;
                if column == seek {
                    bounded = Some(key);
                    break;
                }
                let lookup = self.fixing(column, projection).ok_or_else(|| {
                    format!(
                        "the column '{column}' stands before the seek column '{seek}' in the \
                         order, and no lookup fixes it (docs/adr/0194, D2)"
                    )
                })?;
                before.push(term_of(key, &self.param_atom(lookup, converters)?));
            }
            let key = bounded
                .ok_or_else(|| format!("the seek column '{seek}' is no key of the order"))?;
            let op = match op {
                SeekOp::Lt => "Lt",
                SeekOp::Le => "Le",
                SeekOp::Gt => "Gt",
                SeekOp::Ge => "Ge",
            };
            lines.push(format!(
                "let asked = asked.seek(vm::SeekOp::{op}, [{}], {});",
                before.join(", "),
                term_of(key, &self.param_atom(parameter, converters)?)
            ));
        }
        for parameter in &self.query.parameters {
            let Some(visible) = &parameter.visible else {
                continue;
            };
            let read = self.read(&visible.relations)?;
            let ReadKind::Relations(unit) = &read.kind else {
                return Err(format!(
                    "the parameter '{}' is named under '{}', which is no document of relations",
                    parameter.name, visible.relations
                ));
            };
            lines.push(format!(
                "let named = self.{}.relations().names({}, &{}, &vm::principal({}, viewer), work);",
                read.field,
                unit.place(&visible.object_type, &visible.relation)?,
                self.param_atom(parameter, converters)?,
                self.viewer_is()?,
            ));
            lines.push("let asked = asked.where_named(named);".to_string());
        }
        let after = record_in(types, &page.after)?;
        let record = record_in(types, &page.record)?;
        let mut terms = Vec::with_capacity(seek_key.len());
        for key in seek_key {
            let column = column_of(key)?;
            let (_, ty) = after
                .fields
                .iter()
                .find(|(name, _)| name == column)
                .ok_or_else(|| format!("the record '{}' declares no '{column}'", after.name))?;
            let place = Place::Value(format!(
                "after.{}",
                event_schema_field_ident(column, Language::Rust)
            ));
            let atom = converters.atom_expr(ty, &after.scope, place, 0)?;
            terms.push(term_of(key, &atom));
        }
        lines.push("let asked = match after {".to_string());
        lines.push(format!(
            "    Some(after) => asked.after([{}]),",
            terms.join(", ")
        ));
        lines.push("    None => asked,".to_string());
        lines.push("};".to_string());
        let search = self.search()?;
        if let Some(search) = &search {
            lines.push(format!(
                "let members = {};",
                self.param_atom(search.parameter, converters)?
            ));
        }
        lines.push(format!(
            "let shown = {};",
            self.shown("asked", search.as_ref())
        ));
        let mut printer = Printer::new(shape);
        let parts = after
            .fields
            .iter()
            .map(|(name, _)| {
                Ok(format!(
                    "{}.clone()",
                    printer.name(std::slice::from_ref(name))?
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let next = printer.closure(&format!(
            "{}(&{})",
            converters.of_atom(after)?,
            record_of(&parts)
        ));
        let rest = if search.is_some() {
            format!("next: shown.next.map({next})")
        } else {
            format!("total: vm::count(shown.total), next: shown.next().map({next})")
        };
        lines.push(format!(
            "let page = {} {{ rows: vm::list_in(shown.rows.iter().copied(), |row| {row_converter}(&Self::record_of_row(row))), {rest} }};",
            rust_payload_path(record, self.options)
        ));
        lines.push("*work = work.plus(shown.work);".to_string());
        lines.push("page".to_string());

        let mut params = Vec::with_capacity(self.typing.params.len());
        let mut generic = false;
        for (name, ty) in &self.typing.params {
            generic |= holds_storage(ty, types);
            let ident = event_schema_field_ident(name, Language::Rust);
            if language_words::RUST_KEYWORDS.contains(&ident.as_str()) {
                return Err(format!(
                    "the parameter '{name}' is read as the field '{ident}', a word Rust reserves"
                ));
            }
            if let Some(other) = params
                .iter()
                .find(|other: &&ParamField| other.ident == ident)
            {
                return Err(format!(
                    "the parameters '{}' and '{name}' are one field '{ident}' on Rust",
                    other.name
                ));
            }
            params.push(ParamField {
                name: name.clone(),
                ident,
                ty: rust_scope_type(ty, types, self.options)?,
            });
        }
        Ok(PageRead {
            params,
            generic,
            record: rust_record_type(record, self.options),
            after: rust_record_type(after, self.options),
            examines: search.map(|search| search.examines),
            lines,
        })
    }

    /// Put in `ctx` what the template prints the unit from, and declare in
    /// `converters` the converters it names.
    fn fill(
        &self,
        ctx: &mut serde_json::Map<String, serde_json::Value>,
        converters: &mut Converters<'_>,
    ) -> Result<(), String> {
        let output = self.query.output;
        let kept = &self.query.operators[output];
        let bound = match &kept.op {
            Operator::Cut { bound, .. } => bound,
            Operator::Order { .. } if self.arranged(output) => &self.query.result.bound,
            _ => return Err("the plan's output is not the cut of its order".to_string()),
        };
        let result = self.result()?;
        let shape = self.shape(kept)?;
        let Names::Columns(columns) = &shape.names else {
            return Err(
                "the rows of its result are the rows of its tables, and a result is a \
                 projection of them by a select or a group"
                    .to_string(),
            );
        };
        // The result's record, its fields in the order its schema declares
        // them, of the columns of a row of the cut, after its viewer where it
        // carries one.
        let parts: Vec<String> = result
            .fields
            .iter()
            .map(|(name, _)| {
                columns
                    .iter()
                    .position(|(column, _)| column == name)
                    .map_or_else(
                        || "Atom::Absent".to_string(),
                        |at| format!("row.part({}).clone()", at + shape.offset()),
                    )
            })
            .collect();
        let reads_row = parts.iter().any(|part| part.starts_with("row."));
        let result_of_atom = converters.of_atom(result)?;
        let mut methods = Vec::new();
        for (signature, source) in self.signatures()? {
            methods.push(self.method(&signature, &source, converters)?);
        }
        if self.lifted() {
            // D9: the viewers the circuit computes for, each kept and let go
            // by its machine, and the atom of a viewer's identity.
            for (name, ty, source) in [
                ("keep", "Atom", Source::Keep),
                ("release", "&Atom", Source::Release),
            ] {
                let signature = Signature {
                    name: name.to_string(),
                    generic: false,
                    params: vec![("viewer".to_string(), ty.to_string())],
                };
                methods.push(self.method(&signature, &source, converters)?);
            }
            let unit = self.identity().ok_or_else(|| {
                format!(
                    "the view '{}' has a viewer and reads no document of relations, whose \
                     tuples' subject is of the type a viewer's identity is",
                    self.plan.view
                )
            })?;
            let identity = unit.identity()?;
            let types = &unit.typing.types;
            // A text and bytes are lent: the storage that would hold one is the
            // machine's, and the circuit has none.
            let kinds = match &self.plan.viewer {
                Some(ViewerOf::Principal { kinds }) => Some(kinds),
                Some(ViewerOf::Person | ViewerOf::Instance) | None => None,
            };
            // The identity is the viewer itself, or a part of it beside its kind.
            let id = if kinds.is_some() {
                "viewer.id"
            } else {
                "viewer"
            };
            let (identity_type, identity_atom) = match identity {
                ValueType::Text { .. } | ValueType::Regexp { .. } => {
                    ("str".to_string(), format!("Atom::text({id})"))
                }
                ValueType::Bytes { .. } => ("[u8]".to_string(), format!("Atom::bytes({id})")),
                other => (
                    rust_scope_type(other, types, self.options)?,
                    converters.atom_expr(other, types, Place::Ref(id.to_string()), 0)?,
                ),
            };
            ctx.insert("identity_type".into(), identity_type.into());
            ctx.insert("identity_atom".into(), identity_atom.into());
            ctx.insert(
                "identity_of_subject".into(),
                SubjectIdentity::of(identity)
                    .map(|read| match read {
                        SubjectIdentity::Text { max } => {
                            format!("vm::text_subject(subject, {max})")
                        }
                        SubjectIdentity::Unsigned { most } => {
                            format!("vm::number_subject(subject, {most})")
                        }
                    })
                    .into(),
            );
            ctx.insert(
                "viewer_kinds".into(),
                kinds
                    .map(|kinds| {
                        kinds
                            .iter()
                            .map(|kind| format!("{kind:?}"))
                            .collect::<Vec<_>>()
                    })
                    .into(),
            );
        }
        ctx.insert("lifted".into(), self.lifted().into());
        let work = self
            .reads
            .iter()
            .fold("self.work".to_string(), |work, read| {
                format!("{work}.plus(self.{}.work())", read.field)
            });
        let json =
            |value: Result<serde_json::Value, serde_json::Error>| value.map_err(|e| e.to_string());
        ctx.insert("fields".into(), json(serde_json::to_value(self.fields()?))?);
        ctx.insert("methods".into(), json(serde_json::to_value(&methods))?);
        ctx.insert(
            "rows_type".into(),
            format!(
                "::sce_forge_runtime::portable::BoundedList<{}, {}, SceStorage>",
                rust_record_type(result, self.options),
                bound.max
            )
            .into(),
        );
        ctx.insert("bound".into(), bound.max.into());
        ctx.insert(
            "total_type".into(),
            format!("u{}", self.query.result.total_bits).into(),
        );
        let page = match (&self.query.page, &kept.op) {
            (Some(page), Operator::Order { input, by }) => {
                let printed = self.page(page, *input, by, &shape, &result_of_atom, converters)?;
                json(serde_json::to_value(printed))?
            }
            _ => serde_json::Value::Null,
        };
        // Where the value is read, of a view that has one: the cut of its viewer, or
        // the first page.
        let has_value = self.query.parameters.is_empty();
        let read = has_value.then(|| match (&self.query.page, &kept.op, self.lifted()) {
            (Some(_), Operator::Order { by, .. }, lifted) => {
                let binding = by.first().filter(|_| lifted);
                let binding: Vec<String> = binding
                    .map(|key| term_of(key, "viewer.clone()"))
                    .into_iter()
                    .collect();
                let asked = format!("vm::Asked::first([{}], {})", binding.join(", "), bound.max);
                ValueRead {
                    first_page: Some(self.shown(&asked, None)),
                    rows: "shown.rows.iter().copied()".to_string(),
                    total: "shown.total".to_string(),
                }
            }
            (_, _, lifted) => {
                let viewer = if lifted { "viewer" } else { "" };
                ValueRead {
                    first_page: None,
                    rows: format!("self.op{output}.rows({viewer})"),
                    total: format!("self.op{output}.total({viewer})"),
                }
            }
        });
        ctx.insert("page".into(), page);
        ctx.insert("has_value".into(), has_value.into());
        ctx.insert("read".into(), json(serde_json::to_value(read))?);
        ctx.insert("result_of_atom".into(), result_of_atom.into());
        ctx.insert(
            "row_param".into(),
            if reads_row { "row" } else { "_row" }.into(),
        );
        ctx.insert("record_of_row".into(), record_of(&parts).into());
        ctx.insert("work".into(), work.into());
        Ok(())
    }
}
