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

use std::collections::{BTreeMap, BTreeSet};

use crate::event_descriptor::attribute_matches;
use crate::forge::event_schema_check::EVENT_DATA_PATH;
use crate::forge::value_path::{self, Place};
use crate::forge::value_type::TypeScope;
use crate::model::{Action, SCXMLModel, Transition};

/// The states of a document, as which can be in one configuration together.
pub struct Tree<'m> {
    model: &'m SCXMLModel,
    configurations: Configurations<'m>,
}

/// The states a microstep enters, as [`Tree::enter`] gathers them.
#[derive(Default)]
struct EntrySet<'m> {
    /// Every state entered.
    states: BTreeSet<&'m str>,
    /// Those entered by default, whose descendants are gathered already. What a
    /// state enters by default does not depend on what led to it, and a chain
    /// of states that loops ends where it repeats.
    by_default: BTreeSet<&'m str>,
}

impl<'m> Tree<'m> {
    /// The states of `model`.
    pub fn of(model: &'m SCXMLModel) -> Self {
        Self {
            model,
            configurations: Configurations::of(model),
        }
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
    /// ([`Self::transition_domain`]): Appendix D's entry set, `computeEntrySet`,
    /// read of the document. Each target is entered by default, with what its
    /// `<initial>` transition targets, as deep as that leads and with every region
    /// of a `<parallel>` on the way; then each state from the target up to the
    /// domain, with the default entry of every region of a `<parallel>` among them
    /// that holds no target.
    ///
    /// Two things the document does not say, and every state below is read in
    /// their place: what a `<history>` target enters, its record (any child of
    /// its parent, shallow, or any descendant, deep) or its default transition's
    /// targets, which lie below the parent as well; and what a state enters by
    /// default whose `<initial>` transition does not name it in every build
    /// ([`Self::initial_targets`]). A domain above the real one (a transition
    /// whose targets lie below its source) only adds the states between, and a
    /// region another transition of the microstep names a state of is entered
    /// by that one and not by default. So the entry set of a run is among the
    /// states answered, whatever the records are; what the microstep exits and
    /// does not enter is not. It is the one answer to which states a microstep
    /// can enter, for every bound that asks.
    pub fn entered(&self, domain: Option<&str>, targets: &[String]) -> Vec<&'m str> {
        let mut entry = EntrySet::default();
        self.enter(domain, targets, &mut entry);
        entry.states.into_iter().collect()
    }

    /// Every state the machine can enter as it starts: what the `<scxml>`
    /// element's `initial` leads to, read as [`Self::entered`] reads it.
    pub(crate) fn started(&self) -> Vec<&'m str> {
        match self.initial_targets(None) {
            Some(targets) => self.entered(None, targets),
            None => self.below(None),
        }
    }

    /// Adds to `entry` what a transition to `targets` enters below `domain`.
    fn enter(&self, domain: Option<&str>, targets: &[String], entry: &mut EntrySet<'m>) {
        let model = self.model;
        for target in targets {
            let history = model.history_states.get(target);
            let named = history.map_or(target.as_str(), |history| history.parent.as_str());
            let Some((id, _)) = model.states.get_key_value(named) else {
                continue;
            };
            let id = id.as_str();
            if history.is_some() {
                entry.states.extend(self.below(Some(id)));
            } else {
                self.enter_by_default(id, entry);
            }
            // Up to the domain, cut after as many steps as there are states,
            // as `up_from` cuts a parent chain that loops.
            let mut current = Some(id);
            for _ in 0..model.states.len() {
                let Some(state) = current.filter(|state| Some(*state) != domain) else {
                    break;
                };
                entry.states.insert(state);
                if self.configurations.is_parallel(Some(state)) {
                    for &region in self.configurations.children_of(Some(state)) {
                        if !targets.iter().any(|target| self.holds(region, target)) {
                            self.enter_by_default(region, entry);
                        }
                    }
                }
                current = self.configurations.parent_of(state);
            }
        }
    }

    /// Adds to `entry` what entering `state` enters where nothing names a state
    /// below it: `addDescendantStatesToEnter`.
    fn enter_by_default(&self, state: &'m str, entry: &mut EntrySet<'m>) {
        if !entry.by_default.insert(state) {
            return;
        }
        entry.states.insert(state);
        let children = self.configurations.children_of(Some(state));
        if children.is_empty() {
            return;
        }
        if self.configurations.is_parallel(Some(state)) {
            for &region in children {
                self.enter_by_default(region, entry);
            }
            return;
        }
        match self.initial_targets(Some(state)) {
            Some(targets) => self.enter(Some(state), targets, entry),
            None => entry.states.extend(self.below(Some(state))),
        }
    }

    /// The targets of the `<initial>` transition of `state`, a compound state, or
    /// of the `<scxml>` element for `None`; `None` where the document does not
    /// fix them: it names none, one that does not lie below `state`, or one that
    /// some build with `state` leaves out (docs/adr/0057), where that build's
    /// first child is entered instead.
    fn initial_targets(&self, state: Option<&str>) -> Option<&'m [String]> {
        let model = self.model;
        let (targets, presence) = match state {
            Some(id) => {
                let state = model.states.get(id)?;
                (&state.initial_targets, state.presence.as_ref())
            }
            None => (&model.initial_targets, None),
        };
        let fixed = |target: &String| {
            let target_presence = match model.history_states.get(target) {
                Some(history) => history.presence.as_ref(),
                None => match model.states.get(target) {
                    Some(target) => target.presence.as_ref(),
                    None => return false,
                },
            };
            target_presence == presence && state.is_none_or(|state| self.holds_below(state, target))
        };
        (!targets.is_empty() && targets.iter().all(fixed)).then_some(targets.as_slice())
    }

    /// Whether `target`, a state or a `<history>`, is `region` or lies below it.
    fn holds(&self, region: &str, target: &str) -> bool {
        target == region || self.holds_below(region, target)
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
