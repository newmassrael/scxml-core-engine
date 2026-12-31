// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which states the microsteps of one macrostep can enter again, and what each
//! microstep can enter and exit (docs/adr/0169, D2 item 5).
//!
//! A block of a state runs where the state is entered or exited, so a macrostep
//! runs it as often as it enters the state and no more. A state comes back in a
//! macrostep where, after a microstep that left it active, some chain of later
//! microsteps can enter it: from the states that can be active beside it, each
//! transition a later microstep can take whose source can be active adds the
//! states it can enter, until none adds one, and the state comes back where one
//! of those transitions can enter it. Each step keeps every state a
//! configuration can hold and takes none away, so a state that does not come back
//! here comes back in no run. Every microstep after the first enters it at most
//! once in all then, and exits it at most once: between two exits, as between
//! two entries, there is an entry of it that the walk would have found.

use std::collections::BTreeSet;

use crate::bound_reading::Tree;
use crate::model::{SCXMLModel, Transition};

/// The states a microstep can enter and exit, by name.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Touched<'m> {
    pub entered: BTreeSet<&'m str>,
    pub exited: BTreeSet<&'m str>,
}

/// The entries of the microsteps after the first of one macrostep.
pub(crate) struct Entries<'m> {
    model: &'m SCXMLModel,
    tree: Tree<'m>,
    /// The states one macrostep can enter more than once after its first
    /// microstep, or enter again after that one left them active.
    returning: BTreeSet<&'m str>,
}

impl<'m> Entries<'m> {
    /// The entries of `model` where `later` are the transitions a microstep
    /// after the first can take, each with the state it is written in.
    pub fn of(model: &'m SCXMLModel, later: &[(&str, &Transition)]) -> Self {
        let tree = Tree::of(model);
        let moves: Vec<(&str, Vec<&'m str>)> = later
            .iter()
            .filter(|(_, transition)| !transition.targets.is_empty())
            .map(|(source, transition)| {
                let domain = tree.transition_domain(source, &transition.targets);
                (*source, tree.entered(domain, &transition.targets))
            })
            .collect();
        let returning = model
            .states
            .keys()
            .map(String::as_str)
            .filter(|state| moves.iter().any(|(_, enters)| enters.contains(state)))
            .filter(|state| comes_back(model, &tree, &moves, state))
            .collect();
        Self {
            model,
            tree,
            returning,
        }
    }

    /// Whether one macrostep can enter `state` more than once.
    pub fn comes_back(&self, state: &str) -> bool {
        self.returning.contains(state)
    }

    /// What a microstep that takes any of `transitions`, each with the state it
    /// is written in, can enter and exit.
    pub fn touched<'t>(
        &self,
        transitions: impl Iterator<Item = (&'t str, &'t Transition)>,
    ) -> Touched<'m> {
        let mut touched = Touched::default();
        for (source, transition) in transitions.filter(|(_, t)| !t.targets.is_empty()) {
            let domain = self.tree.transition_domain(source, &transition.targets);
            self.enter(&mut touched, domain, &transition.targets);
            // What it exits is active with its source.
            let below = self.tree.below(domain).into_iter();
            touched
                .exited
                .extend(below.filter(|state| self.tree.coexist(source, state)));
        }
        touched
    }

    /// What the start of the machine can enter: its initial configuration.
    pub fn started(&self) -> Touched<'m> {
        let mut touched = Touched::default();
        self.enter(&mut touched, None, &self.model.initial_targets);
        touched
    }

    /// Adds to `touched` what a microstep enters below `domain` for `targets`. A
    /// `<final>` child of the `<scxml>` element ends the machine, which exits it:
    /// its exit is the entering microstep's.
    fn enter(&self, touched: &mut Touched<'m>, domain: Option<&str>, targets: &[String]) {
        for state in self.tree.entered(domain, targets) {
            touched.entered.insert(state);
            if self
                .model
                .states
                .get(state)
                .is_some_and(|row| row.is_final && row.parent.is_none())
            {
                touched.exited.insert(state);
            }
        }
    }
}

/// Whether a chain of `moves`, each a source with the states it can enter, can
/// enter `state` once `state` is active, with whatever can be active beside it.
fn comes_back(
    model: &SCXMLModel,
    tree: &Tree<'_>,
    moves: &[(&str, Vec<&str>)],
    state: &str,
) -> bool {
    let mut active: BTreeSet<&str> = model
        .states
        .keys()
        .map(String::as_str)
        .filter(|other| tree.coexist(state, other))
        .collect();
    loop {
        let before = active.len();
        for (source, enters) in moves {
            if active.contains(source) {
                if enters.contains(&state) {
                    return true;
                }
                active.extend(enters.iter().copied());
            }
        }
        if active.len() == before {
            return false;
        }
    }
}
