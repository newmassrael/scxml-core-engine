// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the proofs of a machine's bounds read of its document alike: which
//! states can be active together and the most a configuration of them weighs,
//! which event a transition takes, the places a `<foreach>` walks and how many
//! passes it makes, and the basis of a bound in lines of a comment.
//!
//! The internal queue's depth (docs/adr/0076) and the delayed-send queue's
//! capacity (docs/adr/0132) are each proven from the document by a walk of its
//! own, and the microstep's buffers (docs/adr/0056) are sized by a third. The
//! walks count different things, and read these the same way; one reading here
//! keeps the proofs from disagreeing about what a loop is or when two states
//! can both be active.

use std::collections::BTreeMap;

use crate::event_descriptor::attribute_matches;
use crate::forge::event_schema_check::EVENT_DATA_PATH;
use crate::forge::value_path::{self, Place};
use crate::forge::value_type::TypeScope;
use crate::model::{Action, SCXMLModel, Transition};

/// The states of a document, as which can be in one configuration together.
pub struct Tree<'m> {
    model: &'m SCXMLModel,
}

impl<'m> Tree<'m> {
    /// The states of `model`.
    pub fn of(model: &'m SCXMLModel) -> Self {
        Self { model }
    }

    /// `id` and every state above it, nearest first. A parent chain that loops
    /// is cut where it repeats, as the parser refuses one elsewhere.
    fn up_from<'s>(&'s self, id: &'s str) -> Vec<&'s str> {
        let mut chain = vec![id];
        let mut current = id;
        while let Some(parent) = self
            .model
            .states
            .get(current)
            .and_then(|state| state.parent.as_deref())
        {
            if chain.contains(&parent) {
                break;
            }
            chain.push(parent);
            current = parent;
        }
        chain
    }

    /// Whether `a` and `b` can be in one configuration: one is the other or
    /// above it, or the nearest state above both is a `<parallel>`, whose
    /// regions are all active at once.
    pub fn coexist(&self, a: &str, b: &str) -> bool {
        let above_a = self.up_from(a);
        if above_a.contains(&b) {
            return true;
        }
        let above_b = self.up_from(b);
        if above_b.contains(&a) {
            return true;
        }
        above_a
            .iter()
            .find(|state| above_b.contains(*state))
            .and_then(|common| self.model.states.get(*common))
            .is_some_and(|common| common.is_parallel)
    }

    /// The state below which a microstep that takes a transition written in
    /// `source` to `targets` exits and enters, or one above it; `None` for
    /// the `<scxml>` element. It is Appendix D's transition domain, the
    /// nearest state above `source` that is not a `<parallel>` and holds
    /// every target strictly below it, a `<history>` target standing for its
    /// parent's subtree. A transition of `type="internal"` whose targets all
    /// lie below its source takes the source as its domain, which is below
    /// this one, so what lies below this one holds what it exits and enters
    /// too. A target that names nothing of the document is held by no state,
    /// and the answer is the `<scxml>` element.
    pub(crate) fn transition_domain(&self, source: &str, targets: &[String]) -> Option<&'m str> {
        let model = self.model;
        let mut above = model.states.get(source)?.parent.as_deref();
        // A parent chain that loops is cut after as many steps as there are
        // states, as `up_from` cuts it.
        for _ in 0..model.states.len() {
            let id = above?;
            let state = model.states.get(id)?;
            if !state.is_parallel && targets.iter().all(|target| self.holds_below(id, target)) {
                return Some(id);
            }
            above = state.parent.as_deref();
        }
        None
    }

    /// Whether `target`, a state or a `<history>`, lies below `ancestor`: a
    /// state strictly below it, and a `<history>` whose parent is `ancestor`
    /// or below it, since the history stands for its parent's subtree.
    fn holds_below(&self, ancestor: &str, target: &str) -> bool {
        match self.model.history_states.get(target) {
            Some(history) => self.up_from(&history.parent).contains(&ancestor),
            None => target != ancestor && self.up_from(target).contains(&ancestor),
        }
    }

    /// Every state a microstep that takes a transition to `targets` can enter,
    /// `domain` being its transition domain or a state above it
    /// ([`Self::transition_domain`]): each state from the target up to the
    /// domain, a `<history>` target standing for its parent; every state below
    /// a target, which its default entry or a history's record can enter; and
    /// every state below a `<parallel>` among them, whose regions are entered
    /// together. Appendix D's entry set is among them whatever the defaults and
    /// the records are: `computeEntrySet` enters each target's default
    /// `<initial>` descendants, a `<history>` target's record (any child of its
    /// parent, shallow, or any descendant, deep) or its default transition's
    /// targets, which lie below the parent, and the states up to the domain
    /// with every region of a `<parallel>` among them; a domain above the
    /// real one (a transition whose targets lie below its source) only adds
    /// the states between. So what is counted over them can only overcount;
    /// what the microstep exits and does not enter is not among them. It is
    /// the one answer to which states a microstep can enter, for every bound
    /// that asks.
    pub fn entered(&self, domain: Option<&str>, targets: &[String]) -> Vec<&'m str> {
        let model = self.model;
        let mut entered: Vec<&'m str> = Vec::new();
        let mut subtrees: Vec<&'m str> = Vec::new();
        for target in targets {
            let named = model
                .history_states
                .get(target)
                .map_or(target.as_str(), |history| history.parent.as_str());
            let Some((id, _)) = model.states.get_key_value(named) else {
                continue;
            };
            subtrees.push(id.as_str());
            // Up to the domain, cut after as many steps as there are states,
            // as `up_from` cuts a parent chain that loops.
            let mut current = Some(id.as_str());
            for _ in 0..model.states.len() {
                let Some(state) = current.filter(|state| Some(*state) != domain) else {
                    break;
                };
                entered.push(state);
                let row = model.states.get(state);
                if row.is_some_and(|row| row.is_parallel) {
                    subtrees.push(state);
                }
                current = row.and_then(|row| row.parent.as_deref());
            }
        }
        for top in subtrees {
            entered.extend(self.below(Some(top)));
        }
        entered.sort_unstable();
        entered.dedup();
        entered
    }

    /// Every state strictly below `domain`, or every state of the document
    /// when `domain` is `None`, the `<scxml>` element: what a microstep
    /// whose transition domain is `domain` can exit or enter.
    pub fn below(&self, domain: Option<&str>) -> Vec<&'m str> {
        let model = self.model;
        model
            .states
            .keys()
            .map(String::as_str)
            .filter(|id| {
                domain.is_none_or(|domain| *id != domain && self.up_from(id).contains(&domain))
            })
            .collect()
    }
}

/// The configurations a document's state tree admits, as the most of some
/// weight one of them holds: a compound state, and the `<scxml>` element, is
/// in one of its children at a time, and a `<parallel>` in all of them. The
/// tree is read from each state's parent, the one fact the parser writes
/// first, so no field derived from it can disagree with it, and a parent chain
/// that loops is never reached from the `<scxml>` element.
pub(crate) struct Configurations<'m> {
    model: &'m SCXMLModel,
    /// The children of each state, by its id.
    children: BTreeMap<&'m str, Vec<&'m str>>,
    /// The children of the `<scxml>` element.
    top_level: Vec<&'m str>,
}

impl<'m> Configurations<'m> {
    /// The configurations of `model`.
    pub(crate) fn of(model: &'m SCXMLModel) -> Self {
        let mut children: BTreeMap<&'m str, Vec<&'m str>> = BTreeMap::new();
        let mut top_level = Vec::new();
        for (id, state) in &model.states {
            match state.parent.as_deref() {
                Some(parent) => children.entry(parent).or_default().push(id.as_str()),
                None => top_level.push(id.as_str()),
            }
        }
        Self {
            model,
            children,
            top_level,
        }
    }

    /// The children of `state`, those of the `<scxml>` element for `None`.
    pub(crate) fn children_of(&self, state: Option<&str>) -> &[&'m str] {
        match state {
            Some(id) => self.children.get(id).map_or(&[], Vec::as_slice),
            None => &self.top_level,
        }
    }

    /// The state `state` is a child of, `None` for a child of the `<scxml>`
    /// element.
    pub(crate) fn parent_of(&self, state: &str) -> Option<&'m str> {
        self.model.states.get(state)?.parent.as_deref()
    }

    /// Whether `state` is a `<parallel>`, whose children are active together,
    /// where any other's are alternatives.
    pub(crate) fn is_parallel(&self, state: Option<&str>) -> bool {
        state
            .and_then(|id| self.model.states.get(id))
            .is_some_and(|state| state.is_parallel)
    }

    /// The most `weight` gives in all to the states one configuration holds
    /// strictly below `state`, or in the whole document for `None`: over the
    /// children of a `<parallel>` the sum, over any other's the largest.
    pub(crate) fn heaviest(&self, state: Option<&str>, weight: &dyn Fn(&str) -> usize) -> usize {
        let below = self
            .children_of(state)
            .iter()
            .map(|child| weight(child).saturating_add(self.heaviest(Some(child), weight)));
        if self.is_parallel(state) {
            below.fold(0, usize::saturating_add)
        } else {
            below.max().unwrap_or(0)
        }
    }

    /// The most atomic states one configuration holds at or below `state`, or
    /// in the whole document for `None`. A state with no children is atomic
    /// unless it is a `<parallel>`, which the engine never asks for a
    /// transition itself.
    pub(crate) fn atomic_states(&self, state: Option<&str>) -> usize {
        let atomic =
            |id: &str| self.children_of(Some(id)).is_empty() && !self.is_parallel(Some(id));
        match state {
            Some(id) if atomic(id) => 1,
            _ => self.heaviest(state, &|id| usize::from(atomic(id))),
        }
    }

    /// Whether `state` can come to be in a final state, Appendix D's
    /// `isInFinalState` over every configuration: a compound state one of
    /// whose children is a `<final>`, and a `<parallel>` each of whose children
    /// can be in one. An atomic state never is, so a `<parallel>` with an atomic
    /// region, or a region with no `<final>` of its own, never completes.
    pub(crate) fn can_be_final(&self, state: &str) -> bool {
        let children = self.children_of(Some(state));
        if self.is_parallel(Some(state)) {
            !children.is_empty() && children.iter().all(|child| self.can_be_final(child))
        } else {
            children
                .iter()
                .any(|child| self.model.states.get(*child).is_some_and(|s| s.is_final))
        }
    }
}

/// Whether `transition` takes the event `event`: it is no eventless one, and
/// one of its event descriptors matches the name.
pub(crate) fn takes(transition: &Transition, event: &str) -> bool {
    !transition.event.is_empty()
        && (transition.matches_any_event || attribute_matches(&transition.event, event))
}

/// Each name that holds a value where a walk of executable content stands,
/// innermost last: the document's variables, `_event.data` in a transition
/// taken on an event whose schema it imports, and the item of each
/// `<foreach>` around it, typed in the scope
/// [`crate::forge::value_path::statechart_scope`] gives.
pub(crate) struct BlockPlaces {
    scope: TypeScope,
    places: Vec<(String, Place)>,
}

impl BlockPlaces {
    /// The places of `model` outside any block: its variables.
    pub(crate) fn of(model: &SCXMLModel) -> Self {
        let places = model
            .variables
            .iter()
            .chain(model.states.values().flat_map(|s| s.datamodel.iter()))
            .filter_map(|var| Some((var.id.clone(), value_path::variable_place(var)?)))
            .collect();
        Self {
            scope: value_path::statechart_scope(model),
            places,
        }
    }

    /// The place `path` (written as [`value_path`] writes one) names where the
    /// walk stands ([`value_path::resolve`]).
    fn place(&self, path: &str) -> Option<Place> {
        value_path::resolve(
            Some(&self.scope),
            |name| {
                self.places
                    .iter()
                    .rev()
                    .find(|(held, _)| held == name)
                    .map(|(_, place)| place)
            },
            path,
        )
    }

    /// Hold `_event.data` as the payload of the event `transition` is taken
    /// on, when the document imports its schema; whether it was held, so the
    /// walk lets it go ([`Self::release`]) when it leaves the content.
    pub(crate) fn enter_transition(&mut self, model: &SCXMLModel, transition: &Transition) -> bool {
        let payload = model
            .imported_event_schemas
            .get(&transition.event)
            .and_then(|schema| value_path::payload_place(model, &schema.name));
        let held = payload.is_some();
        if let Some(payload) = payload {
            self.places.push((EVENT_DATA_PATH.to_string(), payload));
        }
        held
    }

    /// The list a `<foreach>` walks, as the place its `array` names, when it
    /// names one.
    pub(crate) fn walked_list(&self, action: &Action) -> Option<Place> {
        crate::forge::expr::written_place(&action.array).and_then(|path| self.place(&path))
    }

    /// Hold `place` under `name`, a `<foreach>`'s item in its body.
    pub fn hold(&mut self, name: &str, place: Place) {
        self.places.push((name.trim().to_string(), place));
    }

    /// Let go of the innermost place held.
    pub(crate) fn release(&mut self) {
        self.places.pop();
    }
}

/// How many passes a `<foreach>` over `list` makes at most: the bound of the
/// list's type, wherever the list is held (a variable typed `list<T>[N]`, a
/// list of the payload, a list an enclosing loop's item holds), the number the
/// build holds after its limit name (docs/adr/0086 section 6.3). `None` for a
/// list whose bound the model does not state.
pub(crate) fn passes(list: Option<&Place>) -> Option<usize> {
    list.and_then(Place::list_bound)
        .and_then(|n| usize::try_from(n).ok())
}

/// `text` in lines of at most `width` characters, broken between words.
pub(crate) fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + word.len() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}
