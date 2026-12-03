// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Deterministic automata over bytes, and the operations on them a grammar's checks are decided
//! with (docs/adr/0163, D2): the product constructions of union, intersection and difference
//! (Rabin and Scott 1959), the closure of prefixes, a witness text of a non-empty language, the
//! test of check 4 for a read past a token's end that no length bounds, and the printed form a
//! walk reads.
//!
//! An automaton here is complete: every state has a transition on each of the 256 bytes, and a
//! text no state accepts leads to a state from which nothing is accepted. Every construction
//! numbers the states it reaches from the start, in the order it reaches them, and stops once they
//! pass the bound it is given, as the subset construction of docs/adr/0149, D2 stops at
//! `regexp_states`, so its work is bounded and a count is there to report.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use crate::walk::{Malformed, Table};

/// The bytes an automaton reads.
pub(crate) const BYTES: usize = 256;

/// A construction that stopped: its reachable states passed `bound`, with `states` of them found
/// when it stopped, one more than the bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PastBound {
    /// The states found when the construction stopped.
    pub states: usize,
    /// The most states the automaton may have.
    pub bound: usize,
}

/// The states a construction reaches, numbered in the order it reaches them, held to a bound.
pub(crate) struct Reached<K> {
    index: BTreeMap<K, u32>,
    pub(crate) keys: Vec<K>,
    bound: usize,
}

impl<K: Ord + Clone> Reached<K> {
    pub(crate) fn new(bound: usize) -> Self {
        Reached {
            index: BTreeMap::new(),
            keys: Vec::new(),
            bound: bound.min(u32::MAX as usize),
        }
    }

    /// The number of the state `key`, numbering it when it is new; refused past the bound.
    pub(crate) fn id(&mut self, key: K) -> Result<u32, PastBound> {
        if let Some(&id) = self.index.get(&key) {
            return Ok(id);
        }
        if self.keys.len() >= self.bound {
            return Err(PastBound {
                states: self.keys.len() + 1,
                bound: self.bound,
            });
        }
        let id = self.keys.len() as u32;
        self.index.insert(key.clone(), id);
        self.keys.push(key);
        Ok(id)
    }
}

/// A complete deterministic automaton over bytes, owned: what the build's operations take and
/// give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dfa {
    /// The state each state goes to on each byte: row `s` is `next[s * 256..(s + 1) * 256]`.
    pub(crate) next: Vec<u32>,
    pub(crate) accepting: Vec<bool>,
    pub(crate) start: u32,
}

/// How far check 4 of docs/adr/0163, D2 finds a token read past its end: the subgraph of the
/// states that accept nothing but from which an accepting state can be reached, entered from an
/// accepting state through such states, is the part a walk reads past the last token it accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookahead {
    /// The subgraph has no cycle. A walk reads at most `bytes` past the end of each token, fewer
    /// than the automaton's states, and some text makes it read that many. `order` lists the
    /// subgraph's states so that every transition between two of them goes forward: the
    /// certificate a checker reads instead of deciding the check again.
    Bounded {
        /// The most bytes a walk reads past the end of a token.
        bytes: usize,
        /// The subgraph's states, in an order every transition among them follows.
        order: Vec<u32>,
    },
    /// The subgraph has a cycle: a token can be read past its end for as long as a text runs, so
    /// the point is printed with Reps's tabulation. `cycle` lists its states, each going to the
    /// next on some byte and the last to the first.
    Unbounded {
        /// The states of a cycle, in its order.
        cycle: Vec<u32>,
    },
}

/// A deterministic automaton over bytes in the form a walk reads and the build prints
/// (docs/adr/0149, D2, item 4): its states renumbered from the start in the order they are
/// reached, every state from which nothing is accepted made one dead state, numbered last, and the
/// bytes that every state treats alike made one class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Printed {
    classes: [u8; 256],
    next: Vec<u32>,
    accepting: Vec<bool>,
    start: u32,
    dead: Option<u32>,
}

impl Printed {
    /// The table a walk reads.
    pub fn table(&self) -> Table<'_, u32> {
        Table::from_parts(
            &self.classes,
            &self.next,
            &self.accepting,
            self.start,
            self.dead,
        )
    }

    /// The class of each byte.
    pub fn classes(&self) -> &[u8; 256] {
        &self.classes
    }

    /// The transitions, a row of one for each class for each state.
    pub fn transitions(&self) -> &[u32] {
        &self.next
    }

    /// Whether each state accepts.
    pub fn accepting(&self) -> &[bool] {
        &self.accepting
    }

    /// The state a walk starts in.
    pub fn start(&self) -> u32 {
        self.start
    }

    /// The state from which nothing is accepted, when the automaton has one.
    pub fn dead(&self) -> Option<u32> {
        self.dead
    }
}

impl Dfa {
    /// The automaton whose state `s` goes on byte `b` to `next[s * 256 + b]` and accepts when
    /// `accepting[s]`, starting in `start`. Refused when the parts disagree.
    pub fn new(start: u32, next: Vec<u32>, accepting: Vec<bool>) -> Result<Dfa, Malformed> {
        let states = accepting.len();
        if states == 0
            || states > u32::MAX as usize
            || states.checked_mul(BYTES) != Some(next.len())
        {
            return Err(Malformed::Shape);
        }
        if let Some(at) = next.iter().position(|&target| target as usize >= states) {
            return Err(Malformed::Target { state: at / BYTES });
        }
        if start as usize >= states {
            return Err(Malformed::Start);
        }
        Ok(Dfa {
            next,
            accepting,
            start,
        })
    }

    /// The automaton of no text: one state, which accepts nothing.
    pub fn none() -> Dfa {
        Dfa {
            next: vec![0; BYTES],
            accepting: vec![false],
            start: 0,
        }
    }

    /// The automaton of the one text `text`: a state for each byte read, one that accepts and
    /// one that is dead. Refused when those states pass `bound`.
    pub fn literal(text: &[u8], bound: usize) -> Result<Dfa, PastBound> {
        let states = text.len().saturating_add(2);
        if states > bound.min(u32::MAX as usize) {
            return Err(PastBound {
                states: bound.saturating_add(1),
                bound,
            });
        }
        let dead = (states - 1) as u32;
        let mut next = vec![dead; states * BYTES];
        for (at, &byte) in text.iter().enumerate() {
            next[at * BYTES + usize::from(byte)] = at as u32 + 1;
        }
        let mut accepting = vec![false; states];
        accepting[text.len()] = true;
        Ok(Dfa {
            next,
            accepting,
            start: 0,
        })
    }

    /// The states, every one of them, reached or not.
    pub fn states(&self) -> usize {
        self.accepting.len()
    }

    /// The state the automaton starts in.
    pub fn start(&self) -> u32 {
        self.start
    }

    /// Whether `state` accepts.
    pub fn accepts(&self, state: u32) -> bool {
        self.accepting[state as usize]
    }

    /// The state `state` goes to on `byte`.
    pub fn step(&self, state: u32, byte: u8) -> u32 {
        self.next[state as usize * BYTES + usize::from(byte)]
    }

    /// Whether the automaton accepts the whole of `text`.
    pub fn matches(&self, text: &[u8]) -> bool {
        let end = text
            .iter()
            .fold(self.start, |state, &byte| self.step(state, byte));
        self.accepts(end)
    }

    /// For each state, whether an accepting state can be reached from it.
    pub(crate) fn live(&self) -> Vec<bool> {
        let states = self.states();
        let mut back: Vec<Vec<u32>> = vec![Vec::new(); states];
        for (from, row) in self.next.chunks(BYTES).enumerate() {
            for &to in row {
                let into = &mut back[to as usize];
                if into.last() != Some(&(from as u32)) {
                    into.push(from as u32);
                }
            }
        }
        let mut live = self.accepting.clone();
        let mut stack: Vec<u32> = (0..states as u32).filter(|&s| live[s as usize]).collect();
        while let Some(state) = stack.pop() {
            for &from in &back[state as usize] {
                if !live[from as usize] {
                    live[from as usize] = true;
                    stack.push(from);
                }
            }
        }
        live
    }

    /// For each state, whether the start reaches it.
    fn reachable(&self) -> Vec<bool> {
        let mut reached = vec![false; self.states()];
        reached[self.start as usize] = true;
        let mut stack = vec![self.start];
        while let Some(state) = stack.pop() {
            for byte in 0..=u8::MAX {
                let to = self.step(state, byte);
                if !reached[to as usize] {
                    reached[to as usize] = true;
                    stack.push(to);
                }
            }
        }
        reached
    }

    /// The product of two automata, whose state is a pair of theirs, accepting as `keep` says of
    /// the pair's two answers.
    fn product(
        &self,
        other: &Dfa,
        bound: usize,
        keep: impl Fn(bool, bool) -> bool,
    ) -> Result<Dfa, PastBound> {
        let mut reached = Reached::new(bound);
        reached.id((self.start, other.start))?;
        let mut next = Vec::new();
        let mut accepting = Vec::new();
        let mut at = 0;
        while at < reached.keys.len() {
            let (mine, theirs) = reached.keys[at];
            accepting.push(keep(self.accepts(mine), other.accepts(theirs)));
            for byte in 0..=u8::MAX {
                next.push(reached.id((self.step(mine, byte), other.step(theirs, byte)))?);
            }
            at += 1;
        }
        Ok(Dfa {
            next,
            accepting,
            start: 0,
        })
    }

    /// The texts either automaton accepts.
    pub fn union(&self, other: &Dfa, bound: usize) -> Result<Dfa, PastBound> {
        self.product(other, bound, |mine, theirs| mine || theirs)
    }

    /// The texts both automata accept.
    pub fn intersection(&self, other: &Dfa, bound: usize) -> Result<Dfa, PastBound> {
        self.product(other, bound, |mine, theirs| mine && theirs)
    }

    /// The texts this automaton accepts and `other` does not.
    pub fn difference(&self, other: &Dfa, bound: usize) -> Result<Dfa, PastBound> {
        self.product(other, bound, |mine, theirs| mine && !theirs)
    }

    /// The closure of prefixes: every text that some text of the language begins with, the
    /// language among them. The same automaton, every state from which an accepting state can be
    /// reached made accepting.
    pub fn prefixes(&self) -> Dfa {
        Dfa {
            next: self.next.clone(),
            accepting: self.live(),
            start: self.start,
        }
    }

    /// A text of the language, when it has one: the shortest, and of those the least by its
    /// bytes. A breadth-first search reaches each state first by the least such text that leads
    /// there, so the first accepting state it takes from its queue gives the witness.
    pub fn witness(&self) -> Option<Vec<u8>> {
        let states = self.states();
        let mut parent: Vec<Option<(u32, u8)>> = vec![None; states];
        let mut reached = vec![false; states];
        reached[self.start as usize] = true;
        let mut queue = vec![self.start];
        let mut head = 0;
        while let Some(&state) = queue.get(head) {
            head += 1;
            if self.accepts(state) {
                let mut text = Vec::new();
                let mut at = state;
                while let Some((from, byte)) = parent[at as usize] {
                    text.push(byte);
                    at = from;
                }
                text.reverse();
                return Some(text);
            }
            for byte in 0..=u8::MAX {
                let to = self.step(state, byte);
                if !reached[to as usize] {
                    reached[to as usize] = true;
                    parent[to as usize] = Some((state, byte));
                    queue.push(to);
                }
            }
        }
        None
    }

    /// Check 4 of docs/adr/0163, D2: whether a walk reads past a token's end only a bounded
    /// number of bytes, decided on the subgraph of the states that accept nothing, from which an
    /// accepting state can be reached, entered from a reachable accepting state through such
    /// states. Without a cycle, the most bytes read past a token is the most such states on a
    /// path from an accepting state, and one more where the last of them, or an accepting state
    /// itself, goes on some byte to a state from which nothing is accepted. Time linear in the
    /// transitions.
    pub fn lookahead(&self) -> Lookahead {
        let states = self.states();
        let live = self.live();
        let reachable = self.reachable();
        let accepting: Vec<u32> = (0..states as u32)
            .filter(|&s| reachable[s as usize] && self.accepts(s))
            .collect();

        // The subgraph: entered from an accepting state, left at an accepting or a dead one.
        let mut inside = vec![false; states];
        let mut stack = accepting.clone();
        while let Some(state) = stack.pop() {
            for byte in 0..=u8::MAX {
                let to = self.step(state, byte);
                if live[to as usize] && !self.accepts(to) && !inside[to as usize] {
                    inside[to as usize] = true;
                    stack.push(to);
                }
            }
        }
        let mut successors: Vec<Vec<u32>> = vec![Vec::new(); states];
        let mut predecessors: Vec<Vec<u32>> = vec![Vec::new(); states];
        let mut indegree = vec![0usize; states];
        for from in (0..states as u32).filter(|&s| inside[s as usize]) {
            let mut row: Vec<u32> = (0..=u8::MAX)
                .map(|byte| self.step(from, byte))
                .filter(|&to| inside[to as usize])
                .collect();
            row.sort_unstable();
            row.dedup();
            for &to in &row {
                predecessors[to as usize].push(from);
                indegree[to as usize] += 1;
            }
            successors[from as usize] = row;
        }

        // Kahn's order of the subgraph; what it cannot order lies on or after a cycle.
        let mut order: Vec<u32> = (0..states as u32)
            .filter(|&s| inside[s as usize] && indegree[s as usize] == 0)
            .collect();
        let mut head = 0;
        while let Some(&state) = order.get(head) {
            head += 1;
            for &to in &successors[state as usize] {
                indegree[to as usize] -= 1;
                if indegree[to as usize] == 0 {
                    order.push(to);
                }
            }
        }
        let size = inside.iter().filter(|&&within| within).count();
        if order.len() < size {
            return Lookahead::Unbounded {
                cycle: cycle_back(&inside, &indegree, &predecessors),
            };
        }

        // The most subgraph states on a path from an accepting state to each, in that order.
        let to_dead = |state: u32| (0..=u8::MAX).any(|byte| !live[self.step(state, byte) as usize]);
        let mut depth = vec![0usize; states];
        let mut bytes = usize::from(accepting.iter().any(|&state| to_dead(state)));
        for &state in &order {
            let before = predecessors[state as usize]
                .iter()
                .map(|&from| depth[from as usize])
                .max()
                .unwrap_or(0);
            depth[state as usize] = before + 1;
            bytes = bytes.max(depth[state as usize] + usize::from(to_dead(state)));
        }
        Lookahead::Bounded { bytes, order }
    }

    /// The minimal automaton of the same language (Hopcroft 1971): the states the start reaches,
    /// every two from which the same texts are accepted made one. The partition of those states
    /// into the accepting ones and the others is refined by splitters drawn from a worklist, each a
    /// block and a class of the bytes every reached state goes alike on. A block a splitter cuts
    /// in two keeps the larger part, and the smaller enters the worklist with every class, so a
    /// state enters it O(log n) times for each class: time O(k n log n) for n states and k classes.
    /// The partition is Valmari and Lehtinen's ("Efficient minimization of DFAs with partial
    /// transition functions", 2008): every block's states lie together in one array, the ones a
    /// splitter marks moved to the front of their block. The states are numbered by the block
    /// they end in; [`Dfa::print`] numbers them again.
    pub fn minimal(&self) -> Dfa {
        // The states the start reaches, numbered in the order a breadth-first search reaches them.
        let mut number = vec![u32::MAX; self.states()];
        number[self.start as usize] = 0;
        let mut order: Vec<u32> = vec![self.start];
        let mut head = 0;
        while let Some(&state) = order.get(head) {
            head += 1;
            for byte in 0..=u8::MAX {
                let to = self.step(state, byte);
                if number[to as usize] == u32::MAX {
                    number[to as usize] = order.len() as u32;
                    order.push(to);
                }
            }
        }
        let n = order.len();

        // The classes of the bytes, each named by its least byte: `next[s * k + c]` is the state
        // the reached state `s` goes to on a byte of class `c`.
        let mut columns: BTreeSet<Vec<u32>> = BTreeSet::new();
        let mut letters: Vec<u8> = Vec::new();
        for byte in 0..=u8::MAX {
            let column: Vec<u32> = order
                .iter()
                .map(|&state| number[self.step(state, byte) as usize])
                .collect();
            if columns.insert(column) {
                letters.push(byte);
            }
        }
        let k = letters.len();
        let mut next = Vec::with_capacity(n * k);
        for &state in &order {
            for &byte in &letters {
                next.push(number[self.step(state, byte) as usize]);
            }
        }

        // The states that go into each state on each class, all in one array: those that go into
        // `t` on `c` are `sources[begins[c * n + t]..begins[c * n + t + 1]]`.
        let mut begins = vec![0usize; k * n + 1];
        for row in next.chunks(k) {
            for (class, &to) in row.iter().enumerate() {
                begins[class * n + to as usize] += 1;
            }
        }
        let mut total = 0;
        for slot in begins.iter_mut() {
            let count = *slot;
            *slot = total;
            total += count;
        }
        let mut fill = begins.clone();
        let mut sources = vec![0u32; n * k];
        for (from, row) in next.chunks(k).enumerate() {
            for (class, &to) in row.iter().enumerate() {
                let slot = &mut fill[class * n + to as usize];
                sources[*slot] = from as u32;
                *slot += 1;
            }
        }

        // The partition: block `b` is `elements[first[b]..end[b]]`, its first `marked[b]`
        // marked, and `place[s]` is where state `s` stands in `elements`.
        let accepts = |state: u32| self.accepts(order[state as usize]);
        let mut elements: Vec<u32> = (0..n as u32).filter(|&state| accepts(state)).collect();
        let accepting = elements.len();
        elements.extend((0..n as u32).filter(|&state| !accepts(state)));
        let mut place = vec![0usize; n];
        for (at, &state) in elements.iter().enumerate() {
            place[state as usize] = at;
        }
        let mut first: Vec<usize> = Vec::new();
        let mut end: Vec<usize> = Vec::new();
        let mut block = vec![0usize; n];
        for (from, to) in [(0, accepting), (accepting, n)] {
            if from < to {
                for &state in &elements[from..to] {
                    block[state as usize] = first.len();
                }
                first.push(from);
                end.push(to);
            }
        }
        let mut marked = vec![0usize; first.len()];

        // The worklist starts with the smaller of the two blocks and every class; one block, of
        // all the states or of none that accepts, is split by nothing.
        let mut work: Vec<(usize, usize)> = Vec::new();
        if first.len() == 2 {
            let smaller = usize::from(end[1] - first[1] < end[0] - first[0]);
            work.extend((0..k).map(|class| (smaller, class)));
        }
        let mut touched: Vec<usize> = Vec::new();
        let mut splitter: Vec<u32> = Vec::new();
        while let Some((splitting, class)) = work.pop() {
            splitter.clear();
            splitter.extend_from_slice(&elements[first[splitting]..end[splitting]]);
            for &target in &splitter {
                let at = class * n + target as usize;
                for &source in &sources[begins[at]..begins[at + 1]] {
                    let owner = block[source as usize];
                    let here = place[source as usize];
                    let front = first[owner] + marked[owner];
                    if here >= front {
                        let other = elements[front];
                        elements.swap(here, front);
                        place[other as usize] = here;
                        place[source as usize] = front;
                        if marked[owner] == 0 {
                            touched.push(owner);
                        }
                        marked[owner] += 1;
                    }
                }
            }
            for cut in touched.drain(..) {
                let (low, high, count) = (first[cut], end[cut], marked[cut]);
                marked[cut] = 0;
                if count == high - low {
                    continue;
                }
                let new = first.len();
                if count <= high - low - count {
                    first.push(low);
                    end.push(low + count);
                    first[cut] = low + count;
                } else {
                    first.push(low + count);
                    end.push(high);
                    end[cut] = low + count;
                }
                marked.push(0);
                for &state in &elements[first[new]..end[new]] {
                    block[state as usize] = new;
                }
                work.extend((0..k).map(|class| (new, class)));
            }
        }

        // One state for each block, read off any state of it.
        let mut minimal_next = Vec::with_capacity(first.len() * BYTES);
        let mut minimal_accepting = Vec::with_capacity(first.len());
        for &low in &first {
            let state = order[elements[low] as usize];
            minimal_accepting.push(self.accepts(state));
            for byte in 0..=u8::MAX {
                minimal_next.push(block[number[self.step(state, byte) as usize] as usize] as u32);
            }
        }
        Dfa {
            next: minimal_next,
            accepting: minimal_accepting,
            start: block[0] as u32,
        }
    }

    /// The form a walk reads and the build prints: the states the start reaches from which an
    /// accepting state can be reached, numbered in the order a breadth-first search reaches them,
    /// then one dead state for all the others, if there are any; and a class for each set of bytes
    /// on which every state goes alike, numbered in the order of their least bytes.
    pub fn print(&self) -> Printed {
        self.print_numbered().0
    }

    /// The printed form, as [`Dfa::print`] makes it, with the number it gives each state of this
    /// automaton: `Some` for a state the start reaches from which an accepting state can be
    /// reached, and `None` for every other, which the printed form holds as its dead state or not
    /// at all. What a build that labels the states of an automaton reads each label's printed
    /// state from: a scanner's accepting states each tell which token was read (docs/adr/0163,
    /// D2 item 4).
    pub fn print_numbered(&self) -> (Printed, Vec<Option<u32>>) {
        let live = self.live();
        let mut number = vec![u32::MAX; self.states()];
        let mut order: Vec<u32> = Vec::new();
        if live[self.start as usize] {
            number[self.start as usize] = 0;
            order.push(self.start);
        }
        let mut head = 0;
        while let Some(&state) = order.get(head) {
            head += 1;
            for byte in 0..=u8::MAX {
                let to = self.step(state, byte);
                if live[to as usize] && number[to as usize] == u32::MAX {
                    number[to as usize] = order.len() as u32;
                    order.push(to);
                }
            }
        }
        let dead_number = order.len() as u32;
        let has_dead = order.is_empty()
            || order
                .iter()
                .any(|&state| (0..=u8::MAX).any(|byte| !live[self.step(state, byte) as usize]));
        let dead = has_dead.then_some(dead_number);
        let target = |state: u32, byte: u8| {
            let to = self.step(state, byte);
            if live[to as usize] {
                number[to as usize]
            } else {
                dead_number
            }
        };

        let mut classes = [0u8; 256];
        let mut index: BTreeMap<Vec<u32>, u8> = BTreeMap::new();
        let mut columns: Vec<Vec<u32>> = Vec::new();
        for byte in 0..=u8::MAX {
            let column: Vec<u32> = order
                .iter()
                .map(|&state| target(state, byte))
                .chain(dead)
                .collect();
            let class = match index.get(&column) {
                Some(&class) => class,
                None => {
                    let class = columns.len() as u8;
                    index.insert(column.clone(), class);
                    columns.push(column);
                    class
                }
            };
            classes[usize::from(byte)] = class;
        }

        let count = order.len() + usize::from(has_dead);
        let width = columns.len();
        let mut next = vec![0; count * width];
        for (class, column) in columns.iter().enumerate() {
            for (row, &target) in column.iter().enumerate() {
                next[row * width + class] = target;
            }
        }
        let mut accepting: Vec<bool> = order.iter().map(|&state| self.accepts(state)).collect();
        accepting.extend(dead.map(|_| false));
        let printed = Printed {
            classes,
            next,
            accepting,
            start: if order.is_empty() { dead_number } else { 0 },
            dead,
        };
        let numbers = number
            .into_iter()
            .map(|n| (n != u32::MAX).then_some(n))
            .collect();
        (printed, numbers)
    }
}

/// A cycle among the states Kahn's order left: each of them has a predecessor among them, so a
/// walk back along predecessors repeats a state, and the stretch between the two visits, read
/// forward, is a cycle.
fn cycle_back(inside: &[bool], indegree: &[usize], predecessors: &[Vec<u32>]) -> Vec<u32> {
    let left = |state: u32| inside[state as usize] && indegree[state as usize] > 0;
    let mut path: Vec<u32> = Vec::new();
    let mut place = vec![usize::MAX; inside.len()];
    let mut at = (0..inside.len() as u32).find(|&s| left(s));
    while let Some(state) = at {
        if place[state as usize] != usize::MAX {
            let mut cycle = path.split_off(place[state as usize]);
            cycle.reverse();
            return cycle;
        }
        place[state as usize] = path.len();
        path.push(state);
        at = predecessors[state as usize]
            .iter()
            .copied()
            .find(|&from| left(from));
    }
    path
}
