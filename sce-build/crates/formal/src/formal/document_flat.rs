// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A document's flat module (docs/adr/0156, D17): Appendix D evaluated over
//! the document's tables ahead of the checker, the module Apalache reads.
//!
//! AppendixD.tla is the one reference semantics, the recommendation's text
//! over tables a document gives. Read over tables Apalache cannot see as
//! literals, every fold of it unrolls to its capacity and every set under a
//! condition merges both branches, so a step of a document of sixteen states
//! does not finish its translation. This module is that text specialized to
//! one document: the first Futamura projection, a partial evaluation of the
//! interpreter over its static input (Futamura, "Partial evaluation of
//! computation process", 1971; Jones, Gomard and Sestoft, "Partial
//! Evaluation and Automatic Program Generation", 1993). What the tables fix
//! is computed here: the ancestors of each state, the rows each atomic state
//! may select and in which order, the events each row matches, the domain of
//! each row under each history value it may read, which states each row may
//! exit and enter, the default entries, and the document order. What stays
//! for the checker is what reads the state: the configuration as the record
//! `active` of one flag a state, each history's value as one too
//! (`recorded`), the datamodel, the queues, each a record of slots, and the
//! document's conditions and blocks. Every step is a fixed chain of
//! definitions, one a state or a slot, with no fold, no sequence a filter
//! derives, no set built under a condition, no row read through a symbolic
//! index and no field of a record read by a name the state computes.
//!
//! A field of the configuration is named by its state's id
//! (`document_model::state_field`). A queue holds its events in slots
//! `s1`, `s2`, and so on, with the count it holds (`len`) and whether a
//! step ever put more on it than its capacity (`over`): past its capacity
//! the queue is no longer Appendix D's, so the module's `NoOverflow` is a
//! violation there, never an event dropped. A queue has as many slots as the
//! document's capacity of it, or fewer where the document's runs are judged
//! at a cutoff below it (`document_model::Slots`); the capacity itself is a
//! constant each run gives, at most the slots: a run at a capacity that
//! reaches every state with `NoOverflow` holding has the behaviours of every
//! larger capacity, since none of its steps passes the smaller.
//!
//! The specializer is not trusted: the document's own module extends this
//! one, instantiates AppendixD.tla over the same tables, and TLC checks at
//! every reachable state that each step of this module is the reference's,
//! lifted through the refinement mapping from a record to its set and from a
//! record of slots to its sequence (translation validation: Pnueli, Siegel
//! and Singerman, "Translation validation", TACAS 1998). A fault here is a
//! red run of that document, never a step taken on trust.
//!
//! Each operator is the one of AppendixD.tla of the same name. The
//! definitions of one operator's `LET` share a prefix of its own, since the
//! specification Apalache flattens holds no two of one name.

use std::collections::{BTreeMap, BTreeSet};

use super::document_index::Doc;
use super::document_model::{
    done_event, event_tag, event_tokens, state_field, tla_string, wrapped, Capacities, ModelTables,
    QueueBound, TlaForm, CUT_TO_TLC, DEPLOYED_QUEUE_CAPACITY, DOCUMENT_PREFIX, EXTENDED, PARTS,
    SEAMS_KEEP_CONTRACTS, VALUE_PARTS,
};
use super::houdini::Houdini;
use super::seam_model::{BYTE_VALUES, INT_VALUES, MAX_BYTES_LENGTH};
use super::theorems::{Action, Param};
use super::tla_lex::{self, Token};

/// The flat module's variable that holds the configuration, as the record of
/// one flag a state a configuration may hold: what a state of a document's
/// module holds where AppendixD.tla's `configuration` stands.
pub(super) const ACTIVE: &str = "active";

/// The flat module's variable that holds each history's value, as a record
/// of one such record a history.
pub(super) const RECORDED: &str = "recorded";

/// Each queue variable of AppendixD.tla the flat module holds as a record of
/// slots, with the definition that reads the sequence its slots hold.
pub(super) const QUEUES: [(&str, &str); 3] = [
    ("internalQueue", "QueueSeq"),
    ("externalQueue", "QueueSeq"),
    ("delayed", "DelayedSeq"),
];

/// The invariant of the flat module that no queue was ever given more events
/// than its capacity: every run that checks the module checks it, so a queue
/// that would pass its capacity is a violation, never an event dropped.
pub(crate) const NO_OVERFLOW: &str = "NoOverflow";

/// The constant of the flat module a run gives the capacity of the external
/// queue in, which the internal queue takes too: at most the slots the module
/// holds the queue in.
pub(crate) const QUEUE_CAPACITY: &str = "QueueCapacity";

/// The constant a run gives the capacity of the delayed sends in.
pub(crate) const DELAYED_CAPACITY: &str = "DelayedCapacity";

/// The parts of the flat module's `VariablesTyped`, in its order: one a
/// variable, and one a sequence of what a step tells, each a definition of
/// its own, so Houdini may drop one alone (docs/adr/0156, D9).
pub(crate) const TYPED_PARTS: [&str; 17] = [
    "TypedActive",
    "TypedRecorded",
    "TypedData",
    "TypedInternalQueue",
    "TypedExternalQueue",
    "TypedDelayed",
    "TypedCurrentEvent",
    "TypedPhase",
    "TypedExited",
    "TypedFired",
    "TypedEntered",
    "TypedCalled",
    "TypedArrived",
    "TypedOutcome",
    "TypedInvoking",
    "TypedServices",
    "TypedAwaited",
];

/// The bounds of the flat module's `TypeOK`, and that no queue was ever given
/// more events than its capacity.
const BOUNDS: [&str; 3] = ["QueueBound", "DelayedBound", NO_OVERFLOW];

/// That no state is active before the start or after the stop: AppendixD.tla's
/// `Unstarted` holds none, and its `StopResult` leaves none. It is the one
/// candidate that ties the configuration to the phase, and `OneChildOfScxml`
/// stays inductive across `Start` only beside it: from a state of the phase
/// `start` that held a state, `Start` would enter the initial one beside it.
const INACTIVE_BEFORE_AND_AFTER: &str = "InactiveBeforeAndAfter";

/// The parts of the flat module's `LegalConfiguration`.
const CONFIGURATION_PARTS: [&str; 5] = [
    "OneChildOfScxml",
    "OneChildOfCompound",
    "EveryChildOfParallel",
    "AncestorsClosed",
    "NoPseudoState",
];

/// The orders of what a step tells, AppendixD.tla's `ChildrenExitFirst` and
/// `ParentsEnterFirst`.
const ORDER_PROPERTIES: [&str; 2] = ["ChildrenExitFirst", "ParentsEnterFirst"];

/// The flat module's invariant of the W3C corpus's verdict, written where the
/// module is asked for it.
const VERDICT: &str = "NeverFails";

/// Each action of the flat module's `Next`, in its order, with the sets
/// `Next` quantifies its parameters over: one obligation each of a round of
/// Houdini (docs/adr/0156, D9).
pub(crate) const NEXT_ACTIONS: [(&str, &[(&str, &str)]); 8] = [
    ("Start", &[]),
    ("Macrostep", &[]),
    ("External", &[]),
    ("Stop", &[]),
    ("Call", &[]),
    ("Due", &[("i", "1..DelayedCapacity")]),
    ("Arrive", &[("e", "Outside")]),
    ("Complete", &[("i", WAITING_CALLS_RANGE)]),
];

/// The places of the completions held a step of the environment may take
/// (`Complete`): one for each call of the document that waits, the most
/// held at once, since the exit of a state drops the completion of its call
/// before the state is entered and calls again (docs/adr/0243, D1).
const WAITING_CALLS_RANGE: &str = "1..WaitingCalls";

/// The candidate invariants of a document's flat module Houdini judges
/// (docs/adr/0156, D9): each part of the types, each bound, that no state is
/// active before the start or after the stop, each part of
/// `LegalConfiguration`, the orders of what a step tells, and the verdict
/// where the module is written with it.
fn candidates(w3c_verdict: bool) -> Vec<String> {
    TYPED_PARTS
        .iter()
        .chain(&BOUNDS)
        .chain(std::iter::once(&INACTIVE_BEFORE_AND_AFTER))
        .chain(&CONFIGURATION_PARTS)
        .chain(&ORDER_PROPERTIES)
        .chain(w3c_verdict.then_some(&VERDICT))
        .map(|name| (*name).to_string())
        .collect()
}

/// The candidates a holding run of a document's model checks by name, each
/// told as holding for every length where it stays in the subset: the
/// bounds, the orders and the verdict.
fn properties(w3c_verdict: bool) -> Vec<String> {
    BOUNDS
        .iter()
        .chain(&ORDER_PROPERTIES)
        .chain(w3c_verdict.then_some(&VERDICT))
        .map(|name| (*name).to_string())
        .collect()
}

/// The Houdini entry of the flat module `flat_module` of the document whose
/// tables are `tables`, at the configuration of its name, as `sce-codegen
/// model --houdini` prints it: what the manifest declares before `formal
/// models --record` writes the subset, and before a run with a candidate
/// taken out is named.
pub(super) fn houdini_entry(flat_module: &str, tables: &ModelTables, w3c_verdict: bool) -> Houdini {
    let actions = NEXT_ACTIONS
        .iter()
        .map(|(name, params)| Action {
            name: (*name).to_string(),
            params: params
                .iter()
                .map(|(param, set)| Param {
                    name: (*param).to_string(),
                    set: (*set).to_string(),
                })
                .collect(),
        })
        .collect();
    Houdini {
        module: Some(flat_module.to_string()),
        config: format!("{flat_module}.cfg"),
        types: None,
        gen: Some(longest(tables)),
        actions,
        candidates: candidates(w3c_verdict),
        properties: properties(w3c_verdict),
        subset: None,
        needed: Vec::new(),
        other: BTreeMap::new(),
    }
}

/// The bound the Houdini entry of a document's flat module gives (`gen`):
/// each variable starts a step of Houdini (docs/adr/0156, D9) from any value
/// of its type whose sequences and sets are no longer than this, the longest
/// text, byte string, list, map or set a value of the data, of an event's
/// data, its fields or its one value, or of a call's arguments may hold, and
/// the states that invoke, at least 1. It narrows nothing the types do not: a
/// value past it is one the type invariant's parts exclude, and a step reads
/// no sequence of told, which it writes anew.
fn longest(tables: &ModelTables) -> u64 {
    let sequence = tables
        .typed
        .iter()
        .flatten()
        .chain(tables.payloads.values().flatten())
        .chain(tables.call_arguments.values().flatten().flatten())
        .map(|(_, held)| held.longest_sequence())
        .chain(
            tables
                .one_values
                .values()
                .map(|held| held.longest_sequence()),
        )
        .max()
        .unwrap_or(0);
    let invoking = tables
        .order
        .iter()
        .filter(|state| tables.invokes(state))
        .count();
    u64::from(sequence)
        .max(u64::try_from(invoking).unwrap_or(u64::MAX))
        .max(1)
}

/// The type of a send pending, a slot of the delayed sends (Effects.tla's
/// `$pending`): its event, its id or none, and its mark.
const PENDING: &str = "$pending";

/// The lines of a configuration's CONSTANTS that run a document's flat module
/// at `capacities`, each queue's capacity its slots.
pub(crate) fn capacity_constants(capacities: Capacities) -> String {
    format!(
        "    {QUEUE_CAPACITY} = {}\n    {DELAYED_CAPACITY} = {}\n",
        capacities.events.slots, capacities.delayed.slots
    )
}

/// The CONSTANTS of the run that discharges an inductive obligation of a
/// document's flat module at the build's limits (docs/adr/0169, D2, "the
/// generic obligations are inductive"), which the obligation's key reads:
/// the `<scxml>` element, every part of the semantics and of the value
/// modules in, as the recommendation's semantics is, the queues' capacities,
/// and the seams' contracts kept where the document calls a seam. `Outside`
/// is given beside them, by the module that states the events of the limits
/// (`super::outside::stage`).
///
/// Events arrive whenever they come (`ArriveSettled` false), which admits
/// every step of `Arrive` the settled arrival admits and more. `MaxOutside`
/// is 1: the one-step check starts from every state of the type, the count
/// of arrivals among them, and the model reads the count only to admit a
/// step of `Arrive` (`arrived < MaxOutside`) and to count it, so every
/// arrival is checked as a step from a state that has had none, with every
/// other variable free.
///
/// None, and why, where a seam the document calls explores integers or byte
/// strings: the values it explores are no limit of the build, and no key
/// reads them.
pub(crate) fn obligation_constants(tables: &ModelTables) -> Result<String, String> {
    let mut unstated = Vec::new();
    if tables.seam_integers {
        unstated.push(INT_VALUES);
    }
    if tables.seam_bytes {
        unstated.extend([BYTE_VALUES, MAX_BYTES_LENGTH]);
    }
    if !unstated.is_empty() {
        return Err(format!(
            "a seam the document calls explores values the build's limits do not give ({})",
            unstated.join(", ")
        ));
    }
    let mut text = String::from(
        "CONSTANTS\n    Root = \"scxml\"\n    MaxOutside = 1\n    ArriveSettled = FALSE\n",
    );
    for part in PARTS.iter().chain(VALUE_PARTS.iter()) {
        text.push_str(&format!("    {part} = TRUE\n"));
    }
    text.push_str(&format!("    {CUT_TO_TLC} = TRUE\n"));
    text.push_str(&capacity_constants(tables.capacities));
    if !tables.invokers.is_empty() {
        text.push_str(&format!("    {SEAMS_KEEP_CONTRACTS} = TRUE\n"));
    }
    Ok(text)
}

/// What a flat module is written with beside the tables.
pub(super) struct Head<'a> {
    /// The module's name.
    pub(super) module: &'a str,
    /// The module of the same document that extends this one and checks it
    /// against Appendix D.
    pub(super) machine: &'a str,
    /// The document's path, as the module names its source.
    pub(super) document: &'a str,
    /// The module of the document's assumptions of the constants a run
    /// gives, which this one extends (docs/adr/0156, D4).
    pub(super) assumptions: &'a str,
    /// The type aliases of the document's datamodel, events and calls, with
    /// the definition they annotate.
    pub(super) aliases: &'a str,
    /// The document's tables as it writes them: its states, their order,
    /// kinds and parents, its histories' types, its rows, its handlers, its
    /// datamodel when it starts, its table of event names, its event of no
    /// name, its done events, and its conditions and blocks, each of the last
    /// two over the configuration as the record the module holds.
    pub(super) tables: &'a str,
    /// Write the verdict the W3C corpus judges a test by.
    pub(super) w3c_verdict: bool,
}

/// A document's flat module and the module of its assumptions, which the
/// flat module extends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FlatModules {
    pub(super) flat: String,
    pub(super) assumptions: String,
}

/// The flat module of the document whose tables are `tables` and the module
/// of its assumptions, or why the tables are not ones Appendix D takes
/// (`TablesHold`), name a queue of no capacity, which no record of slots
/// holds, or hold a queue in no slot or in more slots than its capacity,
/// where a run would hold events the runtime refuses.
pub(super) fn write(tables: &ModelTables, head: &Head<'_>) -> Result<FlatModules, String> {
    for (queue, (has, is, its), bound) in [
        (
            "the external queue",
            ("has", "is", "its"),
            tables.capacities.events,
        ),
        (
            "the delayed sends",
            ("have", "are", "their"),
            tables.capacities.delayed,
        ),
    ] {
        if bound.most == 0 {
            return Err(format!(
                "{queue} {has} a capacity of 0, so no event is held"
            ));
        }
        if bound.slots == 0 {
            return Err(format!("{queue} {is} held in no slot, so no event is held"));
        }
        if bound.slots > bound.most {
            return Err(format!(
                "{queue} {is} held in {} slots, past {its} capacity of {}, so a run would \
                 hold events the runtime refuses",
                bound.slots, bound.most
            ));
        }
    }
    let doc = Doc::new(tables)?;
    if !doc.initial_of.contains_key(&doc.root) {
        return Err("the document has no initial transition".to_string());
    }
    for (s, id) in doc.ids.iter().enumerate() {
        if doc.is_compound(s) && !doc.initial_of.contains_key(&s) {
            return Err(format!(
                "the compound state `{id}` has no initial transition"
            ));
        }
        if doc.is_history(s) && !doc.default_of.contains_key(&s) {
            return Err(format!("the history `{id}` has no default transition"));
        }
    }
    let events = tables
        .events
        .iter()
        .filter(|name| !name.is_empty())
        .map(|name| (name.clone(), event_tokens(name)))
        .collect();
    let flat = Flat::new(&doc, events);
    Ok(FlatModules {
        flat: flat.module(head),
        assumptions: flat.assumptions(head),
    })
}

/// A condition over what a step reads, with what the tables decide folded
/// away: a constant, an atom of the state (a state active, a history
/// holding a state, a part in, a slot's pick), or a conjunction, a
/// disjunction or a negation of others.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Cond {
    Const(bool),
    Atom(String),
    Not(Box<Cond>),
    All(Vec<Cond>),
    Any(Vec<Cond>),
}

const TRUE: Cond = Cond::Const(true);
const FALSE: Cond = Cond::Const(false);

impl Cond {
    fn atom(text: impl Into<String>) -> Self {
        Cond::Atom(text.into())
    }

    fn all(parts: impl IntoIterator<Item = Cond>) -> Self {
        Self::joined(parts, true)
    }

    fn any(parts: impl IntoIterator<Item = Cond>) -> Self {
        Self::joined(parts, false)
    }

    /// The conjunction (`all`) or the disjunction of `parts`: a nested one of
    /// the same kind flattened, each part once, and a constant that decides
    /// it folded.
    fn joined(parts: impl IntoIterator<Item = Cond>, all: bool) -> Self {
        let mut kept: Vec<Cond> = Vec::new();
        for part in parts {
            match part {
                Cond::Const(value) if value == all => {}
                Cond::Const(_) => return Cond::Const(!all),
                Cond::All(inner) if all => inner.into_iter().for_each(|p| once(&mut kept, p)),
                Cond::Any(inner) if !all => inner.into_iter().for_each(|p| once(&mut kept, p)),
                other => once(&mut kept, other),
            }
        }
        match kept.len() {
            0 => Cond::Const(all),
            1 => kept.remove(0),
            _ if all => Cond::All(kept),
            _ => Cond::Any(kept),
        }
    }

    fn is_false(&self) -> bool {
        matches!(self, Cond::Const(false))
    }

    /// The condition as a TLA+ expression: an atom bare where it is one
    /// token and in parentheses otherwise.
    fn tla(&self) -> String {
        match self {
            Cond::Const(true) => "TRUE".to_string(),
            Cond::Const(false) => "FALSE".to_string(),
            Cond::Atom(text) => {
                if text
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_.\"[]".contains(c))
                {
                    text.clone()
                } else {
                    format!("({text})")
                }
            }
            Cond::Not(inner) => format!("~{}", inner.tla()),
            Cond::All(parts) => joined_text(parts, " /\\ "),
            Cond::Any(parts) => joined_text(parts, " \\/ "),
        }
    }
}

impl std::ops::Not for Cond {
    type Output = Cond;

    fn not(self) -> Cond {
        match self {
            Cond::Const(value) => Cond::Const(!value),
            Cond::Not(inner) => *inner,
            other => Cond::Not(Box::new(other)),
        }
    }
}

/// `part` added to `kept` unless it is there.
fn once(kept: &mut Vec<Cond>, part: Cond) {
    if !kept.contains(&part) {
        kept.push(part);
    }
}

fn joined_text(parts: &[Cond], junction: &str) -> String {
    let texts: Vec<String> = parts.iter().map(Cond::tla).collect();
    format!("({})", texts.join(junction))
}

/// `IF cond THEN then ELSE otherwise`, or the branch a constant condition
/// takes; a branch that is a conditional itself in parentheses.
fn choice(cond: &Cond, then: &str, otherwise: &str) -> String {
    match cond {
        Cond::Const(true) => then.to_string(),
        Cond::Const(false) => otherwise.to_string(),
        _ => format!(
            "IF {} THEN {} ELSE {}",
            cond.tla(),
            grouped(then),
            grouped(otherwise)
        ),
    }
}

fn grouped(text: &str) -> String {
    if text.starts_with("IF ") {
        format!("({text})")
    } else {
        text.to_string()
    }
}

/// The sequences of `pieces` concatenated, each where its condition holds.
fn concatenation(pieces: &[(Cond, String)]) -> String {
    let texts: Vec<String> = pieces
        .iter()
        .filter(|(cond, _)| !cond.is_false())
        .map(|(cond, sequence)| match cond {
            Cond::Const(true) => sequence.clone(),
            _ => format!("(IF {} THEN {sequence} ELSE <<>>)", cond.tla()),
        })
        .collect();
    if texts.is_empty() {
        "<<>>".to_string()
    } else {
        texts.join(" \\o ")
    }
}

/// `cond` added to what `map` holds of `key` as a disjunct.
fn or_in(map: &mut BTreeMap<usize, Cond>, key: usize, cond: Cond) {
    if cond.is_false() {
        return;
    }
    let held = map.remove(&key).unwrap_or(FALSE);
    map.insert(key, Cond::any([held, cond]));
}

/// The content of a history's default transition each written default runs
/// at its parent, added to what a microstep runs there after what is
/// already held (AppendixD.tla's `Overlay`): of one resolution the last
/// written, of several the last resolved, each where `taken` holds.
fn overlay(
    content: &mut BTreeMap<usize, Vec<(Cond, String)>>,
    taken: &Cond,
    written: &BTreeMap<usize, Vec<(Cond, Option<String>)>>,
) {
    for (&parent, writes) in written {
        for (at, (when, block)) in writes.iter().enumerate() {
            let Some(block) = block else {
                continue;
            };
            let later = writes[at + 1..].iter().map(|(after, _)| !after.clone());
            let cond = Cond::all([taken.clone(), when.clone()].into_iter().chain(later));
            if cond.is_false() {
                continue;
            }
            content
                .entry(parent)
                .or_default()
                .push((cond, block.clone()));
        }
    }
}

/// The operator a `LET` is written in: its name, which names each operator
/// a stage of the `LET` is lifted into, and its parameters, each with its
/// type.
#[derive(Debug, Clone, Copy)]
struct Owner {
    name: &'static str,
    params: &'static [(&'static str, &'static str)],
}

/// The type of a machine.
const FLAT_MACHINE: &str = "$fmachine";
/// The type of the history values.
const FLAT_HIST: &str = "$fhist";
/// The type of a condition.
const BOOLEAN: &str = "Bool";
/// The type of what a condition answers (Effects.tla's `Condition`).
const ANSWERED: &str = "{holds: Bool, raise: Seq($event), cut: Bool}";
/// The type of the answers of the calls (`InvokeAnswers`).
const FLAT_ANSWERS: &str = "Set($fanswer)";

const SELECT_EVENTLESS: Owner = Owner {
    name: "SelectEventlessTransitions",
    params: &[("m", FLAT_MACHINE)],
};
const SELECT: Owner = Owner {
    name: "SelectTransitions",
    params: &[("e", "$event"), ("m", FLAT_MACHINE)],
};
const MICROSTEP: Owner = Owner {
    name: "Microstep",
    params: &[("sel", "$fselection"), ("m", FLAT_MACHINE)],
};
const START_FROM: Owner = Owner {
    name: "StartFrom",
    params: &[("m", FLAT_MACHINE)],
};
const STOP_RESULT: Owner = Owner {
    name: "StopResult",
    params: &[],
};
const INVOKE_ANSWERS: Owner = Owner {
    name: "InvokeAnswers",
    params: &[],
};

/// One definition of a `LET`: its name, the type of its value, whether
/// that type is written for Apalache, and its text.
struct Def {
    name: String,
    ty: &'static str,
    annotated: bool,
    text: String,
}

/// The definitions of one operator's `LET`, in the order each is first
/// needed, so each reads only those before it, each with the type of its
/// value, written for Apalache where its text alone does not decide one.
///
/// A stage of a chain the `LET` builds, the machine after one state is
/// exited or entered or one row's content has run, reads the stage before
/// it more than once: as both branches of a choice, or as the base of an
/// `EXCEPT` whose `@` and nested paths read it again. tlapm expands
/// every `LET` of every definition before a back end sees an obligation,
/// those it keeps hidden too, and so writes each stage out as many times as
/// it is read, a text that grows by a factor with each stage
/// (docs/adr/0179, "What tlapm does with a chain of stages"). So a stage
/// is a top-level operator of what it reads (`Microstep_xr2(ms_ex2,
/// ms_xr1)`), and the `LET` names it applied to the stage before, once:
/// every checker reads one definition of it, and a proof opens one stage
/// at a time.
struct Lets {
    owner: Owner,
    prefix: &'static str,
    defs: Vec<Def>,
    /// The operators the stages are lifted into, each as it is printed.
    lifted: Vec<String>,
}

/// The type of a sequence of states' ids, as the record a step tells holds
/// it (`ftold`'s `exited` and `entered`). A sequence of one id, `<<"a">>`,
/// is a tuple to Apalache as much as a sequence, and a definition that is
/// one has no context that decides it, so the definition is given its type.
const STATE_SEQUENCE: &str = "Seq(Str)";

/// Whether `text` is one name and nothing else.
fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// The names `text` reads: each word that is not a field, read after a
/// `.` or written before `|->`.
fn names_read(text: &str) -> BTreeSet<String> {
    let words = tla_lex::lex(text);
    let symbol = |at: usize, of: &str| match words.get(at).map(|w| &w.token) {
        Some(Token::Symbol(s)) => s == of,
        _ => false,
    };
    words
        .iter()
        .enumerate()
        .filter_map(|(at, lexeme)| match &lexeme.token {
            Token::Word(word) => Some((at, word)),
            _ => None,
        })
        .filter(|(at, _)| {
            !at.checked_sub(1).is_some_and(|b| symbol(b, ".")) && !symbol(at + 1, "|")
        })
        .map(|(_, word)| word.clone())
        .collect()
}

impl Lets {
    fn new(owner: Owner, prefix: &'static str) -> Self {
        Self {
            owner,
            prefix,
            defs: Vec::new(),
            lifted: Vec::new(),
        }
    }

    fn push(&mut self, suffix: &str, ty: &'static str, annotated: bool, text: String) -> String {
        let name = format!("{}{suffix}", self.prefix);
        self.defs.push(Def {
            name: name.clone(),
            ty,
            annotated,
            text,
        });
        name
    }

    /// Define `text`, a value of type `ty`, under the operator's prefix
    /// and `suffix`: its name.
    fn define(&mut self, suffix: &str, ty: &'static str, text: String) -> String {
        self.push(suffix, ty, false, text)
    }

    /// Define `text` as [`Lets::define`] does, annotated with its type
    /// `ty` for Apalache.
    fn define_typed(&mut self, suffix: &str, ty: &'static str, text: String) -> String {
        self.push(suffix, ty, true, text)
    }

    /// `cond` named by a definition where it is more than a constant or an
    /// atom, and as it is otherwise.
    fn cond(&mut self, suffix: &str, cond: Cond) -> Cond {
        match cond {
            Cond::Const(_) | Cond::Atom(_) => cond,
            _ => {
                let text = cond.tla();
                Cond::Atom(self.define(suffix, BOOLEAN, text))
            }
        }
    }

    /// The stage `suffix` of a chain, a value of type `ty`: `text`, which
    /// reads the stage before it.
    fn stage(&mut self, suffix: &str, ty: &'static str, text: String) -> String {
        let within = Lets::new(self.owner, self.prefix);
        self.stage_within(suffix, ty, within, &text)
    }

    /// The stage `suffix` of a chain, a value of type `ty`: `body` under
    /// the definitions of `within`, the steps it takes from the stage
    /// before it. The stage is the operator `<owner>_<suffix>` of the
    /// parameters of the owner and the names of this `LET` it reads, in
    /// that order, and is defined here as that operator applied to them; a
    /// stage that is another's name is that name.
    fn stage_within(&mut self, suffix: &str, ty: &'static str, within: Lets, body: &str) -> String {
        if within.defs.is_empty() && is_name(body) {
            return self.define(suffix, ty, body.to_string());
        }
        let text = within.block(body);
        self.lifted.extend(within.lifted);
        let read = names_read(&text);
        let params: Vec<(String, &'static str)> = self
            .owner
            .params
            .iter()
            .filter(|(name, _)| read.contains(*name))
            .map(|&(name, ty)| (name.to_string(), ty))
            .chain(
                self.defs
                    .iter()
                    .filter(|def| read.contains(&def.name))
                    .map(|def| (def.name.clone(), def.ty)),
            )
            .collect();
        let operator = format!("{}_{suffix}", self.owner.name);
        let names: Vec<&str> = params.iter().map(|(name, _)| name.as_str()).collect();
        let types: Vec<&str> = params.iter().map(|(_, ty)| *ty).collect();
        let signature = match types.as_slice() {
            [] => ty.to_string(),
            [one] => format!("{one} => {ty}"),
            _ => format!("({}) => {ty}", types.join(", ")),
        };
        let applied = if names.is_empty() {
            operator
        } else {
            format!("{operator}({})", names.join(", "))
        };
        self.lifted.push(format!(
            "\\* The stage {}{suffix} of {}.\n\\* @type: {signature};\n{applied} ==\n{text}\n\n",
            self.prefix, self.owner.name
        ));
        self.define(suffix, ty, applied)
    }

    /// The body of an operator: the definitions in a `LET`, and `body`.
    fn block(&self, body: &str) -> String {
        if self.defs.is_empty() {
            return format!("    {body}");
        }
        let mut text = String::new();
        for (at, def) in self.defs.iter().enumerate() {
            let lead = if at == 0 { "    LET " } else { "        " };
            let (name, ty, text_of) = (&def.name, def.ty, &def.text);
            if def.annotated {
                text.push_str(&format!(
                    "{lead}\\* @type: {ty};\n        {name} == {text_of}\n"
                ));
            } else {
                text.push_str(&format!("{lead}{name} == {text_of}\n"));
            }
        }
        text.push_str(&format!("    IN  {body}"));
        text
    }

    /// The operators the stages are lifted into, each printed before the
    /// operator that reads them, and the body of that operator.
    fn finish(self, body: &str) -> (String, String) {
        (self.lifted.concat(), self.block(body))
    }
}

/// What the targets of a row stand for (AppendixD.tla's `Resolve`), under
/// the history values it reads: each state it may stand for, each state
/// between one and its history's parent, and each content a history's
/// default transition may run, by the parent it runs at, in the order
/// resolved, each with the condition it is so.
#[derive(Debug, Clone, Default)]
struct Resolved {
    states: BTreeMap<usize, Cond>,
    path: BTreeMap<usize, Cond>,
    content: BTreeMap<usize, Vec<(Cond, Option<String>)>>,
}

/// What a microstep enters (AppendixD.tla's `ComputeEntrySet`): each state
/// with the condition it is entered, each compound state with the condition
/// it is entered by default, and the content of a history's default
/// transition run at each state, the last whose condition holds.
#[derive(Debug, Clone, Default)]
struct Entry {
    enter: BTreeMap<usize, Cond>,
    default: BTreeMap<usize, Cond>,
    content: BTreeMap<usize, Vec<(Cond, String)>>,
}

/// A selection (AppendixD.tla's `Select`), of each slot, an atomic state in
/// document order: the definition of the row it finds and the rows it may
/// find, and whether the row is kept; with the errors the conditions tested
/// raise, each where it is tested, and whether one computed Beyond.
struct Selection {
    found: Vec<Option<String>>,
    rows_of: Vec<Vec<usize>>,
    kept: Vec<Cond>,
    raises: Vec<(Cond, String)>,
    cuts: Cond,
}

/// Appendix D over one document's tables.
struct Flat<'a> {
    doc: &'a Doc<'a>,
    /// Each event of the table of names but the event of no name, with the
    /// tokens of its name.
    events: Vec<(String, Vec<String>)>,
    /// The states a configuration may hold, in document order.
    states: Vec<usize>,
    /// The atomic ones: the slots of a selection.
    slots: Vec<usize>,
}

impl<'a> Flat<'a> {
    fn new(doc: &'a Doc<'a>, events: Vec<(String, Vec<String>)>) -> Self {
        let states: Vec<usize> = (0..doc.ids.len()).filter(|&s| !doc.is_history(s)).collect();
        let slots = states
            .iter()
            .copied()
            .filter(|&s| doc.is_atomic(s))
            .collect();
        Self {
            doc,
            events,
            states,
            slots,
        }
    }

    fn quoted(&self, s: usize) -> String {
        tla_string(&self.doc.ids[s])
    }

    /// The field of the configuration's record that stands for `s`.
    fn field(&self, s: usize) -> String {
        state_field(&self.doc.ids[s])
    }

    /// The name a state goes by in a definition's name.
    fn key(&self, s: usize) -> String {
        if s == self.doc.root {
            "r".to_string()
        } else {
            s.to_string()
        }
    }

    /// The state `s` is active in the machine record `machine`.
    fn conf(&self, machine: &str, s: usize) -> Cond {
        Cond::atom(format!("{machine}.conf.{}", self.field(s)))
    }

    /// The history `h` holds `s` in the history values `hist`.
    fn hist(&self, hist: &str, h: usize, s: usize) -> Cond {
        Cond::atom(format!("{hist}.{}.{}", self.field(h), self.field(s)))
    }

    /// Whether `s` invokes, a seam or a child (the table `Invokers`).
    fn invokes(&self, s: usize) -> bool {
        self.doc.tables.invokes(&self.doc.ids[s])
    }

    /// The done event of `s` (the table `Done`).
    fn done(&self, s: usize) -> String {
        self.doc
            .tables
            .carriage
            .event(&done_event(&self.doc.ids[s]))
    }

    /// The states the history `h` may hold: the children of its parent, and,
    /// of a deep one, the atomic states below its parent too.
    fn recordable(&self, h: usize) -> Vec<usize> {
        let doc = self.doc;
        let parent = doc.parent[h];
        self.states
            .iter()
            .copied()
            .filter(|&y| {
                doc.is_descendant(y, parent)
                    && (doc.parent[y] == parent || (doc.deep.contains(&h) && doc.is_atomic(y)))
            })
            .collect()
    }

    /// AppendixD.tla's `Resolve` of `targets` under the history values
    /// `hist`: as many passes over the histories as there are, each history
    /// still to resolve standing for its value where it holds one and for
    /// its default transition's targets where it holds none.
    fn resolve(&self, targets: &[usize], hist: &str) -> Resolved {
        let doc = self.doc;
        let mut todo: BTreeMap<usize, Cond> = BTreeMap::new();
        let mut resolved = Resolved::default();
        for &x in targets {
            if doc.is_history(x) {
                todo.insert(x, TRUE);
            } else {
                resolved.states.insert(x, TRUE);
            }
        }
        for _ in 0..doc.histories.len() {
            for &h in &doc.histories {
                let pending = todo.get(&h).cloned().unwrap_or(FALSE);
                if pending.is_false() {
                    continue;
                }
                let parent = doc.parent[h];
                let recordable = self.recordable(h);
                let holds = Cond::any(recordable.iter().map(|&s| self.hist(hist, h, s)));
                let full = Cond::all([pending.clone(), holds.clone()]);
                let empty = Cond::all([pending, !holds]);
                for &v in &recordable {
                    let held = Cond::all([full.clone(), self.hist(hist, h, v)]);
                    or_in(&mut resolved.states, v, held.clone());
                    for a in doc.proper_ancestors(v, parent) {
                        or_in(&mut resolved.path, a, held.clone());
                    }
                }
                let Some(&number) = doc.default_of.get(&h) else {
                    continue;
                };
                let default = doc.row(number);
                let before = todo.clone();
                let again = if default.targets.contains(&h) {
                    empty.clone()
                } else {
                    FALSE
                };
                todo.insert(h, again);
                for &x in &default.targets {
                    if doc.is_history(x) {
                        if x != h {
                            let was = before.get(&x).cloned().unwrap_or(FALSE);
                            todo.insert(x, Cond::any([was, empty.clone()]));
                        }
                    } else {
                        or_in(&mut resolved.states, x, empty.clone());
                    }
                    for a in doc.proper_ancestors(x, parent) {
                        or_in(&mut resolved.path, a, empty.clone());
                    }
                }
                resolved
                    .content
                    .entry(parent)
                    .or_default()
                    .push((empty, default.content.clone()));
            }
        }
        resolved
    }

    /// AppendixD.tla's `TransitionDomain` of the row `t` under the history
    /// values `hist`: each state it may be, with the condition it is.
    fn domain(&self, t: usize, hist: &str) -> Vec<(usize, Cond)> {
        let doc = self.doc;
        let row = doc.row(t);
        if row.targets.is_empty() {
            return Vec::new();
        }
        let resolved = self.resolve(&row.targets, hist);
        let nonempty = Cond::any(resolved.states.values().cloned());
        if nonempty.is_false() {
            return Vec::new();
        }
        if row.source == doc.root {
            return vec![(doc.root, nonempty)];
        }
        let within = |a: usize| {
            Cond::all(
                resolved
                    .states
                    .iter()
                    .filter(|(y, _)| !doc.is_descendant(**y, a))
                    .map(|(_, cond)| !cond.clone()),
            )
        };
        let mut found = Vec::new();
        let mut rest = nonempty;
        if row.internal && doc.is_compound(row.source) {
            let inside = within(row.source);
            let here = Cond::all([rest.clone(), inside.clone()]);
            if !here.is_false() {
                found.push((row.source, here));
            }
            rest = Cond::all([rest, !inside]);
        }
        for a in doc.climb(row.source, doc.none) {
            if !doc.is_compound_or_scxml(a) {
                continue;
            }
            if rest.is_false() {
                break;
            }
            let common = within(a);
            let here = Cond::all([rest.clone(), common.clone()]);
            if !here.is_false() {
                found.push((a, here));
            }
            rest = Cond::all([rest, !common]);
        }
        found
    }

    /// Some state below `d` is active in the machine `m`, defined once.
    fn below(&self, d: usize, lets: &mut Lets, cache: &mut BTreeMap<usize, Cond>) -> Cond {
        if let Some(cond) = cache.get(&d) {
            return cond.clone();
        }
        let active = Cond::any(
            self.states
                .iter()
                .filter(|&&y| self.doc.is_descendant(y, d))
                .map(|&y| self.conf("m", y)),
        );
        let cond = lets.cond(&format!("b{}", self.key(d)), active);
        cache.insert(d, cond.clone());
        cond
    }

    /// AppendixD.tla's `Conflict` of the rows two slots find, each given by
    /// the domains it may have: an active state below both.
    fn conflict(
        &self,
        first: &BTreeMap<usize, Cond>,
        second: &BTreeMap<usize, Cond>,
        lets: &mut Lets,
        cache: &mut BTreeMap<usize, Cond>,
    ) -> Cond {
        let doc = self.doc;
        let mut parts = Vec::new();
        for (&d1, b1) in first {
            for (&d2, b2) in second {
                let deeper = if d1 == d2 || doc.is_descendant(d2, d1) {
                    d2
                } else if doc.is_descendant(d1, d2) {
                    d1
                } else {
                    continue;
                };
                let overlap = self.below(deeper, lets, cache);
                parts.push(Cond::all([b1.clone(), b2.clone(), overlap]));
            }
        }
        Cond::any(parts)
    }

    /// AppendixD.tla's `Select` of the event `e`, or of none where
    /// `eventless`, in the machine `m`, each definition under `lets`'s
    /// prefix.
    fn select(&self, eventless: bool, lets: &mut Lets) -> Selection {
        let doc = self.doc;
        let tags_of = |t: usize| {
            self.events
                .iter()
                .filter(|(_, tokens)| Doc::name_match(&doc.row(t).events, tokens))
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
        };
        let usable = |t: usize| {
            let row = doc.row(t);
            if eventless {
                row.events.is_empty()
            } else {
                !row.events.is_empty() && !tags_of(t).is_empty()
            }
        };
        let candidates: Vec<Vec<usize>> = self
            .slots
            .iter()
            .map(|&a| {
                std::iter::once(a)
                    .chain(doc.climb(a, doc.none))
                    .flat_map(|s| doc.transitions_of[s].iter().copied())
                    .filter(|&t| usable(t))
                    .collect()
            })
            .collect();
        let used: BTreeSet<usize> = candidates.iter().flatten().copied().collect();
        let mut holds: BTreeMap<usize, Cond> = BTreeMap::new();
        let mut matched: BTreeMap<usize, Cond> = BTreeMap::new();
        for &t in &used {
            let held = match &doc.row(t).cond {
                Some(cond) => {
                    let name = lets.define(
                        &format!("c{t}"),
                        ANSWERED,
                        format!(
                            "{DOCUMENT_PREFIX}Guard({}, m.data, m.event, m.conf)",
                            tla_string(cond)
                        ),
                    );
                    Cond::atom(format!("{name}.holds"))
                }
                None => TRUE,
            };
            holds.insert(t, held);
            let matches = if eventless {
                TRUE
            } else {
                let tags: Vec<String> = tags_of(t)
                    .iter()
                    .map(|name| tla_string(&event_tag(name)))
                    .collect();
                Cond::atom(format!("VariantTag(e) \\in {{{}}}", tags.join(", ")))
            };
            matched.insert(t, matches);
        }

        // Each slot's first enabled row, of its state and then of its
        // ancestors (AppendixD.tla's FirstEnabled), where the state is
        // active: a condition is tested where nothing before it was enabled
        // and its row's descriptors match.
        let mut found = Vec::with_capacity(self.slots.len());
        let mut rows_of: Vec<Vec<usize>> = Vec::with_capacity(self.slots.len());
        let mut raises = Vec::new();
        let mut cuts = Vec::new();
        for (k, (&a, rows)) in self.slots.iter().zip(&candidates).enumerate() {
            let active = self.conf("m", a);
            let mut arms: Vec<(Cond, usize)> = Vec::new();
            let mut reach = TRUE;
            for &t in rows {
                let matches = matched.get(&t).cloned().unwrap_or(FALSE);
                let held = holds.get(&t).cloned().unwrap_or(FALSE);
                let enabled = Cond::all([matches.clone(), held]);
                let tested = Cond::all([active.clone(), reach.clone(), matches]);
                if doc.row(t).cond.is_some() && !tested.is_false() {
                    let guard = format!("{}c{t}", lets.prefix);
                    raises.push((tested.clone(), format!("{guard}.raise")));
                    cuts.push(Cond::all([tested, Cond::atom(format!("{guard}.cut"))]));
                }
                if Cond::all([reach.clone(), enabled.clone()]).is_false() {
                    continue;
                }
                arms.push((enabled.clone(), t));
                reach = Cond::all([reach, !enabled]);
                if reach.is_false() {
                    break;
                }
            }
            if arms.is_empty() {
                found.push(None);
                rows_of.push(Vec::new());
                continue;
            }
            let mut chosen = "0".to_string();
            for (enabled, t) in arms.iter().rev() {
                chosen = choice(enabled, &t.to_string(), &chosen);
            }
            let name = lets.define(&format!("f{}", k + 1), "Int", choice(&active, &chosen, "0"));
            found.push(Some(name));
            rows_of.push(arms.iter().map(|(_, t)| *t).collect());
        }

        let is = |i: usize, t: usize| -> Cond {
            match &found[i] {
                Some(name) if rows_of[i].contains(&t) => Cond::atom(format!("{name} = {t}")),
                _ => FALSE,
            }
        };
        // A slot's row is selected where it is found and no slot before it
        // found the same.
        let mut fresh = Vec::with_capacity(rows_of.len());
        for (i, rows) in rows_of.iter().enumerate() {
            let mut parts = vec![Cond::any(rows.iter().map(|&t| is(i, t)))];
            for (j, earlier) in rows_of.iter().enumerate().take(i) {
                let shared: Vec<Cond> = rows
                    .iter()
                    .filter(|t| earlier.contains(t))
                    .map(|&t| Cond::all([is(j, t), is(i, t)]))
                    .collect();
                if !shared.is_empty() {
                    parts.push(!Cond::any(shared));
                }
            }
            fresh.push(Cond::all(parts));
        }
        let mut domains: BTreeMap<usize, Vec<(usize, Cond)>> = BTreeMap::new();
        let mut slot_domains: Vec<BTreeMap<usize, Cond>> = Vec::with_capacity(rows_of.len());
        for (i, rows) in rows_of.iter().enumerate() {
            let mut by_domain: BTreeMap<usize, Cond> = BTreeMap::new();
            for &t in rows {
                let of_row = domains.entry(t).or_insert_with(|| self.domain(t, "m.hist"));
                for (d, cond) in of_row.iter() {
                    or_in(&mut by_domain, *d, Cond::all([is(i, t), cond.clone()]));
                }
            }
            let mut named = BTreeMap::new();
            for (d, cond) in by_domain {
                let cond = lets.cond(&format!("d{}_{}", i + 1, self.key(d)), cond);
                if !cond.is_false() {
                    named.insert(d, cond);
                }
            }
            slot_domains.push(named);
        }
        // AppendixD.tla's RemoveConflictingTransitions, slot by slot: a
        // selected row is preempted by a kept one it conflicts with whose
        // source its own does not descend from; else it preempts every kept
        // one it conflicts with.
        let sources = |i: usize| -> BTreeMap<usize, Cond> {
            let mut by_source = BTreeMap::new();
            for &t in &rows_of[i] {
                or_in(&mut by_source, doc.row(t).source, is(i, t));
            }
            by_source
        };
        let preempt = |i: usize, j: usize| -> Cond {
            let (own, other) = (sources(i), sources(j));
            let mut parts = Vec::new();
            for (&s1, b1) in &own {
                for (&s2, b2) in &other {
                    if !doc.is_descendant(s1, s2) {
                        parts.push(Cond::all([b1.clone(), b2.clone()]));
                    }
                }
            }
            Cond::any(parts)
        };
        let remove = Cond::atom("RemoveConflicts");
        let mut below = BTreeMap::new();
        let mut kept: Vec<Cond> = Vec::with_capacity(rows_of.len());
        for (i, (new, own)) in fresh.iter().zip(&slot_domains).enumerate() {
            let mut conflicts = Vec::with_capacity(i);
            for (j, other) in slot_domains.iter().enumerate().take(i) {
                let conflict = self.conflict(own, other, lets, &mut below);
                conflicts.push(lets.cond(&format!("x{}_{}", i + 1, j + 1), conflict));
            }
            let preempted = Cond::any(kept.iter().zip(&conflicts).enumerate().map(
                |(j, (held, conflict))| Cond::all([held.clone(), conflict.clone(), preempt(i, j)]),
            ));
            let admit = lets.cond(
                &format!("k{}_{}", i + 1, i + 1),
                Cond::all([new.clone(), !Cond::all([remove.clone(), preempted])]),
            );
            let mut next = Vec::with_capacity(i + 1);
            for (j, (held, conflict)) in kept.into_iter().zip(&conflicts).enumerate() {
                let still = Cond::all([
                    held.clone(),
                    !Cond::all([remove.clone(), admit.clone(), conflict.clone()]),
                ]);
                next.push(if still == held {
                    held
                } else {
                    lets.cond(&format!("k{}_{}", i + 1, j + 1), still)
                });
            }
            next.push(admit);
            kept = next;
        }
        Selection {
            found,
            rows_of,
            kept,
            raises,
            cuts: Cond::any(cuts),
        }
    }

    /// The stages of `SelectEventlessTransitions(m)`, or of
    /// `SelectTransitions(e, m)`, its body, and the rows each slot may find.
    fn selection(&self, eventless: bool) -> (String, String, Vec<Vec<usize>>) {
        let mut lets = if eventless {
            Lets::new(SELECT_EVENTLESS, "nl_")
        } else {
            Lets::new(SELECT, "ev_")
        };
        let selection = self.select(eventless, &mut lets);
        let picks: Vec<String> = selection
            .kept
            .iter()
            .zip(&selection.found)
            .map(|(kept, found)| match found {
                Some(name) => grouped(&choice(kept, name, "0")),
                None => "0".to_string(),
            })
            .collect();
        let body = format!(
            "[pick |-> <<{}>>, raise |-> {}, cut |-> {}]",
            picks.join(", "),
            concatenation(&selection.raises),
            selection.cuts.tla()
        );
        let (lifted, body) = lets.finish(&body);
        (lifted, body, selection.rows_of)
    }

    /// Each state of `order` that is exited runs its `<onexit>` and leaves
    /// where `ExitOneByOne` holds (AppendixD.tla's `ExitEach`): the name of
    /// the machine after the last.
    fn leave_chain(
        &self,
        lets: &mut Lets,
        base: &str,
        order: &[(usize, Cond)],
        tag: &str,
    ) -> String {
        let mut prev = base.to_string();
        for (k, (y, exited)) in order.iter().enumerate() {
            let ran = match &self.doc.on_exit[*y] {
                Some(block) => format!("RunBlock({}, {prev})", tla_string(block)),
                None => prev.clone(),
            };
            let left = format!(
                "[{ran} EXCEPT !.conf.{} = IF ExitOneByOne THEN FALSE ELSE @]",
                self.field(*y)
            );
            prev = lets.stage(
                &format!("{tag}{}", k + 1),
                FLAT_MACHINE,
                choice(exited, &left, &prev),
            );
        }
        prev
    }

    /// The machine after the states of `members` that are exited have run
    /// their `<onexit>` in exit order (AppendixD.tla's `ExitSequence`), and
    /// that order as a sequence.
    fn exit_chain(
        &self,
        lets: &mut Lets,
        base: &str,
        members: &[(usize, Cond)],
    ) -> (String, String) {
        if members.is_empty() {
            return (base.to_string(), "<<>>".to_string());
        }
        let reversed: Vec<(usize, Cond)> = members.iter().rev().cloned().collect();
        let backward = self.leave_chain(lets, base, &reversed, "xr");
        let forward = self.leave_chain(lets, base, members, "xo");
        let named = |order: &[(usize, Cond)]| -> Vec<(Cond, String)> {
            order
                .iter()
                .map(|(y, cond)| (cond.clone(), format!("<<{}>>", self.quoted(*y))))
                .collect()
        };
        (
            format!("IF ExitOrder THEN {backward} ELSE {forward}"),
            format!(
                "IF ExitOrder THEN {} ELSE {}",
                grouped(&concatenation(&named(&reversed))),
                grouped(&concatenation(&named(members)))
            ),
        )
    }

    /// What the history `h` records of the machine `m` (AppendixD.tla's
    /// `ExitStates`): of each state, whether it is active and is a child of
    /// `h`'s parent, or, of a deep history where `DeepHistory` holds, an
    /// atomic state below it.
    fn recorded_value(&self, h: usize) -> String {
        let doc = self.doc;
        let parent = doc.parent[h];
        let is_deep = doc.deep.contains(&h);
        let deep = Cond::atom("DeepHistory");
        let fields: Vec<String> = self
            .states
            .iter()
            .map(|&s| {
                let child = doc.parent[s] == parent;
                let below = doc.is_atomic(s) && doc.is_descendant(s, parent);
                let kept = match (is_deep, child, below) {
                    (false, _, _) => Cond::Const(child),
                    (true, true, true) => TRUE,
                    (true, false, true) => deep.clone(),
                    (true, true, false) => !deep.clone(),
                    (true, false, false) => FALSE,
                };
                let held = Cond::all([self.conf("m", s), kept]);
                format!("{} |-> {}", self.field(s), held.tla())
            })
            .collect();
        format!("[{}]", fields.join(", "))
    }

    /// AppendixD.tla's `InFinalState` of `s` in the machine `machine`.
    fn in_final(&self, s: usize, machine: &str) -> Cond {
        let doc = self.doc;
        if doc.is_compound(s) {
            Cond::any(
                doc.children[s]
                    .iter()
                    .filter(|&&c| doc.is_final(c))
                    .map(|&c| self.conf(machine, c)),
            )
        } else if doc.is_parallel(s) {
            Cond::all(doc.children[s].iter().map(|&c| self.in_final(c, machine)))
        } else {
            FALSE
        }
    }

    /// AppendixD.tla's `ComputeEntrySet` of the rows `fired`, each with the
    /// condition it is taken, under the history values `hist`, from the
    /// machine `active_in`, whose configuration is the one enterStates reads,
    /// the microstep's exit set gone (docs/adr/0191).
    fn entry(
        &self,
        fired: &[(Cond, usize)],
        hist: &str,
        active_in: &str,
        lets: &mut Lets,
    ) -> Entry {
        let doc = self.doc;
        let ancestors_part = Cond::atom("EnterAncestors");
        let up_to_active = Cond::atom("EntryUpToActive");
        let history_inactive = Cond::atom("HistoryEntryInactive");
        let mut roots: BTreeMap<usize, Cond> = BTreeMap::new();
        let mut path: BTreeMap<usize, Cond> = BTreeMap::new();
        let mut entry = Entry::default();
        for (taken, t) in fired {
            if taken.is_false() {
                continue;
            }
            let resolved = self.resolve(&doc.row(*t).targets, hist);
            let domain = self.domain(*t, hist);
            for (&y, cond) in &resolved.states {
                or_in(&mut roots, y, Cond::all([taken.clone(), cond.clone()]));
            }
            // AppendixD.tla's HistoryEntryInactive: what a history stands for
            // is entered with no ancestor that is active.
            for (&y, cond) in &resolved.path {
                let inactive = !Cond::all([history_inactive.clone(), self.conf(active_in, y)]);
                or_in(
                    &mut path,
                    y,
                    Cond::all([taken.clone(), cond.clone(), inactive]),
                );
            }
            for (&s, at_s) in &resolved.states {
                // AppendixD.tla's EntryUpToActive: the ancestors that are not
                // active, up to the scxml element; else up to the domain
                // computed under `hist`.
                for a in doc.proper_ancestors(s, doc.root) {
                    let up = Cond::all([
                        taken.clone(),
                        ancestors_part.clone(),
                        up_to_active.clone(),
                        at_s.clone(),
                        !self.conf(active_in, a),
                    ]);
                    or_in(&mut path, a, up);
                }
                for (d, at_d) in &domain {
                    for a in doc.proper_ancestors(s, *d) {
                        let up = Cond::all([
                            taken.clone(),
                            ancestors_part.clone(),
                            !up_to_active.clone(),
                            at_s.clone(),
                            at_d.clone(),
                        ]);
                        or_in(&mut path, a, up);
                    }
                }
            }
            overlay(&mut entry.content, taken, &resolved.content);
        }
        let mut roots_named = BTreeMap::new();
        let mut path_named = BTreeMap::new();
        for &y in &self.states {
            if let Some(cond) = roots.remove(&y) {
                roots_named.insert(y, lets.cond(&format!("fr{y}"), cond));
            }
            if let Some(cond) = path.remove(&y) {
                path_named.insert(y, lets.cond(&format!("fp{y}"), cond));
            }
        }
        // One pass in document order decides each state after its parent:
        // AppendixD.tla's Visit.
        let fill = Cond::atom("FillParallel");
        let mut initial: BTreeMap<usize, (Resolved, BTreeSet<usize>)> = BTreeMap::new();
        for &x in &self.states {
            let above: Vec<usize> = doc
                .climb(x, doc.none)
                .into_iter()
                .filter(|&z| z != doc.root && doc.is_compound(z))
                .collect();
            // Whether y is a root (`as_root`) or on a path: of the rows taken,
            // or of the initial transition of a state above x entered by
            // default.
            let reached = |y: usize, as_root: bool| -> Cond {
                let own = (if as_root { &roots_named } else { &path_named })
                    .get(&y)
                    .cloned()
                    .unwrap_or(FALSE);
                let by_default = above.iter().filter_map(|z| {
                    let (resolved, between) = initial.get(z)?;
                    let by = if as_root {
                        resolved.states.get(&y).cloned().unwrap_or(FALSE)
                    } else {
                        Cond::any([
                            resolved.path.get(&y).cloned().unwrap_or(FALSE),
                            Cond::Const(between.contains(&y)),
                        ])
                    };
                    Some(Cond::all([
                        entry.default.get(z).cloned().unwrap_or(FALSE),
                        by,
                    ]))
                });
                Cond::any(std::iter::once(own).chain(by_default))
            };
            let in_root = reached(x, true);
            let in_path = reached(x, false);
            let parent = doc.parent[x];
            let filled = if parent != doc.root && doc.is_parallel(parent) {
                let seen = Cond::any(
                    std::iter::once(x)
                        .chain(
                            self.states
                                .iter()
                                .copied()
                                .filter(|&y| doc.is_descendant(y, x)),
                        )
                        .flat_map(|y| [reached(y, true), reached(y, false)]),
                );
                Cond::all([
                    fill.clone(),
                    entry.enter.get(&parent).cloned().unwrap_or(FALSE),
                    !seen,
                ])
            } else {
                FALSE
            };
            let descended = Cond::any([in_root, filled]);
            let entered = lets.cond(&format!("in{x}"), Cond::any([descended.clone(), in_path]));
            entry.enter.insert(x, entered);
            if doc.is_compound(x) {
                let by_default = lets.cond(&format!("df{x}"), descended);
                if let Some(&number) = doc.initial_of.get(&x) {
                    let row = doc.row(number);
                    let resolved = self.resolve(&row.targets, hist);
                    let between: BTreeSet<usize> = row
                        .targets
                        .iter()
                        .flat_map(|&s| doc.proper_ancestors(s, x))
                        .collect();
                    overlay(&mut entry.content, &by_default, &resolved.content);
                    initial.insert(x, (resolved, between));
                }
                entry.default.insert(x, by_default);
            }
        }
        entry
    }

    /// Each state of `order` that is entered joins the configuration, runs
    /// its `<onentry>`, its initial transition's content where it is entered
    /// by default and a history's default content run at it, and ends a
    /// final state (AppendixD.tla's `EnterStates` and `EnteredFinal`): the
    /// name of the machine after the last.
    fn join_chain(
        &self,
        lets: &mut Lets,
        base: &str,
        entry: &Entry,
        order: &[usize],
        tag: &str,
    ) -> String {
        let doc = self.doc;
        let mut prev = base.to_string();
        for (k, &x) in order.iter().enumerate() {
            let Some(entered) = entry.enter.get(&x) else {
                continue;
            };
            if entered.is_false() {
                continue;
            }
            let step = format!("{tag}{}", k + 1);
            // AppendixD.tla's EnterOne: the state joins the configuration,
            // and the states to invoke where it invokes.
            let invoked = if self.invokes(x) {
                format!(", !.inv = @ \\cup {{{}}}", self.quoted(x))
            } else {
                String::new()
            };
            let mut within = Lets::new(lets.owner, lets.prefix);
            let mut current = within.define(
                &format!("{step}a"),
                FLAT_MACHINE,
                format!("[{prev} EXCEPT !.conf.{} = TRUE{invoked}]", self.field(x)),
            );
            if let Some(block) = &doc.on_entry[x] {
                current = within.define(
                    &format!("{step}b"),
                    FLAT_MACHINE,
                    format!("RunBlock({}, {current})", tla_string(block)),
                );
            }
            let initial_content = doc
                .initial_of
                .get(&x)
                .filter(|_| doc.is_compound(x))
                .and_then(|&number| doc.row(number).content.clone());
            if let (Some(content), Some(by_default)) = (initial_content, entry.default.get(&x)) {
                let ran = format!("RunBlock({}, {current})", tla_string(&content));
                current = within.define(
                    &format!("{step}c"),
                    FLAT_MACHINE,
                    choice(by_default, &ran, &current),
                );
            }
            if let Some(writes) = entry.content.get(&x) {
                let mut text = current.clone();
                for (when, block) in writes {
                    let ran = format!("RunBlock({}, {current})", tla_string(block));
                    text = choice(when, &ran, &text);
                }
                current = within.define(&format!("{step}d"), FLAT_MACHINE, text);
            }
            if doc.is_final(x) {
                let parent = doc.parent[x];
                if parent == doc.root {
                    current = within.define(
                        &format!("{step}e"),
                        FLAT_MACHINE,
                        format!("[{current} EXCEPT !.phase = \"exit\"]"),
                    );
                } else {
                    current = within.define(
                        &format!("{step}w"),
                        FLAT_MACHINE,
                        format!(
                            "IF DoneCompound THEN [{current} EXCEPT !.intq = QueueCat(@, <<{}>>)] \
                             ELSE {current}",
                            self.done(parent)
                        ),
                    );
                    let grand = doc.parent[parent];
                    if grand != doc.root && doc.is_parallel(grand) {
                        let every = Cond::all(
                            std::iter::once(Cond::atom("DoneParallel")).chain(
                                doc.children[grand]
                                    .iter()
                                    .map(|&c| self.in_final(c, &current)),
                            ),
                        );
                        let done = format!(
                            "[{current} EXCEPT !.intq = QueueCat(@, <<{}>>)]",
                            self.done(grand)
                        );
                        current = within.define(
                            &format!("{step}e"),
                            FLAT_MACHINE,
                            choice(&every, &done, &current),
                        );
                    }
                }
            }
            let text = choice(entered, &current, &prev);
            prev = lets.stage_within(&step, FLAT_MACHINE, within, &text);
        }
        prev
    }

    /// The machine after the states `entry` enters have entered from `base`
    /// in entry order (AppendixD.tla's `EntrySequence`), and that order as a
    /// sequence.
    fn enter_chain(&self, lets: &mut Lets, base: &str, entry: &Entry) -> (String, String) {
        let forward = self.join_chain(lets, base, entry, &self.states, "nd");
        let reversed: Vec<usize> = self.states.iter().rev().copied().collect();
        let backward = self.join_chain(lets, base, entry, &reversed, "nr");
        let mut live: Vec<(Cond, String)> = Vec::new();
        for &x in &self.states {
            if let Some(entered) = entry.enter.get(&x).filter(|cond| !cond.is_false()) {
                live.push((entered.clone(), format!("<<{}>>", self.quoted(x))));
            }
        }
        let live_back: Vec<(Cond, String)> = live.iter().rev().cloned().collect();
        let machine = if forward == backward {
            forward
        } else {
            format!("IF EntryOrder THEN {forward} ELSE {backward}")
        };
        let (ahead, behind) = (concatenation(&live), concatenation(&live_back));
        let sequence = if ahead == behind {
            ahead
        } else {
            format!(
                "IF EntryOrder THEN {} ELSE {}",
                grouped(&ahead),
                grouped(&behind)
            )
        };
        (machine, sequence)
    }

    /// The stages of `Microstep(sel, m)` and its body: exit, the rows'
    /// content, enter, for a selection whose slot i finds one of `picks[i]`.
    fn microstep(&self, picks: &[Vec<usize>]) -> (String, String) {
        let doc = self.doc;
        let mut lets = Lets::new(MICROSTEP, "ms_");
        let is = |i: usize, t: usize| Cond::atom(format!("sel.pick[{}] = {t}", i + 1));
        let mut slot_domains: Vec<BTreeMap<usize, Cond>> = Vec::with_capacity(picks.len());
        for (i, rows) in picks.iter().enumerate() {
            let mut by_domain: BTreeMap<usize, Cond> = BTreeMap::new();
            for &t in rows {
                for (d, cond) in self.domain(t, "m.hist") {
                    or_in(&mut by_domain, d, Cond::all([is(i, t), cond]));
                }
            }
            let mut named = BTreeMap::new();
            for (d, cond) in by_domain {
                let cond = lets.cond(&format!("d{}_{}", i + 1, self.key(d)), cond);
                if !cond.is_false() {
                    named.insert(d, cond);
                }
            }
            slot_domains.push(named);
        }
        // AppendixD.tla's ComputeExitSet: an active state below the domain of
        // a row taken.
        let mut exits: Vec<(usize, Cond)> = Vec::new();
        for &y in &self.states {
            let leaving = Cond::any(slot_domains.iter().flat_map(|named| {
                named
                    .iter()
                    .filter(|(d, _)| doc.is_descendant(y, **d))
                    .map(|(_, cond)| cond.clone())
            }));
            let exit = Cond::all([self.conf("m", y), leaving]);
            if !exit.is_false() {
                exits.push((y, lets.cond(&format!("ex{y}"), exit)));
            }
        }
        // AppendixD.tla's ExitStates: the history of each state exited is
        // recorded from the configuration before any state is exited.
        let recording: Vec<(usize, Cond)> = doc
            .histories
            .iter()
            .filter_map(|&h| {
                exits
                    .iter()
                    .find(|(y, _)| *y == doc.parent[h])
                    .map(|(_, exited)| (h, exited.clone()))
            })
            .collect();
        let (hist, base) = if recording.is_empty() {
            ("m.hist".to_string(), "m".to_string())
        } else {
            let arms: Vec<String> = recording
                .iter()
                .map(|(h, exited)| {
                    let when = Cond::all([Cond::atom("RecordHistory"), exited.clone()]);
                    let value = self.recorded_value(*h);
                    format!("!.{} = {}", self.field(*h), choice(&when, &value, "@"))
                })
                .collect();
            let hist = lets.define(
                "hist",
                FLAT_HIST,
                format!("[m.hist EXCEPT {}]", arms.join(", ")),
            );
            let base = lets.define("e0", FLAT_MACHINE, format!("[m EXCEPT !.hist = {hist}]"));
            (hist, base)
        };
        let (exited, exit_sequence) = self.exit_chain(&mut lets, &base, &exits);
        let exited = lets.define("exited", FLAT_MACHINE, exited);
        let left = if exits.is_empty() {
            exited
        } else {
            let mut removed: Vec<String> = exits
                .iter()
                .map(|(y, cond)| match cond {
                    Cond::Const(true) => format!("!.conf.{} = FALSE", self.field(*y)),
                    _ => format!("!.conf.{} = @ /\\ ~{}", self.field(*y), cond.tla()),
                })
                .collect();
            // AppendixD.tla's ExitStates: a state exited is invoked no more.
            let uninvoked: Vec<String> = exits
                .iter()
                .filter(|(y, _)| self.invokes(*y))
                .map(|(y, cond)| grouped(&choice(cond, &format!("{{{}}}", self.quoted(*y)), "{}")))
                .collect();
            if !uninvoked.is_empty() {
                removed.push(format!("!.inv = @ \\ ({})", uninvoked.join(" \\cup ")));
            }
            lets.stage(
                "left",
                FLAT_MACHINE,
                format!("[{exited} EXCEPT {}]", removed.join(", ")),
            )
        };
        let exit_sequence = lets.define_typed("exitSeq", STATE_SEQUENCE, exit_sequence);
        // AppendixD.tla's Microstep: the content of each row taken, in the
        // order taken.
        let mut prev = left;
        for (i, rows) in picks.iter().enumerate() {
            let written: Vec<(usize, &String)> = rows
                .iter()
                .filter_map(|&t| doc.row(t).content.as_ref().map(|content| (t, content)))
                .collect();
            if written.is_empty() {
                continue;
            }
            let mut text = prev.clone();
            for (t, content) in written.iter().rev() {
                text = format!(
                    "IF sel.pick[{}] = {t} THEN RunBlock({}, {prev}) ELSE {}",
                    i + 1,
                    tla_string(content),
                    grouped(&text)
                );
            }
            prev = lets.stage(&format!("c{}", i + 1), FLAT_MACHINE, text);
        }
        let fired_machine = lets.define("fired", FLAT_MACHINE, prev);
        let fired: Vec<(Cond, usize)> = picks
            .iter()
            .enumerate()
            .flat_map(|(i, rows)| rows.iter().map(move |&t| (is(i, t), t)))
            .collect();
        let entry = self.entry(&fired, &hist, &fired_machine, &mut lets);
        let (entered, entry_sequence) = self.enter_chain(&mut lets, &fired_machine, &entry);
        let entered = lets.define("entered", FLAT_MACHINE, entered);
        let entry_sequence = lets.define_typed("entrySeq", STATE_SEQUENCE, entry_sequence);
        lets.finish(&format!(
            "[m |-> {entered},\n        told |-> [exited |-> {exit_sequence}, fired |-> Fired(sel), \
             entered |-> {entry_sequence},\n                  called |-> {entered}.calls]]"
        ))
    }

    /// The stages of `StartFrom(m)` and its body: running, every `<data>`
    /// bound early, then the document's initial transition entered. A
    /// datamodel that starts as each value written has no block that binds
    /// it (`BindData` is `NoContent`); a `sce-static` document's block
    /// computes each value (`ModelTables::bind`), and runs as AppendixD.tla's
    /// `RunBlock` runs it.
    fn start(&self) -> (String, String) {
        let doc = self.doc;
        let mut lets = Lets::new(START_FROM, "st_");
        let running = lets.define(
            "b",
            FLAT_MACHINE,
            "[m EXCEPT !.phase = \"loop\"]".to_string(),
        );
        let begun = match &doc.tables.bind {
            Some(block) => lets.define(
                "bound",
                FLAT_MACHINE,
                format!("RunBlock({}, {running})", tla_string(block)),
            ),
            None => running,
        };
        let first = doc.initial_of.get(&doc.root).copied().unwrap_or(0);
        let entry = self.entry(&[(TRUE, first)], "m.hist", &begun, &mut lets);
        let (entered, sequence) = self.enter_chain(&mut lets, &begun, &entry);
        let entered = lets.define("entered", FLAT_MACHINE, entered);
        let sequence = lets.define_typed("entrySeq", STATE_SEQUENCE, sequence);
        lets.finish(&format!(
            "[m |-> {entered},\n        told |-> [NoTold EXCEPT !.fired = <<{first}>>, \
             !.entered = {sequence},\n                                !.called = {entered}.calls]]"
        ))
    }

    /// The stages of `StopResult` and its body: every active state exited in
    /// exit order, then none active and the session ended.
    fn stop(&self) -> (String, String) {
        let mut lets = Lets::new(STOP_RESULT, "sp_");
        let members: Vec<(usize, Cond)> = self
            .states
            .iter()
            .map(|&y| (y, Cond::atom(format!("{ACTIVE}.{}", self.field(y)))))
            .collect();
        let (stopped, sequence) = self.exit_chain(&mut lets, "Machine", &members);
        let stopped = lets.define("stopped", FLAT_MACHINE, stopped);
        let sequence = lets.define_typed("seq", STATE_SEQUENCE, sequence);
        lets.finish(&format!(
            "[m |-> [{stopped} EXCEPT !.conf = Inactive, \
             !.phase = \"end\", !.inv = {{}}],\n        told |-> [NoTold EXCEPT !.exited = {sequence}, \
             !.called = {stopped}.calls]]"
        ))
    }

    /// The stages of `InvokeAnswers` and its body: AppendixD.tla's
    /// `Invoked(Machine, services)`, each state of `Invokers` that is left
    /// to invoke making its calls in document order, each from the state of
    /// the seams the calls before it leave (the operator `DocInvokeAfter` the
    /// tables write).
    fn invoke_answers(&self) -> (String, String) {
        let mut lets = Lets::new(INVOKE_ANSWERS, "ia_");
        let mut answers = "{NoAnswer(services)}".to_string();
        for (k, state) in self.doc.tables.invokers.iter().enumerate() {
            let state = tla_string(state);
            answers = lets.stage(
                &(k + 1).to_string(),
                FLAT_ANSWERS,
                format!(
                    "IF {state} \\in invoking\n                 \
                     THEN DocInvokeAfter({state}, {answers}, datamodel, currentEvent, {ACTIVE})\n                 \
                     ELSE {answers}"
                ),
            );
        }
        lets.finish(&answers)
    }

    /// The aliases of the flat module's records: the configuration, one flag
    /// a state; the history values, one configuration a history; the
    /// internal and the external queue, and the delayed sends, each the count
    /// it holds, whether it was ever given more than its capacity, and a slot
    /// an event; then the machine over them, what a step tells, a step's
    /// result, and a selection, a row or 0 of each slot.
    fn flat_types(&self) -> String {
        let doc = self.doc;
        let conf: Vec<String> = self
            .states
            .iter()
            .map(|&s| format!("{}: Bool", self.field(s)))
            .collect();
        let hist: Vec<String> = doc
            .histories
            .iter()
            .map(|&h| format!("{}: $fconf", self.field(h)))
            .collect();
        let mut text = String::from("(*\n");
        text.push_str(&wrapped("  @typeAlias: fconf = {", &conf, "};"));
        text.push('\n');
        if hist.is_empty() {
            // No history: the history values are the function of no
            // history, as AppendixD.tla's historyValue is.
            text.push_str("  @typeAlias: fhist = Str -> $fconf;\n");
        } else {
            text.push_str(&wrapped("  @typeAlias: fhist = {", &hist, "};"));
            text.push('\n');
        }
        for queue in self.queue_kinds() {
            let mut fields = vec!["len: Int".to_string(), "over: Bool".to_string()];
            fields.extend((1..=queue.slots).map(|k| format!("s{k}: {}", queue.element)));
            text.push_str(&wrapped(
                &format!("  @typeAlias: {} = {{", queue.alias),
                &fields,
                "};",
            ));
            text.push('\n');
        }
        text.push_str(FLAT_TYPES);
        text
    }

    /// The queues the module holds as records of slots, by kind: the
    /// internal and the external queue, of the capacity of events, and the
    /// delayed sends.
    fn queue_kinds(&self) -> [QueueKind; 2] {
        let capacities = self.doc.tables.capacities;
        [
            QueueKind {
                prefix: "Queue",
                alias: "fqueue",
                capacity: QUEUE_CAPACITY,
                slots: capacities.events.slots,
                element: "$event",
            },
            QueueKind {
                prefix: "Delayed",
                alias: "fdelayed",
                capacity: DELAYED_CAPACITY,
                slots: capacities.delayed.slots,
                element: PENDING,
            },
        ]
    }

    /// AppendixD.tla's variables the flat module holds otherwise, as its
    /// records determine them: the refinement mapping its document's module
    /// checks it under, with what reads a record as a set and a set as a
    /// record.
    fn refinement_mapping(&self) -> String {
        let doc = self.doc;
        let inactive: Vec<String> = self
            .states
            .iter()
            .map(|&s| format!("{} |-> FALSE", self.field(s)))
            .collect();
        let members: Vec<String> = self
            .states
            .iter()
            .map(|&s| {
                format!(
                    "(IF c.{} THEN {{{}}} ELSE {{}})",
                    self.field(s),
                    self.quoted(s)
                )
            })
            .collect();
        let conf_set = if members.is_empty() {
            " {}".to_string()
        } else {
            format!("\n    {}", members.join("\n    \\cup "))
        };
        let holds: Vec<String> = self
            .states
            .iter()
            .map(|&s| format!("{} |-> {} \\in states", self.field(s), self.quoted(s)))
            .collect();
        let arms: Vec<String> = doc
            .histories
            .iter()
            .enumerate()
            .map(|(at, &h)| {
                let lead = if at == 0 { "CASE" } else { "  []" };
                format!(
                    "        {lead} x = {} -> ConfSet(h.{})",
                    self.quoted(h),
                    self.field(h)
                )
            })
            .collect();
        let hist_sets = if arms.is_empty() {
            " [x \\in FlatHistories |-> {}]".to_string()
        } else {
            format!(
                "\n    [x \\in FlatHistories |->\n{}\n          [] OTHER -> {{}}]",
                arms.join("\n")
            )
        };
        let unrecorded = if doc.histories.is_empty() {
            "UnrecordedHistories == [h \\in FlatHistories |-> Inactive]".to_string()
        } else {
            let fields: Vec<String> = doc
                .histories
                .iter()
                .map(|&h| format!("{} |-> Inactive", self.field(h)))
                .collect();
            wrapped("UnrecordedHistories == [", &fields, "]")
        };
        format!(
            "\\* The configuration no state of which is active.\n\
             \\* @type: $fconf;\n{}\n\n\
             \\* The history values of no history that has recorded.\n\
             \\* @type: $fhist;\n{unrecorded}\n\n\
             \\* The set of the states the configuration c holds.\n\
             \\* @type: $fconf => Set(Str);\nConfSet(c) =={conf_set}\n\n\
             \\* The configuration that holds the states of the set states, as\n\
             \\* the document's conditions and blocks read it.\n\
             \\* @type: Set(Str) => $fconf;\n{}\n\n\
             \\* The history values h as the function of each history to the set\n\
             \\* it holds.\n\
             \\* @type: $fhist => (Str -> Set(Str));\nHistSets(h) =={hist_sets}\n\n\
             \\* The refinement mapping to AppendixD.tla's variables: the\n\
             \\* configuration and the history values as the sets their records\n\
             \\* stand for. Each queue is mapped where the document's module\n\
             \\* instantiates AppendixD.tla, by the sequence its slots hold.\n\
             \\* @type: Set(Str);\nconfiguration == ConfSet({ACTIVE})\n\n\
             \\* @type: Str -> Set(Str);\nhistoryValue == HistSets({RECORDED})\n\n",
            wrapped("Inactive == [", &inactive, "]"),
            wrapped("ConfRecord(states) == [", &holds, "]"),
        )
    }

    /// The module of what the document's models assume of the constants a
    /// run gives them (docs/adr/0156, D4): each constant whose type it
    /// states, declared here, and the assumption of it. The flat module
    /// extends it, so every run of either module of the document checks each
    /// assumption at the constants it is given, and a theorem of the flat
    /// module rests on these and on no other (docs/adr/0179, D4). `Root` and
    /// `Outside` stay with the flat module, whose states and events their
    /// types name.
    fn assumptions(&self, head: &Head<'_>) -> String {
        let capacities = self.doc.tables.capacities;
        let source = |bound: QueueBound, declared_by: &str, runtime: &str| {
            let capacity = if bound.deployed {
                format!(
                    "{}, the deployment's {DEPLOYED_QUEUE_CAPACITY}: the document declares no \
                     {declared_by}",
                    bound.most
                )
            } else if bound.declared {
                format!("{}, declared by {declared_by}", bound.most)
            } else {
                format!(
                    "{}, the runtime's {runtime}: the document declares no {declared_by}",
                    bound.most
                )
            };
            format!("{capacity}; held in the slots s1..s{}", bound.slots)
        };
        let mut text = format!("---- MODULE {} ----\n", head.assumptions);
        for comment in [
            format!(
                "\\* What the models of the document {} assume of the constants a run",
                head.document
            ),
            "\\* gives them (docs/adr/0156, D4), written by `sce-codegen model".to_string(),
            "\\* --assumptions`: regenerate it, never edit it. The flat module".to_string(),
            format!(
                "\\* {} extends it, so every run of either module of the document",
                head.module
            ),
            "\\* checks each assumption at the constants it is given, and a theorem of".to_string(),
            "\\* the flat module rests on these and on no other (docs/adr/0179, D4).".to_string(),
            super::semantics_mark(),
        ] {
            text.push_str(&comment);
            text.push('\n');
        }
        // The integers a call of a seam explores are a set of integers, which
        // Naturals cannot name.
        let numbers = if self.doc.tables.seam_integers {
            "Integers"
        } else {
            "Naturals"
        };
        text.push_str(&format!("EXTENDS {numbers}\n\n"));
        text.push_str(
            "CONSTANTS\n    \
             \\* the most events that come from outside\n    \
             \\* @type: Int;\n    \
             MaxOutside,\n    \
             \\* each comes only when the machine is settled\n    \
             \\* @type: Bool;\n    \
             ArriveSettled,\n",
        );
        let last = PARTS.len() - 1;
        for (at, part) in PARTS.iter().enumerate() {
            let comma = if at == last { "" } else { "," };
            text.push_str(&format!("    \\* @type: Bool;\n    {part}{comma}\n"));
        }
        text.push_str(
            "\n\\* Arrivals are counted from none, and each part of Appendix D is in or\n\
             \\* out.\nASSUME\n    /\\ MaxOutside \\in Nat\n    /\\ ArriveSettled \\in BOOLEAN\n",
        );
        for part in PARTS {
            text.push_str(&format!("    /\\ {part} \\in BOOLEAN\n"));
        }
        text.push_str(&self.seam_assumptions());
        text.push_str(&format!(
            "\n\\* The capacity of the external queue, which the internal queue takes too\n\
             \\* (docs/adr/0076): {}.\n\
             \\* The capacity of the delayed sends waiting: {}.\n\
             \\* A run chooses each capacity, at most the slots its queue is held in. A\n\
             \\* run that reaches every state at a capacity with {NO_OVERFLOW} holding\n\
             \\* has the behaviours of every larger capacity, the document's among them,\n\
             \\* since no step it takes passes the smaller (docs/adr/0156, D17).\n\
             CONSTANTS\n    \
             \\* @type: Int;\n    \
             {QUEUE_CAPACITY},\n    \
             \\* @type: Int;\n    \
             {DELAYED_CAPACITY}\n\n\
             ASSUME {QUEUE_CAPACITY} \\in 0..{} /\\ {DELAYED_CAPACITY} \\in 0..{}\n====\n",
            source(capacities.events, "sce:capacity", "MAX_EVENT_QUEUE_DEPTH"),
            source(
                capacities.delayed,
                "sce:scheduler-capacity",
                "MAX_SCHEDULED_EVENTS"
            ),
            capacities.events.slots,
            capacities.delayed.slots,
        ));
        text
    }

    /// The constants the calls of seams the document makes read, and what is
    /// assumed of each (docs/adr/0170, the amendment in order step 8): the
    /// part `SeamsKeepContracts`, the seams' guarantee, which a run takes out
    /// to show what the chart's properties rest on, the integers a call
    /// explores where a seam it calls reads integers, and the values of a byte
    /// and the longest byte string or text a call explores where a seam it
    /// calls reads one. Nothing where the document calls no seam.
    fn seam_assumptions(&self) -> String {
        let tables = &self.doc.tables;
        if tables.invokers.is_empty() {
            return String::new();
        }
        let mut text = String::from(
            "\n\\* The seams the document calls keep their contracts: an outcome of a call\n\
             \\* keeps the operation's postconditions where the chart kept its\n\
             \\* preconditions (docs/adr/0170, the amendment in order step 8, item 3).\n\
             CONSTANTS\n    \\* @type: Bool;\n    ",
        );
        text.push_str(SEAMS_KEEP_CONTRACTS);
        if tables.seam_integers {
            text.push_str(&format!(
                ",\n    \\* the integers a call explores (docs/adr/0170, D4)\n    \
                 \\* @type: Set(Int);\n    {INT_VALUES}"
            ));
        }
        if tables.seam_bytes {
            text.push_str(&format!(
                ",\n    \\* the values of a byte a call explores (docs/adr/0170, D4)\n    \
                 \\* @type: Set(Int);\n    {BYTE_VALUES},\n    \
                 \\* the longest byte string or text a call explores\n    \
                 \\* @type: Int;\n    {MAX_BYTES_LENGTH}"
            ));
        }
        text.push_str(&format!(
            "\n\nASSUME\n    /\\ {SEAMS_KEEP_CONTRACTS} \\in BOOLEAN\n"
        ));
        if tables.seam_integers {
            text.push_str(&format!("    /\\ {INT_VALUES} \\subseteq Int\n"));
        }
        if tables.seam_bytes {
            text.push_str(&format!(
                "    /\\ {BYTE_VALUES} \\subseteq 0..255\n    /\\ {MAX_BYTES_LENGTH} \\in Nat\n"
            ));
        }
        text
    }

    /// Each queue's operators over its record of slots, and the invariant
    /// that none was given more than its capacity, the constant of the
    /// assumptions module ([`Self::assumptions`]) a run chooses it by.
    fn queues(&self) -> String {
        let mut text = String::new();
        let [events, delayed] = self.queue_kinds();
        text.push_str(&events.empty());
        text.push_str(&events.cat());
        text.push_str(&events.tail());
        text.push_str(&events.sequence());
        text.push_str(&delayed.empty());
        text.push_str(&delayed.of());
        text.push_str(&delayed.at());
        text.push_str(&delayed.remove());
        text.push_str(&delayed.sequence());
        let over: Vec<String> = QUEUES
            .iter()
            .map(|(variable, _)| format!("~{variable}.over"))
            .collect();
        text.push_str(&format!(
            "\\* No queue was ever given more events than its capacity: past it a queue\n\
             \\* is no longer AppendixD.tla's, so a run that reaches it is a violation,\n\
             \\* never an event dropped.\n\
             \\* @type: Bool;\n{NO_OVERFLOW} == {}\n\n",
            over.join(" /\\ ")
        ));
        text
    }

    /// The calls of the document that wait (docs/adr/0243, D1): how many,
    /// the most completions held at once (`WaitingCalls`), and
    /// AppendixD.tla's `NotCancelled`, which `Becomes` reads: the
    /// completions held but those of the calls of the states a step exited.
    /// AppendixD.tla folds over what is held; here that fold is unrolled to
    /// its bound, one place for each call that waits, as every fold of the
    /// semantics is written out in the flat module. Where no call of the
    /// document waits nothing is ever held, and `NotCancelled` keeps what it
    /// is given.
    fn waiting_calls(&self) -> String {
        let count = self.doc.tables.awaiting.len();
        let not_cancelled = if count == 0 {
            "\\* AppendixD.tla's NotCancelled: no call of the document waits, so none is\n\
             \\* held.\n\
             \\* @type: (Seq($fawaited), Seq(Str)) => Seq($fawaited);\n\
             NotCancelled(nc_aw, nc_exited) == nc_aw"
                .to_string()
        } else {
            let mut kept = String::new();
            for place in 1..=count {
                let before = if place == 1 {
                    "<<>>".to_string()
                } else {
                    format!("nc_{}", place - 1)
                };
                kept.push_str(&format!(
                    "        nc_{place} == IF Len(nc_aw) >= {place} /\\ ~NcGone(nc_aw[{place}])\n\
                     {:>16}THEN Append({before}, nc_aw[{place}]) ELSE {before}\n",
                    ""
                ));
            }
            format!(
                "\\* AppendixD.tla's NotCancelled, its fold written out to the {count} places\n\
                 \\* the completions held hold.\n\
                 \\* @type: (Seq($fawaited), Seq(Str)) => Seq($fawaited);\n\
                 NotCancelled(nc_aw, nc_exited) ==\n    \
                 LET \\* @type: $fawaited => Bool;\n        \
                 NcGone(nc_w) == \\E nc_j \\in DOMAIN nc_exited : nc_exited[nc_j] = nc_w.state\n\
                 {kept}    IN  nc_{count}"
            )
        };
        format!(
            "\\* The calls of the document that wait, the most completions held at once.\n\
             \\* @type: Int;\nWaitingCalls == {count}\n\n{not_cancelled}\n\n"
        )
    }

    /// The type invariant of the flat module (docs/adr/0156, D4): every
    /// variable holds a value of its type, as the tables give the values of
    /// each (the document's DataOK, EventOK and CallOK), and each bounded
    /// structure no more than its bound: the queues of events their capacity,
    /// and the delayed sends theirs. finals are the top-level final states,
    /// the outcomes a session may end in.
    fn types(&self, finals: &[usize]) -> String {
        let doc = self.doc;
        let flags: Vec<String> = self
            .states
            .iter()
            .map(|&s| format!("{}: BOOLEAN", self.field(s)))
            .collect();
        let histories = if doc.histories.is_empty() {
            // No history: the history values are the function of no
            // history, as the alias fhist is.
            "FlatHistoryValues == [FlatHistories -> FlatConfigurations]".to_string()
        } else {
            let values: Vec<String> = doc
                .histories
                .iter()
                .map(|&h| format!("{}: FlatConfigurations", self.field(h)))
                .collect();
            wrapped("FlatHistoryValues == [", &values, "]")
        };
        let [events, delayed] = self.queue_kinds();
        let slots = |queue: &QueueKind, typed: &str| -> String {
            (1..=queue.slots)
                .map(|k| format!("\n    /\\ {typed}(q.s{k})"))
                .collect()
        };
        let mut outcomes = vec!["None".to_string()];
        outcomes.extend(finals.iter().map(|&s| self.quoted(s)));
        let mut text = format!(
            "\\* The type invariant of the flat module (docs/adr/0156, D4): each variable\n\
             \\* holds a value of its type, as the tables give the values of each, and\n\
             \\* each bounded structure holds no more than its bound.\n\
             \\* @type: Set($fconf);\n{}\n\n\
             \\* @type: Set($fhist);\n{histories}\n\n",
            wrapped("FlatConfigurations == [", &flags, "]")
        );
        text.push_str(&format!(
            "\\* A send pending: an event of the document, the id it was made under or\n\
             \\* none, its mark, and the output it tells when due, a call of the\n\
             \\* document's, or none.\n\
             \\* @type: $pending => Bool;\n\
             PendingTyped(p) ==\n    \
             /\\ {DOCUMENT_PREFIX}EventOK(p.event)\n    \
             /\\ VariantTag(p.id) \\in {{\"Absent\", \"Present\"}}\n    \
             /\\ p.mark \\in Nat\n    \
             /\\ \\A k \\in DOMAIN p.out : {DOCUMENT_PREFIX}CallOK(p.out[k])\n\n\
             \\* A queue of events: the count it holds, whether it was ever given more\n\
             \\* than its capacity, and an event of the document in each slot.\n\
             \\* @type: ${} => Bool;\nQueueTyped(q) ==\n    \
             /\\ q.len \\in Nat\n    /\\ q.over \\in BOOLEAN{}\n\n\
             \\* The completions held of the calls that wait: each of a state of the\n\
             \\* document, its events the document's.\n\
             \\* @type: Seq($fawaited) => Bool;\n\
             AwaitedTyped(aw) ==\n    \
             \\A i \\in DOMAIN aw :\n        \
             /\\ aw[i].state \\in FlatStates\n        \
             /\\ \\A k \\in DOMAIN aw[i].events : {DOCUMENT_PREFIX}EventOK(aw[i].events[k])\n\n\
             \\* The delayed sends, held as a queue holds its events.\n\
             \\* @type: ${} => Bool;\nDelayedTyped(q) ==\n    \
             /\\ q.len \\in Nat\n    /\\ q.over \\in BOOLEAN{}\n\n",
            events.alias,
            slots(&events, &format!("{DOCUMENT_PREFIX}EventOK")),
            delayed.alias,
            slots(&delayed, "PendingTyped"),
        ));
        let parts: [String; 17] = [
            "active \\in FlatConfigurations".to_string(),
            "recorded \\in FlatHistoryValues".to_string(),
            format!("{DOCUMENT_PREFIX}DataOK(datamodel)"),
            "QueueTyped(internalQueue)".to_string(),
            "QueueTyped(externalQueue)".to_string(),
            "DelayedTyped(delayed)".to_string(),
            format!("{DOCUMENT_PREFIX}EventOK(currentEvent)"),
            "phase \\in {\"start\", \"loop\", \"exit\", \"end\"}".to_string(),
            "\\A i \\in DOMAIN told.exited : told.exited[i] \\in FlatStates".to_string(),
            format!(
                "\\A i \\in DOMAIN told.fired : told.fired[i] \\in 1..Len({DOCUMENT_PREFIX}Transitions)"
            ),
            "\\A i \\in DOMAIN told.entered : told.entered[i] \\in FlatStates".to_string(),
            format!("\\A i \\in DOMAIN told.called : {DOCUMENT_PREFIX}CallOK(told.called[i])"),
            "arrived \\in 0..MaxOutside".to_string(),
            format!("outcome \\in {{{}}}", outcomes.join(", ")),
            format!("invoking \\subseteq {DOCUMENT_PREFIX}Invokers"),
            format!("services \\in {DOCUMENT_PREFIX}Services"),
            "AwaitedTyped(awaited)".to_string(),
        ];
        text.push_str(
            "\\* Each variable holds a value of its type: a part a variable, and one a\n\
             \\* sequence of what a step tells, each a candidate invariant Houdini may\n\
             \\* drop alone (docs/adr/0156, D9).\n",
        );
        for (name, part) in TYPED_PARTS.iter().zip(&parts) {
            text.push_str(&format!("\\* @type: Bool;\n{name} == {part}\n\n"));
        }
        let conjuncts: String = TYPED_PARTS
            .iter()
            .map(|name| format!("\n    /\\ {name}"))
            .collect();
        text.push_str(&format!(
            "\\* Every variable holds a value of its type.\n\
             \\* @type: Bool;\n\
             VariablesTyped =={conjuncts}\n\n\
             \\* No queue of events holds more than its capacity.\n\
             \\* @type: Bool;\n\
             QueueBound == internalQueue.len <= {QUEUE_CAPACITY} /\\ externalQueue.len <= {QUEUE_CAPACITY}\n\n\
             \\* The delayed sends are no more than their capacity.\n\
             \\* @type: Bool;\n\
             DelayedBound == delayed.len <= {DELAYED_CAPACITY}\n\n\
             \\* The type invariant: every variable typed, and every bound held.\n\
             \\* @type: Bool;\n\
             TypeOK == VariablesTyped /\\ QueueBound /\\ DelayedBound\n\n"
        ));
        text
    }

    /// The module.
    fn module(&self, head: &Head<'_>) -> String {
        let doc = self.doc;
        let (eventless_stages, eventless, eventless_rows) = self.selection(true);
        let (evented_stages, evented, evented_rows) = self.selection(false);
        // A microstep takes what either selection may find.
        let picks: Vec<Vec<usize>> = eventless_rows
            .iter()
            .zip(&evented_rows)
            .map(|(first, second)| {
                let rows: BTreeSet<usize> = first.iter().chain(second).copied().collect();
                rows.into_iter().collect()
            })
            .collect();
        let quoted =
            |states: &[usize]| -> Vec<String> { states.iter().map(|&s| self.quoted(s)).collect() };
        let flag = |s: usize| format!("{ACTIVE}.{}", self.field(s));
        let count = |members: &[usize]| -> String {
            if members.is_empty() {
                return "0".to_string();
            }
            let terms: Vec<String> = members
                .iter()
                .map(|&c| format!("(IF {} THEN 1 ELSE 0)", flag(c)))
                .collect();
            terms.join(" + ")
        };
        let bullets = |lines: Vec<String>| -> String {
            if lines.is_empty() {
                " TRUE".to_string()
            } else {
                lines
                    .iter()
                    .map(|line| format!("\n    /\\ {line}"))
                    .collect()
            }
        };

        let mut text = String::new();
        let mut line = |content: &str| {
            text.push_str(content);
            text.push('\n');
        };
        line(&format!("---- MODULE {} ----", head.module));
        for comment in [
            format!(
                "\\* The document {} as the tables of AppendixD.tla and Appendix D",
                head.document
            ),
            "\\* evaluated over them ahead of the checker (docs/adr/0156, D17), written by"
                .to_string(),
            "\\* `sce-codegen model --flat`: regenerate it, never edit it. Row r of".to_string(),
            "\\* DocTransitions is the transition the generated code numbers r - 1".to_string(),
            "\\* (sce-build/src/document_tables.rs): the written transitions by state in"
                .to_string(),
            "\\* document order, then the initial transition of each compound state, the"
                .to_string(),
            "\\* default transition of each <history>, and the document's own. A block of"
                .to_string(),
            "\\* executable content is named by where it is written, and a condition by"
                .to_string(),
            "\\* its expression. An event is a variant whose tag is its name written as an"
                .to_string(),
            "\\* identifier. Each operator after the tables is AppendixD.tla's of the same"
                .to_string(),
            "\\* name with what the tables fix computed (a partial evaluation, Jones,".to_string(),
            "\\* Gomard and Sestoft 1993): the configuration is the record active of one"
                .to_string(),
            "\\* flag a state, each history's value is one too (recorded), each queue is a"
                .to_string(),
            "\\* record of as many slots as its capacity, and a selection picks a row or 0"
                .to_string(),
            "\\* for each atomic state in document order. The".to_string(),
            format!(
                "\\* module {} instantiates AppendixD.tla over the same tables and checks",
                head.machine
            ),
            "\\* that every step of this one is Appendix D's (Refines).".to_string(),
            super::semantics_mark(),
        ] {
            line(&comment);
        }
        line(&format!(
            "EXTENDS {}, {}",
            EXTENDED.join(", "),
            head.assumptions
        ));
        line("");
        text.push_str(head.aliases);
        text.push_str(&self.flat_types());
        text.push_str(&flat_parameters());
        text.push_str(
            "\nvars == <<active, recorded, datamodel, internalQueue, externalQueue, delayed,\n          \
             currentEvent, phase, told, arrived, outcome, invoking, services, awaited>>\n\n",
        );
        let states = quoted(&self.states);
        let histories = quoted(&doc.histories);
        text.push_str(&format!(
            "\\* The states a configuration may hold, and the histories.\n\
             \\* @type: Set(Str);\nFlatStates == {{{}}}\n\n\
             \\* @type: Set(Str);\nFlatHistories == {{{}}}\n\n",
            states.join(", "),
            histories.join(", ")
        ));
        text.push_str(&self.refinement_mapping());
        text.push_str(ANSWERS);
        text.push_str(head.tables);
        text.push_str(&self.queues());

        let mut rows_by_state = Vec::new();
        for (s, rows) in doc.transitions_of.iter().enumerate().take(doc.ids.len()) {
            if !rows.is_empty() {
                let numbers: Vec<String> = rows.iter().map(usize::to_string).collect();
                rows_by_state.push(format!("{} -> <<{}>>", self.quoted(s), numbers.join(", ")));
            }
        }
        let rows_text = if rows_by_state.is_empty() {
            "<<>>".to_string()
        } else {
            let arms: Vec<String> = rows_by_state
                .iter()
                .enumerate()
                .map(|(at, arm)| {
                    let lead = if at == 0 {
                        "\n    CASE s = "
                    } else {
                        "\n      [] s = "
                    };
                    format!("{lead}{arm}")
                })
                .collect();
            format!("{}\n      [] OTHER -> <<>>", arms.concat())
        };
        text.push_str(&format!(
            "\\* The rows written in each state, in document order (AppendixD.tla's\n\
             \\* TransitionsOf), which a trace names a row by.\n\
             \\* @type: Str => Seq(Int);\nTransitionsOf(s) =={}{rows_text}\n\n",
            if rows_by_state.is_empty() { " " } else { "" }
        ));
        let mut pairs = Vec::new();
        for &s in &self.states {
            for &a in &doc.ancestors[s] {
                if a != doc.root {
                    pairs.push(format!("<<{}, {}>>", self.quoted(s), self.quoted(a)));
                }
            }
        }
        text.push_str(&format!(
            "\\* Each state and a proper ancestor of it (AppendixD.tla's IsDescendant).\n\
             \\* @type: Set(<<Str, Str>>);\nDescendantPairs == {{{}}}\n\n",
            pairs.join(",\n                    ")
        ));
        text.push_str(MACHINE);

        text.push_str(&format!(
            "{eventless_stages}\\* AppendixD.tla's SelectEventlessTransitions.\n\
             \\* @type: $fmachine => $fselection;\nSelectEventlessTransitions(m) ==\n{eventless}\n\n\
             {evented_stages}\\* AppendixD.tla's SelectTransitions.\n\
             \\* @type: ($event, $fmachine) => $fselection;\nSelectTransitions(e, m) ==\n{evented}\n\n"
        ));
        let slots = self.slots.len();
        let taken: Vec<String> = (1..=slots).map(|i| format!("sel.pick[{i}] # 0")).collect();
        let fired: Vec<String> = (1..=slots)
            .map(|i| format!("(IF sel.pick[{i}] # 0 THEN <<sel.pick[{i}]>> ELSE <<>>)"))
            .collect();
        text.push_str(&format!(
            "\\* The selection takes a row.\n\\* @type: $fselection => Bool;\nFires(sel) == {}\n\n\
             \\* The rows the selection takes, in the order taken.\n\
             \\* @type: $fselection => Seq(Int);\nFired(sel) == {}\n\n",
            if taken.is_empty() {
                "FALSE".to_string()
            } else {
                taken.join(" \\/ ")
            },
            if fired.is_empty() {
                "<<>>".to_string()
            } else {
                fired.join(" \\o ")
            },
        ));
        let (stages, microstep) = self.microstep(&picks);
        text.push_str(&format!(
            "{stages}\\* AppendixD.tla's Microstep.\n\
             \\* @type: ($fselection, $fmachine) => $fresult;\nMicrostep(sel, m) ==\n{microstep}\n\n"
        ));
        text.push_str(&self.waiting_calls());
        text.push_str(MACROSTEP);
        text.push_str(&init_text());
        let (stages, start) = self.start();
        text.push_str(&format!(
            "{stages}\\* AppendixD.tla's StartFrom.\n\
             \\* @type: $fmachine => $fresult;\nStartFrom(m) ==\n{start}\n\n"
        ));
        text.push_str(STEPS_BEFORE_STOP);
        let finals: Vec<usize> = self
            .states
            .iter()
            .copied()
            .filter(|&s| doc.is_final(s) && doc.parent[s] == doc.root)
            .collect();
        let mut outcome = "None".to_string();
        for &s in finals.iter().rev() {
            outcome = format!("IF {} THEN {} ELSE {outcome}", flag(s), self.quoted(s));
        }
        let (stages, stop) = self.stop();
        text.push_str(&format!(
            "{stages}\\* AppendixD.tla's StopResult.\n\\* @type: $fresult;\nStopResult ==\n{stop}\n\n\
             \\* AppendixD.tla's StopOutcome: the first top-level final state active.\n\
             \\* @type: Str;\nStopOutcome == {outcome}\n\n"
        ));
        let (stages, answers) = self.invoke_answers();
        text.push_str(&format!(
            "\\* AppendixD.tla's CanInvoke.\n\\* @type: Bool;\n\
             CanInvoke == phase = \"loop\" /\\ invoking # {{}} /\\ MacrostepDone(Machine)\n\n\
             {stages}\\* AppendixD.tla's InvokeAnswers.\n\\* @type: Set($fanswer);\n\
             InvokeAnswers ==\n{answers}\n\n\
             \\* A computation of the calls is Beyond.\n\\* @type: Bool;\n\
             InvokeCut == \\E a \\in InvokeAnswers : a.cut\n\n"
        ));
        // docs/adr/0243, D5: an entry of a journal a state takes comes from
        // outside only while a state that takes it is active.
        text.push_str(&format!(
            "\\* AppendixD.tla's Handed.\n\\* @type: $event => Bool;\nHanded(e) ==\n    \
             VariantTag(e) \\in DOMAIN {DOCUMENT_PREFIX}Takers => \
             {DOCUMENT_PREFIX}Takers[VariantTag(e)] \\cap configuration # {{}}\n\n"
        ));
        text.push_str(STEPS);

        let any_active: Vec<String> = self.states.iter().map(|&s| flag(s)).collect();
        let started = if any_active.is_empty() {
            "FALSE".to_string()
        } else {
            any_active.join(" \\/ ")
        };
        let compound: Vec<String> = self
            .states
            .iter()
            .filter(|&&s| doc.is_compound(s))
            .map(|&s| format!("{} => {} = 1", flag(s), count(&doc.children[s])))
            .collect();
        let parallel: Vec<String> = self
            .states
            .iter()
            .filter(|&&s| doc.is_parallel(s) && !doc.children[s].is_empty())
            .map(|&s| {
                let every: Vec<String> = doc.children[s].iter().map(|&c| flag(c)).collect();
                format!("{} => ({})", flag(s), every.join(" /\\ "))
            })
            .collect();
        let closed: Vec<String> = self
            .states
            .iter()
            .filter(|&&s| doc.parent[s] != doc.root)
            .map(|&s| format!("{} => {}", flag(s), flag(doc.parent[s])))
            .collect();
        text.push_str(&format!(
            "\\* AppendixD.tla's Unstarted holds no state, and its StopResult leaves none.\n\
             \\* @type: Bool;\n\
             {INACTIVE_BEFORE_AND_AFTER} == phase \\in {{\"start\", \"end\"}} => active = Inactive\n\n"
        ));
        text.push_str(&format!(
            "\\* AppendixD.tla's LegalConfiguration, of the configuration active holds.\n\
             \\* @type: Bool;\nOneChildOfScxml ==\n    ({started}) => {} = 1\n\
             \\* @type: Bool;\nOneChildOfCompound =={}\n\
             \\* @type: Bool;\nEveryChildOfParallel =={}\n\
             \\* @type: Bool;\nAncestorsClosed =={}\n\
             \\* No history is a state active holds.\n\
             \\* @type: Bool;\nNoPseudoState == TRUE\n\n",
            count(&doc.children[doc.root]),
            bullets(compound),
            bullets(parallel),
            bullets(closed),
        ));
        text.push_str(ORDERS);
        text.push_str(&self.types(&finals));
        if head.w3c_verdict {
            text.push_str(
                "\\* The test's verdict: the session never ends in fail, and it ends in pass.\n\
                 NeverFails == outcome # \"fail\"\n\
                 Passes == <>(outcome = \"pass\")\n",
            );
        }
        text.push_str("====\n");
        text
    }
}

/// A queue the flat module holds as a record of slots: the prefix of its
/// operators' names, the alias of its record's type, the constant a run
/// gives its capacity in, and its slots, at least that capacity. A record of
/// fixed fields is what a symbolic run reads without a fold, where a
/// sequence of a length the state decides is not.
struct QueueKind {
    prefix: &'static str,
    alias: &'static str,
    capacity: &'static str,
    slots: usize,
    /// The type of what a slot holds: an event, or a send pending
    /// (Effects.tla's `$pending`).
    element: &'static str,
}

impl QueueKind {
    /// The constant a run gives its capacity in.
    fn capacity(&self) -> String {
        self.capacity.to_string()
    }

    /// What a slot past the count holds: the event of no name, or a send
    /// pending of it, of no id, of the mark no send pending holds, due onto
    /// the external queue and telling no output.
    fn none(&self) -> String {
        let event = format!("{DOCUMENT_PREFIX}NoEvent");
        if self.element == PENDING {
            format!(
                "[event |-> {event}, id |-> Absent, mark |-> 0, internal |-> FALSE, out |-> <<>>]"
            )
        } else {
            event
        }
    }

    /// A record of `fields`, one a line.
    fn record(fields: &[String]) -> String {
        format!("    [{}]", fields.join(",\n     "))
    }

    /// `prefixEmpty`: the queue of no event.
    fn empty(&self) -> String {
        let mut fields = vec!["len |-> 0".to_string(), "over |-> FALSE".to_string()];
        fields.extend((1..=self.slots).map(|k| format!("s{k} |-> {}", self.none())));
        format!(
            "\\* The queue of no event.\n\\* @type: ${};\n{}Empty ==\n{}\n\n",
            self.alias,
            self.prefix,
            Self::record(&fields)
        )
    }

    /// `prefixCat(q, s)`: the events of `q`, then those of `s`
    /// (AppendixD.tla's `\o`), with `over` where they are more than the
    /// capacity.
    fn cat(&self) -> String {
        let capacity = self.capacity();
        let mut fields = vec![
            "len |-> q.len + Len(s)".to_string(),
            format!("over |-> q.over \\/ q.len + Len(s) > {capacity}"),
        ];
        fields.extend((1..=self.slots).map(|k| {
            format!(
                "s{k} |-> IF {k} <= q.len THEN q.s{k} ELSE IF {k} - q.len <= Len(s) THEN s[{k} - q.len] \
                 ELSE {}",
                self.none()
            )
        }));
        format!(
            "\\* The events of q, then those of s (AppendixD.tla's \\o), with over where\n\
             \\* they are more than the capacity.\n\
             \\* @type: (${alias}, Seq({element})) => ${alias};\n{}Cat(q, s) ==\n{}\n\n",
            self.prefix,
            Self::record(&fields),
            alias = self.alias,
            element = self.element,
        )
    }

    /// `prefixOf(q, s, peak)`: the sends `s` in the slots of `q`, with
    /// `over` where `q` was or where the most held at once while they were
    /// made, `peak`, are more than the capacity (Effects.tla's `Timed` and
    /// `TimedPeak`).
    fn of(&self) -> String {
        let capacity = self.capacity();
        let mut fields = vec![
            "len |-> Len(s)".to_string(),
            format!("over |-> q.over \\/ peak > {capacity}"),
        ];
        fields.extend(
            (1..=self.slots)
                .map(|k| format!("s{k} |-> IF {k} <= Len(s) THEN s[{k}] ELSE {}", self.none())),
        );
        format!(
            "\\* The sends s in the slots of q, with over where q was or where the most\n\
             \\* held at once while they were made, peak, are more than the capacity\n\
             \\* (Effects.tla's Timed and TimedPeak).\n\
             \\* @type: (${alias}, Seq({element}), Int) => ${alias};\n{}Of(q, s, peak) ==\n{}\n\n",
            self.prefix,
            Self::record(&fields),
            alias = self.alias,
            element = self.element,
        )
    }

    /// `prefixTail(q)`: `q` without its first event (AppendixD.tla's
    /// `Tail`).
    fn tail(&self) -> String {
        let mut fields = vec![
            "len |-> q.len - 1".to_string(),
            "over |-> q.over".to_string(),
        ];
        fields.extend((1..=self.slots).map(|k| {
            if k < self.slots {
                format!("s{k} |-> q.s{}", k + 1)
            } else {
                format!("s{k} |-> {}", self.none())
            }
        }));
        format!(
            "\\* The events of q but its first (AppendixD.tla's Tail).\n\
             \\* @type: ${alias} => ${alias};\n{}Tail(q) ==\n{}\n\n",
            self.prefix,
            Self::record(&fields),
            alias = self.alias,
        )
    }

    /// `prefixAt(q, i)`: the event at the place `i` of `q`.
    fn at(&self) -> String {
        let arms: Vec<String> = (1..=self.slots)
            .map(|k| {
                let lead = if k == 1 { "    CASE" } else { "      []" };
                format!("{lead} i = {k} -> q.s{k}")
            })
            .collect();
        format!(
            "\\* The event at the place i of q.\n\
             \\* @type: (${}, Int) => {};\n{}At(q, i) ==\n{}\n      [] OTHER -> {}\n\n",
            self.alias,
            self.element,
            self.prefix,
            arms.join("\n"),
            self.none()
        )
    }

    /// `prefixRemove(q, i)`: `q` without the event at the place `i`
    /// (AppendixD.tla's `SubSeq(q, 1, i - 1) \o SubSeq(q, i + 1, Len(q))`).
    fn remove(&self) -> String {
        let mut fields = vec![
            "len |-> q.len - 1".to_string(),
            "over |-> q.over".to_string(),
        ];
        fields.extend((1..=self.slots).map(|k| {
            let after = if k < self.slots {
                format!("q.s{}", k + 1)
            } else {
                self.none()
            };
            format!("s{k} |-> IF {k} < i THEN q.s{k} ELSE {after}")
        }));
        format!(
            "\\* The events of q but the one at the place i.\n\
             \\* @type: (${alias}, Int) => ${alias};\n{}Remove(q, i) ==\n{}\n\n",
            self.prefix,
            Self::record(&fields),
            alias = self.alias,
        )
    }

    /// `prefixSeq(q)`: the events `q` holds, as the sequence AppendixD.tla
    /// holds them, the refinement mapping of the queue.
    fn sequence(&self) -> String {
        let capacity = self.capacity();
        let slots: Vec<String> = (1..=self.slots).map(|k| format!("q.s{k}")).collect();
        format!(
            "\\* The events q holds, as the sequence AppendixD.tla holds.\n\
             \\* @type: ${} => Seq({});\n{}\n\n",
            self.alias,
            self.element,
            wrapped(
                &format!("{}Seq(q) == SubSeq(<<", self.prefix),
                &slots,
                &format!(">>, 1, IF q.len > {capacity} THEN {capacity} ELSE q.len)")
            )
        )
    }
}

/// The aliases of the flat module's records after those of its
/// configuration, history values and queues ([`Flat::flat_types`]): the
/// machine; what a step tells; a step's result; and a selection, a row or 0
/// of each slot.
const FLAT_TYPES: &str = r##"  @typeAlias: fmachine = {conf: $fconf, hist: $fhist, data: $data,
                          intq: $fqueue, extq: $fqueue, delayed: $fdelayed, armed: $fdelayed,
                          event: $event, phase: Str, calls: Seq($call), cut: Bool,
                          made: Seq($made), inv: Set(Str)};
  @typeAlias: fawaited = {state: Str, events: Seq($event)};
  @typeAlias: fanswer = {intq: Seq($event), extq: Seq($event), wait: Seq($fawaited),
                         services: $services, kept: Bool, cut: Bool};
  @typeAlias: ftold = {exited: Seq(Str), fired: Seq(Int), entered: Seq(Str), called: Seq($call)};
  @typeAlias: fresult = {m: $fmachine, told: $ftold};
  @typeAlias: fselection = {pick: Seq(Int), raise: Seq($event), cut: Bool};
*)
FlatTypes == TRUE

"##;

/// The constants a configuration gives a flat module that its assumptions
/// module does not declare, each with its type: the `<scxml>` element and the
/// events from outside, whose types name the module's states and events; and
/// its variables: Appendix D's, but for the configuration and the history
/// values, each a record of flags, and with each queue a record of slots.
fn flat_parameters() -> String {
    let mut text = String::from(
        "CONSTANTS\n    \
         \\* the <scxml> element, which is no state\n    \
         \\* @type: Str;\n    \
         Root,\n    \
         \\* the events that may come from outside\n    \
         \\* @type: Set($event);\n    \
         Outside\n",
    );
    text.push_str(FLAT_VARIABLES);
    text
}

const FLAT_VARIABLES: &str = r##"
VARIABLES
    \* the active states, a flag of each state of FlatStates
    \* @type: $fconf;
    active,
    \* the states each history holds, a record of such flags a history
    \* @type: $fhist;
    recorded,
    \* @type: $data;
    datamodel,
    \* @type: $fqueue;
    internalQueue,
    \* @type: $fqueue;
    externalQueue,
    \* @type: $fdelayed;
    delayed,
    \* @type: $event;
    currentEvent,
    \* @type: Str;
    phase,
    \* @type: $ftold;
    told,
    \* @type: Int;
    arrived,
    \* @type: Str;
    outcome,
    \* the states left to invoke once the macrostep is done
    \* @type: Set(Str);
    invoking,
    \* the state of the seams the document calls
    \* @type: $services;
    services,
    \* the completions of the calls that wait, each with the state that made
    \* its call
    \* @type: Seq($fawaited);
    awaited
"##;

/// AppendixD.tla's Machine, NoTold, Unstarted, Kept and RunBlock, over the
/// flat machine; a block is run only where the document writes one.
const MACHINE: &str = r##"\* AppendixD.tla's Machine.
\* @type: $fmachine;
Machine == [conf |-> active, hist |-> recorded, data |-> datamodel,
            intq |-> internalQueue, extq |-> externalQueue, delayed |-> delayed,
            armed |-> delayed, event |-> currentEvent, phase |-> phase, calls |-> <<>>,
            cut |-> FALSE, made |-> <<>>, inv |-> invoking]

\* @type: $ftold;
NoTold == [exited |-> <<>>, fired |-> <<>>, entered |-> <<>>, called |-> <<>>]

\* AppendixD.tla's Unstarted.
\* @type: $fmachine;
Unstarted == [conf |-> Inactive, hist |-> UnrecordedHistories,
              data |-> DocData0, intq |-> QueueEmpty, extq |-> QueueEmpty,
              delayed |-> DelayedEmpty, armed |-> DelayedEmpty,
              event |-> DocNoEvent, phase |-> "start", calls |-> <<>>, cut |-> FALSE,
              made |-> <<>>, inv |-> {}]

\* @type: $fmachine => $fmachine;
Kept(m) == [m EXCEPT !.calls = <<>>, !.cut = FALSE, !.made = <<>>]

\* AppendixD.tla's RunBlock, of a block the document writes: the block's
\* timers run on the sends pending as it begins (Effects.tla's Timed), the
\* most held at once while they ran is held to the capacity, and the sends
\* they made are told by mark and delay (Effects.tla's TimedMade).
\* @type: (Str, $fmachine) => $fmachine;
RunBlock(b, m) ==
    LET blockPending == DelayedSeq(m.delayed)
        blockArmed == DelayedSeq(m.armed)
        blockEffect == DocExecute(b, m.data, m.event, m.conf, blockPending)
    IN  [m EXCEPT !.data = blockEffect.data, !.intq = QueueCat(@, blockEffect.raise),
                  !.extq = QueueCat(@, blockEffect.send),
                  !.delayed = DelayedOf(@, Timed(blockPending, blockEffect.timers, blockArmed),
                                        TimedPeak(blockPending, blockEffect.timers, blockArmed)),
                  !.calls = @ \o blockEffect.call, !.cut = @ \/ blockEffect.cut,
                  !.made = @ \o TimedMade(blockPending, blockEffect.timers, blockArmed)]

"##;

/// AppendixD.tla's TakeEvent, NextInMacrostep, MacrostepDone, Settled and
/// Becomes, which reads `NotCancelled` ([`Flat::waiting_calls`]).
const MACROSTEP: &str = r##"\* AppendixD.tla's TakeEvent.
\* @type: $fmachine => $fresult;
TakeEvent(m) ==
    LET tk_sel == SelectTransitions(m.event, m)
        tk_raised == [m EXCEPT !.intq = QueueCat(@, tk_sel.raise), !.cut = @ \/ tk_sel.cut]
    IN  IF Fires(tk_sel) THEN Microstep(tk_sel, tk_raised)
        ELSE [m |-> tk_raised, told |-> NoTold]

\* AppendixD.tla's NextInMacrostep. Its two branches, a microstep on the
\* eventless selection and TakeEvent of the event taken off the internal
\* queue, each end in a microstep; the selection that fires and the machine
\* it runs on are chosen first, so the microstep is written once and a
\* symbolic run expands it once (docs/adr/0156, D17, decision 7).
\* @type: $fmachine => $fresult;
NextInMacrostep(m) ==
    LET nm_sel == SelectEventlessTransitions(m)
        nm_raised == [m EXCEPT !.intq = QueueCat(@, nm_sel.raise), !.cut = @ \/ nm_sel.cut]
        nm_eventless == Fires(nm_sel)
        nm_taken == [nm_raised EXCEPT !.intq = QueueTail(@), !.event = nm_raised.intq.s1]
        nm_evsel == SelectTransitions(nm_taken.event, nm_taken)
        nm_in == IF nm_eventless THEN nm_raised
                 ELSE [nm_taken EXCEPT !.intq = QueueCat(@, nm_evsel.raise),
                                       !.cut = @ \/ nm_evsel.cut]
        nm_fsel == IF nm_eventless THEN nm_sel ELSE nm_evsel
    IN  IF ~nm_eventless /\ nm_raised.intq.len = 0 THEN [m |-> nm_raised, told |-> NoTold]
        ELSE IF Fires(nm_fsel) THEN Microstep(nm_fsel, nm_in)
        ELSE [m |-> nm_in, told |-> NoTold]

\* AppendixD.tla's MacrostepDone.
\* @type: $fmachine => Bool;
MacrostepDone(m) ==
    LET md_sel == SelectEventlessTransitions(m)
    IN  ~Fires(md_sel) /\ m.intq.len + Len(md_sel.raise) = 0

\* AppendixD.tla's Settled.
\* @type: Bool;
Settled == phase = "loop" /\ MacrostepDone(Machine) /\ invoking = {} /\ externalQueue.len = 0

\* AppendixD.tla's TurnOpened.
\* @type: Set($data);
TurnOpened == IF Settled THEN DocSample(FALSE, datamodel) ELSE {datamodel}

\* @type: $fresult => Bool;
Becomes(r) ==
    /\ active' = r.m.conf
    /\ recorded' = r.m.hist
    /\ datamodel' = r.m.data
    /\ internalQueue' = r.m.intq
    /\ externalQueue' = r.m.extq
    /\ delayed' = r.m.delayed
    /\ currentEvent' = r.m.event
    /\ phase' = r.m.phase
    /\ told' = r.told
    /\ invoking' = r.m.inv
    /\ services' = services
    /\ awaited' = NotCancelled(awaited, r.told.exited)

"##;

/// How each variable of the flat module starts (AppendixD.tla's Init), in
/// the order the module declares them: the variable, `=` or `\in`, and the
/// value or the set over the module's definitions, each name of the module's
/// own written after `{q}`, which is empty in the module and the name of an
/// instance where a composition that holds a copy of the module restarts it
/// (docs/adr/0214, the amendment of 2026-12-09, S20).
pub(crate) const STARTS: [(&str, &str, &str); 14] = [
    ("active", "=", "{q}Unstarted.conf"),
    ("recorded", "=", "{q}Unstarted.hist"),
    ("datamodel", "\\in", "{q}DocSample(TRUE, {q}Unstarted.data)"),
    ("internalQueue", "=", "{q}Unstarted.intq"),
    ("externalQueue", "=", "{q}Unstarted.extq"),
    ("delayed", "=", "{q}Unstarted.delayed"),
    ("currentEvent", "=", "{q}Unstarted.event"),
    ("phase", "=", "{q}Unstarted.phase"),
    ("told", "=", "{q}NoTold"),
    ("arrived", "=", "0"),
    ("outcome", "=", "{q}None"),
    ("invoking", "=", "{q}Unstarted.inv"),
    ("services", "\\in", "{q}DocServicesStart"),
    ("awaited", "=", "<<>>"),
];

/// AppendixD.tla's Init, as [`STARTS`] says each variable starts.
fn init_text() -> String {
    let mut text = String::from("\\* AppendixD.tla's Init.\n\\* @type: Bool;\nInit ==\n");
    for (variable, relation, value) in STARTS {
        text.push_str(&format!(
            "    /\\ {variable} {relation} {}\n",
            value.replace("{q}", "")
        ));
    }
    text.push('\n');
    text
}

/// AppendixD.tla's guards and results of the steps before the exit.
const STEPS_BEFORE_STOP: &str = r##"\* @type: Bool;
CanStart == phase = "start"
\* @type: $fresult;
StartResult == StartFrom(Machine)

\* @type: $fselection;
EventlessSelection == SelectEventlessTransitions(Machine)

\* @type: Bool;
CanEventless == phase = "loop" /\ Fires(EventlessSelection)
\* @type: $fresult;
EventlessResult == NextInMacrostep(Machine)

\* @type: Bool;
CanInternal ==
    /\ phase = "loop"
    /\ ~Fires(EventlessSelection)
    /\ internalQueue.len + Len(EventlessSelection.raise) # 0
\* @type: $fresult;
InternalResult == NextInMacrostep(Machine)

\* @type: Bool;
CanExternal ==
    /\ phase = "loop"
    /\ externalQueue.len # 0
    /\ RunToCompletion => (MacrostepDone(Machine) /\ invoking = {})
\* @type: $fresult;
ExternalResult == TakeEvent([Machine EXCEPT !.extq = QueueTail(@), !.event = externalQueue.s1])

\* @type: Bool;
CanStop == phase = "exit"

"##;

/// AppendixD.tla's NoAnswer and AnswerAfter, which the operator `DocInvoke`
/// of the tables reads.
const ANSWERS: &str = r##"\* AppendixD.tla's NoAnswer.
\* @type: $services => $fanswer;
NoAnswer(sv) == [intq |-> <<>>, extq |-> <<>>, wait |-> <<>>, services |-> sv, kept |-> TRUE, cut |-> FALSE]

\* AppendixD.tla's AnswerAfter.
\* @type: ($fanswer, $fanswer) => $fanswer;
AnswerAfter(a, b) ==
    [intq |-> a.intq \o b.intq, extq |-> a.extq \o b.extq, wait |-> a.wait \o b.wait,
     services |-> b.services, kept |-> a.kept /\ b.kept, cut |-> a.cut \/ b.cut]

"##;

/// AppendixD.tla's CutHere, the steps, the environment, the specification
/// and its fairness.
const STEPS: &str = r##"\* AppendixD.tla's CutHere.
\* @type: Bool;
CutHere ==
    \/ CanStart /\ StartResult.m.cut
    \/ phase = "loop" /\ EventlessSelection.cut
    \/ CanEventless /\ EventlessResult.m.cut
    \/ CanInternal /\ InternalResult.m.cut
    \/ CanExternal /\ ExternalResult.m.cut
    \/ CanStop /\ StopResult.m.cut
    \/ CanInvoke /\ InvokeCut

\* The cut a step of the loop can reach. The start, the loop and the exit
\* are distinct phases, so CutHere under a step's guard is its own phase's
\* part; the loop's steps share all of the loop's, since an eventless step
\* and an external one are both enabled where RunToCompletion is taken out.
\* Each step carries only its phase's cut, so a symbolic run does not
\* expand the other phases' results in it (docs/adr/0156, D17, decision 7).
\* @type: Bool;
CutInLoop ==
    \/ EventlessSelection.cut
    \/ (CanEventless \/ CanInternal) /\ EventlessResult.m.cut
    \/ CanExternal /\ ExternalResult.m.cut
    \/ CanInvoke /\ InvokeCut

\* @type: Bool;
Start == CanStart /\ ~StartResult.m.cut /\ Becomes(StartResult) /\ UNCHANGED <<arrived, outcome>>

\* AppendixD.tla's Eventless and Internal, which the trace and properties
\* modules name; Step takes them as Macrostep.
\* @type: Bool;
Eventless == CanEventless /\ ~CutInLoop /\ Becomes(EventlessResult) /\ UNCHANGED <<arrived, outcome>>

\* @type: Bool;
Internal == CanInternal /\ ~CutInLoop /\ Becomes(InternalResult) /\ UNCHANGED <<arrived, outcome>>

\* Eventless \/ Internal: both results are NextInMacrostep(Machine), so the
\* step is written with it once.
\* @type: Bool;
Macrostep ==
    /\ CanEventless \/ CanInternal
    /\ ~CutInLoop
    /\ Becomes(EventlessResult)
    /\ UNCHANGED <<arrived, outcome>>

\* @type: Bool;
External == CanExternal /\ ~CutInLoop /\ Becomes(ExternalResult) /\ UNCHANGED <<arrived, outcome>>

\* @type: Bool;
Stop ==
    CanStop /\ ~StopResult.m.cut /\ Becomes(StopResult) /\ outcome' = StopOutcome /\ UNCHANGED arrived

\* AppendixD.tla's Call: the queues are records of slots.
\* @type: Bool;
Call ==
    /\ CanInvoke
    /\ ~CutInLoop
    /\ \E a \in InvokeAnswers :
           /\ internalQueue' = QueueCat(internalQueue, a.intq)
           /\ externalQueue' = QueueCat(externalQueue, a.extq)
           /\ awaited' = awaited \o a.wait
           /\ services' = a.services
    /\ invoking' = {}
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, datamodel, delayed, currentEvent, phase, arrived,
                   outcome>>

\* AppendixD.tla's DueReady, of a place i the delayed sends hold: the
\* machine is running, settled where ArriveSettled holds, and, for a send to
\* the internal queue, between macrosteps, once the calls the macrostep left
\* to make are made.
\* @type: Int => Bool;
DueReady(i) ==
    /\ phase = "loop"
    /\ i <= delayed.len
    /\ ArriveSettled => Settled
    /\ DelayedAt(delayed, i).internal => (MacrostepDone(Machine) /\ invoking = {})

\* AppendixD.tla's Due, of a place i the delayed sends hold: its event onto
\* the internal queue where the send was made to it, onto the external queue
\* where it was made to the session itself, and one made out of the session
\* told as the output it is.
\* @type: Int => Bool;
Due(i) ==
    LET du_send == DelayedAt(delayed, i)
    IN  /\ DueReady(i)
        /\ internalQueue' = IF du_send.internal THEN QueueCat(internalQueue, <<du_send.event>>)
                            ELSE internalQueue
        /\ externalQueue' = IF du_send.internal \/ du_send.out # <<>> THEN externalQueue
                            ELSE QueueCat(externalQueue, <<du_send.event>>)
        /\ delayed' = DelayedRemove(delayed, i)
        /\ datamodel' \in IF du_send.out = <<>> THEN TurnOpened ELSE {datamodel}
        /\ told' = [NoTold EXCEPT !.called = du_send.out]
        /\ UNCHANGED <<active, recorded, currentEvent, phase, arrived, outcome, invoking,
                       services, awaited>>

\* AppendixD.tla's Arrive.
\* @type: $event => Bool;
Arrive(e) ==
    /\ phase = "loop"
    /\ Handed(e)
    /\ IF ArriveSettled THEN Settled ELSE arrived < MaxOutside
    /\ externalQueue' = QueueCat(externalQueue, <<e>>)
    /\ arrived' = IF ArriveSettled THEN arrived ELSE arrived + 1
    /\ datamodel' \in TurnOpened
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, internalQueue, delayed,
                   currentEvent, phase, outcome, invoking, services, awaited>>

\* AppendixD.tla's CompleteReady.
\* @type: Bool;
CompleteReady == phase = "loop" /\ (ArriveSettled => Settled)

\* AppendixD.tla's Complete, of a place i the completions held hold.
\* @type: Int => Bool;
Complete(i) ==
    /\ CallsComplete
    /\ CompleteReady
    /\ i <= Len(awaited)
    /\ externalQueue' = QueueCat(externalQueue, awaited[i].events)
    /\ awaited' = SubSeq(awaited, 1, i - 1) \o SubSeq(awaited, i + 1, Len(awaited))
    /\ datamodel' \in TurnOpened
    /\ told' = NoTold
    /\ UNCHANGED <<active, recorded, internalQueue, delayed,
                   currentEvent, phase, arrived, outcome, invoking, services>>

\* AppendixD.tla's CanComplete.
\* @type: Bool;
CanComplete == CallsComplete /\ CompleteReady /\ awaited # <<>>

\* AppendixD.tla's Completes.
\* @type: Bool;
Completes == \E i \in 1..WaitingCalls : Complete(i)

\* The machine's own steps, which LiveSpec's fairness is of.
\* @type: Bool;
Step == Start \/ Macrostep \/ External \/ Stop

\* One disjunct a named action, Step's written out beside the environment's,
\* so each action is an obligation of its own: of an inductive invariant,
\* that the action keeps it (docs/adr/0156, D4).
\* @type: Bool;
Next ==
    \/ Start
    \/ Macrostep
    \/ External
    \/ Stop
    \/ Call
    \/ \E i \in 1..DelayedCapacity : Due(i)
    \/ \E e \in Outside : Arrive(e)
    \/ \E i \in 1..WaitingCalls : Complete(i)

\* @type: Bool;
Spec == Init /\ [][Next]_vars

\* AppendixD.tla's Moves.
\* @type: $fresult => Bool;
Moves(r) == Kept(r.m) # Machine \/ r.told # told

\* AppendixD.tla's StepEnabled.
\* @type: Bool;
StepEnabled ==
    \/ CanStart /\ Moves(StartResult)
    \/ CanEventless /\ Moves(EventlessResult)
    \/ CanInternal /\ Moves(InternalResult)
    \/ CanExternal /\ Moves(ExternalResult)
    \/ CanStop /\ (Moves(StopResult) \/ StopOutcome # outcome)

\* AppendixD.tla's LiveSpec.
\* @type: Bool;
LiveSpec ==
    /\ Spec
    /\ []<>(~StepEnabled) \/ []<><<Step>>_vars
    /\ []<>(~CanInvoke) \/ []<><<Call>>_vars
    /\ []<>(~CanComplete) \/ []<><<Completes>>_vars

\* AppendixD.tla's CallsKeepPreconditions.
\* @type: Bool;
CallsKeepPreconditions == CanInvoke => \A a \in InvokeAnswers : a.kept

"##;

/// AppendixD.tla's LegalConfiguration, ChildrenExitFirst, ParentsEnterFirst
/// and EnterOnlyInactive, over what the flat module holds.
const ORDERS: &str = r##"\* @type: Bool;
LegalConfiguration ==
    /\ OneChildOfScxml
    /\ OneChildOfCompound
    /\ EveryChildOfParallel
    /\ AncestorsClosed
    /\ NoPseudoState

\* AppendixD.tla's ChildrenExitFirst.
\* @type: Bool;
ChildrenExitFirst ==
    \A i, j \in DOMAIN told.exited :
        i < j => <<told.exited[j], told.exited[i]>> \notin DescendantPairs

\* AppendixD.tla's ParentsEnterFirst.
\* @type: Bool;
ParentsEnterFirst ==
    \A i, j \in DOMAIN told.entered :
        i < j => <<told.entered[i], told.entered[j]>> \notin DescendantPairs

\* AppendixD.tla's EnterOnlyInactive.
\* @type: Bool;
EnterOnlyInactive ==
    [][\A i \in DOMAIN told'.entered :
           told'.entered[i] \in configuration =>
               \E j \in DOMAIN told'.exited : told'.exited[j] = told'.entered[i]]_vars

"##;

#[cfg(test)]
mod tests {
    use super::super::document_model::{self, Options};
    use super::super::FormalError;
    use super::*;
    use crate::model::SCXMLModel;
    use crate::parser::SCXMLParser;

    fn model_of(text: &str) -> SCXMLModel {
        let mut model = SCXMLParser::new().parse_string(text, "doc").expect("parse");
        crate::analyzer::analyze(&mut model, "");
        model
    }

    /// The document's model: its module, its flat module and its tables.
    fn written(text: &str) -> document_model::DocumentModel {
        document_model::write(&model_of(text), "doc.scxml", Options::default()).expect("a model")
    }

    /// The variables a composition restarts a copy of the module by
    /// (`STARTS`) are those the module declares, in its order, and Init
    /// starts each as `STARTS` says. Turns red if a variable is declared that
    /// `STARTS` does not name, or if `init_text` writes another Init.
    #[test]
    fn a_copy_restarts_every_variable_the_flat_module_declares_as_init_starts_it() {
        let declared: Vec<&str> = FLAT_VARIABLES
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with("\\*") && *line != "VARIABLES")
            .map(|line| line.trim_end_matches(','))
            .collect();
        let started: Vec<&str> = STARTS.iter().map(|(variable, _, _)| *variable).collect();
        assert_eq!(declared, started);
        let flat = written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a">
                <state id="a"/>
            </scxml>"#,
        )
        .flat;
        assert!(
            flat.contains(
                "\nInit ==\n    /\\ active = Unstarted.conf\n    /\\ recorded = Unstarted.hist\n    \
                 /\\ datamodel \\in DocSample(TRUE, Unstarted.data)\n    /\\ internalQueue = \
                 Unstarted.intq\n    /\\ externalQueue = Unstarted.extq\n    /\\ delayed = \
                 Unstarted.delayed\n    /\\ currentEvent = Unstarted.event\n    /\\ phase = \
                 Unstarted.phase\n    /\\ told = NoTold\n    /\\ arrived = 0\n    /\\ outcome = \
                 None\n    /\\ invoking = Unstarted.inv\n    /\\ services \\in DocServicesStart\n    \
                 /\\ awaited = <<>>\n\n"
            ),
            "{flat}"
        );
    }

    /// The text of the definition `head` opens in `module`, up to the empty
    /// line that ends it.
    fn definition<'t>(module: &'t str, head: &str) -> &'t str {
        let at = module
            .find(&format!("\n{head} =="))
            .unwrap_or_else(|| panic!("no {head} in\n{module}"));
        let rest = &module[at + 1..];
        &rest[..rest.find("\n\n").unwrap_or(rest.len())]
    }

    /// The definition `head` opens in `module`, then each operator a stage
    /// of it is lifted into (`<owner>_..`, [`Lets::stage`]).
    fn with_stages(module: &str, head: &str, owner: &str) -> String {
        let mut text = definition(module, head).to_string();
        for (at, _) in module.match_indices(&format!("\n{owner}_")) {
            let rest = &module[at + 1..];
            text.push('\n');
            text.push_str(&rest[..rest.find("\n\n").unwrap_or(rest.len())]);
        }
        text
    }

    const BARE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="null" initial="a">
        <state id="a"><transition event="go" target="pass"/></state>
        <final id="pass"/>
        <final id="fail"/>
    </scxml>"#;

    const HISTORY: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="ecmascript" initial="s012">
        <datamodel><data id="Var1" expr="0"/></datamodel>
        <state id="s0" initial="s01">
            <onentry><assign location="Var1" expr="Var1 + 1"/></onentry>
            <transition event="entering.s012" cond="Var1 == 1" target="s1"/>
            <state id="s01" initial="s011">
                <state id="s011"><onentry><raise event="entering.s011"/></onentry></state>
                <state id="s012"><onentry><raise event="entering.s012"/></onentry></state>
            </state>
            <history type="deep" id="h"><transition target="s012"/></history>
        </state>
        <state id="s1"><transition target="h"/></state>
        <final id="pass"/>
        <final id="fail"/>
    </scxml>"#;

    const PARALLEL: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="ecmascript" initial="p">
        <datamodel><data id="n" expr="0"/></datamodel>
        <parallel id="p">
            <state id="a" initial="a1">
                <transition event="go" type="internal" target="a2"/>
                <state id="a1"/>
                <final id="a2"/>
            </state>
            <state id="b" initial="b1">
                <transition event="done.state.a error.*" cond="n == 0" target="end"/>
                <state id="b1"/>
                <final id="b2"/>
            </state>
        </parallel>
        <final id="end"/>
    </scxml>"#;

    /// Turns red if a constant condition is kept where it decides, a part is
    /// kept twice, a negation of a negation is kept, or a sequence under a
    /// condition that cannot hold is written.
    #[test]
    fn a_condition_folds_what_decides_it() {
        let a = Cond::atom("a");
        let b = Cond::atom("x = 1");
        assert_eq!(Cond::all([TRUE, a.clone()]), a);
        assert_eq!(Cond::all([a.clone(), FALSE]), FALSE);
        assert_eq!(Cond::any([FALSE, a.clone(), a.clone()]), a);
        assert_eq!(Cond::any([a.clone(), TRUE]), TRUE);
        let negated = !a.clone();
        assert_eq!(!negated, a);
        assert_eq!(
            Cond::all([Cond::all([a.clone(), b.clone()]), Cond::atom("c")]),
            Cond::All(vec![a.clone(), b.clone(), Cond::atom("c")])
        );
        assert_eq!(Cond::all([a.clone(), b.clone()]).tla(), "(a /\\ (x = 1))");
        assert_eq!(Cond::any([a.clone(), !b.clone()]).tla(), "(a \\/ ~(x = 1))");
        assert_eq!(choice(&a, "1", "0"), "IF a THEN 1 ELSE 0");
        assert_eq!(choice(&TRUE, "1", "0"), "1");
        assert_eq!(choice(&FALSE, "1", "0"), "0");
        assert_eq!(
            choice(&b, "IF a THEN 1 ELSE 0", "0"),
            "IF (x = 1) THEN (IF a THEN 1 ELSE 0) ELSE 0"
        );
        assert_eq!(
            concatenation(&[
                (FALSE, "<<1>>".to_string()),
                (TRUE, "<<2>>".to_string()),
                (a.clone(), "<<3>>".to_string()),
            ]),
            "<<2>> \\o (IF a THEN <<3>> ELSE <<>>)"
        );
        assert_eq!(concatenation(&[]), "<<>>");
    }

    /// AppendixD.tla's Overlay over one resolution: the last content written
    /// at a state is the one run, and a later default with none cancels an
    /// earlier one's. Turns red if a content is run where a later write of
    /// the same resolution holds.
    #[test]
    fn the_last_content_written_at_a_state_is_the_one_run() {
        let (a, b) = (Cond::atom("a"), Cond::atom("b"));
        let mut content = BTreeMap::new();
        let written = BTreeMap::from([(
            7,
            vec![(a.clone(), Some("first".to_string())), (b.clone(), None)],
        )]);
        overlay(&mut content, &TRUE, &written);
        assert_eq!(
            content[&7],
            vec![(Cond::all([a.clone(), !b.clone()]), "first".to_string())]
        );
        overlay(&mut content, &Cond::atom("taken"), &written);
        assert_eq!(content[&7].len(), 2, "a later resolution adds its own");
    }

    /// Turns red if a history stands for other states than those it may hold
    /// and those its default transition targets, or reads a history value
    /// other than its own.
    #[test]
    fn a_history_stands_for_what_it_may_hold_or_for_its_default() {
        let model = written(HISTORY);
        let doc = Doc::new(&model.tables).expect("the tables index");
        let flat = Flat::new(&doc, Vec::new());
        let at = |id: &str| doc.ids.iter().position(|known| known == id).expect(id);
        let h = at("h");
        assert_eq!(flat.recordable(h), vec![at("s01"), at("s011"), at("s012")]);
        let resolved = flat.resolve(&[h], "m.hist");
        let states: Vec<usize> = resolved.states.keys().copied().collect();
        assert_eq!(states, vec![at("s01"), at("s011"), at("s012")]);
        let path: Vec<usize> = resolved.path.keys().copied().collect();
        assert_eq!(path, vec![at("s01")]);
        assert!(resolved.states[&at("s011")]
            .tla()
            .contains("m.hist.s_h.s_s011"));
        assert_eq!(
            resolved.content.keys().copied().collect::<Vec<_>>(),
            vec![at("s0")]
        );
        assert_eq!(resolved.content[&at("s0")].len(), 1);
        assert_eq!(resolved.content[&at("s0")][0].1, None);
    }

    /// A selection holds a row or 0 for each atomic state, in document order,
    /// each found among the rows of the state and of its ancestors whose
    /// descriptors match an event of the table of names. Turns red if a slot
    /// is lost or added, a row is matched against an event it cannot be, or
    /// a slot whose state is inactive finds a row.
    #[test]
    fn a_selection_is_a_row_or_none_of_each_atomic_state() {
        let flat = written(BARE).flat;
        assert_eq!(
            definition(&flat, "SelectEventlessTransitions(m)"),
            "SelectEventlessTransitions(m) ==\n    \
             [pick |-> <<0, 0, 0>>, raise |-> <<>>, cut |-> FALSE]"
        );
        assert_eq!(
            definition(&flat, "SelectTransitions(e, m)"),
            "SelectTransitions(e, m) ==\n    \
             LET ev_f1 == IF m.conf.s_a THEN (IF (VariantTag(e) \\in {\"Ev_go\"}) THEN 1 \
             ELSE 0) ELSE 0\n    \
             IN  [pick |-> <<(IF (ev_f1 = 1) THEN ev_f1 ELSE 0), 0, 0>>, raise |-> <<>>, \
             cut |-> FALSE]"
        );
        assert!(flat
            .contains("\nFires(sel) == sel.pick[1] # 0 \\/ sel.pick[2] # 0 \\/ sel.pick[3] # 0\n"));
        let parallel = written(PARALLEL).flat;
        assert!(
            parallel.contains("raise |-> (IF (m.conf.s_b1 /\\ (VariantTag(e) \\in "),
            "the condition of b's row is tested where b1 is active and the event \
             matches, and raises there:\n{parallel}"
        );
    }

    /// Turns red if a microstep exits a state that is inactive, or one no row
    /// taken has below its domain.
    #[test]
    fn a_microstep_exits_each_active_state_below_a_domain() {
        let flat = written(BARE).flat;
        assert!(
            definition(&flat, "Microstep(sel, m)")
                .contains("    LET ms_ex0 == (m.conf.s_a /\\ (sel.pick[1] = 1))\n"),
            "{flat}"
        );
    }

    /// A sequence of one state's id is a tuple to Apalache as much as a
    /// sequence, so each sequence of ids a step tells is defined with its
    /// type. Turns red if StartFrom's, a microstep's or the stop's sequence
    /// loses its annotation, where Apalache refuses a document whose initial
    /// state has no ancestor (`st_entrySeq == <<"a">>`).
    #[test]
    fn each_sequence_of_ids_a_step_tells_is_typed_for_apalache() {
        let flat = written(BARE).flat;
        let start = definition(&flat, "StartFrom(m)");
        assert!(
            start.contains("\\* @type: Seq(Str);\n        st_entrySeq == <<\"a\">>\n"),
            "{start}"
        );
        for (head, name) in [
            ("Microstep(sel, m)", "ms_exitSeq"),
            ("Microstep(sel, m)", "ms_entrySeq"),
            ("StopResult", "sp_seq"),
        ] {
            let body = definition(&flat, head);
            assert!(
                body.contains(&format!("\\* @type: Seq(Str);\n        {name} == ")),
                "{name} in {head} is defined without its type:\n{body}"
            );
        }
    }

    /// Turns red if the exit order or the entry order is decided here, where
    /// the part a model takes out (ExitOrder, EntryOrder) must still decide
    /// it, or a deep history records otherwise than DeepHistory says.
    #[test]
    fn the_parts_stay_for_the_checker() {
        let flat = written(HISTORY).flat;
        let microstep = with_stages(&flat, "Microstep(sel, m)", "Microstep");
        for part in [
            "IF ExitOrder THEN",
            "IF EntryOrder THEN",
            "RecordHistory",
            "ExitOneByOne",
            "EnterAncestors",
            "~(HistoryEntryInactive /\\ ms_fired.conf.s_s01)",
            "EntryUpToActive",
            "~ms_fired.conf.s_s0",
            "s_s01 |-> (m.conf.s_s01 /\\ ~DeepHistory)",
            "s_s011 |-> (m.conf.s_s011 /\\ DeepHistory)",
            "s_s012 |-> (m.conf.s_s012 /\\ DeepHistory)",
            "s_s1 |-> FALSE",
        ] {
            assert!(microstep.contains(part), "{part} in\n{microstep}");
        }
        assert!(definition(&flat, "StopResult").contains("IF ExitOrder THEN"));
        assert!(definition(&flat, "SelectTransitions(e, m)").contains("RemoveConflicts"));
        let parallel = written(PARALLEL).flat;
        let microstep = with_stages(&parallel, "Microstep(sel, m)", "Microstep");
        for part in ["DoneCompound", "DoneParallel"] {
            assert!(microstep.contains(part), "{part} in\n{microstep}");
        }
        assert!(definition(&parallel, "StartFrom(m)").contains("FillParallel"));
    }

    /// A stage of a chain, a choice between the stage before it and what is
    /// built from it, is an operator of what it reads, typed for Apalache,
    /// and the `LET` applies it to the stage before it once (docs/adr/0179,
    /// "What tlapm does with a chain of stages"). Turns red if a stage is
    /// written into the `LET` again, its operator reads a name it is not
    /// given, its parameters are out of the order the owner's and the
    /// `LET`'s are, or its type is lost.
    #[test]
    fn a_stage_is_an_operator_of_what_it_reads() {
        let mut lets = Lets::new(MICROSTEP, "ms_");
        let exited = lets.cond(
            "ex1",
            Cond::all([Cond::atom("m.conf.s_a"), Cond::atom("sel.pick[1] = 1")]),
        );
        let base = lets.define("e0", FLAT_MACHINE, "[m EXCEPT !.hist = m.hist]".to_string());
        let left = format!("[{base} EXCEPT !.conf.s_a = FALSE, !.m = @]");
        let stage = lets.stage("x1", FLAT_MACHINE, choice(&exited, &left, &base));
        assert_eq!(stage, "ms_x1");
        let alias = lets.stage("x2", FLAT_MACHINE, stage.clone());
        let (lifted, body) = lets.finish(&alias);
        assert_eq!(
            lifted,
            "\\* The stage ms_x1 of Microstep.\n\
             \\* @type: (Bool, $fmachine) => $fmachine;\n\
             Microstep_x1(ms_ex1, ms_e0) ==\n    \
             IF ms_ex1 THEN [ms_e0 EXCEPT !.conf.s_a = FALSE, !.m = @] ELSE ms_e0\n\n"
        );
        assert_eq!(
            body,
            "    LET ms_ex1 == (m.conf.s_a /\\ (sel.pick[1] = 1))\n        \
             ms_e0 == [m EXCEPT !.hist = m.hist]\n        \
             ms_x1 == Microstep_x1(ms_ex1, ms_e0)\n        \
             ms_x2 == ms_x1\n    \
             IN  ms_x2"
        );
    }

    /// A stage that takes steps of its own keeps them in its operator, and
    /// an operator of no name of the `LET` and no parameter is a constant.
    /// Turns red if a step of a stage is written into the owner's `LET`, or
    /// an operator of nothing is applied as one of something.
    #[test]
    fn the_steps_of_a_stage_stay_in_its_operator() {
        let mut lets = Lets::new(INVOKE_ANSWERS, "ia_");
        let first = lets.stage(
            "1",
            FLAT_ANSWERS,
            "IF \"a\" \\in invoking THEN {NoAnswer(services)} ELSE {}".to_string(),
        );
        let mut within = Lets::new(lets.owner, lets.prefix);
        let step = within.define("2a", FLAT_ANSWERS, format!("{first} \\cup {first}"));
        let second = lets.stage_within(
            "2",
            FLAT_ANSWERS,
            within,
            &format!("IF {step} = {{}} THEN {first} ELSE {step}"),
        );
        let (lifted, body) = lets.finish(&second);
        assert_eq!(
            lifted,
            "\\* The stage ia_1 of InvokeAnswers.\n\
             \\* @type: Set($fanswer);\n\
             InvokeAnswers_1 ==\n    \
             IF \"a\" \\in invoking THEN {NoAnswer(services)} ELSE {}\n\n\
             \\* The stage ia_2 of InvokeAnswers.\n\
             \\* @type: Set($fanswer) => Set($fanswer);\n\
             InvokeAnswers_2(ia_1) ==\n    \
             LET ia_2a == ia_1 \\cup ia_1\n    \
             IN  IF ia_2a = {} THEN ia_1 ELSE ia_2a\n\n"
        );
        assert_eq!(
            body,
            "    LET ia_1 == InvokeAnswers_1\n        \
             ia_2 == InvokeAnswers_2(ia_1)\n    \
             IN  ia_2"
        );
    }

    /// Every stage of every chain a document's operators build is written in
    /// their `LET`s as an operator applied to names, each defined before the
    /// operator that reads it, and no `EXCEPT` there has a name of the `LET`
    /// as its base. Turns red if a chain of exits, of entries, of the rows'
    /// content or of the calls writes a stage into a `LET` again, where tlapm
    /// writes it out as often as it is read.
    #[test]
    fn every_stage_of_a_flat_module_is_an_operator() {
        let path = format!(
            "{}/tests/fixtures/formal_seam_call/door.scxml",
            crate::PACKAGE_DIR
        );
        let mut seam = SCXMLParser::new()
            .parse_file(&path)
            .expect("the fixture is valid as a file is");
        crate::analyzer::analyze(&mut seam, &path);
        let seam = document_model::write(&seam, "door.scxml", Options::default())
            .expect("a model")
            .flat;
        let chained = |name: &str| {
            let suffix = name.split_once('_').map_or("", |(_, suffix)| suffix);
            let tag = suffix.trim_end_matches(|c: char| c.is_ascii_digit());
            (suffix.len() > tag.len() && ["xr", "xo", "nd", "nr", "c", ""].contains(&tag))
                || suffix == "left"
        };
        for flat in [written(HISTORY).flat, written(PARALLEL).flat, seam] {
            let mut stages = 0;
            for (head, owner) in [
                ("Microstep(sel, m)", "Microstep"),
                ("StartFrom(m)", "StartFrom"),
                ("StopResult", "StopResult"),
                ("InvokeAnswers", "InvokeAnswers"),
            ] {
                let text = definition(&flat, head);
                let opens = flat.find(&format!("\n{head} ==")).expect(head);
                for line in text.lines().skip(1) {
                    let line = line.trim_start().trim_start_matches("LET ");
                    let Some((name, def)) = line.split_once(" == ") else {
                        continue;
                    };
                    assert!(
                        !def.contains(" EXCEPT ")
                            || def.starts_with("[m ")
                            || def.starts_with("[m."),
                        "{name} in {head} is an EXCEPT of a stage:\n{text}"
                    );
                    if !chained(name) {
                        continue;
                    }
                    stages += 1;
                    if is_name(def) {
                        continue;
                    }
                    let operator = def.split('(').next().unwrap_or(def);
                    assert!(
                        operator.starts_with(&format!("{owner}_")) && is_name(operator),
                        "{name} in {head} is no operator of a stage:\n{text}"
                    );
                    let defined = flat
                        .find(&format!("\n{def} ==\n"))
                        .unwrap_or_else(|| panic!("{def} is not defined:\n{flat}"));
                    assert!(defined < opens, "{def} is defined after {head}");
                }
            }
            assert!(stages > 0, "no stage is read:\n{flat}");
        }
    }

    /// docs/adr/0170, the amendment in order step 8: a state that calls a seam
    /// joins the states to invoke as it is entered and leaves them as it is
    /// exited, and once the macrostep is done `Call` takes one answer of the
    /// calls of every state left to invoke, each state's in document order
    /// from the seams' state the calls before it leave (AppendixD.tla's
    /// `Invoked`), with no fold for Apalache to read. Turns red if an entry or
    /// an exit forgets the states to invoke, a state that calls is left out of
    /// `InvokeAnswers`, or `Call` is no step of `Next`.
    #[test]
    fn a_state_that_calls_a_seam_is_called_once_its_macrostep_is_done() {
        let path = format!(
            "{}/tests/fixtures/formal_seam_call/door.scxml",
            crate::PACKAGE_DIR
        );
        let mut model = SCXMLParser::new()
            .parse_file(&path)
            .expect("the fixture is valid as a file is");
        crate::analyzer::analyze(&mut model, &path);
        let flat = document_model::write(&model, "door.scxml", Options::default())
            .expect("a model")
            .flat;
        let answers = with_stages(&flat, "InvokeAnswers", "InvokeAnswers");
        for part in [
            "IF \"asking\" \\in invoking",
            "THEN DocInvokeAfter(\"asking\", {NoAnswer(services)}, datamodel, currentEvent, ",
            "IF \"again\" \\in invoking",
            "THEN DocInvokeAfter(\"again\", ia_1, datamodel, currentEvent, ",
        ] {
            assert!(answers.contains(part), "{part} in\n{answers}");
        }
        let microstep = with_stages(&flat, "Microstep(sel, m)", "Microstep");
        for part in ["!.inv = @ \\cup {\"again\"}", "!.inv = @ \\ ("] {
            assert!(microstep.contains(part), "{part} in\n{microstep}");
        }
        assert!(
            definition(&flat, "Call").contains("\\E a \\in InvokeAnswers :"),
            "{flat}"
        );
        assert!(definition(&flat, "Next").contains("\\/ Call"), "{flat}");
        let code: String = flat
            .lines()
            .filter(|line| !line.trim_start().starts_with("\\*"))
            .collect::<Vec<_>>()
            .join("\n");
        for word in [
            "ApaFoldSeqLeft",
            "FoldSeqLeft",
            "FoldUpTo",
            "ApaFoldSet",
            "CHOOSE",
            "RECURSIVE",
            "INSTANCE",
        ] {
            assert!(!code.contains(word), "{word} in\n{flat}");
        }
    }

    /// The module Apalache reads holds no fold of AppendixD.tla, no sequence a
    /// filter derives, no choice and no instance of the semantics. Turns red
    /// if one is written in place of its residual.
    #[test]
    fn a_flat_module_holds_no_fold_filter_or_choice() {
        for document in [BARE, HISTORY, PARALLEL] {
            let flat = written(document).flat;
            let code: String = flat
                .lines()
                .filter(|line| !line.trim_start().starts_with("\\*"))
                .collect::<Vec<_>>()
                .join("\n");
            for word in [
                "ApaFoldSeqLeft",
                "FoldSeqLeft",
                "FoldUpTo",
                "ApaFoldSet",
                "SelectSeq",
                "CHOOSE",
                "RECURSIVE",
                "Cardinality",
                "UNION",
                "SUBSET",
                "INSTANCE",
                "AppendixD",
            ] {
                assert!(!code.contains(word), "{word} in\n{flat}");
            }
        }
    }

    /// Every operator a document's module compares with Appendix D, and every
    /// one a properties module reads, is the flat module's. Turns red if one
    /// is dropped.
    #[test]
    fn a_flat_module_defines_what_is_read_of_it() {
        let flat = written(PARALLEL).flat;
        for name in [
            "configuration",
            "historyValue",
            "Machine",
            "NoTold",
            "Unstarted",
            "Kept(m)",
            "RunBlock(b, m)",
            "TransitionsOf(s)",
            "SelectEventlessTransitions(m)",
            "SelectTransitions(e, m)",
            "Microstep(sel, m)",
            "TakeEvent(m)",
            "NextInMacrostep(m)",
            "MacrostepDone(m)",
            "Settled",
            "Init",
            "StartFrom(m)",
            "CanStart",
            "StartResult",
            "CanEventless",
            "EventlessResult",
            "CanInternal",
            "InternalResult",
            "CanExternal",
            "ExternalResult",
            "CanStop",
            "StopResult",
            "StopOutcome",
            "CutHere",
            "CutInLoop",
            "Start",
            "Eventless",
            "Internal",
            "Macrostep",
            "External",
            "Stop",
            "DueReady(i)",
            "Due(i)",
            "Arrive(e)",
            "Step",
            "Next",
            "Spec",
            "StepEnabled",
            "LiveSpec",
            "LegalConfiguration",
            "ChildrenExitFirst",
            "ParentsEnterFirst",
            "DocData0",
            "DocNoEvent",
            "DocGuard(cond, data, event, conf)",
            "DocExecute(block, data, event, conf, pending)",
            "DocInvokers",
            "DocServicesStart",
            "DocSample(start, d)",
            "TurnOpened",
            "DocServices",
            "DocInvoke(state, data, event, conf, sv)",
            "NoAnswer(sv)",
            "AnswerAfter(a, b)",
            "CanInvoke",
            "InvokeAnswers",
            "InvokeCut",
            "Call",
            "CallsKeepPreconditions",
            "EnterOnlyInactive",
        ] {
            assert!(flat.contains(&format!("\n{name} ==")), "{name} in\n{flat}");
        }
        assert!(flat.starts_with("---- MODULE docFlat ----\n"), "{flat}");
        assert!(
            flat.contains("\nEXTENDS DocumentTables, Effects, docAssumptions\n"),
            "{flat}"
        );
        assert!(flat.ends_with("====\n"), "{flat}");
    }

    /// docs/adr/0115, D15: a step of the flat module tells the sends its
    /// blocks made, each by its mark and its delay, as Appendix D's step
    /// does, and the variables keep none of them. Turns red if RunBlock
    /// drops what its timers made or reads it of other sends pending, or if
    /// Machine, Unstarted or Kept holds a send made.
    #[test]
    fn a_flat_step_tells_the_sends_it_made_and_keeps_none() {
        let flat = written(PARALLEL).flat;
        for expected in [
            "!.made = @ \\o TimedMade(blockPending, blockEffect.timers, blockArmed)]",
            "Kept(m) == [m EXCEPT !.calls = <<>>, !.cut = FALSE, !.made = <<>>]",
            "phase |-> phase, calls |-> <<>>,\n            cut |-> FALSE, made |-> <<>>, inv |-> invoking]",
            "calls |-> <<>>, cut |-> FALSE,\n              made |-> <<>>, inv |-> {}]",
            "cut: Bool,\n                          made: Seq($made), inv: Set(Str)};",
        ] {
            assert!(flat.contains(expected), "missing {expected:?} in\n{flat}");
        }
    }

    /// A step builds its result once and reads only the cut its own phase
    /// can reach, so a symbolic run expands neither twice (docs/adr/0156,
    /// D17, decision 7). Turns red if Step takes Eventless and Internal
    /// apart again, NextInMacrostep writes a microstep in each branch or
    /// reaches one through TakeEvent, or an action reads CutHere, which holds
    /// every phase's result.
    #[test]
    fn a_step_builds_its_result_once_and_reads_its_own_phases_cut() {
        let flat = written(PARALLEL).flat;
        assert_eq!(
            definition(&flat, "Step"),
            "Step == Start \\/ Macrostep \\/ External \\/ Stop"
        );
        let next = definition(&flat, "NextInMacrostep(m)");
        assert_eq!(next.matches("Microstep(").count(), 1, "{next}");
        assert!(!next.contains("TakeEvent("), "{next}");
        for (action, cut) in [
            ("Start", "~StartResult.m.cut"),
            ("Eventless", "~CutInLoop"),
            ("Internal", "~CutInLoop"),
            ("Macrostep", "~CutInLoop"),
            ("External", "~CutInLoop"),
            ("Stop", "~StopResult.m.cut"),
        ] {
            let step = definition(&flat, action);
            assert!(step.contains(cut), "{cut} in\n{step}");
            assert!(!step.contains("CutHere"), "{step}");
        }
        assert!(definition(&flat, "Macrostep").contains("Becomes(EventlessResult)"));
    }

    /// Turns red if tables Appendix D does not take (`TablesHold`) are written
    /// as a module.
    #[test]
    fn tables_with_no_initial_transition_are_refused() {
        let head = Head {
            module: "docFlat",
            machine: "doc",
            assumptions: "docAssumptions",
            document: "doc.scxml",
            aliases: "",
            tables: "",
            w3c_verdict: false,
        };
        let refused = write(&ModelTables::default(), &head);
        assert_eq!(
            refused,
            Err("the document has no initial transition".to_string())
        );
    }

    /// A document with `sce:capacity` and `sce:scheduler-capacity` declared.
    const DECLARED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            xmlns:sce="http://sce.dev/ext" sce:capacity="2" sce:scheduler-capacity="1"
            datamodel="null" initial="a">
        <state id="a"><transition event="go" target="pass"/></state>
        <final id="pass"/>
        <final id="fail"/>
    </scxml>"#;

    /// Each queue is a record of as many slots as its capacity, and putting
    /// events on it past the capacity sets its `over`, which `NoOverflow`
    /// forbids, so a queue that would overflow is a violation and no event is
    /// dropped; the delayed sends set it where the most pending at once while
    /// a block's timers ran passes the capacity. Turns red if `QueueCat` stops
    /// setting `over` where the count passes the capacity (the line `over |->
    /// q.over \/ q.len + Len(s) > {capacity}` of `QueueKind::cat`),
    /// `DelayedOf` stops setting it by the peak (the line of `QueueKind::of`),
    /// a queue is put on otherwise than by it, the capacity is not the one the
    /// document declares, or `NoOverflow` stops reading a queue.
    #[test]
    fn a_push_past_capacity_sets_over_and_no_overflow_forbids_it() {
        let declared = written(DECLARED);
        let flat = declared.flat;
        let assumptions = declared.assumptions;
        assert_eq!(
            definition(&flat, "QueueCat(q, s)"),
            "QueueCat(q, s) ==\n    \
             [len |-> q.len + Len(s),\n     \
             over |-> q.over \\/ q.len + Len(s) > QueueCapacity,\n     \
             s1 |-> IF 1 <= q.len THEN q.s1 ELSE IF 1 - q.len <= Len(s) THEN s[1 - q.len] \
             ELSE DocNoEvent,\n     \
             s2 |-> IF 2 <= q.len THEN q.s2 ELSE IF 2 - q.len <= Len(s) THEN s[2 - q.len] \
             ELSE DocNoEvent]"
        );
        assert!(
            flat.contains(
                "DelayedOf(q, s, peak) ==\n    \
                 [len |-> Len(s),\n     \
                 over |-> q.over \\/ peak > DelayedCapacity,\n     \
                 s1 |-> IF 1 <= Len(s) THEN s[1] ELSE [event |-> DocNoEvent, id |-> Absent, \
                 mark |-> 0, internal |-> FALSE, out |-> <<>>]]"
            ),
            "{flat}"
        );
        assert!(
            assumptions.contains(
                "\\* (docs/adr/0076): 2, declared by sce:capacity; held in the slots s1..s2.\n\
                 \\* The capacity of the delayed sends waiting: 1, declared by \
                 sce:scheduler-capacity; held in the slots s1..s1.\n"
            ),
            "{assumptions}"
        );
        assert!(
            assumptions.contains(
                "CONSTANTS\n    \\* @type: Int;\n    QueueCapacity,\n    \\* @type: Int;\n    \
                 DelayedCapacity\n\nASSUME QueueCapacity \\in 0..2 /\\ DelayedCapacity \\in 0..1\n"
            ),
            "{assumptions}"
        );
        assert!(
            flat.contains(
                "  @typeAlias: fqueue = {len: Int, over: Bool, s1: $event, s2: $event};\n  \
                 @typeAlias: fdelayed = {len: Int, over: Bool, s1: $pending};\n"
            ),
            "{flat}"
        );
        assert_eq!(
            definition(&flat, NO_OVERFLOW),
            "NoOverflow == ~internalQueue.over /\\ ~externalQueue.over /\\ ~delayed.over"
        );
        // An invoke's answer is the events it puts on each queue, two
        // sequences QueueCat appends (NoAnswer), and no queue of the machine.
        let code: String = flat
            .lines()
            .filter(|line| !line.trim_start().starts_with("\\*"))
            .filter(|line| !line.starts_with("NoAnswer("))
            .collect::<Vec<_>>()
            .join("\n");
        for bypass in [
            "Append(",
            "Head(",
            "= Tail(",
            "@ \\o blockEffect.raise",
            "<<>>, extq",
        ] {
            assert!(!code.contains(bypass), "{bypass} in\n{flat}");
        }
        for (step, put) in [
            ("RunBlock(b, m)", "!.intq = QueueCat(@, blockEffect.raise)"),
            ("RunBlock(b, m)", "!.extq = QueueCat(@, blockEffect.send)"),
            (
                "RunBlock(b, m)",
                "!.delayed = DelayedOf(@, Timed(blockPending, blockEffect.timers, blockArmed),",
            ),
            (
                "Arrive(e)",
                "externalQueue' = QueueCat(externalQueue, <<e>>)",
            ),
            (
                "DueReady(i)",
                "DelayedAt(delayed, i).internal => (MacrostepDone(Machine) /\\ invoking = {})",
            ),
            ("Due(i)", "/\\ DueReady(i)\n"),
            (
                "Due(i)",
                "internalQueue' = IF du_send.internal THEN QueueCat(internalQueue, \
                 <<du_send.event>>)",
            ),
            ("Due(i)", "ELSE QueueCat(externalQueue, <<du_send.event>>)"),
            (
                "Due(i)",
                "externalQueue' = IF du_send.internal \\/ du_send.out # <<>> THEN externalQueue",
            ),
            (
                "Due(i)",
                "datamodel' \\in IF du_send.out = <<>> THEN TurnOpened ELSE {datamodel}",
            ),
            ("Due(i)", "told' = [NoTold EXCEPT !.called = du_send.out]"),
        ] {
            assert!(definition(&flat, step).contains(put), "{put} in\n{flat}");
        }
        let bare = written(BARE).assumptions;
        assert!(
            bare.contains(
                "\\* (docs/adr/0076): 64, the runtime's MAX_EVENT_QUEUE_DEPTH: the document \
                 declares no sce:capacity; held in the slots s1..s64.\n"
            ),
            "{bare}"
        );
        assert!(
            bare.contains("\nASSUME QueueCapacity \\in 0..64 /\\ DelayedCapacity \\in 0..32\n"),
            "{bare}"
        );
        assert_eq!(
            capacity_constants(written(BARE).tables.capacities),
            "    QueueCapacity = 64\n    DelayedCapacity = 32\n"
        );
    }

    /// The run that discharges an inductive obligation gives every constant
    /// the flat module, its assumptions and the value modules declare but
    /// `Outside`, each once, and a document whose seam explores integers or
    /// byte strings has none. Turns red if a part of `PARTS` or
    /// `VALUE_PARTS` is left out of `obligation_constants`, if `MaxOutside`
    /// is 0 (no arrival would be checked), if the seams' contract is not
    /// given where the document calls one, or if the refusal of a seam's
    /// explored values is dropped.
    #[test]
    fn an_inductive_obligation_is_discharged_at_every_constant_its_modules_declare() {
        let mut tables = written(BARE).tables;
        let constants = obligation_constants(&tables).expect("a document that calls no seam");
        assert!(constants.starts_with("CONSTANTS\n"), "{constants}");
        let given: Vec<&str> = constants
            .lines()
            .skip(1)
            .filter_map(|line| line.split('=').next())
            .map(str::trim)
            .collect();
        let expected: Vec<&str> = ["Root", "MaxOutside", "ArriveSettled"]
            .into_iter()
            .chain(PARTS)
            .chain(VALUE_PARTS)
            .chain([CUT_TO_TLC, "QueueCapacity", "DelayedCapacity"])
            .collect();
        assert_eq!(given, expected);
        assert!(
            constants.contains("    MaxOutside = 1\n    ArriveSettled = FALSE\n"),
            "{constants}"
        );
        tables.invokers.push("calling".to_string());
        let calling = obligation_constants(&tables).expect("a seam that explores nothing");
        assert!(
            calling.ends_with(&format!("    {SEAMS_KEEP_CONTRACTS} = TRUE\n")),
            "{calling}"
        );
        tables.seam_integers = true;
        let refused = obligation_constants(&tables).expect_err("integers are explored");
        assert!(refused.contains(INT_VALUES), "{refused}");
        tables.seam_integers = false;
        tables.seam_bytes = true;
        let refused = obligation_constants(&tables).expect_err("byte strings are explored");
        assert!(refused.contains(MAX_BYTES_LENGTH), "{refused}");
    }

    /// The capacity a deployment gives the event queue of a machine whose
    /// document declares none is written as the deployment's, with the key
    /// that gives it, and the queue is held in as many slots. Turns red if
    /// the module of the assumptions names it the document's `sce:capacity`
    /// (the first arm of `source` in `assumptions`), or the runtime's.
    #[test]
    fn a_capacity_the_deployment_gives_is_written_as_the_deployment_s() {
        let mut model = model_of(BARE);
        model.event_queue_capacity = Some(3);
        model.event_queue_capacity_deployed = true;
        let placed = document_model::write(&model, "doc.scxml", Options::default())
            .expect("a model")
            .assumptions;
        assert!(
            placed.contains(
                "\\* (docs/adr/0076): 3, the deployment's \
                 scheduler.default_event_queue_capacity: the document declares no sce:capacity; \
                 held in the slots s1..s3.\n"
            ),
            "{placed}"
        );
        assert!(
            placed.contains("\nASSUME QueueCapacity \\in 0..3 /\\ DelayedCapacity \\in 0..32\n"),
            "{placed}"
        );
    }

    /// A document whose runs are judged at a cutoff below its capacities is
    /// written with as many slots as the cutoff asks: each queue's record and
    /// the capacity a run may choose stop there, while the capacity the
    /// document has is still named. Turns red if `Slots` stops narrowing the
    /// records (`Capacities::held_in`), the `ASSUME` lets a run choose a
    /// capacity past the slots, or a queue held in no slot or in more slots
    /// than its capacity is written in place of being refused.
    #[test]
    fn a_queue_is_held_in_the_slots_its_cutoff_asks() {
        let asked = |events: Option<usize>, delayed: Option<usize>| {
            document_model::write(
                &model_of(BARE),
                "doc.scxml",
                Options {
                    slots: document_model::Slots { events, delayed },
                    ..Options::default()
                },
            )
        };
        let cut = asked(Some(3), Some(1)).expect("a model");
        let flat = &cut.flat;
        let assumptions = &cut.assumptions;
        assert!(
            flat.contains(
                "  @typeAlias: fqueue = {len: Int, over: Bool, s1: $event, s2: $event,\n                        \
                 s3: $event};\n  @typeAlias: fdelayed = {len: Int, over: Bool, s1: $pending};\n"
            ),
            "{flat}"
        );
        assert!(
            assumptions.contains(
                "64, the runtime's MAX_EVENT_QUEUE_DEPTH: the document declares no \
                 sce:capacity; held in the slots s1..s3."
            ),
            "{assumptions}"
        );
        assert!(
            assumptions
                .contains("\nASSUME QueueCapacity \\in 0..3 /\\ DelayedCapacity \\in 0..1\n"),
            "{assumptions}"
        );
        assert!(!flat.contains("s4: $event"), "{flat}");
        assert_eq!(
            capacity_constants(cut.tables.capacities),
            "    QueueCapacity = 3\n    DelayedCapacity = 1\n"
        );
        let refused = |events: Option<usize>, delayed: Option<usize>| match asked(events, delayed) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals.join("\n"),
            other => panic!("expected a refusal, got {other:?}"),
        };
        let none = refused(Some(0), None);
        assert!(
            none.contains("the external queue is held in no slot, so no event is held"),
            "{none}"
        );
        let past = refused(None, Some(33));
        assert!(
            past.contains(
                "the delayed sends are held in 33 slots, past their capacity of 32, so a run \
                 would hold events the runtime refuses"
            ),
            "{past}"
        );
    }

    /// The configuration and each history's value are records of one flag a
    /// state, named by the state's field, and the refinement mapping reads
    /// them back as the sets Appendix D holds. Turns red if a state is read
    /// through a symbolic index again, a field is named otherwise than
    /// `state_field` names it, or `configuration` stops being the set the
    /// record of `active` stands for.
    #[test]
    fn the_configuration_is_a_record_of_one_flag_a_state() {
        let flat = written(HISTORY).flat;
        assert!(
            flat.contains(
                "  @typeAlias: fconf = {s_s0: Bool, s_s01: Bool, s_s011: Bool, s_s012: Bool,\n"
            ),
            "{flat}"
        );
        assert!(
            flat.contains("  @typeAlias: fhist = {s_h: $fconf};\n"),
            "{flat}"
        );
        assert!(
            flat.contains("\nUnrecordedHistories == [s_h |-> Inactive]\n"),
            "{flat}"
        );
        assert!(
            definition(&flat, "ConfSet(c)").starts_with(
                "ConfSet(c) ==\n    (IF c.s_s0 THEN {\"s0\"} ELSE {})\n    \
                 \\cup (IF c.s_s01 THEN {\"s01\"} ELSE {})\n"
            ),
            "{flat}"
        );
        assert_eq!(
            definition(&flat, "HistSets(h)"),
            "HistSets(h) ==\n    [x \\in FlatHistories |->\n        \
             CASE x = \"h\" -> ConfSet(h.s_h)\n          [] OTHER -> {}]"
        );
        assert_eq!(
            definition(&flat, "configuration"),
            "configuration == ConfSet(active)"
        );
        assert_eq!(
            definition(&flat, "historyValue"),
            "historyValue == HistSets(recorded)"
        );
        let code: String = flat
            .lines()
            .filter(|line| !line.trim_start().starts_with("\\*"))
            .collect::<Vec<_>>()
            .join("\n");
        for indexed in ["conf[", "active[", "recorded[", "hist["] {
            assert!(!code.contains(indexed), "{indexed} in\n{flat}");
        }
        let bare = written(BARE).flat;
        assert!(
            bare.contains("  @typeAlias: fhist = Str -> $fconf;\n"),
            "{bare}"
        );
        assert_eq!(
            definition(&bare, "HistSets(h)"),
            "HistSets(h) == [x \\in FlatHistories |-> {}]"
        );
    }

    /// Turns red if a queue of no capacity is written as a record of no slot
    /// in place of being refused.
    #[test]
    fn a_queue_of_no_capacity_is_refused() {
        let head = Head {
            module: "docFlat",
            machine: "doc",
            assumptions: "docAssumptions",
            document: "doc.scxml",
            aliases: "",
            tables: "",
            w3c_verdict: false,
        };
        let mut tables = written(BARE).tables;
        tables.capacities.events.most = 0;
        assert_eq!(
            write(&tables, &head),
            Err("the external queue has a capacity of 0, so no event is held".to_string())
        );
        let mut tables = written(BARE).tables;
        tables.capacities.delayed.most = 0;
        assert_eq!(
            write(&tables, &head),
            Err("the delayed sends have a capacity of 0, so no event is held".to_string())
        );
    }

    /// Next is one disjunct a named action, so each action is an obligation
    /// of its own of an inductive invariant (docs/adr/0156, D4), and Step
    /// stays the machine's steps, which LiveSpec's fairness reads. Turns red
    /// if Next takes Step as one disjunct again, or drops an action.
    #[test]
    fn next_is_one_disjunct_a_named_action() {
        let flat = written(PARALLEL).flat;
        assert_eq!(
            definition(&flat, "Next"),
            "Next ==\n    \\/ Start\n    \\/ Macrostep\n    \\/ External\n    \\/ Stop\n    \
             \\/ Call\n    \\/ \\E i \\in 1..DelayedCapacity : Due(i)\n    \\/ \\E e \\in Outside : Arrive(e)\n    \
             \\/ \\E i \\in 1..WaitingCalls : Complete(i)"
        );
        assert!(
            definition(&flat, "LiveSpec").contains("[]<><<Step>>_vars"),
            "{flat}"
        );
    }

    /// Houdini checks one obligation per action of Next (docs/adr/0156, D9),
    /// so the actions it is given are Next's disjuncts, in Next's order, with
    /// the sets Next quantifies their parameters over. Turns red if Next gains,
    /// loses or reorders a disjunct, or quantifies a parameter otherwise, and
    /// the actions the entry declares do not follow.
    #[test]
    fn next_is_the_disjunction_of_the_actions_houdini_checks() {
        let flat = written(PARALLEL).flat;
        let disjuncts: String = NEXT_ACTIONS
            .iter()
            .map(|(action, params)| {
                let mut step = if params.is_empty() {
                    (*action).to_string()
                } else {
                    let names: Vec<&str> = params.iter().map(|(name, _)| *name).collect();
                    format!("{action}({})", names.join(", "))
                };
                for (name, set) in params.iter().rev() {
                    step = format!("\\E {name} \\in {set} : {step}");
                }
                format!("\n    \\/ {step}")
            })
            .collect();
        assert_eq!(definition(&flat, "Next"), format!("Next =={disjuncts}"));
        let entry = written(PARALLEL).houdini_entry(false);
        let declared: Vec<&str> = entry.actions.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            declared,
            [
                "Start",
                "Macrostep",
                "External",
                "Stop",
                "Call",
                "Due",
                "Arrive",
                "Complete"
            ]
        );
    }

    /// The state a step of Houdini starts from gives every variable the flat
    /// module declares a value within the entry's bound, the variables the
    /// module the judge writes reads of the module's text, and each candidate
    /// the entry names is a definition of the module, the verdict only where
    /// the module is written with it. Turns red if a variable is declared and
    /// left out of vars or not read so, the module writes Gen or reads a
    /// module of Apalache's again, the bound is not the longest text's, or a
    /// candidate is renamed in the module and not in the entry.
    #[test]
    fn the_houdini_entry_names_what_the_flat_module_defines() {
        let model = written(DECLARED);
        let flat = &model.flat;
        let vars = definition(flat, "vars");
        let listed: Vec<&str> = vars
            [vars.find("<<").expect("a tuple") + 2..vars.find(">>").expect("a tuple")]
            .split(',')
            .map(str::trim)
            .collect();
        assert_eq!(listed, crate::formal::tla_lex::read(flat).variables);
        assert!(!flat.contains("Gen("), "{flat}");
        assert!(!crate::formal::models::extends_apalache(flat), "{flat}");
        let entry = houdini_entry("DocFlat", &model.tables, false);
        assert_eq!(entry.config, "DocFlat.cfg");
        assert!(entry.types.is_none(), "{:?}", entry.types);
        assert_eq!(entry.gen, Some(1));
        assert!(!entry.candidates.iter().any(|c| c == VERDICT));
        for candidate in &entry.candidates {
            assert!(
                flat.contains(&format!("\n{candidate} ==")),
                "{candidate} undefined in\n{flat}"
            );
        }
        for property in &entry.properties {
            assert!(entry.candidates.contains(property), "{property}");
        }
        let verdict = document_model::write(
            &model_of(DECLARED),
            "doc.scxml",
            Options {
                w3c_verdict: true,
                ..Options::default()
            },
        )
        .expect("a model");
        let judged = verdict.houdini_entry(true);
        assert_eq!(judged.module.as_deref(), Some("docFlat"));
        assert_eq!(judged.candidates.last().map(String::as_str), Some(VERDICT));
        assert!(verdict.flat.contains("\nNeverFails =="), "{}", verdict.flat);
    }

    /// That no state is active before the start or after the stop is a
    /// candidate of its own, ahead of the parts of the legal configuration,
    /// since `OneChildOfScxml` is inductive only beside it, and no property a
    /// run checks. Turns red if it is not written, is written of another
    /// phase, or is not among the candidates.
    #[test]
    fn no_state_is_active_before_the_start_or_after_the_stop() {
        let flat = written(BARE).flat;
        assert_eq!(
            definition(&flat, INACTIVE_BEFORE_AND_AFTER),
            "InactiveBeforeAndAfter == phase \\in {\"start\", \"end\"} => active = Inactive"
        );
        let candidates = written(BARE).houdini_entry(false).candidates;
        let at = |name: &str| {
            candidates
                .iter()
                .position(|candidate| candidate == name)
                .unwrap_or_else(|| panic!("{name} among {candidates:?}"))
        };
        assert!(at(INACTIVE_BEFORE_AND_AFTER) < at("OneChildOfScxml"));
        assert!(!properties(false)
            .iter()
            .any(|p| p == INACTIVE_BEFORE_AND_AFTER));
    }

    /// The longest sequence a kind holds is what the Houdini entry's bound
    /// (`gen`) holds the sequences of a state a step starts from to. Turns
    /// red if a text inside a record, a union's case or an optional value is
    /// not reached, or a list's own count or the text of a map's key is not.
    #[test]
    fn the_longest_sequence_is_found_in_every_kind_that_holds_one() {
        use super::super::document_model::{Held, HeldCase};
        let held = Held::Union {
            alias: "U".to_string(),
            identity: "U".to_string(),
            tag: "kind".to_string(),
            tag_enum: "K".to_string(),
            tag_identity: "K".to_string(),
            cases: vec![
                HeldCase {
                    variant: "A".to_string(),
                    value: 0,
                    fields: None,
                },
                HeldCase {
                    variant: "B".to_string(),
                    value: 1,
                    fields: Some(vec![(
                        "r".to_string(),
                        Held::Record {
                            alias: "R".to_string(),
                            identity: "R".to_string(),
                            fields: vec![
                                ("short".to_string(), Held::Text { bound: 3 }),
                                (
                                    "long".to_string(),
                                    Held::Optional(Box::new(Held::Text { bound: 9 })),
                                ),
                            ],
                        },
                    )]),
                },
            ],
        };
        assert_eq!(held.longest_sequence(), 9);
        assert_eq!(Held::Boolean.longest_sequence(), 0);
        let list = Held::List {
            elem: Box::new(Held::Text { bound: 3 }),
            least: 0,
            bound: 12,
        };
        assert_eq!(list.longest_sequence(), 12);
        let map = Held::Map {
            key: Box::new(Held::Text { bound: 36 }),
            value: Box::new(Held::Boolean),
            bound: 4,
        };
        assert_eq!(map.longest_sequence(), 36);
    }

    /// The type invariant types every variable of the flat module and bounds
    /// each structure that has a bound (docs/adr/0156, D4): the
    /// configuration and each history's value are records of a flag a state,
    /// each slot of a queue holds an event of the document, and the queues of
    /// events and the delayed sends hold no more than their capacities. Turns
    /// red if a variable of vars drops out of VariablesTyped, a slot goes
    /// untyped, a bound reads another constant, or TypeOK stops taking the
    /// bounds.
    #[test]
    fn the_type_invariant_types_every_variable_and_bounds_each_structure() {
        let flat = written(DECLARED).flat;
        let conjuncts: String = TYPED_PARTS
            .iter()
            .map(|part| format!("\n    /\\ {part}"))
            .collect();
        assert_eq!(
            definition(&flat, "VariablesTyped"),
            format!("VariablesTyped =={conjuncts}")
        );
        let parts: Vec<&str> = TYPED_PARTS
            .iter()
            .map(|part| definition(&flat, part))
            .collect();
        assert_eq!(
            parts,
            [
                "TypedActive == active \\in FlatConfigurations",
                "TypedRecorded == recorded \\in FlatHistoryValues",
                "TypedData == DocDataOK(datamodel)",
                "TypedInternalQueue == QueueTyped(internalQueue)",
                "TypedExternalQueue == QueueTyped(externalQueue)",
                "TypedDelayed == DelayedTyped(delayed)",
                "TypedCurrentEvent == DocEventOK(currentEvent)",
                "TypedPhase == phase \\in {\"start\", \"loop\", \"exit\", \"end\"}",
                "TypedExited == \\A i \\in DOMAIN told.exited : told.exited[i] \\in FlatStates",
                "TypedFired == \\A i \\in DOMAIN told.fired : told.fired[i] \\in 1..Len(DocTransitions)",
                "TypedEntered == \\A i \\in DOMAIN told.entered : told.entered[i] \\in FlatStates",
                "TypedCalled == \\A i \\in DOMAIN told.called : DocCallOK(told.called[i])",
                "TypedArrived == arrived \\in 0..MaxOutside",
                "TypedOutcome == outcome \\in {None, \"pass\", \"fail\"}",
                "TypedInvoking == invoking \\subseteq DocInvokers",
                "TypedServices == services \\in DocServices",
                "TypedAwaited == AwaitedTyped(awaited)",
            ]
        );
        let typed = parts.join("\n");
        let vars = definition(&flat, "vars");
        let listed =
            &vars[vars.find("<<").expect("a tuple") + 2..vars.find(">>").expect("a tuple")];
        for variable in listed.split(',').map(str::trim) {
            assert!(
                typed.contains(&format!(" {variable} \\in"))
                    || typed.contains(&format!(" {variable} \\subseteq"))
                    || typed.contains(&format!("({variable})"))
                    || typed.contains(&format!(" {variable}.")),
                "{variable} untyped in\n{typed}"
            );
        }
        assert_eq!(
            definition(&flat, "QueueTyped(q)"),
            "QueueTyped(q) ==\n    /\\ q.len \\in Nat\n    /\\ q.over \\in BOOLEAN\n    \
             /\\ DocEventOK(q.s1)\n    /\\ DocEventOK(q.s2)"
        );
        assert_eq!(
            definition(&flat, "DelayedTyped(q)"),
            "DelayedTyped(q) ==\n    /\\ q.len \\in Nat\n    /\\ q.over \\in BOOLEAN\n    \
             /\\ PendingTyped(q.s1)"
        );
        assert!(
            definition(&flat, "PendingTyped(p)").contains("/\\ DocEventOK(p.event)\n"),
            "{flat}"
        );
        assert!(
            definition(&flat, "PendingTyped(p)")
                .contains("/\\ \\A k \\in DOMAIN p.out : DocCallOK(p.out[k])"),
            "{flat}"
        );
        assert_eq!(
            definition(&flat, "QueueBound"),
            "QueueBound == internalQueue.len <= QueueCapacity /\\ externalQueue.len <= QueueCapacity"
        );
        assert_eq!(
            definition(&flat, "DelayedBound"),
            "DelayedBound == delayed.len <= DelayedCapacity"
        );
        assert_eq!(
            definition(&flat, "TypeOK"),
            "TypeOK == VariablesTyped /\\ QueueBound /\\ DelayedBound"
        );
        for flag in ["s_a: BOOLEAN", "s_pass: BOOLEAN", "s_fail: BOOLEAN"] {
            assert!(
                definition(&flat, "FlatConfigurations").contains(flag),
                "{flag} in\n{flat}"
            );
        }
        assert_eq!(
            definition(&flat, "FlatHistoryValues"),
            "FlatHistoryValues == [FlatHistories -> FlatConfigurations]"
        );
        assert_eq!(
            definition(&written(HISTORY).flat, "FlatHistoryValues"),
            "FlatHistoryValues == [s_h: FlatConfigurations]"
        );
    }

    /// The constants a run gives the flat module are typed in its
    /// assumptions module, which it extends, and it assumes nothing itself,
    /// so a theorem of the flat module rests on the assumptions module alone
    /// (docs/adr/0179, D4). Turns red if an ASSUME is written in the flat
    /// module, the flat module stops extending the assumptions module, or a
    /// constant a run gives goes untyped.
    #[test]
    fn the_assumptions_module_types_every_constant_a_run_gives() {
        let model = written(BARE);
        let assumptions = &model.assumptions;
        assert!(
            assumptions.starts_with("---- MODULE docAssumptions ----\n"),
            "{assumptions}"
        );
        assert!(
            assumptions.contains("\nEXTENDS Naturals\n"),
            "{assumptions}"
        );
        assert!(assumptions.ends_with("====\n"), "{assumptions}");
        let mut typed = vec![
            "MaxOutside \\in Nat".to_string(),
            "ArriveSettled \\in BOOLEAN".to_string(),
        ];
        typed.extend(PARTS.iter().map(|part| format!("{part} \\in BOOLEAN")));
        for each in &typed {
            assert!(
                assumptions.contains(&format!("\n    /\\ {each}\n")),
                "{each} in\n{assumptions}"
            );
        }
        assert!(
            assumptions
                .contains("\nASSUME QueueCapacity \\in 0..64 /\\ DelayedCapacity \\in 0..32\n"),
            "{assumptions}"
        );
        let flat = &model.flat;
        let code: String = flat
            .lines()
            .filter(|line| !line.trim_start().starts_with("\\*"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!code.contains("ASSUME"), "{flat}");
        assert_eq!(code.matches("CONSTANTS").count(), 1, "{flat}");
        assert!(
            code.contains("CONSTANTS\n    Root,\n    Outside\n\nVARIABLES\n"),
            "{flat}"
        );
    }
}
