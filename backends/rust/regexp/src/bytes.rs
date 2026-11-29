// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A regular expression written in a document, built when the machine is built (docs/adr/0149,
//! D2): Thompson's automaton over code points ([`Compiled`]), and from it the automaton a machine
//! reads. Each class is expanded from the pinned Unicode data into the byte ranges of its UTF-8
//! (RFC 3629), the automaton so made over bytes is determinised by the subset construction
//! (Rabin and Scott 1959) within a bound of states ([`Compiled::deterministic`]), and, where the
//! construction stops at the bound, Thompson's automaton itself is printed with its classes'
//! ranges ([`Compiled::expanded`]), which the simulation of D3 walks.
//!
//! The same reader and the same expansion of classes serve the build and a run, so the two forms
//! accept one language by construction; the tests hold them to it on every short byte sequence
//! (D7, second item).

use alloc::vec;
use alloc::vec::Vec;

use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};
use icu_properties::CodePointMapData;

use crate::automaton::{Dfa, PastBound};
use crate::nfa::{Class, Kind, Range, State, NONE};
use crate::simulate::Regexp;
use crate::subset::Nfa;
use crate::{check, compile, Error, Frame, Reason, Storage};

/// The greatest code point.
const LAST: u32 = 0x10_FFFF;

/// The surrogates, which are no Unicode scalar value and which no UTF-8 encodes.
const SURROGATES: (u32, u32) = (0xD800, 0xDFFF);

/// Which test of a text an automaton answers (docs/adr/0149, D1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Test {
    /// Whether the whole text is in the language (RFC 9535, section 2.4.6).
    Matches,
    /// Whether some part of the text is, the text around it any well-formed text (section 2.4.7).
    Search,
}

/// Why the build does not build a regular expression: [`Error`] but its storage, which the build
/// sizes from the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The text is not an I-Regexp: RFC 9485's grammar stops at the byte `offset` of the text.
    Invalid {
        /// The byte of the text where the grammar stops.
        offset: usize,
        /// What the grammar found there.
        reason: Reason,
    },
    /// The automaton has `states` states, more than `bound`.
    TooLarge {
        /// The states the automaton would have, its accepting state among them.
        states: u64,
        /// The most states it may have.
        bound: usize,
    },
}

impl Refused {
    /// The refusal `error` is, when it is one. The storage of [`Compiled::new`] is sized from the
    /// text's own measure, so none of it runs short.
    fn of(error: Error) -> Refused {
        match error {
            Error::Invalid { offset, reason } => Refused::Invalid { offset, reason },
            Error::TooLarge { states, bound } => Refused::TooLarge { states, bound },
            Error::Storage(shortage) => {
                unreachable!("the build sized the storage from the text's measure: {shortage:?}")
            }
        }
    }
}

/// What a state of a printed Thompson's automaton does, as a build prints it with the
/// constructors of [`State`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Reads `code_point` and goes on to `next`: [`State::code_point`].
    CodePoint {
        /// The code point read.
        code_point: u32,
        /// The state it goes on to.
        next: u32,
    },
    /// Reads any code point but line feed and carriage return: [`State::dot`].
    Dot {
        /// The state it goes on to.
        next: u32,
    },
    /// Reads a code point of the class at index `class`: [`State::class`].
    Class {
        /// The index of the class.
        class: u32,
        /// The state it goes on to.
        next: u32,
    },
    /// Reads nothing and goes on to both: [`State::split`].
    Split {
        /// One state it goes on to.
        first: u32,
        /// The other.
        second: u32,
    },
    /// Accepts: [`State::ACCEPT`].
    Accept,
}

/// A regular expression read and built into Thompson's automaton over code points, its storage
/// on the heap: what the build compiles a literal into.
#[derive(Clone, Debug)]
pub struct Compiled {
    states: Vec<State>,
    classes: Vec<Class>,
    ranges: Vec<Range>,
    start: u32,
    accept: u32,
}

impl Compiled {
    /// Reads `regexp` by RFC 9485's grammar and builds its automaton, refused as [`crate::check`]
    /// refuses it: a text that is not an I-Regexp, and one whose automaton has more than `bound`
    /// states (docs/adr/0149, D2, items 1 and 2).
    pub fn new(regexp: &str, bound: usize) -> Result<Compiled, Refused> {
        let mut frames = vec![Frame::VACANT; regexp.len()];
        let measure = check(regexp, bound, &mut frames).map_err(Refused::of)?;
        let count = measure.states as usize;
        let mut states = vec![State::VACANT; count];
        let mut scratch = vec![0; 5 * count];
        let mut classes = vec![Class::VACANT; measure.classes];
        let mut ranges = vec![Range::VACANT; measure.ranges];
        let (start, accept) = compile(
            regexp,
            Storage {
                states: &mut states,
                scratch: &mut scratch,
                classes: &mut classes,
                ranges: &mut ranges,
                frames: &mut frames,
            },
        )
        .map_err(Refused::of)?
        .ends();
        Ok(Compiled {
            states,
            classes,
            ranges,
            start,
            accept,
        })
    }

    /// The states of the automaton, its accepting state among them.
    pub fn states(&self) -> usize {
        self.states.len()
    }

    /// Whether `text` passes `test`, by the simulation of docs/adr/0149, D3 over this automaton.
    pub fn test(&self, test: Test, text: &[u8]) -> bool {
        simulate(
            (&self.states[..], &self.classes[..], &self.ranges[..]),
            (self.start, self.accept),
            test,
            text,
        )
    }

    /// The deterministic automaton over bytes that answers `test` (docs/adr/0149, D2, item 3):
    /// each state of Thompson's automaton a state over bytes, each code point it reads a path of
    /// the byte ranges of the code point's UTF-8, and, for `search`, any well-formed text before
    /// and after; determinised by the subset construction, stopped once its states pass `bound`.
    pub fn deterministic(&self, test: Test, bound: usize) -> Result<Dfa, PastBound> {
        let mut nfa = Nfa::new();
        for at in 0..self.states.len() {
            nfa.add(test == Test::Matches && at == self.accept as usize);
        }
        let mut expanded: Vec<Option<Sequences>> = vec![None; self.classes.len()];
        let dot = utf8_sequences(&scalar_values(&complement(&[(0x0A, 0x0A), (0x0D, 0x0D)])));
        for (at, state) in self.states.iter().enumerate() {
            let from = at as u32;
            let [next, second] = state.out;
            let one;
            let sequences: &Sequences = match state.kind {
                Kind::Split => {
                    for to in [next, second].into_iter().filter(|&to| to != NONE) {
                        nfa.empty_edge(from, to);
                    }
                    continue;
                }
                Kind::Match => continue,
                Kind::Char(code_point) => {
                    one = utf8_sequences(&scalar_values(&[(code_point, code_point)]));
                    &one
                }
                Kind::Dot => &dot,
                Kind::Class(class) => expanded[class as usize].get_or_insert_with(|| {
                    utf8_sequences(&code_points(&self.classes[class as usize], &self.ranges))
                }),
            };
            if next != NONE {
                for sequence in sequences {
                    nfa.ranges_path(from, sequence, next);
                }
            }
        }
        match test {
            Test::Matches => nfa.determinise(self.start, bound),
            Test::Search => {
                let any = utf8_sequences(&scalar_values(&[(0, LAST)]));
                let before = nfa.add(false);
                let after = nfa.add(true);
                for sequence in &any {
                    nfa.ranges_path(before, sequence, before);
                    nfa.ranges_path(after, sequence, after);
                }
                nfa.empty_edge(before, self.start);
                nfa.empty_edge(self.accept, after);
                nfa.determinise(before, bound)
            }
        }
    }

    /// The automaton with each class's code points expanded from the pinned Unicode data into
    /// ranges of its own (docs/adr/0149, D2, item 4): what the build prints where the subset
    /// construction stopped at its bound.
    pub fn expanded(&self) -> Expanded {
        let mut classes = Vec::with_capacity(self.classes.len());
        let mut ranges = Vec::new();
        for class in &self.classes {
            let first = ranges.len() as u32;
            ranges.extend(
                code_points(class, &self.ranges)
                    .into_iter()
                    .map(|(first, last)| Range::new(first, last)),
            );
            classes.push(Class::ranges(first, ranges.len() as u32 - first));
        }
        Expanded {
            states: self.states.clone(),
            classes,
            ranges,
            start: self.start,
            accept: self.accept,
        }
    }
}

/// Thompson's automaton with each class's code points expanded from the pinned Unicode data into
/// ranges of its own: the form the build prints where the subset construction stopped at its
/// bound (docs/adr/0149, D2, item 4), which a machine reads with [`crate::Thompson`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expanded {
    states: Vec<State>,
    classes: Vec<Class>,
    ranges: Vec<Range>,
    start: u32,
    accept: u32,
}

impl Expanded {
    /// The states, each as the build prints it.
    pub fn steps(&self) -> impl Iterator<Item = Step> + '_ {
        self.states.iter().map(State::step)
    }

    /// The classes, each the index of its first range and the number of its ranges:
    /// [`Class::ranges`].
    pub fn classes(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.classes.iter().map(Class::span)
    }

    /// The ranges of the classes, each its first code point and its last: [`Range::new`].
    pub fn ranges(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.ranges.iter().map(|range| (range.first, range.last))
    }

    /// The states of the automaton, its accepting state among them.
    pub fn states(&self) -> usize {
        self.states.len()
    }

    /// The state the automaton starts in.
    pub fn start(&self) -> u32 {
        self.start
    }

    /// Its accepting state.
    pub fn accept(&self) -> u32 {
        self.accept
    }

    /// Whether `text` passes `test`, by the simulation of docs/adr/0149, D3, as a machine runs it.
    pub fn test(&self, test: Test, text: &[u8]) -> bool {
        simulate(
            (&self.states[..], &self.classes[..], &self.ranges[..]),
            (self.start, self.accept),
            test,
            text,
        )
    }
}

/// The parts of an automaton: its states, its classes and their ranges.
type Parts<'a> = (&'a [State], &'a [Class], &'a [Range]);

/// The simulation of docs/adr/0149, D3 over `parts`, which start and accept in `ends`, with
/// storage on the heap.
fn simulate(parts: Parts<'_>, ends: (u32, u32), test: Test, text: &[u8]) -> bool {
    let (states, classes, ranges) = parts;
    let mut scratch = vec![0; 5 * states.len()];
    let mut regexp = Regexp::new(states, classes, ranges, ends.0, ends.1, &mut scratch);
    match test {
        Test::Matches => regexp.matches(text),
        Test::Search => regexp.search(text),
    }
}

/// The UTF-8 of a set of code points: sequences of byte ranges, each byte of a sequence read from
/// one range ([`utf8_sequences`]).
type Sequences = Vec<Vec<(u8, u8)>>;

/// The code points of `class`, as sorted ranges none of which touches the next, surrogates left
/// out (docs/adr/0149, D2, item 3; D4): the ranges its text writes and the ranges the pinned
/// General_Category data gives the values it names, the complement of them for a class that
/// begins `[^`. Only the build expands a class; a machine tests a code point against it.
fn code_points(class: &Class, ranges: &[Range]) -> Vec<(u32, u32)> {
    let (own, categories, negated) = class.parts(ranges);
    let mut held: Vec<(u32, u32)> = own.iter().map(|range| (range.first, range.last)).collect();
    if categories != GeneralCategoryGroup::empty() {
        held.extend(
            CodePointMapData::<GeneralCategory>::new()
                .iter_ranges_for_group(categories)
                .map(|range| (*range.start(), *range.end())),
        );
    }
    let held = merged(held);
    scalar_values(&if negated { complement(&held) } else { held })
}

/// `ranges` sorted, every two that overlap or touch made one.
fn merged(mut ranges: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    ranges.sort_unstable();
    let mut kept: Vec<(u32, u32)> = Vec::with_capacity(ranges.len());
    for (first, last) in ranges {
        if let Some(previous) = kept.last_mut() {
            if first <= previous.1.saturating_add(1) {
                previous.1 = previous.1.max(last);
                continue;
            }
        }
        kept.push((first, last));
    }
    kept
}

/// The code points up to U+10FFFF that none of `ranges` holds, `ranges` sorted and apart.
fn complement(ranges: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut next = 0u32;
    for &(first, last) in ranges {
        if first > next {
            out.push((next, first - 1));
        }
        next = last.saturating_add(1);
    }
    if next <= LAST {
        out.push((next, LAST));
    }
    out
}

/// The Unicode scalar values of `ranges`: every code point up to U+10FFFF but the surrogates.
fn scalar_values(ranges: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let (low, high) = SURROGATES;
    let mut out = Vec::new();
    for &(first, last) in ranges {
        let last = last.min(LAST);
        if first > last {
            continue;
        }
        if last < low || first > high {
            out.push((first, last));
            continue;
        }
        if first < low {
            out.push((first, low - 1));
        }
        if last > high {
            out.push((high + 1, last));
        }
    }
    out
}

/// The UTF-8 of the code points of `ranges`, none a surrogate (RFC 3629, section 4), as
/// sequences of byte ranges, the bytes of each position one range: Thompson's construction over
/// UTF-8 as RE2 and Go's `regexp/syntax` write it. A range is split where its code points'
/// encodings differ in length, then where they differ in a leading byte while the bytes after it
/// do not each cover their whole range, until the code points of each part are every sequence of
/// the bytes between the encodings of its first and its last.
fn utf8_sequences(ranges: &[(u32, u32)]) -> Sequences {
    let mut out = Vec::new();
    let mut pending: Vec<(u32, u32)> = ranges.iter().rev().copied().collect();
    'next: while let Some((first, last)) = pending.pop() {
        if first > last {
            continue;
        }
        for most in [0x7F, 0x7FF, 0xFFFF] {
            if first <= most && most < last {
                pending.push((most + 1, last));
                pending.push((first, most));
                continue 'next;
            }
        }
        if last <= 0x7F {
            out.push(vec![(first as u8, last as u8)]);
            continue;
        }
        for shift in [6u32, 12, 18] {
            let tail = (1u32 << shift) - 1;
            if first & !tail != last & !tail {
                if first & tail != 0 {
                    pending.push(((first | tail) + 1, last));
                    pending.push((first, first | tail));
                    continue 'next;
                }
                if last & tail != tail {
                    pending.push((last & !tail, last));
                    pending.push((first, (last & !tail) - 1));
                    continue 'next;
                }
            }
        }
        let (low, width) = encode(first);
        let (high, _) = encode(last);
        out.push((0..width).map(|at| (low[at], high[at])).collect());
    }
    out
}

/// The UTF-8 of the scalar value `code_point`, and the bytes it takes.
fn encode(code_point: u32) -> ([u8; 4], usize) {
    let tail = |shift: u32| 0x80 | ((code_point >> shift) & 0x3F) as u8;
    match code_point {
        0..=0x7F => ([code_point as u8, 0, 0, 0], 1),
        0x80..=0x7FF => ([0xC0 | (code_point >> 6) as u8, tail(0), 0, 0], 2),
        0x800..=0xFFFF => ([0xE0 | (code_point >> 12) as u8, tail(6), tail(0), 0], 3),
        _ => (
            [0xF0 | (code_point >> 18) as u8, tail(12), tail(6), tail(0)],
            4,
        ),
    }
}
