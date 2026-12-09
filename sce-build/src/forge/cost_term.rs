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
//! * a `<sce:while>` its `max-iter` passes of its body and one test more than
//!   that of its condition;
//! * a call the callee's term, each length of a parameter replaced by the
//!   length of the argument the call hands it, so a summary of each algorithm
//!   composes into its callers';
//! * a `return` ends nothing the sum counts: the term is of every statement
//!   of the body, an over-approximation of any one path through it.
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

use std::path::{Path, PathBuf};

use crate::forge::bound_expr::BoundExpr;
use crate::forge::budget::DeclaredBudget;
use crate::forge::error::{ForgeError, ValidationError};
use crate::forge::exemption::{self, Exemption};
use crate::forge::expr::{parse_to_ast, BinOp, ExprKind, TypedExpr};
use crate::forge::generator::ImportContext;
use crate::forge::import_source::Imported;
use crate::forge::intrinsic_registry::{operation_cost, placing_comparisons, Operation};
use crate::forge::model::{
    AlgorithmConstType, AlgorithmModel, AlgorithmStmt, EventSchemaModel, ForgeDocument,
    ForgeImport, ForgeKind, SceType,
};
use crate::forge::term::{Atom, Term};
use crate::forge::value_type::{Bound, TypeOf, WrittenType};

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

/// What a value is, as far as what an operation on it costs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// A number, a `bool` or an enum value: every operation on it is one tick.
    Scalar,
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
    },
    /// A record, each field with what it holds.
    Record(Fields),
    /// A value whose kind the analysis does not read: a union, a node of an
    /// inductive document, a value of a type parameter.
    Unknown,
}

/// What an import gives the cost of a body that imports it
/// ([`ImportContext::cost`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportCost {
    /// An algorithm: what a call of it costs.
    Algorithm(AlgorithmCost),
    /// An event schema: each field of a record of it.
    Record(Fields),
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
                "make the work a macrostep does smaller, or declare the budget it needs as a \
                 child of <scxml>, <sce:budget ticks=\"N\"/>"
            }
            Self::Reaction(_) => {
                "make the work a macrostep does smaller, or raise the deployment's \
                 reaction_budget_ticks"
            }
        }
    }
}

/// The refusal of `term`, the cost of what `subject` names, where its value at the
/// build's limits passes `budget`; `None` where it is within it, and where it has no
/// value at the build.
pub fn over_budget(subject: &str, term: &Term, budget: Budget) -> Option<ValidationError> {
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
/// value either.
pub fn held(
    subject: &str,
    term: Option<&Term>,
    budget: Budget,
    exempt: Option<&Exemption>,
) -> Result<(), Box<ValidationError>> {
    let refusal = term.and_then(|term| over_budget(subject, term, budget));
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
            Atom::Size { bound: None, .. } => None,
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
        Atom::Size { .. } => None,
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
/// what [`ImportContext::cost`] read where the import was enriched.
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
    /// its key's and its value's expressions: its search, and for a map whose
    /// type names its order the move of the order and the calls of its
    /// comparison (docs/adr/0207, D5).
    pub fn put(&self, target: &str) -> Term {
        self.analysis.put(target)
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
/// algorithm, the fields of an event schema's record. `None` for any other
/// document.
pub fn document_cost(
    document: &ForgeDocument,
    imports: &[ForgeImport],
    base_dir: &Path,
) -> Option<ImportCost> {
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
        _ => None,
    }
}

/// What each algorithm and event schema `imports` names costs, read relative to
/// `base_dir`, by the alias it is imported under: what the content of a
/// statechart that imports them is a term of.
pub fn imports_cost(imports: &[ForgeImport], base_dir: &Path) -> Vec<(String, ImportCost)> {
    imported_costs(imports, base_dir, &mut Vec::new())
}

/// What each algorithm and event schema of `imports` costs, read relative to
/// `base_dir`, by alias. An algorithm the walk is already inside, or that does
/// not read, is [`ImportCost::Unread`]: a call of it has no bound, never a cost
/// of nothing.
fn imported_costs(
    imports: &[ForgeImport],
    base_dir: &Path,
    within: &mut Vec<PathBuf>,
) -> Vec<(String, ImportCost)> {
    let mut known = Vec::new();
    for import in imports
        .iter()
        .filter(|import| matches!(import.kind, ForgeKind::Algorithm | ForgeKind::EventSchema))
    {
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
    let records = |alias: &str| -> Option<Fields> { record_of(imports, alias) };
    schema
        .fields
        .iter()
        .map(|field| {
            (
                field.id.clone(),
                shape_of(&field.sce_type, &field.id, &records),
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
        Some(Bound {
            max,
            limit: Some(name),
            ..
        }) => Term::atom(Atom::Limit {
            name: name.clone(),
            value: u64::from(*max),
        }),
        Some(bound) => Term::constant(u128::from(bound.max)),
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
/// with `records` the fields of each record the type names.
fn shape_of<B: Slot>(ty: &TypeOf<B>, of: &str, records: &dyn Fn(&str) -> Option<Fields>) -> Shape {
    match ty {
        TypeOf::Scalar(_) | TypeOf::Decimal(_) => Shape::Scalar,
        TypeOf::Text { max } | TypeOf::Bytes { max } => Shape::Text(fixed_length(of, max.stated())),
        TypeOf::Optional { elem } => shape_of(elem, of, records),
        TypeOf::Record { alias } => records(alias).map_or(Shape::Unknown, Shape::Record),
        TypeOf::List { elem, max } => Shape::Seq {
            len: fixed_length(of, max.stated()),
            elem: Box::new(shape_of(elem, &format!("{of} element"), records)),
        },
        TypeOf::Map {
            key,
            value,
            max,
            order,
        } => Shape::Keyed {
            len: fixed_length(of, max.stated()),
            key: Box::new(shape_of(key, &format!("{of} key"), records)),
            value: Box::new(shape_of(value, &format!("{of} value"), records)),
            order: order.comparison().map(str::to_string),
        },
        TypeOf::Set { key, max, order } => {
            let key = shape_of(key, &format!("{of} key"), records);
            Shape::Keyed {
                len: fixed_length(of, max.stated()),
                key: Box::new(key.clone()),
                value: Box::new(key),
                order: order.comparison().map(str::to_string),
            }
        }
        TypeOf::Union { .. } | TypeOf::Param { .. } | TypeOf::Inductive { .. } => Shape::Unknown,
    }
}

/// `shape` with its outermost length `length`: a parameter's, which its type does not
/// write.
fn with_length(shape: Shape, length: Term) -> Shape {
    match shape {
        Shape::Text(_) => Shape::Text(length),
        Shape::Seq { elem, .. } => Shape::Seq { len: length, elem },
        Shape::Keyed {
            key, value, order, ..
        } => Shape::Keyed {
            len: length,
            key,
            value,
            order,
        },
        other => other,
    }
}

/// The outermost length of `shape`, for a text, a byte string, a list, a map
/// or a set.
pub fn length(shape: &Shape) -> Option<&Term> {
    match shape {
        Shape::Text(len) | Shape::Seq { len, .. } | Shape::Keyed { len, .. } => Some(len),
        Shape::Scalar | Shape::Record(_) | Shape::Unknown => None,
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
/// (docs/adr/0207, D5): [`placing_comparisons`] of the length's value at the
/// build, and, where it has none there, the length itself, which is never
/// fewer.
fn placing_calls(entries: &Term) -> Term {
    match entries
        .at_build()
        .and_then(|value| u64::try_from(value).ok())
    {
        Some(value) => Term::constant(u128::from(placing_comparisons(value))),
        None => entries.clone(),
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

/// The value of either of two branches.
fn either(a: Shape, b: Shape) -> Shape {
    match (a, b) {
        (Shape::Text(x), Shape::Text(y)) => Shape::Text(x.max(&y)),
        (a, b) if a == b => a,
        _ => Shape::Unknown,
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
        Atom::Limit { .. } => None,
    })
}

/// How many passes the loop over `cond` makes at most: its `max-iter`.
fn passes(cond: &str, max_iter: &Bound) -> Term {
    fixed_length(
        &format!("passes of <sce:while cond=\"{}\">", cond.trim()),
        Some(max_iter),
    )
}

/// The walk of a body: what each name in scope is.
struct Analysis<'a> {
    imports: &'a [(String, ImportCost)],
    scope: Vec<(String, Shape)>,
    /// Whether a call counts the work of the algorithm it calls: in the term
    /// of a call, and not in the ticks a statement counts of its own, where
    /// the callee counts its own.
    callees: bool,
}

impl Analysis<'_> {
    fn import(&self, alias: &str) -> Option<&ImportCost> {
        self.imports
            .iter()
            .find(|(name, _)| name == alias)
            .map(|(_, cost)| cost)
    }

    fn type_shape<B: Slot>(&self, ty: &TypeOf<B>, of: &str) -> Shape {
        shape_of(ty, of, &|alias: &str| record_of(self.imports, alias))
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
    /// (`KeyedAccess`) and, where its type names its order (docs/adr/0207,
    /// D5), the move of the order's positions (`KeyedOrder`) and the calls
    /// of the comparison that place an absent key, each its tick and the
    /// comparison's work over two keys.
    fn put(&self, target: &str) -> Term {
        let entries = self.entries(target);
        let searched = contract(Operation::KeyedAccess, &entries);
        match self.declared(target.trim()) {
            Some(Shape::Keyed {
                key,
                order: Some(order),
                ..
            }) => {
                let keys = [(**key).clone(), (**key).clone()];
                let call = Term::constant(1).plus(&self.called(order, &keys));
                searched
                    .plus(&contract(Operation::KeyedOrder, &entries))
                    .plus(&placing_calls(&entries).times(&call))
            }
            _ => searched,
        }
    }

    /// What a remove from the map or the set `target` names costs, apart
    /// from the expression of its key: the search of its entries
    /// (`KeyedAccess`) and, where its type names its order (docs/adr/0207,
    /// D5), the scan and the move of the order's positions (`KeyedOrder`).
    /// No remove calls the comparison (D4).
    fn remove(&self, target: &str) -> Term {
        let entries = self.entries(target);
        let searched = contract(Operation::KeyedAccess, &entries);
        match self.declared(target.trim()) {
            Some(Shape::Keyed { order: Some(_), .. }) => {
                searched.plus(&contract(Operation::KeyedOrder, &entries))
            }
            _ => searched,
        }
    }

    /// What a store into a place of `shape` costs, the statement's own tick
    /// its base.
    fn stored(&self, shape: &Shape) -> Term {
        match shape {
            Shape::Text(len) => contract(Operation::TextStore, len),
            _ => Term::constant(1),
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
                Term::sum(&passed).plus(&self.call(callee, args))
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
                    Shape::Keyed { len, .. } => contract(Operation::KeyedAccess, &len),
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
            BinOp::Add => match (self.shape(left), self.shape(right)) {
                (Shape::Text(x), Shape::Text(y)) => contract(Operation::TextJoin, &x.plus(&y)),
                (Shape::Text(x), Shape::Unknown) => contract(
                    Operation::TextJoin,
                    &x.plus(&Term::atom(Atom::unbounded(&operand(right, src)))),
                ),
                (Shape::Unknown, Shape::Text(y)) => contract(
                    Operation::TextJoin,
                    &Term::atom(Atom::unbounded(&operand(left, src))).plus(&y),
                ),
                (Shape::Unknown, Shape::Unknown) => contract(
                    Operation::TextJoin,
                    &Term::atom(Atom::unbounded(&operand(left, src))),
                ),
                _ => Term::constant(1),
            },
            _ => Term::constant(1),
        }
    }

    /// What a call of `callee` with `args` costs, its own tick among it, its
    /// arguments apart.
    fn call(&self, callee: &TypedExpr, args: &[TypedExpr]) -> Term {
        match &callee.kind {
            ExprKind::Ident(name) if name == "has" => match args.first().map(|m| self.shape(m)) {
                Some(Shape::Keyed { len, .. }) => contract(Operation::KeyedAccess, &len),
                _ => Term::constant(1),
            },
            ExprKind::Ident(name) => {
                let arguments: Vec<Shape> = args.iter().map(|arg| self.shape(arg)).collect();
                Term::constant(1).plus(&self.called(name, &arguments))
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

    /// The work of the algorithm imported under `alias`, called with
    /// `arguments`; nothing for a name that is no algorithm the document
    /// imports (`len`, an extern), whose call is its tick alone.
    fn called(&self, alias: &str, arguments: &[Shape]) -> Term {
        if !self.callees {
            return Term::zero();
        }
        match self.import(alias) {
            Some(ImportCost::Algorithm(callee)) => substituted(alias, callee, arguments),
            Some(ImportCost::Unread) => Term::atom(Atom::unbounded(&format!(
                "a call of {alias}, which is not read"
            ))),
            Some(ImportCost::Record(_)) | None => Term::zero(),
        }
    }

    /// What the value of `e` is.
    fn shape(&self, e: &TypedExpr) -> Shape {
        match &e.kind {
            ExprKind::Ident(name) => self.declared(name).cloned().unwrap_or(Shape::Unknown),
            ExprKind::StringLit { value } => Shape::Text(Term::constant(value.len() as u128)),
            ExprKind::BytesLit { bytes } => Shape::Text(Term::constant(bytes.len() as u128)),
            ExprKind::NumberLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::NullLit
            | ExprKind::Unary { .. }
            | ExprKind::Checked { .. }
            | ExprKind::Total { .. } => Shape::Scalar,
            ExprKind::Binary { op, left, right } => match op {
                BinOp::Add => match (self.shape(left), self.shape(right)) {
                    (Shape::Text(x), Shape::Text(y)) => Shape::Text(x.plus(&y)),
                    (Shape::Text(x), Shape::Unknown) | (Shape::Unknown, Shape::Text(x)) => {
                        Shape::Text(x.plus(&Term::atom(Atom::unbounded("a text joined"))))
                    }
                    (Shape::Unknown, Shape::Unknown) => Shape::Unknown,
                    _ => Shape::Scalar,
                },
                BinOp::Coalesce => self.shape(right),
                _ => Shape::Scalar,
            },
            ExprKind::Conditional {
                consequent,
                alternate,
                ..
            } => either(self.shape(consequent), self.shape(alternate)),
            ExprKind::Member { object, property } => match self.shape(object) {
                Shape::Record(fields) => fields
                    .into_iter()
                    .find(|(name, _)| name == property)
                    .map_or(Shape::Unknown, |(_, shape)| shape),
                // An enum's variant, or a constant of an import: a name no
                // local declares.
                Shape::Unknown if matches!(&object.kind, ExprKind::Ident(name) if self.declared(name).is_none()) => {
                    Shape::Scalar
                }
                // The value of an optional, which its type is seen through.
                present if property == "value" => present,
                _ => Shape::Unknown,
            },
            ExprKind::Index { object, .. } => match self.shape(object) {
                Shape::Seq { elem, .. } => *elem,
                Shape::Keyed { value, .. } => *value,
                Shape::Text(_) => Shape::Scalar,
                Shape::Scalar | Shape::Record(_) | Shape::Unknown => Shape::Unknown,
            },
            ExprKind::Call { callee, .. } => match &callee.kind {
                ExprKind::Ident(name) => match self.import(name) {
                    Some(ImportCost::Algorithm(called)) => called.returns.clone(),
                    Some(ImportCost::Unread) => Shape::Unknown,
                    // `len`, `has`, an extern: a number or a `bool`.
                    Some(ImportCost::Record(_)) | None => Shape::Scalar,
                },
                _ => Shape::Unknown,
            },
            ExprKind::BytesView { source, .. } => self.shape(source),
            ExprKind::Raw(_) => Shape::Unknown,
        }
    }

    /// What `stmts` cost, run in order; the names they declare end with them.
    fn body(&mut self, stmts: &[AlgorithmStmt]) -> Term {
        let mark = self.scope.len();
        let mut cost = Term::zero();
        for stmt in stmts {
            cost = cost.plus(&self.stmt(stmt));
        }
        self.scope.truncate(mark);
        cost
    }

    /// What `stmt` costs run once: its own ticks ([`Self::own`]) and those
    /// of the statements it holds, each body as often as the statement runs
    /// it. The name it declares is in scope after it.
    fn stmt(&mut self, stmt: &AlgorithmStmt) -> Term {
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
            } => {
                let most = passes(cond, max_iter);
                most.times(&self.body(body))
            }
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
                let round = self.body(body);
                self.scope.truncate(mark);
                rounds.times(&round)
            }
            _ => Term::zero(),
        };
        self.bind(stmt);
        own.plus(&held)
    }

    /// The name `stmt` declares, put in scope with what it holds.
    fn bind(&mut self, stmt: &AlgorithmStmt) {
        let bound = match stmt {
            AlgorithmStmt::Var { name, sce_type, .. } => {
                Some((name, self.type_shape(sce_type, name)))
            }
            AlgorithmStmt::RecordVar { name, alias, .. }
            | AlgorithmStmt::RecordFromCall { name, alias, .. } => Some((
                name,
                record_of(self.imports, alias).map_or(Shape::Unknown, Shape::Record),
            )),
            AlgorithmStmt::UnionVar { name, .. } | AlgorithmStmt::UnionCopied { name, .. } => {
                Some((name, Shape::Unknown))
            }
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
            Shape::Scalar | Shape::Record(_) | Shape::Unknown => (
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
                    .fold(one, |sum, field| sum.plus(&self.expr(&field.expr)))
            }
            AlgorithmStmt::RecordFromCall { init, .. }
            | AlgorithmStmt::UnionCopied { init, .. } => one.plus(&self.expr(init)),
            AlgorithmStmt::Assign { target, expr, .. } => {
                self.stored(&self.tree_shape(target)).plus(&self.expr(expr))
            }
            AlgorithmStmt::Append { expr, .. } => {
                let units = length(&self.tree_shape(expr))
                    .cloned()
                    .unwrap_or_else(|| Term::constant(1));
                contract(Operation::Append, &units).plus(&self.expr(expr))
            }
            AlgorithmStmt::If { cond, .. } => one.plus(&self.expr(cond)),
            // At most `max-iter` passes, and one test more than passes: the
            // one that ends the loop.
            AlgorithmStmt::While { cond, max_iter, .. } => one.plus(
                &passes(cond, max_iter)
                    .plus(&Term::constant(1))
                    .times(&self.expr(cond)),
            ),
            AlgorithmStmt::Foreach { source, .. } => {
                let (rounds, _, _) = self.walked(source);
                one.plus(&self.expr(source)).plus(&rounds)
            }
            AlgorithmStmt::Put {
                target, key, expr, ..
            } => {
                let value = match expr {
                    Some(expr) => self.expr(expr),
                    None => Term::zero(),
                };
                self.put(target).plus(&self.expr(key)).plus(&value)
            }
            AlgorithmStmt::Remove { target, key, .. } => self.remove(target).plus(&self.expr(key)),
            AlgorithmStmt::Clear { target, .. } => {
                contract(Operation::KeyedClear, &self.entries(target))
            }
            AlgorithmStmt::Return { expr, .. } => match expr {
                Some(expr) => one.plus(&self.expr(expr)),
                None => one,
            },
            AlgorithmStmt::Call { target, args, .. } => {
                let arguments: Vec<Shape> =
                    args.iter().map(|arg| self.tree_shape(&arg.expr)).collect();
                let passed = args
                    .iter()
                    .fold(one, |sum, arg| sum.plus(&self.expr(&arg.expr)));
                passed.plus(&self.called(target.trim(), &arguments))
            }
            AlgorithmStmt::Require { cond, .. } => one.plus(&self.expr(cond)),
            // A written document holds none: only a generic does, and it
            // generates nothing of its own.
            AlgorithmStmt::Static(_) => Term::atom(Atom::unbounded("a static statement")),
        }
    }
}
