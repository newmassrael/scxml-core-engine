// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The cost of a macrostep of a statechart, as a term of the bounds its
//! document states (docs/adr/0169, D2 item 5), held to the budget its root
//! declares or the default of a macrostep, and to the budget of a reaction the
//! deployment it runs in declares.
//!
//! A macrostep takes at most `(1 + D) x (1 + E)` microsteps
//! ([`MacrostepLength`], read from the bound of the internal queue): the
//! microstep of the event it takes and the eventless ones after it, and as many
//! for each of the at most `E` internal events it takes. A microstep runs each
//! block of its exit set and its entry set at most once, since both are sets,
//! takes at most `enabled` transitions, one for each atomic state of the
//! configuration, and selects at most twice, once for an eventless transition
//! and once for an event, each selection testing each transition's condition
//! at most once for each state of the configuration. So a macrostep costs at
//! most
//!
//! `(1 + D) x (1 + E) x (blocks + enabled x taken + 2 x configuration x tests)`
//!
//! with `blocks` the sum of what every block of content but a transition's
//! costs, `taken` the most one transition's content costs and `tests` the sum
//! of what every transition's test costs: an upper bound, never an estimate. A statement costs what the same statement of an algorithm does
//! ([`crate::forge::cost_term`]), a call of an imported algorithm the
//! callee's term read at its arguments; a `<send>` and a `<cancel>` what their
//! contracts declare over the delayed sends pending at once, a `<log>` over the
//! bytes of the text it logs, an `<sce:action>` its host call's tick. What no
//! rule reads (a script, the start of an `<invoke>`, a lift, a statement over a
//! graph) is a length with no value at the build, and so is the length of a
//! macrostep the queue's bound does not bound: a cost with no value is not
//! judged, and the listing says why; a budget the document declares over one
//! is refused, since it would bind nothing.

use std::path::Path;

use crate::forge::cost_term::{
    contract, held, imports_cost, length, over_budget, record_fields, record_of,
    unbounded_under_budget, Budget, ContentCost, ImportCost, Shape,
};
use crate::forge::error::ValidationError;
use crate::forge::exemption;
use crate::forge::intrinsic_registry::Operation;
use crate::forge::term::{Atom, Term};
use crate::internal_queue_bound::MacrostepLength;
use crate::microstep_bounds::MicrostepBounds;
use crate::model::{Action, ContentSite, Datamodel, DoneDataContent, Param, SCXMLModel};

/// What the length of a `<send>`'s and a `<cancel>`'s walk is named: the delayed
/// sends pending at once.
pub const PENDING: &str = "pending delayed sends";

/// The name a transition reads the event it takes by.
const EVENT: &str = "_event";

/// The field of that event that holds its payload.
const DATA: &str = "data";

/// What a macrostep of a statechart costs.
#[derive(Debug, Clone)]
pub struct MacrostepCost {
    /// The most one microstep costs: every block of its exit and entry sets,
    /// the transitions it takes and two selections.
    pub microstep: Term,
    /// How many microsteps a macrostep takes at most, or why that has no
    /// bound.
    pub length: Result<MacrostepLength, String>,
    /// Each transition, with what its test and its content cost.
    pub transitions: Vec<TransitionCost>,
}

/// What one transition costs when it is tested and taken: its test, and its
/// content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionCost {
    /// The state it is a transition of.
    pub state: String,
    /// The event descriptor it takes, empty for an eventless one.
    pub event: String,
    /// Its place among the state's transitions.
    pub index: usize,
    /// What testing it and taking it cost: its condition, and its content.
    pub term: Term,
}

impl MacrostepCost {
    /// What a macrostep of `model` costs, with what it imports read relative to
    /// `base_dir`. The length is read from the model the static lowering
    /// lowers, where which statement and which guard can fail is known
    /// ([`lowered_length`]).
    pub fn of(model: &SCXMLModel, base_dir: &Path) -> Self {
        let (length, pending) = lowered_length(model);
        let imports = imports_cost(&model.forge_imports, base_dir);
        let mut walk = Walk {
            content: ContentCost::of(&imports),
            pending,
        };
        for variable in model
            .variables
            .iter()
            .chain(model.states.values().flat_map(|state| &state.datamodel))
        {
            // The type the document writes (`sce:type`), as the parser read
            // it; `var_type` is the classification a reader of the value
            // takes, never a type of the grammar.
            match &variable.value_type {
                Some(ty) => walk.content.declare_typed(&variable.id, ty),
                None => walk.content.declare(&variable.id, Shape::Unknown),
            }
        }

        let received = model.received_events();
        let mut blocks = Term::zero();
        let mut taken = Term::zero();
        let mut tests = Term::zero();
        let mut transitions = Vec::new();
        for block in model.content_blocks() {
            let Some(transition) = block.transition() else {
                blocks = blocks.plus(&walk.block(block.actions()));
                continue;
            };
            // A transition's test and content read `_event.data` as the record
            // of the schema its event carries, each field at the bound its
            // declaration states, as every reader of a transition types it
            // (`crate::forge::type_ctx::StaticScope::event_data`).
            let mark = walk.content.mark();
            if let Some(data) = event_data(model, &imports, transition.payload_event(&received)) {
                walk.content
                    .declare(EVENT, Shape::Record(vec![(DATA.to_string(), data)]));
            }
            let test = Term::constant(1).plus(&walk.written(&transition.cond));
            let content = walk.block(&transition.actions);
            walk.content.release(mark);
            if let ContentSite::Transition(index) = block.site {
                transitions.push(TransitionCost {
                    state: block.state.to_string(),
                    event: transition.event.clone(),
                    index,
                    term: test.plus(&content),
                });
            }
            tests = tests.plus(&test);
            taken = taken.max(&content);
        }
        for (id, state) in &model.states {
            if let Some(data) = &state.donedata {
                let content = match &data.content {
                    DoneDataContent::Expression(expr) => walk.written(expr),
                    DoneDataContent::None | DoneDataContent::InlineText(_) => Term::zero(),
                };
                blocks = data
                    .params
                    .iter()
                    .fold(blocks.plus(&content), |sum, param| {
                        sum.plus(
                            &param
                                .expr
                                .as_deref()
                                .map_or(Term::constant(1), |expr| walk.written(expr)),
                        )
                    });
            }
            for _ in &state.invokes {
                blocks = blocks.plus(&Term::atom(Atom::unbounded(&format!(
                    "the start of an <invoke> of `{id}`"
                ))));
            }
        }
        let bounds = MicrostepBounds::of(model);
        let enabled = Term::constant(bounds.enabled as u128);
        let selections = Term::constant(2 * bounds.configuration as u128);
        Self {
            microstep: blocks
                .plus(&enabled.times(&taken))
                .plus(&selections.times(&tests)),
            length,
            transitions,
        }
    }

    /// The most a macrostep costs: `None` where its microsteps have no bound.
    pub fn term(&self) -> Option<Term> {
        let length = self.length.as_ref().ok()?;
        Some(Term::constant(length.microsteps()).times(&self.microstep))
    }

    /// The refusal of a macrostep of `model` past the budget its document
    /// declares, or the default of a macrostep, unless a `cost` exemption of
    /// its root waives it, or past the budget of a reaction its deployment
    /// declares, which no exemption of the document waives; and of a budget its
    /// document declares over a cost with no value at the build, which that
    /// budget would not bind ([`unbounded_under_budget`]). `None` where it holds
    /// both. An exemption is refused where the macrostep is within the budget
    /// it names, or its cost has no value at the build, since it then waives
    /// nothing (docs/adr/0169, D4).
    pub fn refusal(&self, model: &SCXMLModel) -> Option<ValidationError> {
        let subject = format!("machine '{}'", model.name);
        let own = Budget::Macrostep(model.budget.as_ref().map(|budget| budget.ticks));
        let written = model
            .budget
            .as_ref()
            .map(|budget| budget.written())
            .unwrap_or_default();
        let term = self.term();
        let unbounded = match &term {
            Some(term) => unbounded_under_budget(&subject, Ok(term), own, &written),
            None => {
                let why = match &self.length {
                    Err(why) => format!("a macrostep has no length: {why}"),
                    Ok(_) => String::new(),
                };
                unbounded_under_budget(&subject, Err(&why), own, &written)
            }
        };
        if unbounded.is_some() {
            return unbounded;
        }
        let exempt = exemption::of(&model.exemptions, exemption::COST);
        if let Err(refused) = held(&subject, term.as_ref(), own, exempt) {
            return Some(*refused);
        }
        let term = term?;
        model
            .reaction_budget
            .and_then(|ticks| over_budget(&subject, &term, Budget::Reaction(ticks)))
    }
}

/// How many microsteps a macrostep of `model` takes at most, and the delayed
/// sends pending at once, each read from the model as the static lowering
/// leaves it. A document under a data model other than `sce-static` is one the
/// lowering leaves as it is (`crate::forge::static_lowering::lower`), so it is
/// read as written, with no copy lowered for nothing; a `sce-static` one is read
/// from a copy the Rust lowering lowers, the one lowering every lane's verdict
/// reads, so the verdict is alike on every lane.
fn lowered_length(model: &SCXMLModel) -> (Result<MacrostepLength, String>, Term) {
    if model.datamodel != Datamodel::SceStatic {
        return (MacrostepLength::of(model), pending_sends(model));
    }
    let mut lowered = model.clone();
    match crate::forge::static_lowering::lower_rust(&mut lowered, &model.name) {
        Ok(_) => (MacrostepLength::of(&lowered), pending_sends(&lowered)),
        Err(refused) => (
            Err(format!(
                "the static lowering refuses the document ({refused}), so which of its \
                 statements can fail is not known"
            )),
            Term::atom(Atom::unbounded(PENDING)),
        ),
    }
}

/// The delayed sends pending at once: the bound the scheduler's is proven,
/// or else the one the document declares, or no value.
fn pending_sends(model: &SCXMLModel) -> Term {
    let bound = crate::scheduler_bound::SchedulerBound::of(model)
        .bound()
        .and_then(|bound| u64::try_from(bound).ok())
        .or_else(|| model.scheduler_capacity.map(u64::from));
    Term::atom(Atom::Size {
        of: PENDING.to_string(),
        bound,
        limit: None,
        over: None,
    })
}

/// What `_event.data` holds on a transition taken on `event`: a record of the
/// schema the event carries, each field as its declaration bounds it; `None`
/// for an event that carries none, whose payload no declaration bounds. The
/// record is read where the document imports the schema, by the alias it
/// imports it under (`crate::forge::value_path::payload_place`), so a record
/// one of its fields holds is read with the schema's own imports; a schema the
/// document does not import as a record (the row of a link, the end of a host
/// handle) gives its fields with no record of theirs read.
fn event_data(model: &SCXMLModel, imports: &[(String, ImportCost)], event: &str) -> Option<Shape> {
    let schema = model.imported_event_schemas.get(event)?;
    let imported = model
        .imported_records
        .iter()
        .find(|(_, held)| held.name == schema.name)
        .and_then(|(alias, _)| record_of(imports, alias));
    Some(Shape::Record(
        imported.unwrap_or_else(|| record_fields(schema, &[])),
    ))
}

/// The walk of a statechart's content: what each variable holds, and the
/// delayed sends pending at once.
struct Walk<'a> {
    content: ContentCost<'a>,
    pending: Term,
}

impl Walk<'_> {
    /// What `actions` cost, run in order.
    fn block(&mut self, actions: &[Action]) -> Term {
        let mut cost = Term::zero();
        for action in actions {
            cost = cost.plus(&self.action(action));
        }
        cost
    }

    /// What an expression the document may leave unwritten costs: nothing
    /// where it is not written.
    fn written(&self, text: &str) -> Term {
        if text.trim().is_empty() {
            Term::zero()
        } else {
            self.content.expr(text)
        }
    }

    /// What a `<param>` costs: its expression, or the read of its location.
    fn param(&self, param: &Param) -> Term {
        if param.expr.trim().is_empty() {
            Term::constant(1)
        } else {
            self.content.expr(&param.expr)
        }
    }

    /// What `action` costs run once, the actions it holds among it.
    fn action(&mut self, action: &Action) -> Term {
        let one = Term::constant(1);
        match action.action_type.as_str() {
            "assign" => self
                .content
                .store(&action.location)
                .plus(&self.content.expr(&action.expr)),
            "raise" => contract(Operation::Raise, &Term::zero()),
            "send" => self.send(action),
            "cancel" => {
                contract(Operation::Cancel, &self.pending).plus(&self.written(&action.sendidexpr))
            }
            "log" => {
                let units = if action.expr.trim().is_empty() {
                    Term::constant(action.label.len() as u128)
                } else {
                    length(&self.content.shape(&action.expr))
                        .cloned()
                        .unwrap_or_else(|| Term::atom(Atom::unbounded(action.expr.trim())))
                };
                contract(Operation::Log, &units).plus(&self.written(&action.expr))
            }
            "if" => {
                let mut tests = one.plus(&self.content.expr(&action.cond));
                let mut most = self.block(&action.then_actions);
                for branch in &action.elseif_branches {
                    tests = tests.plus(&self.content.expr(&branch.cond));
                    most = most.max(&self.block(&branch.actions));
                }
                most = most.max(&self.block(&action.else_actions));
                tests.plus(&most)
            }
            "foreach" => {
                let (rounds, item, key) = self.content.walked(&action.array);
                let own = one.plus(&self.content.expr(&action.array)).plus(&rounds);
                let mark = self.content.mark();
                self.content.declare(&action.item, item);
                if !action.key.trim().is_empty() {
                    self.content.declare(&action.key, key);
                }
                if !action.index.trim().is_empty() {
                    self.content.declare(&action.index, Shape::Scalar);
                }
                let round = self.block(&action.actions);
                self.content.release(mark);
                own.plus(&rounds.times(&round))
            }
            "sce_append" => {
                let units = length(&self.content.shape(&action.expr))
                    .cloned()
                    .unwrap_or_else(|| Term::constant(1));
                contract(Operation::Append, &units).plus(&self.content.expr(&action.expr))
            }
            "sce_clear" => match self.content.shape(&action.location) {
                Shape::Seq { len, .. } | Shape::Keyed { len, .. } => {
                    contract(Operation::KeyedClear, &len)
                }
                _ => one,
            },
            "sce_put" => contract(
                Operation::KeyedAccess,
                &self.content.entries(&action.location),
            )
            .plus(&self.content.expr(&action.key))
            .plus(&self.written(&action.expr)),
            "sce_remove" => contract(
                Operation::KeyedAccess,
                &self.content.entries(&action.location),
            )
            .plus(&self.content.expr(&action.key)),
            "sce_call" => {
                let stored = if action.location.trim().is_empty() {
                    Term::zero()
                } else {
                    self.content.store(&action.location)
                };
                self.content.expr(&action.expr).plus(&stored)
            }
            "native_action" => action.params.iter().fold(
                contract(Operation::HostAction, &Term::zero()),
                |sum, param| sum.plus(&self.param(param)),
            ),
            "sce_handle_end" => contract(Operation::HostAction, &Term::zero()),
            other => Term::atom(Atom::unbounded(&format!("the work of a {other} statement"))),
        }
    }

    /// What a `<send>` costs: its contract over the delayed sends pending, each
    /// expression it reads, each name of its namelist and the store of its id.
    fn send(&self, action: &Action) -> Term {
        let read = [
            &action.eventexpr,
            &action.targetexpr,
            &action.typeexpr,
            &action.delayexpr,
            &action.contentexpr,
        ]
        .into_iter()
        .fold(Term::zero(), |sum, text| sum.plus(&self.written(text)));
        let params = action
            .params
            .iter()
            .fold(Term::zero(), |sum, param| sum.plus(&self.param(param)));
        let names = Term::constant(action.namelist.split_whitespace().count() as u128);
        let id = if action.idlocation.trim().is_empty() {
            Term::zero()
        } else {
            Term::constant(1)
        };
        contract(Operation::Send, &self.pending)
            .plus(&read)
            .plus(&params)
            .plus(&names)
            .plus(&id)
    }
}
