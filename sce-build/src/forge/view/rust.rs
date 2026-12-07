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
//! A view with a viewer is refused by name, and so is a view that reads one:
//! its circuit is lifted over its viewers, who are persons (docs/adr/0116).
//! So is a route that compiles the document alone, which has no plan.

use std::collections::{BTreeMap, BTreeSet};

use sce_view_reference::expr::{BinaryOp, Expr, LatticeOp, RingOp, ShiftOp, UnaryOp};
use sce_view_reference::Value;

use super::plan::{
    Accumulator, Operator, OperatorId, PlanAggregate, PlanBody, PlanNode, PlanOrderKey, QueryPlan,
    TableSource, ViewPlan,
};
use super::{TableRow, TableTyping, Typing};
use crate::filters;
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::generator::{
    event_schema_field_ident, forge_import_identity, rust_type, ImportContext, LangCtx,
};
use crate::forge::model::{SceType, ViewJoinKind, ViewModel};
use crate::forge::schema_unit_type::{
    rust_holds_storage, rust_record_holds_storage, rust_storage_arguments, unit_type,
    C11Declarations, UnitNames,
};
use crate::forge::value_type::{ScopedEnum, ScopedRecord, TypeScope, ValueType};
use crate::generator::Language;
use crate::rust_derive_policy::RustDeriveCategory;

/// The names of a circuit's own methods, which no table's method may take.
const OWN_METHODS: &[&str] = &["new", "default", "value", "work", "record_of_row"];

/// The unit of the view `view`, from the plan `options` carries
/// ([`crate::ForgeCompileOptions::view_plan`]).
pub(crate) fn render(
    env: &minijinja::Environment,
    view: &ViewModel,
    imports: &[ImportContext],
    options: &crate::ForgeCompileOptions,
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
    let circuit = Circuit::new(&typed.plan, &typed.typing, options).map_err(&refused)?;
    let mut converters = Converters::new(options);
    let lang = LangCtx::new(Language::Rust, imports);
    let mut ctx = lang.base_context(&view.name);
    circuit.fill(&mut ctx, &mut converters).map_err(&refused)?;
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
    lang.render(env, "view", ctx)
}

/// The query of `plan`, or why no circuit of it is printed.
fn query_of(plan: &ViewPlan) -> Result<&QueryPlan, String> {
    if plan.viewer.is_some() {
        return Err(format!(
            "the view '{}' has a viewer, and a circuit lifted over its viewers is not printed \
             on Rust: its viewers are persons (docs/adr/0116)",
            plan.view
        ));
    }
    match &plan.body {
        PlanBody::Query(query) if query.page.is_some() => Err(format!(
            "the view '{}' is read by pages, and the arrangement a page is sought in is not \
             printed on Rust (docs/adr/0194, D5)",
            plan.view
        )),
        PlanBody::Query(query) if !query.lifted => Ok(Box::as_ref(query)),
        PlanBody::Query(_) => Err(format!(
            "the plan of '{}' is lifted over viewers, and a circuit lifted over its viewers is \
             not printed on Rust (docs/adr/0116)",
            plan.view
        )),
        PlanBody::Relations(_) => Err(format!(
            "'{}' is a document of relations, which only a view with a viewer reads",
            plan.view
        )),
    }
}

/// The module the unit of the document `name` is, as an import of it names it
/// ([`forge_import_identity`]).
fn module_of(name: &str, options: &crate::ForgeCompileOptions) -> String {
    forge_import_identity(name, &Language::Rust, false, options).module
}

/// The payload struct of `record`, through its document's module, with no
/// storage named.
fn payload_path(record: &ScopedRecord, options: &crate::ForgeCompileOptions) -> String {
    format!(
        "{}::{}Payload",
        module_of(&record.name, options),
        filters::to_pascal_case(record.name.clone())
    )
}

/// The type of `record`'s payload, in the storage of its holder where it holds
/// a collection.
fn record_type(record: &ScopedRecord, options: &crate::ForgeCompileOptions) -> String {
    format!(
        "{}{}",
        payload_path(record, options),
        rust_storage_arguments(rust_record_holds_storage(record))
    )
}

/// The type of the enum `declared`, through its document's module.
fn enum_type(declared: &ScopedEnum, options: &crate::ForgeCompileOptions) -> String {
    format!(
        "{}::{}",
        module_of(&declared.name, options),
        filters::to_pascal_case(declared.name.clone())
    )
}

/// The Rust spelling of the types a scope names, through the modules of their
/// documents ([`UnitNames`]).
struct RustNames<'s> {
    scope: &'s TypeScope,
    options: &'s crate::ForgeCompileOptions,
}

impl UnitNames for RustNames<'_> {
    fn scalar(&self, ty: &SceType) -> String {
        match ty {
            SceType::Enum(reference) => self
                .scope
                .enums
                .get(&reference.alias)
                .map_or_else(|| reference.alias.clone(), |e| enum_type(e, self.options)),
            other => rust_type(other).to_string(),
        }
    }
    fn record(&self, alias: &str) -> Option<String> {
        self.scope
            .records
            .get(alias)
            .map(|record| record_type(record, self.options))
    }
    // No atom of a view holds a union: [`Converters::atom_expr`] refuses one
    // before its type is spelled.
    fn union(&self, _alias: &str) -> Option<String> {
        None
    }
    fn enum_mangle(&self, alias: &str) -> String {
        alias.to_string()
    }
}

/// The Rust type of a value of `ty`, its aliases read in `scope`.
fn spelled(
    ty: &ValueType,
    scope: &TypeScope,
    options: &crate::ForgeCompileOptions,
) -> Result<String, String> {
    unit_type(
        Language::Rust,
        ty,
        &RustNames { scope, options },
        &mut C11Declarations::default(),
    )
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
    options: &'o crate::ForgeCompileOptions,
    to_atom: BTreeMap<String, String>,
    from_atom: BTreeMap<String, String>,
    names: BTreeSet<String>,
    defs: Vec<Converter>,
}

impl<'o> Converters<'o> {
    fn new(options: &'o crate::ForgeCompileOptions) -> Self {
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
            filters::to_snake_case(record.name.clone())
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
            generic: rust_record_holds_storage(record),
            param: format!("record: &{}", record_type(record, self.options)),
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
            filters::to_snake_case(record.name.clone())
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
            generic: rust_record_holds_storage(record),
            param: format!("{param}: &Atom"),
            ret: record_type(record, self.options),
            body: format!(
                "{} {{ {} }}",
                payload_path(record, self.options),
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
            ValueType::Scalar(SceType::Enum(_)) => format!(
                "Atom::Integer(i128::from({}.to_underlying()))",
                place.receiver()
            ),
            ValueType::Scalar(SceType::String | SceType::Bytes) => {
                return Err(format!("a value of the type {ty}, which bounds none of it"))
            }
            ValueType::Scalar(_) => format!("Atom::Integer(i128::from({}))", place.copied()),
            ValueType::Text { .. } => format!("Atom::text({}.as_str())", place.receiver()),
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
            ValueType::Scalar(SceType::Enum(reference)) => {
                let declared = scope.enums.get(&reference.alias).ok_or_else(|| {
                    format!("the enum '{}' is imported by no document", reference.alias)
                })?;
                let read = format!(
                    "{}::from_underlying({atom}.as_integer())",
                    enum_type(declared, self.options)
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
            ValueType::Text { .. } => format!("vm::text_in({atom})"),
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
            Typed::Value(..) => None,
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
            Typed::Value(ValueType::Text { .. }, _) => Some(Kind::Text),
            Typed::Value(ValueType::Bytes { .. }, _) => Some(Kind::Bytes),
            _ => None,
        }
    }
}

/// The parts of the row of one alias: its table's key and row, each with
/// its type.
type AliasParts<'t> = Vec<(String, Typed<'t>)>;

/// How the rows of an operator are named.
enum Shape<'t> {
    /// Before a projection: each alias, in order, with the parts of its row.
    Aliases(Vec<(String, AliasParts<'t>)>),
    /// After one: each column, in order, a field of the result's record.
    Columns(Vec<(String, Typed<'t>)>),
}

impl<'t> Shape<'t> {
    /// The positions the name `path` reads in a row, and the type of what it
    /// reads.
    fn resolve(&self, path: &[String]) -> Result<(Vec<usize>, Typed<'t>), String> {
        let named = || path.join(".");
        let (mut at, mut ty, rest) = match self {
            Shape::Aliases(aliases) => {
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
            Shape::Columns(columns) => {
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
        match self {
            Shape::Aliases(aliases) => aliases.len(),
            Shape::Columns(_) => 0,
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
        let parts = exprs
            .into_iter()
            .map(|expr| self.atom(expr))
            .collect::<Result<Vec<_>, String>>()?;
        Ok(record_of(&parts))
    }

    /// The place of a row in the order `keys` (D2).
    fn order(&mut self, keys: &[PlanOrderKey]) -> Result<String, String> {
        let terms = keys
            .iter()
            .map(|key| {
                Ok(format!(
                    "vm::Term::new({}, {}, {})",
                    self.atom(&key.expr.tree)?,
                    key.descending,
                    key.absent_first
                ))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(format!("vm::SortKey::of([{}])", terms.join(", ")))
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
        Value::Text(text) => format!("Atom::text(\"{}\")", filters::escape_rust(text.clone())),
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
        Some((at[0] < left_aliases, ty.kind()?))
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

/// Where the change a method takes comes from.
enum Source<'a> {
    /// A table of a type, of the view itself, by name.
    Own(&'a str),
    /// The tables of the view read under `alias`, changed through the method
    /// `method` of its circuit.
    Read { alias: &'a str, method: String },
}

/// A method of a circuit, as its template prints it.
#[derive(serde::Serialize)]
struct Method {
    doc: String,
    name: String,
    generic: bool,
    params: String,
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

/// The circuit of a view a table of a circuit reads (D3).
struct ReadCircuit<'a> {
    alias: &'a str,
    /// The field that holds it.
    field: String,
    /// Its type, through its document's module.
    ty: String,
    circuit: Circuit<'a>,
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
    options: &'a crate::ForgeCompileOptions,
    /// Each view a table reads, once, in the order its first table names it.
    reads: Vec<ReadCircuit<'a>>,
}

impl<'a> Circuit<'a> {
    fn new(
        plan: &'a ViewPlan,
        typing: &'a Typing,
        options: &'a crate::ForgeCompileOptions,
    ) -> Result<Self, String> {
        let query = query_of(plan)?;
        let mut reads: Vec<ReadCircuit<'a>> = Vec::new();
        for table in &query.tables {
            let TableSource::View { view: alias, .. } = &table.source else {
                continue;
            };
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
            let circuit = Circuit::new(&read.plan, read_typing, options)
                .map_err(|why| format!("the view it reads as '{alias}': {why}"))?;
            reads.push(ReadCircuit {
                alias: alias.as_str(),
                field: format!("read_{}", filters::to_snake_case(alias.clone())),
                ty: format!(
                    "{}::{}",
                    module_of(&read.plan.view, options),
                    filters::to_pascal_case(read.plan.view.clone())
                ),
                circuit,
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

    /// How the rows of `node` are named: by alias where every column is a
    /// part of an alias, and by the result's fields after a projection.
    fn shape(&self, node: &PlanNode) -> Result<Shape<'a>, String> {
        if !node.columns.iter().all(|column| column.name.contains('.')) {
            let result = self.result()?;
            let columns = node
                .columns
                .iter()
                .map(|column| {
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
            return Ok(Shape::Columns(columns));
        }
        let mut aliases: Vec<(String, AliasParts<'a>)> = Vec::new();
        for column in &node.columns {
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
        Ok(Shape::Aliases(aliases))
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
            let types = &self.typing.types;
            let key = typing
                .key
                .as_ref()
                .ok_or_else(|| format!("the table '{}' has no key", table.name))?;
            let mut generic = rust_holds_storage(key, types);
            let mut params = vec![(
                "key".to_string(),
                format!("&{}", spelled(key, types, self.options)?),
            )];
            match &typing.row {
                Some(TableRow::Value(value)) => {
                    let value_type = spelled(value, types, self.options)?;
                    generic |= rust_holds_storage(value, types);
                    params.push(("old".to_string(), format!("Option<&{value_type}>")));
                    params.push(("new".to_string(), format!("Option<&{value_type}>")));
                }
                Some(TableRow::Record(_)) => {
                    return Err(format!(
                        "the table '{}' of a type holds the rows of a view",
                        table.name
                    ))
                }
                None => {
                    params.push(("was".to_string(), "bool".to_string()));
                    params.push(("is".to_string(), "bool".to_string()));
                }
            }
            out.push((
                Signature {
                    name: filters::to_snake_case(table.name.clone()),
                    generic,
                    params,
                },
                Source::Own(table.name.as_str()),
            ));
        }
        for read in &self.reads {
            for (signature, _) in read.circuit.signatures()? {
                out.push((
                    Signature {
                        name: format!(
                            "{}_{}",
                            filters::to_snake_case(read.alias.to_string()),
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
        for (signature, _) in &out {
            if filters::RUST_KEYWORDS.contains(&signature.name.as_str()) {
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
                            let value_type = spelled(value, types, self.options)?;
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
                let read = self
                    .reads
                    .iter()
                    .find(|read| read.alias == *alias)
                    .ok_or_else(|| format!("the view '{alias}' is not read"))?;
                let scans = self.scans_of_read(alias);
                let call = format!("self.{}.{method}({})", read.field, signature.arguments());
                if scans.is_empty() {
                    lines.push(format!("{call};"));
                } else {
                    lines.push(format!("let inner = {call};"));
                    for (n, &scan) in scans.iter().enumerate() {
                        let inner = if n + 1 < scans.len() {
                            "inner.clone()"
                        } else {
                            "inner"
                        };
                        lines.push(format!(
                            "let d{scan} = vm::map({inner}, |row: &Atom| Some(Atom::record([Atom::record([{}::record_of_row(row)])])), {}, &mut self.work);",
                            read.ty,
                            self.key(scan)?
                        ));
                    }
                }
                let doc = format!(
                    "The change of a table of the view '{}', read as '{alias}', through its \
                     method '{method}'; gives the change of the first rows of this view.",
                    read.circuit.plan.view
                );
                (scans, doc)
            }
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
            // A filter passes every row of a view with no viewer (D6), and an
            // order is the cut's to keep: each hands its input's change on.
            if let Operator::Filter { input, .. } | Operator::Order { input, .. } = &node.op {
                flow.holder[at] = flow.holder[*input];
            }
        }
        for (at, node) in operators.iter().enumerate() {
            if !affected[at]
                || starts.contains(&at)
                || matches!(node.op, Operator::Filter { .. } | Operator::Order { .. })
            {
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
                Operator::Scan { .. } | Operator::Filter { .. } | Operator::Order { .. } => {}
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
                    let record = printer.record(fields.iter().map(|field| &field.expr.tree))?;
                    lines.push(format!(
                        "let d{at} = vm::map({}, {}, {}, &mut self.work);",
                        flow.take(*input),
                        printer.closure(&format!("Some({record})")),
                        self.key(at)?
                    ));
                }
                Operator::Join {
                    left, right, on, ..
                } => {
                    let joined = self.shape(node)?;
                    let left_shape = self.shape(&operators[*left])?;
                    let right_shape = self.shape(&operators[*right])?;
                    let pairs = equated(&on.tree, &joined, left_shape.aliases());
                    let (left_on, right_on) = if pairs.is_empty() {
                        let none = "|_row: &Atom| Atom::Absent".to_string();
                        (none.clone(), none)
                    } else {
                        let mut lp = Printer::new(&left_shape);
                        let mut rp = Printer::new(&right_shape);
                        let mut lparts = Vec::new();
                        let mut rparts = Vec::new();
                        for (l, r) in &pairs {
                            lparts.push(format!("{}.clone()", lp.name(l)?));
                            rparts.push(format!("{}.clone()", rp.name(r)?));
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
                    let by_record = by_printer.record(by.iter().map(|by| &by.tree))?;
                    lines.push(format!("let d{at} = {{"));
                    lines.push(format!("    let by = {};", by_printer.closure(&by_record)));
                    let mut aggregates = Vec::with_capacity(outputs.len());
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
                                let floating = match sum.accumulator {
                                    Accumulator::Floating { format: 32, .. } => {
                                        "Some(vm::Format::Binary32)"
                                    }
                                    Accumulator::Floating { .. } => "Some(vm::Format::Binary64)",
                                    Accumulator::Integer { .. } => "None",
                                };
                                aggregates.push(format!(
                                    "vm::Aggregate::Sum {{ value: &value{k}, floating: {floating} }}"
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
                    let shape = self.shape(node)?;
                    let mut printer = Printer::new(&shape);
                    let order = printer.order(by)?;
                    lines.push(format!(
                        "let d{at} = self.op{at}.apply({}, {}, {}, &mut self.work);",
                        flow.take(*input),
                        printer.closure(&order),
                        self.key(at)?
                    ));
                }
            }
        }
        Ok(if affected[output] {
            flow.take(output)
        } else {
            "vm::Updates::new()".to_string()
        })
    }

    /// The fields of the circuit: the state of each join, group and cut, by
    /// the operator it is, the circuit of each view it reads, and its work.
    fn fields(&self) -> Result<Vec<Field>, String> {
        let mut fields = Vec::new();
        for (at, node) in self.query.operators.iter().enumerate() {
            let (ty, init) = match &node.op {
                Operator::Join { right, kind, .. } => (
                    "vm::Join",
                    format!(
                        "vm::Join::new({}, {})",
                        matches!(kind, ViewJoinKind::Left),
                        self.shape(&self.query.operators[*right])?.aliases()
                    ),
                ),
                Operator::Group { .. } => ("vm::Group", "vm::Group::new()".to_string()),
                Operator::Cut { bound, .. } => ("vm::Cut", format!("vm::Cut::new({})", bound.max)),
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
        fields.push(Field {
            name: "work".to_string(),
            ty: "vm::ViewWork".to_string(),
            init: "vm::ViewWork::default()".to_string(),
        });
        Ok(fields)
    }

    /// Put in `ctx` what the template prints the unit from, and declare in
    /// `converters` the converters it names.
    fn fill(
        &self,
        ctx: &mut serde_json::Map<String, serde_json::Value>,
        converters: &mut Converters<'_>,
    ) -> Result<(), String> {
        let output = self.query.output;
        let cut = &self.query.operators[output];
        let Operator::Cut { bound, .. } = &cut.op else {
            return Err("the plan's output is not the cut of its order".to_string());
        };
        let result = self.result()?;
        let Shape::Columns(columns) = self.shape(cut)? else {
            return Err(
                "the rows of its result are the rows of its tables, and a result is a \
                 projection of them by a select or a group"
                    .to_string(),
            );
        };
        // The result's record, its fields in the order its schema declares
        // them, of the columns of a row of the cut.
        let parts: Vec<String> = result
            .fields
            .iter()
            .map(|(name, _)| {
                columns
                    .iter()
                    .position(|(column, _)| column == name)
                    .map_or_else(
                        || "Atom::Absent".to_string(),
                        |at| format!("row.part({at}).clone()"),
                    )
            })
            .collect();
        let reads_row = parts.iter().any(|part| part.starts_with("row."));
        let result_of_atom = converters.of_atom(result)?;
        let mut methods = Vec::new();
        for (signature, source) in self.signatures()? {
            methods.push(self.method(&signature, &source, converters)?);
        }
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
                record_type(result, self.options),
                bound.max
            )
            .into(),
        );
        ctx.insert("bound".into(), bound.max.into());
        ctx.insert(
            "total_type".into(),
            format!("u{}", self.query.result.total_bits).into(),
        );
        ctx.insert("cut".into(), output.into());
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
