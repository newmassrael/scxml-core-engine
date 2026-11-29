// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The operations whose result needs the subset construction (Rabin and Scott 1959; Aho, Lam,
//! Sethi and Ullman, Algorithm 3.20): the concatenation of two languages, and the image of a
//! language under a finite transducer, which check 6 of docs/adr/0163, D2 compares with a
//! token's language for every conversion but `float`. Each builds an automaton over bytes with
//! transitions on no byte, then determinises it within the bound it is given.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::automaton::{Dfa, PastBound, Reached, BYTES};
use crate::walk::Malformed;

/// An automaton over bytes with transitions on ranges of bytes and on no byte, built only to be
/// determinised.
pub(crate) struct Nfa {
    edges: Vec<Vec<(u8, u8, u32)>>,
    empty: Vec<Vec<u32>>,
    accepting: Vec<bool>,
}

impl Nfa {
    pub(crate) fn new() -> Self {
        Nfa {
            edges: Vec::new(),
            empty: Vec::new(),
            accepting: Vec::new(),
        }
    }

    /// A new state.
    pub(crate) fn add(&mut self, accepting: bool) -> u32 {
        self.edges.push(Vec::new());
        self.empty.push(Vec::new());
        self.accepting.push(accepting);
        (self.accepting.len() - 1) as u32
    }

    /// A transition from `from` to `to` on the bytes `first` to `last`.
    fn edge(&mut self, from: u32, first: u8, last: u8, to: u32) {
        self.edges[from as usize].push((first, last, to));
    }

    /// A transition from `from` to `to` on no byte.
    pub(crate) fn empty_edge(&mut self, from: u32, to: u32) {
        self.empty[from as usize].push(to);
    }

    /// A path from `from` to `to` that reads `bytes` in order, through states of its own, or a
    /// transition on no byte when there are none.
    fn path(&mut self, from: u32, bytes: impl Iterator<Item = u8>, to: u32) {
        let mut at = from;
        let mut pending: Option<u8> = None;
        for byte in bytes {
            if let Some(read) = pending {
                let middle = self.add(false);
                self.edge(at, read, read, middle);
                at = middle;
            }
            pending = Some(byte);
        }
        match pending {
            Some(read) => self.edge(at, read, read, to),
            None => self.empty_edge(at, to),
        }
    }

    /// A path from `from` to `to` that reads one byte of each range of `ranges` in order, through
    /// states of its own: the UTF-8 of a range of code points, a byte range for each byte of it
    /// (docs/adr/0149, D2, item 3).
    pub(crate) fn ranges_path(&mut self, from: u32, ranges: &[(u8, u8)], to: u32) {
        let mut at = from;
        for (index, &(first, last)) in ranges.iter().enumerate() {
            let next = if index + 1 == ranges.len() {
                to
            } else {
                self.add(false)
            };
            self.edge(at, first, last, next);
            at = next;
        }
    }

    /// Embeds `dfa`, its accepting states accepting here only when `accepting` is true, and
    /// leaves out every transition into a state from which nothing is accepted; the number its
    /// first state is given here.
    fn embed(&mut self, dfa: &Dfa, accepting: bool) -> u32 {
        let live = dfa.live();
        let base = self.accepting.len() as u32;
        for state in 0..dfa.states() as u32 {
            self.add(accepting && dfa.accepts(state));
        }
        for state in 0..dfa.states() as u32 {
            // Runs of consecutive bytes that go to one state, each one transition.
            let mut run: Option<(u8, u8, u32)> = None;
            for byte in 0..=u8::MAX {
                let to = dfa.step(state, byte);
                match run {
                    Some((first, _, target)) if target == to => run = Some((first, byte, to)),
                    _ => {
                        if let Some((first, last, target)) = run {
                            if live[target as usize] {
                                self.edge(base + state, first, last, base + target);
                            }
                        }
                        run = Some((byte, byte, to));
                    }
                }
            }
            if let Some((first, last, target)) = run {
                if live[target as usize] {
                    self.edge(base + state, first, last, base + target);
                }
            }
        }
        base
    }

    /// Adds to `set` every state its transitions on no byte reach, and sorts it. `seen` is
    /// clear before and after.
    fn close(&self, set: &mut Vec<u32>, seen: &mut [bool]) {
        for &state in set.iter() {
            seen[state as usize] = true;
        }
        let mut stack = set.clone();
        while let Some(state) = stack.pop() {
            for &to in &self.empty[state as usize] {
                if !seen[to as usize] {
                    seen[to as usize] = true;
                    set.push(to);
                    stack.push(to);
                }
            }
        }
        for &state in set.iter() {
            seen[state as usize] = false;
        }
        set.sort_unstable();
        set.dedup();
    }

    /// The subset construction from `start`: a state for each set of states reached, the empty
    /// set the dead state, stopped once the sets pass `bound`.
    pub(crate) fn determinise(&self, start: u32, bound: usize) -> Result<Dfa, PastBound> {
        let mut seen = vec![false; self.accepting.len()];
        let mut first = vec![start];
        self.close(&mut first, &mut seen);
        let mut reached: Reached<Vec<u32>> = Reached::new(bound);
        reached.id(first)?;
        let mut moves: Vec<Vec<u32>> = vec![Vec::new(); BYTES];
        let mut next = Vec::new();
        let mut accepting = Vec::new();
        let mut at = 0;
        while at < reached.keys.len() {
            let set = &reached.keys[at];
            accepting.push(set.iter().any(|&state| self.accepting[state as usize]));
            for &state in set {
                for &(first, last, to) in &self.edges[state as usize] {
                    for byte in first..=last {
                        moves[usize::from(byte)].push(to);
                    }
                }
            }
            for byte_moves in moves.iter_mut() {
                let mut set = core::mem::take(byte_moves);
                self.close(&mut set, &mut seen);
                next.push(reached.id(set)?);
            }
            at += 1;
        }
        Ok(Dfa {
            next,
            accepting,
            start: 0,
        })
    }
}

/// What a transducer's transition writes for one byte it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    /// This byte.
    Byte(u8),
    /// The byte read.
    Read,
}

/// A transition of a transducer: from `from`, on a byte from `first` to `last`, to `to`,
/// writing `out`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    /// The state the transition leaves.
    pub from: u32,
    /// The least byte it reads.
    pub first: u8,
    /// The greatest byte it reads.
    pub last: u8,
    /// The state it enters.
    pub to: u32,
    /// What it writes, in order.
    pub out: Vec<Out>,
}

/// A finite transducer from bytes to bytes (Berstel, *Transductions and Context-Free
/// Languages*, 1979): transitions that read a byte and write bytes, and, for each state where a
/// text may end, the bytes written at its end. A text is transduced along every run that reads
/// all of it and ends where a text may end; a byte no transition reads ends the run. A
/// conversion's read and print composed is one, its image the spellings the print gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transducer {
    start: u32,
    finals: Vec<Option<Vec<u8>>>,
    edges: Vec<Vec<Edge>>,
}

impl Transducer {
    /// The transducer of the states of `finals`, starting in `start`, where a text may end in
    /// state `s` when `finals[s]` holds the bytes then written, with the transitions `edges`.
    /// Refused when they name a state there is not, or a range whose first byte is past its last.
    pub fn new(
        start: u32,
        finals: Vec<Option<Vec<u8>>>,
        edges: Vec<Edge>,
    ) -> Result<Transducer, Malformed> {
        let states = finals.len();
        if states == 0 || states > u32::MAX as usize {
            return Err(Malformed::Shape);
        }
        if start as usize >= states {
            return Err(Malformed::Start);
        }
        let mut by_state: Vec<Vec<Edge>> = (0..states).map(|_| Vec::new()).collect();
        for edge in edges {
            if edge.from as usize >= states || edge.to as usize >= states {
                return Err(Malformed::Target {
                    state: edge.from as usize,
                });
            }
            if edge.first > edge.last {
                return Err(Malformed::Shape);
            }
            by_state[edge.from as usize].push(edge);
        }
        Ok(Transducer {
            start,
            finals,
            edges: by_state,
        })
    }
}

impl Dfa {
    /// The texts made of a text of this language followed by one of `other`'s.
    pub fn concatenation(&self, other: &Dfa, bound: usize) -> Result<Dfa, PastBound> {
        let mut nfa = Nfa::new();
        let first = nfa.embed(self, false);
        let second = nfa.embed(other, true);
        for state in 0..self.states() as u32 {
            if self.accepts(state) {
                nfa.empty_edge(first + state, second + other.start);
            }
        }
        nfa.determinise(first + self.start, bound)
    }

    /// The image of the language under `transducer`: every text it writes for a text of the
    /// language. Built over the pairs of a state of this automaton and one of the transducer's,
    /// each transition a path that writes what the transducer's writes, then determinised.
    pub fn image(&self, transducer: &Transducer, bound: usize) -> Result<Dfa, PastBound> {
        let live = self.live();
        if !live[self.start as usize] {
            return Ok(Dfa::none());
        }
        let mut nfa = Nfa::new();
        let accept = nfa.add(true);
        let start = nfa.add(false);
        let mut pairs: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        pairs.insert((self.start, transducer.start), start);
        let mut work = vec![(self.start, transducer.start)];
        while let Some((state, own)) = work.pop() {
            let from = pairs[&(state, own)];
            for edge in &transducer.edges[own as usize] {
                for byte in edge.first..=edge.last {
                    let to_state = self.step(state, byte);
                    if !live[to_state as usize] {
                        continue;
                    }
                    let key = (to_state, edge.to);
                    let to = match pairs.get(&key) {
                        Some(&to) => to,
                        None => {
                            let to = nfa.add(false);
                            pairs.insert(key, to);
                            work.push(key);
                            to
                        }
                    };
                    let written = edge.out.iter().map(|out| match *out {
                        Out::Byte(written) => written,
                        Out::Read => byte,
                    });
                    nfa.path(from, written, to);
                }
            }
            if self.accepts(state) {
                if let Some(end) = &transducer.finals[own as usize] {
                    nfa.path(from, end.iter().copied(), accept);
                }
            }
        }
        nfa.determinise(start, bound)
    }
}
