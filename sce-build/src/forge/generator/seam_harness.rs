// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Kani harness of one implementation of a seam (docs/adr/0170, D3 and D4,
//! and the amendment of order step 3, items 1 and 3 to 7), generated from the
//! seam's document by `forge/rust/seam_harness.rs.jinja2`.
//!
//! The harness is a child module of the body's own file, so it names the
//! body's fields; the judge (`formal::seams`) stages it beside a copy of that
//! file and never writes the work tree. It proves the body a data refinement of
//! the seam (Hoare, "Proof of correctness of data representations", 1972):
//!
//! - obligation 1, `init`: from the world's declared initial state and any
//!   arguments under the precondition, a success establishes `inv` and
//!   `abs(c) = initial`, a failure is a declared one, and the postcondition and
//!   the frame of the world hold either way;
//! - obligation 2, one harness per operation: from any state `inv` admits, any
//!   world state and any arguments under the precondition, the operation keeps
//!   `inv`, its postcondition holds of `abs` before and after, and every field
//!   of the abstract state and of the world it does not name is unchanged.
//!
//! The world is generated from the world's contracts: a call asserts its
//! precondition, the body's obligation, chooses its result and the fields its
//! postcondition names as any values, and assumes the postcondition, which is
//! all the body may know of it (Abadi and Lamport, "Conjoining
//! specifications", 1995). A byte string is any length up to its bound and any
//! value of each byte, and a handle any value of a type the harness defines.
//!
//! A contract is translated into Rust here, each name read where its place
//! puts it: an integer as `i128`, wide enough for every bounded integer and so
//! free of the overflow of its own type, a byte string as its bytes, `old(e)`
//! as the snapshot taken before the call. A form the translation does not know
//! is refused by name (`generate/unsupported-feature`).

use std::collections::{BTreeMap, BTreeSet};

use super::seam_interface::{byte_bounds, refused, snake, variant, RustNames, Scope};
use super::*;
use crate::forge::contract::{fields_named, OLD, RESULT};
use crate::forge::expr::{parse_to_ast, BinOp, ExprKind, TypedExpr, UnaryOp};
use crate::forge::seam::{successes, Enumeration, SLICE, WORLD};
use crate::forge::value_type::{TypeOf, ValueType};
use crate::generator::Language;

/// The name a contract measures a byte string by, `len(b)`.
const LEN: &str = "len";

/// The module the harness is, appended to the staged copy of the body's file
/// (docs/adr/0170, the amendment of order step 3, item 1).
pub const HARNESS_MODULE: &str = "sce_seam_proof";

/// The fields of the body's type, as the rule reads them from the expanded
/// program: what the harness writes a value of the type with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyFields {
    /// `struct T { a: .., b: .. }`, its fields by name.
    Named(Vec<String>),
    /// `struct T(.., ..)`, its number of fields.
    Tuple(usize),
    /// `struct T;`.
    Unit,
}

/// The implementation a harness is written for (docs/adr/0170, the amendment
/// of order step 3, item 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessTarget {
    /// The path of the module the seam's Rust unit is, from the crate's root
    /// (`crate::generated::link_tx`); its siblings are the units of the seam's
    /// enumerations.
    pub interface: String,
    /// The implementing type as the body's module writes it, `W` naming the
    /// world where it is generic over it.
    pub body: String,
    /// The body's fields.
    pub fields: BodyFields,
    /// The largest constant bound of a loop of the body, as the rule reads it.
    pub body_loop_bound: u64,
}

/// The names the harness itself takes at the level of its module.
const MODULE_NAMES: &[(&str, &str)] = &[
    ("Any", "the harness's trait of any value"),
    ("HarnessWorld", "the harness's world"),
    ("HarnessWorldState", "the harness's world state"),
    ("W", "the harness's name of its world"),
    ("Body", "the harness's name of the body"),
    ("any_body", "the harness's body of any fields"),
    ("init", "the harness of the init"),
];

/// The names a harness function takes for its own locals, beside a contract's
/// parameters.
const LOCAL_NAMES: &[(&str, &str)] = &[
    ("world", "the harness's world"),
    ("world_before", "the harness's world before the call"),
    ("body", "the harness's body"),
    ("before", "the harness's abstract state before the call"),
    ("after", "the harness's abstract state after the call"),
    ("result", "the harness's result"),
    ("old", "the harness's world state before the call"),
];

/// What a contract's value is in the harness, which decides how a name of it
/// is read and how two of it are compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Shape {
    Bool,
    Int,
    Enum,
    Bytes,
    List(Box<Shape>),
    Handle,
}

impl Shape {
    fn of_value(ty: &ValueType) -> Self {
        match ty {
            TypeOf::Scalar(SceType::Bool) => Shape::Bool,
            TypeOf::Scalar(SceType::Enum(_)) => Shape::Enum,
            TypeOf::Scalar(_) => Shape::Int,
            TypeOf::Bytes { .. } => Shape::Bytes,
            TypeOf::List { elem, .. } => Shape::List(Box::new(Shape::of_value(elem))),
            other => unreachable!(
                "a seam takes no `{other}`: its reader admits the bounded types alone \
                 (forge::seam::admits)"
            ),
        }
    }

    pub(super) fn of(ty: &SeamType) -> Self {
        match ty.value() {
            Some(value) => Shape::of_value(value),
            None => Shape::Handle,
        }
    }

    /// The place `place` read as a value of this shape.
    fn read(&self, place: String) -> String {
        match self {
            Shape::Int => format!("({place} as i128)"),
            Shape::Bytes => format!("{place}.as_slice()"),
            Shape::Bool | Shape::Enum | Shape::List(_) | Shape::Handle => place,
        }
    }
}

/// A name a contract reads: its Rust identifier and its shape.
#[derive(Debug, Clone)]
pub(super) struct Named {
    ident: String,
    shape: Shape,
}

/// Where the names of one contract are read: the fields it reads bare, after
/// the call (`now`) and inside `old` (`then`); the world state's fields as
/// `world.<field>` likewise; its parameters; and its result.
pub(super) struct Reading<'r> {
    bare: &'r BTreeMap<String, Named>,
    bare_now: &'r str,
    bare_then: &'r str,
    world: &'r BTreeMap<String, Named>,
    world_now: &'r str,
    world_then: &'r str,
    params: BTreeMap<String, Named>,
    result: Option<Shape>,
}

impl<'r> Reading<'r> {
    /// The names a clause checked at a call reads (docs/adr/0170, the amendment
    /// of order step 6, item 5): the operation's parameters, as `params` holds
    /// them, and its result, of `result`'s shape where it answers one. No field
    /// is read, so `none`, the empty map, stands for both kinds of field.
    pub(super) fn at_the_call(
        params: BTreeMap<String, Named>,
        result: Option<Shape>,
        none: &'r BTreeMap<String, Named>,
    ) -> Self {
        Self {
            bare: none,
            bare_now: "",
            bare_then: "",
            world: none,
            world_now: "",
            world_then: "",
            params,
            result,
        }
    }
}

/// The translation of a contract's condition into Rust. `enums` are the
/// aliases of the seam's enumerations, whose variants a condition names.
pub(super) struct Translator<'t> {
    m: &'t SeamModel,
    l: &'t LangCtx,
    enums: &'t BTreeSet<String>,
}

/// A translated expression: its Rust text and its shape.
struct Term {
    code: String,
    shape: Shape,
}

impl<'t> Translator<'t> {
    /// The translation of the contracts of `m`, its enumerations' variants
    /// named as `l` names them.
    pub(super) fn new(m: &'t SeamModel, l: &'t LangCtx, enums: &'t BTreeSet<String>) -> Self {
        Self { m, l, enums }
    }

    /// `clause` as one Rust condition.
    pub(super) fn condition(
        &self,
        clause: &ContractClause,
        reading: &Reading<'_>,
    ) -> Result<String, ForgeError> {
        let tree = parse_to_ast(&clause.cond).map_err(|_| {
            refused(
                self.m,
                format!("the harness cannot read the condition `{}`", clause.cond),
            )
        })?;
        Ok(self.term(&tree, reading, true, &clause.cond)?.code)
    }

    fn untranslated(&self, node: &TypedExpr, cond: &str, what: &str) -> ForgeError {
        let written = node
            .span
            .clone()
            .and_then(|span| cond.get(span))
            .unwrap_or(cond);
        refused(
            self.m,
            format!(
                "the harness has no translation of {what} in `{}`",
                written.split_whitespace().collect::<Vec<_>>().join(" ")
            ),
        )
    }

    /// `node` in Rust, the values the call changes read after it where `now`
    /// says so, and before it inside `old`.
    fn term(
        &self,
        node: &TypedExpr,
        reading: &Reading<'_>,
        now: bool,
        cond: &str,
    ) -> Result<Term, ForgeError> {
        let named = |prefix: &str, name: &Named| Term {
            code: name.shape.read(format!("{prefix}.{}", name.ident)),
            shape: name.shape.clone(),
        };
        match &node.kind {
            ExprKind::BoolLit(value) => Ok(Term {
                code: value.to_string(),
                shape: Shape::Bool,
            }),
            ExprKind::NumberLit(text) => match parse_int_literal(text) {
                Some(value) => Ok(Term {
                    code: format!("{value}i128"),
                    shape: Shape::Int,
                }),
                None => Err(self.untranslated(node, cond, "a number that is no integer")),
            },
            ExprKind::Ident(name) if name == RESULT => match &reading.result {
                Some(shape) => Ok(Term {
                    code: shape.read(RESULT.to_string()),
                    shape: shape.clone(),
                }),
                None => {
                    Err(self.untranslated(node, cond, "`result` of a call that answers nothing"))
                }
            },
            ExprKind::Ident(name) => {
                if let Some(param) = reading.params.get(name) {
                    return Ok(Term {
                        code: param.shape.read(param.ident.clone()),
                        shape: param.shape.clone(),
                    });
                }
                match reading.bare.get(name) {
                    Some(field) => Ok(named(
                        if now {
                            reading.bare_now
                        } else {
                            reading.bare_then
                        },
                        field,
                    )),
                    None => Err(self.untranslated(node, cond, &format!("the name `{name}`"))),
                }
            }
            ExprKind::Member { object, property } => match &object.kind {
                ExprKind::Ident(name) if name == WORLD => match reading.world.get(property) {
                    Some(field) => Ok(named(
                        if now {
                            reading.world_now
                        } else {
                            reading.world_then
                        },
                        field,
                    )),
                    None => Err(self.untranslated(node, cond, &format!("`world.{property}`"))),
                },
                ExprKind::Ident(alias) if self.enums.contains(alias) => Ok(Term {
                    code: variant(self.l, alias, property),
                    shape: Shape::Enum,
                }),
                _ => Err(self.untranslated(node, cond, "a member")),
            },
            ExprKind::Index { object, index } => {
                let list = self.term(object, reading, now, cond)?;
                let Shape::List(element) = list.shape else {
                    return Err(self.untranslated(node, cond, "the reading of one byte"));
                };
                let index = self.term(index, reading, now, cond)?;
                Ok(Term {
                    code: element.read(format!("{}[({}) as usize]", list.code, index.code)),
                    shape: *element,
                })
            }
            ExprKind::Call { callee, args, .. } => {
                let ExprKind::Ident(function) = &callee.kind else {
                    return Err(self.untranslated(node, cond, "a call"));
                };
                match (function.as_str(), args.as_slice()) {
                    (OLD, [value]) => self.term(value, reading, false, cond),
                    (LEN, [value]) => Ok(Term {
                        code: format!(
                            "({}.len() as i128)",
                            self.term(value, reading, now, cond)?.code
                        ),
                        shape: Shape::Int,
                    }),
                    (SLICE, [bytes, from, to]) => Ok(Term {
                        code: format!(
                            "(&{}[({}) as usize..({}) as usize])",
                            self.term(bytes, reading, now, cond)?.code,
                            self.term(from, reading, now, cond)?.code,
                            self.term(to, reading, now, cond)?.code
                        ),
                        shape: Shape::Bytes,
                    }),
                    _ => Err(self.untranslated(node, cond, &format!("the call `{function}`"))),
                }
            }
            ExprKind::Unary { op, operand } => {
                let inner = self.term(operand, reading, now, cond)?;
                let code = match op {
                    UnaryOp::Pos => return Ok(inner),
                    UnaryOp::Neg => format!("(-{})", inner.code),
                    UnaryOp::Not => format!("(!{})", inner.code),
                    UnaryOp::BitNot => return Err(self.untranslated(node, cond, "`~`")),
                };
                Ok(Term {
                    code,
                    shape: inner.shape,
                })
            }
            ExprKind::Binary { op, left, right } => {
                let (symbol, shape) = match op {
                    BinOp::Add => ("+", Shape::Int),
                    BinOp::Sub => ("-", Shape::Int),
                    BinOp::Mul => ("*", Shape::Int),
                    // The expression language's quotient and remainder are
                    // truncated toward zero, as Rust's are.
                    BinOp::Div => ("/", Shape::Int),
                    BinOp::Mod => ("%", Shape::Int),
                    BinOp::StrictEq => ("==", Shape::Bool),
                    BinOp::StrictNeq => ("!=", Shape::Bool),
                    BinOp::Lt => ("<", Shape::Bool),
                    BinOp::Gt => (">", Shape::Bool),
                    BinOp::LtEq => ("<=", Shape::Bool),
                    BinOp::GtEq => (">=", Shape::Bool),
                    BinOp::And => ("&&", Shape::Bool),
                    BinOp::Or => ("||", Shape::Bool),
                    other => {
                        return Err(self.untranslated(node, cond, &format!("`{}`", other.token())));
                    }
                };
                Ok(Term {
                    code: format!(
                        "({} {symbol} {})",
                        self.term(left, reading, now, cond)?.code,
                        self.term(right, reading, now, cond)?.code
                    ),
                    shape,
                })
            }
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let condition = self.term(condition, reading, now, cond)?;
                let consequent = self.term(consequent, reading, now, cond)?;
                let alternate = self.term(alternate, reading, now, cond)?;
                Ok(Term {
                    code: format!(
                        "(if {} {{ {} }} else {{ {} }})",
                        condition.code, consequent.code, alternate.code
                    ),
                    shape: consequent.shape,
                })
            }
            _ => Err(self.untranslated(node, cond, "a construct")),
        }
    }

    /// The fields `clauses` name outside `old`, of `fields` read bare and of
    /// the world: what a world call chooses anew, and what an operation's frame
    /// leaves out.
    pub(super) fn named(
        &self,
        clauses: &[ContractClause],
        fields: &BTreeSet<&str>,
        params: &[SeamParam],
    ) -> Result<(BTreeSet<String>, BTreeSet<String>), ForgeError> {
        let params: BTreeSet<&str> = params.iter().map(|p| p.name.as_str()).collect();
        let mut bare = BTreeSet::new();
        let mut world = BTreeSet::new();
        for clause in clauses {
            let tree = parse_to_ast(&clause.cond).map_err(|_| {
                refused(
                    self.m,
                    format!("the harness cannot read the condition `{}`", clause.cond),
                )
            })?;
            fields_named(
                &tree,
                fields,
                &params,
                &|alias| self.enums.contains(alias),
                &mut bare,
                &mut world,
            );
        }
        Ok((bare, world))
    }
}

/// A string as a Rust string literal.
fn literal_text(text: &str) -> String {
    format!("{text:?}")
}

/// A condition as an assertion's message: one line, and no brace a format
/// string would read.
fn message(text: String) -> String {
    literal_text(&text.replace('{', "{{").replace('}', "}}"))
}

/// A contract's condition on one line, as a message quotes it.
pub(super) fn quoted(clause: &ContractClause) -> String {
    clause.cond.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The fields of `fields` by their document names.
fn shapes(fields: &[SeamField]) -> BTreeMap<String, Named> {
    fields
        .iter()
        .map(|f| {
            (
                f.name.clone(),
                Named {
                    ident: snake(&f.name),
                    shape: Shape::of_value(&f.sce_type),
                },
            )
        })
        .collect()
}

/// The parameters `params` by their document names, each taken in `scope`.
pub(super) fn param_shapes(
    params: &[SeamParam],
    scope: &mut Scope<'_>,
    of: &str,
) -> Result<BTreeMap<String, Named>, ForgeError> {
    let mut named = BTreeMap::new();
    for p in params {
        let ident = snake(&p.name);
        scope.take(&ident, format!("the parameter `{}` of {of}", p.name))?;
        named.insert(
            p.name.clone(),
            Named {
                ident,
                shape: Shape::of(&p.sce_type),
            },
        );
    }
    Ok(named)
}

/// A scope of a harness function, its locals held.
fn function_scope(m: &SeamModel) -> Scope<'_> {
    let mut scope = Scope::new(m, Language::Rust);
    for (name, what) in LOCAL_NAMES {
        scope.hold(name, what.to_string());
    }
    scope
}

/// The path the harness brings the unit of an enumeration in by: its module
/// beside the seam's unit, or the path the build names for it.
fn enumeration_path(interface: &str, module: &str) -> String {
    match module.strip_prefix("super::") {
        Some(sibling) => match interface.rsplit_once("::") {
            Some((parent, _)) => format!("{parent}::{sibling}"),
            None => sibling.to_string(),
        },
        None => module.to_string(),
    }
}

/// The arguments of a call after its world: a byte string by reference, every
/// other value as it is.
fn arguments(params: &[SeamParam]) -> String {
    params
        .iter()
        .map(|p| match p.sce_type.value() {
            Some(TypeOf::Bytes { .. }) => format!(", &{}", snake(&p.name)),
            _ => format!(", {}", snake(&p.name)),
        })
        .collect()
}

/// The Rust harness of `target`, an implementation of the seam `m` (the
/// module comment).
pub(super) fn render_seam_harness_rust(
    env: &minijinja::Environment,
    m: &SeamModel,
    imports: &[ImportContext],
    enums: &BTreeMap<String, Enumeration>,
    target: &HarnessTarget,
) -> Result<String, ForgeError> {
    let l = LangCtx::new(Language::Rust, imports);
    let names = RustNames::of(m);
    let world_trait = names.world_trait();
    let operations_trait = names.operations_trait();
    let state_type = names.state_type();
    let abstraction_trait = names.abstraction_trait();
    let enum_aliases: BTreeSet<String> = enums.keys().cloned().collect();
    let translator = Translator::new(m, &l, &enum_aliases);

    // The module's names: the seam's unit's, brought in whole, the units of its
    // enumerations, and the harness's own.
    let mut module = Scope::new(m, Language::Rust);
    for name in [
        &operations_trait,
        &world_trait,
        &state_type,
        &abstraction_trait,
    ] {
        module.take(name, format!("`{name}` of the seam's unit"))?;
    }
    for bound in byte_bounds(m) {
        module.take(
            &names.bytes(bound),
            format!("the type of a `bytes[{bound}]`"),
        )?;
    }
    for (name, what) in MODULE_NAMES {
        module.take(name, what.to_string())?;
    }
    let mut enum_uses = Vec::new();
    let mut enum_any = Vec::new();
    for alias in m.enum_aliases() {
        let Some(import) = imports
            .iter()
            .find(|import| import.kind == "enum" && import.alias == alias)
        else {
            continue;
        };
        let unit = import
            .module
            .rsplit("::")
            .next()
            .unwrap_or(import.module.as_str())
            .to_string();
        module.take(&unit, format!("the unit of the enumeration `{alias}`"))?;
        enum_uses.push(format!(
            "use {};",
            enumeration_path(&target.interface, &import.module)
        ));
        let Some(enumeration) = enums.get(alias) else {
            return Err(refused(
                m,
                format!("the enumeration `{alias}` cannot be read"),
            ));
        };
        enum_any.push(serde_json::json!({
            "ty": l.enum_type(alias),
            "variants": enumeration
                .variants
                .iter()
                .map(|v| variant(&l, alias, v))
                .collect::<Vec<_>>(),
        }));
    }

    // The handles, each a type of the harness's own.
    let mut handles = Vec::with_capacity(m.world.handles.len());
    for handle in &m.world.handles {
        let assoc = names.handle(&handle.name);
        let ident = format!("{assoc}Handle");
        module.take(
            &ident,
            format!("the harness's type of the handle `{}`", handle.name),
        )?;
        handles.push(serde_json::json!({
            "name": handle.name,
            "assoc": assoc,
            "ident": ident,
        }));
    }

    // The world.
    let world_fields = shapes(&m.world.state);
    let abstract_fields = shapes(&m.state);
    let world_state_fields: Vec<serde_json::Value> = m
        .world
        .state
        .iter()
        .map(|f| {
            serde_json::json!({
                "ident": snake(&f.name),
                "ty": names.value(&l, &f.sce_type),
                "initial": names.literal(&l, &f.initial, &f.sce_type),
            })
        })
        .collect();
    let world_names: BTreeSet<&str> = m.world.state.iter().map(|f| f.name.as_str()).collect();
    let no_fields = BTreeMap::new();
    let mut calls = Vec::with_capacity(m.world.calls.len());
    for call in &m.world.calls {
        let what = format!("the world call `{}`", call.name);
        let mut scope = Scope::new(m, Language::Rust);
        scope.hold("self", "the world".to_string());
        scope.hold(OLD, "the world state before the call".to_string());
        scope.hold(RESULT, "the call's result".to_string());
        let params = param_shapes(&call.params, &mut scope, &what)?;
        let spelled = names.params(&l, &call.params, &mut Scope::new(m, Language::Rust), &what)?;
        let reading = Reading {
            bare: &world_fields,
            bare_now: "self.state",
            bare_then: OLD,
            world: &no_fields,
            world_now: "self.state",
            world_then: OLD,
            params,
            result: call.result.as_ref().map(Shape::of),
        };
        let requires = call
            .requires
            .iter()
            .map(|clause| {
                Ok(serde_json::json!({
                    "rust": translator.condition(clause, &reading)?,
                    "message": message(format!("{what} requires `{}`", quoted(clause))),
                }))
            })
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let ensures = call
            .ensures
            .iter()
            .map(|clause| translator.condition(clause, &reading))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let (chosen, _) = translator.named(&call.ensures, &world_names, &call.params)?;
        calls.push(serde_json::json!({
            "ident": snake(&call.name),
            "params": spelled,
            "result": call.result.as_ref().map(|ty| names.slot(&l, ty)),
            "requires": requires,
            "chosen": chosen.iter().map(String::as_str).map(snake).collect::<Vec<_>>(),
            "ensures": ensures,
        }));
    }

    // The body.
    let body_fields: Vec<String> = match &target.fields {
        BodyFields::Named(fields) => fields.iter().map(|f| format!("{f}: Any::any()")).collect(),
        BodyFields::Tuple(count) => (0..*count).map(|i| format!("{i}: Any::any()")).collect(),
        BodyFields::Unit => Vec::new(),
    };
    let body_literal = if body_fields.is_empty() {
        "Body {}".to_string()
    } else {
        format!("Body {{ {} }}", body_fields.join(", "))
    };

    // The init.
    let init = match &m.init {
        None => None,
        Some(init) => {
            let what = "the init".to_string();
            let mut scope = function_scope(m);
            let params = param_shapes(&init.params, &mut scope, &what)?;
            let Some(alias) = init.result.enum_alias() else {
                return Err(refused(
                    m,
                    "the init's result is no enumeration".to_string(),
                ));
            };
            let Some(enumeration) = enums.get(alias) else {
                return Err(refused(
                    m,
                    format!("the enumeration `{alias}` cannot be read"),
                ));
            };
            let Some(success) = successes(init, enumeration).first().copied() else {
                return Err(refused(
                    m,
                    "the init's result leaves no success".to_string(),
                ));
            };
            let reading = Reading {
                bare: &no_fields,
                bare_now: "",
                bare_then: "",
                world: &world_fields,
                world_now: "world.state",
                world_then: "world_before",
                params,
                result: Some(Shape::Enum),
            };
            let requires = init
                .requires
                .iter()
                .map(|clause| translator.condition(clause, &reading))
                .collect::<Result<Vec<_>, ForgeError>>()?;
            let ensures = init
                .ensures
                .iter()
                .map(|clause| {
                    Ok(serde_json::json!({
                        "rust": translator.condition(clause, &reading)?,
                        "message": message(format!("the init ensures `{}`", quoted(clause))),
                    }))
                })
                .collect::<Result<Vec<_>, ForgeError>>()?;
            let (_, named_world) =
                translator.named(&init.ensures, &BTreeSet::new(), &init.params)?;
            let failures: Vec<String> = init
                .fails
                .iter()
                .map(|f| variant(&l, alias, &f.outcome))
                .collect();
            // A failure is one the init declares; an init that declares none
            // fails with none.
            let declared = if failures.is_empty() {
                "false".to_string()
            } else {
                format!("matches!(result, {})", failures.join(" | "))
            };
            Some(serde_json::json!({
                "params": init_params(&names, &l, &init.params),
                "arguments": arguments(&init.params),
                "requires": requires,
                "success": variant(&l, alias, success),
                "declared": declared,
                "ensures": ensures,
                "world_frame": frame(&m.world.state, &named_world, "world.state", "world_before", "the init"),
            }))
        }
    };

    // The operations.
    let state_names: BTreeSet<&str> = m.state.iter().map(|f| f.name.as_str()).collect();
    let mut operations = Vec::with_capacity(m.operations.len());
    for op in &m.operations {
        let ident = snake(&op.name);
        let what = format!("the operation `{}`", op.name);
        let harness = format!("operation_{ident}");
        module.take(&harness, format!("the harness of {what}"))?;
        let mut scope = function_scope(m);
        let params = param_shapes(&op.params, &mut scope, &what)?;
        let result_shape = op.result.as_ref().map(Shape::of);
        let pre = Reading {
            bare: &abstract_fields,
            bare_now: "before",
            bare_then: "before",
            world: &world_fields,
            world_now: "world.state",
            world_then: "world_before",
            params: params.clone(),
            result: None,
        };
        let post = Reading {
            bare: &abstract_fields,
            bare_now: "after",
            bare_then: "before",
            world: &world_fields,
            world_now: "world.state",
            world_then: "world_before",
            params,
            result: result_shape,
        };
        let requires = op
            .requires
            .iter()
            .map(|clause| translator.condition(clause, &pre))
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let ensures = op
            .ensures
            .iter()
            .map(|clause| {
                Ok(serde_json::json!({
                    "rust": translator.condition(clause, &post)?,
                    "message": message(format!("{what} ensures `{}`", quoted(clause))),
                }))
            })
            .collect::<Result<Vec<_>, ForgeError>>()?;
        let (named_state, named_world) = translator.named(&op.ensures, &state_names, &op.params)?;
        let mut unchanged = frame(&m.state, &named_state, "after", "before", &what);
        unchanged.extend(frame(
            &m.world.state,
            &named_world,
            "world.state",
            "world_before",
            &what,
        ));
        // Each variant of an enumerated result is covered (the amendment of
        // order step 3, item 6).
        let covers: Vec<serde_json::Value> = match op.result.as_ref().and_then(SeamType::enum_alias)
        {
            Some(alias) => enums
                .get(alias)
                .map(|enumeration| {
                    enumeration
                        .variants
                        .iter()
                        .map(|v| {
                            serde_json::json!({
                                "condition": format!("result == {}", variant(&l, alias, v)),
                                "message": literal_text(&format!("{} answers `{v}`", op.name)),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default(),
            None => Vec::new(),
        };
        operations.push(serde_json::json!({
            "name": op.name,
            "ident": ident,
            "harness": harness,
            "params": init_params(&names, &l, &op.params),
            "arguments": arguments(&op.params),
            "has_result": op.result.is_some(),
            "requires": requires,
            "reached": literal_text(&format!("{} reached", op.name)),
            "invariant": message(format!("{what} keeps the invariant")),
            "ensures": ensures,
            "unchanged": unchanged,
            "covers": covers,
        }));
    }

    // The unwinding bound (the amendment of order step 3, item 7).
    let seam_bound = m
        .value_types()
        .into_iter()
        .flat_map(lengths)
        .max()
        .unwrap_or(0);
    let unwind = u64::from(seam_bound).max(target.body_loop_bound) + 1;

    let mut ctx = l.base_context(&m.name);
    ctx.insert("seam_name".into(), m.name.clone().into());
    ctx.insert("interface".into(), target.interface.clone().into());
    ctx.insert("enum_uses".into(), serde_json::json!(enum_uses));
    ctx.insert("enum_any".into(), serde_json::json!(enum_any));
    ctx.insert("handles".into(), serde_json::json!(handles));
    ctx.insert("world_trait".into(), world_trait.into());
    ctx.insert(
        "world_state_fields".into(),
        serde_json::json!(world_state_fields),
    );
    ctx.insert("calls".into(), serde_json::json!(calls));
    ctx.insert("operations_trait".into(), operations_trait.into());
    ctx.insert("abstraction_trait".into(), abstraction_trait.into());
    ctx.insert("has_state".into(), (!m.state.is_empty()).into());
    ctx.insert("state_type".into(), state_type.into());
    ctx.insert("body_type".into(), target.body.clone().into());
    ctx.insert("body_literal".into(), body_literal.into());
    ctx.insert("init".into(), serde_json::json!(init));
    ctx.insert("operations".into(), serde_json::json!(operations));
    ctx.insert("unwind".into(), unwind.into());
    l.render(env, "seam_harness", ctx)
}

/// The parameters of the init or an operation as the harness holds them: each
/// a local of its value's type.
fn init_params(names: &RustNames, l: &LangCtx, params: &[SeamParam]) -> Vec<serde_json::Value> {
    params
        .iter()
        .map(|p| {
            serde_json::json!({
                "ident": snake(&p.name),
                "ty": names.slot(l, &p.sce_type),
            })
        })
        .collect()
}

/// The assertions of the frame condition: each field of `fields` that
/// `named` does not hold is `then` after the call as it was before.
fn frame(
    fields: &[SeamField],
    named: &BTreeSet<String>,
    now: &str,
    then: &str,
    what: &str,
) -> Vec<serde_json::Value> {
    fields
        .iter()
        .filter(|f| !named.contains(&f.name))
        .map(|f| {
            let ident = snake(&f.name);
            serde_json::json!({
                "rust": format!("{now}.{ident} == {then}.{ident}"),
                "message": message(format!("{what} leaves `{}` as it was", f.name)),
            })
        })
        .collect()
}

/// The bounds of the byte strings and the lengths of the fixed arrays a value
/// of `ty` holds: each a loop of that length in what copies or compares it.
fn lengths(ty: &ValueType) -> Vec<u32> {
    match ty {
        TypeOf::Bytes { max } => vec![max.max],
        TypeOf::List { elem, max } => {
            let mut all = lengths(elem);
            all.push(max.max);
            all
        }
        _ => Vec::new(),
    }
}
