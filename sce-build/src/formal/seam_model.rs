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
//! precondition, which chooses its result and the fields its frame lists, and
//! leaves every other field unchanged (the frame condition, Borgida,
//! Mylopoulos and Reiter 1995; docs/adr/0170, the amendment that states the
//! frame). A world call is no action: the contract of an operation says what
//! the world answers it.
//!
//! A byte string is explored over `ByteValues` and lengths up to
//! `MaxBytesLength`, a text as the byte string of its UTF-8 bytes, which a
//! contract copies, measures, slices and compares and never reads one of, so
//! the values of a byte stand for the values of every byte (Wolper's data
//! independence), and an integer over `IntValues` within its type's range,
//! constants of the configuration the run is given (Wolper, POPL 1986; Jackson,
//! "Software Abstractions", 2006, the small scope hypothesis). A run holds
//! within those bounds, and the bounds are the run's to raise. The module
//! defines the bounds it is explored at, `ExploredByteValues`,
//! `ExploredMaxBytesLength` and `ExploredIntValues`, and the configuration
//! binds each constant to its definition by name: a configuration of TLC names
//! constants and values of its own grammar, which holds no negative integer.
//!
//! A value that may be absent is explored as a sequence of no element or of
//! the one value it holds, `<<>>` or `<<v>>`, and a list of a count as a
//! sequence of its elements of lengths up to its bound and `MaxListLength`,
//! the bound of the configuration that the module defines as
//! `ExploredMaxListLength` (docs/adr/0170, the amendment for a value that may
//! be absent, item 5): `null` is `<<>>`, `x.value` the first element, `x ?? d`
//! that element or `d`, and a value that is never absent compared with one
//! that may be is the sequence of it.
//!
//! Where a statechart's model reads the contract of a call ([`CallReader`]),
//! a value that may be absent is the statechart's own, Values.tla's `Absent`
//! or `Present(v)`, and a list of a count the sequence of its elements, the
//! argument the chart gives (docs/adr/0212, the order of work, step 6): the
//! values a call carries are the ones the statechart holds, as a text is its
//! code points.
//!
//! Each construct of a contract is translated by one rule of [`Writer::term`];
//! one that has none (a bitwise operator) refuses the module by name, never a
//! module of part of the contract.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::document_model::{is_tla_identifier, tla_string, TAKEN_MODULE_NAMES};
use crate::filters::to_pascal_case;
use crate::forge::contract::{fields_in, path_named, OLD, RESULT};
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::expr::{
    dotted_path, parse_to_ast, BinOp, ExprKind, TypedExpr, UnaryOp, OPTIONAL_VALUE,
};
use crate::forge::model::{
    parse_int_literal, ContractClause, ForgeDocument, ParsedForge, SceType, SeamCall, SeamField,
    SeamFrame, SeamInit, SeamLiteral, SeamModel, SeamParam, SeamType,
};
use crate::forge::seam::{
    below_world, enumerations, fixed, realiased, result_records, successes, Below, Enumeration,
    ResultRecord, PULLED_CHANGES, PULLED_NEXT, PULLED_OUTCOME, PULL_CURSOR, PULL_OUTCOME_PULLED,
    SLICE, WORLD,
};
use crate::forge::value_type::{TypeOf, ValueType};

/// The constant of the values one byte is explored over.
pub const BYTE_VALUES: &str = "ByteValues";

/// The constant of the longest byte string explored.
pub const MAX_BYTES_LENGTH: &str = "MaxBytesLength";

/// The constant of the integers explored.
pub const INT_VALUES: &str = "IntValues";

/// The constant of the longest list of a count explored.
pub const MAX_LIST_LENGTH: &str = "MaxListLength";

/// The definition of the module the configuration binds [`BYTE_VALUES`] to.
const EXPLORED_BYTE_VALUES: &str = "ExploredByteValues";

/// The definition of the module the configuration binds
/// [`MAX_BYTES_LENGTH`] to.
const EXPLORED_MAX_BYTES_LENGTH: &str = "ExploredMaxBytesLength";

/// The definition of the module the configuration binds [`INT_VALUES`] to.
const EXPLORED_INT_VALUES: &str = "ExploredIntValues";

/// The definition of the module the configuration binds
/// [`MAX_LIST_LENGTH`] to.
const EXPLORED_MAX_LIST_LENGTH: &str = "ExploredMaxListLength";

/// The value of [`EXPLORED_BYTE_VALUES`]: two values of a byte, the
/// domain D4 explores a byte string over, since a contract only copies, slices
/// and compares one.
pub const DEFAULT_BYTE_VALUES: [u8; 2] = [0, 1];

/// The value of [`EXPLORED_MAX_BYTES_LENGTH`].
pub const DEFAULT_MAX_BYTES_LENGTH: u32 = 2;

/// The value of [`EXPLORED_MAX_LIST_LENGTH`]: a list of a count is explored
/// at none, one and two of its elements, the lengths at which a contract that
/// counts, indexes and compares one tells two lists apart (Jackson, "Software
/// Abstractions", 2006, the small scope hypothesis).
pub const DEFAULT_MAX_LIST_LENGTH: u32 = 2;

/// The integers around zero [`EXPLORED_INT_VALUES`] holds, beside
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
const MODULE_NAMES: [&str; 12] = [
    "state",
    "world",
    "vars",
    "Init",
    "Next",
    "Spec",
    "StateInitial",
    "WorldInitial",
    "BytesUpTo",
    "ListsUpTo",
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

/// The names a module whose world holds seams below defines (docs/adr/0170,
/// the amendment for the first seam written above another, item 2): the
/// world's states, the world before the init, and the state of a seam below a
/// start of it reads.
const STACKED_NAMES: [&str; 3] = ["Worlds", "WorldBefore", "Below"];

/// The contract module of the seam `parsed` holds, read from `document` (the
/// path the module names as its source), its enumerations read from
/// `base_dir`, over the seams `below` it (`forge::seam::belows`). `None`
/// for a document that is no seam, and for a seam of no abstract state and no
/// world state, whose contract is of its arguments alone and has no state to
/// explore.
pub(crate) fn write(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
    below: &[Below],
) -> Result<Option<ContractModule>, ForgeError> {
    let ForgeDocument::Seam(seam) = &parsed.document else {
        return Ok(None);
    };
    if seam.state.is_empty() && seam.world.state.is_empty() && !below.iter().any(holds_fields) {
        return Ok(None);
    }
    let enums = enumerations(parsed, base_dir);
    let mut writer = Writer::new(seam, &enums, below);
    writer.records = result_records(parsed, base_dir);
    writer.module(document).map(Some)
}

/// Whether the seam `one` below holds a field a contract above reads: of its
/// abstract state, of its world state, or of a seam below it. A seam below
/// that holds none is no part of the world's record.
fn holds_fields(one: &Below) -> bool {
    !one.model().state.is_empty() || world_holds_fields(one)
}

/// Whether the world state of the seam `one` below holds a field.
fn world_holds_fields(one: &Below) -> bool {
    !one.model().world.state.is_empty() || one.below().iter().any(holds_fields)
}

/// `name` behind `at`, or `name` alone where `at` is empty.
fn behind(at: &str, name: &str) -> String {
    if at.is_empty() {
        name.to_string()
    } else {
        format!("{at}.{name}")
    }
}

/// Whether a path of `named` lies inside the record at `path`.
fn named_inside(named: &BTreeSet<String>, path: &str) -> bool {
    let inside = format!("{path}.");
    named.iter().any(|name| name.starts_with(&inside))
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
    /// What a parameter's name is written behind: nothing where a quantifier
    /// binds it, the record of the arguments where a statechart's call gives
    /// them (`args.`).
    args: &'r str,
    /// The abstract state's fields it reads by name: an operation's contract
    /// reads them, the init's none.
    state: BTreeSet<&'r str>,
    /// The abstract state before the call and after it.
    state_before: &'r str,
    state_after: &'r str,
    /// The world state before the call and after it.
    world_before: &'r str,
    world_after: &'r str,
    /// What `result` is written as.
    result: &'r str,
    /// The names it reads a value that may be absent by
    /// ([`Writer::optional_names`]): a parameter and a field of the abstract
    /// state by its name, a field of the world by its path (`world.<field>`),
    /// `result`, and a field of a record the operation answers
    /// (`result.<field>`).
    optional: BTreeSet<String>,
}

/// The writer of one seam's module: the domains, constants and operators its
/// contracts and types need, gathered as the module is written so that each
/// is defined once and before what names it.
struct Writer<'m> {
    seam: &'m SeamModel,
    enums: &'m BTreeMap<String, Enumeration>,
    /// The seams below the seam, whose states are part of its world.
    below: &'m [Below],
    /// The enumerations of the contract being translated, by the aliases it
    /// names them by: the seam's, or a seam's below it.
    vocabulary: &'m BTreeMap<String, Enumeration>,
    /// Where the contract being translated is a seam's below, the alias of
    /// this seam each enumeration it names is read by.
    realias: Option<&'m BTreeMap<String, String>>,
    /// The operators the seams below define, and the names a module of them
    /// defines.
    below_names: BTreeSet<String>,
    /// The domains of scalar types (`Uint8Values`, `TxResultValues`), by name.
    scalars: BTreeMap<String, String>,
    /// The domains of byte strings, by bound.
    byte_strings: BTreeSet<u32>,
    /// The domains of fixed arrays, of lists of a count and of values that
    /// may be absent, by name, each over the domain of its element.
    arrays: BTreeMap<String, String>,
    /// The type of each of [`Self::arrays`], as Apalache's type system writes
    /// it, where a statechart's model reads the contract ([`CallReader`]),
    /// which states the type of every definition it writes.
    array_types: BTreeMap<String, String>,
    /// A list of a count was explored.
    lists: bool,
    /// An integer type was explored.
    ints: bool,
    /// The integers the initial values write.
    initial_ints: BTreeSet<i128>,
    /// A contract divides, or takes a remainder.
    quotient: bool,
    remainder: bool,
    /// What the name of each operator the translation defines begins with:
    /// nothing in a seam's contract module, a prefix of the seam's own in a
    /// statechart's model that calls it ([`CallReader`]).
    prefix: String,
    /// The records the seam's operations answer, by alias (docs/adr/0170, the
    /// amendment in order step 5); empty where none is read.
    records: BTreeMap<String, ResultRecord>,
    /// Whether a statechart's model reads the contract ([`CallReader`]): a
    /// text is then its code points, as the statechart's model holds it
    /// (docs/adr/0156, D17), and a function of the world is applied.
    call: bool,
    /// The bounds of the texts read as code points.
    texts: BTreeSet<u32>,
    /// What a contract read for a call names as a text, by its name or its
    /// path: a parameter, `result` or a field of it, a field of the abstract
    /// state, or a path of the world.
    call_texts: BTreeSet<String>,
    /// What a contract read for a call names as a list of texts, by its name
    /// or its path: an element of one is a text ([`Self::is_text`]).
    call_text_lists: BTreeSet<String>,
    /// What the value of an application of a function of the world is written
    /// behind, `<applied>.a<k>`, where a call is read.
    applied: String,
    /// Each application of a function of the world the clauses read so far
    /// for one call make, in the order read.
    applications: Vec<Application>,
}

/// One application of a function of the world a postcondition of an
/// operation makes, as a statechart's model reads a call of it
/// (docs/adr/0170, the amendment of 2026-12-07, item 8): the function, its
/// arguments as a tuple, and the set and the type its answer is of. The
/// model holds each function as the graph of its answers so far, a partial
/// function that an application to arguments it holds no answer of extends
/// with an answer of any value (a random oracle sampled lazily), so equal
/// arguments are always answered alike.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Application {
    pub(crate) function: String,
    pub(crate) args: String,
    pub(crate) domain: String,
    pub(crate) ty: String,
}

impl<'m> Writer<'m> {
    fn new(
        seam: &'m SeamModel,
        enums: &'m BTreeMap<String, Enumeration>,
        below: &'m [Below],
    ) -> Self {
        Self {
            seam,
            enums,
            below,
            vocabulary: enums,
            realias: None,
            below_names: BTreeSet::new(),
            scalars: BTreeMap::new(),
            byte_strings: BTreeSet::new(),
            arrays: BTreeMap::new(),
            array_types: BTreeMap::new(),
            lists: false,
            ints: false,
            initial_ints: BTreeSet::new(),
            quotient: false,
            remainder: false,
            prefix: String::new(),
            records: BTreeMap::new(),
            call: false,
            texts: BTreeSet::new(),
            call_texts: BTreeSet::new(),
            call_text_lists: BTreeSet::new(),
            applied: String::new(),
            applications: Vec::new(),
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

    /// The value that is absent: the statechart's `Absent` where its model
    /// reads a call, and the sequence of no element in the contract module.
    fn absent(&self) -> &'static str {
        if self.call {
            "Absent"
        } else {
            "<<>>"
        }
    }

    /// `value`, a value that is never absent, where a value that may be is
    /// read: `Present(value)` where a statechart's model reads a call, and the
    /// sequence of it in the contract module.
    fn present(&self, value: &str) -> String {
        if self.call {
            format!("Present({value})")
        } else {
            format!("<<{value}>>")
        }
    }

    /// The value `optional`, a value that may be absent written as an
    /// operand, holds where it is present: the value of its variant where a
    /// statechart's model reads a call, and the one element of its sequence
    /// in the contract module.
    fn held_value(&self, optional: &str) -> String {
        if self.call {
            format!("VariantGetUnsafe(\"Present\", {optional})")
        } else {
            format!("{optional}[1]")
        }
    }

    /// The name of a scalar type in the names of its domains: `Bool`, `Uint8`,
    /// or the enumeration's alias (`TxResult`); and of a byte string or a text,
    /// an element of a list of a count, the name of its own domain (`Bytes8`,
    /// and `Text8` where a statechart's model reads a call, which explores a
    /// text apart from a byte string).
    fn stem(&self, ty: &ValueType) -> Result<String, ForgeError> {
        match ty {
            TypeOf::Text { max } | TypeOf::Regexp { max } if self.call => {
                Ok(format!("Text{}", max.max))
            }
            TypeOf::Bytes { max } | TypeOf::Text { max } | TypeOf::Regexp { max } => {
                Ok(format!("Bytes{}", max.max))
            }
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
                let name = format!("{}{}Values", self.prefix, self.stem(ty)?);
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
                let name = format!("{}{}Values", self.prefix, self.stem(ty)?);
                self.scalars.insert(name.clone(), definition);
                Ok(name)
            }
            // A text a statechart's model reads is its code points, of at
            // most the bound's UTF-8 bytes; in the contract module it is the
            // byte string of its UTF-8 bytes.
            TypeOf::Text { max } | TypeOf::Regexp { max } if self.call => {
                self.texts.insert(max.max);
                Ok(format!("{}Text{}", self.prefix, max.max))
            }
            TypeOf::Bytes { max } | TypeOf::Text { max } | TypeOf::Regexp { max } => {
                self.byte_strings.insert(max.max);
                Ok(format!("{}Bytes{}", self.prefix, max.max))
            }
            // A list of a count a statechart's model of a call holds is an
            // argument the chart gives, which is never explored: no call
            // answers one (`crate::forge::seam_call::carried`), and no field
            // of the seam's state, its world or a record it answers holds one.
            TypeOf::List { max, .. } if self.call && !fixed(max) => Err(self.refused(format!(
                "explores the list `{ty}`, which the model of a call of the seam takes as the \
                 chart gives it and explores no domain of"
            ))),
            // A list of a count: the sequences of its elements of each length
            // up to its bound and the bound the run explores lists at.
            TypeOf::List { elem, max } if !fixed(max) => {
                let over = self.domain(elem)?;
                self.lists = true;
                let name = format!("{}{}List{}", self.prefix, self.stem(elem)?, max.max);
                self.arrays
                    .insert(name.clone(), format!("ListsUpTo({over}, {})", max.max));
                Ok(name)
            }
            // A value that may be absent: the sequence of no element, and the
            // sequence of each value it may hold; where a statechart's model
            // reads a call, `Absent` and `Present` of each value.
            TypeOf::Optional { elem } => {
                let over = self.domain(elem)?;
                let name = format!("{}{}Optional", self.prefix, self.stem(elem)?);
                if self.call {
                    self.array_types
                        .insert(name.clone(), format!("Set({})", self.snowcat_of(ty)?));
                }
                let definition = format!(
                    "{{{}}} \\cup {{{} : v \\in {over}}}",
                    self.absent(),
                    self.present("v")
                );
                self.arrays.insert(name.clone(), definition);
                Ok(name)
            }
            // A fixed array is a function of its indices, which no model of a
            // call holds ([`held_in_a_call`]).
            TypeOf::List { .. } if self.call => Err(self.refused(format!(
                "has the fixed array `{ty}`, which the model of a call of the seam does not hold"
            ))),
            TypeOf::List { elem, max } => {
                let over = self.domain(elem)?;
                let name = format!("{}{}Array{}", self.prefix, self.stem(elem)?, max.max);
                self.arrays
                    .insert(name.clone(), format!("[1..{} -> {over}]", max.max));
                Ok(name)
            }
            // A record an operation answers is explored over the records of
            // its fields' domains, `[f : D, ..]` (the amendment in order
            // step 5).
            TypeOf::Record { alias } => {
                let Some(record) = self.records.get(alias).cloned() else {
                    return Err(self.refused(format!("cannot read the record `{alias}`")));
                };
                let mut fields = Vec::with_capacity(record.fields.len());
                for (field, ty) in &record.fields {
                    if !is_tla_identifier(field) {
                        return Err(self.refused(format!(
                            "cannot name the field `{field}` of the record `{alias}`, which is \
                             no TLA+ identifier"
                        )));
                    }
                    fields.push(format!("{field} : {}", self.domain(ty)?));
                }
                Ok(format!("[{}]", fields.join(", ")))
            }
            other => Err(self.refused(format!("has no domain of the type `{other}`"))),
        }
    }

    /// The domain of a parameter's or a result's type, which in an operation
    /// and the init is a value type.
    fn value_domain(&mut self, ty: &SeamType) -> Result<String, ForgeError> {
        match (ty.value(), self.realias) {
            (Some(value), Some(aliases)) => self.below_domain(value, aliases),
            (Some(value), None) => self.domain(value),
            (None, _) => Err(self.refused(format!("has no domain of the type `{ty}`"))),
        }
    }

    /// The domain of `ty`, a type of a seam below, its enumerations read by
    /// the aliases `aliases` gives them in this seam.
    fn below_domain(
        &mut self,
        ty: &ValueType,
        aliases: &BTreeMap<String, String>,
    ) -> Result<String, ForgeError> {
        if let Some(alias) = ty
            .enum_aliases()
            .into_iter()
            .find(|alias| !aliases.contains_key(*alias))
        {
            return Err(self.refused(format!(
                "cannot name the enumeration `{alias}` of a seam below by an alias of this \
                 seam; import its document here too"
            )));
        }
        self.domain(&realiased(ty, aliases))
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

    /// An initial value of `ty` as a TLA+ value; each integer it writes is
    /// one the configuration explores. A value that may be absent is the
    /// sequence of no element, or of the value it starts with.
    fn literal(&mut self, literal: &SeamLiteral, ty: &ValueType) -> Result<String, ForgeError> {
        if let TypeOf::Optional { elem } = ty {
            return Ok(match literal {
                SeamLiteral::Null => "<<>>".to_string(),
                present => format!("<<{}>>", self.literal(present, elem)?),
            });
        }
        Ok(match literal {
            SeamLiteral::Bool(true) => "TRUE".to_string(),
            SeamLiteral::Bool(false) => "FALSE".to_string(),
            SeamLiteral::Int(value) => {
                let written = self.number(*value)?;
                self.initial_ints.insert(*value);
                written
            }
            SeamLiteral::Variant(variant) => tla_string(variant),
            SeamLiteral::EmptyBytes | SeamLiteral::EmptyText | SeamLiteral::Null => {
                "<<>>".to_string()
            }
            SeamLiteral::Array(items) => {
                let element = match ty {
                    TypeOf::List { elem, .. } => elem.as_ref(),
                    other => other,
                };
                let mut written = Vec::with_capacity(items.len());
                for item in items {
                    written.push(self.literal(item, element)?);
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
                self.literal(&field.initial, &field.sce_type)?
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

    /// The step of the world record: `unchanged` where no field is named, and
    /// otherwise `after` chosen among the records whose named fields are any
    /// value of their type, and whose every other field, and every field of a
    /// seam below that no path names, is the one of `before`.
    fn world_frame(
        &mut self,
        after: &str,
        before: &str,
        named: &BTreeSet<String>,
        unchanged: String,
    ) -> Result<Formula, ForgeError> {
        if named.is_empty() {
            return Ok(Formula::Line(unchanged));
        }
        let set = self.record_set(before, "", "", None, named)?;
        Ok(Formula::Line(format!("{after} \\in {set}")))
    }

    /// The set of records of a world state a step leaves at `before`, the
    /// record at `at` of the paths `named` names: the world state of this seam
    /// where `of` is none, else of the seam `of` below, whose operators are
    /// named by `stem`. A field a path names is any value of its type; a seam
    /// below that a path names whole is any of its states, one no path names
    /// inside is as it was, and any other is written field by field.
    fn record_set(
        &mut self,
        before: &str,
        at: &str,
        stem: &str,
        of: Option<&'m Below>,
        named: &BTreeSet<String>,
    ) -> Result<String, ForgeError> {
        let (fields, below, aliases) = match of {
            Some(one) => (
                one.model().world.state.as_slice(),
                one.below(),
                Some(&one.above_aliases),
            ),
            None => (self.seam.world.state.as_slice(), self.below, None),
        };
        let mut written = Vec::with_capacity(fields.len() + below.len());
        for field in fields {
            let over = if path_named(named, &behind(at, &field.name)) {
                match aliases {
                    Some(aliases) => self.below_domain(&field.sce_type, aliases)?,
                    None => self.domain(&field.sce_type)?,
                }
            } else {
                format!("{{{before}.{}}}", field.name)
            };
            written.push(format!("{} : {over}", field.name));
        }
        for one in below.iter().filter(|one| holds_fields(one)) {
            let path = behind(at, &one.alias);
            let one_stem = format!("{stem}{}", to_pascal_case(one.alias.clone()));
            let place = format!("{before}.{}", one.alias);
            let over = if path_named(named, &path) {
                format!("{one_stem}States")
            } else if named_inside(named, &path) {
                self.below_set(one, &place, &path, &one_stem, named)?
            } else {
                format!("{{{place}}}")
            };
            written.push(format!("{} : {over}", one.alias));
        }
        Ok(format!("[{}]", written.join(", ")))
    }

    /// The set of states of the seam `one` below, at `place` before the step
    /// and at `path` among the paths `named` names, a path inside it named.
    fn below_set(
        &mut self,
        one: &'m Below,
        place: &str,
        path: &str,
        stem: &str,
        named: &BTreeSet<String>,
    ) -> Result<String, ForgeError> {
        let mut written = Vec::with_capacity(one.model().state.len() + 1);
        for field in &one.model().state {
            let over = if path_named(named, &format!("{path}.{}", field.name)) {
                self.below_domain(&field.sce_type, &one.above_aliases)?
            } else {
                format!("{{{place}.{}}}", field.name)
            };
            written.push(format!("{} : {over}", field.name));
        }
        if world_holds_fields(one) {
            let world_path = format!("{path}.{WORLD}");
            let world_place = format!("{place}.{WORLD}");
            let over = if path_named(named, &world_path) {
                format!("{stem}Worlds")
            } else if named_inside(named, &world_path) {
                self.record_set(&world_place, &world_path, stem, Some(one), named)?
            } else {
                format!("{{{world_place}}}")
            };
            written.push(format!("{WORLD} : {over}"));
        }
        Ok(format!("[{}]", written.join(", ")))
    }

    /// The record of the world state of this seam where `of` is none, else of
    /// the seam `of` below, whose operators are named by `stem`: each field
    /// over its type, each seam below over its states.
    fn world_domain(&mut self, stem: &str, of: Option<&'m Below>) -> Result<String, ForgeError> {
        let (fields, below, aliases) = match of {
            Some(one) => (
                one.model().world.state.as_slice(),
                one.below(),
                Some(&one.above_aliases),
            ),
            None => (self.seam.world.state.as_slice(), self.below, None),
        };
        let mut written = Vec::with_capacity(fields.len() + below.len());
        for field in fields {
            self.hold_field(&field.name)?;
            let over = match aliases {
                Some(aliases) => self.below_domain(&field.sce_type, aliases)?,
                None => self.domain(&field.sce_type)?,
            };
            written.push(format!("{} : {over}", field.name));
        }
        for one in below.iter().filter(|one| holds_fields(one)) {
            written.push(format!(
                "{} : {stem}{}States",
                one.alias,
                to_pascal_case(one.alias.clone())
            ));
        }
        Ok(format!("[{}]", written.join(", ")))
    }

    /// Refuse a field or a seam below a record cannot be named by.
    fn hold_field(&self, name: &str) -> Result<(), ForgeError> {
        if is_tla_identifier(name) {
            Ok(())
        } else {
            Err(self.refused(format!("cannot name the field `{name}`, a word TLA+ keeps")))
        }
    }

    /// The conditions the world at `place` starts in: the world state of this
    /// seam where `of` is none, else of the seam `of` below, whose operators
    /// are named by `stem`. Each field is its declared initial value, and each
    /// seam below is in a state it starts in.
    fn world_start(
        &mut self,
        place: &str,
        stem: &str,
        of: Option<&'m Below>,
    ) -> Result<Vec<Formula>, ForgeError> {
        let (fields, below) = match of {
            Some(one) => (one.model().world.state.as_slice(), one.below()),
            None => (self.seam.world.state.as_slice(), self.below),
        };
        let mut conditions = Vec::with_capacity(fields.len() + below.len());
        for field in fields {
            conditions.push(Formula::Line(format!(
                "{place}.{} = {}",
                field.name,
                self.literal(&field.initial, &field.sce_type)?
            )));
        }
        for one in below.iter().filter(|one| holds_fields(one)) {
            conditions.push(Formula::Line(format!(
                "{stem}{}Start({place}.{})",
                to_pascal_case(one.alias.clone()),
                one.alias
            )));
        }
        Ok(conditions)
    }

    /// The definitions of the seams `below` a record whose operators are
    /// named by `stem` (docs/adr/0170, the amendment for the first seam
    /// written above another, item 2), each after the seams below it: its
    /// world states, its states, and the states it starts in.
    fn below_definitions(
        &mut self,
        below: &'m [Below],
        stem: &str,
        out: &mut Vec<String>,
    ) -> Result<(), ForgeError> {
        for one in below.iter().filter(|one| holds_fields(one)) {
            self.hold_field(&one.alias)?;
            let one_stem = format!("{stem}{}", to_pascal_case(one.alias.clone()));
            self.below_definitions(one.below(), &one_stem, out)?;
            let has_world = world_holds_fields(one);
            let mut names = vec![format!("{one_stem}States"), format!("{one_stem}Start")];
            if has_world {
                names.push(format!("{one_stem}Worlds"));
            }
            for name in names {
                if !self.below_names.insert(name.clone()) {
                    return Err(self.refused(format!(
                        "cannot name the operator `{name}` of the seam below `{}`, a name \
                         another seam below takes",
                        one.alias
                    )));
                }
            }
            let mut lines = vec![format!(
                "\\* The seam `{}` below, at `{}`: its states, and the states its init leaves.",
                one.model().name,
                one.alias
            )];
            let mut fields = Vec::with_capacity(one.model().state.len() + 1);
            for field in &one.model().state {
                self.hold_field(&field.name)?;
                fields.push(format!(
                    "{} : {}",
                    field.name,
                    self.below_domain(&field.sce_type, &one.above_aliases)?
                ));
            }
            if has_world {
                lines.push(format!(
                    "{one_stem}Worlds == {}",
                    self.world_domain(&one_stem, Some(one))?
                ));
                fields.push(format!("{WORLD} : {one_stem}Worlds"));
            }
            lines.push(format!("{one_stem}States == [{}]", fields.join(", ")));
            let start = self.below_start(one, &one_stem)?;
            let mut written = Vec::new();
            start.lines(4, &mut written);
            lines.push(format!("{one_stem}Start(Below) ==\n{}", written.join("\n")));
            out.push(lines.join("\n"));
        }
        Ok(())
    }

    /// The states the seam `one` below starts in, a formula of `Below`: each
    /// field of its abstract state its declared initial value, and its world
    /// state its declared one, or, where it has an init, one the init's
    /// contract admits on its success from that.
    fn below_start(&mut self, one: &'m Below, stem: &str) -> Result<Formula, ForgeError> {
        let model = one.model();
        let mut conditions = Vec::with_capacity(model.state.len() + 1);
        for field in &model.state {
            conditions.push(Formula::Line(format!(
                "Below.{} = {}",
                field.name,
                self.literal(&field.initial, &field.sce_type)?
            )));
        }
        let has_world = world_holds_fields(one);
        let Some(init) = &model.init else {
            if has_world {
                let place = format!("Below.{WORLD}");
                conditions.extend(self.world_start(&place, stem, Some(one))?);
            }
            return Ok(Formula::all(conditions));
        };
        // The init's contract names the seam below's enumerations by its own
        // aliases.
        let vocabulary = self.vocabulary;
        let realias = self.realias;
        self.vocabulary = &one.enums;
        self.realias = Some(&one.above_aliases);
        let contract = self.below_init(one, init, stem, has_world);
        self.vocabulary = vocabulary;
        self.realias = realias;
        conditions.push(contract?);
        Ok(Formula::all(conditions))
    }

    /// The init of the seam `one` below on its success, from a world state it
    /// starts in where it has one.
    fn below_init(
        &mut self,
        one: &'m Below,
        init: &'m SeamInit,
        stem: &str,
        has_world: bool,
    ) -> Result<Formula, ForgeError> {
        let reading = Reading {
            params: init.params.iter().map(|p| p.name.as_str()).collect(),
            args: "",
            state: BTreeSet::new(),
            state_before: "state",
            state_after: "state'",
            world_before: "WorldBefore",
            world_after: "Below.world",
            result: RESULT,
            optional: self.optional_names(
                one.model(),
                one.below(),
                &init.params,
                false,
                Some(&init.result),
            ),
        };
        let mut body = Vec::new();
        for clause in &init.requires {
            body.push(self.condition(clause, &reading, false)?);
        }
        let named_world = init.frame().world;
        let mut after = Vec::new();
        if has_world {
            if named_world.is_empty() {
                after.push(Formula::Line("Below.world = WorldBefore".to_string()));
            } else {
                let set = self.record_set("WorldBefore", "", stem, Some(one), &named_world)?;
                after.push(Formula::Line(format!("Below.world \\in {set}")));
            }
        }
        if init.ensures.is_empty() {
            body.extend(after);
        } else {
            let success = init
                .result
                .enum_alias()
                .and_then(|alias| one.enums.get(alias))
                .map(|enumeration| successes(init, enumeration))
                .unwrap_or_default();
            let [success] = success.as_slice() else {
                return Err(self.refused(format!(
                    "cannot name the success of the init of the seam below `{}`",
                    one.alias
                )));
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
        let contract = Formula::exists(bound, Formula::all(body));
        if !has_world {
            return Ok(contract);
        }
        let mut start = self.world_start("WorldBefore", stem, Some(one))?;
        start.push(contract);
        Ok(Formula::exists(
            vec![format!("WorldBefore \\in {stem}Worlds")],
            Formula::all(start),
        ))
    }

    /// The names a contract of `model`, over the seams `below` it, reads a
    /// value that may be absent by ([`Reading::optional`]): each of `params`,
    /// each field of the abstract state where `state` says the contract reads
    /// it, each field of the world and of the seams below by its path,
    /// `result`, and each field of a record the call answers.
    fn optional_names(
        &self,
        model: &SeamModel,
        below: &[Below],
        params: &[SeamParam],
        state: bool,
        result: Option<&SeamType>,
    ) -> BTreeSet<String> {
        let optional = |ty: &ValueType| matches!(ty, TypeOf::Optional { .. });
        let mut names: BTreeSet<String> = params
            .iter()
            .filter(|p| p.sce_type.value().is_some_and(optional))
            .map(|p| p.name.clone())
            .collect();
        if state {
            names.extend(
                model
                    .state
                    .iter()
                    .filter(|f| optional(&f.sce_type))
                    .map(|f| f.name.clone()),
            );
        }
        names.extend(
            model
                .world
                .state
                .iter()
                .filter(|f| optional(&f.sce_type))
                .map(|f| format!("{WORLD}.{}", f.name)),
        );
        let mut fields = Vec::new();
        let mut records = Vec::new();
        below_world(below, WORLD, &mut fields, &mut records);
        names.extend(
            fields
                .into_iter()
                .filter(|(_, ty)| optional(ty))
                .map(|(path, _)| path),
        );
        if result.and_then(SeamType::value).is_some_and(optional) {
            names.insert(RESULT.to_string());
        }
        if let Some(record) = result
            .and_then(SeamType::record_alias)
            .and_then(|alias| self.records.get(alias))
        {
            names.extend(
                record
                    .fields
                    .iter()
                    .filter(|(_, ty)| optional(ty))
                    .map(|(field, _)| format!("{RESULT}.{field}")),
            );
        }
        names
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
            ExprKind::Ident(name) if name == RESULT => Ok(reading.result.to_string()),
            ExprKind::Ident(name) if reading.params.contains(name.as_str()) => {
                Ok(format!("{}{name}", reading.args))
            }
            ExprKind::Ident(name) if reading.state.contains(name.as_str()) => Ok(format!(
                "{}.{name}",
                if after {
                    reading.state_after
                } else {
                    reading.state_before
                }
            )),
            ExprKind::NullLit => Ok(self.absent().to_string()),
            // The value a value that may be absent holds, `x.value`, which
            // the contract's typing admits where the clause has proven it
            // present ([`Self::held_value`]).
            ExprKind::Member { object, property }
                if property == OPTIONAL_VALUE && may_be_absent(object, reading) =>
            {
                let optional = self.operand(object, reading, after, cond)?;
                Ok(self.held_value(&optional))
            }
            ExprKind::Member { object, property } if names_the_result(&object.kind) => {
                // A field of a record the operation answers, `result.<field>`
                // (the amendment in order step 5).
                Ok(format!("{}.{property}", reading.result))
            }
            ExprKind::Member { object, property } => {
                // A field of the world, or of a seam below it, by its path:
                // `world.<field>`, `world.<alias>.world.<field>`.
                let world_path = dotted_path(node).and_then(|path| {
                    path.strip_prefix(WORLD)
                        .and_then(|rest| rest.strip_prefix('.'))
                        .map(str::to_string)
                });
                if let Some(path) = world_path {
                    return Ok(format!(
                        "{}.{path}",
                        if after {
                            reading.world_after
                        } else {
                            reading.world_before
                        }
                    ));
                }
                match &object.kind {
                    ExprKind::Ident(alias) if self.vocabulary.contains_key(alias) => {
                        Ok(tla_string(property))
                    }
                    _ => Err(untranslated(self, "a member")),
                }
            }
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
                    // A text a statechart's model reads is its code points, and
                    // its length is of its UTF-8 bytes, as every lane measures
                    // it (Values.tla's Utf8Length).
                    (LEN, [text]) if self.is_text(text) => Ok(format!(
                        "Utf8Length({})",
                        self.term(text, reading, after, cond)?
                    )),
                    (LEN, [bytes]) => {
                        Ok(format!("Len({})", self.term(bytes, reading, after, cond)?))
                    }
                    // A slice of a text counts its UTF-8 bytes, and the
                    // model of a call holds its code points.
                    (SLICE, [text, _, _]) if self.is_text(text) => Err(untranslated(
                        self,
                        "a slice of a text, whose offsets count UTF-8 bytes the model of a call \
                         does not hold",
                    )),
                    (SLICE, [bytes, from, to]) => Ok(format!(
                        "SubSeq({}, {} + 1, {})",
                        self.term(bytes, reading, after, cond)?,
                        self.operand(from, reading, after, cond)?,
                        self.term(to, reading, after, cond)?
                    )),
                    (name, _) if self.call && self.seam.function(name).is_some() => {
                        self.application(name, args, reading, cond)
                    }
                    _ => Err(untranslated(self, &format!("the call `{function}`"))),
                }
            }
            ExprKind::Unary { op, operand } => match op {
                UnaryOp::Pos => self.term(operand, reading, after, cond),
                UnaryOp::Neg => Ok(format!("-{}", self.operand(operand, reading, after, cond)?)),
                UnaryOp::Not => Ok(format!("~{}", self.operand(operand, reading, after, cond)?)),
                UnaryOp::BitNot => Err(untranslated(self, "`~`")),
            },
            // `x ?? d`: the value `x` holds, and `d` where it holds none.
            ExprKind::Binary {
                op: BinOp::Coalesce,
                left,
                right,
            } => {
                if !may_be_absent(left, reading) {
                    return Err(untranslated(self, "`??` on a value that is never absent"));
                }
                if may_be_absent(right, reading) {
                    return Err(untranslated(
                        self,
                        "`??` whose default may itself be absent",
                    ));
                }
                let value = self.operand(left, reading, after, cond)?;
                let default = self.operand(right, reading, after, cond)?;
                Ok(format!(
                    "IF {value} = {} THEN {default} ELSE {}",
                    self.absent(),
                    self.held_value(&value)
                ))
            }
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
                        let left = self.term(left, reading, after, cond)?;
                        let right = self.term(right, reading, after, cond)?;
                        return Ok(format!("{}{function}({left}, {right})", self.prefix));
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
                let mut written_left = self.operand(left, reading, after, cond)?;
                let mut written_right = self.operand(right, reading, after, cond)?;
                // A value that is never absent equals one that may be where
                // that one holds it ([`Self::present`]).
                if matches!(op, BinOp::StrictEq | BinOp::StrictNeq) {
                    match (may_be_absent(left, reading), may_be_absent(right, reading)) {
                        (true, false) => {
                            let value = self.term(right, reading, after, cond)?;
                            written_right = self.present(&value);
                        }
                        (false, true) => {
                            let value = self.term(left, reading, after, cond)?;
                            written_left = self.present(&value);
                        }
                        _ => {}
                    }
                }
                Ok(format!("{written_left} {symbol} {written_right}"))
            }
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                // The two branches are one kind of value: a sequence where
                // either may be absent, so one that never is has no place
                // beside one that may be.
                if may_be_absent(consequent, reading) != may_be_absent(alternate, reading) {
                    return Err(untranslated(
                        self,
                        "a conditional one of whose branches alone may be absent",
                    ));
                }
                Ok(format!(
                    "IF {} THEN {} ELSE {}",
                    self.operand(condition, reading, after, cond)?,
                    self.operand(consequent, reading, after, cond)?,
                    self.operand(alternate, reading, after, cond)?
                ))
            }
            _ => Err(untranslated(self, "a construct")),
        }
    }

    /// Whether `node` is a text where a statechart's model reads the contract:
    /// a parameter, `result` or a field of it, a field of the abstract state
    /// or a path of the world that is one, the present value of one that may
    /// be absent (`x.value`, `x ?? d`), an element of a list of texts, or an
    /// application of a function of the world that answers one.
    fn is_text(&self, node: &TypedExpr) -> bool {
        if !self.call {
            return false;
        }
        match &node.kind {
            ExprKind::Ident(name) => self.call_texts.contains(name.as_str()),
            ExprKind::Member { object, property } => {
                (property == OPTIONAL_VALUE && self.is_text(object))
                    || dotted_path(node).is_some_and(|path| self.call_texts.contains(&path))
            }
            ExprKind::Index { object, .. } => {
                dotted_path(object).is_some_and(|path| self.call_text_lists.contains(&path))
            }
            ExprKind::Binary {
                op: BinOp::Coalesce,
                left,
                ..
            } => self.is_text(left),
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Ident(name) => self.seam.function(name).is_some_and(|function| {
                    matches!(
                        function.result.as_ref().and_then(SeamType::value),
                        Some(TypeOf::Text { .. } | TypeOf::Regexp { .. })
                    )
                }),
                _ => false,
            },
            _ => false,
        }
    }

    /// An application of the function of the world `name` to `args` where a
    /// statechart's model reads a call (docs/adr/0170, the amendment of
    /// 2026-12-07, item 8): its answer is a value the outcome of the call
    /// chooses, `<applied>.a<k>`, which the memo of the function the seam
    /// holds then answers alike for equal arguments ([`Application`]).
    fn application(
        &mut self,
        name: &str,
        args: &[TypedExpr],
        reading: &Reading<'_>,
        cond: &str,
    ) -> Result<String, ForgeError> {
        let seam = self.seam;
        let Some(function) = seam.function(name) else {
            return Err(self.refused(format!("declares no function `{name}` of the world")));
        };
        if self.applied.is_empty() {
            return Err(self.refused(format!(
                "applies the function `{name}` in `{cond}`, where the model of a call reads \
                 no answer of it: a precondition, or the init's contract"
            )));
        }
        if args.len() != function.params.len() {
            return Err(self.refused(format!(
                "applies the function `{name}` to {} arguments, and it takes {}",
                args.len(),
                function.params.len()
            )));
        }
        let Some(result) = &function.result else {
            return Err(self.refused(format!("declares the function `{name}` of no result")));
        };
        let mut written = Vec::with_capacity(args.len());
        for arg in args {
            written.push(self.term(arg, reading, false, cond)?);
        }
        let domain = self.value_domain(result)?;
        let Some(value) = result.value() else {
            return Err(self.refused(format!("has no domain of the type `{result}`")));
        };
        let ty = self.snowcat_of(value)?;
        self.applications.push(Application {
            function: name.to_string(),
            args: format!("<<{}>>", written.join(", ")),
            domain,
            ty,
        });
        Ok(format!("{}.a{}", self.applied, self.applications.len()))
    }

    /// The type of a value of `ty` a statechart's model of a call holds, as
    /// Apalache's type system writes it: a `bool`, an integer, an
    /// enumeration's variant by its name, a byte string or a text as a
    /// sequence of integers, a value that may be absent as the variant of
    /// Values.tla's `Absent` and `Present`, a list of a count as the sequence
    /// of its elements, and a record an operation answers as the record of its
    /// fields' types: each as the statechart's model writes the type of a
    /// place that holds one.
    fn snowcat_of(&self, ty: &ValueType) -> Result<String, ForgeError> {
        match ty {
            TypeOf::Scalar(SceType::Bool) => Ok("Bool".to_string()),
            TypeOf::Scalar(SceType::Enum(_)) => Ok("Str".to_string()),
            TypeOf::Scalar(scalar) if scalar.int_value_range().is_some() => Ok("Int".to_string()),
            TypeOf::Bytes { max } | TypeOf::Text { max } | TypeOf::Regexp { max }
                if max.expr.is_none() =>
            {
                Ok("Seq(Int)".to_string())
            }
            TypeOf::Optional { elem } => Ok(format!(
                "Absent(UNIT) | Present({})",
                self.snowcat_of(elem)?
            )),
            TypeOf::List { elem, max } if !fixed(max) => {
                Ok(format!("Seq({})", self.snowcat_of(elem)?))
            }
            TypeOf::Record { alias } => {
                let Some(record) = self.records.get(alias) else {
                    return Err(self.refused(format!("cannot read the record `{alias}`")));
                };
                let mut fields = Vec::with_capacity(record.fields.len());
                for (field, ty) in &record.fields {
                    fields.push(format!("{field}: {}", self.snowcat_of(ty)?));
                }
                // One record type has one spelling, its fields in the order
                // of their names, as the statechart's model writes it.
                fields.sort();
                Ok(format!("{{{}}}", fields.join(", ")))
            }
            other => Err(self.refused(format!(
                "has no domain of the type `{other}` the model of a call of the seam holds"
            ))),
        }
    }

    /// The fields `clauses` read, of the abstract state and of the world,
    /// inside `old` and outside it ([`fields_in`]).
    fn fields(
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
            fields_in(
                &tree,
                &reading.state,
                &reading.params,
                &|alias| self.vocabulary.contains_key(alias),
                &mut state,
                &mut world,
            );
        }
        Ok((state, world))
    }

    /// `Init`: the declared initial values, and the init's contract on its
    /// success.
    fn init(&mut self) -> Result<Formula, ForgeError> {
        let seam = self.seam;
        let mut conjuncts = Vec::new();
        if !seam.state.is_empty() {
            conjuncts.push(Formula::Line("state = StateInitial".to_string()));
        }
        // Where seams are below, the world starts in any state whose fields
        // are their declared initial values and whose seams below are each in
        // a state its init leaves.
        let stacked = self.below.iter().any(holds_fields);
        let has_world = !seam.world.state.is_empty() || stacked;
        let before = if stacked {
            "WorldBefore"
        } else {
            "WorldInitial"
        };
        let Some(init) = &seam.init else {
            if stacked {
                conjuncts.push(Formula::Line("world \\in Worlds".to_string()));
                conjuncts.extend(self.world_start("world", "", None)?);
            } else if has_world {
                conjuncts.push(Formula::Line("world = WorldInitial".to_string()));
            }
            return Ok(Formula::all(conjuncts));
        };
        let reading = Reading {
            params: init.params.iter().map(|p| p.name.as_str()).collect(),
            args: "",
            state: BTreeSet::new(),
            state_before: "state",
            state_after: "state'",
            world_before: before,
            world_after: "world",
            result: RESULT,
            optional: self.optional_names(
                seam,
                self.below,
                &init.params,
                false,
                Some(&init.result),
            ),
        };
        let mut body = Vec::new();
        for clause in &init.requires {
            body.push(self.condition(clause, &reading, false)?);
        }
        let named_world = init.frame().world;
        let mut after = Vec::new();
        if has_world {
            after.push(self.world_frame(
                "world",
                before,
                &named_world,
                format!("world = {before}"),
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
        let contract = Formula::exists(bound, Formula::all(body));
        if stacked {
            let mut start = self.world_start("WorldBefore", "", None)?;
            start.push(contract);
            conjuncts.push(Formula::exists(
                vec!["WorldBefore \\in Worlds".to_string()],
                Formula::all(start),
            ));
        } else {
            conjuncts.push(contract);
        }
        Ok(Formula::all(conjuncts))
    }

    /// The action of the operation at `index`.
    fn action(&mut self, index: usize) -> Result<Formula, ForgeError> {
        let seam = self.seam;
        let op = &seam.operations[index];
        let reading = Reading {
            params: op.params.iter().map(|p| p.name.as_str()).collect(),
            args: "",
            state: seam.state.iter().map(|f| f.name.as_str()).collect(),
            state_before: "state",
            state_after: "state'",
            world_before: "world",
            world_after: "world'",
            result: RESULT,
            optional: self.optional_names(seam, self.below, &op.params, true, op.result.as_ref()),
        };
        let mut body = Vec::new();
        for clause in &op.requires {
            body.push(self.condition(clause, &reading, false)?);
        }
        let SeamFrame {
            bare: named_state,
            world: named_world,
        } = op.frame();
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
        if !seam.world.state.is_empty() || self.below.iter().any(holds_fields) {
            after.push(self.world_frame(
                "world'",
                "world",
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
            .chain(
                [
                    BYTE_VALUES,
                    MAX_BYTES_LENGTH,
                    INT_VALUES,
                    MAX_LIST_LENGTH,
                    EXPLORED_BYTE_VALUES,
                    EXPLORED_MAX_BYTES_LENGTH,
                    EXPLORED_INT_VALUES,
                    EXPLORED_MAX_LIST_LENGTH,
                ]
                .iter(),
            )
            .map(|name| name.to_string())
            .collect();
        defined.extend(self.scalars.keys().cloned());
        defined.extend(
            self.byte_strings
                .iter()
                .map(|bound| format!("Bytes{bound}")),
        );
        defined.extend(self.arrays.keys().cloned());
        defined.extend(self.below_names.iter().cloned());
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
        let mut params: Vec<(&SeamParam, String)> = self
            .seam
            .init
            .iter()
            .flat_map(|init| init.params.iter().map(|p| (p, "the init".to_string())))
            .chain(self.seam.operations.iter().flat_map(|op| {
                op.params
                    .iter()
                    .map(move |p| (p, format!("the operation `{}`", op.name)))
            }))
            .collect();
        below_init_params(self.below, &mut params);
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
        let stacked = self.below.iter().any(holds_fields);
        let has_world = !seam.world.state.is_empty() || stacked;
        let state_initial = if has_state {
            Some(self.initial(&seam.state)?)
        } else {
            None
        };
        let world_initial = if seam.world.state.is_empty() {
            None
        } else {
            Some(self.initial(&seam.world.state)?)
        };
        // The seams below (docs/adr/0170, the amendment for the first seam
        // written above another, item 2): each one's states and the states it
        // starts in, and the world's states, which hold them.
        let mut below_paragraphs = Vec::new();
        let worlds = if stacked {
            self.below_names
                .extend(STACKED_NAMES.iter().map(|name| name.to_string()));
            self.below_definitions(self.below, "", &mut below_paragraphs)?;
            Some(self.world_domain("", None)?)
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

        // Each bound the run explores at: its constant, the definition of the
        // module the configuration binds it to, and the definition's value.
        let mut bounds: Vec<(&str, &str, String)> = Vec::new();
        if !self.byte_strings.is_empty() {
            let bytes: Vec<String> = DEFAULT_BYTE_VALUES.iter().map(u8::to_string).collect();
            bounds.push((
                BYTE_VALUES,
                EXPLORED_BYTE_VALUES,
                format!("{{{}}}", bytes.join(", ")),
            ));
            bounds.push((
                MAX_BYTES_LENGTH,
                EXPLORED_MAX_BYTES_LENGTH,
                DEFAULT_MAX_BYTES_LENGTH.to_string(),
            ));
        }
        if self.ints {
            let ints: BTreeSet<i128> = DEFAULT_INT_VALUES
                .iter()
                .copied()
                .chain(self.initial_ints.iter().copied())
                .collect();
            let ints: Vec<String> = ints.iter().map(i128::to_string).collect();
            bounds.push((
                INT_VALUES,
                EXPLORED_INT_VALUES,
                format!("{{{}}}", ints.join(", ")),
            ));
        }
        if self.lists {
            bounds.push((
                MAX_LIST_LENGTH,
                EXPLORED_MAX_LIST_LENGTH,
                DEFAULT_MAX_LIST_LENGTH.to_string(),
            ));
        }
        let constants: Vec<&str> = bounds.iter().map(|(constant, _, _)| *constant).collect();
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
            "\\* the fields its frame lists and leaves every other field unchanged.".to_string(),
            "EXTENDS Integers, Sequences".to_string(),
        ];
        let mut paragraphs = vec![head.join("\n")];
        if !constants.is_empty() {
            paragraphs.push(format!("CONSTANTS {}", constants.join(", ")));
            let mut explored = vec![
                "\\* The bounds the configuration binds the constants to, by name: a".to_string(),
                "\\* configuration of TLC holds no negative integer.".to_string(),
            ];
            explored.extend(
                bounds
                    .iter()
                    .map(|(_, name, value)| format!("{name} == {value}")),
            );
            paragraphs.push(explored.join("\n"));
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
        if self.lists {
            paragraphs.push(format!(
                "\\* The lists of at most n elements and of at most {MAX_LIST_LENGTH}, each\n\
                 \\* element of S.\n\
                 ListsUpTo(S, n) ==\n    \
                 UNION {{[1..k -> S] : k \\in 0..(IF n < {MAX_LIST_LENGTH} THEN n ELSE {MAX_LIST_LENGTH})}}"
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
        paragraphs.extend(below_paragraphs);
        if let Some(set) = worlds {
            paragraphs.push(format!(
                "\\* The world states: this seam's, and the state of each seam below.\n\
                 Worlds == {set}"
            ));
        }
        if let Some(record) = state_initial {
            paragraphs.push(format!("StateInitial == {record}"));
        }
        if let (Some(record), false) = (world_initial, stacked) {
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
        if !bounds.is_empty() {
            config.push("CONSTANTS".to_string());
            config.extend(
                bounds
                    .iter()
                    .map(|(constant, name, _)| format!("    {constant} <- {name}")),
            );
        }
        Ok(ContractModule {
            module,
            text,
            config: format!("{}\n", config.join("\n")),
        })
    }
}

/// A clause of an operation's contract as a statechart's model reads a call
/// of it ([`CallReader::call`]): its translation, and whether the checked
/// caller checks it at the call, which it does of a clause that reads no
/// field of the abstract state and no path of the world (docs/adr/0170, the
/// amendment of order step 6, item 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallClause {
    pub(crate) text: String,
    pub(crate) checked: bool,
}

/// The rules the checked caller of a pull holds what its body wrote to
/// (docs/adr/0243, D2), over the record it answered at `result`: the page,
/// which the completion does not carry, is empty, and `next` is empty, unless
/// the outcome is `pulled`, and the page holds `changes` changes, so none
/// unless the outcome is `pulled` and at most a page's bound
/// (`journal_page`) where it is.
fn pull_rules(result: &str) -> String {
    let page = crate::limits::resolve(
        crate::forge::journal::PAGE_LIMIT,
        crate::forge::journal::PAGE_LIMIT_WRITTEN,
    );
    format!(
        "(IF {result}.{PULLED_OUTCOME} = {pulled} THEN {result}.{PULLED_CHANGES} <= {page} \
         ELSE {result}.{PULLED_NEXT} = <<>> /\\ {result}.{PULLED_CHANGES} = 0)",
        pulled = tla_string(PULL_OUTCOME_PULLED)
    )
}

/// An operation's contract as a statechart's model reads a call of it
/// ([`CallReader::call`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CallContract {
    /// Each `<sce:require>`, over the arguments and the seam's state before
    /// the call.
    pub(crate) requires: Vec<CallClause>,
    /// Each `<sce:ensure>`, over the arguments, the result and the seam's
    /// state before the call and after it.
    pub(crate) ensures: Vec<CallClause>,
    /// Each field of the abstract state and of the world state the
    /// operation's frame does not list, held as it was (D1, the amendment that
    /// states the frame).
    pub(crate) frame: Vec<String>,
    /// The set the result is a value of.
    pub(crate) results: String,
    /// Each application of a function of the world the postconditions make,
    /// in the order read: the `k`-th is answered by `<applied>.a<k>`
    /// ([`CallPlaces::applied`]).
    pub(crate) applications: Vec<Application>,
}

/// Where a call's contract is read ([`CallReader::call`]): the record of the
/// arguments, by the parameters' names; the records of the seam's state before
/// the call and after it, each of the field `state` where the seam has an
/// abstract state and `world` where it has a world state; the result; and the
/// record of the answers of the functions of the world the postconditions
/// apply, each by its place among them (`a1`, `a2`, ..).
#[derive(Debug, Clone, Copy)]
pub(crate) struct CallPlaces<'p> {
    pub(crate) args: &'p str,
    pub(crate) before: &'p str,
    pub(crate) after: &'p str,
    pub(crate) result: &'p str,
    pub(crate) applied: &'p str,
}

/// Whether a value of `ty` is one the model of a statechart's call holds in a
/// seam's state, its world or a parameter: a scalar, a byte string, or a text
/// of a stated bound (the amendment for a call that carries a byte string and
/// a text, as built on 2026-12-08). A fixed array is held by none.
fn held_in_a_call(ty: &ValueType) -> bool {
    match ty {
        TypeOf::Scalar(_) => true,
        TypeOf::Bytes { max } | TypeOf::Text { max } | TypeOf::Regexp { max } => max.expr.is_none(),
        _ => false,
    }
}

/// Whether a value of `ty` is one the model of a statechart's call holds in
/// a parameter of an operation, its result or a field of the record it
/// answers: one [`held_in_a_call`] holds, a value that may be absent of one,
/// or a list of a count of one (docs/adr/0212, the order of work, step 6),
/// each as the statechart's model holds it ([`Writer::snowcat_of`]). A list
/// is the chart's argument, which no outcome explores ([`Writer::domain`]).
fn carried_in_a_call(ty: &ValueType) -> bool {
    match ty {
        TypeOf::Optional { elem } => held_in_a_call(elem),
        TypeOf::List { elem, max } if !fixed(max) => held_in_a_call(elem),
        other => held_in_a_call(other),
    }
}

/// A seam a statechart calls, as the statechart's model reads it
/// (docs/adr/0170, the amendment in order step 8, items 3 and 4): its states,
/// the states it starts in and each operation's contract, translated by this
/// module's one translation of a contract, each operator the translation
/// defines named after a prefix of the seam's own.
///
/// A byte string is the sequence of its bytes and a text the sequence of its
/// code points, as the statechart's model holds each (docs/adr/0156, D17),
/// each explored over `ByteValues` and lengths up to `MaxBytesLength`, the
/// constants of the document's assumptions; an operation may answer a record,
/// which the call's completion carries field by field. A parameter, a result
/// and a field of a record may be a value that may be absent or a list of a
/// count, held as the statechart holds each ([`Writer::snowcat_of`]); a list
/// is a parameter alone, the chart's argument, which is never explored. Each function of the
/// world is held as the graph of its answers so far, a set of pairs of a tuple
/// of arguments and an answer, empty as the seam starts: a postcondition that
/// applies one is answered by a value the outcome chooses, held to agree with
/// every answer the graph holds for the same arguments, and the graph then
/// holds it too, so the function is fixed at its first application to each
/// argument and never changes (a random oracle sampled lazily). A seam whose
/// state or world holds a seam below or a fixed array is refused.
pub(crate) struct CallReader<'m> {
    writer: Writer<'m>,
    /// The definitions of the initial values, `<prefix>StateInitial` and
    /// `<prefix>WorldInitial`, each with its type ([`CallReader::definitions`]).
    initial: Vec<(String, String)>,
}

impl<'m> CallReader<'m> {
    /// The reader of `seam`, whose enumerations `enums` holds by the aliases
    /// the seam imports them under and the records its operations answer
    /// `records` holds by alias, each operator it defines named after
    /// `prefix`.
    pub(crate) fn new(
        seam: &'m SeamModel,
        enums: &'m BTreeMap<String, Enumeration>,
        records: &BTreeMap<String, ResultRecord>,
        prefix: &str,
    ) -> Result<Self, ForgeError> {
        let mut writer = Writer::new(seam, enums, &[]);
        writer.prefix = prefix.to_string();
        writer.records = records.clone();
        writer.call = true;
        if let Some(below) = seam.below.first() {
            return Err(writer.refused(format!(
                "holds the seam `{}` below it, whose state the model of a call of the seam \
                 does not hold",
                below.alias
            )));
        }
        for field in seam.state.iter().chain(&seam.world.state) {
            writer.hold_field(&field.name)?;
            if !held_in_a_call(&field.sce_type) {
                return Err(writer.refused(format!(
                    "holds the field `{}` of the type `{}`, which the model of a call of the \
                     seam does not hold",
                    field.name, field.sce_type
                )));
            }
        }
        for function in seam.functions() {
            writer.hold_field(&function.name)?;
            if function.params.is_empty() {
                return Err(writer.refused(format!(
                    "declares the function `{}` of the world of no parameter, whose graph the \
                     model of a call of the seam does not hold",
                    function.name
                )));
            }
            for ty in function
                .params
                .iter()
                .map(|p| &p.sce_type)
                .chain(&function.result)
            {
                if !ty.value().is_some_and(held_in_a_call) {
                    return Err(writer.refused(format!(
                        "declares the function `{}` of the world over the type `{ty}`, which \
                         the model of a call of the seam does not hold",
                        function.name
                    )));
                }
            }
        }
        Ok(Self {
            writer,
            initial: Vec::new(),
        })
    }

    /// The seam's name.
    pub(crate) fn name(&self) -> &str {
        &self.writer.seam.name
    }

    /// Whether the seam has an abstract state.
    pub(crate) fn has_state(&self) -> bool {
        !self.writer.seam.state.is_empty()
    }

    /// Whether the seam has a world state.
    pub(crate) fn has_world(&self) -> bool {
        !self.writer.seam.world.state.is_empty()
    }

    /// Whether the seam's world declares a function, whose graph the record
    /// of the seam's state holds.
    pub(crate) fn has_functions(&self) -> bool {
        self.writer.seam.functions().next().is_some()
    }

    /// The type of the record of the seam's state, as Apalache's type system
    /// writes it: `{state: {..}, world: {..}, functions: {..}}`, each where
    /// the seam has one.
    pub(crate) fn record_type(&self) -> Result<String, ForgeError> {
        let mut parts = self.move_parts()?;
        if self.has_functions() {
            let mut graphs = Vec::new();
            for function in self.writer.seam.functions() {
                graphs.push(format!(
                    "{}: Set({})",
                    function.name,
                    self.graph_type(function)?
                ));
            }
            parts.push(format!("functions: {{{}}}", graphs.join(", ")));
        }
        Ok(format!("{{{}}}", parts.join(", ")))
    }

    /// The type of the record of the abstract state and the world state an
    /// outcome of a call leaves, as Apalache's type system writes it, or none
    /// where the seam has neither.
    pub(crate) fn move_type(&self) -> Result<Option<String>, ForgeError> {
        let parts = self.move_parts()?;
        Ok((!parts.is_empty()).then(|| format!("{{{}}}", parts.join(", "))))
    }

    /// The type of the result of the operation `operation`, as Apalache's
    /// type system writes it: a value the model holds, or the record of the
    /// fields of the record it answers, in the seam's own scope.
    pub(crate) fn result_type(&self, operation: &str) -> Result<String, ForgeError> {
        let Some(op) = self
            .writer
            .seam
            .operations
            .iter()
            .find(|op| op.name == operation)
        else {
            return Err(self
                .writer
                .refused(format!("declares no operation `{operation}`")));
        };
        let Some(result) = &op.result else {
            return Err(self.writer.refused(format!(
                "has no result of the operation `{operation}`, which a call answers"
            )));
        };
        self.value_type(result)
    }

    /// The type and the domain of the field `field` of the record the
    /// operation `operation` answers, as Apalache's type system writes the
    /// one and as the reader defines the other: the bytes a host feature's
    /// call reads as a record are explored as the seam explores them.
    pub(crate) fn result_field(
        &mut self,
        operation: &str,
        field: &str,
    ) -> Result<(String, String), ForgeError> {
        let seam = self.writer.seam;
        let records = &self.writer.records;
        let found = seam
            .operations
            .iter()
            .find(|op| op.name == operation)
            .and_then(|op| op.result.as_ref())
            .and_then(SeamType::value)
            .and_then(|ty| match ty {
                TypeOf::Record { alias } => records.get(alias),
                _ => None,
            })
            .and_then(|record| record.fields.iter().find(|(name, _)| name == field))
            .map(|(_, ty)| ty.clone());
        let Some(ty) = found else {
            return Err(self.writer.refused(format!(
                "answers no record of a field `{field}` from the operation `{operation}`"
            )));
        };
        Ok((self.writer.snowcat_of(&ty)?, self.writer.domain(&ty)?))
    }

    /// The parts of the abstract state and the world state, each with its
    /// type, where the seam has one.
    fn move_parts(&self) -> Result<Vec<String>, ForgeError> {
        let seam = self.writer.seam;
        let mut parts = Vec::with_capacity(2);
        for (name, fields) in [("state", &seam.state), (WORLD, &seam.world.state)] {
            if !fields.is_empty() {
                parts.push(format!("{name}: {}", self.fields_type(fields)?));
            }
        }
        Ok(parts)
    }

    /// The type of a pair of the graph of the function `function`: the tuple
    /// of its arguments and its answer.
    fn graph_type(&self, function: &SeamCall) -> Result<String, ForgeError> {
        let mut args = Vec::with_capacity(function.params.len());
        for param in &function.params {
            args.push(self.value_type(&param.sce_type)?);
        }
        let Some(result) = &function.result else {
            return Err(self.writer.refused(format!(
                "declares the function `{}` of the world of no result",
                function.name
            )));
        };
        Ok(format!(
            "<<<<{}>>, {}>>",
            args.join(", "),
            self.value_type(result)?
        ))
    }

    /// The type of a value of the seam type `ty`, as Apalache's type system
    /// writes it.
    fn value_type(&self, ty: &SeamType) -> Result<String, ForgeError> {
        match ty.value() {
            Some(value) => self.writer.snowcat_of(value),
            None => Err(self
                .writer
                .refused(format!("has no domain of the type `{ty}`"))),
        }
    }

    /// The type of the record of `fields`, as Apalache's type system writes it.
    fn fields_type(&self, fields: &[SeamField]) -> Result<String, ForgeError> {
        let mut typed = Vec::with_capacity(fields.len());
        for field in fields {
            typed.push(format!(
                "{}: {}",
                field.name,
                self.writer.snowcat_of(&field.sce_type)?
            ));
        }
        Ok(format!("{{{}}}", typed.join(", ")))
    }

    /// The set of the records of every state of the seam: each field any
    /// value of its type, and the graph of each function of the world any
    /// set of pairs of its arguments and its answers that holds one answer
    /// of each tuple of arguments.
    pub(crate) fn states(&mut self) -> Result<String, ForgeError> {
        let mut parts = self.move_sets()?;
        if self.has_functions() {
            let seam = self.writer.seam;
            let mut graphs = Vec::new();
            for function in seam.functions() {
                let mut args = Vec::with_capacity(function.params.len());
                for param in &function.params {
                    args.push(self.writer.value_domain(&param.sce_type)?);
                }
                let Some(result) = &function.result else {
                    return Err(self.writer.refused(format!(
                        "declares the function `{}` of the world of no result",
                        function.name
                    )));
                };
                // A tuple of one argument is no product of sets: it is the
                // tuple of each value of its domain.
                let tuples = match args.as_slice() {
                    [one] => format!("{{<<v>> : v \\in {one}}}"),
                    many => format!("({})", many.join(" \\X ")),
                };
                let answers = self.writer.value_domain(result)?;
                graphs.push(format!(
                    "{}: {{g \\in SUBSET ({tuples} \\X {answers}) : \
                     \\A x, y \\in g : x[1] = y[1] => x[2] = y[2]}}",
                    function.name
                ));
            }
            parts.push(format!("functions: [{}]", graphs.join(", ")));
        }
        Ok(format!("[{}]", parts.join(", ")))
    }

    /// The set of the records of the abstract state and the world state an
    /// outcome of a call may leave, each field any value of its type, or none
    /// where the seam has neither.
    pub(crate) fn moves(&mut self) -> Result<Option<String>, ForgeError> {
        let parts = self.move_sets()?;
        Ok((!parts.is_empty()).then(|| format!("[{}]", parts.join(", "))))
    }

    /// The parts of the abstract state and the world state, each over the
    /// records of its fields' domains, where the seam has one.
    fn move_sets(&mut self) -> Result<Vec<String>, ForgeError> {
        let seam = self.writer.seam;
        let mut parts = Vec::with_capacity(2);
        for (name, fields) in [("state", &seam.state), (WORLD, &seam.world.state)] {
            if fields.is_empty() {
                continue;
            }
            let mut written = Vec::with_capacity(fields.len());
            for field in fields {
                written.push(format!(
                    "{}: {}",
                    field.name,
                    self.writer.domain(&field.sce_type)?
                ));
            }
            parts.push(format!("{name}: [{}]", written.join(", ")));
        }
        Ok(parts)
    }

    /// What a contract read for a call names as a text, or as a text that may
    /// be absent: each parameter of `params` and the field of the abstract
    /// state that is one, by its name; each field of the world that is one, by
    /// its path; and `result`, or each field of the record `result` is that is
    /// one, by its path.
    fn texts(&self, params: &[SeamParam], result: Option<&SeamType>) -> BTreeSet<String> {
        let seam = self.writer.seam;
        let is_text = |ty: &ValueType| match ty {
            TypeOf::Optional { elem } => is_a_text(elem),
            other => is_a_text(other),
        };
        let mut texts: BTreeSet<String> = seam
            .state
            .iter()
            .filter(|field| is_text(&field.sce_type))
            .map(|field| field.name.clone())
            .collect();
        texts.extend(
            seam.world
                .state
                .iter()
                .filter(|field| is_text(&field.sce_type))
                .map(|field| format!("{WORLD}.{}", field.name)),
        );
        texts.extend(
            params
                .iter()
                .filter(|param| param.sce_type.value().is_some_and(is_text))
                .map(|param| param.name.clone()),
        );
        match result.and_then(SeamType::value) {
            Some(ty) if is_text(ty) => {
                texts.insert(RESULT.to_string());
            }
            Some(TypeOf::Record { alias }) => {
                if let Some(record) = self.writer.records.get(alias) {
                    texts.extend(
                        record
                            .fields
                            .iter()
                            .filter(|(_, ty)| is_text(ty))
                            .map(|(field, _)| format!("{RESULT}.{field}")),
                    );
                }
            }
            _ => {}
        }
        texts
    }

    /// What a contract read for a call names as a list of texts: each
    /// parameter of `params` that is one, by its name, and `result` where it
    /// is one.
    fn text_lists(&self, params: &[SeamParam], result: Option<&SeamType>) -> BTreeSet<String> {
        let is_list_of_texts =
            |ty: &ValueType| matches!(ty, TypeOf::List { elem, .. } if is_a_text(elem));
        let mut lists: BTreeSet<String> = params
            .iter()
            .filter(|param| param.sce_type.value().is_some_and(is_list_of_texts))
            .map(|param| param.name.clone())
            .collect();
        if result
            .and_then(SeamType::value)
            .is_some_and(is_list_of_texts)
        {
            lists.insert(RESULT.to_string());
        }
        lists
    }

    /// The set of the records of the states the seam starts in: its abstract
    /// state its declared initial values, its world state its declared ones
    /// or, where it has an init, one the init's contract admits on its
    /// success from them, as the contract module's `Init` states, and the
    /// graph of each function of the world empty.
    pub(crate) fn starts(&mut self) -> Result<String, ForgeError> {
        let seam = self.writer.seam;
        let prefix = self.writer.prefix.clone();
        let mut parts = Vec::with_capacity(3);
        if !seam.state.is_empty() {
            let name = format!("{prefix}StateInitial");
            let record = self.writer.initial(&seam.state)?;
            self.initial.push((
                self.fields_type(&seam.state)?,
                format!("{name} == {record}"),
            ));
            parts.push(format!("state: {{{name}}}"));
        }
        let world_initial = format!("{prefix}WorldInitial");
        if !seam.world.state.is_empty() {
            let record = self.writer.initial(&seam.world.state)?;
            self.initial.push((
                self.fields_type(&seam.world.state)?,
                format!("{world_initial} == {record}"),
            ));
        }
        let begun = format!("{prefix}Begun");
        let condition = match &seam.init {
            Some(init) => {
                let world_after = format!("{begun}.{WORLD}");
                let args = format!("{prefix}Init_");
                // The init's postconditions hold of the result on its success,
                // as the contract module's `Init` reads them.
                let result = if init.ensures.is_empty() {
                    RESULT.to_string()
                } else {
                    let success = init
                        .result
                        .enum_alias()
                        .and_then(|alias| self.writer.enums.get(alias))
                        .map(|enumeration| successes(init, enumeration))
                        .unwrap_or_default();
                    let [success] = success.as_slice() else {
                        return Err(self.writer.refused("cannot name the success of the init"));
                    };
                    tla_string(success)
                };
                let reading = Reading {
                    params: init.params.iter().map(|p| p.name.as_str()).collect(),
                    args: &args,
                    state: BTreeSet::new(),
                    state_before: "",
                    state_after: "",
                    world_before: &world_initial,
                    world_after: &world_after,
                    result: &result,
                    // An init's parameter and the world are values that are
                    // never absent ([`CallReader::new`], [`held_in_a_call`]).
                    optional: BTreeSet::new(),
                };
                let named_world = init.frame().world;
                if !seam.world.state.is_empty() {
                    let over = if named_world.is_empty() {
                        format!("{{{world_initial}}}")
                    } else {
                        self.writer
                            .record_set(&world_initial, "", "", None, &named_world)?
                    };
                    parts.push(format!("{WORLD}: {over}"));
                }
                // The init's contract applies no function of the world: its
                // answers are no part of the states the seam starts in.
                self.writer.call_texts = self.texts(&init.params, Some(&init.result));
                self.writer.call_text_lists.clear();
                self.writer.applied.clear();
                let mut conjuncts = Vec::new();
                for clause in &init.requires {
                    conjuncts.push(format!("({})", self.clause(clause, &reading, false)?));
                }
                for clause in &init.ensures {
                    conjuncts.push(format!("({})", self.clause(clause, &reading, true)?));
                }
                let mut bound = Vec::with_capacity(init.params.len());
                for param in &init.params {
                    if !param.sce_type.value().is_some_and(held_in_a_call) {
                        return Err(self.writer.refused(format!(
                            "has an init whose parameter `{}` is of the type `{}`, which the \
                             model of a call of the seam does not hold",
                            param.name, param.sce_type
                        )));
                    }
                    bound.push(format!(
                        "{args}{} \\in {}",
                        param.name,
                        self.writer.value_domain(&param.sce_type)?
                    ));
                }
                match (conjuncts.is_empty(), bound.is_empty()) {
                    (true, _) => None,
                    (false, true) => Some(conjuncts.join(" /\\ ")),
                    (false, false) => Some(format!(
                        "\\E {} : {}",
                        bound.join(", "),
                        conjuncts.join(" /\\ ")
                    )),
                }
            }
            None => {
                if !seam.world.state.is_empty() {
                    parts.push(format!("{WORLD}: {{{world_initial}}}"));
                }
                None
            }
        };
        if self.has_functions() {
            let empty: Vec<String> = seam
                .functions()
                .map(|function| format!("{} |-> {{}}", function.name))
                .collect();
            parts.push(format!("functions: {{[{}]}}", empty.join(", ")));
        }
        let records = format!("[{}]", parts.join(", "));
        Ok(match condition {
            Some(condition) => format!("{{{begun} \\in {records} : {condition}}}"),
            None => records,
        })
    }

    /// `clause` translated as `reading` reads it, read after the call where
    /// `after` says so and before it inside `old`.
    fn clause(
        &mut self,
        clause: &ContractClause,
        reading: &Reading<'_>,
        after: bool,
    ) -> Result<String, ForgeError> {
        let tree = parse_to_ast(&clause.cond).map_err(|_| {
            self.writer
                .refused(format!("cannot read the condition `{}`", clause.cond))
        })?;
        self.writer.term(&tree, reading, after, &clause.cond)
    }

    /// The contract of the operation `operation`, read at `places`.
    pub(crate) fn call(
        &mut self,
        operation: &str,
        places: CallPlaces<'_>,
    ) -> Result<CallContract, ForgeError> {
        let seam = self.writer.seam;
        let Some(op) = seam.operations.iter().find(|op| op.name == operation) else {
            return Err(self
                .writer
                .refused(format!("declares no operation `{operation}`")));
        };
        let Some(result) = &op.result else {
            return Err(self.writer.refused(format!(
                "has no result of the operation `{operation}`, which a call answers"
            )));
        };
        // A parameter is a value the model holds, and the result one or a
        // record of them, which the call's completion carries field by field.
        let record = result
            .record_alias()
            .and_then(|alias| self.writer.records.get(alias));
        let unheld = op
            .params
            .iter()
            .map(|p| &p.sce_type)
            .chain(record.is_none().then_some(result))
            .find(|ty| !ty.value().is_some_and(carried_in_a_call))
            .map(ToString::to_string)
            .or_else(|| {
                record.and_then(|record| {
                    record
                        .fields
                        .iter()
                        .find(|(_, ty)| !carried_in_a_call(ty))
                        .map(|(_, ty)| ty.to_string())
                })
            });
        if let Some(ty) = unheld {
            return Err(self.writer.refused(format!(
                "has the operation `{operation}` over the type `{ty}`, which the model of a call \
                 of the seam does not hold"
            )));
        }
        // docs/adr/0243, D2: the cursor of a pull is the one the platform keeps
        // for the stream the call observes, which no argument of the call gives
        // and the model of the call holds no value of: a clause that reads it
        // is refused by name, and the cursor is no parameter the call reads.
        let pulls = op.pull.is_some();
        if pulls {
            if let Some(clause) = op.requires.iter().chain(&op.ensures).find(|clause| {
                crate::forge::expr::read_identifiers(&clause.cond)
                    .is_ok_and(|names| names.iter().any(|name| name == PULL_CURSOR))
            }) {
                return Err(self.writer.refused(format!(
                    "reads the cursor `{PULL_CURSOR}` of the operation `{operation}`, which \
                     pulls, in `{}`: the platform keeps it for the stream the call observes, \
                     and the model of the call holds no value of it (docs/adr/0243, D2)",
                    clause.cond
                )));
            }
        }
        let args = format!("{}.", places.args);
        let state_before = format!("{}.state", places.before);
        let state_after = format!("{}.state", places.after);
        let world_before = format!("{}.{WORLD}", places.before);
        let world_after = format!("{}.{WORLD}", places.after);
        let reading = Reading {
            params: op
                .params
                .iter()
                .map(|p| p.name.as_str())
                .filter(|name| !(pulls && *name == PULL_CURSOR))
                .collect(),
            args: &args,
            state: seam.state.iter().map(|f| f.name.as_str()).collect(),
            state_before: &state_before,
            state_after: &state_after,
            world_before: &world_before,
            world_after: &world_after,
            result: places.result,
            // A parameter, the result and a field of the record it is may be
            // absent; no field of the abstract state or the world is
            // ([`CallReader::new`]).
            optional: self
                .writer
                .optional_names(seam, &[], &op.params, false, Some(result)),
        };
        self.writer.call_texts = self.texts(&op.params, Some(result));
        self.writer.call_text_lists = self.text_lists(&op.params, Some(result));
        self.writer.applications.clear();
        // A precondition is read where no outcome is chosen: it applies no
        // function of the world.
        self.writer.applied.clear();
        let mut requires = Vec::with_capacity(op.requires.len());
        for clause in &op.requires {
            requires.push(self.read_clause(clause, &reading, false)?);
        }
        self.writer.applied = places.applied.to_string();
        let mut ensures = Vec::with_capacity(op.ensures.len());
        for clause in &op.ensures {
            ensures.push(self.read_clause(clause, &reading, true)?);
        }
        // docs/adr/0243, D2: the checked caller of a pull holds what the body
        // wrote beside the record it answered, each rule a clause it checks
        // at the call, read here over what the completion carries.
        if pulls {
            ensures.push(CallClause {
                text: pull_rules(places.result),
                checked: true,
            });
        }
        self.writer.applied.clear();
        let applications = std::mem::take(&mut self.writer.applications);
        let SeamFrame {
            bare: named_state,
            world: named_world,
        } = op.frame();
        let mut frame = Vec::new();
        for field in seam.state.iter().filter(|f| !named_state.contains(&f.name)) {
            frame.push(format!(
                "{state_after}.{0} = {state_before}.{0}",
                field.name
            ));
        }
        for field in seam
            .world
            .state
            .iter()
            .filter(|f| !path_named(&named_world, &f.name))
        {
            frame.push(format!(
                "{world_after}.{0} = {world_before}.{0}",
                field.name
            ));
        }
        Ok(CallContract {
            requires,
            ensures,
            frame,
            results: self.writer.value_domain(result)?,
            applications,
        })
    }

    /// `clause` as a call reads it: its translation, and whether the checked
    /// caller checks it at the call, which it does where the clause reads no
    /// field of the abstract state or the world, inside `old` or outside it,
    /// and applies no function of the world, which the checked caller does
    /// not hold (docs/adr/0170, the amendment of 2026-12-07).
    fn read_clause(
        &mut self,
        clause: &ContractClause,
        reading: &Reading<'_>,
        after: bool,
    ) -> Result<CallClause, ForgeError> {
        let (state, world) = self.writer.fields(std::slice::from_ref(clause), reading)?;
        let applied = self.writer.applications.len();
        let text = self.clause(clause, reading, after)?;
        Ok(CallClause {
            checked: state.is_empty()
                && world.is_empty()
                && self.writer.applications.len() == applied,
            text,
        })
    }

    /// Whether a translation explored an integer, over the constant
    /// [`INT_VALUES`].
    pub(crate) fn explores_integers(&self) -> bool {
        self.writer.ints
    }

    /// Whether a translation explored a byte string or a text, over the
    /// constants [`BYTE_VALUES`] and [`MAX_BYTES_LENGTH`].
    pub(crate) fn explores_bytes(&self) -> bool {
        !self.writer.byte_strings.is_empty() || !self.writer.texts.is_empty()
    }

    /// The definitions the translations read, each before what reads it,
    /// each with its type as Apalache's type system writes it and as
    /// `name == value`: the domains of the types, the quotient and the
    /// remainder of the expression language, and the initial values. A byte
    /// string of at most `n` bytes is a sequence of at most `n` and at most
    /// `MaxBytesLength` values of `ByteValues`, each the sequence of a
    /// function's values (Iteration.tla's `SeqOf`, which a prover reads as
    /// core TLA+), and a text of at most `n`
    /// UTF-8 bytes such a sequence of code points that is one (Values.tla's
    /// `IsText`). A value that may be absent is `Absent` or `Present` of a
    /// value of its element, after the domain of its element
    /// ([`Writer::domain`]).
    pub(crate) fn definitions(&self) -> Vec<(String, String)> {
        let prefix = &self.writer.prefix;
        let mut written: Vec<(String, String)> = self
            .writer
            .scalars
            .iter()
            .map(|(name, definition)| {
                // A domain of integers is a part of the constant of the
                // integers explored, and one of an enumeration the set of its
                // variants' names (`Writer::domain`).
                let ty = if definition.contains(INT_VALUES) {
                    "Set(Int)"
                } else {
                    "Set(Str)"
                };
                (ty.to_string(), format!("{name} == {definition}"))
            })
            .collect();
        if self.explores_bytes() {
            written.push((
                "Int => Set(Seq(Int))".to_string(),
                format!(
                    "{prefix}BytesUpTo(n) ==\n    \
                     UNION {{{{SeqOf(f, k) : f \\in [1..k -> {BYTE_VALUES}]}} :\n        \
                     k \\in 0..(IF n < {MAX_BYTES_LENGTH} THEN n ELSE {MAX_BYTES_LENGTH})}}"
                ),
            ));
        }
        for bound in &self.writer.byte_strings {
            written.push((
                "Set(Seq(Int))".to_string(),
                format!("{prefix}Bytes{bound} == {prefix}BytesUpTo({bound})"),
            ));
        }
        for bound in &self.writer.texts {
            written.push((
                "Set(Seq(Int))".to_string(),
                format!(
                    "{prefix}Text{bound} == {{t \\in {prefix}BytesUpTo({bound}) : IsText(t, {bound})}}"
                ),
            ));
        }
        for (name, definition) in &self.writer.arrays {
            // Every domain of a call's reading is typed where it is made
            // ([`Writer::domain`], which refuses a fixed array there).
            if let Some(ty) = self.writer.array_types.get(name) {
                written.push((ty.clone(), format!("{name} == {definition}")));
            }
        }
        if self.writer.quotient {
            written.push((
                "(Int, Int) => Int".to_string(),
                format!(
                    "{prefix}Quot(a, b) ==\n    \
                     LET {prefix}QuotOfSizes == (IF a < 0 THEN -a ELSE a) \\div (IF b < 0 THEN -b ELSE b)\n    \
                     IN IF (a < 0) = (b < 0) THEN {prefix}QuotOfSizes ELSE -{prefix}QuotOfSizes"
                ),
            ));
        }
        if self.writer.remainder {
            written.push((
                "(Int, Int) => Int".to_string(),
                format!("{prefix}Rem(a, b) == a - b * {prefix}Quot(a, b)"),
            ));
        }
        written.extend(self.initial.iter().cloned());
        written
    }
}

/// Push each parameter of the init of each seam of `below`, and of each seam
/// below it, with what it is a parameter of: a quantifier of the start of the
/// seam binds it.
fn below_init_params<'m>(below: &'m [Below], params: &mut Vec<(&'m SeamParam, String)>) {
    for one in below.iter().filter(|one| holds_fields(one)) {
        if let Some(init) = &one.model().init {
            params.extend(init.params.iter().map(|p| {
                (
                    p,
                    format!("the init of the seam `{}` below", one.model().name),
                )
            }));
        }
        below_init_params(one.below(), params);
    }
}

/// Whether `ty` is a text.
fn is_a_text(ty: &ValueType) -> bool {
    matches!(ty, TypeOf::Text { .. } | TypeOf::Regexp { .. })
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

/// Whether `node` is read as a value that may be absent, a sequence of no
/// element or of one: `null`, a name `reading` reads one by, such a name
/// inside `old`, and a conditional either branch of which is one.
fn may_be_absent(node: &TypedExpr, reading: &Reading<'_>) -> bool {
    match &node.kind {
        ExprKind::NullLit => true,
        ExprKind::Ident(name) => reading.optional.contains(name.as_str()),
        ExprKind::Member { .. } => {
            dotted_path(node).is_some_and(|path| reading.optional.contains(&path))
        }
        ExprKind::Call { callee, args, .. } => {
            is_old(callee)
                && args
                    .first()
                    .is_some_and(|value| may_be_absent(value, reading))
        }
        ExprKind::Conditional {
            consequent,
            alternate,
            ..
        } => may_be_absent(consequent, reading) || may_be_absent(alternate, reading),
        _ => false,
    }
}

/// Whether `kind` names the operation's result, `result`, a field of which
/// a record the operation answers is read by.
fn names_the_result(kind: &ExprKind) -> bool {
    matches!(kind, ExprKind::Ident(name) if name == RESULT)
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
