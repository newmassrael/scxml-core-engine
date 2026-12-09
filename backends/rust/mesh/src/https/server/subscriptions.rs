// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The subscriptions of the instances of open machines to the values the server's sessions
//! publish (docs/adr/0152, D3 to D5, D8 and D9), as the server serves them at each exchange.
//!
//! * **What a request asks is judged in the store.** Each `valueSubscribe` the request carries
//!   is a subscribe of the instance's incarnation (`SubscriptionStore::subscribe`), refused with
//!   a `valueEnd` when no audience of the value admits the instance's machine, when its number
//!   was used before, or when the instance holds `max_subscriptions`; one that names no value
//!   ends its number. The audience is judged at every exchange, not once.
//! * **The server keeps nothing per subscriber but its record and what is due.** It keeps, in
//!   memory, the cursors each client named last ([`Due`]), so that a write that keeps a change
//!   of a value wakes the held exchanges of the clients whose cursor is below it (D5), and
//!   forgets them with the client's entry. No copy of a change is made for a subscriber.
//! * **What is owed is read from the changelogs, one session at one version** (D4,
//!   `ValueStore::owed_together`): the pages of a reset, each carried on its own, and the one
//!   unit of the session, all or none, which moves every value the client holds whole to the
//!   session's version and completes each reset whose last page it carries. A session whose
//!   values did not change since the cursors gives nothing (`Silent`).
//! * **A response carries the mailbox and what is owed in one budget**: what is owed after the
//!   mailbox, the sessions taken in turn, each part (a page, or a unit with the last pages it
//!   completes) whole, and always the first, so that neither the mailbox nor a large value
//!   starves the rest.

use alloc::collections::VecDeque;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use sce_rust_session_store::{
    Failure, Named, Owed, Owing, Published, Subscribing, SubscriptionStore, ValueRow, ValueStore,
};

use crate::frame::{self, LinkVersion};
use crate::peers::{instance_of, KeyFrom, Machine, Subscribable};
use crate::values::wire::{
    Asked, Change, Cursor, End, Move, Reset, Row, Subscribe, Value, ValueEndReason,
};
use crate::values::PublishedValues;

/// The fewest bytes a row of a page takes on the wire: the head of its array and the heads of
/// its two byte strings. No page that fits a budget holds more rows than the budget over this.
const FEWEST_ROW_BYTES: usize = 3;

/// What a response carries whole of what is owed: a page of a reset, or a session's unit with the
/// last pages it completes before it.
type Part = Vec<Value>;

/// A subscription a request named and the store holds live: its number, the session its value is
/// of, the value, and the cursor the client named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Live {
    pub(super) number: u64,
    pub(super) key: String,
    pub(super) value: &'static Subscribable,
    pub(super) cursor: Cursor,
}

/// How the subscribes of a request were judged: the ends to answer, and the subscriptions it
/// names that are live.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Judged {
    pub(super) ends: Vec<End>,
    pub(super) live: Vec<Live>,
}

/// Why the subscribes of a request were not judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refused {
    /// The incarnation the exchange was made under no longer stands: the exchange is fenced.
    Fenced,
    /// The store did not answer.
    Store,
}

/// What the subscriptions a request named are owed: each session's parts, in the order a
/// response carries them.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Owes {
    sessions: Vec<Vec<Part>>,
}

impl Owes {
    /// Whether nothing is owed.
    pub(super) fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }
}

/// The cursors each client named last, by the value of the session they are of: what a write of a
/// change makes due (D3 and D5).
#[derive(Debug, Default)]
struct Due {
    /// For each session and value some client named a cursor of, the clients that did, each with
    /// the version its cursor holds: the version of a value held whole, a reset's first page's,
    /// and 0 for none.
    watching: HashMap<(String, String), HashMap<String, u64>>,
    /// The places each client named last.
    named: HashMap<String, Vec<(String, String)>>,
}

impl Due {
    /// `client` named `live`, in place of what it named before.
    fn name(&mut self, client: &str, live: &[Live]) {
        self.forget(client);
        let mut named = Vec::with_capacity(live.len());
        for subscription in live {
            let at = match &subscription.cursor {
                Cursor::Whole { version, .. } => *version,
                Cursor::Reading { first, .. } => *first,
                Cursor::Nothing => 0,
            };
            let place = (
                subscription.key.clone(),
                subscription.value.value.to_string(),
            );
            self.watching
                .entry(place.clone())
                .or_default()
                .insert(client.to_string(), at);
            named.push(place);
        }
        if !named.is_empty() {
            self.named.insert(client.to_string(), named);
        }
    }

    /// Forget what `client` named.
    fn forget(&mut self, client: &str) {
        let Some(named) = self.named.remove(client) else {
            return;
        };
        for place in named {
            if let Some(clients) = self.watching.get_mut(&place) {
                clients.remove(client);
                if clients.is_empty() {
                    self.watching.remove(&place);
                }
            }
        }
    }

    /// The clients a change of `value` of the session `key` kept at `version` makes due: those
    /// whose cursor is below it.
    fn due(&self, key: &str, value: &str, version: u64) -> Vec<String> {
        self.watching
            .get(&(key.to_string(), value.to_string()))
            .map(|clients| {
                clients
                    .iter()
                    .filter(|(_, at)| **at < version)
                    .map(|(client, _)| client.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Forget every client `present` does not hold.
    fn keep_only(&mut self, present: &HashSet<String>) {
        let gone: Vec<String> = self
            .named
            .keys()
            .filter(|client| !present.contains(*client))
            .cloned()
            .collect();
        for client in gone {
            self.forget(&client);
        }
    }
}

/// The subscriptions a server serves: the changelogs of its pool's values, what the deployment
/// lets clients subscribe to, and what is due.
pub(super) struct Subscriptions {
    values: Arc<PublishedValues>,
    /// The server machine: the publisher every subscription names.
    machine: &'static str,
    key_from: KeyFrom,
    max_key_bytes: usize,
    subscribable: &'static [Subscribable],
    /// `members.max_subscriptions` of each open machine the server binds.
    bounds: HashMap<&'static str, u64>,
    due: Mutex<Due>,
}

impl Subscriptions {
    /// The subscriptions to the values `machine`'s sessions publish, kept in `values`; each change
    /// a write keeps calls `wake` with each client it makes due. `None` for a machine that is no
    /// keyed pool, whose sessions publish nothing.
    pub(super) fn new(
        values: Arc<PublishedValues>,
        machine: &Machine,
        wake: impl Fn(&str) + Send + Sync + 'static,
    ) -> Option<Arc<Self>> {
        let sessions = machine.sessions?;
        let subscriptions = Arc::new(Subscriptions {
            values: Arc::clone(&values),
            machine: machine.name,
            key_from: sessions.key_from,
            max_key_bytes: usize::try_from(sessions.max_key_bytes).unwrap_or(usize::MAX),
            subscribable: sessions.subscribable,
            bounds: machine
                .open_peers
                .iter()
                .map(|open| (open.peer.name, u64::from(open.members.max_subscriptions)))
                .collect(),
            due: Mutex::new(Due::default()),
        });
        // The changelogs outlive no server that reads them: what they tell holds the server
        // weakly, so neither keeps the other.
        let watched = Arc::downgrade(&subscriptions);
        values.watch(Arc::new(move |key: &str, value: &str, version: u64| {
            let Some(subscriptions) = watched.upgrade() else {
                return;
            };
            let due = subscriptions.due().due(key, value, version);
            for client in due {
                wake(&client);
            }
        }));
        Some(subscriptions)
    }

    /// The server machine: the source of every value envelope it sends.
    pub(super) fn machine(&self) -> &'static str {
        self.machine
    }

    fn due(&self) -> MutexGuard<'_, Due> {
        self.due.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `client` named `live` in its last request: a change below one of its cursors makes it due.
    pub(super) fn name(&self, client: &str, live: &[Live]) {
        self.due().name(client, live);
    }

    /// Forget what every client but those `present` names named: a client that is absent costs
    /// its subscriptions' records and no more (D5).
    pub(super) fn keep_only(&self, present: &HashSet<String>) {
        self.due().keep_only(present);
    }

    /// Judge the subscribes `subscribes` of `subscriber`, an instance of an open machine, made
    /// under `incarnation`, at `now_ms`, writing what they make in the store. Blocks for as long
    /// as the store does.
    pub(super) fn judge(
        &self,
        subscriber: &str,
        incarnation: u64,
        subscribes: &[Subscribe],
        now_ms: u64,
    ) -> Result<Judged, Refused> {
        let mut judged = Judged::default();
        let Some((machine, _)) = instance_of(subscriber) else {
            return Ok(judged);
        };
        let store = self.values.store();
        let bound = self.bounds.get(machine).copied().unwrap_or(0);
        for subscribe in subscribes {
            let number = subscribe.number;
            let end = |judged: &mut Judged, reason| {
                store
                    .unsubscribe(subscriber, incarnation, number, now_ms)
                    .map_err(|_| Refused::Store)?;
                judged.ends.push(End { number, reason });
                Ok::<(), Refused>(())
            };
            let Some(asked) = &subscribe.asked else {
                end(&mut judged, ValueEndReason::EndedByClient)?;
                continue;
            };
            // A value the deployment no longer lists is gone; D9: the audience is judged at every
            // exchange, so a value no audience lists to the machine any more is delivered no more.
            let Some(value) = self
                .subscribable
                .iter()
                .find(|entry| entry.value == asked.value)
            else {
                end(&mut judged, ValueEndReason::ValueGone)?;
                continue;
            };
            let (true, Some(key)) = (value.admits(machine), self.key_of(subscriber, asked)) else {
                end(&mut judged, ValueEndReason::NotInAudience)?;
                continue;
            };
            let named = Named {
                machine: self.machine,
                key: &key,
                value: value.value,
                viewer: "",
            };
            let answer = store
                .subscribe(subscriber, incarnation, number, named, bound, now_ms)
                .map_err(|_| Refused::Store)?;
            match answer {
                // A number named twice in one request is one subscription, owed once.
                Subscribing::Made | Subscribing::Held
                    if judged.live.iter().any(|live| live.number == number) => {}
                Subscribing::Made | Subscribing::Held => judged.live.push(Live {
                    number,
                    key,
                    value,
                    cursor: asked.cursor.clone(),
                }),
                Subscribing::Used => judged.ends.push(End {
                    number,
                    reason: ValueEndReason::NumberUsed,
                }),
                Subscribing::Full => judged.ends.push(End {
                    number,
                    reason: ValueEndReason::BoundReached,
                }),
                Subscribing::Fenced => return Err(Refused::Fenced),
            }
        }
        Ok(judged)
    }

    /// The key of the session `asked` of `subscriber` names: the pool's one session, the
    /// subscriber's own, or the key it names, when that is one the pool keeps.
    fn key_of(&self, subscriber: &str, asked: &Asked) -> Option<String> {
        match self.key_from {
            KeyFrom::One => Some(String::new()),
            KeyFrom::Client => Some(subscriber.to_string()),
            KeyFrom::Field(_) => asked
                .session_key
                .clone()
                .filter(|key| !key.is_empty() && key.len() <= self.max_key_bytes),
        }
    }

    /// What `live` is owed, each session read at one version, a page of a reset holding no more
    /// rows than `budget` bytes could. Blocks for as long as the store does.
    pub(super) fn owe(&self, live: &[Live], budget: usize) -> Result<Owes, Failure> {
        let store = self.values.store();
        let limit = (budget / FEWEST_ROW_BYTES).max(1);
        let mut sessions: Vec<(&str, Vec<&Live>)> = Vec::new();
        for subscription in live {
            let key = subscription.key.as_str();
            match sessions.iter_mut().find(|(held, _)| *held == key) {
                Some((_, held)) => held.push(subscription),
                None => sessions.push((key, alloc::vec![subscription])),
            }
        }
        let mut owes = Owes::default();
        for (key, held) in sessions {
            let asked: Vec<_> = held
                .iter()
                .map(|subscription| {
                    (
                        Published {
                            value: subscription.value.value,
                            viewer: "",
                        },
                        subscription.cursor.as_store(),
                    )
                })
                .collect();
            let owing = store.owed_together(key, &asked, limit)?;
            let parts = parts_of(&held, owing);
            if !parts.is_empty() {
                owes.sessions.push(parts);
            }
        }
        Ok(owes)
    }
}

/// The ends of `subscribes`, each for `reason`: what a server that judges none of them answers
/// (D9: a binding that does not sign, or a client no audience can list).
pub(super) fn unserved(subscribes: &[Subscribe], reason: ValueEndReason) -> Vec<End> {
    subscribes
        .iter()
        .map(|subscribe| End {
            number: subscribe.number,
            reason,
        })
        .collect()
}

/// The bytes of a response's body after its mailbox (D4): `ends`, then what `owes` holds, the
/// sessions taken in turn, each part whole, as many as fit in `room` bytes and always the first,
/// each envelope from `source` and written as a client of `version` reads it.
pub(super) fn carry(
    source: &str,
    ends: &[End],
    owes: Owes,
    room: usize,
    version: LinkVersion,
) -> Vec<u8> {
    let mut queues: Vec<VecDeque<Part>> = alloc::vec![ends
        .iter()
        .map(|end| alloc::vec![Value::End(*end)])
        .collect()];
    queues.extend(owes.sessions.into_iter().map(VecDeque::from));
    let mut open = alloc::vec![true; queues.len()];
    let mut body = Vec::new();
    let mut carried = false;
    loop {
        let mut moved = false;
        for (queue, open) in queues.iter_mut().zip(open.iter_mut()) {
            if !*open {
                continue;
            }
            let Some(part) = queue.pop_front() else {
                *open = false;
                continue;
            };
            moved = true;
            // A part past the bounds of an envelope has no envelope, and is not carried.
            let Some(bytes) = written(source, &part, version) else {
                continue;
            };
            if carried && body.len().saturating_add(bytes.len()) > room {
                // The rest of this session waits for the next exchange, in its order.
                *open = false;
                continue;
            }
            body.extend_from_slice(&bytes);
            carried = true;
        }
        if !moved {
            break;
        }
    }
    body
}

/// The envelopes of `part`, from `source`, each as a client of `version` reads it: in a link
/// frame for the group under `framed`, as it is under `bare`.
fn written(source: &str, part: &[Value], version: LinkVersion) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for value in part {
        let envelope = value.envelope(source, None).ok()?;
        match version {
            LinkVersion::Bare => bytes.extend_from_slice(&envelope),
            LinkVersion::Framed => {
                bytes.extend_from_slice(&frame::frame(&envelope, None).ok()?);
            }
        }
    }
    Some(bytes)
}

/// The rows of a read, as the wire carries them. A row names no blob: the values a pool
/// publishes write none (`crate::values`).
fn rows_of(rows: Vec<ValueRow>) -> Vec<Row> {
    rows.into_iter()
        .map(|row| Row {
            key: row.key,
            bytes: row.bytes,
        })
        .collect()
}

/// The parts the subscriptions `held` of one session are owed, `owing` read for each in order
/// at one version of it (D4): each page of a reset that is not the last on its own; then, when a
/// value changed since its cursor or a reset completes, the session's unit, after the last pages
/// it completes. The unit moves every value held whole, changed or not, to the session's version,
/// and each completed reset from its first page's version.
fn parts_of(held: &[&Live], owing: Vec<Option<Owing>>) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut lasts = Vec::new();
    let mut moves = Vec::new();
    let mut moved = false;
    let mut at = None;
    for (subscription, owing) in held.iter().zip(owing) {
        let Some(Owing { owed, caught_up }) = owing else {
            continue;
        };
        let number = subscription.number;
        match owed {
            Owed::Changes {
                version,
                from,
                rows,
                removed,
                ..
            } => {
                at = Some(version);
                moved |= !rows.is_empty() || !removed.is_empty();
                moves.push(Move {
                    number,
                    from,
                    rows: rows_of(rows),
                    removed: removed.into_iter().map(|marker| marker.key).collect(),
                });
            }
            Owed::Page {
                generation,
                version,
                first,
                after,
                rows,
                last,
            } => {
                at = Some(version);
                let reset = Reset {
                    number,
                    generation,
                    version,
                    first,
                    after,
                    through: rows.last().map(|row| row.key.clone()),
                    rows: rows_of(rows),
                    last,
                };
                match (last, caught_up) {
                    (true, Some(caught_up)) => {
                        moved = true;
                        lasts.push(Value::Reset(reset));
                        moves.push(Move {
                            number,
                            from: first,
                            rows: rows_of(caught_up.rows),
                            removed: caught_up
                                .removed
                                .into_iter()
                                .map(|marker| marker.key)
                                .collect(),
                        });
                    }
                    _ => parts.push(alloc::vec![Value::Reset(reset)]),
                }
            }
        }
    }
    if let (true, Some(version)) = (moved, at) {
        lasts.push(Value::Change(Change { version, moves }));
        parts.push(lasts);
    }
    parts
}

#[cfg(test)]
mod trace;

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use sce_rust_session_store::{Admission, CaughtUp, MembershipStore, MemoryStore, Terms};

    /// The values the tests' server publishes: `board` to the instances of `phone`, `secret` to
    /// those of `desk`.
    const LISTED: &[Subscribable] = &[
        Subscribable {
            value: "board",
            audience: &["phone"],
            tombstones: 8,
            tombstone_retention_ms: 60_000,
            record: "",
        },
        Subscribable {
            value: "secret",
            audience: &["desk"],
            tombstones: 8,
            tombstone_retention_ms: 60_000,
            record: "",
        },
    ];

    const PHONE: &str = "phone/a1";

    /// The incarnation `member` stands under once its join is confirmed.
    pub(super) fn joined(store: &MemoryStore, member: &str) -> u64 {
        let terms = Terms {
            lease_ms: 10_000,
            provisional_ms: 1_000,
            max_members: 4,
        };
        let offered = store
            .offer(member, "n", terms.provisional_ms, 0)
            .expect("an offer");
        match store
            .admit(member, offered.incarnation, 1, terms, 0)
            .expect("a confirmation")
        {
            Admission::Confirmed { .. } => offered.incarnation,
            other => panic!("the offer of {member} was not confirmed: {other:?}"),
        }
    }

    /// The subscriptions of a server machine `rooms` whose keys come from `key_from`, kept in
    /// `store`, an instance of `phone` holding at most two.
    pub(super) fn served(store: &MemoryStore, key_from: KeyFrom) -> Subscriptions {
        Subscriptions {
            values: Arc::new(PublishedValues::new(Arc::new(store.clone()))),
            machine: "rooms",
            key_from,
            max_key_bytes: 8,
            subscribable: LISTED,
            bounds: HashMap::from([("phone", 2)]),
            due: Mutex::new(Due::default()),
        }
    }

    fn asked(value: &str, session_key: Option<&str>) -> Option<Asked> {
        Some(Asked {
            value: value.to_string(),
            session_key: session_key.map(str::to_string),
            cursor: Cursor::Nothing,
        })
    }

    fn subscribe(number: u64, asked: Option<Asked>) -> Subscribe {
        Subscribe { number, asked }
    }

    fn end(number: u64, reason: ValueEndReason) -> End {
        End { number, reason }
    }

    /// A live subscription numbered `number` to `board` of the session `key`, the client holding
    /// `cursor`.
    fn live(number: u64, key: &str, cursor: Cursor) -> Live {
        Live {
            number,
            key: key.to_string(),
            value: &LISTED[0],
            cursor,
        }
    }

    fn row(key: &[u8], version: u64, bytes: &[u8]) -> ValueRow {
        ValueRow {
            key: key.to_vec(),
            version,
            bytes: bytes.to_vec(),
            blobs: Vec::new(),
        }
    }

    fn wire_row(key: &[u8], bytes: &[u8]) -> Row {
        Row {
            key: key.to_vec(),
            bytes: bytes.to_vec(),
        }
    }

    fn sorted(mut clients: Vec<String>) -> Vec<String> {
        clients.sort();
        clients
    }

    /// Each subscribe is judged in order: a value no audience lists to the machine is refused, one
    /// the deployment does not list is gone, an end names no value, a number named again is one
    /// subscription, one past the bound is refused and counted, and a number used before is
    /// refused. Red if the audience is not judged (`admits`), if a repeat is owed twice, or if a
    /// refusal is not ended in the store, which leaves its number free.
    #[test]
    fn a_subscribe_is_judged_by_its_audience_its_number_and_the_bound() {
        let store = MemoryStore::new();
        let incarnation = joined(&store, PHONE);
        let served = served(&store, KeyFrom::Client);
        let judged = served
            .judge(
                PHONE,
                incarnation,
                &[
                    subscribe(1, asked("board", None)),
                    subscribe(2, asked("secret", None)),
                    subscribe(3, asked("gone", None)),
                    subscribe(1, asked("board", None)),
                    subscribe(4, None),
                    subscribe(5, asked("board", None)),
                    subscribe(6, asked("board", None)),
                    subscribe(2, asked("board", None)),
                ],
                10,
            )
            .expect("judged");
        assert_eq!(
            judged.ends,
            vec![
                end(2, ValueEndReason::NotInAudience),
                end(3, ValueEndReason::ValueGone),
                end(4, ValueEndReason::EndedByClient),
                end(6, ValueEndReason::BoundReached),
                end(2, ValueEndReason::NumberUsed),
            ]
        );
        assert_eq!(
            judged.live,
            vec![
                live(1, PHONE, Cursor::Nothing),
                live(5, PHONE, Cursor::Nothing)
            ],
            "the subscriber's own name is the key of its session"
        );
        assert_eq!(
            served.judge(
                PHONE,
                incarnation + 1,
                &[subscribe(7, asked("board", None))],
                20
            ),
            Err(Refused::Fenced)
        );
    }

    /// Under `KeyFrom::Field` the key is the one the subscribe names, refused when it names none,
    /// or one longer than a key may be. Red if a missing or too long key names a session.
    #[test]
    fn a_session_named_by_a_field_is_the_key_the_subscribe_names() {
        let store = MemoryStore::new();
        let incarnation = joined(&store, PHONE);
        let served = served(&store, KeyFrom::Field("room"));
        let judged = served
            .judge(
                PHONE,
                incarnation,
                &[
                    subscribe(1, asked("board", Some("r1"))),
                    subscribe(2, asked("board", None)),
                    subscribe(3, asked("board", Some("a-key-too-long"))),
                ],
                10,
            )
            .expect("judged");
        assert_eq!(judged.live, vec![live(1, "r1", Cursor::Nothing)]);
        assert_eq!(
            judged.ends,
            vec![
                end(2, ValueEndReason::NotInAudience),
                end(3, ValueEndReason::NotInAudience),
            ]
        );
    }

    /// A change kept at a version makes due the clients whose cursor of that value is below it,
    /// and none of another session; a client is forgotten once it names nothing, and once it is
    /// absent. Red if a cursor at the change's version is woken, or if an absent client stays.
    #[test]
    fn a_change_makes_due_the_clients_whose_cursor_is_below_it_until_they_are_absent() {
        let mut due = Due::default();
        let whole = Cursor::Whole {
            generation: [1; 16],
            version: 5,
        };
        due.name("a", &[live(1, "r1", whole)]);
        due.name("b", &[live(1, "r1", Cursor::Nothing)]);
        due.name("c", &[live(1, "r2", Cursor::Nothing)]);
        assert_eq!(sorted(due.due("r1", "board", 5)), vec!["b".to_string()]);
        assert_eq!(
            sorted(due.due("r1", "board", 6)),
            vec!["a".to_string(), "b".to_string()]
        );
        assert!(due.due("r1", "secret", 6).is_empty());
        due.name("a", &[]);
        assert_eq!(sorted(due.due("r1", "board", 6)), vec!["b".to_string()]);
        due.keep_only(&HashSet::from(["c".to_string()]));
        assert!(due.due("r1", "board", 6).is_empty());
        assert_eq!(due.due("r2", "board", 1), vec!["c".to_string()]);
        assert_eq!(due.watching.len(), 1, "a place no client names is kept");
        assert_eq!(due.named.len(), 1);
    }

    /// A page that is not the last is a part of its own; the last page goes with the session's
    /// one unit, which moves every value held whole and the completed reset from its first page's
    /// version. Red if a last page is carried apart from its unit, or a unit leaves out a value
    /// held whole.
    #[test]
    fn a_last_page_goes_with_its_unit_and_a_page_before_it_alone() {
        let held = [
            live(
                1,
                "r1",
                Cursor::Whole {
                    generation: [1; 16],
                    version: 5,
                },
            ),
            live(
                2,
                "r1",
                Cursor::Reading {
                    generation: [2; 16],
                    first: 5,
                    after: b"k1".to_vec(),
                },
            ),
            live(3, "r1", Cursor::Nothing),
        ];
        let owing = vec![
            Some(Owing {
                owed: Owed::Changes {
                    generation: [1; 16],
                    version: 7,
                    from: 5,
                    rows: vec![row(b"a", 7, b"2")],
                    removed: Vec::new(),
                },
                caught_up: None,
            }),
            Some(Owing {
                owed: Owed::Page {
                    generation: [2; 16],
                    version: 7,
                    first: 5,
                    after: Some(b"k1".to_vec()),
                    rows: vec![row(b"k2", 3, b"1")],
                    last: true,
                },
                caught_up: Some(CaughtUp {
                    rows: vec![row(b"k1", 7, b"2")],
                    removed: Vec::new(),
                }),
            }),
            Some(Owing {
                owed: Owed::Page {
                    generation: [3; 16],
                    version: 7,
                    first: 7,
                    after: None,
                    rows: vec![row(b"k1", 7, b"1")],
                    last: false,
                },
                caught_up: None,
            }),
        ];
        let held: Vec<&Live> = held.iter().collect();
        assert_eq!(
            parts_of(&held, owing),
            vec![
                vec![Value::Reset(Reset {
                    number: 3,
                    generation: [3; 16],
                    version: 7,
                    first: 7,
                    after: None,
                    through: Some(b"k1".to_vec()),
                    rows: vec![wire_row(b"k1", b"1")],
                    last: false,
                })],
                vec![
                    Value::Reset(Reset {
                        number: 2,
                        generation: [2; 16],
                        version: 7,
                        first: 5,
                        after: Some(b"k1".to_vec()),
                        through: Some(b"k2".to_vec()),
                        rows: vec![wire_row(b"k2", b"1")],
                        last: true,
                    }),
                    Value::Change(Change {
                        version: 7,
                        moves: vec![
                            Move {
                                number: 1,
                                from: 5,
                                rows: vec![wire_row(b"a", b"2")],
                                removed: Vec::new(),
                            },
                            Move {
                                number: 2,
                                from: 5,
                                rows: vec![wire_row(b"k1", b"2")],
                                removed: Vec::new(),
                            },
                        ],
                    }),
                ],
            ]
        );
    }

    /// A session none of whose values changed since the cursors is owed nothing (`Silent`); once
    /// one changed, the unit moves every value held whole, the unchanged with no row. Red if an
    /// empty unit is sent, or an unchanged value is left behind the session's version.
    #[test]
    fn a_unit_moves_every_value_held_whole_and_none_is_sent_when_nothing_changed() {
        let whole = Cursor::Whole {
            generation: [1; 16],
            version: 5,
        };
        let held = [live(1, "r1", whole.clone()), live(2, "r1", whole)];
        let held: Vec<&Live> = held.iter().collect();
        let changes = |version: u64, rows: Vec<ValueRow>| {
            Some(Owing {
                owed: Owed::Changes {
                    generation: [1; 16],
                    version,
                    from: 5,
                    rows,
                    removed: Vec::new(),
                },
                caught_up: None,
            })
        };
        assert!(parts_of(&held, vec![changes(5, Vec::new()), changes(5, Vec::new())]).is_empty());
        assert_eq!(
            parts_of(
                &held,
                vec![changes(6, Vec::new()), changes(6, vec![row(b"a", 6, b"1")])]
            ),
            vec![vec![Value::Change(Change {
                version: 6,
                moves: vec![
                    Move {
                        number: 1,
                        from: 5,
                        rows: Vec::new(),
                        removed: Vec::new(),
                    },
                    Move {
                        number: 2,
                        from: 5,
                        rows: vec![wire_row(b"a", b"1")],
                        removed: Vec::new(),
                    },
                ],
            })]]
        );
    }

    /// The ends go first, then the sessions in turn, a part each, as many as fit in the room and
    /// always the first; a session whose part does not fit waits whole. Red if one session's parts
    /// are carried before another's first, or if nothing is carried when the room is spent.
    #[test]
    fn a_response_carries_the_sessions_in_turn_and_always_its_first_part() {
        let unit = |version: u64, number: u64| {
            vec![Value::Change(Change {
                version,
                moves: vec![Move {
                    number,
                    from: 1,
                    rows: vec![wire_row(b"k", b"v")],
                    removed: Vec::new(),
                }],
            })]
        };
        let ends = [end(9, ValueEndReason::EndedByClient)];
        let owes = || Owes {
            sessions: vec![vec![unit(2, 1), unit(3, 1)], vec![unit(4, 2)]],
        };
        let bytes =
            |part: &[Value]| written("rooms", part, LinkVersion::Bare).expect("an envelope");
        let ended = bytes(&[Value::End(ends[0])]);
        let (a, b, c) = (bytes(&unit(2, 1)), bytes(&unit(3, 1)), bytes(&unit(4, 2)));
        let all = [ended.clone(), a.clone(), c.clone(), b.clone()].concat();
        assert_eq!(
            carry("rooms", &ends, owes(), usize::MAX, LinkVersion::Bare),
            all,
            "the sessions were not taken in turn"
        );
        assert_eq!(
            carry("rooms", &ends, owes(), all.len() - 1, LinkVersion::Bare),
            [ended.clone(), a.clone(), c.clone()].concat()
        );
        assert_eq!(
            carry("rooms", &[], owes(), 0, LinkVersion::Bare),
            a,
            "a response whose room is spent carries no first part"
        );
    }
}
