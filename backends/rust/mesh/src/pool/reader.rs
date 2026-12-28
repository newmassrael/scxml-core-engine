// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reader of what a pool's sessions take in from the store, in the order of its positions:
//! the journals the machine follows (docs/adr/0114, D4; module `follow`). One reader reads one
//! [`Stream`]; what its rows are and what a session makes of one is the stream's [`Item`]. Its
//! protocol is docs/formal/EventJournal.tla, `Follow` with `CursorAtomic`.
//!
//! The reader reads its stream ([`Stream::after`]) in the order of its positions, up to the
//! horizon, and hands each row to the session its key names, as an input of the session's inbox
//! ([`Item::input`]). What decides that each row takes effect once is the session's, not the
//! reader's:
//!
//! * A session keeps, for each stream it reads, the position of the last row it took in, in its
//!   checkpoint ([`Item::taken_in`]), written with what that row did. A row at or below it is a
//!   repeat, dropped. A restore reads it back, so whatever the reader hands again after a crash
//!   takes effect once.
//! * The reader hands a session the rows of its key in the order of their positions, so a session
//!   that took a row took every one of its key below it: a row handed and lost (its session
//!   dropped before a durable checkpoint held it) is handed again before any later row of its key.
//!   Those handed behind it are lost with it (`Pool::rows_back`), and none is handed to a session
//!   the key no longer runs in while it is out.
//! * The reader's mark, kept in the store ([`Stream::keep_read`]), is the position through which
//!   every row it read was taken in by a durable checkpoint; a reader that starts reads on from it
//!   ([`Stream::read_through`]). A mark kept late repeats rows, which their sessions drop.
//! * A row of a key another process holds is that process's to hand: it is taken in once that
//!   session's stored checkpoint holds its position, and handed here once the lease runs out.
//! * A session that cannot keep up stops the reader: a session's inbox at `sessions.max_inbox`
//!   holds back the later rows of its key, a pool at `sessions.max_live` stops the reading, and
//!   the reader holds at most its window of rows not yet taken in. Nothing is dropped.
//!
//! A row the reader passes is handed to a session again only if it is still open: what a stream
//! makes of a row that can be handed to no session is the stream's to tell.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use sce_rust_session_store::Failure;

use super::{
    checkpoint, hold, lock, Fate, Full, Input, LoadError, Pool, PoolError, Receipt, Room,
    SessionFactory, Table,
};
use crate::checkpoint::Checkpoint;
use crate::endpoint::{Environment, Transport};

/// What one reader reads: rows in the order of their positions, up to the horizon, and the mark
/// the store keeps of the reader.
pub(super) trait Stream {
    /// A row as the store answers it.
    type Row;

    /// The mark the store keeps of the reader: where a reader that starts reads on from.
    fn read_through(&self) -> Result<u64, Failure>;

    /// At most `limit` rows past the position `after`, at or below the horizon, in the order of
    /// their positions.
    fn after(&self, after: u64, limit: usize) -> Result<Vec<Self::Row>, Failure>;

    /// The position of `row`.
    fn position(row: &Self::Row) -> u64;

    /// Keep that every row through `mark` was taken in, and answer the mark the store keeps.
    fn keep_read(&self, mark: u64) -> Result<u64, Failure>;
}

/// What a row hands the session its key names, as the reader holds it until it is taken in.
pub(super) trait Item {
    /// The position of the item's stream through which `checkpoint`, a stored checkpoint of the
    /// session, took its rows in; `0` when it took none.
    fn taken_in(&self, checkpoint: &Checkpoint) -> u64;

    /// The input the session of `pool` is handed for the row at `position`, which settles
    /// `receipt` once the session took it in or dropped it as a repeat, and counts toward the
    /// inbox's bound; or why it cannot be handed now, and is asked for again at the next call:
    /// [`Unhanded::StoreAway`] or [`Unhanded::NotNow`]. `placeless` is kept for the rows of one
    /// call: what a row could not be given is not given to a later one (docs/adr/0116, "Amendment
    /// of 2026-12-25").
    fn input<F, T, E>(
        &self,
        pool: &Pool<F, T, E>,
        position: u64,
        receipt: Receipt,
        placeless: &mut bool,
    ) -> Result<Input, Unhanded>
    where
        F: SessionFactory<T, E>,
        T: Transport + 'static,
        E: Environment + Clone + 'static;
}

/// A row the reader read and has not seen taken in.
pub(super) struct Open<I> {
    /// The key of the session it is for.
    key: String,
    /// What it hands that session.
    item: I,
    /// Its last hand-out; `None` while it is to be handed out.
    handed: Option<Handed>,
}

impl<I> Open<I> {
    /// A row read for the session `key`, not handed out yet.
    pub(super) fn new(key: String, item: I) -> Self {
        Self {
            key,
            item,
            handed: None,
        }
    }
}

/// The last hand-out of an open row.
struct Handed {
    /// What tells whether the session took the row in.
    receipt: Receipt,
    /// The serial of the inbox the row was put in, as it was then.
    inbox: u64,
}

/// What a reader holds between its calls.
pub(super) struct Reader<I> {
    /// Whether the mark the store keeps was read.
    started: bool,
    /// The position of the last row read.
    read: u64,
    /// The mark the store keeps of the reader.
    kept: u64,
    /// The rows read and not yet taken in, by position.
    open: BTreeMap<u64, Open<I>>,
}

impl<I> Reader<I> {
    pub(super) fn new() -> Self {
        Self {
            started: false,
            read: 0,
            kept: 0,
            open: BTreeMap::new(),
        }
    }

    /// The mark the store keeps of the reader, as it last answered.
    pub(super) fn kept(&self) -> u64 {
        self.kept
    }

    /// The position through which every row read was taken in.
    fn mark(&self) -> u64 {
        self.open
            .keys()
            .next()
            .map_or(self.read, |first| first.saturating_sub(1))
    }
}

/// What one call of [`Pool::read_on`] decided so far.
struct Pass {
    /// The keys of the sessions it handed a row to, which the host runs.
    run: BTreeSet<String>,
    /// The keys whose later rows wait behind one not handed now.
    held: BTreeSet<String>,
    /// For each key with a row out, the serial of the inbox its last one went to: a later row of
    /// the key goes into that inbox, still under that serial, or waits.
    out: BTreeMap<String, u64>,
    /// The pool holds its most sessions, and none can be dropped to make room.
    full: bool,
    /// The store was away for a row of this call, and the next would wait as long: neither
    /// another row nor the mark is asked for (docs/adr/0248, D4).
    away: bool,
    /// Whether a row of this call was refused a place its hand-out needs ([`Item::input`]).
    placeless: bool,
}

impl Pass {
    fn new() -> Self {
        Self {
            run: BTreeSet::new(),
            held: BTreeSet::new(),
            out: BTreeMap::new(),
            full: false,
            away: false,
            placeless: false,
        }
    }

    /// Whether the call hands no further row.
    fn over(&self) -> bool {
        self.full || self.away
    }
}

/// Why a row was not put in the inbox of its session.
pub(super) enum Unhanded {
    /// A bound of what the pool holds in memory.
    Full(Full),
    /// The store was away: when a session was to be saved to make room for the row's, or when it
    /// was asked for what the row's input needs ([`Item::input`]).
    StoreAway,
    /// Its item has no input yet, for a reason of its own ([`Item::input`]).
    NotNow,
    /// An earlier row of its key is out in an inbox the key no longer has, or whose rows were
    /// taken back since: the row waits until that one is settled or lost.
    Moved,
}

impl<F, T, E> Pool<F, T, E>
where
    F: SessionFactory<T, E>,
    T: Transport + 'static,
    E: Environment + Clone + 'static,
{
    /// Read on in `stream` with `reader` and hand each row to the session its key names (the
    /// module documentation says what makes each row take effect once): first what was handed
    /// and lost, then up to `page` rows past the last one read while the reader holds fewer than
    /// `window` not taken in, each opened by `open` (`None` for a row no session is handed,
    /// which the reader passes), and keep the reader's mark in the store once it rose. Answers
    /// the keys of the sessions it handed a row to, which the host runs. A call the store was away
    /// for ends there, and the next goes on from the rows it read (docs/adr/0248, D4).
    pub(super) fn read_on<S, I>(
        &self,
        reader: &mut Reader<I>,
        stream: &S,
        page: usize,
        window: usize,
        mut open: impl FnMut(&S::Row) -> Option<Open<I>>,
    ) -> BTreeSet<String>
    where
        S: Stream,
        I: Item,
    {
        if !reader.started {
            match stream.read_through() {
                Ok(mark) => {
                    reader.read = mark;
                    reader.kept = mark;
                    reader.started = true;
                }
                Err(failure) => {
                    self.error(PoolError::Store { key: None, failure });
                    return BTreeSet::new();
                }
            }
        }
        // What the sessions took in since the last call is passed; what they lost is to be
        // handed again.
        reader.open.retain(|_, open| {
            match open.handed.as_ref().map(|handed| handed.receipt.fate()) {
                Some(Fate::Settled) => return false,
                // Fenced and refused, like lost, took nothing of the row in; a row a reader reads is
                // never an instance's nor a client's request, so neither reaches it, and it is
                // handed again either way.
                Some(Fate::Lost | Fate::Answered | Fate::Fenced { .. }) => open.handed = None,
                Some(Fate::Pending) | None => {}
            }
            true
        });
        let mut pass = Pass::new();
        let waiting: Vec<u64> = reader.open.keys().copied().collect();
        for position in waiting {
            if pass.over() {
                break;
            }
            self.hand(reader, position, &mut pass);
        }
        if !pass.over() && reader.open.len() < window {
            match stream.after(reader.read, page) {
                Ok(rows) => {
                    for row in rows {
                        if pass.over() || reader.open.len() >= window {
                            break;
                        }
                        let position = S::position(&row);
                        reader.read = position;
                        if let Some(opened) = open(&row) {
                            reader.open.insert(position, opened);
                            self.hand(reader, position, &mut pass);
                        }
                    }
                }
                Err(failure) => pass.away = self.away(None, failure).is_some(),
            }
        }
        // A mark kept late repeats rows, which their sessions drop.
        let mark = reader.mark();
        if !pass.away && mark > reader.kept {
            match stream.keep_read(mark) {
                Ok(kept) => reader.kept = kept,
                Err(failure) => self.error(PoolError::Store { key: None, failure }),
            }
        }
        pass.run
    }

    /// Hand the row at `position` to the session of its key, unless an earlier row of the key
    /// waits, it is out already, its key is held by another process, its item cannot be handed
    /// now ([`Item::input`]), or there is no room: in the order of the positions of each key, as
    /// the module says.
    fn hand<I: Item>(&self, reader: &mut Reader<I>, position: u64, pass: &mut Pass) {
        let Some(open) = reader.open.get(&position) else {
            return;
        };
        let key = open.key.clone();
        if let Some(Handed { inbox, .. }) = &open.handed {
            // Out: the key's later rows follow it into its inbox, or wait until its receipt is
            // settled or lost.
            pass.out.insert(key, *inbox);
            return;
        }
        if pass.held.contains(&key) {
            return;
        }
        if self.held_elsewhere(&key) {
            // The other process hands it; it is taken in once that session's stored checkpoint
            // holds its position.
            match self.stored_position(&key, &open.item) {
                Some(taken) if taken >= position => {
                    reader.open.remove(&position);
                }
                Some(_) => {
                    pass.held.insert(key);
                }
                None => pass.away = true,
            }
            return;
        }
        let receipt = Receipt::new(Fate::Pending);
        let input = open
            .item
            .input(self, position, receipt.clone(), &mut pass.placeless);
        let posted = input.and_then(|input| {
            let after = input.awaited();
            self.post_read(&key, input, pass.out.get(&key).copied())
                .map(|inbox| (inbox, after))
        });
        match posted {
            Ok((inbox, after)) => {
                // Noted once it waits in its inbox, before the host runs its session, as an
                // envelope received is (docs/adr/0116, D5).
                if let Some(after) = after {
                    hold(&self.awaiting).insert((after, key.clone()));
                }
                if let Some(open) = reader.open.get_mut(&position) {
                    open.handed = Some(Handed { receipt, inbox });
                }
                pass.out.insert(key.clone(), inbox);
                pass.run.insert(key);
            }
            Err(Unhanded::NotNow | Unhanded::Moved | Unhanded::Full(Full::Inbox)) => {
                pass.held.insert(key);
            }
            Err(Unhanded::Full(Full::Live | Full::Stopping)) => pass.full = true,
            Err(Unhanded::StoreAway) => pass.away = true,
        }
    }

    /// Put `input`, a row a reader read, in the inbox of the session `key` within the pool's
    /// bounds, making room as an envelope's post does, and answer the serial of the inbox it was
    /// put in: when `after` is given, the serial of the inbox an earlier row of the key is out in,
    /// only if the key's inbox still has that serial, judged under the one lock of the table the
    /// post is made under, so that no row of a key reaches a session before an earlier one. A
    /// serial is never given again, and an inbox takes a new one as its rows are taken back
    /// (`Pool::rows_back`), so neither a session the key runs in again, in a slot made since, nor
    /// the next one of the same slot is read as the one the earlier row went to.
    fn post_read(&self, key: &str, input: Input, after: Option<u64>) -> Result<u64, Unhanded> {
        let mut input = input;
        let mut room_made = false;
        loop {
            if self.stopping.load(core::sync::atomic::Ordering::SeqCst) {
                return Err(Unhanded::Full(Full::Stopping));
            }
            let mut table = hold(&self.table);
            if let Some(after) = after {
                let same = table
                    .get(key)
                    .is_some_and(|current| hold(&current.inbox).serial == after);
                if !same {
                    return Err(Unhanded::Moved);
                }
            }
            match self.post_in(&mut table, key, input) {
                Ok(slot) => return Ok(hold(&slot.inbox).serial),
                Err((back, Full::Inbox)) => return self.post_past_waiting(&table, key, back),
                Err((back, Full::Live)) if !room_made => {
                    drop(table);
                    match self.make_room() {
                        Room::Made => {}
                        Room::Full => return Err(Unhanded::Full(Full::Live)),
                        Room::StoreAway(_) => return Err(Unhanded::StoreAway),
                    }
                    room_made = true;
                    input = back;
                }
                Err((_, full)) => return Err(Unhanded::Full(full)),
            }
        }
    }

    /// Put `input`, a row its session's inbox had no room for, in the inbox of the session `key`
    /// in `table`, the pool's table locked, when an envelope of that inbox waits for the reader
    /// of the journals to pass a position (docs/adr/0116, D5): the inbox's bound does not count
    /// it, since the mark that envelope waits for may wait for it, and the session takes it past
    /// what waits. The reader's window bounds what is handed so. Otherwise it waits, as any row
    /// of a full inbox does. Answers the serial of the inbox it was put in.
    fn post_past_waiting(
        &self,
        table: &Table<F::Machine, T, E>,
        key: &str,
        input: Input,
    ) -> Result<u64, Unhanded> {
        let Some(slot) = table.get(key) else {
            return Err(Unhanded::Full(Full::Inbox));
        };
        let mut inbox = hold(&slot.inbox);
        if !inbox.waits_on_reader(self.read_mark()) {
            return Err(Unhanded::Full(Full::Inbox));
        }
        let mut input = input;
        input.uncount();
        inbox.tell(input);
        Ok(inbox.serial)
    }

    /// Whether another process holds the lease on `key` now.
    fn held_elsewhere(&self, key: &str) -> bool {
        let now = self.wall_now();
        lock(&self.deferred)
            .get(&self.store.indexed(key))
            .is_some_and(|until| *until > now)
    }

    /// The position of the stream of `item` through which the stored checkpoint of `key` took
    /// its rows in; `0` when the store holds none, or one it or this core cannot read, and `None`
    /// when the store was away.
    fn stored_position<I: Item>(&self, key: &str, item: &I) -> Option<u64> {
        match checkpoint::last(&*self.store, key) {
            Ok(last) => Some(last.map_or(0, |checkpoint| item.taken_in(&checkpoint))),
            Err(LoadError::Store(failure)) => match self.away(Some(key), failure) {
                Some(_) => None,
                None => Some(0),
            },
            Err(unreadable @ LoadError::Unreadable { .. }) => {
                self.error(PoolError::NotBuilt {
                    key: key.to_string(),
                    reason: unreadable.to_string(),
                });
                Some(0)
            }
        }
    }
}
