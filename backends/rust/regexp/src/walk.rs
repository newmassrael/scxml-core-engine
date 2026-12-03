// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The walks a scanner reads tokens with, over a deterministic automaton of bytes in its printed
//! form (docs/adr/0149, D2, item 4; docs/adr/0163, D2): a class for each of the 256 bytes, a
//! table of states by classes, the accepting states, and the one state from which nothing is
//! accepted, if the automaton has it.
//!
//! A token is read by the longest match (Aho, Lam, Sethi and Ullman, chapter 3; the rule of
//! Lesk's `lex`): the walk reads on past the last accepting state it met until the dead state or
//! the end of the text, and answers the longest prefix it accepted, with the accepting state it
//! ended in, which tells which token it is.
//!
//! Read token after token, that walk can take time quadratic in the text where a token can be
//! read far past its end before the attempt fails: tokens `a` and `a*b` over a run of `a`s
//! read the whole run for each `a`. Reps's tabulation ("'Maximal-munch' tokenization in linear
//! time", TOPLAS 1998) keeps it linear for every automaton. A configuration is a position of the
//! text and the state the walk is in there; the walk from it is fixed by the text, so once a walk
//! has found that a configuration leads to no accepting state, every later walk that meets it can
//! stop. A bit for each configuration records those found, in storage the caller lends, `n * |Q|`
//! bits for a text of `n` bytes and an automaton of `|Q|` states. Each configuration is recorded
//! at most once and a walk never reads through a recorded one, so the reads past the ends of all
//! the tokens of a text take at most twice `n * |Q|` steps and one more for each token, the second
//! pass being the one that records.
//!
//! Neither walk allocates or recurses.

use crate::simulate::Meter;
use crate::Shortage;

/// The number of a state in a printed table, of the narrowest unsigned type that numbers the
/// automaton's states (docs/adr/0067).
pub trait StateId: Copy + Eq + core::fmt::Debug {
    /// The state as an index of the table's rows.
    fn index(self) -> usize;

    /// Whether the parts of a table whose states this type numbers agree, and the width of its
    /// rows: the one check of [`Table::new`] and of the `printed` constructor of a table of each
    /// width.
    fn table_parts(
        classes: &[u8; 256],
        next: &[Self],
        accepting: &[bool],
        start: Self,
        dead: Option<Self>,
    ) -> Result<usize, Malformed>;
}

/// The check of a table's parts, and its `printed` constructor, for each type that numbers
/// states. A `const fn` cannot call a trait's method, so the check is written once here and
/// stamped for each type, and [`Table::new`] reaches it through [`StateId::table_parts`].
macro_rules! state_id {
    ($($id:ty),*) => {$(
        impl StateId for $id {
            fn index(self) -> usize {
                self as usize
            }

            fn table_parts(
                classes: &[u8; 256],
                next: &[Self],
                accepting: &[bool],
                start: Self,
                dead: Option<Self>,
            ) -> Result<usize, Malformed> {
                Table::<$id>::parts_agree(classes, next, accepting, start, dead)
            }
        }

        impl<'t> Table<'t, $id> {
            /// The width of the rows of a table of these parts, refused as [`Table::new`]
            /// refuses them.
            const fn parts_agree(
                classes: &[u8; 256],
                next: &[$id],
                accepting: &[bool],
                start: $id,
                dead: Option<$id>,
            ) -> Result<usize, Malformed> {
                let states = accepting.len();
                if states == 0 {
                    return Err(Malformed::Shape);
                }
                let width = next.len() / states;
                if width == 0 || width > 256 || width * states != next.len() {
                    return Err(Malformed::Shape);
                }
                let mut byte = 0;
                while byte < 256 {
                    if classes[byte] as usize >= width {
                        return Err(Malformed::Class { byte: byte as u8 });
                    }
                    byte += 1;
                }
                let mut at = 0;
                while at < next.len() {
                    if next[at] as usize >= states {
                        return Err(Malformed::Target { state: at / width });
                    }
                    at += 1;
                }
                if start as usize >= states {
                    return Err(Malformed::Start);
                }
                if let Some(dead) = dead {
                    let row = dead as usize;
                    if row >= states || accepting[row] {
                        return Err(Malformed::Dead);
                    }
                    let mut class = 0;
                    while class < width {
                        if next[row * width + class] != dead {
                            return Err(Malformed::Dead);
                        }
                        class += 1;
                    }
                }
                Ok(width)
            }

            /// The table a build printed (docs/adr/0149, D2, item 4), as [`Table::new`] makes
            /// one: a `const fn`, which a unit calls in a constant, so a table whose parts
            /// disagree does not compile.
            pub const fn printed(
                classes: &'t [u8; 256],
                next: &'t [$id],
                accepting: &'t [bool],
                start: $id,
                dead: Option<$id>,
            ) -> Result<Self, Malformed> {
                match Self::parts_agree(classes, next, accepting, start, dead) {
                    Ok(width) => Ok(Table {
                        classes,
                        next,
                        accepting,
                        width,
                        start,
                        dead,
                    }),
                    Err(malformed) => Err(malformed),
                }
            }
        }
    )*};
}

state_id!(u8, u16, u32);

/// Why the parts given for an automaton or a transducer make none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Malformed {
    /// The lengths disagree: no state, rows that are not one transition for each class or each
    /// byte, more than 256 classes, or a range of bytes whose first is past its last.
    Shape,
    /// The class of `byte` is past the classes of the table.
    Class {
        /// The byte whose class is no class.
        byte: u8,
    },
    /// A transition of `state`, or a part a rule names, refers to nothing there is.
    Target {
        /// The state, or the rule, whose transition or part refers to nothing.
        state: usize,
    },
    /// The start state is no state.
    Start,
    /// The state given as the dead one accepts, or leaves itself on some byte.
    Dead,
}

/// What a walk read as a token: the end of the longest prefix the automaton accepts, and the
/// accepting state the walk was in there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Munch<S> {
    /// The byte of the text just past the token.
    pub end: usize,
    /// The accepting state the token ends in.
    pub state: S,
}

/// A deterministic automaton over bytes in its printed form, borrowed: the walk of a table the
/// build prints (docs/adr/0149, D2, item 4).
///
/// The state given as dead is the one from which no accepting state can be reached; the walks
/// stop when they enter it. Every other state is one from which an accepting state can be
/// reached, as in a table the build prints: a table that holds another dead state is read alike,
/// only further.
#[derive(Clone, Copy, Debug)]
pub struct Table<'t, S> {
    classes: &'t [u8; 256],
    next: &'t [S],
    accepting: &'t [bool],
    width: usize,
    start: S,
    dead: Option<S>,
}

impl<'t, S: StateId> Table<'t, S> {
    /// The table whose byte `b` is of class `classes[b]`, whose state `s` goes on a byte of class
    /// `c` to `next[s * classes + c]` and accepts when `accepting[s]`, which starts in `start`,
    /// and whose dead state is `dead`. Refused when the parts disagree.
    pub fn new(
        classes: &'t [u8; 256],
        next: &'t [S],
        accepting: &'t [bool],
        start: S,
        dead: Option<S>,
    ) -> Result<Self, Malformed> {
        let width = S::table_parts(classes, next, accepting, start, dead)?;
        Ok(Table {
            classes,
            next,
            accepting,
            width,
            start,
            dead,
        })
    }

    /// A table the build made whole, its parts known to agree.
    #[cfg(feature = "build")]
    pub(crate) fn from_parts(
        classes: &'t [u8; 256],
        next: &'t [S],
        accepting: &'t [bool],
        start: S,
        dead: Option<S>,
    ) -> Self {
        Table {
            classes,
            next,
            accepting,
            width: next.len() / accepting.len(),
            start,
            dead,
        }
    }

    /// The states of the automaton, the dead one among them.
    pub fn states(&self) -> usize {
        self.accepting.len()
    }

    /// The state a walk starts in.
    pub fn start(&self) -> S {
        self.start
    }

    /// The state from which nothing is accepted, if the automaton has one.
    pub fn dead(&self) -> Option<S> {
        self.dead
    }

    /// Whether `state` accepts.
    pub fn accepts(&self, state: S) -> bool {
        self.accepting[state.index()]
    }

    /// The state `state` goes to on `byte`: one read of the table.
    pub fn step(&self, state: S, byte: u8) -> S {
        let class = usize::from(self.classes[usize::from(byte)]);
        self.next[state.index() * self.width + class]
    }

    /// Whether the automaton accepts the whole of `text`: one read of the table for each byte and
    /// one step on `meter` for each, whatever the text (docs/adr/0149, D2, item 4; D7). The table
    /// of a search accepts a text some part of which is in the language (D1), so this one walk
    /// answers both tests.
    pub fn matches(&self, text: &[u8], meter: &mut impl Meter) -> bool {
        let mut state = self.start;
        for &byte in text {
            state = self.step(state, byte);
            meter.step();
        }
        self.accepts(state)
    }

    /// The longest prefix of `text[from..]` the automaton accepts, read by walking on until the
    /// dead state or the end of the text; `None` when no prefix is accepted, the empty one
    /// included, or `from` is past the text. One step on `meter` for each byte read.
    pub fn longest_match(
        &self,
        text: &[u8],
        from: usize,
        meter: &mut impl Meter,
    ) -> Option<Munch<S>> {
        let rest = text.get(from..)?;
        let mut state = self.start;
        let mut last = self.accepts(state).then_some(Munch { end: from, state });
        for (read, &byte) in rest.iter().enumerate() {
            state = self.step(state, byte);
            meter.step();
            if Some(state) == self.dead {
                break;
            }
            if self.accepts(state) {
                last = Some(Munch {
                    end: from + read + 1,
                    state,
                });
            }
        }
        last
    }
}

/// The bits of Reps's table for a text of `len` bytes and an automaton of `states` states: one
/// for each pair of a position and a state. The storage a [`Tabulation`] takes is that many bits,
/// in bytes rounded up.
pub const fn failure_bits(len: usize, states: usize) -> usize {
    len.saturating_mul(states)
}

/// The longest-match walk of one table over one text, with Reps's table of the configurations
/// already known to accept nothing more (Reps 1998), so that reading a whole text token by token
/// takes time linear in the text for every automaton.
#[derive(Debug)]
pub struct Tabulation<'a, 'w, S> {
    table: Table<'a, S>,
    text: &'a [u8],
    failed: &'w mut [u8],
}

impl<'a, 'w, S: StateId> Tabulation<'a, 'w, S> {
    /// The walk of `table` over `text`, recording in `storage`, which holds at least
    /// [`failure_bits`] bits and is cleared here.
    pub fn new(
        table: Table<'a, S>,
        text: &'a [u8],
        storage: &'w mut [u8],
    ) -> Result<Self, Shortage> {
        let mut walk = Self::resume(table, text, storage)?;
        walk.failed.fill(0);
        Ok(walk)
    }

    /// The walk of `table` over `text` taken up again over the bits an earlier walk of the same
    /// table over the same text recorded in `storage`, which is not cleared: what a reader that
    /// reads one text with several tables, each at its own tokens, keeps each table's table of
    /// failures in from one token to the next (docs/adr/0163, D2 item 4). A configuration recorded
    /// accepts nothing more whichever walk recorded it, so the walks of one table read as one walk
    /// and their steps stay within its bound. Storage that holds the bits of another table or
    /// another text stops a walk where it would not stop; it is the caller's to clear it first.
    pub fn resume(
        table: Table<'a, S>,
        text: &'a [u8],
        storage: &'w mut [u8],
    ) -> Result<Self, Shortage> {
        let bytes = failure_bits(text.len(), table.states()).div_ceil(8);
        let failed = storage.get_mut(..bytes).ok_or(Shortage::Failures)?;
        Ok(Tabulation {
            table,
            text,
            failed,
        })
    }

    fn bit(&self, at: usize, state: S) -> (usize, u8) {
        let bit = at * self.table.states() + state.index();
        (bit / 8, 1 << (bit % 8))
    }

    fn has_failed(&self, at: usize, state: S) -> bool {
        let (byte, mask) = self.bit(at, state);
        self.failed[byte] & mask != 0
    }

    fn fail(&mut self, at: usize, state: S) {
        let (byte, mask) = self.bit(at, state);
        self.failed[byte] |= mask;
    }

    /// The longest prefix of the text from `from` the automaton accepts, as
    /// [`Table::longest_match`] answers it, stopping as well at a configuration recorded as
    /// accepting nothing more, and recording each configuration this walk found to accept
    /// nothing more. One step on `meter` for each byte read, by the walk and by the pass that
    /// records.
    pub fn longest_match(&mut self, from: usize, meter: &mut impl Meter) -> Option<Munch<S>> {
        let (table, text) = (self.table, self.text);
        if from > text.len() {
            return None;
        }
        let mut state = table.start;
        let mut last = table.accepts(state).then_some(Munch { end: from, state });
        let mut at = from;
        while at < text.len() && !self.has_failed(at, state) {
            state = table.step(state, text[at]);
            at += 1;
            meter.step();
            if Some(state) == table.dead {
                break;
            }
            if table.accepts(state) {
                last = Some(Munch { end: at, state });
            }
        }
        // Every configuration after the last accepting one, before the one the walk stopped at,
        // leads to no accepting state on this text: the walk went on from it without accepting
        // and stopped at the end, at the dead state, or at a configuration already recorded. With
        // no accepting one, the first configuration is such a one too.
        let stop = at;
        let (mut at, mut state) = match last {
            Some(munch) => (munch.end, munch.state),
            None => (from, table.start),
        };
        if last.is_none() && at < stop {
            self.fail(at, state);
        }
        while at + 1 < stop {
            state = table.step(state, text[at]);
            at += 1;
            meter.step();
            self.fail(at, state);
        }
        last
    }
}
