// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! CFL-reachability (Yannakakis, "Graph-theoretic methods in database theory", PODS 1990; Reps,
//! "Program analysis via graph reachability", Information and Software Technology 1998): which
//! states of a finite automaton the texts of a context-free language take each state to, decided
//! as a summary relation per rule, the least fixed point of the rules read as equations over
//! relations. Check 5 of docs/adr/0163, D2 asks it of what the printer can write after a token,
//! and of every prefix of that, so each rule has two summaries: one for its texts, and one for the
//! texts its texts begin with that are not empty.
//!
//! The grammar's terminals are regular languages, each given as an automaton, so a terminal's
//! summaries are read off the product of the two automata. Time of the order of the grammar's
//! size times the cube of the automaton's states, with no term in the length of any text.

use alloc::vec;
use alloc::vec::Vec;

use crate::automaton::Dfa;
use crate::walk::Malformed;

/// A part of a rule's alternative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// The terminal of this number: a text of its language.
    Terminal(u32),
    /// The rule of this number: a text it derives.
    Rule(u32),
}

/// A context-free grammar over regular terminals: for each rule its alternatives, each a sequence
/// of symbols, the empty sequence deriving the empty text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grammar {
    terminals: Vec<Dfa>,
    rules: Vec<Vec<Vec<Symbol>>>,
}

impl Grammar {
    /// The grammar of `terminals` and `rules`. Refused when a symbol names a terminal or a rule
    /// there is not, naming the rule that holds it.
    pub fn new(terminals: Vec<Dfa>, rules: Vec<Vec<Vec<Symbol>>>) -> Result<Grammar, Malformed> {
        for (rule, alternatives) in rules.iter().enumerate() {
            let named = alternatives.iter().flatten().all(|symbol| match *symbol {
                Symbol::Terminal(terminal) => (terminal as usize) < terminals.len(),
                Symbol::Rule(other) => (other as usize) < rules.len(),
            });
            if !named {
                return Err(Malformed::Target { state: rule });
            }
        }
        Ok(Grammar { terminals, rules })
    }
}

/// A relation over the states of an automaton: a row of bits for each state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relation {
    states: usize,
    words: usize,
    bits: Vec<u64>,
}

impl Relation {
    fn empty(states: usize) -> Relation {
        let words = states.div_ceil(64).max(1);
        Relation {
            states,
            words,
            bits: vec![0; states * words],
        }
    }

    fn identity(states: usize) -> Relation {
        let mut relation = Relation::empty(states);
        for state in 0..states {
            relation.insert(state, state);
        }
        relation
    }

    fn insert(&mut self, from: usize, to: usize) {
        self.bits[from * self.words + to / 64] |= 1 << (to % 64);
    }

    /// Whether the relation holds `from` and `to`.
    pub fn contains(&self, from: u32, to: u32) -> bool {
        let (from, to) = (from as usize, to as usize);
        from < self.states
            && to < self.states
            && self.bits[from * self.words + to / 64] & (1 << (to % 64)) != 0
    }

    /// Whether it holds no pair.
    pub fn is_empty(&self) -> bool {
        self.bits.iter().all(|&word| word == 0)
    }

    /// Its pairs, by their first state and then their second.
    pub fn pairs(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        (0..self.states as u32).flat_map(move |from| {
            (0..self.states as u32)
                .filter(move |&to| self.contains(from, to))
                .map(move |to| (from, to))
        })
    }

    /// This relation, then `other`: the pairs `(x, z)` with `(x, y)` in this one and `(y, z)`
    /// in `other`.
    fn then(&self, other: &Relation) -> Relation {
        let mut out = Relation::empty(self.states);
        for (from, row) in out.bits.chunks_mut(self.words).enumerate() {
            for (through, theirs) in other.bits.chunks(self.words).enumerate() {
                if self.contains(from as u32, through as u32) {
                    for (word, &their) in row.iter_mut().zip(theirs) {
                        *word |= their;
                    }
                }
            }
        }
        out
    }

    /// Adds every pair of `other`; whether one was new.
    fn absorb(&mut self, other: &Relation) -> bool {
        let mut grew = false;
        for (word, &their) in self.bits.iter_mut().zip(&other.bits) {
            let merged = *word | their;
            grew |= merged != *word;
            *word = merged;
        }
        grew
    }
}

/// The summaries of every rule of a grammar on one automaton.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summaries {
    whole: Vec<Relation>,
    prefixes: Vec<Relation>,
}

impl Summaries {
    /// The pairs `(q, q')` such that some text the rule derives takes `q` to `q'`.
    pub fn whole(&self, rule: u32) -> &Relation {
        &self.whole[rule as usize]
    }

    /// The pairs `(q, q')` such that some text that is not empty, and that a text the rule
    /// derives begins with, takes `q` to `q'`.
    pub fn prefixes(&self, rule: u32) -> &Relation {
        &self.prefixes[rule as usize]
    }
}

impl Dfa {
    /// The summaries of each rule of `grammar` on this automaton: the least relations that the
    /// terminals' summaries and every alternative of every rule satisfy, by Kleene's iteration
    /// from the empty relations. A text that a rule's alternative begins with is a text of each
    /// part before one part, then a text that part begins with, and is counted only where every
    /// part after it derives some text.
    pub fn reachability(&self, grammar: &Grammar) -> Summaries {
        let states = self.states();
        let terminals: Vec<(Relation, Relation)> = grammar
            .terminals
            .iter()
            .map(|terminal| self.summarise(terminal))
            .collect();
        let mut whole = vec![Relation::empty(states); grammar.rules.len()];
        let mut prefixes = whole.clone();
        loop {
            let mut grew = false;
            for (rule, alternatives) in grammar.rules.iter().enumerate() {
                for sequence in alternatives {
                    let part = |symbol: Symbol| match symbol {
                        Symbol::Terminal(terminal) => {
                            let (read, begun) = &terminals[terminal as usize];
                            (read, begun)
                        }
                        Symbol::Rule(other) => (&whole[other as usize], &prefixes[other as usize]),
                    };
                    // Whether every part from each on derives some text.
                    let mut rest_has_text = vec![true; sequence.len() + 1];
                    for at in (0..sequence.len()).rev() {
                        rest_has_text[at] =
                            rest_has_text[at + 1] && !part(sequence[at]).0.is_empty();
                    }
                    let mut read = Relation::identity(states);
                    let mut begun = Relation::empty(states);
                    for (at, &symbol) in sequence.iter().enumerate() {
                        let (whole_part, begun_part) = part(symbol);
                        if rest_has_text[at + 1] {
                            begun.absorb(&read.then(begun_part));
                        }
                        read = read.then(whole_part);
                    }
                    grew |= whole[rule].absorb(&read);
                    grew |= prefixes[rule].absorb(&begun);
                }
            }
            if !grew {
                break;
            }
        }
        Summaries { whole, prefixes }
    }

    /// A terminal's two summaries on this automaton, read off their product from each state: the
    /// pairs a text of the terminal's language gives, and those a text that is not empty and
    /// that such a text begins with gives.
    fn summarise(&self, terminal: &Dfa) -> (Relation, Relation) {
        let states = self.states();
        let own = terminal.states();
        let live = terminal.live();
        let mut whole = Relation::empty(states);
        let mut begun = Relation::empty(states);
        if !live[terminal.start as usize] {
            return (whole, begun);
        }
        // A configuration is a state of each automaton and whether a byte has been read.
        let index = |state: u32, theirs: u32, moved: bool| {
            (state as usize * own + theirs as usize) * 2 + usize::from(moved)
        };
        let mut seen = vec![false; states * own * 2];
        let mut stack: Vec<(u32, u32, bool)> = Vec::new();
        for from in 0..states as u32 {
            seen.fill(false);
            seen[index(from, terminal.start, false)] = true;
            stack.push((from, terminal.start, false));
            while let Some((state, theirs, moved)) = stack.pop() {
                if terminal.accepts(theirs) {
                    whole.insert(from as usize, state as usize);
                }
                if moved {
                    begun.insert(from as usize, state as usize);
                }
                for byte in 0..=u8::MAX {
                    let next_theirs = terminal.step(theirs, byte);
                    if !live[next_theirs as usize] {
                        continue;
                    }
                    let next = (self.step(state, byte), next_theirs, true);
                    let at = index(next.0, next.1, true);
                    if !seen[at] {
                        seen[at] = true;
                        stack.push(next);
                    }
                }
            }
        }
        (whole, begun)
    }
}
