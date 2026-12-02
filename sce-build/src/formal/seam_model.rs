// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The contract module of a seam (docs/adr/0170, D4 and the amendment of order
//! step 2, item 10): the seam's promise as a TLA+ module, whose reachable
//! abstract states and world states TLC writes as the table a harness reads.
//!
//! Its variables are `state` and `world`, records of the abstract state's and
//! of the world state's fields. `Init` is the declared initial values, with
//! the init's precondition of its parameters and its postcondition on its one
//! success. Each operation is an action whose enabling condition is its
//! precondition, which chooses its result and the fields its postcondition
//! names outside `old`, and leaves every other field unchanged (the frame
//! condition, Borgida, Mylopoulos and Reiter 1995). A world call is no action:
//! the contract of an operation says what the world answers it.
//!
//! A byte string is explored over `ByteValues` and lengths up to
//! `MaxBytesLength`, and an integer over `IntValues` within its type's range,
//! constants of the configuration the run is given (Wolper, POPL 1986; Jackson,
//! "Software Abstractions", 2006, the small scope hypothesis). A run holds
//! within those bounds, and the bounds are the run's to raise.
//!
//! Each construct of a contract is translated by one rule of [`Writer::term`];
//! one that has none (a bitwise operator, `??`) refuses the module by name,
//! never a module of part of the contract.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::document_model::{is_tla_identifier, tla_string, TAKEN_MODULE_NAMES};
use crate::filters::to_pascal_case;
use crate::forge::contract::{OLD, RESULT};
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::expr::{parse_to_ast, BinOp, ExprKind, TypedExpr, UnaryOp};
use crate::forge::model::{
    parse_int_literal, ContractClause, ForgeDocument, ParsedForge, SceType, SeamField, SeamLiteral,
    SeamModel, SeamParam, SeamType,
};
use crate::forge::seam::{enumerations, successes, Enumeration, SLICE, WORLD};
use crate::forge::value_type::{TypeOf, ValueType};

/// The constant of the values one byte is explored over.
pub const BYTE_VALUES: &str = "ByteValues";

/// The constant of the longest byte string explored.
pub const MAX_BYTES_LENGTH: &str = "MaxBytesLength";

/// The constant of the integers explored.
pub const INT_VALUES: &str = "IntValues";

/// The configuration's value of [`BYTE_VALUES`]: two values of a byte, the
/// domain D4 explores a byte string over, since a contract only copies, slices
/// and compares one.
pub const DEFAULT_BYTE_VALUES: [u8; 2] = [0, 1];

/// The configuration's value of [`MAX_BYTES_LENGTH`].
pub const DEFAULT_MAX_BYTES_LENGTH: u32 = 2;

/// The integers around zero the configuration's [`INT_VALUES`] holds, beside
/// every integer an initial value writes.
pub const DEFAULT_INT_VALUES: [i128; 3] = [-1, 0, 1];

/// The least integer TLC holds.
const TLC_INT_MIN: i128 = -(1 << 31);

/// The greatest integer TLC holds.
const TLC_INT_MAX: i128 = (1 << 31) - 1;

/// The byte operation a contract measures a byte string with, `len(b)`.
const LEN: &str = "len";

/// The operators the module's standard modules (`Integers`, `Sequences`)
/// define, which no name the module binds may be.
const STANDARD_NAMES: [&str; 9] = [
    "Nat",
    "Int",
    "Seq",
    "Len",
    "Append",
    "Head",
    "Tail",
    "SubSeq",
    "SelectSeq",
];

/// The names the module defines whatever the seam declares.
const MODULE_NAMES: [&str; 11] = [
    "state",
    "world",
    "vars",
    "Init",
    "Next",
    "Spec",
    "StateInitial",
    "WorldInitial",
    "BytesUpTo",
    "Quot",
    "Rem",
];

/// A seam's contract module: its name, its text and the configuration of the
/// run that explores it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractModule {
    pub module: String,
    pub text: String,
    pub config: String,
}

/// The contract module of the seam `parsed` holds, read from `document` (the
/// path the module names as its source), its enumerations read from
/// `base_dir`. `None` for a document that is no seam, and for a seam of no
/// abstract state and no world state, whose contract is of its arguments alone
/// and has no state to explore.
pub fn write(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<Option<ContractModule>, ForgeError> {
    let ForgeDocument::Seam(seam) = &parsed.document else {
        return Ok(None);
    };
    if seam.state.is_empty() && seam.world.state.is_empty() {
        return Ok(None);
    }
    let enums = enumerations(parsed, base_dir);
    Writer::new(seam, &enums).module(document).map(Some)
}

/// A formula of the module as it is laid out: a line, a conjunction list, or
/// an existential quantifier over its body.
enum Formula {
    Line(String),
    All(Vec<Formula>),
    Exists(String, Box<Formula>),
}

impl Formula {
    /// `formulas` as one conjunction, each conjunction among them flattened
    /// into it: a formula alone is itself, and none is `TRUE`.
    fn all(formulas: Vec<Formula>) -> Formula {
        let mut flat = Vec::with_capacity(formulas.len());
        for formula in formulas {
            match formula {
                Formula::All(inner) => flat.extend(inner),
                other => flat.push(other),
            }
        }
        match flat.len() {
            0 => Formula::Line("TRUE".to_string()),
            1 => flat.pop().expect("one formula"),
            _ => Formula::All(flat),
        }
    }

    /// The formula over `bound`, each a `name \in Domain`; the formula itself
    /// where it binds nothing.
    fn exists(bound: Vec<String>, body: Formula) -> Formula {
        if bound.is_empty() {
            body
        } else {
            Formula::Exists(bound.join(", "), Box::new(body))
        }
    }

    /// The lines of the formula at `indent`: a conjunction list is a bullet
    /// `/\` per formula, each continued to the right of its bullet.
    fn lines(&self, indent: usize, out: &mut Vec<String>) {
        let pad = " ".repeat(indent);
        match self {
            Formula::Line(text) => out.push(format!("{pad}{text}")),
            Formula::All(items) => {
                for item in items {
                    let mut written = Vec::new();
                    item.lines(indent + 3, &mut written);
                    if let Some(first) = written.first_mut() {
                        *first = format!("{pad}/\\ {}", first.trim_start());
                    }
                    out.extend(written);
                }
            }
            Formula::Exists(bound, body) => {
                out.push(format!("{pad}\\E {bound} :"));
                body.lines(indent + 4, out);
            }
        }
    }
}

/// How a contract's names are written where it is read.
struct Reading<'r> {
    /// The parameters it reads by name.
    params: BTreeSet<&'r str>,
    /// The abstract state's fields it reads by name: an operation's contract
    /// reads them, the init's none.
    state: BTreeSet<&'r str>,
    /// The world state before the call and after it.
    world_before: &'static str,
    world_after: &'static str,
}

/// The writer of one seam's module: the domains, constants and operators its
/// contracts and types need, gathered as the module is written so that each
/// is defined once and before what names it.
struct Writer<'m> {
    seam: &'m SeamModel,
    enums: &'m BTreeMap<String, Enumeration>,
    /// The domains of scalar types (`Uint8Values`, `TxResultValues`), by name.
    scalars: BTreeMap<String, String>,
    /// The domains of byte strings, by bound.
    byte_strings: BTreeSet<u32>,
    /// The domains of fixed arrays, by name, each over a scalar domain.
    arrays: BTreeMap<String, String>,
    /// An integer type was explored.
    ints: bool,
    /// The integers the initial values write.
    initial_ints: BTreeSet<i128>,
    /// A contract divides, or takes a remainder.
    quotient: bool,
    remainder: bool,
}

impl<'m> Writer<'m> {
    fn new(seam: &'m SeamModel, enums: &'m BTreeMap<String, Enumeration>) -> Self {
        Self {
            seam,
            enums,
            scalars: BTreeMap::new(),
            byte_strings: BTreeSet::new(),
            arrays: BTreeMap::new(),
            ints: false,
            initial_ints: BTreeSet::new(),
            quotient: false,
            remainder: false,
        }
    }

    /// The refusal of the module, `why` completing "its contract module".
    fn refused(&self, why: impl std::fmt::Display) -> ForgeError {
        GenerateError::unsupported_at(
            format!(
                "seam '{}': its contract module (docs/adr/0170, D4) {why}",
                self.seam.name
            ),
            self.seam.source_location.clone(),
        )
        .into()
    }

    /// The name of a scalar type in the names of its domains: `Bool`, `Uint8`,
    /// or the enumeration's alias (`TxResult`).
    fn stem(&self, ty: &ValueType) -> Result<String, ForgeError> {
        match ty {
            TypeOf::Scalar(SceType::Bool) => Ok("Bool".to_string()),
            TypeOf::Scalar(SceType::Enum(reference)) => Ok(to_pascal_case(reference.alias.clone())),
            TypeOf::Scalar(scalar) if scalar.int_value_range().is_some() => {
                Ok(to_pascal_case(scalar.as_attr()))
            }
            other => Err(self.refused(format!("has no domain of the type `{other}`"))),
        }
    }

    /// The set a value of `ty` is explored over, defined once in the module.
    fn domain(&mut self, ty: &ValueType) -> Result<String, ForgeError> {
        match ty {
            TypeOf::Scalar(SceType::Bool) => Ok("BOOLEAN".to_string()),
            TypeOf::Scalar(SceType::Enum(reference)) => {
                let Some(enumeration) = self.enums.get(&reference.alias) else {
                    return Err(
                        self.refused(format!("cannot read the enumeration `{}`", reference.alias))
                    );
                };
                let values: Vec<String> =
                    enumeration.variants.iter().map(|v| tla_string(v)).collect();
                let name = format!("{}Values", self.stem(ty)?);
                self.scalars
                    .insert(name.clone(), format!("{{{}}}", values.join(", ")));
                Ok(name)
            }
            TypeOf::Scalar(scalar) => {
                let Some((low, high)) = scalar.int_value_range() else {
                    return Err(self.refused(format!("has no domain of the type `{ty}`")));
                };
                self.ints = true;
                // A side of the range past TLC's integers bounds nothing a
                // value of IntValues can be.
                let mut sides = Vec::with_capacity(2);
                if low >= TLC_INT_MIN {
                    sides.push(format!("{low} =< v"));
                }
                if high <= TLC_INT_MAX {
                    sides.push(format!("v =< {high}"));
                }
                let definition = if sides.is_empty() {
                    INT_VALUES.to_string()
                } else {
                    format!("{{v \\in {INT_VALUES} : {}}}", sides.join(" /\\ "))
                };
                let name = format!("{}Values", self.stem(ty)?);
                self.scalars.insert(name.clone(), definition);
                Ok(name)
            }
            TypeOf::Bytes { max } => {
                self.byte_strings.insert(max.max);
                Ok(format!("Bytes{}", max.max))
            }
            TypeOf::List { elem, max } => {
                let over = self.domain(elem)?;
                let name = format!("{}Array{}", self.stem(elem)?, max.max);
                self.arrays
                    .insert(name.clone(), format!("[1..{} -> {over}]", max.max));
                Ok(name)
            }
            other => Err(self.refused(format!("has no domain of the type `{other}`"))),
        }
    }

    /// The domain of a parameter's or a result's type, which in an operation
    /// and the init is a value type.
    fn value_domain(&mut self, ty: &SeamType) -> Result<String, ForgeError> {
        match ty.value() {
            Some(value) => self.domain(value),
            None => Err(self.refused(format!("has no domain of the type `{ty}`"))),
        }
    }

    /// An integer a TLA+ module TLC runs may write.
    fn number(&self, value: i128) -> Result<String, ForgeError> {
        if (TLC_INT_MIN..=TLC_INT_MAX).contains(&value) {
            Ok(value.to_string())
        } else {
            Err(self.refused(format!(
                "cannot write `{value}`, an integer outside the ones TLC holds"
            )))
        }
    }

    /// An initial value as a TLA+ value; each integer it writes is one the
    /// configuration explores.
    fn literal(&mut self, literal: &SeamLiteral) -> Result<String, ForgeError> {
        Ok(match literal {
            SeamLiteral::Bool(true) => "TRUE".to_string(),
            SeamLiteral::Bool(false) => "FALSE".to_string(),
            SeamLiteral::Int(value) => {
                let written = self.number(*value)?;
                self.initial_ints.insert(*value);
                written
            }
            SeamLiteral::Variant(variant) => tla_string(variant),
            SeamLiteral::EmptyBytes => "<<>>".to_string(),
            SeamLiteral::Array(items) => {
                let mut written = Vec::with_capacity(items.len());
                for item in items {
                    written.push(self.literal(item)?);
                }
                format!("<<{}>>", written.join(", "))
            }
        })
    }

    /// The record of `fields`' initial values.
    fn initial(&mut self, fields: &[SeamField]) -> Result<String, ForgeError> {
        let mut written = Vec::with_capacity(fields.len());
        for field in fields {
            if !is_tla_identifier(&field.name) {
                return Err(self.refused(format!(
                    "cannot name the field `{}`, a word TLA+ keeps",
                    field.name
                )));
            }
            written.push(format!(
                "{} |-> {}",
                field.name,
                self.literal(&field.initial)?
            ));
        }
        Ok(format!("[{}]", written.join(", ")))
    }

    /// The step of one record variable: `unchanged` where no field is named,
    /// and otherwise `after` chosen among the records whose named fields are
    /// any value of their type and whose every other field is the one of
    /// `before`.
    fn frame(
        &mut self,
        after: &str,
        before: &str,
        fields: &[SeamField],
        named: &BTreeSet<String>,
        unchanged: String,
    ) -> Result<Formula, ForgeError> {
        if named.is_empty() {
            return Ok(Formula::Line(unchanged));
        }
        let mut written = Vec::with_capacity(fields.len());
        for field in fields {
            let over = if named.contains(&field.name) {
                self.domain(&field.sce_type)?
            } else {
                format!("{{{before}.{}}}", field.name)
            };
            written.push(format!("{} : {over}", field.name));
        }
        Ok(Formula::Line(format!(
            "{after} \\in [{}]",
            written.join(", ")
        )))
    }

    /// The bindings of `params`, each over its domain.
    fn bindings(&mut self, params: &[SeamParam]) -> Result<Vec<String>, ForgeError> {
        let mut bound = Vec::with_capacity(params.len());
        for param in params {
            bound.push(format!(
                "{} \\in {}",
                param.name,
                self.value_domain(&param.sce_type)?
            ));
        }
        Ok(bound)
    }

    /// `clause` as a formula, read before the call or after it.
    fn condition(
        &mut self,
        clause: &ContractClause,
        reading: &Reading<'_>,
        after: bool,
    ) -> Result<Formula, ForgeError> {
        let tree = parse_to_ast(&clause.cond)
            .map_err(|_| self.refused(format!("cannot read the condition `{}`", clause.cond)))?;
        Ok(Formula::Line(self.term(
            &tree,
            reading,
            after,
            &clause.cond,
        )?))
    }

    /// `node` where it is an operand: in parentheses unless it is one token
    /// or an application, so no precedence of TLA+ regroups it.
    fn operand(
        &mut self,
        node: &TypedExpr,
        reading: &Reading<'_>,
        after: bool,
        cond: &str,
    ) -> Result<String, ForgeError> {
        let written = self.term(node, reading, after, cond)?;
        Ok(if compound(node) {
            format!("({written})")
        } else {
            written
        })
    }

    /// `node` as a TLA+ expression, the values the call changes read after
    /// it where `after` says so, and before it inside `old`.
    fn term(
        &mut self,
        node: &TypedExpr,
        reading: &Reading<'_>,
        after: bool,
        cond: &str,
    ) -> Result<String, ForgeError> {
        let untranslated = |writer: &Self, what: &str| {
            let written = node
                .span
                .clone()
                .and_then(|span| cond.get(span))
                .unwrap_or(cond);
            writer.refused(format!(
                "has no translation of {what} in `{}`",
                written.split_whitespace().collect::<Vec<_>>().join(" ")
            ))
        };
        match &node.kind {
            ExprKind::BoolLit(true) => Ok("TRUE".to_string()),
            ExprKind::BoolLit(false) => Ok("FALSE".to_string()),
            ExprKind::NumberLit(text) => match parse_int_literal(text) {
                Some(value) => self.number(value),
                None => Err(untranslated(self, "a number that is no integer")),
            },
            ExprKind::Ident(name) if name == RESULT => Ok(RESULT.to_string()),
            ExprKind::Ident(name) if reading.params.contains(name.as_str()) => Ok(name.clone()),
            ExprKind::Ident(name) if reading.state.contains(name.as_str()) => {
                Ok(format!("{}.{name}", if after { "state'" } else { "state" }))
            }
            ExprKind::Member { object, property } => match &object.kind {
                ExprKind::Ident(name) if name == WORLD => Ok(format!(
                    "{}.{property}",
                    if after {
                        reading.world_after
                    } else {
                        reading.world_before
                    }
                )),
                ExprKind::Ident(alias) if self.enums.contains_key(alias) => {
                    Ok(tla_string(property))
                }
                _ => Err(untranslated(self, "a member")),
            },
            ExprKind::Index { object, index } => Ok(format!(
                "{}[{} + 1]",
                self.operand(object, reading, after, cond)?,
                self.operand(index, reading, after, cond)?
            )),
            ExprKind::Call { callee, args, .. } => {
                let ExprKind::Ident(function) = &callee.kind else {
                    return Err(untranslated(self, "a call"));
                };
                match (function.as_str(), args.as_slice()) {
                    (OLD, [value]) => self.term(value, reading, false, cond),
                    (LEN, [bytes]) => {
                        Ok(format!("Len({})", self.term(bytes, reading, after, cond)?))
                    }
                    (SLICE, [bytes, from, to]) => Ok(format!(
                        "SubSeq({}, {} + 1, {})",
                        self.term(bytes, reading, after, cond)?,
                        self.operand(from, reading, after, cond)?,
                        self.term(to, reading, after, cond)?
                    )),
                    _ => Err(untranslated(self, &format!("the call `{function}`"))),
                }
            }
            ExprKind::Unary { op, operand } => match op {
                UnaryOp::Pos => self.term(operand, reading, after, cond),
                UnaryOp::Neg => Ok(format!("-{}", self.operand(operand, reading, after, cond)?)),
                UnaryOp::Not => Ok(format!("~{}", self.operand(operand, reading, after, cond)?)),
                UnaryOp::BitNot => Err(untranslated(self, "`~`")),
            },
            ExprKind::Binary { op, left, right } => {
                let symbol = match op {
                    BinOp::Div | BinOp::Mod => {
                        // The expression language's quotient is truncated
                        // toward zero, and TLA+'s \div floors: each is
                        // written through the operator the module defines.
                        self.quotient = true;
                        let function = if *op == BinOp::Mod {
                            self.remainder = true;
                            "Rem"
                        } else {
                            "Quot"
                        };
                        return Ok(format!(
                            "{function}({}, {})",
                            self.term(left, reading, after, cond)?,
                            self.term(right, reading, after, cond)?
                        ));
                    }
                    BinOp::Add => "+",
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                    BinOp::StrictEq => "=",
                    BinOp::StrictNeq => "#",
                    BinOp::Lt => "<",
                    BinOp::Gt => ">",
                    BinOp::LtEq => "=<",
                    BinOp::GtEq => ">=",
                    BinOp::And => "/\\",
                    BinOp::Or => "\\/",
                    other => {
                        return Err(untranslated(self, &format!("`{}`", other.token())));
                    }
                };
                Ok(format!(
                    "{} {symbol} {}",
                    self.operand(left, reading, after, cond)?,
                    self.operand(right, reading, after, cond)?
                ))
            }
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            } => Ok(format!(
                "IF {} THEN {} ELSE {}",
                self.operand(condition, reading, after, cond)?,
                self.operand(consequent, reading, after, cond)?,
                self.operand(alternate, reading, after, cond)?
            )),
            _ => Err(untranslated(self, "a construct")),
        }
    }

    /// The fields `clauses` name outside `old`: of the abstract state (named by
    /// `reading`'s fields) and of the world.
    fn named(
        &self,
        clauses: &[ContractClause],
        reading: &Reading<'_>,
    ) -> Result<(BTreeSet<String>, BTreeSet<String>), ForgeError> {
        let mut state = BTreeSet::new();
        let mut world = BTreeSet::new();
        for clause in clauses {
            let tree = parse_to_ast(&clause.cond).map_err(|_| {
                self.refused(format!("cannot read the condition `{}`", clause.cond))
            })?;
            self.collect(&tree, reading, &mut state, &mut world);
        }
        Ok((state, world))
    }

    fn collect(
        &self,
        node: &TypedExpr,
        reading: &Reading<'_>,
        state: &mut BTreeSet<String>,
        world: &mut BTreeSet<String>,
    ) {
        match &node.kind {
            ExprKind::Call { callee, .. } if is_old(callee) => {}
            ExprKind::Ident(name)
                if reading.state.contains(name.as_str())
                    && !reading.params.contains(name.as_str()) =>
            {
                state.insert(name.clone());
            }
            ExprKind::Member { object, property } => match &object.kind {
                ExprKind::Ident(name) if name == WORLD => {
                    world.insert(property.clone());
                }
                ExprKind::Ident(alias) if self.enums.contains_key(alias) => {}
                _ => self.collect(object, reading, state, world),
            },
            _ => {
                for child in node.children() {
                    self.collect(child, reading, state, world);
                }
            }
        }
    }

    /// `Init`: the declared initial values, and the init's contract on its
    /// success.
    fn init(&mut self) -> Result<Formula, ForgeError> {
        let seam = self.seam;
        let mut conjuncts = Vec::new();
        if !seam.state.is_empty() {
            conjuncts.push(Formula::Line("state = StateInitial".to_string()));
        }
        let has_world = !seam.world.state.is_empty();
        let Some(init) = &seam.init else {
            if has_world {
                conjuncts.push(Formula::Line("world = WorldInitial".to_string()));
            }
            return Ok(Formula::all(conjuncts));
        };
        let reading = Reading {
            params: init.params.iter().map(|p| p.name.as_str()).collect(),
            state: BTreeSet::new(),
            world_before: "WorldInitial",
            world_after: "world",
        };
        let mut body = Vec::new();
        for clause in &init.requires {
            body.push(self.condition(clause, &reading, false)?);
        }
        let (_, named_world) = self.named(&init.ensures, &reading)?;
        let mut after = Vec::new();
        if has_world {
            after.push(self.frame(
                "world",
                "WorldInitial",
                &seam.world.state,
                &named_world,
                "world = WorldInitial".to_string(),
            )?);
        }
        if init.ensures.is_empty() {
            body.extend(after);
        } else {
            let success = init
                .result
                .enum_alias()
                .and_then(|alias| self.enums.get(alias))
                .map(|enumeration| successes(init, enumeration))
                .unwrap_or_default();
            let [success] = success.as_slice() else {
                return Err(self.refused("cannot name the success of the init"));
            };
            for clause in &init.ensures {
                after.push(self.condition(clause, &reading, true)?);
            }
            body.push(Formula::exists(
                vec![format!("{RESULT} \\in {{{}}}", tla_string(success))],
                Formula::all(after),
            ));
        }
        let bound = self.bindings(&init.params)?;
        conjuncts.push(Formula::exists(bound, Formula::all(body)));
        Ok(Formula::all(conjuncts))
    }

    /// The action of the operation at `index`.
    fn action(&mut self, index: usize) -> Result<Formula, ForgeError> {
        let seam = self.seam;
        let op = &seam.operations[index];
        let reading = Reading {
            params: op.params.iter().map(|p| p.name.as_str()).collect(),
            state: seam.state.iter().map(|f| f.name.as_str()).collect(),
            world_before: "world",
            world_after: "world'",
        };
        let mut body = Vec::new();
        for clause in &op.requires {
            body.push(self.condition(clause, &reading, false)?);
        }
        let (named_state, named_world) = self.named(&op.ensures, &reading)?;
        let mut after = Vec::new();
        if !seam.state.is_empty() {
            after.push(self.frame(
                "state'",
                "state",
                &seam.state,
                &named_state,
                "UNCHANGED state".to_string(),
            )?);
        }
        if !seam.world.state.is_empty() {
            after.push(self.frame(
                "world'",
                "world",
                &seam.world.state,
                &named_world,
                "UNCHANGED world".to_string(),
            )?);
        }
        for clause in &op.ensures {
            after.push(self.condition(clause, &reading, true)?);
        }
        match &op.result {
            Some(ty) => {
                let over = self.value_domain(ty)?;
                body.push(Formula::exists(
                    vec![format!("{RESULT} \\in {over}")],
                    Formula::all(after),
                ));
            }
            None => body.extend(after),
        }
        let bound = self.bindings(&op.params)?;
        Ok(Formula::exists(bound, Formula::all(body)))
    }

    /// The name of every operator the module defines, so that no name the
    /// module binds or defines for the seam is one of them twice.
    fn defined(&self) -> BTreeSet<String> {
        let mut defined: BTreeSet<String> = MODULE_NAMES
            .iter()
            .chain(STANDARD_NAMES.iter())
            .chain([BYTE_VALUES, MAX_BYTES_LENGTH, INT_VALUES].iter())
            .map(|name| name.to_string())
            .collect();
        defined.extend(self.scalars.keys().cloned());
        defined.extend(
            self.byte_strings
                .iter()
                .map(|bound| format!("Bytes{bound}")),
        );
        defined.extend(self.arrays.keys().cloned());
        defined
    }

    /// Hold each name the module writes for the seam to one TLA+ takes: the
    /// module's, each action's, distinct from every operator the module
    /// defines, and each parameter's, which a quantifier binds.
    fn hold_names(&self, module: &str, actions: &[String]) -> Result<(), ForgeError> {
        if !is_tla_identifier(module) || TAKEN_MODULE_NAMES.contains(&module) {
            return Err(self.refused(format!(
                "cannot be named `{module}`, a name TLA+ or its standard modules take"
            )));
        }
        let mut defined = self.defined();
        for (op, action) in self.seam.operations.iter().zip(actions) {
            if !is_tla_identifier(action) || !defined.insert(action.clone()) {
                return Err(self.refused(format!(
                    "cannot name the action of the operation `{}` `{action}`, a name \
                     the module or TLA+ takes",
                    op.name
                )));
            }
        }
        let params = self
            .seam
            .init
            .iter()
            .flat_map(|init| init.params.iter().map(|p| (p, "the init".to_string())))
            .chain(self.seam.operations.iter().flat_map(|op| {
                op.params
                    .iter()
                    .map(move |p| (p, format!("the operation `{}`", op.name)))
            }));
        for (param, of) in params {
            if !is_tla_identifier(&param.name) || defined.contains(&param.name) {
                return Err(self.refused(format!(
                    "cannot bind the parameter `{}` of {of}, a name the module or TLA+ \
                     takes",
                    param.name
                )));
            }
        }
        Ok(())
    }

    /// The module and its configuration.
    fn module(mut self, document: &str) -> Result<ContractModule, ForgeError> {
        let seam = self.seam;
        let module = to_pascal_case(seam.name.clone());
        let has_state = !seam.state.is_empty();
        let has_world = !seam.world.state.is_empty();
        let state_initial = if has_state {
            Some(self.initial(&seam.state)?)
        } else {
            None
        };
        let world_initial = if has_world {
            Some(self.initial(&seam.world.state)?)
        } else {
            None
        };
        let init = self.init()?;
        let mut actions = Vec::with_capacity(seam.operations.len());
        let mut formulas = Vec::with_capacity(seam.operations.len());
        for (index, op) in seam.operations.iter().enumerate() {
            actions.push(to_pascal_case(op.name.clone()));
            formulas.push(self.action(index)?);
        }
        self.hold_names(&module, &actions)?;

        let mut constants = Vec::new();
        if !self.byte_strings.is_empty() {
            constants.push(BYTE_VALUES);
            constants.push(MAX_BYTES_LENGTH);
        }
        if self.ints {
            constants.push(INT_VALUES);
        }
        let variables: Vec<&str> = [(has_state, "state"), (has_world, "world")]
            .into_iter()
            .filter_map(|(held, name)| held.then_some(name))
            .collect();

        let head = [
            format!("---- MODULE {module} ----"),
            format!(
                "\\* The contract module of the seam `{}` (docs/adr/0170, D4), written by",
                seam.name
            ),
            format!("\\* `sce-codegen contract-module {document}`, never by hand. Its"),
            "\\* states are the abstract states and world states the contract reaches,".to_string(),
            "\\* each operation an action of its precondition that chooses its result and"
                .to_string(),
            "\\* the fields its postcondition names and leaves every other field unchanged."
                .to_string(),
            "EXTENDS Integers, Sequences".to_string(),
        ];
        let mut paragraphs = vec![head.join("\n")];
        if !constants.is_empty() {
            paragraphs.push(format!("CONSTANTS {}", constants.join(", ")));
        }
        paragraphs.push(format!("VARIABLES {}", variables.join(", ")));
        paragraphs.push(format!("vars == <<{}>>", variables.join(", ")));
        if !self.byte_strings.is_empty() {
            paragraphs.push(format!(
                "\\* The byte strings of at most n bytes and of at most {MAX_BYTES_LENGTH},\n\
                 \\* each byte of {BYTE_VALUES}.\n\
                 BytesUpTo(n) ==\n    \
                 UNION {{[1..k -> {BYTE_VALUES}] : k \\in 0..(IF n < {MAX_BYTES_LENGTH} THEN n ELSE {MAX_BYTES_LENGTH})}}"
            ));
        }
        if self.quotient {
            paragraphs.push(
                "\\* The quotient of the expression language, truncated toward zero.\n\
                 Quot(a, b) ==\n    \
                 LET q == (IF a < 0 THEN -a ELSE a) \\div (IF b < 0 THEN -b ELSE b)\n    \
                 IN IF (a < 0) = (b < 0) THEN q ELSE -q"
                    .to_string(),
            );
        }
        if self.remainder {
            paragraphs.push(
                "\\* The remainder of the expression language, of the sign of a.\n\
                 Rem(a, b) == a - b * Quot(a, b)"
                    .to_string(),
            );
        }
        for (name, definition) in &self.scalars {
            paragraphs.push(format!("{name} == {definition}"));
        }
        for bound in &self.byte_strings {
            paragraphs.push(format!("Bytes{bound} == BytesUpTo({bound})"));
        }
        for (name, definition) in &self.arrays {
            paragraphs.push(format!("{name} == {definition}"));
        }
        if let Some(record) = state_initial {
            paragraphs.push(format!("StateInitial == {record}"));
        }
        if let Some(record) = world_initial {
            paragraphs.push(format!("WorldInitial == {record}"));
        }
        let what = if seam.init.is_some() {
            "\\* The declared initial values, and the init's contract on its success."
        } else {
            "\\* The declared initial values."
        };
        paragraphs.push(definition(what, "Init", &init));
        for ((op, action), formula) in seam.operations.iter().zip(&actions).zip(&formulas) {
            paragraphs.push(definition(
                &format!("\\* The operation `{}`.", op.name),
                action,
                formula,
            ));
        }
        paragraphs.push(match actions.as_slice() {
            [one] => format!("Next == {one}"),
            many => format!(
                "Next ==\n{}",
                many.iter()
                    .map(|action| format!("    \\/ {action}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
        });
        paragraphs.push("Spec == Init /\\ [][Next]_vars".to_string());
        let text = format!("{}\n====\n", paragraphs.join("\n\n"));

        let mut config = vec![
            format!(
                "\\* Every abstract state and world state the contract of the seam `{}` reaches",
                seam.name
            ),
            "\\* within these bounds (docs/adr/0170, the amendment of order step 2, item 10),"
                .to_string(),
            format!("\\* as `sce-codegen contract-module --config {document}` writes them."),
            "\\* It checks no property and no deadlock: TLC writes the states it reaches."
                .to_string(),
            "SPECIFICATION Spec".to_string(),
            "CHECK_DEADLOCK FALSE".to_string(),
        ];
        if !constants.is_empty() {
            config.push("CONSTANTS".to_string());
        }
        if !self.byte_strings.is_empty() {
            let bytes: Vec<String> = DEFAULT_BYTE_VALUES.iter().map(u8::to_string).collect();
            config.push(format!("    {BYTE_VALUES} = {{{}}}", bytes.join(", ")));
            config.push(format!(
                "    {MAX_BYTES_LENGTH} = {DEFAULT_MAX_BYTES_LENGTH}"
            ));
        }
        if self.ints {
            let ints: BTreeSet<i128> = DEFAULT_INT_VALUES
                .iter()
                .copied()
                .chain(self.initial_ints.iter().copied())
                .collect();
            let ints: Vec<String> = ints.iter().map(i128::to_string).collect();
            config.push(format!("    {INT_VALUES} = {{{}}}", ints.join(", ")));
        }
        Ok(ContractModule {
            module,
            text,
            config: format!("{}\n", config.join("\n")),
        })
    }
}

/// Whether `node`, written as an operand, needs parentheses: every
/// operation, every conditional, and a sign or a negation, which TLA+ binds
/// more loosely than the expression language does.
fn compound(node: &TypedExpr) -> bool {
    match &node.kind {
        // A quotient and a remainder are written as an application.
        ExprKind::Binary { op, .. } => !matches!(op, BinOp::Div | BinOp::Mod),
        ExprKind::Conditional { .. } => true,
        ExprKind::Unary { op, operand } => match op {
            UnaryOp::Pos => compound(operand),
            UnaryOp::Neg | UnaryOp::Not | UnaryOp::BitNot => true,
        },
        ExprKind::Call { callee, args, .. } => is_old(callee) && args.first().is_some_and(compound),
        _ => false,
    }
}

/// Whether `callee` names `old`.
fn is_old(callee: &TypedExpr) -> bool {
    matches!(&callee.kind, ExprKind::Ident(name) if name == OLD)
}

/// The definition `name == formula`, after the comment `what`.
fn definition(what: &str, name: &str, formula: &Formula) -> String {
    let mut lines = Vec::new();
    formula.lines(4, &mut lines);
    format!("{what}\n{name} ==\n{}", lines.join("\n"))
}
