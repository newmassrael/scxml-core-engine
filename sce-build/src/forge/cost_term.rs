// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The cost of a call of an algorithm, as a term of the bounds its document
//! states (docs/adr/0169, D2 item 5), over the algebra of [`crate::forge::term`].
//!
//! The unit is a tick: one for each statement executed and one for each
//! operator or read of an expression. A built-in operation that costs more
//! than its operator (a comparison of two texts, a key looked up in a map, an
//! append of a byte string) costs what its contract in
//! [`crate::forge::intrinsic_registry::OPERATION_COSTS`] declares, a term of the length
//! it walks. The rules are syntax-directed and every one is an upper bound:
//!
//! * a sequence costs the sum of its statements;
//! * an `<sce:if>` its condition and the larger of its branches;
//! * a `<sce:foreach>` over `x` costs `|x| * (1 + body)`, with `|x|` at most the
//!   bound of `x`;
//! * a `<sce:while>` one test of its condition more than it makes passes, and
//!   each pass a test and its body; it makes at most `max-iter` passes, and
//!   fewer where its condition counts them (a counted loop, below);
//! * a call the callee's term, each length of a parameter replaced by the
//!   length of the argument the call hands it, so a summary of each algorithm
//!   composes into its callers';
//! * a `return` ends nothing the sum counts: the term is of every statement
//!   of the body, an over-approximation of any one path through it.
//!
//! A counted loop (docs/adr/0169, the amendment of 2026-12-11) is a
//! `<sce:while>` whose condition holds, as a conjunct, `v < E` or `v <= E`
//! (or `E > v`, `E >= v`) of a counter `v` that the statement before it in
//! its block sets last, to an integer or to an enclosing loop's counter plus
//! or minus one, and that its body raises by an integer of at least 1 once, at
//! its top, and writes nowhere else; `E` is an integer, the length of a text
//! or a list its body does not write, or a sum of them. A pass is made only
//! where `v` is below `E`, and each raises `v`, so its passes are at most
//! the values from `v`'s least start to `E`'s bound: the least of that and
//! `max-iter` at the build's values. Where the counter starts at an enclosing
//! counted loop's counter plus `c`, it starts later each pass of that loop,
//! and its passes summed over the passes of that loop are at most the sum
//! `1 + 2 + ... + (E - c)`, the count of pairs `C(E - c + 1, 2)` (`Term::pairs`):
//! the triangular walk of every pair costs `n(n-1)/2` passes, not `n^2`. Every
//! other loop is held to its `max-iter`.
//!
//! A length the document states no bound for (a bound of a generic's bound
//! parameters, an open value, a record of a document that cannot be read) is
//! a variable with no value at the build, so the term has none there and its
//! budget is not judged: that the length is bounded is another obligation's
//! (`algorithm/param-unbounded`, `algorithm/while-unbounded`).
//!
//! The term's value at the build's limits is held to the budget the
//! algorithm declares (`<sce:budget ticks>` in its signature) or to the default
//! of a call, [`DEFAULT_CALL_BUDGET`], and a term past it is refused
//! (`obligation/cost-over-budget`), the term and its value in the message.

use crate::forge::import_context::ImportContext;
use std::path::{Path, PathBuf};

use crate::ecmascript::builtins::VALUE_GLOBALS;
use crate::forge::bound_expr::BoundExpr;
use crate::forge::budget::DeclaredBudget;
use crate::forge::error::{ForgeError, ValidationError};
use crate::forge::exemption::{self, Exemption};
use crate::forge::expr::decimal::DecimalOp;
use crate::forge::expr::{
    build_limit_name, parse_to_ast, tested_literal, vocabulary_names, BinOp, BuiltIn, ExprKind,
    TypedExpr,
};
use crate::forge::import_source::Imported;
use crate::forge::intrinsic_registry::{
    lookup_symbol, operation_cost, placing_comparisons, Operation,
};
use crate::forge::iteration_bound::IterationBound;
use crate::forge::model::{
    AlgorithmConstType, AlgorithmModel, AlgorithmStmt, EventSchemaModel, ForgeDocument,
    ForgeImport, ForgeKind, SceType,
};
use crate::forge::narrowing::Writes;
use crate::forge::regexp_literal::{self, Walk};
use crate::forge::term::{Atom, Term};
use crate::forge::text_bound::{integer_text_bound, longest_text};
use crate::forge::types::InferredType;
use crate::forge::value_type::{Bound, DecimalType, MapLookup, TypeOf, WrittenType};
use sce_rust_regexp::Test;

/// The budget of a call of an algorithm that declares none: 2^24 ticks
/// (docs/adr/0169, the review's settlement of Open question 1).
pub const DEFAULT_CALL_BUDGET: u64 = 1 << 24;

/// The budget of a macrostep of a statechart that declares none: 2^26 ticks
/// (docs/adr/0169, the review's settlement of Open question 1).
pub const DEFAULT_MACROSTEP_BUDGET: u64 = 1 << 26;

/// How many documents deep the cost of a callee is read through the documents
/// it imports in turn: past it a callee is one whose cost is not read.
const CALLEE_DEPTH: usize = 16;

/// Each field of a record, by its name, with what it holds.
pub type Fields = Vec<(String, Shape)>;

/// The cells a value of `shape` holds at its bound: a number, a `bool` or a value
/// of an enum one, a value whose kind the analysis does not read a count with no
/// bound, a text or a byte string a cell a byte, a list each element's, a map each
/// entry's key and value, a record each field's, a union its tag and the fields of
/// the case that holds the most. What a store of the value whole copies
/// (docs/adr/0223, D5).
pub fn cells(shape: &Shape) -> Term {
    match shape {
        Shape::Scalar | Shape::Decimal(_) => Term::constant(1),
        Shape::Unknown => Term::atom(Atom::unbounded("a value whose kind is not read")),
        Shape::Text(len) => len.clone(),
        Shape::Seq { len, elem } => len.times(&cells(elem)),
        Shape::Keyed {
            len, key, value, ..
        } => len.times(&cells(key).plus(&cells(value))),
        Shape::Record(fields) => fields_cells(fields),
        Shape::Union { cases, .. } => cases
            .iter()
            .map(|fields| fields_cells(fields))
            .reduce(|most, case| most.max(&case))
            .unwrap_or_default()
            .plus(&Term::constant(1)),
        Shape::Optional(held) => cells(held),
    }
}

/// What a statement that writes a value of `shape` into another place costs
/// beside its own tick, where that tick is another operation's: each cell of the
/// value at its bound (docs/adr/0223, D5, as amended 2026-12-31). A number is
/// written in the statement's tick, as an assignment of one is
/// ([`Analysis::stored`]).
pub fn copied(shape: &Shape) -> Term {
    match shape {
        Shape::Scalar | Shape::Decimal(_) => Term::zero(),
        Shape::Text(_)
        | Shape::Seq { .. }
        | Shape::Keyed { .. }
        | Shape::Record(_)
        | Shape::Union { .. }
        | Shape::Optional(_)
        | Shape::Unknown => cells(shape),
    }
}

/// What a search of a map or a set of at most `entries` entries for a key costs, a
/// lookup's, a put's or a remove's: the key read once, where a lane hashes it, and
/// the keys compared with it, a tick and each cell of the key at its bound
/// (docs/adr/0169, R4 as amended 2026-12-31). A number is hashed and compared in the
/// tick. Of a map whose type names no lookup the keys are each entry's
/// (`KeyedAccess`); of one of the sorted lookup one for each halving of the entries
/// (`KeyedSearch`, docs/adr/0263, D5).
fn searched(entries: &Term, key: &Shape, lookup: MapLookup) -> Term {
    let read = copied(key);
    let each = Term::constant(1).plus(&read);
    match lookup {
        MapLookup::Hashed => contract(Operation::KeyedAccess, &entries.times(&each).plus(&read)),
        // docs/adr/0263, D5: a binary search compares one key for each
        // halving of the entries, and hashes none.
        MapLookup::Sorted => contract(
            Operation::KeyedSearch,
            &halvings(entries).times(&each).plus(&read),
        ),
    }
}

/// The cells of each of `fields`.
fn fields_cells(fields: &[(String, Shape)]) -> Term {
    fields
        .iter()
        .fold(Term::zero(), |sum, (_, field)| sum.plus(&cells(field)))
}

/// What a value is, as far as what an operation on it costs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// A number, a `bool` or an enum value: every operation on it is one tick.
    Scalar,
    /// A decimal (docs/adr/0162): one tick as any number is, and joined to a text
    /// its canonical text, which is longer than an integer's. Of an operation the
    /// type of whose result is not read here it is the widest
    /// ([`DecimalType::WIDEST`]).
    Decimal(DecimalType),
    /// A text or a byte string of at most this many bytes.
    Text(Term),
    /// A list of at most `len` elements, each an `elem`.
    Seq { len: Term, elem: Box<Shape> },
    /// A map or a set of at most `len` entries; a set's value is its key.
    /// `order` is the alias of the comparison its type names its order by
    /// (docs/adr/0207, D1), `None` for the order each key was first put.
    Keyed {
        len: Term,
        key: Box<Shape>,
        value: Box<Shape>,
        order: Option<String>,
        /// How a key is found (docs/adr/0263, D1).
        lookup: MapLookup,
    },
    /// A record, each field with what it holds.
    Record(Fields),
    /// A union: the key its tag is written under, and the fields of each case.
    Union { tag: String, cases: Vec<Fields> },
    /// A record or a union that may be absent: `.value` names the present one,
    /// and never a field called `value`. An optional of any other type is read as
    /// what it holds, which `.value` names too.
    Optional(Box<Shape>),
    /// A value whose kind the analysis does not read: a node of an inductive
    /// document, a value of a type parameter, a record or a union whose document
    /// is not read.
    Unknown,
}

/// What `a + b` makes ([`Analysis::sum`]).
enum Sum {
    /// The sum of two numbers, the number it is, one tick.
    Number(Shape),
    /// A text of at most this many bytes: the two joined.
    Text(Term),
    /// Either, since the shape of an operand is not read: a number, or a text
    /// of at most this many bytes, a length with no value at the build.
    Unread(Term),
}

/// What an import gives the cost of a body that imports it
/// ([`crate::forge::import_context::ImportContext::cost`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportCost {
    /// An algorithm: what a call of it costs.
    Algorithm(AlgorithmCost),
    /// An event schema: each field of a record of it.
    Record(Fields),
    /// A union: the key of its tag, and the fields of each case.
    Union { tag: String, cases: Vec<Fields> },
    /// An algorithm whose document is not read: one a cycle of imports
    /// reaches again, or past [`CALLEE_DEPTH`]. A call of it has no bound.
    Unread,
}

/// What a call of an algorithm costs: a term over the lengths of its
/// parameters, each [`Atom::Size`] of a parameter's name, and the bounds of its
/// body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlgorithmCost {
    /// The parameters, in the order a call hands them.
    pub params: Vec<String>,
    /// The ticks a call costs at most.
    pub term: Term,
    /// What the call answers.
    pub returns: Shape,
    /// The budget the algorithm declares, if it declares one.
    pub budget: Option<u64>,
}

/// The budget a cost is held to (docs/adr/0169, D2 item 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Budget {
    /// A call of an algorithm: the budget its signature declares, or the
    /// default of a call.
    Call(Option<u64>),
    /// A macrostep of a statechart: the budget its root declares, or the
    /// default of a macrostep.
    Macrostep(Option<u64>),
    /// A macrostep of a statechart, held to the reaction budget the
    /// deployment it runs in declares.
    Reaction(u64),
}

impl Budget {
    /// The most ticks the budget admits.
    pub fn ticks(self) -> u64 {
        match self {
            Self::Call(declared) => declared.unwrap_or(DEFAULT_CALL_BUDGET),
            Self::Macrostep(declared) => declared.unwrap_or(DEFAULT_MACROSTEP_BUDGET),
            Self::Reaction(ticks) => ticks,
        }
    }

    /// What the budget holds the cost of, as a refusal names it.
    fn what(self) -> &'static str {
        match self {
            Self::Call(_) => "a call",
            Self::Macrostep(_) | Self::Reaction(_) => "a macrostep",
        }
    }

    /// The budget and where it comes from, as a refusal names it.
    fn phrase(self) -> String {
        match self {
            Self::Call(Some(ticks)) | Self::Macrostep(Some(ticks)) => {
                format!("the budget it declares, {ticks}")
            }
            Self::Call(None) => {
                format!("the default budget of an algorithm call, 2^24 = {DEFAULT_CALL_BUDGET}")
            }
            Self::Macrostep(None) => {
                format!("the default budget of a macrostep, 2^26 = {DEFAULT_MACROSTEP_BUDGET}")
            }
            Self::Reaction(ticks) => {
                format!("the reaction budget its deployment declares, {ticks}")
            }
        }
    }

    /// What makes the document pass, as a refusal names it.
    fn remedy(self) -> &'static str {
        match self {
            Self::Call(_) => {
                "make the work it does smaller, or declare the budget it needs in its \
                 signature, <sce:budget ticks=\"N\"/>"
            }
            Self::Macrostep(_) => {
                "make the microstep that starts a macrostep, or each one after it, cost less, \
                 or declare the budget it needs as a child of <scxml>, <sce:budget ticks=\"N\"/>"
            }
            Self::Reaction(_) => {
                "make the microstep that starts a macrostep, or each one after it, cost less, \
                 or raise the deployment's reaction_budget_ticks"
            }
        }
    }
}

/// The refusal of `term`, the cost of what `subject` names, where its value at the
/// build's limits passes `budget`; `None` where it is within it, and where it has no
/// value at the build. `parts` says what the cost is made of, after its value, as
/// [`crate::macrostep_cost::MacrostepCost::parts`] says a macrostep's; empty for a
/// cost read whole.
pub fn over_budget(
    subject: &str,
    term: &Term,
    parts: &str,
    budget: Budget,
) -> Option<ValidationError> {
    let value = term.at_build()?;
    if value <= u128::from(budget.ticks()) {
        return None;
    }
    Some(ValidationError::ObligationCostOverBudget {
        subject: subject.to_string(),
        what: budget.what().to_string(),
        term: term.to_string(),
        at: at_limits(term),
        value: value.to_string(),
        parts: parts.to_string(),
        budget: budget.phrase(),
        remedy: budget.remedy().to_string(),
        by_deployment: matches!(budget, Budget::Reaction(_)),
    })
}

/// `term`, the cost of what `subject` names, held to `budget` unless `exempt`
/// waives it (docs/adr/0169, D4): the refusal of a term past the budget where
/// nothing waives it, and of an exemption where the term is within the budget
/// or has no value at the build, since it then waives nothing the generator
/// derives. A cost with no term (a macrostep of no bounded length) has no
/// value either. `parts` is what a refusal says the cost is made of
/// ([`over_budget`]).
pub fn held(
    subject: &str,
    term: Option<&Term>,
    parts: &str,
    budget: Budget,
    exempt: Option<&Exemption>,
) -> Result<(), Box<ValidationError>> {
    let refusal = term.and_then(|term| over_budget(subject, term, parts, budget));
    match (refusal, exempt) {
        (Some(refusal), None) => Err(Box::new(refusal)),
        (Some(_), Some(_)) | (None, None) => Ok(()),
        (None, Some(exemption)) => Err(Box::new(
            ValidationError::ObligationExemptionMatchesNothing {
                subject: subject.to_string(),
                obligation: exemption.obligation.clone(),
                why: match term.and_then(Term::at_build) {
                    Some(value) => format!(
                        "the cost of {} is at most {value} ticks at this build's limits, within {}",
                        budget.what(),
                        budget.phrase()
                    ),
                    None => format!(
                        "the cost of {} has no value at this build's limits, so no budget is judged",
                        budget.what()
                    ),
                },
            },
        )),
    }
}

/// The refusal of a budget a document declares over a cost with no value at
/// the build's limits: `cost` is the cost's term, or why it has none, and
/// `written` the budget as the document writes it
/// ([`crate::forge::budget::DeclaredBudget::written`]). A cost with no value
/// is never compared with a budget ([`over_budget`]), so a budget declared over
/// one would read as a bound and bind nothing. `None` for a cost with a value,
/// and for a budget no document declares: its kind's default, or the reaction
/// budget of a deployment.
pub fn unbounded_under_budget(
    subject: &str,
    cost: Result<&Term, &str>,
    budget: Budget,
    written: &str,
) -> Option<ValidationError> {
    if !matches!(budget, Budget::Call(Some(_)) | Budget::Macrostep(Some(_))) {
        return None;
    }
    let why = match cost {
        Ok(term) if term.at_build().is_some() => return None,
        Ok(term) => {
            let unbounded: Vec<String> = term
                .unbounded_atoms()
                .into_iter()
                .map(|atom| format!("`{atom}`"))
                .collect();
            format!(
                "its term `{term}` reads {}, which no bound states",
                unbounded.join(", ")
            )
        }
        Err(why) => why.to_string(),
    };
    Some(ValidationError::ObligationBudgetOverUnboundedCost {
        subject: subject.to_string(),
        what: budget.what().to_string(),
        budget: budget.phrase(),
        why,
        written: written.to_string(),
    })
}

/// Each bound `term` reads, at its value at this build, as a refusal prints
/// them: `, `|known|` = 4096 at this build's limits`; empty for a term that reads
/// none.
pub fn at_limits(term: &Term) -> String {
    let read: Vec<String> = term
        .atoms()
        .into_iter()
        .filter_map(|atom| match atom {
            Atom::Limit { name, value } => Some(format!("`{name}` = {value}")),
            Atom::Size {
                bound: Some(bound), ..
            } => Some(format!("`{atom}` = {bound}")),
            Atom::Size { bound: None, .. } | Atom::BuildLimit { .. } => None,
        })
        .collect();
    if read.is_empty() {
        String::new()
    } else {
        format!(", {} at this build's limits", read.join(", "))
    }
}

/// The cost of a call of `m` held to its budget (docs/adr/0169, D2 item 5): the
/// judge every backend's route runs over an algorithm's body
/// (`judge_algorithm_body`), with what each import costs read where the
/// import is enriched.
pub fn check(m: &AlgorithmModel, imports: &[ImportContext]) -> Result<(), ForgeError> {
    // A budget of a generic's bound parameters has no value until an
    // instance gives each its number: the generic is compared once where it
    // is read (`check_generic`), and each instance is the document it is.
    if m.signature
        .budget
        .as_ref()
        .is_some_and(DeclaredBudget::over_parameters)
    {
        return Ok(());
    }
    let known = import_costs(imports);
    let cost = algorithm_cost(m, &known);
    held(
        &format!("algorithm '{}'", m.name),
        Some(&cost.term),
        "",
        Budget::Call(m.signature.budget.as_ref().map(|budget| budget.ticks)),
        exemption::of(&m.signature.exemptions, exemption::COST),
    )
    .map_err(Into::into)
}

/// The cost of a call of `m`, a generic that imports nothing and declares
/// only bound parameters, compared once where it is read (docs/adr/0169, D2
/// item 5): its term, each length a bound parameter bounds read as the
/// parameter's expression, held to its budget, a term of the same parameters,
/// coefficient by coefficient. Where every arm of the term is at most the
/// budget so, the cost of a call is within the budget at every instance, since
/// every atom is a natural. Where the term and the budget read no parameter,
/// every instance costs what the generic does and is held to the same budget,
/// so a term past it is refused here, at the generic's own line, with no
/// instance. Every other generic is judged on each instance, as the document it
/// is generated as. A `cost` exemption is judged as the comparison is: refused
/// where every instance is within the budget, and where the term and the budget
/// read no parameter, as a written algorithm's is (docs/adr/0169, D4).
///
/// A generic that imports, or takes an algorithm parameter, calls what this
/// read gives no cost, and a value of a type parameter is a shape whose
/// operations the term counts as one tick where an instance's argument may be
/// a text an operation walks: each is judged on its instances alone, and the
/// caller asks this of none of them.
pub fn check_generic(m: &AlgorithmModel) -> Result<(), Box<ValidationError>> {
    let cost = algorithm_cost(m, &[]);
    let declared = m.signature.budget.as_ref();
    let budget = declared.map_or_else(
        || BoundExpr::natural(DEFAULT_CALL_BUDGET),
        DeclaredBudget::form,
    );
    let subject = format!("algorithm '{}'", m.name);
    let exempt = exemption::of(&m.signature.exemptions, exemption::COST);
    if within_at_every_instance(&cost.term, &budget) {
        return match exempt {
            Some(exemption) => Err(Box::new(
                ValidationError::ObligationExemptionMatchesNothing {
                    subject,
                    obligation: exemption.obligation.clone(),
                    why: format!(
                        "the cost of a call, `{}`, is within its budget at every instance",
                        cost.term
                    ),
                },
            )),
            None => Ok(()),
        };
    }
    // A budget of the parameters, or a term with no value until an instance
    // gives each its number, is judged on each instance.
    if budget.constant_value().is_none() || cost.term.at_build().is_none() {
        return Ok(());
    }
    held(
        &subject,
        Some(&cost.term),
        "",
        Budget::Call(declared.map(|budget| budget.ticks)),
        exempt,
    )
}

/// Whether `term`, the cost of a generic, is at most `budget` at every
/// instance: each of its arms, read as an expression of the bound parameters,
/// at most `budget` coefficient by coefficient. A length with no bound and no
/// expression of the parameters leaves the term unread, and so not within.
pub fn within_at_every_instance(term: &Term, budget: &BoundExpr) -> bool {
    let arms = term.arms_over(&|atom| match atom {
        Atom::Limit { value, .. } => Some(BoundExpr::natural(*value)),
        Atom::Size {
            over: Some(expr), ..
        } => Some(expr.clone()),
        Atom::Size {
            bound: Some(bound), ..
        } => Some(BoundExpr::natural(*bound)),
        Atom::Size { .. } | Atom::BuildLimit { .. } => None,
    });
    arms.is_some_and(|arms| arms.iter().all(|arm| arm.at_most(budget)))
}

/// What a call of `m` costs, with `imports` what each of its imports costs, by
/// the alias it imports it under.
pub fn algorithm_cost(m: &AlgorithmModel, imports: &[(String, ImportCost)]) -> AlgorithmCost {
    let mut analysis = Analysis::of(m, imports, true);
    let term = analysis.body(&m.body);
    let returns = m
        .signature
        .return_type
        .as_ref()
        .map_or(Shape::Scalar, |ty| analysis.type_shape(ty, "the return"));
    AlgorithmCost {
        params: m
            .signature
            .params
            .iter()
            .map(|param| param.name.clone())
            .collect(),
        term,
        returns,
        budget: m.signature.budget.as_ref().map(|budget| budget.ticks),
    }
}

/// What each import of `imports` costs, by the alias it is imported under:
/// what [`crate::forge::import_context::ImportContext::cost`] read where the import was enriched.
pub fn import_costs(imports: &[ImportContext]) -> Vec<(String, ImportCost)> {
    imports
        .iter()
        .filter_map(|import| Some((import.alias.clone(), import.cost.clone()?)))
        .collect()
}

/// The ticks each statement of a body spends of its own, apart from the
/// statements it holds and from the work of an algorithm it calls
/// (docs/adr/0169, D2 item 5): what a body generated to count its ticks adds
/// where each statement runs. Summed over a run, the count is at most the term
/// of the call at the lengths of its arguments, the bound
/// `a_call_costs_no_more_than_its_term` holds the rules to.
pub struct OwnTicks<'a> {
    analysis: Analysis<'a>,
}

impl<'a> OwnTicks<'a> {
    /// The ticks of the statements of `m`, with `imports` what each of its
    /// imports costs ([`import_costs`]).
    pub fn of(m: &AlgorithmModel, imports: &'a [(String, ImportCost)]) -> Self {
        let mut analysis = Analysis::of(m, imports, false);
        analysis.bind_all(&m.body);
        Self { analysis }
    }

    /// What `stmt`, a statement of the body, spends of its own each time it
    /// runs: a term of the lengths of the parameters, the bounds of the body
    /// and the build's limits.
    pub fn of_statement(&self, stmt: &AlgorithmStmt) -> Term {
        self.analysis.own(stmt)
    }

    /// What each pass of `stmt` spends of its own where the pass starts, for
    /// a `<sce:while>`: the test of its condition that let the pass in.
    /// `None` for every other statement.
    pub fn of_pass(&self, stmt: &AlgorithmStmt) -> Option<Term> {
        self.analysis.pass(stmt)
    }
}

/// What the content of a statechart reads and writes costs, over the
/// variables of its data model and what each algorithm it imports costs
/// (docs/adr/0169, D2 item 5): the expressions and the stores of the
/// microsteps of a macrostep, which [`crate::macrostep_cost`] sums by the rules
/// a body's statements are summed by.
pub struct ContentCost<'a> {
    analysis: Analysis<'a>,
}

impl<'a> ContentCost<'a> {
    /// No variable in scope, with `imports` what each import costs
    /// ([`imports_cost`]).
    pub fn of(imports: &'a [(String, ImportCost)]) -> Self {
        Self {
            analysis: Analysis {
                imports,
                scope: Vec::new(),
                callees: true,
                loops: Vec::new(),
                graphs: Vec::new(),
            },
        }
    }

    /// Put the variable `name`, of the type `ty` it is written with, in scope.
    pub fn declare_typed(&mut self, name: &str, ty: &WrittenType) {
        let shape = self.analysis.type_shape(ty, name);
        self.analysis.declare(name, shape);
    }

    /// Put `name`, holding what `shape` says, in scope.
    pub fn declare(&mut self, name: &str, shape: Shape) {
        self.analysis.declare(name, shape);
    }

    /// How many names are in scope: what [`Self::release`] goes back to.
    pub fn mark(&self) -> usize {
        self.analysis.scope.len()
    }

    /// End every name declared since `mark`.
    pub fn release(&mut self, mark: usize) {
        self.analysis.scope.truncate(mark);
    }

    /// What the expression `text` costs, a call's callee among it.
    pub fn expr(&self, text: &str) -> Term {
        self.analysis.expr(text)
    }

    /// What the expression `text` costs where a statement writes its value into
    /// another place, each cell of its value among it ([`copied`]).
    pub fn given(&self, text: &str) -> Term {
        self.analysis.given(text)
    }

    /// What the value of the expression `text` is.
    pub fn shape(&self, text: &str) -> Shape {
        self.analysis.tree_shape(text)
    }

    /// What a store into the place `target` costs, its own tick its base.
    pub fn store(&self, target: &str) -> Term {
        self.analysis.stored(&self.analysis.tree_shape(target))
    }

    /// The entries of the map or the set `target` names.
    pub fn entries(&self, target: &str) -> Term {
        self.analysis.entries(target)
    }

    /// What a put into the map or the set `target` names costs, apart from
    /// its key's and its value's expressions: its search, the entry it writes, its
    /// value where it is `valued`, and for a map whose type names its order the
    /// move of the order and the calls of its comparison (docs/adr/0207, D5).
    pub fn put(&self, target: &str, valued: bool) -> Term {
        self.analysis.put(target, valued)
    }

    /// What a remove from the map or the set `target` names costs, apart
    /// from its key's expression: its search, and for a map whose type names
    /// its order the scan and the move of the order (docs/adr/0207, D5).
    pub fn remove(&self, target: &str) -> Term {
        self.analysis.remove(target)
    }

    /// How many rounds a walk of `source` makes at most, and what its item
    /// and its key are.
    pub fn walked(&self, source: &str) -> (Term, Shape, Shape) {
        self.analysis.walked(source)
    }
}

impl<'a> Analysis<'a> {
    /// The walk of the body of `m`, its parameters and its constants in
    /// scope.
    fn of(m: &AlgorithmModel, imports: &'a [(String, ImportCost)], callees: bool) -> Self {
        let mut analysis = Self {
            imports,
            scope: Vec::new(),
            callees,
            loops: Vec::new(),
            graphs: m
                .body
                .iter()
                .filter_map(|stmt| match stmt {
                    AlgorithmStmt::Graph(decl) => Some(decl.clone()),
                    _ => None,
                })
                .collect(),
        };
        analysis.declare_signature(m);
        analysis
    }

    /// Put the parameters and the constants of `m` in scope.
    fn declare_signature(&mut self, m: &AlgorithmModel) {
        for param in &m.signature.params {
            // A parameter is a view of its argument: its type states no outermost
            // bound, and the length it takes is the one it states beside it.
            let shape = self.type_shape(&param.sce_type, &param.name);
            let shape = with_length(shape, param_length(&param.name, param.bound.as_ref()));
            self.declare(&param.name, shape);
        }
        for constant in &m.consts {
            let shape = match &constant.sce_type {
                AlgorithmConstType::Scalar(SceType::String | SceType::Bytes) => constant
                    .init
                    .as_deref()
                    .map_or(Shape::Unknown, |init| self.tree_shape(init)),
                AlgorithmConstType::Scalar(_) => Shape::Scalar,
                AlgorithmConstType::Decimal { decimal } => Shape::Decimal(*decimal),
                AlgorithmConstType::Array { len, .. } => Shape::Seq {
                    len: Term::constant(u128::from(*len)),
                    elem: Box::new(Shape::Scalar),
                },
            };
            self.declare(&constant.name, shape);
        }
    }
}

/// What `document` gives the cost of a body that imports it, read with the
/// documents it imports in turn, each relative to `base_dir`: a call of an
/// algorithm, the fields of an event schema's record, the cases of a union.
/// `None` for any other document, and for a union that has a case whose record
/// is not read.
pub fn document_cost(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> Option<ImportCost> {
    // The body read is the callee's, apart from any census of its importer's
    // calls ([`crate::forge::param_bounds::apart`]).
    let _apart = crate::forge::param_bounds::apart();
    document_cost_within(document, imports, base_dir, &mut Vec::new())
}

/// [`document_cost`], with `within` the documents the walk is inside.
fn document_cost_within(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
    within: &mut Vec<PathBuf>,
) -> Option<ImportCost> {
    match document {
        ForgeDocument::Algorithm(m) => {
            let known = imported_costs(imports, base_dir, within);
            Some(ImportCost::Algorithm(algorithm_cost(m, &known)))
        }
        ForgeDocument::EventSchema(schema) => {
            let known = imported_costs(imports, base_dir, within);
            Some(ImportCost::Record(record_fields(schema, &known)))
        }
        ForgeDocument::Union(union) => {
            let known = imported_costs(imports, base_dir, within);
            let cases = union
                .cases
                .iter()
                .map(|case| match &case.record {
                    Some(alias) => record_of(&known, alias),
                    None => Some(Fields::new()),
                })
                .collect::<Option<Vec<Fields>>>()?;
            Some(ImportCost::Union {
                tag: union.tag.clone(),
                cases,
            })
        }
        _ => None,
    }
}

/// What each algorithm, event schema and union `imports` names costs, read relative to
/// `base_dir`, by the alias it is imported under: what the content of a
/// statechart that imports them is a term of.
pub fn imports_cost(imports: &[ForgeImport], base_dir: &Path) -> Vec<(String, ImportCost)> {
    imported_costs(imports, base_dir, &mut Vec::new())
}

/// What each algorithm, event schema and union of `imports` costs, read relative to
/// `base_dir`, by alias. An algorithm the walk is already inside, or that does
/// not read, is [`ImportCost::Unread`]: a call of it has no bound, never a cost
/// of nothing.
fn imported_costs(
    imports: &[ForgeImport],
    base_dir: &Path,
    within: &mut Vec<PathBuf>,
) -> Vec<(String, ImportCost)> {
    // The calls an imported body makes are its own document's, never the
    // importer's: a census of what callers hand a parameter is told of the
    // importer's alone ([`crate::forge::param_bounds::apart`]).
    let _apart = crate::forge::param_bounds::apart();
    let mut known = Vec::new();
    for import in imports.iter().filter(|import| {
        matches!(
            import.kind,
            ForgeKind::Algorithm | ForgeKind::EventSchema | ForgeKind::Union
        )
    }) {
        let cost = match crate::forge::import_source::imported(base_dir, import) {
            Ok(Imported {
                source,
                parsed: Some(parsed),
            }) if within.len() < CALLEE_DEPTH && !within.contains(&source.path) => {
                within.push(source.path.clone());
                let cost = document_cost_within(
                    &parsed.document,
                    &parsed.imports,
                    source.path.parent().unwrap_or(base_dir),
                    within,
                );
                within.pop();
                cost
            }
            _ => None,
        };
        match cost {
            Some(cost) => known.push((import.alias.clone(), cost)),
            None if import.kind == ForgeKind::Algorithm => {
                known.push((import.alias.clone(), ImportCost::Unread));
            }
            None => {}
        }
    }
    known
}

/// Each field of a record of `schema`, with `imports` what each record it imports
/// holds.
pub(crate) fn record_fields(schema: &EventSchemaModel, imports: &[(String, ImportCost)]) -> Fields {
    let composites = |alias: &str| -> Option<Shape> { composite_of(imports, alias) };
    schema
        .fields
        .iter()
        .map(|field| {
            (
                field.id.clone(),
                shape_of(&field.sce_type, &field.id, &composites),
            )
        })
        .collect()
}

/// The fields of the record `imports` gives under `alias`.
pub(crate) fn record_of(imports: &[(String, ImportCost)], alias: &str) -> Option<Fields> {
    imports.iter().find_map(|(name, cost)| match cost {
        ImportCost::Record(fields) if name == alias => Some(fields.clone()),
        _ => None,
    })
}

/// What a value of the record or the union `imports` gives under `alias` is.
fn composite_of(imports: &[(String, ImportCost)], alias: &str) -> Option<Shape> {
    let (_, cost) = imports.iter().find(|(name, _)| name == alias)?;
    match cost {
        ImportCost::Record(fields) => Some(Shape::Record(fields.clone())),
        ImportCost::Union { tag, cases } => Some(Shape::Union {
            tag: tag.clone(),
            cases: cases.clone(),
        }),
        ImportCost::Algorithm(_) | ImportCost::Unread => None,
    }
}

/// What the member `property` of a value of `object` is. A field that several
/// cases of a union have is any one of theirs.
fn member(object: Shape, property: &str) -> Shape {
    let field = |fields: Fields| {
        fields
            .into_iter()
            .find(|(name, _)| name == property)
            .map(|(_, shape)| shape)
    };
    match object {
        Shape::Optional(held) if property == "value" => *held,
        Shape::Optional(held) => member(*held, property),
        Shape::Record(fields) => field(fields).unwrap_or(Shape::Unknown),
        Shape::Union { tag, .. } if tag == property => Shape::Scalar,
        Shape::Union { cases, .. } => cases
            .into_iter()
            .filter_map(field)
            .reduce(either)
            .unwrap_or(Shape::Unknown),
        // The value of an optional its type is seen through.
        present @ (Shape::Scalar
        | Shape::Decimal(_)
        | Shape::Text(_)
        | Shape::Seq { .. }
        | Shape::Keyed { .. }
        | Shape::Unknown)
            if property == "value" =>
        {
            present
        }
        Shape::Scalar
        | Shape::Decimal(_)
        | Shape::Text(_)
        | Shape::Seq { .. }
        | Shape::Keyed { .. }
        | Shape::Unknown => Shape::Unknown,
    }
}

/// A bound slot of a type: a bound the build resolved, or one a document may
/// leave unwritten.
trait Slot {
    fn stated(&self) -> Option<&Bound>;
}

impl Slot for Bound {
    fn stated(&self) -> Option<&Bound> {
        Some(self)
    }
}

impl Slot for Option<Bound> {
    fn stated(&self) -> Option<&Bound> {
        self.as_ref()
    }
}

/// The bound `bound` states, as a number the build knows: a constant, or the
/// named limit it is. A bound of a generic's bound parameters, an open value
/// and no bound at all are a length of `of` with no value.
fn fixed_length(of: &str, bound: Option<&Bound>) -> Term {
    match bound.filter(|bound| bound.expr.is_none() && bound.open.is_none()) {
        Some(bound) => bound.term(),
        None => Term::atom(over_parameters(of, bound)),
    }
}

/// The length of `of`, with no value at this build: the expression of a
/// generic's bound parameters `bound` is written as kept beside it, where it
/// is one, so a generic's cost is compared with its budget once
/// ([`check_generic`]).
fn over_parameters(of: &str, bound: Option<&Bound>) -> Atom {
    Atom::Size {
        of: of.to_string(),
        bound: None,
        limit: None,
        over: bound
            .filter(|bound| bound.open.is_none())
            .and_then(|bound| bound.expr.clone()),
    }
}

/// The length of the parameter `name`, a variable of the term that a call reads
/// at its argument, at most the bound the parameter states.
fn param_length(name: &str, bound: Option<&Bound>) -> Term {
    match bound.filter(|bound| bound.expr.is_none() && bound.open.is_none()) {
        Some(bound) => Term::atom(Atom::Size {
            of: name.to_string(),
            bound: Some(u64::from(bound.max)),
            limit: bound.limit.clone(),
            over: None,
        }),
        None => Term::atom(over_parameters(name, bound)),
    }
}

/// What a value of `ty` is, its lengths named after `of` where they have no bound,
/// with `composites` what each record and each union the type names is.
fn shape_of<B: Slot>(
    ty: &TypeOf<B>,
    of: &str,
    composites: &dyn Fn(&str) -> Option<Shape>,
) -> Shape {
    match ty {
        TypeOf::Scalar(_) => Shape::Scalar,
        TypeOf::Decimal(decimal) => Shape::Decimal(*decimal),
        TypeOf::Text { max } | TypeOf::Regexp { max } | TypeOf::Bytes { max } => {
            Shape::Text(fixed_length(of, max.stated()))
        }
        TypeOf::Optional { elem } => match shape_of(elem, of, composites) {
            held @ (Shape::Record(_) | Shape::Union { .. }) => Shape::Optional(Box::new(held)),
            held @ (Shape::Scalar
            | Shape::Decimal(_)
            | Shape::Text(_)
            | Shape::Seq { .. }
            | Shape::Keyed { .. }
            | Shape::Optional(_)
            | Shape::Unknown) => held,
        },
        TypeOf::Record { alias } | TypeOf::Union { alias } => {
            composites(alias).unwrap_or(Shape::Unknown)
        }
        TypeOf::List { elem, max } => Shape::Seq {
            len: fixed_length(of, max.stated()),
            elem: Box::new(shape_of(elem, &format!("{of} element"), composites)),
        },
        TypeOf::Map {
            key,
            value,
            max,
            order,
            lookup,
        } => Shape::Keyed {
            len: fixed_length(of, max.stated()),
            key: Box::new(shape_of(key, &format!("{of} key"), composites)),
            value: Box::new(shape_of(value, &format!("{of} value"), composites)),
            order: order.comparison().map(str::to_string),
            lookup: *lookup,
        },
        TypeOf::Set {
            key,
            max,
            order,
            lookup,
        } => {
            let key = shape_of(key, &format!("{of} key"), composites);
            Shape::Keyed {
                len: fixed_length(of, max.stated()),
                key: Box::new(key.clone()),
                value: Box::new(key),
                order: order.comparison().map(str::to_string),
                lookup: *lookup,
            }
        }
        // The canonical text it is held as, of at most its bound of bytes.
        TypeOf::JsonObject(object) => Shape::Text(fixed_length(of, Some(&object.bytes))),
        TypeOf::Param { .. } | TypeOf::Inductive { .. } => Shape::Unknown,
    }
}

/// `shape` with its outermost length `length`: a parameter's, which its type does not
/// write.
fn with_length(shape: Shape, length: Term) -> Shape {
    match shape {
        Shape::Text(_) => Shape::Text(length),
        Shape::Seq { elem, .. } => Shape::Seq { len: length, elem },
        Shape::Keyed {
            key,
            value,
            order,
            lookup,
            ..
        } => Shape::Keyed {
            len: length,
            key,
            value,
            order,
            lookup,
        },
        other => other,
    }
}

/// The outermost length of `shape`, for a text, a byte string, a list, a map
/// or a set.
pub fn length(shape: &Shape) -> Option<&Term> {
    match shape {
        Shape::Text(len) | Shape::Seq { len, .. } | Shape::Keyed { len, .. } => Some(len),
        Shape::Scalar
        | Shape::Decimal(_)
        | Shape::Record(_)
        | Shape::Union { .. }
        | Shape::Optional(_)
        | Shape::Unknown => None,
    }
}

/// What `operation` costs over `units` of what it is measured by, its contract
/// ([`operation_cost`]).
pub fn contract(operation: Operation, units: &Term) -> Term {
    let cost = operation_cost(operation);
    Term::constant(u128::from(cost.base))
        .plus(&Term::constant(u128::from(cost.per_unit)).times(units))
}

/// How many calls of its comparison a put of an absent key makes into a map
/// or a set whose type names its order and which holds at most `entries`
/// (docs/adr/0207, D5): one for each halving of them ([`halvings`]).
fn placing_calls(entries: &Term) -> Term {
    halvings(entries)
}

/// How many times `units` things are halved until none is left, the binary
/// digits of their count ([`placing_comparisons`]) at its value at the build, and,
/// where it has none there, the count itself, which is never fewer.
fn halvings(units: &Term) -> Term {
    match units.at_build().and_then(|value| u64::try_from(value).ok()) {
        Some(value) => Term::constant(u128::from(placing_comparisons(value))),
        None => units.clone(),
    }
}

/// Of two lengths, one the walk of the shorter is at most: the one with the
/// smaller value at the build, the first where neither is smaller.
fn shorter<'t>(x: &'t Term, y: &'t Term) -> &'t Term {
    match (x.at_build(), y.at_build()) {
        (Some(a), Some(b)) if b < a => y,
        (None, Some(_)) => y,
        _ => x,
    }
}

/// The value of either of two branches: a decimal beside another number or a
/// decimal of another type is one of the type the two meet at, which is not read
/// here.
fn either(a: Shape, b: Shape) -> Shape {
    match (a, b) {
        (Shape::Text(x), Shape::Text(y)) => Shape::Text(x.max(&y)),
        (a, b) if a == b => a,
        (Shape::Decimal(_), Shape::Scalar | Shape::Decimal(_))
        | (Shape::Scalar, Shape::Decimal(_)) => Shape::Decimal(DecimalType::WIDEST),
        _ => Shape::Unknown,
    }
}

/// The number an operation over `operands` makes: a decimal where one of them is
/// (docs/adr/0162, D3), of a type not read here.
fn number(operands: impl IntoIterator<Item = Shape>) -> Shape {
    if operands
        .into_iter()
        .any(|operand| matches!(operand, Shape::Decimal(_)))
    {
        Shape::Decimal(DecimalType::WIDEST)
    } else {
        Shape::Scalar
    }
}

/// The text of `e` as `src` writes it, what a length with no bound is named after.
fn operand(e: &TypedExpr, src: &str) -> String {
    e.span
        .clone()
        .and_then(|span| src.get(span))
        .map_or_else(|| "an operand".to_string(), |text| text.trim().to_string())
}

/// `callee`'s term read at a call that hands it `arguments`: each length of a
/// parameter is the argument's, where the argument's has a value or the
/// parameter states none, and the parameter's own, named after the callee,
/// otherwise, as the argument is held to it. Every other length of the
/// callee's term is named after the callee.
fn substituted(alias: &str, callee: &AlgorithmCost, arguments: &[Shape]) -> Term {
    callee.term.substitute(&|atom: &Atom| match atom {
        Atom::Size {
            of, bound, limit, ..
        } => {
            let argument = callee
                .params
                .iter()
                .position(|param| param == of)
                .and_then(|at| arguments.get(at))
                .and_then(length);
            match argument {
                Some(size) if size.at_build().is_some() || bound.is_none() => Some(size.clone()),
                // An expression of the callee's own bound parameters is
                // nothing of the caller's: the length has its bound or none.
                _ => Some(Term::atom(Atom::Size {
                    of: format!("{alias}.{of}"),
                    bound: *bound,
                    limit: limit.clone(),
                    over: None,
                })),
            }
        }
        Atom::Limit { .. } | Atom::BuildLimit { .. } => None,
    })
}

/// How many passes the loop over `cond` makes at most by what it declares:
/// its `max-iter`, a term of the limits it names, or of a generic the length
/// of its passes with the expression of bound parameters beside it.
fn passes(cond: &str, max_iter: &IterationBound) -> Term {
    match max_iter {
        IterationBound::Limits { term, .. } => term.clone(),
        IterationBound::Parameters(expr) => fixed_length(
            &format!("passes of <sce:while cond=\"{}\">", cond.trim()),
            Some(&Bound::expression(expr.clone())),
        ),
    }
}

/// `bound + extra` where `extra` is positive, `bound` otherwise: at least
/// `max(0, bound + extra)` passes for every value of `bound`.
fn trips(bound: &Term, extra: i128) -> Term {
    match u128::try_from(extra) {
        Ok(extra) => bound.plus(&Term::constant(extra)),
        Err(_) => bound.clone(),
    }
}

/// Each conjunct of `e`, its `&&` taken apart, into `out`.
fn conjuncts_of<'e>(e: &'e TypedExpr, out: &mut Vec<&'e TypedExpr>) {
    match &e.kind {
        ExprKind::Binary {
            op: BinOp::And,
            left,
            right,
        } => {
            conjuncts_of(left, out);
            conjuncts_of(right, out);
        }
        _ => out.push(e),
    }
}

/// The counter, the bound and the reach of a test `v < E` (reach 0), `v <= E`
/// (reach 1), `E > v` or `E >= v`; `None` for any other expression.
fn below(test: &TypedExpr) -> Option<(&str, &TypedExpr, i128)> {
    let ExprKind::Binary { op, left, right } = &test.kind else {
        return None;
    };
    let (counter, bound, reach) = match op {
        BinOp::Lt => (left, right, 0),
        BinOp::LtEq => (left, right, 1),
        BinOp::Gt => (right, left, 0),
        BinOp::GtEq => (right, left, 1),
        _ => return None,
    };
    match &counter.kind {
        ExprKind::Ident(name) => Some((name.as_str(), &**bound, reach)),
        _ => None,
    }
}

/// Whether `body` raises `counter` by an integer of at least 1 once in each
/// pass, a store `counter = counter + k` (or `k + counter`) among its own
/// statements, and writes it nowhere else.
fn rises(counter: &str, body: &[AlgorithmStmt]) -> bool {
    let mut raises = 0;
    for stmt in body {
        match stmt {
            AlgorithmStmt::Assign { target, expr, .. } if target.trim() == counter => {
                if !parse_to_ast(expr).is_ok_and(|tree| raised(&tree, counter)) {
                    return false;
                }
                raises += 1;
            }
            other if Writes::of(other).reaches(counter) => return false,
            _ => {}
        }
    }
    raises == 1
}

/// Whether `e` is `counter + k` or `k + counter` of an integer `k` of at
/// least 1.
fn raised(e: &TypedExpr, counter: &str) -> bool {
    let ExprKind::Binary {
        op: BinOp::Add,
        left,
        right,
    } = &e.kind
    else {
        return false;
    };
    let is_counter =
        |side: &TypedExpr| matches!(&side.kind, ExprKind::Ident(name) if name == counter);
    let at_least_one =
        |side: &TypedExpr| crate::forge::expr::integer_literal(side).is_some_and(|k| k >= 1);
    (is_counter(left) && at_least_one(right)) || (at_least_one(left) && is_counter(right))
}

/// Where `counter` starts when the loop after `before` is entered: the last
/// statement of `before` that writes it declares it or stores into it an
/// integer, a variable, or a variable plus or minus an integer. `None` where
/// no statement of `before` writes it, or the last writes it otherwise.
fn start_of(counter: &str, before: &[AlgorithmStmt]) -> Option<Start> {
    let last = before
        .iter()
        .rev()
        .find(|stmt| Writes::of(*stmt).reaches(counter))?;
    let value = match last {
        AlgorithmStmt::Var {
            name,
            init: Some(init),
            ..
        } if name.trim() == counter => init,
        AlgorithmStmt::Assign { target, expr, .. } if target.trim() == counter => expr,
        _ => return None,
    };
    let tree = parse_to_ast(value).ok()?;
    if let Some(value) = crate::forge::expr::integer_literal(&tree) {
        return Some(Start::At(value));
    }
    let variable = |side: &TypedExpr| match &side.kind {
        ExprKind::Ident(name) => Some(name.clone()),
        _ => None,
    };
    let integer = crate::forge::expr::integer_literal;
    let (from, by) = match &tree.kind {
        ExprKind::Ident(name) => (name.clone(), 0),
        ExprKind::Binary {
            op: BinOp::Add,
            left,
            right,
        } => match (
            variable(left),
            integer(right),
            variable(right),
            integer(left),
        ) {
            (Some(from), Some(by), _, _) | (_, _, Some(from), Some(by)) => (from, by),
            _ => return None,
        },
        ExprKind::Binary {
            op: BinOp::Sub,
            left,
            right,
        } => (variable(left)?, integer(right)?.checked_neg()?),
        _ => return None,
    };
    Some(Start::After { from, by })
}

/// Of two counts of passes that each bound a loop, the one with the smaller
/// value at the build: `counted` where it has one and `declared` none or a
/// larger one, `declared` otherwise. Either bounds the loop, so the choice
/// is sound whichever it makes.
fn least_of(counted: Term, declared: Term) -> Term {
    match (counted.at_build(), declared.at_build()) {
        (Some(a), Some(b)) if a <= b => counted,
        (Some(_), None) => counted,
        _ => declared,
    }
}

/// Where the counter of a counted loop starts.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Start {
    /// At the integer.
    At(i128),
    /// At the variable `from`, plus `by`.
    After { from: String, by: i128 },
}

/// A `<sce:while>` whose passes its condition counts (the module's "counted
/// loop"): the counter, where it starts, the bound it stays below and how far
/// past the bound it may reach, 1 for `<=` and 0 for `<`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Counted {
    counter: String,
    start: Start,
    bound: Term,
    reach: i128,
}

/// The counter of a loop the walk is inside, and the least value it holds
/// there: what a loop inside it whose counter starts after it reads.
#[derive(Debug, Clone)]
struct Counter {
    name: String,
    least: i128,
}

/// A loop the walk is inside: a `<sce:while>` or a `<sce:foreach>`.
#[derive(Debug, Clone)]
struct Frame {
    /// The counter of a counted loop; `None` for a walk or another loop.
    counter: Option<Counter>,
    /// How many passes one entry of the loop makes at most.
    passes: Term,
    /// What the counted loops directly inside it whose start moves with its
    /// counter cost, summed over every pass of one entry of it.
    summed: Term,
}

/// The walk of a body: what each name in scope is.
struct Analysis<'a> {
    imports: &'a [(String, ImportCost)],
    scope: Vec<(String, Shape)>,
    /// Whether a call counts the work of the algorithm it calls: in the term
    /// of a call, and not in the ticks a statement counts of its own, where
    /// the callee counts its own.
    callees: bool,
    /// The loops the walk is inside, the innermost last.
    loops: Vec<Frame>,
    /// The graphs the body declares (docs/adr/0165, amendment of
    /// 2026-12-22), which a statement over one is costed by.
    graphs: Vec<crate::model::GraphDecl>,
}

impl Analysis<'_> {
    fn import(&self, alias: &str) -> Option<&ImportCost> {
        self.imports
            .iter()
            .find(|(name, _)| name == alias)
            .map(|(_, cost)| cost)
    }

    fn type_shape<B: Slot>(&self, ty: &TypeOf<B>, of: &str) -> Shape {
        shape_of(ty, of, &|alias: &str| composite_of(self.imports, alias))
    }

    fn declared(&self, name: &str) -> Option<&Shape> {
        self.scope
            .iter()
            .rev()
            .find(|(declared, _)| declared == name)
            .map(|(_, shape)| shape)
    }

    fn declare(&mut self, name: &str, shape: Shape) {
        self.scope.push((name.trim().to_string(), shape));
    }

    /// The entries of the map or the set `target` names.
    fn entries(&self, target: &str) -> Term {
        self.declared(target.trim())
            .and_then(length)
            .cloned()
            .unwrap_or_else(|| Term::atom(Atom::unbounded(target.trim())))
    }

    /// What a put into the map or the set `target` names costs, apart from
    /// the expressions of its key and its value: the search of its entries
    /// (`KeyedAccess`), the key an absent entry is written with and, of a put
    /// that is `valued`, one into a map, the value, each cell of them at its
    /// bound ([`copied`]), and, where its type names its order (docs/adr/0207,
    /// D5), the move of the order's positions (`KeyedOrder`) and the calls
    /// of the comparison that place an absent key, each its tick and the
    /// comparison's work over two keys.
    fn put(&self, target: &str, valued: bool) -> Term {
        let Some(Shape::Keyed {
            len,
            key,
            value,
            order,
            lookup,
        }) = self.declared(target.trim())
        else {
            return contract(Operation::KeyedAccess, &self.entries(target));
        };
        let entry = if valued {
            copied(key).plus(&copied(value))
        } else {
            copied(key)
        };
        // A sorted lookup moves the positions after an absent key's by one, as
        // a named order does its own (docs/adr/0263, D5).
        let mut put = searched(len, key, *lookup).plus(&entry);
        if *lookup == MapLookup::Sorted {
            put = put.plus(&contract(Operation::KeyedOrder, len));
        }
        let Some(order) = order else {
            return put;
        };
        let keys = [(**key).clone(), (**key).clone()];
        let written = format!("a key of `{}`", target.trim());
        let call = Term::constant(1).plus(&self.called(order, &keys, &[written.clone(), written]));
        put.plus(&contract(Operation::KeyedOrder, len))
            .plus(&placing_calls(len).times(&call))
    }

    /// What a remove from the map or the set `target` names costs, apart
    /// from the expression of its key: the search of its entries
    /// (`KeyedAccess`) and, where its type names its order (docs/adr/0207,
    /// D5), the scan and the move of the order's positions (`KeyedOrder`).
    /// No remove calls the comparison (D4).
    fn remove(&self, target: &str) -> Term {
        let Some(Shape::Keyed {
            len,
            key,
            order,
            lookup,
            ..
        }) = self.declared(target.trim())
        else {
            return contract(Operation::KeyedAccess, &self.entries(target));
        };
        let mut removed = searched(len, key, *lookup);
        if *lookup == MapLookup::Sorted {
            removed = removed.plus(&contract(Operation::KeyedOrder, len));
        }
        if order.is_some() {
            removed = removed.plus(&contract(Operation::KeyedOrder, len));
        }
        removed
    }

    /// What a store into a place of `shape` costs, the statement's own tick
    /// its base: a text or a byte string a byte a tick, and a list, a map, a
    /// set, a record or a union taken whole each cell it holds at its bound
    /// ([`cells`], docs/adr/0223, D5).
    fn stored(&self, shape: &Shape) -> Term {
        match shape {
            Shape::Text(len) => contract(Operation::TextStore, len),
            Shape::Seq { .. }
            | Shape::Keyed { .. }
            | Shape::Record(_)
            | Shape::Union { .. }
            | Shape::Optional(_)
            | Shape::Unknown => contract(Operation::WholeStore, &cells(shape)),
            Shape::Scalar | Shape::Decimal(_) => Term::constant(1),
        }
    }

    /// What the expression `text` costs. One the parser refuses is refused
    /// where it is lowered; here it has no bound.
    fn expr(&self, text: &str) -> Term {
        match parse_to_ast(text) {
            Ok(tree) => self.node(&tree, text),
            Err(_) => Term::atom(Atom::unbounded(text.trim())),
        }
    }

    /// What the expression `text` costs where a statement writes its value into
    /// another place: the expression, and each cell of its value ([`copied`]).
    fn given(&self, text: &str) -> Term {
        self.expr(text).plus(&copied(&self.tree_shape(text)))
    }

    /// What the value of the expression `text` is.
    fn tree_shape(&self, text: &str) -> Shape {
        parse_to_ast(text).map_or(Shape::Unknown, |tree| self.shape(&tree))
    }

    fn node(&self, e: &TypedExpr, src: &str) -> Term {
        match &e.kind {
            // The call's own tick and the callee's work, each argument read
            // once.
            ExprKind::Call { callee, args, .. } => {
                let passed: Vec<Term> = args.iter().map(|arg| self.node(arg, src)).collect();
                Term::sum(&passed).plus(&self.call(callee, args, src))
            }
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            } => Term::constant(1)
                .plus(&self.node(condition, src))
                .plus(&self.node(consequent, src).max(&self.node(alternate, src))),
            ExprKind::Binary { op, left, right } => self
                .node(left, src)
                .plus(&self.node(right, src))
                .plus(&self.binary(op, left, right, src)),
            ExprKind::Index { object, index } => {
                let own = match self.shape(object) {
                    Shape::Keyed {
                        len, key, lookup, ..
                    } => searched(&len, &key, lookup),
                    _ => Term::constant(1),
                };
                self.node(object, src)
                    .plus(&self.node(index, src))
                    .plus(&own)
            }
            _ => e
                .children()
                .into_iter()
                .fold(Term::constant(1), |sum, child| {
                    sum.plus(&self.node(child, src))
                }),
        }
    }

    /// What the operator `op` itself costs over its two operands.
    fn binary(&self, op: &BinOp, left: &TypedExpr, right: &TypedExpr, src: &str) -> Term {
        match op {
            BinOp::StrictEq
            | BinOp::StrictNeq
            | BinOp::Lt
            | BinOp::Gt
            | BinOp::LtEq
            | BinOp::GtEq => match (self.shape(left), self.shape(right)) {
                (Shape::Text(x), Shape::Text(y)) => {
                    contract(Operation::TextComparison, shorter(&x, &y))
                }
                (Shape::Text(x), _) | (_, Shape::Text(x)) => {
                    contract(Operation::TextComparison, &x)
                }
                // Neither operand's kind is read: it may be a text of any
                // length.
                (Shape::Unknown, Shape::Unknown) => contract(
                    Operation::TextComparison,
                    &Term::atom(Atom::unbounded(&operand(left, src))),
                ),
                _ => Term::constant(1),
            },
            BinOp::Add => match self.sum(left, right, Some(src)) {
                Sum::Number(_) => Term::constant(1),
                Sum::Text(len) | Sum::Unread(len) => contract(Operation::TextJoin, &len),
            },
            _ => Term::constant(1),
        }
    }

    /// What `left + right` makes: the one reading of a sum, which its cost and
    /// the length of its value are both of. The lowering joins a text to a text,
    /// to an integer, which adds the decimal text of the widest one at most
    /// ([`integer_text_bound`]), and to a decimal, which adds the longest canonical
    /// text of its type ([`longest_text`]), and to nothing else
    /// ([`crate::forge::expr::concat_operand`]), so an operand of any other
    /// shape has a length nothing bounds. A length no bound states is named
    /// after its operand as `src` writes it, where the caller has it.
    fn sum(&self, left: &TypedExpr, right: &TypedExpr, src: Option<&str>) -> Sum {
        let written = |e: &TypedExpr| match src {
            Some(src) => operand(e, src),
            None => "a text joined".to_string(),
        };
        let part = |e: &TypedExpr, shape: &Shape| match shape {
            Shape::Text(len) => len.clone(),
            Shape::Scalar => {
                Term::constant(u128::from(integer_text_bound(InferredType::UntypedInt)))
            }
            Shape::Decimal(decimal) => match longest_text(InferredType::Decimal(*decimal)) {
                Some(bytes) => Term::constant(u128::from(bytes)),
                None => Term::atom(Atom::unbounded(&written(e))),
            },
            Shape::Seq { .. }
            | Shape::Keyed { .. }
            | Shape::Record(_)
            | Shape::Union { .. }
            | Shape::Optional(_)
            | Shape::Unknown => Term::atom(Atom::unbounded(&written(e))),
        };
        let (a, b) = (self.shape(left), self.shape(right));
        let joined = || part(left, &a).plus(&part(right, &b));
        match (&a, &b) {
            (Shape::Scalar | Shape::Decimal(_), Shape::Scalar | Shape::Decimal(_)) => {
                Sum::Number(number([a.clone(), b.clone()]))
            }
            (Shape::Text(_), _) | (_, Shape::Text(_)) => Sum::Text(joined()),
            (
                Shape::Scalar
                | Shape::Decimal(_)
                | Shape::Seq { .. }
                | Shape::Keyed { .. }
                | Shape::Record(_)
                | Shape::Union { .. }
                | Shape::Optional(_)
                | Shape::Unknown,
                Shape::Scalar
                | Shape::Decimal(_)
                | Shape::Seq { .. }
                | Shape::Keyed { .. }
                | Shape::Record(_)
                | Shape::Union { .. }
                | Shape::Optional(_)
                | Shape::Unknown,
            ) => Sum::Unread(joined()),
        }
    }

    /// What a call of `callee` with `args`, written in `src`, costs, its own
    /// tick among it, its arguments apart.
    fn call(&self, callee: &TypedExpr, args: &[TypedExpr], src: &str) -> Term {
        match &callee.kind {
            ExprKind::Ident(name) if name == "has" => match args.first().map(|m| self.shape(m)) {
                Some(Shape::Keyed {
                    len, key, lookup, ..
                }) => searched(&len, &key, lookup),
                _ => Term::constant(1),
            },
            ExprKind::Ident(name) => {
                if let Some(built) = BuiltIn::named(name) {
                    return self.built_in_work(built, args, src);
                }
                let arguments: Vec<Shape> = args.iter().map(|arg| self.shape(arg)).collect();
                let written: Vec<String> = args.iter().map(|arg| operand(arg, src)).collect();
                Term::constant(1).plus(&self.called(name, &arguments, &written))
            }
            // A codec's decode or encode, called on the alias it is imported
            // under: its frame read or written a byte a tick.
            ExprKind::Member { object, property } => match &object.kind {
                ExprKind::Ident(alias) if self.declared(alias).is_none() => {
                    let units = args
                        .first()
                        .map(|arg| self.shape(arg))
                        .as_ref()
                        .and_then(length)
                        .cloned()
                        .unwrap_or_else(|| {
                            Term::atom(Atom::unbounded(&format!("{alias}.{property}")))
                        });
                    contract(Operation::CodecCall, &units)
                }
                _ => Term::constant(1),
            },
            _ => Term::constant(1),
        }
    }

    /// What a call of the vocabulary's `built` with `args`, written in `src`, costs,
    /// its own tick among it, its arguments apart: the reading of what it is
    /// handed, by the contract of its operation. A length is a tick, since a text
    /// is held with its length, and so is a rounding. A call of another number of
    /// arguments than the function takes is refused where it is lowered.
    fn built_in_work(&self, built: BuiltIn, args: &[TypedExpr], src: &str) -> Term {
        let read = |operation: Operation| match args {
            [text, ..] => contract(operation, &self.bytes(text, src)),
            [] => Term::constant(1),
        };
        match built {
            BuiltIn::Len | BuiltIn::Round | BuiltIn::Floor => Term::constant(1),
            BuiltIn::Eq => match args {
                [left, right] => self.binary(&BinOp::StrictEq, left, right, src),
                _ => Term::constant(1),
            },
            BuiltIn::Test(test) => match args {
                [text, regexp] => self.text_test(test, text, regexp, src),
                _ => Term::constant(1),
            },
            BuiltIn::Form(form) => match (args, form.decomposes()) {
                ([text, ..], Some(growth)) => {
                    let decomposed =
                        Term::constant(u128::from(growth)).times(&self.bytes(text, src));
                    // Each byte is read once, and moved once by each halving of
                    // the sort that puts the marks in order.
                    let passes = Term::constant(1).plus(&halvings(&decomposed));
                    contract(Operation::Normalise, &decomposed.times(&passes))
                }
                (_, None) | ([], _) => read(Operation::Normalise),
            },
            BuiltIn::RegexpMade => read(Operation::RegexpRead),
            BuiltIn::Member => read(Operation::MemberRead),
        }
    }

    /// What a test of `text` by `regexp`, both written in `src`, costs, its own
    /// tick among it (docs/adr/0149, D7). By a literal, the walk of the automaton
    /// the build prints of it: a step for each byte of a table, and for one
    /// simulated a step for each of its states at each byte and once more where it
    /// starts. By a value, the automaton the run builds of it first, of at most the
    /// build's `regexp_nfa_states` states, and then its simulation. A literal the
    /// build refuses has no bound: it is refused where it is lowered.
    fn text_test(&self, test: Test, text: &TypedExpr, regexp: &TypedExpr, src: &str) -> Term {
        let bytes = self.bytes(text, src);
        let simulated = |states: &Term| states.times(&bytes.plus(&Term::constant(1)));
        if let Some(literal) = tested_literal(regexp) {
            return match regexp_literal::walk(literal, test) {
                Ok(Walk::Table) => contract(Operation::TextTest, &bytes),
                Ok(Walk::Simulated { states }) => contract(
                    Operation::TextTest,
                    &simulated(&Term::constant(states as u128)),
                ),
                Err(_) => Term::atom(Atom::unbounded(&operand(regexp, src))),
            };
        }
        let states = Term::bound(
            Some(regexp_literal::NFA_STATES.0),
            u64::from(regexp_literal::nfa_state_bound()),
        );
        let written = self.bytes(regexp, src);
        let built = written.times(&states.plus(&halvings(&written)));
        contract(Operation::RegexpBuild, &built)
            .plus(&contract(Operation::TextTest, &simulated(&states)))
    }

    /// The bytes the text or the byte string `e` holds at most, a length with no
    /// value named after it as `src` writes it where its shape is not read.
    fn bytes(&self, e: &TypedExpr, src: &str) -> Term {
        match self.shape(e) {
            Shape::Text(len) => len,
            Shape::Scalar
            | Shape::Decimal(_)
            | Shape::Seq { .. }
            | Shape::Keyed { .. }
            | Shape::Record(_)
            | Shape::Union { .. }
            | Shape::Optional(_)
            | Shape::Unknown => Term::atom(Atom::unbounded(&operand(e, src))),
        }
    }

    /// The work of the algorithm imported under `alias`, called with
    /// `arguments`, each as `written` writes it; nothing for a name that is no
    /// algorithm the document imports (`len`, an extern), whose call is its
    /// tick alone. Each argument is handed to a census of what callers hand a
    /// parameter that states no bound, where one is open
    /// ([`crate::forge::param_bounds`]).
    fn called(&self, alias: &str, arguments: &[Shape], written: &[String]) -> Term {
        if !self.callees {
            return Term::zero();
        }
        match self.import(alias) {
            Some(ImportCost::Algorithm(callee)) => {
                crate::forge::param_bounds::hand(alias, &callee.params, written, arguments);
                substituted(alias, callee, arguments)
            }
            Some(ImportCost::Unread) => Term::atom(Atom::unbounded(&format!(
                "a call of {alias}, which is not read"
            ))),
            Some(ImportCost::Record(_) | ImportCost::Union { .. }) | None => Term::zero(),
        }
    }

    /// What the value of `e` is.
    fn shape(&self, e: &TypedExpr) -> Shape {
        match &e.kind {
            ExprKind::Ident(name) => self.declared(name).cloned().unwrap_or(Shape::Unknown),
            ExprKind::StringLit { value } => Shape::Text(Term::constant(value.len() as u128)),
            ExprKind::BytesLit { bytes } => Shape::Text(Term::constant(bytes.len() as u128)),
            ExprKind::NumberLit(_) | ExprKind::BoolLit(_) | ExprKind::NullLit => Shape::Scalar,
            ExprKind::Unary { operand, .. } => number([self.shape(operand)]),
            ExprKind::Checked { left, right, .. } | ExprKind::Total { left, right, .. } => {
                let right = right.as_ref().map(|right| self.shape(right));
                number([self.shape(left)].into_iter().chain(right))
            }
            ExprKind::Decimal { op, operands } => match op {
                DecimalOp::Quantize(_)
                | DecimalOp::RoundingMul(_)
                | DecimalOp::RoundingDiv(_)
                | DecimalOp::ToDecimal(_) => Shape::Decimal(DecimalType::WIDEST),
                DecimalOp::ToFloat64 | DecimalOp::ToFloat32 => Shape::Scalar,
                DecimalOp::Settled(..) => {
                    number(operands.iter().map(|operand| self.shape(operand)))
                }
            },
            ExprKind::Binary { op, left, right } => match op {
                BinOp::Add => match self.sum(left, right, None) {
                    Sum::Number(made) => made,
                    Sum::Text(len) => Shape::Text(len),
                    Sum::Unread(_) => Shape::Unknown,
                },
                // The present value of the one, or the other.
                BinOp::Coalesce => either(member(self.shape(left), "value"), self.shape(right)),
                BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
                    number([self.shape(left), self.shape(right)])
                }
                BinOp::StrictEq
                | BinOp::StrictNeq
                | BinOp::Lt
                | BinOp::Gt
                | BinOp::LtEq
                | BinOp::GtEq
                | BinOp::And
                | BinOp::Or
                | BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::Shl
                | BinOp::Shr
                | BinOp::UShr => Shape::Scalar,
            },
            ExprKind::Conditional {
                consequent,
                alternate,
                ..
            } => either(self.shape(consequent), self.shape(alternate)),
            // `_x.limits.<name>`: a number the build gives the name.
            ExprKind::Member { .. } if build_limit_name(e).is_some() => Shape::Scalar,
            ExprKind::Member { object, property } => match &object.kind {
                // What an event or a session is known by is a text no declaration
                // bounds (`_event.origin`).
                ExprKind::Ident(name)
                    if self.declared(name).is_none() && VALUE_GLOBALS.contains(&name.as_str()) =>
                {
                    Shape::Unknown
                }
                // An enum's variant, or a constant of an import: a name no
                // local declares.
                ExprKind::Ident(name) if self.declared(name).is_none() => Shape::Scalar,
                _ => member(self.shape(object), property),
            },
            ExprKind::Index { object, .. } => match self.shape(object) {
                Shape::Seq { elem, .. } => *elem,
                Shape::Keyed { value, .. } => *value,
                Shape::Text(_) => Shape::Scalar,
                Shape::Scalar
                | Shape::Decimal(_)
                | Shape::Record(_)
                | Shape::Union { .. }
                | Shape::Optional(_)
                | Shape::Unknown => Shape::Unknown,
            },
            ExprKind::Call { callee, args, .. } => match &callee.kind {
                ExprKind::Ident(name) => match self.import(name) {
                    Some(ImportCost::Algorithm(called)) => called.returns.clone(),
                    Some(ImportCost::Unread) => Shape::Unknown,
                    Some(ImportCost::Record(_) | ImportCost::Union { .. }) | None => {
                        self.built_in(name, args)
                    }
                },
                _ => Shape::Unknown,
            },
            ExprKind::BytesView { source, .. } => self.shape(source),
            ExprKind::Raw(_) => Shape::Unknown,
        }
    }

    /// What a call of `name`, no algorithm the document imports, with `args`
    /// answers. A function of the vocabulary that answers a text answers one of
    /// the bound [`crate::forge::text_bound`] gives it: a normal form its
    /// operand's times the form's growth, a regular expression made of a text
    /// that text, and a member of a JSON object at most the object. Every other
    /// function of the vocabulary answers a number or a `bool`, and so does an
    /// extern. What any other callable answers (a helper of the host, a
    /// document of another kind) is not read.
    fn built_in(&self, name: &str, args: &[TypedExpr]) -> Shape {
        let answered = |growth: u64| match args.first().map(|arg| self.shape(arg)) {
            Some(Shape::Text(len)) => Shape::Text(Term::constant(u128::from(growth)).times(&len)),
            _ => Shape::Unknown,
        };
        if let Some(built) = BuiltIn::named(name) {
            return match built {
                BuiltIn::Form(form) => form.growth().map_or(Shape::Scalar, answered),
                BuiltIn::RegexpMade | BuiltIn::Member => answered(1),
                BuiltIn::Len | BuiltIn::Eq | BuiltIn::Round | BuiltIn::Floor | BuiltIn::Test(_) => {
                    Shape::Scalar
                }
            };
        }
        match name {
            "has" => Shape::Scalar,
            _ if vocabulary_names().any(|provided| provided == name) => Shape::Scalar,
            _ if lookup_symbol(name).is_some() => Shape::Scalar,
            _ => Shape::Unknown,
        }
    }

    /// What `stmts` cost, run in order; the names they declare end with them.
    fn body(&mut self, stmts: &[AlgorithmStmt]) -> Term {
        let mark = self.scope.len();
        let mut cost = Term::zero();
        for (at, stmt) in stmts.iter().enumerate() {
            cost = cost.plus(&self.stmt(stmt, &stmts[..at]));
        }
        self.scope.truncate(mark);
        cost
    }

    /// What `stmt` costs run once: its own ticks ([`Self::own`]) and those
    /// of the statements it holds, each body as often as the statement runs
    /// it, `before` the statements of its block that run before it. The name
    /// it declares is in scope after it.
    fn stmt(&mut self, stmt: &AlgorithmStmt, before: &[AlgorithmStmt]) -> Term {
        let own = self.own(stmt);
        let held = match stmt {
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                let then_cost = self.body(then_body);
                let else_cost = match else_body {
                    Some(else_body) => self.body(else_body),
                    None => Term::zero(),
                };
                then_cost.max(&else_cost)
            }
            AlgorithmStmt::While {
                cond,
                body,
                max_iter,
                ..
            } => self.loop_passes(cond, body, max_iter, before),
            AlgorithmStmt::Foreach {
                item,
                source,
                key,
                body,
                ..
            } => {
                let (rounds, item_shape, key_shape) = self.walked(source);
                let mark = self.scope.len();
                self.declare(item, item_shape);
                if let Some(key) = key {
                    self.declare(key, key_shape);
                }
                self.loops.push(Frame {
                    counter: None,
                    passes: rounds.clone(),
                    summed: Term::zero(),
                });
                let round = self.body(body);
                let frame = self.loops.pop().expect("the frame of this walk");
                self.scope.truncate(mark);
                rounds.times(&round).plus(&frame.summed)
            }
            _ => Term::zero(),
        };
        self.bind(stmt);
        own.plus(&held)
    }

    /// What the passes of the `<sce:while>` over `cond` cost, apart from the
    /// loop's own ticks: each pass's test and its body, as often as it makes
    /// passes ([`Self::counted`] where it counts them, its `max-iter`
    /// otherwise). A counted loop whose counter starts after the counter of
    /// the counted loop it stands in, with only branches between, has its
    /// passes summed over that loop's ([`Self::summed_passes`]) where the sum
    /// is the smaller: they are added to that loop's frame, and none here.
    fn loop_passes(
        &mut self,
        cond: &str,
        body: &[AlgorithmStmt],
        max_iter: &IterationBound,
        before: &[AlgorithmStmt],
    ) -> Term {
        let declared = passes(cond, max_iter);
        let counted = self.counted(cond, body, before);
        let least = counted
            .as_ref()
            .and_then(|counted| self.least_start(&counted.start));
        let per_entry = match (&counted, least) {
            (Some(counted), Some(least)) => {
                least_of(trips(&counted.bound, counted.reach - least), declared)
            }
            _ => declared,
        };
        let summed = counted
            .as_ref()
            .and_then(|counted| self.summed_passes(counted, &per_entry));
        self.loops.push(Frame {
            counter: counted.zip(least).map(|(counted, least)| Counter {
                name: counted.counter,
                least,
            }),
            passes: per_entry.clone(),
            summed: Term::zero(),
        });
        let pass = self.expr(cond).plus(&self.body(body));
        let frame = self.loops.pop().expect("the frame of this loop");
        match summed {
            Some(summed) => {
                if let Some(parent) = self.loops.last_mut() {
                    parent.summed = parent.summed.plus(&summed.times(&pass));
                }
                frame.summed
            }
            None => per_entry.times(&pass).plus(&frame.summed),
        }
    }

    /// The loop over `cond` with `body`, `before` the statements of its
    /// block before it, as a counted loop (the module's "counted loop"), or
    /// `None` where it is none.
    fn counted(
        &self,
        cond: &str,
        body: &[AlgorithmStmt],
        before: &[AlgorithmStmt],
    ) -> Option<Counted> {
        let tree = parse_to_ast(cond).ok()?;
        let mut conjuncts = Vec::new();
        conjuncts_of(&tree, &mut conjuncts);
        conjuncts.into_iter().find_map(|conjunct| {
            let (counter, bound, reach) = below(conjunct)?;
            let bound = self.loop_bound(bound, body)?;
            if !rises(counter, body) {
                return None;
            }
            Some(Counted {
                counter: counter.to_string(),
                start: start_of(counter, before)?,
                bound,
                reach,
            })
        })
    }

    /// The term a bound of a counted loop is at most at every test of its
    /// condition: an integer, the length of a text or a list `body` does not
    /// write (a parameter's at the call, a local's at its capacity), or a sum
    /// of them. `None` for anything else.
    fn loop_bound(&self, bound: &TypedExpr, body: &[AlgorithmStmt]) -> Option<Term> {
        if let Some(value) = crate::forge::expr::integer_literal(bound) {
            return Some(Term::constant(u128::try_from(value.max(0)).ok()?));
        }
        match &bound.kind {
            ExprKind::Binary {
                op: BinOp::Add,
                left,
                right,
            } => Some(
                self.loop_bound(left, body)?
                    .plus(&self.loop_bound(right, body)?),
            ),
            ExprKind::Call { callee, args, .. } => {
                let (ExprKind::Ident(name) | ExprKind::Raw(name), [arg]) =
                    (&callee.kind, args.as_slice())
                else {
                    return None;
                };
                let ExprKind::Ident(of) = &arg.kind else {
                    return None;
                };
                if name != "len"
                    || self.import(name).is_some()
                    || Writes::of_block(body).reaches(of)
                {
                    return None;
                }
                match self.declared(of)? {
                    Shape::Text(len) | Shape::Seq { len, .. } => Some(len.clone()),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The least value the counter of a loop that starts at `start` holds
    /// where it starts: the integer, or the least value of the enclosing
    /// counted loop's counter it starts after, moved by its offset. `None`
    /// where it starts after a variable that is no enclosing counter.
    fn least_start(&self, start: &Start) -> Option<i128> {
        match start {
            Start::At(value) => Some(*value),
            Start::After { from, by } => self
                .loops
                .iter()
                .rev()
                .find_map(|frame| {
                    frame
                        .counter
                        .as_ref()
                        .filter(|counter| &counter.name == from)
                })
                .and_then(|counter| counter.least.checked_add(*by)),
        }
    }

    /// The passes of `counted` summed over every pass of the loop it stands
    /// in, where its counter starts after that loop's counter, the frame of
    /// that loop is the innermost the walk is inside (only branches between),
    /// and the sum is smaller at the build than `per_entry` passes at each of
    /// that loop's passes; `None` otherwise.
    ///
    /// The outer counter rises at each of its passes, so the inner counter
    /// starts at a different integer each pass, each at least `l`, the outer
    /// counter's least plus the offset; a start `j` makes at most
    /// `max(0, E + reach - j)` passes. Summed over distinct starts of at least
    /// `l`, that is at most `1 + 2 + ... + (E + reach - l)`, the count of
    /// pairs `C(E + reach - l + 1, 2)`.
    fn summed_passes(&self, counted: &Counted, per_entry: &Term) -> Option<Term> {
        let Start::After { from, by } = &counted.start else {
            return None;
        };
        let parent = self.loops.last()?;
        let outer = parent
            .counter
            .as_ref()
            .filter(|counter| &counter.name == from)?;
        let first = outer.least.checked_add(*by)?;
        let summed = trips(&counted.bound, 1 + counted.reach - first).pairs();
        let each = parent.passes.times(per_entry);
        match (summed.at_build(), each.at_build()) {
            (Some(a), Some(b)) if a < b => Some(summed),
            _ => None,
        }
    }

    /// What each pass of `stmt` spends of its own where it starts: a
    /// `<sce:while>`'s test of its condition. `None` for any other statement.
    fn pass(&self, stmt: &AlgorithmStmt) -> Option<Term> {
        match stmt {
            AlgorithmStmt::While { cond, .. } => Some(self.expr(cond)),
            _ => None,
        }
    }

    /// The name `stmt` declares, put in scope with what it holds.
    fn bind(&mut self, stmt: &AlgorithmStmt) {
        let bound = match stmt {
            AlgorithmStmt::Var { name, sce_type, .. } => {
                Some((name, self.type_shape(sce_type, name)))
            }
            AlgorithmStmt::RecordVar { name, alias, .. }
            | AlgorithmStmt::RecordFromCall { name, alias, .. }
            | AlgorithmStmt::UnionVar { name, alias, .. }
            | AlgorithmStmt::UnionCopied { name, alias, .. } => Some((
                name,
                composite_of(self.imports, alias).unwrap_or(Shape::Unknown),
            )),
            _ => None,
        };
        if let Some((name, shape)) = bound {
            self.declare(name, shape);
        }
    }

    /// Every name `stmts` and the statements they hold declare, a loop's item
    /// and key among them, put in scope at once: the scope a statement is
    /// read in apart from where it stands, which holds because no body
    /// declares a name twice (`crate::forge::namespace::check`).
    fn bind_all(&mut self, stmts: &[AlgorithmStmt]) {
        for stmt in stmts {
            self.bind(stmt);
            match stmt {
                AlgorithmStmt::If {
                    then_body,
                    else_body,
                    ..
                } => {
                    self.bind_all(then_body);
                    if let Some(else_body) = else_body {
                        self.bind_all(else_body);
                    }
                }
                AlgorithmStmt::While { body, .. } => self.bind_all(body),
                AlgorithmStmt::Foreach {
                    item,
                    source,
                    key,
                    body,
                    ..
                } => {
                    let (_, item_shape, key_shape) = self.walked(source);
                    self.declare(item, item_shape);
                    if let Some(key) = key {
                        self.declare(key, key_shape);
                    }
                    self.bind_all(body);
                }
                _ => {}
            }
        }
    }

    /// How many rounds a walk of `source` makes at most, and what its item
    /// and its key are.
    fn walked(&self, source: &str) -> (Term, Shape, Shape) {
        match self.tree_shape(source) {
            Shape::Seq { len, elem } => (len, *elem, Shape::Scalar),
            Shape::Keyed {
                len, key, value, ..
            } => (len, *value, *key),
            Shape::Text(len) => (len, Shape::Scalar, Shape::Scalar),
            Shape::Scalar
            | Shape::Decimal(_)
            | Shape::Record(_)
            | Shape::Union { .. }
            | Shape::Optional(_)
            | Shape::Unknown => (
                Term::atom(Atom::unbounded(source.trim())),
                Shape::Unknown,
                Shape::Unknown,
            ),
        }
    }

    /// The ticks `stmt` spends of its own, apart from the statements it
    /// holds: what it reads and stores, a branch's test, each test of a loop's
    /// condition, a walk's fetch of its source and the tick of each round.
    /// A call's callee is counted with the call where [`Self::callees`] says
    /// so, and apart, by the callee itself, where it does not.
    fn own(&self, stmt: &AlgorithmStmt) -> Term {
        let one = Term::constant(1);
        match stmt {
            AlgorithmStmt::Var {
                name,
                sce_type,
                init,
                ..
            } => match init {
                Some(init) => self
                    .stored(&self.type_shape(sce_type, name))
                    .plus(&self.expr(init)),
                None => one,
            },
            AlgorithmStmt::RecordVar { fields, .. } | AlgorithmStmt::UnionVar { fields, .. } => {
                fields
                    .iter()
                    .fold(one, |sum, field| sum.plus(&self.given(&field.expr)))
            }
            AlgorithmStmt::RecordFromCall { alias, init, .. }
            | AlgorithmStmt::UnionCopied { alias, init, .. } => {
                let taken = composite_of(self.imports, alias).unwrap_or(Shape::Unknown);
                self.stored(&taken).plus(&self.expr(init))
            }
            AlgorithmStmt::Assign { target, expr, .. } => {
                self.stored(&self.tree_shape(target)).plus(&self.expr(expr))
            }
            AlgorithmStmt::Append { expr, .. } => {
                contract(Operation::Append, &cells(&self.tree_shape(expr))).plus(&self.expr(expr))
            }
            AlgorithmStmt::If { cond, .. } => one.plus(&self.expr(cond)),
            // The test that ends the loop, one more than its passes; each
            // pass's own test is the pass's ([`Self::pass`]).
            AlgorithmStmt::While { cond, .. } => one.plus(&self.expr(cond)),
            AlgorithmStmt::Foreach { source, body, .. } => {
                let (rounds, _, _) = self.walked(source);
                let walked = one.plus(&self.expr(source)).plus(&rounds);
                // A walk reads what it walks as it was when the walk began: a
                // body that writes it leaves a copy of it to walk
                // (docs/adr/0108, D6 item 3).
                if Writes::of_block(body).touches(source) {
                    walked.plus(&copied(&self.tree_shape(source)))
                } else {
                    walked
                }
            }
            AlgorithmStmt::Put {
                target, key, expr, ..
            } => {
                let value = match expr {
                    Some(expr) => self.expr(expr),
                    None => Term::zero(),
                };
                self.put(target, expr.is_some())
                    .plus(&self.expr(key))
                    .plus(&value)
            }
            AlgorithmStmt::Remove { target, key, .. } => self.remove(target).plus(&self.expr(key)),
            AlgorithmStmt::Clear { target, .. } => {
                contract(Operation::KeyedClear, &self.entries(target))
            }
            AlgorithmStmt::Return { expr, .. } => match expr {
                Some(expr) => one.plus(&self.given(expr)),
                None => one,
            },
            AlgorithmStmt::Call { target, args, .. } => {
                let arguments: Vec<Shape> =
                    args.iter().map(|arg| self.tree_shape(&arg.expr)).collect();
                let written: Vec<String> =
                    args.iter().map(|arg| arg.expr.trim().to_string()).collect();
                let passed = args
                    .iter()
                    .fold(one, |sum, arg| sum.plus(&self.expr(&arg.expr)));
                passed.plus(&self.called(target.trim(), &arguments, &written))
            }
            AlgorithmStmt::Require { cond, .. } => one.plus(&self.expr(cond)),
            // A written document holds none: only a generic does, and it
            // generates nothing of its own.
            AlgorithmStmt::Static(_) => Term::atom(Atom::unbounded("a static statement")),
            // A graph names a relation; nothing runs where it is declared.
            AlgorithmStmt::Graph(_) => Term::zero(),
            AlgorithmStmt::GraphSearch(search) => self.graph_search(search),
        }
    }

    /// What a statement over a graph costs (docs/adr/0165, D5, and its
    /// amendment of 2026-12-22): the library's work over the bounds of the
    /// graph's tables, `V` of its `nodes` and `E` of its `edges`, with `A`
    /// arcs, `E` or, on a symmetric graph, `2E`, and `d(n)` the binary digits
    /// of `n` at the build ([`placing_calls`]):
    ///
    /// - each table ranked by a heapsort, at most `2 n (d(n) + 1)`
    ///   comparisons of two of its keys, and each end of each entry's arc
    ///   found among the vertices by a binary search of `d(V)` comparisons,
    ///   each comparison a tick or, of two texts, a walk of the shorter
    ///   (`GraphRank`); each entry's `tail`, `head` and `weight` read once;
    /// - the roots found among the vertices as an end is;
    /// - the search, `V + A` (`GraphSearch`), with the heap of
    ///   `<sce:shortest-paths>`, `(V + A) d(V)` moves, and of
    ///   `<sce:topological-order>`, `2 V d(V)` (`GraphHeap`), and a second
    ///   scan that finds a `cycle`;
    /// - each result emptied and written whole, a put of each vertex at most,
    ///   and a prune's removes from the tables it sweeps.
    ///
    /// A statement over no graph the body declares has no bound; the judge
    /// refuses it before any cost is read.
    fn graph_search(&self, search: &crate::forge::model::GraphSearchStmt) -> Term {
        use crate::forge::graph::{ResultRole, Search};
        let statement = &search.statement;
        let Some(decl) = self
            .graphs
            .iter()
            .find(|graph| graph.id == statement.graph.trim())
        else {
            return Term::atom(Atom::unbounded(statement.graph.trim()));
        };
        let two = Term::constant(2);
        let vertices = self.entries(&decl.nodes);
        let entries = self.entries(&decl.edges);
        let arcs = if decl.symmetric {
            two.times(&entries)
        } else {
            entries.clone()
        };
        let digits = placing_calls(&vertices);
        // What one comparison of two keys of `table` costs.
        let compared = |table: &str| match self.declared(table.trim()) {
            Some(Shape::Keyed { key, .. }) => match &**key {
                Shape::Text(len) => contract(Operation::TextComparison, len),
                _ => Term::constant(1),
            },
            _ => Term::constant(1),
        };
        let vertex_compared = compared(&decl.nodes);
        let sorted = |n: &Term, each: &Term| {
            two.times(n)
                .times(&placing_calls(n).plus(&Term::constant(1)))
                .times(each)
        };
        let found = digits.times(&vertex_compared);
        let comparisons = sorted(&vertices, &vertex_compared)
            .plus(&sorted(&entries, &compared(&decl.edges)))
            .plus(&two.times(&entries).times(&found));
        let read = [&decl.tail, &decl.head, &decl.weight]
            .into_iter()
            .filter(|written| !written.trim().is_empty())
            .fold(Term::constant(1), |sum, written| {
                sum.plus(&self.expr(written))
            });
        let roots = match statement.roots.trim() {
            "" => Term::zero(),
            written => match self.declared(written) {
                Some(Shape::Keyed { len, .. }) => len.plus(&len.times(&found)),
                _ => self.expr(written).plus(&found),
            },
        };
        let walked = vertices.plus(&arcs);
        let searched = match search.search {
            Search::Reach | Search::BreadthFirst | Search::Prune => {
                contract(Operation::GraphSearch, &walked)
            }
            Search::ShortestPaths => contract(Operation::GraphSearch, &walked)
                .plus(&contract(Operation::GraphHeap, &walked.times(&digits))),
            Search::TopologicalOrder => contract(Operation::GraphSearch, &walked).plus(&contract(
                Operation::GraphHeap,
                &two.times(&vertices).times(&digits),
            )),
        };
        let written = statement
            .results
            .iter()
            .filter_map(|result| Some((ResultRole::of_attr(&result.name)?, result.variable.trim())))
            .fold(Term::zero(), |sum, (role, place)| {
                sum.plus(&match role {
                    ResultRole::Reached => contract(Operation::KeyedClear, &self.entries(place))
                        .plus(&vertices.times(&self.put(place, false))),
                    ResultRole::Hops
                    | ResultRole::Distance
                    | ResultRole::Parent
                    | ResultRole::First
                    | ResultRole::Via
                    | ResultRole::Rank => contract(Operation::KeyedClear, &self.entries(place))
                        .plus(&vertices.times(&self.put(place, true))),
                    // The cycle is found by a scan of its own before it is
                    // appended, a vertex at a time.
                    ResultRole::Cycle => {
                        let vertex = match self.declared(decl.nodes.trim()) {
                            Some(Shape::Keyed { key, .. }) => cells(key),
                            _ => Term::constant(1),
                        };
                        contract(Operation::GraphSearch, &walked)
                            .plus(&vertices.times(&contract(Operation::Append, &vertex)))
                    }
                    ResultRole::Outcome | ResultRole::Removed => Term::constant(1),
                })
            });
        let swept = if search.search == Search::Prune {
            let nodes = vertices.times(&self.remove(&decl.nodes));
            if decl.nodes.trim() == decl.edges.trim() {
                nodes
            } else {
                nodes.plus(&entries.times(&self.remove(&decl.edges)))
            }
        } else {
            Term::zero()
        };
        contract(Operation::GraphRank, &comparisons)
            .plus(&entries.times(&read))
            .plus(&roots)
            .plus(&searched)
            .plus(&written)
            .plus(&swept)
    }
}
