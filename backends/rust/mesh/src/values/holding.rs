// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a client holds of the values it subscribes to (docs/adr/0152, D3, D6 and D7): each
//! subscription's number, the value and the session it names, the cursor the client holds of it,
//! and the rows of the value at that cursor. The client core of the HTTPS binding keeps one, names
//! every subscription and its cursor in each request ([`Holding::subscribes`]), and takes what a
//! response owes by one rule each ([`Holding::take`]), since two exchanges are in flight and the
//! network repeats, delays and reorders:
//!
//! * **A unit** (`valueChange`) is taken only when each value it moves is held at the version it
//!   moves it from, at or below the version it brings it to ([`takes_move`]); otherwise it is
//!   dropped whole, and the cursors named next are owed it again. A value whose pages are all in
//!   holds its first page's version.
//! * **A page** (`valueReset`) is taken only when it continues the cursor held now
//!   ([`continues`]): a first page when that cursor is the one its request named, a later page
//!   when its generation, its first page's version and the start of its key range are the
//!   cursor's. Anything else is dropped.
//! * **A value in a reset is presented to nothing** until the unit that carries its last page is
//!   taken; a unit presents each value it changes, whole, once.
//! * **An end** (`valueEnd`) the client asked for ends its subscription silently; one it did not
//!   ask for is told, with its reason.
//!
//! A step of it is one change of plain data: what a response moves, its values and their cursors
//! together, is taken whole or not at all.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::values::wire::{Asked, Change, Cursor, End, Reset, Subscribe, Value, ValueEndReason};

/// One subscription the client holds.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Held {
    number: u64,
    value: String,
    /// The key of the session the value is of, as the subscribe names it; `None` where the
    /// publisher reads none from the subscriber.
    session_key: Option<String>,
    cursor: Cursor,
    /// The rows of the value at the cursor: whole under [`Cursor::Whole`], the pages read so far
    /// under [`Cursor::Reading`].
    rows: BTreeMap<Vec<u8>, Vec<u8>>,
    /// The rows are those of a reset whose pages are all in, presented to nothing until a unit
    /// moves them.
    pending: bool,
    /// The client asked to end it: each request names its number alone until the end arrives.
    ending: bool,
}

/// What a response moved that the machine is told (docs/adr/0152, D6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taken {
    /// The value `value` of the session `session_key` changed: its rows, whole, in key order.
    Changed {
        value: String,
        session_key: Option<String>,
        rows: Vec<(Vec<u8>, Vec<u8>)>,
    },
    /// The subscription to `value` of the session `session_key` ended for `reason`, which the
    /// client did not ask.
    Ended {
        value: String,
        session_key: Option<String>,
        reason: ValueEndReason,
    },
}

/// D7: whether a unit's move of a value from the version `from` to the version `to` is taken
/// by a client that holds the value whole at `held` (`None`: not whole).
pub fn takes_move(held: Option<u64>, from: u64, to: u64) -> bool {
    held == Some(from) && from <= to
}

/// D7: whether the page `page` continues `held`, the cursor the client holds now, of a
/// subscription whose cursor its request named as `named` (`None`: the request named none).
pub fn continues(held: &Cursor, named: Option<&Cursor>, page: &Reset) -> bool {
    match &page.after {
        None => named == Some(held),
        Some(after) => matches!(
            held,
            Cursor::Reading { generation, first, after: at }
                if *generation == page.generation && *first == page.first && at == after
        ),
    }
}

/// The subscriptions a client holds, numbered in rising order from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holding {
    held: Vec<Held>,
    next: u64,
}

impl Default for Holding {
    fn default() -> Self {
        Self::new()
    }
}

impl Holding {
    /// A client that holds no subscription.
    pub fn new() -> Self {
        Holding {
            held: Vec::new(),
            next: 1,
        }
    }

    /// Whether the client holds no subscription and ends none.
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// Subscribe to `value` of the session `session_key`: a new number, holding nothing of it.
    /// Answers whether it is new; a subscription the client holds already is not made again.
    pub fn subscribe(&mut self, value: &str, session_key: Option<&str>) -> bool {
        if self.live(value, session_key).is_some() {
            return false;
        }
        self.held.push(Held {
            number: self.next,
            value: value.into(),
            session_key: session_key.map(Into::into),
            cursor: Cursor::Nothing,
            rows: BTreeMap::new(),
            pending: false,
            ending: false,
        });
        self.next = self.next.saturating_add(1);
        true
    }

    /// End the subscription to `value` of the session `session_key`: its number is named alone
    /// until the server ends it. Answers whether the client held it.
    pub fn unsubscribe(&mut self, value: &str, session_key: Option<&str>) -> bool {
        match self.live(value, session_key) {
            Some(index) => {
                self.held[index].ending = true;
                true
            }
            None => false,
        }
    }

    fn live(&self, value: &str, session_key: Option<&str>) -> Option<usize> {
        self.held.iter().position(|held| {
            !held.ending && held.value == value && held.session_key.as_deref() == session_key
        })
    }

    fn index_of(&self, number: u64) -> Option<usize> {
        self.held.iter().position(|held| held.number == number)
    }

    /// What a request names (D3): each subscription with the cursor the client holds of it, and
    /// the number alone of each it ends.
    pub fn subscribes(&self) -> Vec<Subscribe> {
        self.held
            .iter()
            .map(|held| Subscribe {
                number: held.number,
                asked: (!held.ending).then(|| Asked {
                    value: held.value.clone(),
                    session_key: held.session_key.clone(),
                    cursor: held.cursor.clone(),
                }),
            })
            .collect()
    }

    /// The cursors a request names, by number: what a response to it is read against.
    pub fn named(&self) -> Vec<(u64, Cursor)> {
        self.held
            .iter()
            .filter(|held| !held.ending)
            .map(|held| (held.number, held.cursor.clone()))
            .collect()
    }

    /// Take `values`, what a response to a request that named `named` carried, in its order, by
    /// the rules of D7: what the machine is told of it.
    pub fn take(&mut self, named: &[(u64, Cursor)], values: Vec<Value>) -> Vec<Taken> {
        let mut taken = Vec::new();
        for value in values {
            match value {
                Value::Reset(page) => self.take_page(named, page),
                Value::Change(unit) => self.take_unit(unit, &mut taken),
                Value::End(end) => self.take_end(end, &mut taken),
                // A client is sent no subscribe.
                Value::Subscribe(_) => {}
            }
        }
        taken
    }

    fn take_page(&mut self, named: &[(u64, Cursor)], page: Reset) {
        let Some(index) = self.index_of(page.number) else {
            return;
        };
        let held = &mut self.held[index];
        let asked = named
            .iter()
            .find(|(number, _)| *number == page.number)
            .map(|(_, cursor)| cursor);
        if held.ending || !continues(&held.cursor, asked, &page) {
            return;
        }
        if page.after.is_none() {
            held.rows.clear();
        }
        held.rows
            .extend(page.rows.into_iter().map(|row| (row.key, row.bytes)));
        held.pending = false;
        held.cursor = match (page.last, page.through) {
            (true, _) => {
                held.pending = true;
                Cursor::Whole {
                    generation: page.generation,
                    version: page.first,
                }
            }
            (false, Some(through)) => Cursor::Reading {
                generation: page.generation,
                first: page.first,
                after: through,
            },
            // A page of no row that is not the last moves nothing on; the next is asked from
            // where this one started.
            (false, None) => Cursor::Reading {
                generation: page.generation,
                first: page.first,
                after: page.after.unwrap_or_default(),
            },
        };
    }

    fn take_unit(&mut self, unit: Change, taken: &mut Vec<Taken>) {
        let mut moved = Vec::with_capacity(unit.moves.len());
        for change in &unit.moves {
            let whole = self.index_of(change.number).and_then(|index| {
                let held = &self.held[index];
                match held.cursor {
                    Cursor::Whole { version, .. } if !held.ending => Some((index, version)),
                    _ => None,
                }
            });
            match whole {
                Some((index, version)) if takes_move(Some(version), change.from, unit.version) => {
                    moved.push(index);
                }
                // One move the client cannot take drops the unit whole.
                _ => return,
            }
        }
        for (index, change) in moved.into_iter().zip(unit.moves) {
            let held = &mut self.held[index];
            let changed = held.pending || !change.rows.is_empty() || !change.removed.is_empty();
            for row in change.rows {
                held.rows.insert(row.key, row.bytes);
            }
            for key in change.removed {
                held.rows.remove(&key);
            }
            if let Cursor::Whole { version, .. } = &mut held.cursor {
                *version = unit.version;
            }
            held.pending = false;
            if changed {
                taken.push(Taken::Changed {
                    value: held.value.clone(),
                    session_key: held.session_key.clone(),
                    rows: held
                        .rows
                        .iter()
                        .map(|(key, bytes)| (key.clone(), bytes.clone()))
                        .collect(),
                });
            }
        }
    }

    fn take_end(&mut self, end: End, taken: &mut Vec<Taken>) {
        let Some(index) = self.index_of(end.number) else {
            return;
        };
        let held = self.held.remove(index);
        if !held.ending {
            taken.push(Taken::Ended {
                value: held.value,
                session_key: held.session_key,
                reason: end.reason,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::wire::{Move, Row};
    use alloc::vec;

    const G: [u8; 16] = [7; 16];

    fn row(key: &[u8], bytes: &[u8]) -> Row {
        Row {
            key: key.to_vec(),
            bytes: bytes.to_vec(),
        }
    }

    fn page(after: Option<&[u8]>, first: u64, rows: Vec<Row>, last: bool) -> Value {
        Value::Reset(Reset {
            number: 1,
            generation: G,
            version: first,
            first,
            after: after.map(<[u8]>::to_vec),
            through: rows.last().map(|row| row.key.clone()),
            rows,
            last,
        })
    }

    fn unit(version: u64, from: u64, rows: Vec<Row>, removed: Vec<Vec<u8>>) -> Value {
        Value::Change(Change {
            version,
            moves: vec![Move {
                number: 1,
                from,
                rows,
                removed,
            }],
        })
    }

    fn changed(rows: &[(&[u8], &[u8])]) -> Taken {
        Taken::Changed {
            value: "board".into(),
            session_key: None,
            rows: rows
                .iter()
                .map(|(key, bytes)| (key.to_vec(), bytes.to_vec()))
                .collect(),
        }
    }

    /// A reset read in two pages is presented to nothing until the unit that carries its last
    /// page, which presents it whole with the changes since its first page; then the cursor is
    /// the value whole at the unit's version. Red if the last page presents the value before its
    /// unit, or the unit's changes are not applied over the pages.
    #[test]
    fn a_reset_is_presented_once_its_unit_is_taken() {
        let mut holding = Holding::new();
        assert!(holding.subscribe("board", None));
        assert!(!holding.subscribe("board", None), "subscribed twice");
        let named = holding.named();
        assert!(holding
            .take(&named, vec![page(None, 5, vec![row(b"a", b"1")], false)])
            .is_empty());
        let named = holding.named();
        assert_eq!(
            named,
            vec![(
                1,
                Cursor::Reading {
                    generation: G,
                    first: 5,
                    after: b"a".to_vec()
                }
            )]
        );
        assert_eq!(
            holding.take(
                &named,
                vec![
                    page(Some(&b"a"[..]), 5, vec![row(b"b", b"1")], true),
                    unit(7, 5, vec![row(b"a", b"2")], vec![b"c".to_vec()]),
                ]
            ),
            vec![changed(&[(b"a", b"2"), (b"b", b"1")])]
        );
        assert_eq!(
            holding.named(),
            vec![(
                1,
                Cursor::Whole {
                    generation: G,
                    version: 7
                }
            )]
        );
    }

    /// A unit is taken only from the version held and to one at or above it: a repeat, one from
    /// an older version, and one past a gap are dropped, and one that changes nothing presents
    /// nothing. Red if `takes_move` takes a unit whose `from` is not the version held.
    #[test]
    fn a_unit_is_taken_only_from_the_version_held() {
        let mut holding = Holding::new();
        holding.subscribe("board", None);
        let named = holding.named();
        holding.take(&named, vec![page(None, 5, vec![row(b"a", b"1")], true)]);
        let named = holding.named();
        assert_eq!(
            holding.take(&named, vec![unit(5, 5, Vec::new(), Vec::new())]),
            vec![changed(&[(b"a", b"1")])],
            "a reset completed at its own version is presented by its unit"
        );
        assert!(holding
            .take(&named, vec![unit(9, 7, vec![row(b"a", b"3")], Vec::new())])
            .is_empty());
        assert_eq!(
            holding.take(&named, vec![unit(8, 5, vec![row(b"a", b"2")], Vec::new())]),
            vec![changed(&[(b"a", b"2")])]
        );
        assert!(
            holding
                .take(&named, vec![unit(8, 5, vec![row(b"a", b"2")], Vec::new())])
                .is_empty(),
            "a repeat was taken again"
        );
        assert!(holding
            .take(&named, vec![unit(9, 8, Vec::new(), Vec::new())])
            .is_empty());
        assert_eq!(
            holding.named(),
            vec![(
                1,
                Cursor::Whole {
                    generation: G,
                    version: 9
                }
            )]
        );
        assert!(!takes_move(Some(8), 7, 9));
        assert!(!takes_move(Some(9), 9, 8));
        assert!(!takes_move(None, 0, 1));
    }

    /// A first page is taken only by the cursor its request named, and a later page only when it
    /// continues the reset held. Red if `continues` takes a page of another reset, or a first
    /// page answering a request whose cursor the client has left.
    #[test]
    fn a_page_is_taken_only_when_it_continues_the_cursor_held() {
        let mut holding = Holding::new();
        holding.subscribe("board", None);
        let before = holding.named();
        holding.take(&before, vec![page(None, 5, vec![row(b"a", b"1")], false)]);
        // A first page answering the request named before the reset began is of another read.
        holding.take(&before, vec![page(None, 6, vec![row(b"z", b"1")], false)]);
        let named = holding.named();
        assert_eq!(
            named,
            vec![(
                1,
                Cursor::Reading {
                    generation: G,
                    first: 5,
                    after: b"a".to_vec()
                }
            )]
        );
        // A page of another first version, or not starting where the cursor is, is dropped.
        holding.take(
            &named,
            vec![page(Some(&b"a"[..]), 6, vec![row(b"b", b"1")], false)],
        );
        holding.take(
            &named,
            vec![page(Some(&b"b"[..]), 5, vec![row(b"c", b"1")], false)],
        );
        assert_eq!(holding.named(), named);
    }

    /// An end the client asked for is silent and the number is named alone until it arrives; one
    /// it did not ask for is told with its reason. Red if an asked end is told to the machine, or
    /// an unasked one is not.
    #[test]
    fn an_end_the_client_did_not_ask_for_is_told() {
        let mut holding = Holding::new();
        holding.subscribe("board", None);
        holding.subscribe("tasks", Some("r1"));
        assert!(holding.unsubscribe("board", None));
        assert!(!holding.unsubscribe("board", None));
        assert_eq!(
            holding.subscribes(),
            vec![
                Subscribe {
                    number: 1,
                    asked: None
                },
                Subscribe {
                    number: 2,
                    asked: Some(Asked {
                        value: "tasks".into(),
                        session_key: Some("r1".into()),
                        cursor: Cursor::Nothing,
                    }),
                },
            ]
        );
        let taken = holding.take(
            &[],
            vec![
                Value::End(End {
                    number: 1,
                    reason: ValueEndReason::EndedByClient,
                }),
                Value::End(End {
                    number: 2,
                    reason: ValueEndReason::NotInAudience,
                }),
            ],
        );
        assert_eq!(
            taken,
            vec![Taken::Ended {
                value: "tasks".into(),
                session_key: Some("r1".into()),
                reason: ValueEndReason::NotInAudience,
            }]
        );
        assert!(holding.is_empty());
        assert!(holding.subscribe("board", None));
        assert_eq!(holding.named()[0].0, 3, "a number was made again");
    }
}
