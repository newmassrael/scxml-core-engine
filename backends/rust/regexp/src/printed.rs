// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Thompson's automaton as a build prints it where the subset construction stopped at its bound
//! (docs/adr/0149, D2, item 4): its states, and its classes with the ranges of code points the
//! build expanded from the pinned Unicode data, each a constant of the generated unit. The
//! simulation of D3 walks it, one set of states advanced per code point, in storage on the stack
//! of the call that tests a text; no heap and no recursion.
//!
//! The parts are checked when the unit that prints them is compiled: [`Thompson::printed`] is a
//! `const fn`, called in a constant, so parts that disagree are a build error of that unit and
//! never a fault of a running machine.

use crate::nfa::{Class, Kind, Range, State};
use crate::simulate::Regexp;
use crate::walk::Malformed;

/// The storage the simulation of an automaton of `STATES` states keeps: five words a state, the
/// two sets and the stack of [`Regexp`].
#[derive(Debug)]
pub struct Scratch<const STATES: usize>([[u32; 5]; STATES]);

impl<const STATES: usize> Scratch<STATES> {
    /// Storage for one test of a text.
    pub const fn new() -> Self {
        Scratch([[0; 5]; STATES])
    }
}

impl<const STATES: usize> Default for Scratch<STATES> {
    fn default() -> Self {
        Self::new()
    }
}

/// Thompson's automaton of `STATES` states as a build prints it, borrowed from the constants of
/// a generated unit.
#[derive(Clone, Copy, Debug)]
pub struct Thompson<'t, const STATES: usize> {
    states: &'t [State; STATES],
    classes: &'t [Class],
    ranges: &'t [Range],
    start: u32,
    accept: u32,
}

impl<'t, const STATES: usize> Thompson<'t, STATES> {
    /// The automaton of `states`, which starts in `start` and accepts in `accept`, whose classes
    /// are `classes` over `ranges`. Refused when the parts disagree: a start or an accepting
    /// state that is no state ([`Malformed::Start`]), an accepting state that does not accept
    /// ([`Malformed::Shape`]), a state that goes to no state or reads no class
    /// ([`Malformed::Target`]), and a class whose ranges lie outside `ranges`, or out of order
    /// ([`Malformed::Shape`]).
    pub const fn printed(
        states: &'t [State; STATES],
        classes: &'t [Class],
        ranges: &'t [Range],
        start: u32,
        accept: u32,
    ) -> Result<Self, Malformed> {
        if start as usize >= STATES || accept as usize >= STATES {
            return Err(Malformed::Start);
        }
        if !matches!(states[accept as usize].kind, Kind::Match) {
            return Err(Malformed::Shape);
        }
        let mut at = 0;
        while at < STATES {
            let State { kind, out } = states[at];
            let goes = match kind {
                Kind::Char(_) | Kind::Dot => (out[0] as usize) < STATES,
                Kind::Class(class) => {
                    (class as usize) < classes.len() && (out[0] as usize) < STATES
                }
                Kind::Split => (out[0] as usize) < STATES && (out[1] as usize) < STATES,
                Kind::Match => true,
            };
            if !goes {
                return Err(Malformed::Target { state: at });
            }
            at += 1;
        }
        let mut class = 0;
        while class < classes.len() {
            if !classes[class].holds(ranges) {
                return Err(Malformed::Shape);
            }
            class += 1;
        }
        Ok(Thompson {
            states,
            classes,
            ranges,
            start,
            accept,
        })
    }

    /// Whether the whole of `text` is in the language (RFC 9535, section 2.4.6). False for a byte
    /// sequence that is not UTF-8.
    pub fn matches(&self, text: &[u8], scratch: &mut Scratch<STATES>) -> bool {
        self.simulation(scratch).matches(text)
    }

    /// Whether some part of `text` is in the language, the text around it being any well-formed
    /// text (RFC 9535, section 2.4.7). False for a byte sequence that is not UTF-8.
    pub fn search(&self, text: &[u8], scratch: &mut Scratch<STATES>) -> bool {
        self.simulation(scratch).search(text)
    }

    /// The simulation of the automaton, its sets and its stack in `scratch`.
    fn simulation<'s>(&'s self, scratch: &'s mut Scratch<STATES>) -> Regexp<'s> {
        Regexp::new(
            self.states,
            self.classes,
            self.ranges,
            self.start,
            self.accept,
            scratch.0.as_flattened_mut(),
        )
    }
}
