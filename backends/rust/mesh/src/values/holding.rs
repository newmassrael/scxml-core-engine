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
//!
//! **What a client holds is kept as a follower keeps its position** (D7): with what the machine
//! was told of it, in one stored write. The client tells its host the whole of what it holds
//! after each step that moved it (`LinkEvent::ValuesHeld`), the endpoint keeps the last one in
//! its section of the machine's checkpoint, and a client started again from a restore is given it
//! ([`Holding::to_value`], [`Holding::from_value`]), so it names the cursors it held and is owed
//! the change since them, not a reset. The browser shell keeps it in IndexedDB under the
//! incarnation ([`Holding::saved`], [`Holding::restored`]).

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use sce_rust_runtime::json::{self, Value as Json};

use crate::values::taking::takes_page;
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
/// by a client that holds the value whole at `held` (`None`: not whole). Proved by Verus, as
/// the rule [`continues`] takes a page by is (the module `taking`).
pub use crate::values::taking::takes_move;

/// D7: whether the page `page` continues `held`, the cursor the client holds now, of a
/// subscription whose cursor its request named as `named` (`None`: the request named none):
/// the rule of `taking::takes_page` over what of the page and the cursors is the same.
pub fn continues(held: &Cursor, named: Option<&Cursor>, page: &Reset) -> bool {
    let continues_read = matches!(
        held,
        Cursor::Reading { generation, first, after }
            if *generation == page.generation
                && *first == page.first
                && page.after.as_ref() == Some(after)
    );
    takes_page(page.after.is_none(), named == Some(held), continues_read)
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

    /// The value of each subscription the client holds and has not asked to end, in the order they
    /// were made.
    pub fn standing(&self) -> impl Iterator<Item = &str> + '_ {
        self.held
            .iter()
            .filter(|held| !held.ending)
            .map(|held| held.value.as_str())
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

    /// What the client holds, as the JSON a checkpoint keeps it in (D7): every 64-bit number the
    /// text of its digits and every key, row and generation the lowercase hexadecimal of its
    /// bytes, as the rest of the checkpoint writes them (`schemas/sce-mesh-checkpoint.v1.schema.json`,
    /// `values`).
    pub fn to_value(&self) -> Json {
        let held = self
            .held
            .iter()
            .map(|held| {
                Json::Object(alloc::vec![
                    ("number".to_string(), count(held.number)),
                    ("value".to_string(), Json::Text(held.value.clone())),
                    (
                        "session".to_string(),
                        held.session_key.clone().map_or(Json::Null, Json::Text),
                    ),
                    ("cursor".to_string(), cursor_value(&held.cursor)),
                    (
                        "rows".to_string(),
                        Json::Array(
                            held.rows
                                .iter()
                                .map(|(key, bytes)| {
                                    Json::Object(alloc::vec![
                                        ("key".to_string(), hex(key)),
                                        ("bytes".to_string(), hex(bytes)),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                    ("pending".to_string(), Json::Bool(held.pending)),
                    ("ending".to_string(), Json::Bool(held.ending)),
                ])
            })
            .collect();
        Json::Object(alloc::vec![
            ("next".to_string(), count(self.next)),
            ("held".to_string(), Json::Array(held)),
        ])
    }

    /// What [`Self::to_value`] wrote, or why `value` is no holding: a member missing or of
    /// another kind, a number at or above `next` or named twice, a cursor of no form of D3.
    pub fn from_value(value: &Json) -> Result<Holding, String> {
        let next = as_count(member(value, "next")?, "next")?;
        let mut held: Vec<Held> = Vec::new();
        for (index, item) in as_items(member(value, "held")?, "held")?.iter().enumerate() {
            let at = |name: &str| alloc::format!("held[{index}].{name}");
            let number = as_count(member(item, "number")?, &at("number"))?;
            if number >= next || held.iter().any(|other| other.number == number) {
                return Err(alloc::format!(
                    "{} is a number at or above next, or one named twice",
                    at("number")
                ));
            }
            let mut rows = BTreeMap::new();
            for row in as_items(member(item, "rows")?, &at("rows"))? {
                rows.insert(
                    as_bytes(member(row, "key")?, &at("rows"))?,
                    as_bytes(member(row, "bytes")?, &at("rows"))?,
                );
            }
            held.push(Held {
                number,
                value: as_text(member(item, "value")?, &at("value"))?.to_string(),
                session_key: match member(item, "session")? {
                    Json::Null => None,
                    other => Some(as_text(other, &at("session"))?.to_string()),
                },
                cursor: cursor_from(member(item, "cursor")?, &at("cursor"))?,
                rows,
                pending: as_flag(member(item, "pending")?, &at("pending"))?,
                ending: as_flag(member(item, "ending")?, &at("ending"))?,
            });
        }
        Ok(Holding { held, next })
    }

    /// [`Self::to_value`] as JSON text: what the browser shell keeps under the incarnation.
    pub fn saved(&self) -> String {
        json::write(&self.to_value())
    }

    /// What [`Self::saved`] wrote, or why `text` is no holding.
    pub fn restored(text: &str) -> Result<Holding, String> {
        let value = json::parse(text).map_err(|error| alloc::format!("the text is {error}"))?;
        Self::from_value(&value)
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

/// A 64-bit number as the text of its digits.
fn count(number: u64) -> Json {
    Json::Text(number.to_string())
}

/// Bytes as their lowercase hexadecimal.
fn hex(bytes: &[u8]) -> Json {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    Json::Text(text)
}

fn cursor_value(cursor: &Cursor) -> Json {
    match cursor {
        Cursor::Nothing => Json::Null,
        Cursor::Whole {
            generation,
            version,
        } => Json::Object(alloc::vec![
            ("generation".to_string(), hex(generation)),
            ("version".to_string(), count(*version)),
        ]),
        Cursor::Reading {
            generation,
            first,
            after,
        } => Json::Object(alloc::vec![
            ("generation".to_string(), hex(generation)),
            ("first".to_string(), count(*first)),
            ("after".to_string(), hex(after)),
        ]),
    }
}

fn cursor_from(value: &Json, at: &str) -> Result<Cursor, String> {
    if *value == Json::Null {
        return Ok(Cursor::Nothing);
    }
    let bytes = as_bytes(member(value, "generation")?, at)?;
    let generation: [u8; 16] = bytes
        .try_into()
        .map_err(|_| alloc::format!("{at}.generation is not 16 bytes"))?;
    match (value.member("version"), value.member("first")) {
        (Some(version), None) => Ok(Cursor::Whole {
            generation,
            version: as_count(version, at)?,
        }),
        (None, Some(first)) => Ok(Cursor::Reading {
            generation,
            first: as_count(first, at)?,
            after: as_bytes(member(value, "after")?, at)?,
        }),
        _ => Err(alloc::format!("{at} is of no form of a cursor")),
    }
}

fn member<'a>(value: &'a Json, name: &str) -> Result<&'a Json, String> {
    value
        .member(name)
        .ok_or_else(|| alloc::format!("'{name}' is missing"))
}

fn as_count(value: &Json, at: &str) -> Result<u64, String> {
    match value {
        Json::Text(digits)
            if !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit())
                && (digits.len() == 1 || !digits.starts_with('0')) =>
        {
            digits
                .parse()
                .map_err(|_| alloc::format!("{at} is past 64 bits"))
        }
        _ => Err(alloc::format!("{at} is not the text of a number's digits")),
    }
}

fn as_text<'a>(value: &'a Json, at: &str) -> Result<&'a str, String> {
    match value {
        Json::Text(text) => Ok(text),
        _ => Err(alloc::format!("{at} is not a text")),
    }
}

fn as_flag(value: &Json, at: &str) -> Result<bool, String> {
    match value {
        Json::Bool(flag) => Ok(*flag),
        _ => Err(alloc::format!("{at} is not true or false")),
    }
}

fn as_items<'a>(value: &'a Json, at: &str) -> Result<&'a [Json], String> {
    match value {
        Json::Array(items) => Ok(items),
        _ => Err(alloc::format!("{at} is not an array")),
    }
}

fn as_bytes(value: &Json, at: &str) -> Result<Vec<u8>, String> {
    let text = as_text(value, at)?;
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    if !rest.is_empty() {
        return Err(alloc::format!("{at} is not lowercase hexadecimal"));
    }
    pairs
        .iter()
        .map(|&[high, low]| match (digit(high), digit(low)) {
            (Some(high), Some(low)) => Ok((high << 4) | low),
            _ => Err(alloc::format!("{at} is not lowercase hexadecimal")),
        })
        .collect()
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

    /// D7: what a client holds is kept whole and read back as it was: a value held whole, one
    /// being read in pages, one ending, and the next number; and text that is not a holding is
    /// refused, saying why. Red if `to_value` leaves out a cursor's part, the rows, or `pending`,
    /// or if `from_value` takes a number at or above `next`.
    #[test]
    fn what_a_client_holds_is_kept_and_read_back_whole() {
        let mut holding = Holding::new();
        holding.subscribe("board", None);
        holding.subscribe("tasks", Some("r1"));
        holding.subscribe("gone", None);
        let named = holding.named();
        holding.take(&named, vec![page(None, 5, vec![row(b"a", b"1")], true)]);
        holding.take(
            &named,
            vec![Value::Reset(Reset {
                number: 2,
                generation: G,
                version: 6,
                first: 6,
                after: None,
                through: Some(b"k".to_vec()),
                rows: vec![row(b"k", b"2")],
                last: false,
            })],
        );
        holding.unsubscribe("gone", None);
        let saved = holding.saved();
        assert_eq!(Holding::restored(&saved), Ok(holding.clone()));
        assert_eq!(
            Holding::from_value(&holding.to_value()),
            Ok(holding.clone())
        );
        assert!(
            saved.contains(
                r#""cursor":{"generation":"07070707070707070707070707070707","version":"5"}"#
            ),
            "{saved}"
        );
        assert!(saved.contains(r#""pending":true"#), "{saved}");

        let past_next = saved.replacen(r#""next":"4""#, r#""next":"3""#, 1);
        assert!(Holding::restored(&past_next).is_err(), "{past_next}");
        assert!(Holding::restored("[]").is_err());
        assert!(Holding::restored(&saved.replacen("0707", "07zz", 1)).is_err());
    }
}
