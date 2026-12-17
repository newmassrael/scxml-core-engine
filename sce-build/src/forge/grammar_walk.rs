// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The plan of a text codec walked in the build (docs/adr/0163, D15, "A
//! violation through a lift"): a text read into a value as the runtime's
//! walker reads it (`sce_forge_runtime::grammar::text::read`, D6), and a value
//! printed as the text D2's checks 5 and 6 hold a grammar to, each over the
//! plan [`crate::forge::grammar::plan`] folds and a value held in the shape
//! the plan's sites write ([`Value`]).
//!
//! No lane runs this. A lane reads a text by the tables the generator prints
//! of the same plan, with the binder of the codec's type, and prints none.
//! The build reads and prints here so that the model of a `<sce:lift codec>`
//! knows the reading of the texts it is given: the text printed of a value is
//! kept only where it reads back as the value, and a text written to be
//! refused is kept with the refusal this read gives it
//! ([`Walker::witnesses`]).
//!
//! The read is the runtime's, step for step: the longest match of a point's
//! scanner, one terminal held ahead, each decision made by the next terminal,
//! and the first refusal ending the read with its code, the offset of its
//! byte, the place being read and the bound broken. A point that walks with
//! Reps's table on a lane reads the same lexeme here without one, since the
//! table keeps what a walk found and decides nothing. A plan whose parts
//! disagree is answered by name ([`Unread::Disagrees`]) where the runtime
//! stops, as no text causes it.

use std::collections::BTreeMap;

use crate::forge::grammar::{PathStep, PlanList, PlanNode, Site, SiteAction, TextPlan, END};
use crate::forge::model::{GrammarTokenValue, SceType};
use crate::forge::value_type::{ScopedCase, ScopedUnion, TypeScope, ValueType};

/// The longest text the build writes to be refused, in bytes, and the most
/// elements of a list it writes one with: a model tests a lift's text against
/// each such text code point by code point, and a text longer than the texts a
/// statement holds is never read by one.
pub const WITNESS_BYTES: usize = 1024;

/// A value a text codec reads, in the shape the sites of its plan write it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// An integer, whatever its width.
    Number(i128),
    /// A `string[N]`.
    Text(String),
    /// A value of an enum, by its variant's name.
    Variant(String),
    /// An optional value: absent, or the value it holds.
    Optional(Option<Box<Value>>),
    /// A list, its elements in order.
    List(Vec<Value>),
    /// A record, each field by its name.
    Record(BTreeMap<String, Value>),
    /// A value of a union: the name of its case and the record the case
    /// holds, none for a case that holds its tag alone.
    Case(String, Option<Box<Value>>),
    /// A place of a type no part of a grammar binds (a truth value, a real, a
    /// byte string): found only in a case of a union no rule reads, where a
    /// read starts from it and never writes it.
    Unbound,
}

/// Why a read was refused, as the runtime's `Code` names it and
/// `sce:std/lift/refusal_code.scxml` spells it (docs/adr/0163, D12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Code {
    Unexpected,
    OutOfRange,
    TooLong,
    TooMany,
    TooFew,
    NulInText,
}

impl Code {
    /// Every code a read by a grammar refuses with.
    pub const ALL: [Code; 6] = [
        Code::Unexpected,
        Code::OutOfRange,
        Code::TooLong,
        Code::TooMany,
        Code::TooFew,
        Code::NulInText,
    ];

    /// The variant of the refusal document's enum the code is written as.
    pub fn name(self) -> &'static str {
        match self {
            Code::Unexpected => "unexpected",
            Code::OutOfRange => "outOfRange",
            Code::TooLong => "tooLong",
            Code::TooMany => "tooMany",
            Code::TooFew => "tooFew",
            Code::NulInText => "nulInText",
        }
    }
}

/// One step to the place a refusal names: a member of a record, or an element
/// of a list by its index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Member(String),
    Index(usize),
}

/// A read refused: its code, the offset of the byte it is at, the steps to the
/// place being read, and the bound broken where the code has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub code: Code,
    pub offset: usize,
    pub place: Vec<Step>,
    pub bound: Option<usize>,
}

impl Refused {
    /// The place as an RFC 6901 pointer, `~` written `~0` and `/` written
    /// `~1`: the text a lane writes to the refusal record's `path`.
    pub fn pointer(&self) -> String {
        let mut pointer = String::new();
        for step in &self.place {
            pointer.push('/');
            match step {
                Step::Index(index) => pointer.push_str(&index.to_string()),
                Step::Member(name) => pointer.push_str(&name.replace('~', "~0").replace('/', "~1")),
            }
        }
        pointer
    }
}

/// Why a text has no value by a read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// The text is refused, as a lane refuses it.
    Refused(Refused),
    /// The plan disagrees with itself or with the type it was folded for, by
    /// what disagrees: a defect of the build, which no text causes and at
    /// which the runtime stops.
    Disagrees(String),
}

/// A text written to be refused, with the refusal a read of it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Witness {
    pub text: String,
    pub refused: Refused,
}

/// What a site of a plan writes at its place, the types read once.
#[derive(Debug, Clone)]
enum Writes {
    /// A token's lexeme as a text of at most `bound` bytes, its ASCII letters
    /// made small where `lower`.
    Text { lower: bool, bound: usize },
    /// A token's lexeme as a numeral of `radix`, from `least` to `most`.
    Number { radix: u32, least: i128, most: i128 },
    /// The value the place is begun as: an optional made present, a union in
    /// its case, an enum's variant.
    Begin(Value),
    /// The element a list is given.
    Push(Value),
}

/// Why a token is not taken at its site.
enum Fault {
    Refused(Code, Option<usize>),
    Disagrees(String),
}

/// The value of `ty`, its aliases read in `scope`, that a read starts from and
/// a begun place is written as (docs/adr/0163, D6), as the binder of a lane
/// spells it: zero, the first variant of an enum, the empty text and list, an
/// absent optional, a record of such values, and a union in its first case.
/// `Err` names an alias the scope does not resolve.
pub fn blank(ty: &ValueType, scope: &TypeScope) -> Result<Value, String> {
    Ok(match ty {
        ValueType::Scalar(SceType::Enum(reference)) => {
            let declared = scope.enums.get(&reference.alias).ok_or_else(|| {
                format!("`enum:{}` names no enum the codec imports", reference.alias)
            })?;
            let first = declared
                .variants
                .first()
                .ok_or_else(|| format!("`enum:{}` declares no variant", reference.alias))?;
            Value::Variant(first.name.clone())
        }
        ValueType::Scalar(scalar) if scalar.int_value_range().is_some() => Value::Number(0),
        ValueType::Text { .. } | ValueType::Regexp { .. } => Value::Text(String::new()),
        ValueType::Optional { .. } => Value::Optional(None),
        ValueType::List { .. } => Value::List(Vec::new()),
        ValueType::Record { alias } => {
            let record = scope
                .records
                .get(alias)
                .ok_or_else(|| format!("`record:{alias}` names no record the codec imports"))?;
            let mut fields = BTreeMap::new();
            for (name, field) in &record.fields {
                fields.insert(name.clone(), blank(field, &record.scope)?);
            }
            Value::Record(fields)
        }
        ValueType::Union { alias } => {
            let union = scope
                .unions
                .get(alias)
                .ok_or_else(|| format!("`union:{alias}` names no union the codec imports"))?;
            let first = union
                .cases
                .first()
                .ok_or_else(|| format!("`union:{alias}` declares no case"))?;
            case_value(union, first)?
        }
        _ => Value::Unbound,
    })
}

/// The value of `union` in its case `case`, the case's record blank.
fn case_value(union: &ScopedUnion, case: &ScopedCase) -> Result<Value, String> {
    let record = match &case.record {
        Some(alias) => Some(Box::new(blank(
            &ValueType::Record {
                alias: alias.clone(),
            },
            &union.scope,
        )?)),
        None => None,
    };
    Ok(Value::Case(case.variant.name.clone(), record))
}

/// What `site` writes, its place typed by walking `root`, the codec's type,
/// from the codec's scope, as the binder of a lane types it. `Err` names a
/// step the type does not have or a write the place does not take, which the
/// checks of a grammar against its type (docs/adr/0163, D3) rule out.
fn written(site: &Site, root: &ValueType, root_scope: &TypeScope) -> Result<Writes, String> {
    let mut ty = root.clone();
    let mut scope = root_scope;
    for step in &site.path {
        let (next, next_scope) =
            match (step, &ty) {
                (PathStep::Field(field), ValueType::Record { alias }) => {
                    let record = scope.records.get(alias).ok_or_else(|| {
                        format!("`record:{alias}` names no record the codec imports")
                    })?;
                    let (_, declared) = record
                        .fields
                        .iter()
                        .find(|(id, _)| id == field)
                        .ok_or_else(|| format!("`record:{alias}` declares no field `{field}`"))?;
                    (declared.clone(), &record.scope)
                }
                (PathStep::Present, ValueType::Optional { elem })
                | (PathStep::Last, ValueType::List { elem, .. }) => (elem.as_ref().clone(), scope),
                (PathStep::Case(variant), ValueType::Union { alias }) => {
                    let union = scope.unions.get(alias).ok_or_else(|| {
                        format!("`union:{alias}` names no union the codec imports")
                    })?;
                    let record = union
                        .cases
                        .iter()
                        .find(|case| &case.variant.name == variant)
                        .and_then(|case| case.record.clone())
                        .ok_or_else(|| {
                            format!("`union:{alias}` has no case `{variant}` that holds a record")
                        })?;
                    (ValueType::Record { alias: record }, &union.scope)
                }
                (step, ty) => {
                    return Err(format!(
                        "the step {step:?} has no place in a value of `{ty}`"
                    ))
                }
            };
        ty = next;
        scope = next_scope;
    }
    let numeral = |radix: u32, scalar: &SceType| {
        scalar
            .int_value_range()
            .map(|(least, most)| Writes::Number { radix, least, most })
            .ok_or_else(|| format!("a numeral binds no place of `{ty}`"))
    };
    match (&site.action, &ty) {
        (
            SiteAction::Token {
                value: GrammarTokenValue::Text,
                lower,
                ..
            },
            ValueType::Text { max } | ValueType::Regexp { max },
        ) => Ok(Writes::Text {
            lower: *lower,
            bound: usize::try_from(max.max).unwrap_or(usize::MAX),
        }),
        (
            SiteAction::Token {
                value: GrammarTokenValue::Decimal,
                ..
            },
            ValueType::Scalar(scalar),
        ) => numeral(10, scalar),
        (
            SiteAction::Token {
                value: GrammarTokenValue::Hex,
                ..
            },
            ValueType::Scalar(scalar),
        ) => numeral(16, scalar),
        (SiteAction::Present, ValueType::Optional { elem }) => Ok(Writes::Begin(Value::Optional(
            Some(Box::new(blank(elem, scope)?)),
        ))),
        (SiteAction::Push, ValueType::List { elem, .. }) => Ok(Writes::Push(blank(elem, scope)?)),
        (SiteAction::Case(variant), ValueType::Union { alias }) => {
            let union = scope
                .unions
                .get(alias)
                .ok_or_else(|| format!("`union:{alias}` names no union the codec imports"))?;
            let case = union
                .cases
                .iter()
                .find(|case| &case.variant.name == variant)
                .ok_or_else(|| format!("`union:{alias}` has no case `{variant}`"))?;
            Ok(Writes::Begin(case_value(union, case)?))
        }
        (SiteAction::Variant(variant), ValueType::Scalar(SceType::Enum(reference))) => {
            let declared = scope.enums.get(&reference.alias).ok_or_else(|| {
                format!("`enum:{}` names no enum the codec imports", reference.alias)
            })?;
            if !declared.variants.iter().any(|of| &of.name == variant) {
                return Err(format!(
                    "`enum:{}` declares no variant `{variant}`",
                    reference.alias
                ));
            }
            Ok(Writes::Begin(Value::Variant(variant.clone())))
        }
        (action, ty) => Err(format!(
            "the site that writes {action:?} has no place in a value of `{ty}`"
        )),
    }
}

/// The place `path` leads to in `root` as a read writes it: the element of a
/// list being read its last.
fn reached<'v>(root: &'v mut Value, path: &[PathStep]) -> Option<&'v mut Value> {
    let mut at = root;
    for step in path {
        at = match at {
            Value::Record(fields) => match step {
                PathStep::Field(name) => fields.get_mut(name)?,
                _ => return None,
            },
            Value::Optional(Some(present)) => match step {
                PathStep::Present => &mut **present,
                _ => return None,
            },
            Value::List(items) => match step {
                PathStep::Last => items.last_mut()?,
                _ => return None,
            },
            Value::Case(case, Some(record)) => match step {
                PathStep::Case(name) if name.as_str() == case.as_str() => &mut **record,
                _ => return None,
            },
            _ => return None,
        };
    }
    Some(at)
}

/// The place `path` leads to in `root` as a print reads it: the element of
/// each list on the way the one `indices` names, the outermost list first.
fn found<'v>(root: &'v Value, path: &[PathStep], indices: &[usize]) -> Option<&'v Value> {
    let mut indices = indices.iter();
    let mut at = root;
    for step in path {
        at = match (step, at) {
            (PathStep::Field(name), Value::Record(fields)) => fields.get(name)?,
            (PathStep::Present, Value::Optional(Some(present))) => &**present,
            (PathStep::Last, Value::List(items)) => items.get(*indices.next()?)?,
            (PathStep::Case(name), Value::Case(case, Some(record)))
                if name.as_str() == case.as_str() =>
            {
                &**record
            }
            _ => return None,
        };
    }
    Some(at)
}

/// How a refusal of a print names the place `path` leads to: its fields' and
/// cases' names, or the whole value.
fn shown_place(path: &[PathStep]) -> String {
    let names: Vec<&str> = path
        .iter()
        .filter_map(|step| match step {
            PathStep::Field(name) | PathStep::Case(name) => Some(name.as_str()),
            PathStep::Present | PathStep::Last => None,
        })
        .collect();
    if names.is_empty() {
        "the value itself".to_string()
    } else {
        format!("`{}`", names.join("."))
    }
}

/// A token's lexeme as the value `writes` converts it to, as the runtime's
/// `text`, `decimal` and `hex` convert one (docs/adr/0163, D3).
fn converted(writes: &Writes, lexeme: &str) -> Result<Value, Fault> {
    match writes {
        Writes::Text { lower, bound } => {
            if lexeme.contains('\0') {
                return Err(Fault::Refused(Code::NulInText, None));
            }
            if lexeme.len() > *bound {
                return Err(Fault::Refused(Code::TooLong, Some(*bound)));
            }
            Ok(Value::Text(if *lower {
                lexeme.to_ascii_lowercase()
            } else {
                lexeme.to_string()
            }))
        }
        Writes::Number { radix, least, most } => {
            let (negative, digits) = match lexeme.strip_prefix('-') {
                Some(digits) => (true, digits),
                None => (false, lexeme),
            };
            if digits.is_empty() {
                return Err(Fault::Disagrees(
                    "a token converted as a numeral reads a text with no digit".to_string(),
                ));
            }
            let mut value: i128 = 0;
            for character in digits.chars() {
                let Some(digit) = character.to_digit(*radix) else {
                    return Err(Fault::Disagrees(format!(
                        "a token converted as a numeral reads `{character}`, which is no digit \
                         of it"
                    )));
                };
                let digit = i128::from(digit);
                let scaled = value.checked_mul(i128::from(*radix));
                let next = match scaled {
                    Some(scaled) if negative => scaled.checked_sub(digit),
                    Some(scaled) => scaled.checked_add(digit),
                    None => None,
                };
                let Some(next) = next else {
                    return Err(Fault::Refused(Code::OutOfRange, None));
                };
                value = next;
            }
            if value < *least || value > *most {
                return Err(Fault::Refused(Code::OutOfRange, None));
            }
            Ok(Value::Number(value))
        }
        Writes::Begin(_) | Writes::Push(_) => Err(Fault::Disagrees(
            "a token is read at a site that begins a value".to_string(),
        )),
    }
}

/// The text `held` made one byte longer than `bound` by its last character
/// written again; false where it is no text, the empty one, or the text
/// would pass [`WITNESS_BYTES`].
fn lengthened(held: &mut Value, bound: usize) -> bool {
    let Value::Text(text) = held else {
        return false;
    };
    let Some(last) = text.chars().next_back() else {
        return false;
    };
    if bound >= WITNESS_BYTES {
        return false;
    }
    while text.len() <= bound {
        text.push(last);
    }
    true
}

/// The list `held` given `count` elements by its last element held again;
/// false where it is no list, holds none, holds as many already, or
/// `count` is past [`WITNESS_BYTES`].
fn grown(held: &mut Value, count: usize) -> bool {
    let Value::List(items) = held else {
        return false;
    };
    let Some(last) = items.last().cloned() else {
        return false;
    };
    if count > WITNESS_BYTES || items.len() >= count {
        return false;
    }
    items.resize(count, last);
    true
}

/// The list `held` cut to its first `count` elements; false where it is no
/// list or holds no more.
fn cut(held: &mut Value, count: usize) -> bool {
    let Value::List(items) = held else {
        return false;
    };
    if items.len() <= count {
        return false;
    }
    items.truncate(count);
    true
}

/// A text codec as the build reads and prints by it: its plan, the value a
/// read starts from, and what each site writes.
#[derive(Debug, Clone)]
pub struct Walker<'p> {
    plan: &'p TextPlan,
    blank: Value,
    writes: Vec<Writes>,
}

impl<'p> Walker<'p> {
    /// The walker of `plan`, the plan of a codec that reads a value of `ty`,
    /// named in `scope`, the scope of the codec's own document. `Err` names
    /// what of the plan the type does not hold.
    pub fn new(plan: &'p TextPlan, ty: &ValueType, scope: &TypeScope) -> Result<Self, String> {
        let writes = plan
            .sites
            .iter()
            .map(|site| written(site, ty, scope))
            .collect::<Result<Vec<Writes>, String>>()?;
        Ok(Walker {
            plan,
            blank: blank(ty, scope)?,
            writes,
        })
    }

    /// `text` read by the plan: the value it reads as, or why it has none.
    pub fn read(&self, text: &str) -> Result<Value, Unread> {
        let mut read = Read {
            walker: self,
            text,
            at: 0,
            ahead: None,
            place: Vec::new(),
            value: self.blank.clone(),
        };
        read.node(self.plan.root)?;
        Ok(read.value)
    }

    /// The text of `value`: each literal as the document writes it, a text as
    /// itself, a numeral with no leading zero, a `-` below zero and small
    /// digits, a list's prefix before its first element and its separator
    /// between two, an absent optional and an empty list as nothing, and of a
    /// choice the alternative that reads the value's case or variant
    /// (docs/adr/0163, D2, checks 5 and 6, and D3). `Err` says why the value
    /// has no text: a case or a variant no alternative reads (D4), or a place
    /// that holds no value of the kind its part of the grammar prints.
    ///
    /// Nothing here holds a number to its range, a text to its bound or its
    /// token's language, or a list to its count: the text printed is a text
    /// of the value only where it reads back as the value ([`Self::read`]),
    /// which the caller asks.
    pub fn print(&self, value: &Value) -> Result<String, String> {
        let mut text = String::new();
        self.printed(self.plan.root, value, &mut Vec::new(), &mut text)?;
        Ok(text)
    }

    /// The site `site` of the plan with what it writes.
    fn site(&self, site: u32) -> Result<(&'p Site, &Writes), String> {
        let at = site as usize;
        match (self.plan.sites.get(at), self.writes.get(at)) {
            (Some(found), Some(writes)) => Ok((found, writes)),
            _ => Err(format!(
                "the plan names the site {site}, which it does not hold"
            )),
        }
    }

    /// The text the literal `terminal` is printed as, added to `text`.
    fn literal(&self, terminal: u32, text: &mut String) -> Result<(), String> {
        let spelled = self.plan.literals.get(&terminal).ok_or_else(|| {
            format!("the plan prints the terminal {terminal} as a literal, and holds no text of it")
        })?;
        text.push_str(spelled);
        Ok(())
    }

    /// [`Self::print`] of the node `id`, inside the element `indices` names of
    /// each list around it.
    fn printed(
        &self,
        id: u32,
        value: &Value,
        indices: &mut Vec<usize>,
        text: &mut String,
    ) -> Result<(), String> {
        let node = self
            .plan
            .nodes
            .get(id as usize)
            .ok_or_else(|| format!("the plan names the node {id}, which it does not hold"))?;
        let unheld = |at: &Site| {
            format!(
                "{} holds no value of the kind its part of the grammar prints",
                shown_place(&at.path)
            )
        };
        match node {
            PlanNode::Seq(parts) => {
                for &part in parts {
                    self.printed(part, value, indices, text)?;
                }
                Ok(())
            }
            PlanNode::Literal { terminal, .. } => self.literal(*terminal, text),
            PlanNode::Token { site, .. } => {
                let (at, writes) = self.site(*site)?;
                match (writes, found(value, &at.path, indices)) {
                    (Writes::Text { .. }, Some(Value::Text(lexeme))) => text.push_str(lexeme),
                    (Writes::Number { radix: 16, .. }, Some(Value::Number(number))) => {
                        if *number < 0 {
                            text.push('-');
                        }
                        text.push_str(&format!("{:x}", number.unsigned_abs()));
                    }
                    (Writes::Number { .. }, Some(Value::Number(number))) => {
                        text.push_str(&number.to_string());
                    }
                    _ => return Err(unheld(at)),
                }
                Ok(())
            }
            PlanNode::Field { body, .. } => self.printed(*body, value, indices, text),
            PlanNode::Optional { site, body, .. } => {
                let (at, _) = self.site(*site)?;
                match found(value, &at.path, indices) {
                    Some(Value::Optional(Some(_))) => self.printed(*body, value, indices, text),
                    Some(Value::Optional(None)) => Ok(()),
                    _ => Err(unheld(at)),
                }
            }
            PlanNode::List(list) => {
                let (at, _) = self.site(list.site)?;
                let Some(Value::List(items)) = found(value, &at.path, indices) else {
                    return Err(unheld(at));
                };
                for index in 0..items.len() {
                    let before = if index == 0 {
                        list.prefix
                    } else {
                        list.separator
                    };
                    if let Some(terminal) = before {
                        self.literal(terminal, text)?;
                    }
                    indices.push(index);
                    self.printed(list.body, value, indices, text)?;
                    indices.pop();
                }
                Ok(())
            }
            PlanNode::Choice { alternatives, .. } => {
                let mut held = None;
                for alternative in alternatives {
                    let (at, writes) = self.site(alternative.site)?;
                    let chosen = match (writes, found(value, &at.path, indices)) {
                        (Writes::Begin(Value::Case(of, _)), Some(Value::Case(case, _))) => {
                            held = Some((at, format!("the case `{case}`")));
                            of == case
                        }
                        (Writes::Begin(Value::Variant(of)), Some(Value::Variant(variant))) => {
                            held = Some((at, format!("the variant `{variant}`")));
                            of == variant
                        }
                        _ => return Err(unheld(at)),
                    };
                    if chosen {
                        return self.printed(alternative.body, value, indices, text);
                    }
                }
                Err(match held {
                    Some((at, named)) => format!(
                        "{} holds {named}, which no alternative of the grammar reads \
                         (docs/adr/0163, D4)",
                        shown_place(&at.path)
                    ),
                    None => "the plan holds a choice of no alternative".to_string(),
                })
            }
            PlanNode::End { .. } => Ok(()),
        }
    }

    /// The texts written to be refused that a read refuses, the first of each
    /// code, each with the refusal the read gives it: the empty text, and of
    /// each value of `seeds`, in their order, its text with one place made
    /// what its type does not hold, a number one past its range at each
    /// numeral, a text one byte past its bound at each text, and a list one
    /// element past its bound or one short of the least count it states at
    /// each list. A text past [`WITNESS_BYTES`] is not written. A code that
    /// has no text here is one no such text is refused with.
    pub fn witnesses(&self, seeds: &[Value]) -> Vec<Witness> {
        let mut kept: Vec<Witness> = Vec::new();
        for text in self.written_to_be_refused(seeds) {
            if text.len() > WITNESS_BYTES {
                continue;
            }
            let Err(Unread::Refused(refused)) = self.read(&text) else {
                continue;
            };
            if kept.iter().any(|of| of.refused.code == refused.code) {
                continue;
            }
            kept.push(Witness { text, refused });
        }
        kept
    }

    /// Each text [`Self::witnesses`] reads, in the order it reads them.
    fn written_to_be_refused(&self, seeds: &[Value]) -> Vec<String> {
        let mut texts = vec![String::new()];
        for seed in seeds {
            for (site, writes) in self.plan.sites.iter().zip(&self.writes) {
                match writes {
                    Writes::Number { least, most, .. } => {
                        let past = [
                            most.checked_add(1),
                            least.checked_sub(1).filter(|_| *least < 0),
                        ];
                        for number in past.into_iter().flatten() {
                            texts.extend(self.altered(seed, &site.path, |held| {
                                *held = Value::Number(number);
                                true
                            }));
                        }
                    }
                    Writes::Text { bound, .. } => {
                        texts.extend(
                            self.altered(seed, &site.path, |held| lengthened(held, *bound)),
                        );
                    }
                    Writes::Begin(_) | Writes::Push(_) => {}
                }
            }
            for node in &self.plan.nodes {
                let PlanNode::List(list) = node else {
                    continue;
                };
                let Some(site) = self.plan.sites.get(list.site as usize) else {
                    continue;
                };
                let (least, most) = counts(list);
                texts.extend(
                    self.altered(seed, &site.path, |held| grown(held, most.saturating_add(1))),
                );
                if least > 0 {
                    texts.extend(self.altered(seed, &site.path, |held| cut(held, least - 1)));
                }
            }
        }
        texts
    }

    /// The text of `seed` with the place `path` leads to made what `alter`
    /// makes it; none where the seed has no such place, `alter` leaves it, or
    /// the value has no text.
    fn altered(
        &self,
        seed: &Value,
        path: &[PathStep],
        alter: impl FnOnce(&mut Value) -> bool,
    ) -> Option<String> {
        let mut value = seed.clone();
        let held = reached(&mut value, path)?;
        if !alter(held) {
            return None;
        }
        self.print(&value).ok()
    }
}

/// The least and the most elements `list` holds.
fn counts(list: &PlanList) -> (usize, usize) {
    (
        usize::try_from(list.min).unwrap_or(usize::MAX),
        usize::try_from(list.max).unwrap_or(usize::MAX),
    )
}

/// A token read and not yet taken.
#[derive(Debug, Clone, Copy)]
struct Lexeme {
    terminal: u32,
    start: usize,
    end: usize,
}

/// One read in progress.
struct Read<'w, 'p, 't> {
    walker: &'w Walker<'p>,
    text: &'t str,
    /// The offset after the last token taken.
    at: usize,
    /// The token read at `at` and not yet taken.
    ahead: Option<Lexeme>,
    /// The steps to the place being read.
    place: Vec<Step>,
    /// The value, as far as the read wrote it.
    value: Value,
}

impl Read<'_, '_, '_> {
    fn stop(&self, code: Code, offset: usize, bound: Option<usize>) -> Unread {
        Unread::Refused(Refused {
            code,
            offset,
            place: self.place.clone(),
            bound,
        })
    }

    fn node(&mut self, id: u32) -> Result<(), Unread> {
        let plan = self.walker.plan;
        let Some(node) = plan.nodes.get(id as usize) else {
            return Err(Unread::Disagrees(format!(
                "the plan names the node {id}, which it does not hold"
            )));
        };
        match node {
            PlanNode::Seq(parts) => {
                for &part in parts {
                    self.node(part)?;
                }
                Ok(())
            }
            PlanNode::Literal { point, terminal } => self.take(*point, *terminal).map(|_| ()),
            PlanNode::End { point } => self.take(*point, END).map(|_| ()),
            PlanNode::Token {
                point,
                terminal,
                site,
            } => {
                let lexeme = self.take(*point, *terminal)?;
                let text = self.text;
                let Some(read) = text.get(lexeme.start..lexeme.end) else {
                    return Err(Unread::Disagrees(
                        "a token ends inside a character of the text".to_string(),
                    ));
                };
                let walker = self.walker;
                let (at, writes) = walker.site(*site).map_err(Unread::Disagrees)?;
                let taken = match converted(writes, read) {
                    Ok(taken) => taken,
                    Err(Fault::Refused(code, bound)) => {
                        return Err(self.stop(code, lexeme.start, bound))
                    }
                    Err(Fault::Disagrees(why)) => return Err(Unread::Disagrees(why)),
                };
                match reached(&mut self.value, &at.path) {
                    Some(held) => {
                        *held = taken;
                        Ok(())
                    }
                    None => Err(unplaced(at)),
                }
            }
            PlanNode::Field { member, body } => {
                self.place.push(Step::Member(member.clone()));
                self.node(*body)?;
                self.place.pop();
                Ok(())
            }
            PlanNode::Optional {
                point,
                starts,
                site,
                body,
            } => {
                let next = self.peek(*point)?;
                if starts.contains(&next.terminal) {
                    self.begin(*site)?;
                    self.node(*body)?;
                }
                Ok(())
            }
            PlanNode::List(list) => self.list(list),
            PlanNode::Choice {
                point,
                alternatives,
            } => {
                let next = self.peek(*point)?;
                let Some(chosen) = alternatives
                    .iter()
                    .find(|alternative| alternative.starts.contains(&next.terminal))
                else {
                    return Err(self.stop(Code::Unexpected, next.start, None));
                };
                self.begin(chosen.site)?;
                self.node(chosen.body)
            }
        }
    }

    fn list(&mut self, list: &PlanList) -> Result<(), Unread> {
        let first = self.peek(list.first)?;
        let opens = match list.prefix {
            Some(prefix) => first.terminal == prefix,
            None => list.starts.contains(&first.terminal),
        };
        let (least, most) = counts(list);
        let mut count = 0;
        if opens {
            if let Some(prefix) = list.prefix {
                self.take(list.first, prefix)?;
            }
            loop {
                if count == most {
                    return Err(self.stop(Code::TooMany, self.at, Some(most)));
                }
                self.place.push(Step::Index(count));
                self.begin(list.site)?;
                self.node(list.body)?;
                self.place.pop();
                count += 1;
                let next = self.peek(list.next)?;
                match list.separator {
                    Some(separator) if next.terminal == separator => {
                        self.take(list.next, separator)?;
                    }
                    Some(_) => break,
                    None if list.starts.contains(&next.terminal) => {}
                    None => break,
                }
            }
        }
        if count < least {
            return Err(self.stop(Code::TooFew, first.start, Some(least)));
        }
        Ok(())
    }

    /// The value at `site` begun: an option made present, a list's element
    /// added, or a union's case or an enum's variant chosen.
    fn begin(&mut self, site: u32) -> Result<(), Unread> {
        let walker = self.walker;
        let (at, writes) = walker.site(site).map_err(Unread::Disagrees)?;
        match (writes, reached(&mut self.value, &at.path)) {
            (Writes::Begin(begun), Some(held)) => {
                *held = begun.clone();
                Ok(())
            }
            (Writes::Push(element), Some(Value::List(items))) => {
                items.push(element.clone());
                Ok(())
            }
            _ => Err(unplaced(at)),
        }
    }

    /// The next token, `terminal`, taken: refused as [`Code::Unexpected`]
    /// where the next is another.
    fn take(&mut self, point: u32, terminal: u32) -> Result<Lexeme, Unread> {
        let lexeme = self.peek(point)?;
        if lexeme.terminal != terminal {
            return Err(self.stop(Code::Unexpected, lexeme.start, None));
        }
        self.ahead = None;
        self.at = lexeme.end;
        Ok(lexeme)
    }

    /// The next token, read by the scanner of `point` where none is held: the
    /// longest stretch from `at` one of its terminals reads, else the end
    /// where the text ends and may end here, else a refusal at `at`.
    fn peek(&mut self, point: u32) -> Result<Lexeme, Unread> {
        if let Some(lexeme) = self.ahead {
            return Ok(lexeme);
        }
        let plan = self.walker.plan;
        let Some(scanned) = plan.points.get(point as usize) else {
            return Err(Unread::Disagrees(format!(
                "the plan names the point {point}, which it does not hold"
            )));
        };
        let text = self.text.as_bytes();
        let from = self.at;
        let munch = scanned
            .table
            .as_ref()
            .and_then(|printed| printed.table().longest_match(text, from, &mut ()));
        let lexeme = match munch {
            Some(munch) if munch.end > self.at => {
                let terminal = usize::try_from(munch.state)
                    .ok()
                    .and_then(|state| scanned.ends.get(state));
                let Some(&terminal) = terminal else {
                    return Err(Unread::Disagrees(format!(
                        "the point {point} names no terminal for a state its scanner accepts in"
                    )));
                };
                Lexeme {
                    terminal,
                    start: self.at,
                    end: munch.end,
                }
            }
            _ if scanned.end && self.at == text.len() => Lexeme {
                terminal: END,
                start: self.at,
                end: self.at,
            },
            _ => return Err(self.stop(Code::Unexpected, self.at, None)),
        };
        self.ahead = Some(lexeme);
        Ok(lexeme)
    }
}

/// A site whose place the value read does not hold.
fn unplaced(at: &Site) -> Unread {
    Unread::Disagrees(format!(
        "a site writes {}, which the value being read does not hold",
        shown_place(&at.path)
    ))
}

/// A text codec as a test of the build's walk reads one from its document.
#[cfg(test)]
pub(crate) mod fixture {
    use super::{TextPlan, TypeScope, ValueType, Walker};
    use crate::forge::model::ForgeDocument;
    use std::path::Path;

    /// A text codec read from a directory: its plan, the type it reads and
    /// the scope its document names the type in.
    pub(crate) struct Codec {
        pub(crate) plan: TextPlan,
        pub(crate) ty: ValueType,
        pub(crate) scope: TypeScope,
    }

    impl Codec {
        /// The codec `name` of `dir`, held to its checks as an import is.
        pub(crate) fn of(dir: &Path, name: &str) -> Codec {
            let imported =
                crate::forge::import_source::imported_src(dir, name, &Default::default())
                    .unwrap_or_else(|failure| panic!("{name}: {failure:?}"));
            let parsed = imported.parsed.expect("a forge document");
            let ForgeDocument::Codec(model) = parsed.document else {
                panic!("{name} is no codec");
            };
            let scope = crate::forge::import_source::type_scope(&parsed.imports, dir);
            let plan = crate::forge::grammar::plan(&model, &scope)
                .unwrap_or_else(|refused| panic!("{name}: {refused:?}"));
            let ty = model
                .grammar
                .as_ref()
                .map(|grammar| grammar.sce_type.clone())
                .expect("a grammar");
            Codec { plan, ty, scope }
        }

        /// A codec of the fixtures every lane reads a text by.
        pub(crate) fn fixture(name: &str) -> Codec {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel");
            Codec::of(&dir, name)
        }

        pub(crate) fn walker(&self) -> Walker<'_> {
            Walker::new(&self.plan, &self.ty, &self.scope).expect("the plan fits its type")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::Codec;
    use super::*;
    use std::path::Path;

    fn record(fields: &[(&str, Value)]) -> Value {
        Value::Record(
            fields
                .iter()
                .map(|(name, value)| ((*name).to_string(), value.clone()))
                .collect(),
        )
    }

    fn numeric(number: i128) -> Value {
        Value::Case(
            "numeric".to_string(),
            Some(Box::new(record(&[("number", Value::Number(number))]))),
        )
    }

    fn alphanumeric(text: &str) -> Value {
        Value::Case(
            "alphanumeric".to_string(),
            Some(Box::new(record(&[("text", Value::Text(text.to_string()))]))),
        )
    }

    /// A version of `semver_version.scxml`.
    fn version(numbers: [i128; 3], pre: Vec<Value>, build: &[&str]) -> Value {
        let [major, minor, patch] = numbers;
        record(&[
            ("major", Value::Number(major)),
            ("minor", Value::Number(minor)),
            ("patch", Value::Number(patch)),
            ("pre", Value::List(pre)),
            (
                "build",
                Value::List(
                    build
                        .iter()
                        .map(|identifier| Value::Text((*identifier).to_string()))
                        .collect(),
                ),
            ),
        ])
    }

    /// A sort key of `sort_key.scxml`.
    fn sort_key(field: &str, direction: Option<&str>) -> Value {
        record(&[
            ("field", Value::Text(field.to_string())),
            (
                "direction",
                Value::Optional(direction.map(|name| Box::new(Value::Variant(name.to_string())))),
            ),
        ])
    }

    fn refused(code: Code, offset: usize, place: &[Step], bound: Option<usize>) -> Unread {
        Unread::Refused(Refused {
            code,
            offset,
            place: place.to_vec(),
            bound,
        })
    }

    fn member(name: &str) -> Step {
        Step::Member(name.to_string())
    }

    /// docs/adr/0163, D6 and D12: the build reads a text by a codec's plan as
    /// the lane does. Each text `scenarios/static_lift_version.json` holds
    /// every lane's lift to is read here: one the grammar reads as a value
    /// whose text is the text given, one it refuses with the code, the
    /// pointer, the bound and the offset the scenario states. Turns red if
    /// the walk takes another lexeme than the longest, decides a list or a
    /// choice otherwise, or places a refusal elsewhere than the runtime's
    /// walker does.
    #[test]
    fn a_text_is_read_in_the_build_as_every_lane_reads_it() {
        let codec = Codec::fixture("codec_semver_text.scxml");
        let walker = codec.walker();
        let path = format!(
            "{}/tests/fixtures/static_datamodel/scenarios/static_lift_version.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let scenario: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}")),
        )
        .expect("the scenario is JSON");
        let steps = scenario["steps"].as_array().expect("steps");
        let mut read = 0;
        let mut refusals = 0;
        for step in steps {
            let Some(text) = step["data"]["text"].as_str() else {
                continue;
            };
            let why = &step["expect"]["variables"]["why"];
            match walker.read(text) {
                Ok(value) => {
                    assert!(
                        why.is_null(),
                        "{text} is read, and the scenario refuses it: {why}"
                    );
                    assert_eq!(walker.print(&value).as_deref(), Ok(text), "{value:?}");
                    read += 1;
                }
                Err(Unread::Refused(refusal)) => {
                    assert_eq!(
                        &serde_json::json!({
                            "code": refusal.code.name(),
                            "path": refusal.pointer(),
                            "bound": refusal.bound,
                            "offset": refusal.offset,
                        }),
                        why,
                        "{text}"
                    );
                    refusals += 1;
                }
                Err(Unread::Disagrees(what)) => panic!("{text}: {what}"),
            }
        }
        assert_eq!((read, refusals), (4, 8), "the scenario's texts");
        assert_eq!(
            walker.read("1.4.0-beta.2+build.7"),
            Ok(version(
                [1, 4, 0],
                vec![alphanumeric("beta"), numeric(2)],
                &["build", "7"]
            ))
        );
    }

    /// docs/adr/0163, D2, checks 5 and 6: the text printed of a value reads
    /// back as the value, and a value the codec's encode refuses (D4) is one
    /// whose text does not: an alphanumeric identifier with no letter reads
    /// back as a number, a build identifier that holds a `.` as two, and a
    /// number past its range is refused. A read starts from the blank value
    /// of the codec's type. Turns red if a literal, a list's prefix or its
    /// separator is printed out of its place, if an empty list prints its
    /// prefix, or if a text that reads back as another value is taken for
    /// the value's.
    #[test]
    fn the_text_printed_of_a_value_reads_back_as_the_value_or_not_at_all() {
        let codec = Codec::fixture("codec_semver_text.scxml");
        let walker = codec.walker();
        assert_eq!(
            blank(&codec.ty, &codec.scope),
            Ok(version([0, 0, 0], Vec::new(), &[]))
        );
        for (value, text) in [
            (version([2, 0, 0], Vec::new(), &[]), "2.0.0"),
            (
                version(
                    [1, 0, 0],
                    vec![alphanumeric("alpha-1"), alphanumeric("0a"), numeric(7)],
                    &["001"],
                ),
                "1.0.0-alpha-1.0a.7+001",
            ),
            (
                version([18_446_744_073_709_551_615, 0, 0], Vec::new(), &["a"]),
                "18446744073709551615.0.0+a",
            ),
        ] {
            assert_eq!(walker.print(&value).as_deref(), Ok(text));
            assert_eq!(walker.read(text), Ok(value));
        }
        let unlettered = version([1, 0, 0], vec![alphanumeric("7")], &[]);
        assert_eq!(walker.print(&unlettered).as_deref(), Ok("1.0.0-7"));
        assert_eq!(
            walker.read("1.0.0-7"),
            Ok(version([1, 0, 0], vec![numeric(7)], &[]))
        );
        let dotted = version([1, 0, 0], Vec::new(), &["a.b"]);
        assert_eq!(walker.print(&dotted).as_deref(), Ok("1.0.0+a.b"));
        assert_eq!(
            walker.read("1.0.0+a.b"),
            Ok(version([1, 0, 0], Vec::new(), &["a", "b"]))
        );
        let past = version([18_446_744_073_709_551_616, 0, 0], Vec::new(), &[]);
        assert_eq!(
            walker.print(&past).as_deref(),
            Ok("18446744073709551616.0.0")
        );
        assert_eq!(
            walker.read("18446744073709551616.0.0"),
            Err(refused(Code::OutOfRange, 0, &[member("major")], None))
        );
    }

    /// A value has no text where a case of it is read by no alternative of
    /// the grammar (docs/adr/0163, D4), or where a place of it holds no value
    /// of the kind its part of the grammar prints; each is said by the place.
    /// Turns red if such a value is printed as another's text, or refused
    /// with no place named.
    #[test]
    fn a_value_no_part_of_the_grammar_prints_has_no_text_and_says_where() {
        let codec = Codec::fixture("codec_semver_text.scxml");
        let walker = codec.walker();
        let uncased = version([1, 0, 0], vec![Value::Case("other".to_string(), None)], &[]);
        assert_eq!(
            walker.print(&uncased),
            Err(
                "`pre` holds the case `other`, which no alternative of the grammar reads \
                 (docs/adr/0163, D4)"
                    .to_string()
            )
        );
        let mut unnumbered = version([1, 0, 0], Vec::new(), &[]);
        if let Value::Record(fields) = &mut unnumbered {
            fields.insert("major".to_string(), Value::Text("one".to_string()));
        }
        assert_eq!(
            walker.print(&unnumbered),
            Err("`major` holds no value of the kind its part of the grammar prints".to_string())
        );
        let sort = Codec::fixture("codec_sort_text.scxml");
        assert_eq!(
            sort.walker().print(&sort_key("created", Some("sideways"))),
            Err(
                "`direction` holds the variant `sideways`, which no alternative of the grammar \
                 reads (docs/adr/0163, D4)"
                    .to_string()
            )
        );
    }

    /// docs/adr/0163, D3, over the sort key of `codec_sort_text.scxml`: an
    /// option is there when its prefix is, an enum's variant is the
    /// alternative its literal reads, a literal read in either case is
    /// printed as the document writes it, and a text read in either case is
    /// held in small letters, so a name with a capital has a text that reads
    /// back as another value. Turns red if an absent option prints its
    /// prefix, a variant prints another's literal, or a text is not made
    /// small where its token says so.
    #[test]
    fn an_option_a_variant_and_a_text_made_small_are_read_and_printed() {
        let codec = Codec::fixture("codec_sort_text.scxml");
        let walker = codec.walker();
        assert_eq!(blank(&codec.ty, &codec.scope), Ok(sort_key("", None)));
        assert_eq!(
            walker.read("Created:DESC"),
            Ok(sort_key("created", Some("desc")))
        );
        assert_eq!(
            walker.print(&sort_key("created", Some("desc"))).as_deref(),
            Ok("created:desc")
        );
        assert_eq!(walker.read("created"), Ok(sort_key("created", None)));
        assert_eq!(
            walker.print(&sort_key("created", None)).as_deref(),
            Ok("created")
        );
        assert_eq!(
            walker.print(&sort_key("Created", Some("asc"))).as_deref(),
            Ok("Created:asc")
        );
        assert_eq!(
            walker.read("Created:asc"),
            Ok(sort_key("created", Some("asc")))
        );
        // The option is begun where its prefix is read, and its value is
        // refused where the text ends.
        assert_eq!(
            walker.read("created:"),
            Err(refused(Code::Unexpected, 8, &[member("direction")], None))
        );
    }

    /// docs/adr/0163, D15: the texts written to be refused are the empty
    /// text and the text of a value with one place made what its type does
    /// not hold, each kept with the refusal its read gives, the first of
    /// each code. Over a whole version: a major one past uint64, a build
    /// identifier of 65 bytes and a seventeenth pre-release identifier; a
    /// version with no list and a sort key give the fewer their places
    /// allow, and no value gives the empty text alone. Turns red if a text
    /// is kept under a code its read does not give, if a second text of a
    /// code is kept, or if a place is altered that the value does not hold.
    #[test]
    fn a_text_written_to_be_refused_is_kept_with_the_refusal_its_read_gives() {
        let codec = Codec::fixture("codec_semver_text.scxml");
        let walker = codec.walker();
        let empty = Witness {
            text: String::new(),
            refused: Refused {
                code: Code::Unexpected,
                offset: 0,
                place: vec![member("major")],
                bound: None,
            },
        };
        assert_eq!(walker.witnesses(&[]), std::slice::from_ref(&empty));
        let whole = version(
            [1, 4, 0],
            vec![alphanumeric("beta"), numeric(2)],
            &["build", "7"],
        );
        let bare = version([2, 0, 0], Vec::new(), &[]);
        assert_eq!(
            walker.witnesses(&[whole, bare.clone()]),
            [
                empty.clone(),
                Witness {
                    text: "18446744073709551616.4.0-beta.2+build.7".to_string(),
                    refused: Refused {
                        code: Code::OutOfRange,
                        offset: 0,
                        place: vec![member("major")],
                        bound: None,
                    },
                },
                Witness {
                    text: format!("1.4.0-beta.2+build.{}", "7".repeat(65)),
                    refused: Refused {
                        code: Code::TooLong,
                        offset: 19,
                        place: vec![member("build"), Step::Index(1)],
                        bound: Some(64),
                    },
                },
                Witness {
                    text: format!("1.4.0-beta{}+build.7", ".2".repeat(16)),
                    refused: Refused {
                        code: Code::TooMany,
                        offset: 41,
                        place: vec![member("pre")],
                        bound: Some(16),
                    },
                },
            ]
        );
        assert_eq!(
            walker.witnesses(&[bare]),
            [
                empty,
                Witness {
                    text: "18446744073709551616.0.0".to_string(),
                    refused: Refused {
                        code: Code::OutOfRange,
                        offset: 0,
                        place: vec![member("major")],
                        bound: None,
                    },
                },
            ]
        );
        let sort = Codec::fixture("codec_sort_text.scxml");
        assert_eq!(
            sort.walker()
                .witnesses(&[sort_key("created", Some("desc"))]),
            [
                Witness {
                    text: String::new(),
                    refused: Refused {
                        code: Code::Unexpected,
                        offset: 0,
                        place: vec![member("field")],
                        bound: None,
                    },
                },
                Witness {
                    text: format!("create{}:desc", "d".repeat(27)),
                    refused: Refused {
                        code: Code::TooLong,
                        offset: 0,
                        place: vec![member("field")],
                        bound: Some(32),
                    },
                },
            ]
        );
    }

    /// A codec of the record `pair` written into `dir`: a signed byte and a
    /// list of two or three bytes, each a hexadecimal numeral. Its grammar
    /// prints a text of every value of the record, so it states no encode
    /// that may fail.
    fn hex_pair(dir: &Path) -> Codec {
        std::fs::write(
            dir.join("pair.scxml"),
            r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="pair" sce:event-name="pair">
  <datamodel>
    <data id="low" sce:type="int8" sce:direction="in"/>
    <data id="words" sce:type="list&lt;uint8&gt;[2..3]" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
        )
        .expect("write the record");
        std::fs::write(
            dir.join("probe.scxml"),
            r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="codec" name="probe" sce:encoding="grammar"
       sce:type="record:Pair">
  <sce:import kind="event-schema" src="pair.scxml" as="Pair"/>
  <sce:token name="hex" regexp="-?(0|[1-9a-f][0-9a-f]*)" value="hex"/>
  <sce:rule name="pair" type="record:Pair">
    <sce:field name="low" token="hex"/>
    <sce:list field="words">
      <sce:prefix>:</sce:prefix>
      <sce:separator>,</sce:separator>
      <sce:element token="hex"/>
    </sce:list>
  </sce:rule>
</scxml>
"#,
        )
        .expect("write the codec");
        Codec::of(dir, "probe.scxml")
    }

    /// A pair of [`hex_pair`].
    fn pair(low: i128, words: &[i128]) -> Value {
        record(&[
            ("low", Value::Number(low)),
            (
                "words",
                Value::List(words.iter().map(|word| Value::Number(*word)).collect()),
            ),
        ])
    }

    /// docs/adr/0163, D3 and D6: a hexadecimal numeral is printed in small
    /// digits with a `-` below zero and read into its type's range, and a
    /// list that states a least count is refused short of it, at the offset
    /// the list is looked for and with the count as its bound, as one past
    /// its most is where the element past it starts. The texts written to be
    /// refused hold one of each code such a codec refuses with. Turns red if
    /// a negative numeral loses its sign, if a number below its range is
    /// read, or if a list short of its count is read as a value.
    #[test]
    fn a_hexadecimal_numeral_and_a_list_with_a_least_count_are_held_to_their_type() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let codec = hex_pair(dir.path());
        let walker = codec.walker();
        assert_eq!(walker.read("-80:1f,0"), Ok(pair(-128, &[31, 0])));
        assert_eq!(
            walker.print(&pair(-128, &[31, 0])).as_deref(),
            Ok("-80:1f,0")
        );
        let words = [member("words")];
        assert_eq!(
            walker.read("80:1,2"),
            Err(refused(Code::OutOfRange, 0, &[member("low")], None))
        );
        assert_eq!(
            walker.read("0:1"),
            Err(refused(Code::TooFew, 1, &words, Some(2)))
        );
        assert_eq!(
            walker.read("0"),
            Err(refused(Code::TooFew, 1, &words, Some(2)))
        );
        assert_eq!(
            walker.read("0:1,2,3,4"),
            Err(refused(Code::TooMany, 8, &words, Some(3)))
        );
        let codes: Vec<(Code, String)> = walker
            .witnesses(&[pair(-128, &[31, 0])])
            .into_iter()
            .map(|witness| (witness.refused.code, witness.text))
            .collect();
        assert_eq!(
            codes,
            [
                (Code::Unexpected, String::new()),
                (Code::OutOfRange, "80:1f,0".to_string()),
                (Code::TooMany, "-80:1f,0,0,0".to_string()),
                (Code::TooFew, "-80:1f".to_string()),
            ]
        );
    }

    /// RFC 6901, section 3: the pointer to a place writes `~` as `~0` and
    /// `/` as `~1` in a member's name, and an element by its index; the
    /// whole value is the empty pointer. Turns red if a name is written
    /// unescaped or a step loses its `/`.
    #[test]
    fn the_place_of_a_refusal_is_written_as_a_pointer() {
        let at = |place: Vec<Step>| Refused {
            code: Code::Unexpected,
            offset: 0,
            place,
            bound: None,
        };
        assert_eq!(at(Vec::new()).pointer(), "");
        assert_eq!(
            at(vec![member("a/b~c"), Step::Index(3), member("d")]).pointer(),
            "/a~1b~0c/3/d"
        );
        assert_eq!(
            Code::ALL.map(Code::name),
            [
                "unexpected",
                "outOfRange",
                "tooLong",
                "tooMany",
                "tooFew",
                "nulInText"
            ]
        );
    }
}
