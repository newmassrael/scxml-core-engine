// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The cost of a macrostep of a statechart, as a term of the bounds its
//! document states (docs/adr/0169, D2 item 5), held to the budget its root
//! declares or the default of a macrostep, and to the budget of a reaction the
//! deployment it runs in declares.
//!
//! A macrostep takes at most `L = (1 + D) x (1 + E)` microsteps
//! ([`MacrostepLength`], read from the bound of the internal queue): the
//! microstep of the event it takes and the eventless ones after it, and as many
//! for each of the at most `E` internal events it takes. A microstep runs each
//! block of its exit set and its entry set at most once, since both are sets,
//! and takes at most `enabled` transitions, one for each atomic state of the
//! configuration; a selection tests each condition of the transitions it reads
//! at most once for each state of the configuration. Appendix D's main event
//! loop says which microstep reads which transitions (docs/adr/0169, the
//! amendment of 2026-12-11), so a macrostep costs at most
//!
//! `first + once + (L - 1) x later`
//!
//! where `later`, what each microstep after the first costs, is the larger of
//! an eventless microstep, its selection of the eventless transitions and the
//! most `enabled` of them take, and the microstep of each event the internal
//! queue can hold, a selection of the eventless transitions that found none,
//! its selection of the transitions that take that event and the most
//! `enabled` of those take; and `first` is the largest of the ways a
//! macrostep starts, each with the selection of the eventless transitions that
//! ends it: an external event, its `<finalize>`, its selection of every
//! transition that takes an event and the most `enabled` of them take; the
//! start of the machine, its data and its first configuration; and an event a
//! delayed `<send>` puts on the internal queue between macrosteps. A microstep
//! runs besides the blocks of the states its transitions can enter and exit. A
//! state that no chain of microsteps after the first enters again
//! ([`crate::macrostep_entries`]) runs its blocks once among them all: `once`
//! counts those, and `later` leaves them out. Each is an upper bound, never an
//! estimate. A statement costs what the same statement of an algorithm does
//! ([`crate::forge::cost_term`]), a call of an imported algorithm the
//! callee's term read at its arguments; a `<send>` and a `<cancel>` what their
//! contracts declare over the delayed sends pending at once, a `<log>` over the
//! bytes of the text it logs, an `<sce:action>` its host call's tick. What no
//! rule reads (a script, the start of an `<invoke>`, a statement over a
//! graph) is a length with no value at the build, and so is the length of a
//! macrostep the queue's bound does not bound: a cost with no value is not
//! judged, and the listing says why; a budget the document declares over one
//! is refused, since it would bind nothing, but for a term of limits where the
//! build's limits are all that leaves the macrostep with no length: it binds
//! every build of lower ones ([`MacrostepCost::judged_at_lower_limits`]).

use std::collections::BTreeMap;
use std::path::Path;

use crate::bound_reading::takes;
use crate::forge::cost_term::{
    cells, contract, copied, held, imports_cost, length, over_budget, record_fields, record_of,
    unbounded_under_budget, Budget, ContentCost, ImportCost, Shape,
};
use crate::forge::error::ValidationError;
use crate::forge::exemption;
use crate::forge::expr::{SESSION_POSITION, TURN_INSTANT};
use crate::forge::intrinsic_registry::Operation;
use crate::forge::narrowing::walks_a_copy;
use crate::forge::principal::{PRINCIPAL, QUOTED, SYSTEM_VARIABLE};
use crate::forge::term::{Atom, Term};
use crate::internal_queue_bound::{as_lowered, InternalEvents, MacrostepLength};
use crate::macrostep_entries::{Entries, Touched};
use crate::microstep_bounds::MicrostepBounds;
use crate::model::{
    Action, BlockRole, ContentSite, DoneDataContent, Invoke, Param, SCXMLModel, Transition,
};

/// How far a macrostep reaches: its length and the events of its internal
/// queue.
type Reach = (MacrostepLength, InternalEvents);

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
    /// The most the microstep that starts a macrostep costs, with the
    /// selection of the eventless transitions that ends the macrostep: the
    /// largest of the one an external event starts, the start of the machine,
    /// and one an event a delayed `<send>` puts on the internal queue starts.
    pub first: Term,
    /// The most the microsteps after the first cost between them for what one
    /// macrostep runs at most once after its first microstep: the blocks of each
    /// state that does not come back ([`Entries`]).
    pub once: Term,
    /// The most each microstep after the first costs besides [`Self::once`]: an
    /// eventless one, or one an event the internal queue holds starts, with the
    /// selections before it.
    pub later: Term,
    /// How many microsteps a macrostep takes at most, or why that has no
    /// bound.
    pub length: Result<MacrostepLength, String>,
    /// Whether the limits of the build are all that leaves it with no bound
    /// ([`MacrostepLength::past_by_limits`]): at lower ones it has one.
    pub past_by_limits: bool,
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
        let Lowered {
            length,
            past_by_limits,
            pending,
        } = lowered(model);
        let imports = imports_cost(&model.forge_imports, base_dir);
        let mut walk = Walk {
            content: ContentCost::of(&imports),
            pending,
            link_capacities: model.link_kinds.iter().map(|kind| kind.capacity).collect(),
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

        walk.content
            .declare(SYSTEM_VARIABLE, platform(model, &imports));

        let received = model.received_events();
        let mut blocks = Blocks::default();
        let mut charged = Vec::new();
        let mut transitions = Vec::new();
        for block in model.content_blocks() {
            let Some(transition) = block.transition() else {
                blocks.add(block.state, block.site, &walk.block(block.actions()));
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
            // The transition of an <initial> or a <history>'s default runs
            // where its state is entered, as an entry block does, and no
            // selection reads it.
            let ContentSite::Transition(index) = block.site else {
                blocks.add(block.state, block.site, &content);
                continue;
            };
            transitions.push(TransitionCost {
                state: block.state.to_string(),
                event: transition.event.clone(),
                index,
                term: test.plus(&content),
            });
            charged.push(Charged {
                state: block.state,
                transition,
                test,
                content,
            });
        }
        // The data the machine starts with, each `<data>` stored once; a
        // state's own, under late binding, where the state is first entered,
        // which the blocks of its entry stand for.
        let late = model.binding.trim() == "late";
        let mut data = Term::zero();
        for variable in &model.variables {
            data = data.plus(&walk.initial(&variable.id, &variable.expr));
        }
        for (id, state) in &model.states {
            for variable in &state.datamodel {
                let initial = walk.initial(&variable.id, &variable.expr);
                if late {
                    blocks.enter(id, &initial);
                } else {
                    data = data.plus(&initial);
                }
            }
        }
        let mut finalize = Term::zero();
        let mut forwards = Term::zero();
        for (id, state) in &model.states {
            if let Some(done) = &state.donedata {
                let content = match &done.content {
                    DoneDataContent::Expression(expr) => walk.content.given(expr),
                    DoneDataContent::None | DoneDataContent::InlineText(_) => Term::zero(),
                };
                let said = done.params.iter().fold(content, |sum, param| {
                    sum.plus(&walk.carried(
                        param.expr.as_deref().unwrap_or_default(),
                        param.location.as_deref().unwrap_or_default(),
                    ))
                });
                blocks.enter(id, &said);
            }
            for invoke in &state.invokes {
                let start = Atom::unbounded(&format!("the start of an <invoke> of `{id}`"));
                blocks.enter(id, &Term::atom(start));
                // An external event runs the <finalize> of the one invocation
                // it came from, and is forwarded to each that asks for it.
                if let Invoke::Scxml(info) = invoke {
                    finalize = finalize.max(&walk.block(&info.finalize_actions));
                }
                if invoke.autoforward() {
                    forwards = forwards.plus(&Term::atom(Atom::unbounded(&format!(
                        "the forward of an external event to an <invoke> of `{id}`"
                    ))));
                }
            }
        }
        let bounds = MicrostepBounds::of(model);
        let events = length.as_ref().ok().map(|(_, events)| events);
        let later: Vec<(&str, &Transition)> = charged
            .iter()
            .filter(|charged| is_later(charged.transition, events))
            .map(|charged| (charged.state, charged.transition))
            .collect();
        let microstep = Microstep {
            blocks,
            entries: Entries::of(model, &later),
            enabled: Term::constant(bounds.enabled as u128),
            configuration: Term::constant(bounds.configuration as u128),
            charged: &charged,
        };
        let once = microstep.once(events);
        let later = microstep.later(events);
        let first = microstep
            .external(&finalize.plus(&forwards))
            .max(&microstep.start(&data))
            .max(&microstep.delayed(events));
        Self {
            first,
            once,
            later,
            length: length.map(|(length, _)| length),
            past_by_limits,
            transitions,
        }
    }

    /// The most a macrostep costs, `first + once + (L - 1) x later`, the first
    /// alone where it takes one microstep: `None` where its microsteps have no
    /// bound.
    pub fn term(&self) -> Option<Term> {
        let after = self.length.as_ref().ok()?.microsteps().saturating_sub(1);
        if after == 0 {
            return Some(self.first.clone());
        }
        let each = Term::constant(after).times(&self.later);
        Some(self.first.plus(&self.once).plus(&each))
    }

    /// How the cost of a macrostep is made, as a refusal of it says it: the
    /// microstep that starts it, what runs once after it where there is any, and
    /// each one after it, each at most what it costs. Empty where a macrostep has no length.
    pub fn parts(&self) -> String {
        let Ok(length) = &self.length else {
            return String::new();
        };
        let after = length.microsteps().saturating_sub(1);
        if after == 0 {
            return format!(" (one microstep, {})", at_most(&self.first));
        }
        let once = if self.once == Term::zero() {
            String::new()
        } else {
            format!(", what runs once after it {}", at_most(&self.once))
        };
        format!(
            " (the microstep that starts it {}{once}, and each of the {after} after it {})",
            at_most(&self.first),
            at_most(&self.later)
        )
    }

    /// Whether a budget `model` declares over a macrostep of no length waits for
    /// a build of lower limits: it is a term of limits, the limits are all that
    /// leaves the macrostep with no length, and each microstep has a cost, so the
    /// budget binds every build whose queue the count fits
    /// (docs/adr/0169, D2 item 5, as amended 2026-12-31).
    pub fn judged_at_lower_limits(&self, model: &SCXMLModel) -> bool {
        self.past_by_limits
            && model
                .budget
                .as_ref()
                .is_some_and(|budget| budget.term.is_some())
            && [&self.first, &self.once, &self.later]
                .iter()
                .all(|microstep| microstep.at_build().is_some())
    }

    /// The refusal of a macrostep of `model` past the budget its document
    /// declares, or the default of a macrostep, unless a `cost` exemption of
    /// its root waives it, or past the budget of a reaction its deployment
    /// declares, which no exemption of the document waives; and of a budget its
    /// document declares over a cost with no value at the build, which that
    /// budget would not bind ([`unbounded_under_budget`]), but for one a build of
    /// lower limits is held to ([`Self::judged_at_lower_limits`]). `None` where it holds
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
            None if self.judged_at_lower_limits(model) => None,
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
        let parts = self.parts();
        if let Err(refused) = held(&subject, term.as_ref(), &parts, own, exempt) {
            return Some(*refused);
        }
        let term = term?;
        model
            .reaction_budget
            .and_then(|ticks| over_budget(&subject, &term, &parts, Budget::Reaction(ticks)))
    }
}

/// `term` as a part of a refusal says it: `at most 4103`, or
/// `at most `2*|frame| + 3` = 35` where it reads a bound, or with no value.
fn at_most(term: &Term) -> String {
    match term.at_build() {
        Some(value) if term.atoms().is_empty() => format!("at most {value}"),
        Some(value) => format!("at most `{term}` = {value}"),
        None => format!("at most `{term}`"),
    }
}

/// A transition, with what its test and its content cost.
struct Charged<'m> {
    /// The state it is written in.
    state: &'m str,
    transition: &'m Transition,
    test: Term,
    content: Term,
}

/// What the blocks of content a microstep runs besides the content of its
/// transitions cost, by the state whose entry or exit runs them.
#[derive(Default)]
struct Blocks<'m> {
    /// Each `<onentry>` of a state, the transition of its `<initial>`, its data
    /// under late binding, its `<donedata>` and the start of its invocations.
    entry: BTreeMap<&'m str, Term>,
    /// Each `<onexit>` of a state.
    exit: BTreeMap<&'m str, Term>,
    /// The default transition of each `<history>`, which every microstep is
    /// charged: a transition to one can run it with its parent not entered.
    histories: Term,
}

impl<'m> Blocks<'m> {
    /// Adds what the block of `state` at `site` costs, `cost`.
    fn add(&mut self, state: &'m str, site: ContentSite<'_>, cost: &Term) {
        match site {
            ContentSite::Entry(_) | ContentSite::Initial => self.enter(state, cost),
            ContentSite::Exit(_) => add_to(&mut self.exit, state, cost),
            ContentSite::HistoryDefault(_) => self.histories = self.histories.plus(cost),
            // Its content is charged to the microstep that takes it.
            ContentSite::Transition(_) => {}
        }
    }

    /// Adds `cost` to what an entry of `state` costs.
    fn enter(&mut self, state: &'m str, cost: &Term) {
        add_to(&mut self.entry, state, cost);
    }

    /// What the blocks of the states `touched` holds that `counted` admits cost,
    /// each once.
    fn of(&self, touched: &Touched<'_>, counted: impl Fn(&str) -> bool) -> Term {
        let entered = touched.entered.iter().map(|state| (state, &self.entry));
        let exited = touched.exited.iter().map(|state| (state, &self.exit));
        entered
            .chain(exited)
            .filter(|(state, _)| counted(state))
            .filter_map(|(state, held)| held.get(state))
            .fold(Term::zero(), |sum, cost| sum.plus(cost))
    }
}

/// Adds `cost` to what `held` holds for `state`.
fn add_to<'m>(held: &mut BTreeMap<&'m str, Term>, state: &'m str, cost: &Term) {
    let sum = held.entry(state).or_insert_with(Term::zero);
    *sum = sum.plus(cost);
}

/// What a microstep of one machine is made of: the blocks of the states it
/// enters and exits, which of them one macrostep enters again, the most
/// transitions one selection enables, the most states a configuration holds and
/// each transition, from which each microstep Appendix D's main event loop runs
/// is costed by the transitions it reads.
struct Microstep<'c, 'm> {
    blocks: Blocks<'m>,
    entries: Entries<'m>,
    enabled: Term,
    configuration: Term,
    charged: &'c [Charged<'m>],
}

impl<'m> Microstep<'_, 'm> {
    /// A selection of the transitions `reads` admits: each of their tests at
    /// most once for each state of the configuration.
    fn selection(&self, reads: impl Fn(&Transition) -> bool) -> Term {
        let tests = self
            .reading(reads)
            .fold(Term::zero(), |sum, charged| sum.plus(&charged.test));
        self.configuration.times(&tests)
    }

    /// The transitions `reads` admits.
    fn reading<'s>(
        &'s self,
        reads: impl Fn(&Transition) -> bool + 's,
    ) -> impl Iterator<Item = &'s Charged<'m>> + 's {
        self.charged.iter().filter(move |c| reads(c.transition))
    }

    /// The microstep the transitions `reads` admits take: their selection, the
    /// blocks of the states they enter and exit, and the most one of their
    /// contents costs for each transition the microstep enables. With
    /// `besides_once` it leaves out what [`Self::once`] counts.
    fn taking(&self, reads: impl Fn(&Transition) -> bool, besides_once: bool) -> Term {
        let touched = self
            .entries
            .touched(self.reading(&reads).map(|c| (c.state, c.transition)));
        let blocks = self.blocks.of(&touched, |state| {
            !besides_once || self.entries.comes_back(state)
        });
        let most = self
            .reading(&reads)
            .fold(Term::zero(), |most, charged| most.max(&charged.content));
        self.selection(&reads)
            .plus(&self.blocks.histories)
            .plus(&blocks)
            .plus(&self.enabled.times(&most))
    }

    /// The selection of the eventless transitions, which runs before each
    /// microstep after the first and once more to end the macrostep.
    fn eventless_selection(&self) -> Term {
        self.selection(eventless)
    }

    /// What the microsteps after the first run at most once between them: the
    /// blocks of each state they can enter or exit that does not come back.
    fn once(&self, events: Option<&InternalEvents>) -> Term {
        let later = |transition: &Transition| is_later(transition, events);
        let touched = self
            .entries
            .touched(self.reading(later).map(|c| (c.state, c.transition)));
        self.blocks
            .of(&touched, |state| !self.entries.comes_back(state))
    }

    /// What each microstep after the first costs at most besides
    /// [`Self::once`]: an eventless one, or the microstep of an event `events`
    /// says the internal queue can hold, after the selection of the eventless
    /// transitions that found none. Where the events are not known, the
    /// microstep of any event.
    fn later(&self, events: Option<&InternalEvents>) -> Term {
        let eventless = self.taking(eventless, true);
        match events {
            Some(events) => events.held.iter().fold(eventless, |most, event| {
                most.max(&self.internal(|t| takes(t, event), true))
            }),
            None => eventless.max(&self.internal(evented, true)),
        }
    }

    /// The microstep an event of the internal queue starts, `reads` the
    /// transitions that take it: the selection of the eventless transitions
    /// that found none, and the microstep the event's transitions take
    /// ([`Self::taking`]).
    fn internal(&self, reads: impl Fn(&Transition) -> bool, besides_once: bool) -> Term {
        self.eventless_selection()
            .plus(&self.taking(reads, besides_once))
    }

    /// The first microstep of a macrostep an external event starts:
    /// `finalize`, the `<finalize>` it runs and its forward to the invocations
    /// that ask for it, the microstep of every transition that takes an event,
    /// and the selection of the eventless transitions that ends the
    /// macrostep.
    fn external(&self, finalize: &Term) -> Term {
        finalize
            .plus(&self.taking(evented, false))
            .plus(&self.eventless_selection())
    }

    /// The start of the machine: `data`, its data stored, the blocks of the
    /// first configuration's entry, and the selection of the eventless
    /// transitions that ends the macrostep.
    fn start(&self, data: &Term) -> Term {
        data.plus(&self.blocks.histories)
            .plus(&self.blocks.of(&self.entries.started(), |_| true))
            .plus(&self.eventless_selection())
    }

    /// The first microstep of a macrostep an event a delayed `<send>` puts on
    /// the internal queue starts, and the selection that ends the macrostep:
    /// that selection alone where no such `<send>` is known, and the
    /// microstep of any event where one computes its event's name or the
    /// events are not known.
    fn delayed(&self, events: Option<&InternalEvents>) -> Term {
        let starts = match events {
            Some(events) if !events.delayed_computed => {
                events.delayed.iter().fold(Term::zero(), |most, event| {
                    most.max(&self.internal(|t| takes(t, event), false))
                })
            }
            _ => self.internal(evented, false),
        };
        starts.plus(&self.eventless_selection())
    }
}

/// Whether `transition` is eventless.
fn eventless(transition: &Transition) -> bool {
    transition.event.is_empty()
}

/// Whether `transition` takes an event: any event, an external one among
/// them.
fn evented(transition: &Transition) -> bool {
    !transition.event.is_empty()
}

/// Whether a microstep after the first can take `transition`: an eventless one,
/// or one that takes an event `events` says the internal queue can hold, any
/// event where the events are not known.
fn is_later(transition: &Transition, events: Option<&InternalEvents>) -> bool {
    eventless(transition)
        || events.is_none_or(|events| events.held.iter().any(|event| takes(transition, event)))
}

/// What the cost of a macrostep reads of the model as the static lowering
/// leaves it.
struct Lowered {
    /// The most microsteps a macrostep takes, with the events its internal queue
    /// can hold, or why there is no most.
    length: Result<Reach, String>,
    /// [`MacrostepLength::past_by_limits`].
    past_by_limits: bool,
    /// The delayed sends pending at once.
    pending: Term,
}

/// [`Lowered`] of `model`, read from the model as the static lowering leaves it
/// ([`as_lowered`]), so the verdict is alike on every lane.
fn lowered(model: &SCXMLModel) -> Lowered {
    match as_lowered(model) {
        Ok(lowered) => {
            let length = MacrostepLength::with_events(&lowered);
            Lowered {
                past_by_limits: length.is_err() && MacrostepLength::past_by_limits(&lowered),
                length,
                pending: pending_sends(&lowered),
            }
        }
        Err(refused) => Lowered {
            length: Err(format!(
                "the static lowering refuses the document ({refused}), so which of its \
                 statements can fail is not known"
            )),
            past_by_limits: false,
            pending: Term::atom(Atom::unbounded(PENDING)),
        },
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

/// What the platform holds under `_x` for `model`: the instant of the turn and
/// the position the session took in, a number each, and the person an event was
/// said for and one quoted, each the record the document declares to read a
/// person as, which may be absent. A bound of the build, `_x.limits.<name>`, is
/// read where any expression reads it ([`ContentCost::shape`]).
fn platform(model: &SCXMLModel, imports: &[(String, ImportCost)]) -> Shape {
    let person = model
        .principal
        .as_deref()
        .and_then(|alias| record_of(imports, alias))
        .map_or(Shape::Unknown, |fields| {
            Shape::Optional(Box::new(Shape::Record(fields)))
        });
    let held = [
        (TURN_INSTANT, Shape::Scalar),
        (SESSION_POSITION, Shape::Scalar),
        (PRINCIPAL, person.clone()),
        (QUOTED, person),
    ];
    Shape::Record(
        held.into_iter()
            .filter_map(|(path, shape)| {
                let (root, name) = path.split_once('.')?;
                (root == SYSTEM_VARIABLE).then(|| (name.to_string(), shape))
            })
            .collect(),
    )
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
    /// The entries of the table of each link the document imports, by its
    /// position, which a close of every instance of one walks.
    link_capacities: Vec<u32>,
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

    /// What storing the first value of the variable `id` costs: its store and
    /// `expr`, where one is written, or the tick of its default.
    fn initial(&self, id: &str, expr: &str) -> Term {
        if expr.trim().is_empty() {
            Term::constant(1)
        } else {
            self.content.store(id).plus(&self.content.expr(expr))
        }
    }

    /// What a `<param>` costs: its expression, or the read of its location. What
    /// takes the value reads it where it stands.
    fn param(&self, param: &Param) -> Term {
        if param.expr.trim().is_empty() {
            Term::constant(1)
        } else {
            self.content.expr(&param.expr)
        }
    }

    /// What a value an event carries costs, from the expression or the location
    /// that says it: its reading, and each cell of it, since the event holds a copy
    /// (docs/adr/0223, D5, as amended 2026-12-31).
    fn carried(&self, expr: &str, location: &str) -> Term {
        if expr.trim().is_empty() {
            Term::constant(1).plus(&copied(&self.content.shape(location)))
        } else {
            self.content.given(expr)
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
                let mut most: Option<Term> = None;
                for block in action.nested_blocks() {
                    match block.role {
                        BlockRole::Body => continue,
                        BlockRole::ElseIf => {
                            let cond = block.cond.unwrap_or_default();
                            tests = tests.plus(&self.content.expr(cond));
                        }
                        BlockRole::Then | BlockRole::Else => {}
                    }
                    let cost = self.block(block.actions);
                    most = Some(match most {
                        Some(most) => most.max(&cost),
                        None => cost,
                    });
                }
                tests.plus(&most.unwrap_or_default())
            }
            "foreach" => {
                let (rounds, item, key) = self.content.walked(&action.array);
                let own = one.plus(&self.content.expr(&action.array)).plus(&rounds);
                // A loop walks the list or the map as it was when the loop
                // began: a body that writes it leaves a copy of it to walk
                // (docs/adr/0108, D6 item 3).
                let own = if walks_a_copy(&action.actions, &action.array) {
                    own.plus(&copied(&self.content.shape(&action.array)))
                } else {
                    own
                };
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
            "sce_append" => contract(Operation::Append, &cells(&self.content.shape(&action.expr)))
                .plus(&self.content.expr(&action.expr)),
            "sce_clear" => match self.content.shape(&action.location) {
                Shape::Seq { len, .. } | Shape::Keyed { len, .. } => {
                    contract(Operation::KeyedClear, &len)
                }
                _ => one,
            },
            "sce_put" => self
                .content
                .put(&action.location, !action.expr.trim().is_empty())
                .plus(&self.content.expr(&action.key))
                .plus(&self.written(&action.expr)),
            "sce_remove" => self
                .content
                .remove(&action.location)
                .plus(&self.content.expr(&action.key)),
            "sce_call" => {
                let stored = if action.location.trim().is_empty() {
                    Term::zero()
                } else {
                    self.content.store(&action.location)
                };
                self.content.expr(&action.expr).plus(&stored)
            }
            // The text is read once, and what it says replaces the location or
            // why it says nothing the refusal; a bound for both stores is one for
            // either.
            "sce_lift" => {
                let units = length(&self.content.shape(&action.lift_text))
                    .cloned()
                    .unwrap_or_else(|| Term::atom(Atom::unbounded(action.lift_text.trim())));
                contract(Operation::Lift, &units)
                    .plus(&self.content.expr(&action.lift_text))
                    .plus(&self.content.store(&action.location))
                    .plus(&self.content.store(&action.lift_refusal))
            }
            "native_action" => action.params.iter().fold(
                contract(Operation::HostAction, &Term::zero()),
                |sum, param| sum.plus(&self.param(param)),
            ),
            "sce_handle_end" => contract(Operation::HostAction, &Term::zero()),
            // docs/adr/0111, D3, as amended 2026-12-14: a close of a link tells
            // the link's dialer of each instance it asks, as a host action: one,
            // or each entry of the link's table for a close of every instance.
            "sce_link_close" => {
                let every = action.location.trim().is_empty();
                let entries = action
                    .link_close
                    .and_then(|kind| self.link_capacities.get(kind))
                    .filter(|_| every)
                    .map_or(Term::zero(), |capacity| {
                        Term::constant(u128::from(*capacity))
                    });
                contract(Operation::HostAction, &entries)
            }
            other => Term::atom(Atom::unbounded(&format!("the work of a {other} statement"))),
        }
    }

    /// What a `<send>` costs: its contract over the delayed sends pending, each
    /// expression it reads, the store of its id and each value its event carries, a
    /// `<param>`'s, a name's of its namelist and its `<content>`'s, copied into it
    /// ([`Self::carried`]). The texts that say where the event goes, what it is
    /// called and when it comes due are read, and what the platform keeps of them is
    /// the platform's.
    fn send(&self, action: &Action) -> Term {
        let read = [
            &action.eventexpr,
            &action.targetexpr,
            &action.typeexpr,
            &action.delayexpr,
            &action.answers,
            &action.observed_origin,
            &action.observed_version,
        ]
        .into_iter()
        .fold(Term::zero(), |sum, text| sum.plus(&self.written(text)));
        let params = action.params.iter().fold(Term::zero(), |sum, param| {
            sum.plus(&self.carried(&param.expr, &param.location))
        });
        let names = action
            .namelist
            .split_whitespace()
            .fold(Term::zero(), |sum, name| sum.plus(&self.carried("", name)));
        let content = if action.contentexpr.trim().is_empty() {
            Term::zero()
        } else {
            self.content.given(&action.contentexpr)
        };
        let id = if action.idlocation.trim().is_empty() {
            Term::zero()
        } else {
            Term::constant(1)
        };
        contract(Operation::Send, &self.pending)
            .plus(&read)
            .plus(&params)
            .plus(&names)
            .plus(&content)
            .plus(&id)
    }
}
