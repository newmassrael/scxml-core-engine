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
//!   memory, the cursors each exchange that waits named ([`Due`]), so that a write that keeps a
//!   change of a value wakes the held exchanges whose cursor is below it (D5), and forgets them
//!   as the exchange is answered. No copy of a change is made for a subscriber.
//! * **An exchange that waits names all its client subscribes to.** A subscribe goes out beside a
//!   held exchange, which does not name it and so carries no change of it. That exchange is
//!   answered at once, held before the subscribe or come after it, and the client's next one
//!   names all; it is answered so once for each subscription made.
//! * **What is owed is read from the changelogs, one session at one version** (D4,
//!   `ValueStore::owed_together`): the pages of a reset, each carried on its own, and the one
//!   unit of the session, all or none, which moves every value the client holds whole to the
//!   session's version and completes each reset whose last page it carries. A session whose
//!   values did not change since the cursors gives nothing (`Silent`).
//! * **What names a blob names it to the subscriber** (docs/adr/0153, D3 and D4). A row names its
//!   blobs in transit; each leaves by a handle of the subscriber's own, which has begun its lease by
//!   then. An exchange whose cursor holds a value whole names what that value names, so the lease of
//!   each blob in it begins again, for as long as the client goes on asking.
//! * **A response carries the mailbox and what is owed in one budget**: what is owed after the
//!   mailbox, the sessions taken in turn, each part (a page, or a unit with the last pages it
//!   completes) whole, and always the first, so that neither the mailbox nor a large value
//!   starves the rest.

use alloc::collections::{BTreeSet, VecDeque};
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use sce_rust_session_store::{
    Conflict, Cursor as Held, Failure, Named, Owed, Owing, Published, Subscribing, ValueRow,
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

/// How often what one session is owed is read again, when a row of it that names a blob was replaced
/// between the read and the lease of the blob: each time by another write of that session.
const READS: usize = 8;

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
    /// Whether one of them was made now, which an exchange held meanwhile does not name.
    pub(super) made: bool,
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

/// Where a subscription's changes are made: the session's key, and the value.
type Place = (String, String);

/// What the exchanges that wait are waiting for, and what no exchange that waited has named yet
/// (D5).
#[derive(Debug, Default)]
struct Due {
    /// For each session and value an exchange that waits named a cursor of, those exchanges, each
    /// with its client and the version its cursor holds: the version of a value held whole, a
    /// reset's first page's, and 0 for none.
    watching: HashMap<Place, HashMap<u64, (String, u64)>>,
    /// The number the next exchange that waits is known by.
    next: u64,
    /// For each client, the subscriptions its incarnation made that no exchange of it that waits
    /// has named: one begun before the subscribe does not carry their changes.
    unheard: HashMap<String, (u64, BTreeSet<u64>)>,
}

impl Due {
    /// An exchange of `client` waits for changes of `live`: the number it is known by, and the
    /// places it named. What another exchange of the client waits for stays as it is.
    fn wait(&mut self, client: &str, live: &[Live]) -> (u64, Vec<Place>) {
        let ticket = self.next;
        self.next += 1;
        let mut places = Vec::with_capacity(live.len());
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
            let waiting = self.watching.entry(place.clone()).or_default();
            // Two subscriptions to one value wait for it from the lower of their cursors.
            waiting
                .entry(ticket)
                .and_modify(|(_, lowest)| *lowest = at.min(*lowest))
                .or_insert_with(|| (client.to_string(), at));
            places.push(place);
        }
        (ticket, places)
    }

    /// The exchange `ticket`, which named `places`, waits no more.
    fn leave(&mut self, ticket: u64, places: &[Place]) {
        for place in places {
            if let Some(waiting) = self.watching.get_mut(place) {
                waiting.remove(&ticket);
                if waiting.is_empty() {
                    self.watching.remove(place);
                }
            }
        }
    }

    /// The clients a change of `value` of the session `key` kept at `version` makes due: those
    /// with an exchange that waits whose cursor is below it, each once.
    fn due(&self, key: &str, value: &str, version: u64) -> BTreeSet<String> {
        self.watching
            .get(&(key.to_string(), value.to_string()))
            .map(|waiting| {
                waiting
                    .values()
                    .filter(|(_, at)| *at < version)
                    .map(|(client, _)| client.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `client` made the subscription `number` under `incarnation`. Those of an incarnation
    /// before it are nobody's now.
    fn made(&mut self, client: &str, incarnation: u64, number: u64) {
        let (under, numbers) = self
            .unheard
            .entry(client.to_string())
            .or_insert_with(|| (incarnation, BTreeSet::new()));
        if *under > incarnation {
            return;
        }
        if *under < incarnation {
            *under = incarnation;
            numbers.clear();
        }
        numbers.insert(number);
    }

    /// The subscription `number` of `client` ended: no exchange need name it.
    fn ended(&mut self, client: &str, incarnation: u64, number: u64) {
        let Some((under, numbers)) = self.unheard.get_mut(client) else {
            return;
        };
        if *under == incarnation {
            numbers.remove(&number);
            if numbers.is_empty() {
                self.unheard.remove(client);
            }
        }
    }

    /// Whether an exchange of `client` under `incarnation` that would wait, and named `named`,
    /// leaves out a subscription no such exchange has named since it was made. The client makes its
    /// next one knowing what it subscribed to, so each subscription is asked of once: a client that
    /// names it no more is not answered at once again.
    fn leaves_out(&mut self, client: &str, incarnation: u64, named: &[u64]) -> bool {
        match self.unheard.get(client) {
            Some((under, _)) if *under == incarnation => self
                .unheard
                .remove(client)
                .is_some_and(|(_, numbers)| numbers.iter().any(|number| !named.contains(number))),
            _ => false,
        }
    }

    /// Forget what every client `present` does not hold made.
    fn keep_only(&mut self, present: &HashSet<String>) {
        self.unheard.retain(|client, _| present.contains(client));
    }
}

/// An exchange that waits, for as long as it does: what a change of a value it named makes due.
#[derive(Debug)]
pub(super) struct Waiting {
    due: Arc<Mutex<Due>>,
    ticket: u64,
    places: Vec<Place>,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        locked(&self.due).leave(self.ticket, &self.places);
    }
}

fn locked(due: &Mutex<Due>) -> MutexGuard<'_, Due> {
    due.lock().unwrap_or_else(PoisonError::into_inner)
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
    due: Arc<Mutex<Due>>,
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
            due: Arc::default(),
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
        locked(&self.due)
    }

    /// An exchange of `client` that named `live` waits, until what is answered is dropped: a
    /// change past one of its cursors makes it due.
    pub(super) fn wait(&self, client: &str, live: &[Live]) -> Waiting {
        let (ticket, places) = self.due().wait(client, live);
        Waiting {
            due: Arc::clone(&self.due),
            ticket,
            places,
        }
    }

    /// Whether an exchange of `client` under `incarnation` that would wait, and named the
    /// subscriptions `named`, is to be answered now, since the client subscribed to more
    /// ([`Due::leaves_out`]).
    pub(super) fn leaves_out(&self, client: &str, incarnation: u64, named: &[u64]) -> bool {
        self.due().leaves_out(client, incarnation, named)
    }

    /// Forget what every client but those `present` names made: a client that is absent costs its
    /// subscriptions' records and no more (D5).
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
                self.due().ended(subscriber, incarnation, number);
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
            let named = Named::new(self.machine, &key, value.value, "");
            let answer = store
                .subscribe(subscriber, incarnation, number, named, bound, now_ms)
                .map_err(|_| Refused::Store)?;
            if matches!(answer, Subscribing::Made) {
                self.due().made(subscriber, incarnation, number);
                judged.made = true;
            }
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

    /// What `subscriber` is owed of `live` at `now_ms`, each session read at one version, a page of a
    /// reset holding no more rows than `budget` bytes could, and each blob a row names by a handle of
    /// the subscriber's. Blocks for as long as the store does.
    pub(super) fn owe(
        &self,
        subscriber: &str,
        live: &[Live],
        budget: usize,
        now_ms: u64,
    ) -> Result<Owes, Failure> {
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
            let owing = self.owing(subscriber, key, &held, limit, now_ms)?;
            let parts = parts_of(&held, owing);
            if !parts.is_empty() {
                owes.sessions.push(parts);
            }
        }
        Ok(owes)
    }

    /// What `subscriber` is owed of `held`, its subscriptions of the session `key`, read at one
    /// version.
    fn owing(
        &self,
        subscriber: &str,
        key: &str,
        held: &[&Live],
        limit: usize,
        now_ms: u64,
    ) -> Result<Vec<Option<Owing>>, Failure> {
        let asked: Vec<_> = held
            .iter()
            .map(|subscription| (published(subscription), subscription.cursor.as_store()))
            .collect();
        for _ in 0..READS {
            let mut owing = self.values.store().owed_together(key, &asked, limit)?;
            if self.tell_blobs(subscriber, key, held, &mut owing, limit, now_ms)? {
                return Ok(owing);
            }
        }
        Err(Failure::refused(Conflict::Collected))
    }

    /// Name each blob of the rows of `owing`, read for `held` in order, to `subscriber`, and begin the
    /// lease of those that name one, and of those a value it holds whole names, at `now_ms`: `false`
    /// when a row was replaced since it was read, and what it named is kept no more.
    fn tell_blobs(
        &self,
        subscriber: &str,
        key: &str,
        held: &[&Live],
        owing: &mut [Option<Owing>],
        limit: usize,
        now_ms: u64,
    ) -> Result<bool, Failure> {
        for (subscription, owing) in held.iter().zip(owing) {
            let value = subscription.value;
            let (Some(blobs), Some(Owing { owed, caught_up })) =
                (self.values.blobs_of(value.value), owing)
            else {
                continue;
            };
            let (Owed::Changes { rows, .. } | Owed::Page { rows, .. }) = owed;
            let caught_up = caught_up
                .iter_mut()
                .flat_map(|caught_up| &mut caught_up.rows);
            for row in rows.iter_mut().chain(caught_up) {
                match blobs.told(subscriber, value, row, now_ms)? {
                    Some(bytes) => row.bytes = bytes,
                    None => return Ok(false),
                }
            }
            if matches!(subscription.cursor, Cursor::Whole { .. }) {
                let lasting = self.rows_now(key, subscription, limit, &mut |row| {
                    let told = blobs.told(subscriber, value, row, now_ms)?;
                    Ok(told.is_some())
                })?;
                if !lasting {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// Call `each` with every row the value of `subscription`, of the session `key`, has now, until it
    /// answers `false`: whether it never did.
    fn rows_now(
        &self,
        key: &str,
        subscription: &Live,
        limit: usize,
        each: &mut dyn FnMut(&ValueRow) -> Result<bool, Failure>,
    ) -> Result<bool, Failure> {
        let store = self.values.store();
        let of = published(subscription);
        let mut page = store.owed(key, of, Held::Nothing, limit)?;
        while let Some(Owed::Page {
            generation,
            first,
            rows,
            last,
            ..
        }) = page
        {
            for row in &rows {
                if !each(row)? {
                    return Ok(false);
                }
            }
            let Some(row) = rows.last().filter(|_| !last) else {
                break;
            };
            let after = Held::Reading {
                generation: &generation,
                first,
                after: &row.key,
            };
            page = store.owed(key, of, after, limit)?;
        }
        Ok(true)
    }
}

/// The changelog the value of `subscription` is kept in.
fn published(subscription: &Live) -> Published<'static> {
    Published {
        value: subscription.value.value,
        viewer: "",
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

/// The rows of a read, as the wire carries them: the bytes name each blob of the row by then
/// ([`Subscriptions::tell_blobs`]).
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
            proof_required: false,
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
            due: Arc::default(),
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
        ValueRow::new(key.to_vec(), version, bytes.to_vec(), Vec::new())
    }

    fn wire_row(key: &[u8], bytes: &[u8]) -> Row {
        Row {
            key: key.to_vec(),
            bytes: bytes.to_vec(),
        }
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

    /// A change kept at a version makes due the clients an exchange of which waits with a cursor of
    /// that value below it, each once, and none of another session; an exchange answered waits for
    /// nothing, and one that comes takes nothing from another of its client. Red if a cursor at the
    /// change's version is woken, or if what an exchange waits for is kept by its client.
    #[test]
    fn a_change_makes_due_the_clients_whose_exchange_waits_below_it() {
        let served = served(&MemoryStore::new(), KeyFrom::Field("room"));
        let whole = Cursor::Whole {
            generation: [1; 16],
            version: 5,
        };
        let due = |key: &str, value: &str, version: u64| -> Vec<String> {
            served.due().due(key, value, version).into_iter().collect()
        };
        let first = served.wait("a", &[live(1, "r1", whole)]);
        let second = served.wait("b", &[live(1, "r1", Cursor::Nothing)]);
        let _third = served.wait("c", &[live(1, "r2", Cursor::Nothing)]);
        assert_eq!(due("r1", "board", 5), ["b"]);
        assert_eq!(due("r1", "board", 6), ["a", "b"]);
        assert!(due("r1", "secret", 6).is_empty());

        let empty = served.wait("a", &[]);
        assert_eq!(due("r1", "board", 6), ["a", "b"]);
        let again = served.wait("b", &[live(1, "r1", Cursor::Nothing)]);
        assert_eq!(due("r1", "board", 6), ["a", "b"]);
        drop(second);
        assert_eq!(due("r1", "board", 6), ["a", "b"]);
        drop(again);
        drop(first);
        drop(empty);
        assert!(due("r1", "board", 6).is_empty());
        assert_eq!(due("r2", "board", 1), ["c"]);
        assert_eq!(
            served.due().watching.len(),
            1,
            "a place no exchange waits at is kept"
        );
    }

    /// An exchange that would wait and leaves out a subscription made since the last that waited is
    /// told so once for it; one that names it, one after its end, one of another incarnation, and
    /// one of an absent client are not. Red if it is told so for as long as it leaves it out, which
    /// answers every exchange of a client that gave a value up at once.
    #[test]
    fn a_subscription_is_asked_of_the_exchanges_that_wait_once() {
        let mut due = Due::default();
        due.made("a", 7, 1);
        due.made("a", 7, 2);
        assert!(!due.leaves_out("b", 7, &[]), "another client made them");
        assert!(!due.leaves_out("a", 6, &[1]), "an incarnation before");
        assert!(due.leaves_out("a", 7, &[1]));
        assert!(!due.leaves_out("a", 7, &[1]), "it is asked of once");

        due.made("a", 7, 3);
        assert!(!due.leaves_out("a", 7, &[1, 3]), "it is named");
        due.made("a", 7, 4);
        due.ended("a", 6, 4);
        due.ended("a", 7, 4);
        assert!(!due.leaves_out("a", 7, &[1, 3]), "it ended");

        due.made("a", 7, 5);
        due.made("a", 8, 1);
        due.made("a", 7, 6);
        assert!(!due.leaves_out("a", 7, &[]), "the incarnation ended");
        assert!(!due.leaves_out("a", 8, &[1]), "only its own are asked of");

        due.made("a", 8, 2);
        due.keep_only(&HashSet::from(["b".to_string()]));
        assert!(!due.leaves_out("a", 8, &[]), "the client is absent");
        assert!(due.unheard.is_empty());
    }

    /// What tells a subscriber of the blob a row of `board` names: the row's bytes are told after the
    /// subscriber's name, and each is noted with the moment. The next `gone` of them find it kept no
    /// more.
    struct Noting {
        told: Mutex<Vec<(Vec<u8>, u64)>>,
        gone: Mutex<usize>,
    }

    impl crate::values::RowBlobs for Noting {
        fn named_by(&self, value: &str) -> bool {
            value == "board"
        }

        fn told(
            &self,
            subscriber: &str,
            value: &Subscribable,
            row: &ValueRow,
            now: u64,
        ) -> Result<Option<Vec<u8>>, Failure> {
            assert_eq!(value.value, "board");
            let mut gone = self.gone.lock().expect("no test panics with it held");
            if let Some(left) = gone.checked_sub(1) {
                *gone = left;
                return Ok(None);
            }
            locked_rows(&self.told).push((row.bytes.clone(), now));
            Ok(Some([subscriber.as_bytes(), &row.bytes].concat()))
        }
    }

    fn locked_rows(told: &Mutex<Vec<(Vec<u8>, u64)>>) -> MutexGuard<'_, Vec<(Vec<u8>, u64)>> {
        told.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// docs/adr/0153, D3 and D4: a subscriber is sent each row as it is told of the row's blobs, in a
    /// page and in a change alike; an exchange that names a value it holds whole is told of them again,
    /// which begins their leases again, though nothing is owed; and a row replaced under the read is
    /// read again, and no further than so often. Red if a row leaves as the changelog keeps it, if a
    /// client that only waits loses what it still shows, or if a value that names none is told of.
    #[test]
    fn a_row_leaves_as_its_subscriber_is_told_of_its_blobs() {
        use sce_rust_session_store::{Edit, Row as Kept, SessionStore, ValueWrite, Write};
        let store = MemoryStore::new();
        let wrote = |version: u64, board: &[u8]| {
            let lease = store.acquire("", "p", 10, 0).expect("a lease");
            let (boards, secrets) = ([Kept::new(b"k", board, &[])], [Kept::new(b"k", b"s", &[])]);
            let values = [("board", &boards), ("secret", &secrets)].map(|(value, rows)| {
                let edit = if version == 0 {
                    Edit::Start {
                        generation: &[3; 16],
                        rows,
                    }
                } else {
                    Edit::Change {
                        rows,
                        removed: &[],
                        markers: LISTED[0].markers(),
                    }
                };
                let of = Published { value, viewer: "" };
                ValueWrite { of, edit }
            });
            let write = Write {
                values: &values,
                ..Write::put(b"s", None, version, lease.fence)
            };
            store.write("", &write).expect("a write").version
        };
        let first = wrote(0, b"1");
        let noting = Arc::new(Noting {
            told: Mutex::default(),
            gone: 2.into(),
        });
        let values = PublishedValues::new(Arc::new(store.clone()));
        let served = Subscriptions {
            values: Arc::new(values.telling_blobs_by(Some(noting.clone()))),
            ..served(&store, KeyFrom::One)
        };
        let secret = Live {
            value: &LISTED[1],
            ..live(2, "", Cursor::Nothing)
        };
        let sent = |live: &[Live], now: u64| -> Vec<Vec<Row>> {
            let owes = served.owe(PHONE, live, 1_024, now).expect("a read");
            let values = owes.sessions.into_iter().flatten().flatten();
            let rows = values.map(|value| match value {
                Value::Reset(reset) => reset.rows,
                Value::Change(change) => change.moves.into_iter().flat_map(|m| m.rows).collect(),
                other => panic!("a row of neither: {other:?}"),
            });
            rows.filter(|rows| !rows.is_empty()).collect()
        };
        let told = || core::mem::take(&mut *locked_rows(&noting.told));
        assert_eq!(
            sent(&[live(1, "", Cursor::Nothing), secret], 5),
            [[wire_row(b"k", b"phone/a11")], [wire_row(b"k", b"s")]]
        );
        assert_eq!(told(), [(b"1".to_vec(), 5)]);

        let whole = |version| {
            let generation = [3; 16];
            [live(
                1,
                "",
                Cursor::Whole {
                    generation,
                    version,
                },
            )]
        };
        assert!(sent(&whole(first), 7).is_empty(), "nothing is owed");
        assert_eq!(told(), [(b"1".to_vec(), 7)]);

        wrote(first, b"2");
        assert_eq!(sent(&whole(first), 9), [[wire_row(b"k", b"phone/a12")]]);
        assert!(told().iter().all(|told| *told == (b"2".to_vec(), 9)));

        *noting.gone.lock().expect("no test panics with it held") = usize::MAX;
        assert!(served.owe(PHONE, &whole(first), 1_024, 9).is_err());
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
