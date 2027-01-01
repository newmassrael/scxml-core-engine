// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every implementation of [`QueueStore`] is held to (ADR 0182; module
//! [`queue`](crate::queue)).
//!
//! The contract is the documentation of [`QueueStore`] and of [`Write::queue`]; these functions are
//! that documentation as histories with the answers a store must give, and the store's side of
//! docs/formal/StoreQueue.tla among them. The two stores of this crate run them
//! (`tests/every_queue_store_keeps_one_contract.rs`), a sealing store runs them over both, and a
//! store written elsewhere runs the same functions from its own `#[test]`s, as with
//! [`crate::conformance`].
//!
//! * [`a_row_is_made_by_its_senders_write_or_not_at_all`] (D2): a write's envelopes are kept with
//!   it, in order, each in the queue of its receiver, and a write the store refuses leaves none of
//!   them and no position a reader sees.
//! * [`a_rows_sender_is_the_session_that_wrote_it`] (D4): the queue's sending machine is the
//!   handle's and the row's sending key the write's, a removal's included.
//! * [`a_batch_queues_item_by_item`]: a batch appends the envelopes of each write it keeps, and
//!   none of a write it refuses.
//! * [`a_reader_waits_for_a_lower_position_still_open`] (D3): a transaction that took its
//!   position and commits after one of a higher position is not passed, nor marked past, for a
//!   store that can be made to do it ([`QueueHarness::begin`]).
//! * [`a_page_is_resumed_where_it_ended`] (D3): reads are pages up to the horizon, resumed from
//!   the last row of the one before.
//! * [`the_mark_only_rises_and_takes_what_it_passed`] (D3, D6): the mark is kept per queue, only
//!   rises, is refused above the horizon, and the rows at or below it are gone, from the depth too;
//!   no position is given again after them.
//! * [`one_store_is_one_identity`] (D1): every handle of one store answers one identity, and
//!   another store another.
//! * [`a_write_stopped_partway_leaves_its_state_and_its_rows_or_neither`]: a write that fails at
//!   any point leaves neither its state nor a row, for every handle opened after.
//! * [`an_envelope_is_kept_with_the_bytes_made_for_its_position`]: bytes made at a row's position
//!   are the bytes it keeps.
//! * [`an_envelope_is_replaced_only_from_what_it_holds`] (ADR 0109, D8): a row's envelope is
//!   replaced only from the bytes it holds, every other field kept.
//! * [`queues_are_listed_by_their_names`]: every queue with a row or a mark is listed once, a page
//!   at a time, by its sender and then its receiver.
//!
//! Each function needs a harness whose store holds nothing when it starts. The clock is the one
//! the functions give; nothing here waits on time. A failed expectation panics, as a test's does.
//! The functions are themselves held to a store that keeps the contract out of the order of its
//! positions and to stores that break it, which they must refuse (this module's own tests).

use std::sync::{Mutex, PoisonError};

use crate::batch::{Batched, Committed, Decided};
use crate::journal::{AtPosition, FactData};
use crate::journal_conformance::{Commit, Forced};
use crate::outbox::{Write, Written};
use crate::queue::{Enqueue, Queue, QueueEntry, QueueName, QueuePage, QueueStore, Queued};
use crate::{Conflict, Failure, Lease, SessionStore, Stored, WriteError, LATEST_MOMENT};

/// A point of a write at which a harness can make its store fail: see [`QueueHarness::faults`].
pub struct Fault<'a> {
    /// Where, for the message of a failed expectation.
    pub at: &'static str,
    /// Make every write that appends fail there from here on.
    pub set: Box<dyn Fn() + 'a>,
    /// Stop.
    pub clear: Box<dyn Fn() + 'a>,
}

/// What gives the functions of this module their store.
pub trait QueueHarness {
    type Store: QueueStore;

    /// Another handle on the one store this harness holds, of the machine `machine`
    /// ([`SessionStore::machine`]): it sees everything every other handle wrote. For a store in a
    /// database, a connection of its own, as a second process would have.
    fn handle(&self, machine: &str) -> Self::Store;

    /// Begin the transaction of `write` to the session of `machine` that `key` names, up to
    /// where its envelopes have taken their positions, and answer what commits it, as
    /// [`JournalHarness::begin`](crate::journal_conformance::JournalHarness::begin) does for
    /// facts: between the two, other writes of the store are made and commit, with higher
    /// positions. What is answered and dropped without being called is a writer that is gone.
    ///
    /// `None`, as it stands, is "not applicable": the store writes one transaction at a time, so
    /// its positions are committed in their order.
    fn begin<'a>(&'a self, machine: &'a str, key: &'a str, write: Write<'a>) -> Option<Commit<'a>> {
        let _ = (machine, key, write);
        None
    }

    /// The points inside a write at which this harness can make its store fail, as a medium that
    /// fails there would: for a store in a database, one for each row a write that queues writes.
    /// None, as it stands, beside the failure every store is put through (an envelope whose bytes
    /// cannot be made).
    fn faults(&self) -> Vec<Fault<'_>> {
        Vec::new()
    }
}

/// The machine whose sessions send.
const SENDER: &str = "rooms";
/// The machine whose sessions receive.
const RECEIVER: &str = "view";
/// A third machine, which receives too.
const THIRD: &str = "audit";

/// The queue from [`SENDER`] to [`RECEIVER`].
const TO_VIEW: Queue<'static> = Queue {
    sender: SENDER,
    receiver: RECEIVER,
};

/// An envelope of `data` for the session `key` of `receiver`.
fn to<'a>(receiver: &'a str, key: &'a str, data: &'a [u8]) -> Enqueue<'a> {
    Enqueue {
        receiver,
        key,
        envelope: FactData::Bytes(data),
        blobs: &[],
    }
}

/// A write that keeps `state` from `version` and queues `queue` at `now_ms`.
fn sends<'a>(
    state: &'a [u8],
    version: u64,
    fence: u64,
    queue: &'a [Enqueue<'a>],
    now_ms: u64,
) -> Write<'a> {
    Write {
        queue,
        now_ms,
        ..Write::put(state, None, version, fence)
    }
}

fn lease(store: &impl SessionStore, key: &str) -> Lease {
    store
        .acquire(key, "a", LATEST_MOMENT, 0)
        .expect("a lease on a key no one else holds")
}

/// What `page`, a read past `after` of at most `limit` rows, holds, held to what every such read
/// answers: rows whose positions rise, each past `after` and none above the horizon.
fn checked(page: QueuePage, after: u64, limit: usize) -> QueuePage {
    let mut last = after;
    for entry in &page.entries {
        assert!(
            entry.position > last,
            "position {} after {last}",
            entry.position
        );
        assert!(
            entry.position <= page.horizon,
            "position {} above the horizon, {}",
            entry.position,
            page.horizon
        );
        last = entry.position;
    }
    assert!(page.entries.len() <= limit, "a page past its limit");
    page
}

/// A page of `queue` past `after`.
fn page(store: &impl QueueStore, queue: Queue<'_>, after: u64, limit: usize) -> QueuePage {
    let read = store
        .queued(queue, after, limit)
        .expect("a read the store could not make");
    checked(read, after, limit)
}

/// Every row of `queue` a reader may read.
fn all(store: &impl QueueStore, queue: Queue<'_>) -> Vec<QueueEntry> {
    page(store, queue, 0, usize::MAX).entries
}

/// The envelopes of `entries`, as text.
fn texts(entries: &[QueueEntry]) -> Vec<String> {
    entries
        .iter()
        .map(|entry| String::from_utf8_lossy(&entry.envelope).into_owned())
        .collect()
}

/// The receiving keys of `entries`.
fn keys(entries: &[QueueEntry]) -> Vec<&str> {
    entries.iter().map(|entry| entry.key.as_str()).collect()
}

/// The horizon of `queue`.
fn horizon(store: &impl QueueStore, queue: Queue<'_>) -> u64 {
    page(store, queue, 0, 0).horizon
}

fn depth(store: &impl QueueStore, queue: Queue<'_>) -> u64 {
    store
        .queue_depth(queue)
        .expect("a depth the store could not read")
}

fn read(store: &impl SessionStore, key: &str) -> Option<Stored> {
    store.get(key).expect("a read the store could not make")
}

fn conflict<T: std::fmt::Debug>(result: Result<T, WriteError>) -> Conflict {
    match result {
        Err(WriteError::Conflict(conflict)) => conflict,
        other => panic!("a write that should have been refused gave {other:?}"),
    }
}

/// What a kept write of a batch answered.
fn written(decided: &Decided) -> &Written {
    match decided {
        Ok(Committed::Written(written)) => written,
        other => panic!("an item that should have been written gave {other:?}"),
    }
}

/// An envelope whose bytes cannot be made, as one longer than a store's cipher seals cannot: a
/// failure of its own write, which says nothing of the next ([`Failure::refused`]).
struct CannotBeMade;

impl AtPosition for CannotBeMade {
    fn bytes(&self, _: u64) -> Result<Vec<u8>, Failure> {
        Err(Failure::refused("the bytes cannot be made"))
    }
}

/// An envelope whose bytes say the position they were made for, and which keeps what it was
/// asked.
struct Stamped(Mutex<Vec<u64>>);

impl AtPosition for Stamped {
    fn bytes(&self, position: u64) -> Result<Vec<u8>, Failure> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(position);
        Ok(format!("made at {position}").into_bytes())
    }
}

/// D2: the envelopes of a write are kept with it, each in the queue from the write's machine to
/// its receiver, in the order given, at the write's moment, and the write answers where each was
/// kept; a write the store refuses, for its version or for its fence, leaves none of them, and no
/// position a reader sees: the next row is above every one before it. A write that gives no
/// envelope queues nothing. Red if a store keeps a row of a refused write, or keeps the rows of
/// two receivers in one queue.
pub fn a_row_is_made_by_its_senders_write_or_not_at_all(harness: &impl QueueHarness) {
    let store = harness.handle(SENDER);
    assert!(
        all(&store, TO_VIEW).is_empty(),
        "a queue nothing was sent on"
    );
    assert_eq!(horizon(&store, TO_VIEW), 0, "the horizon of an empty queue");
    let held = lease(&store, "k");
    let queue = [
        to(RECEIVER, "r1", b"one"),
        to(THIRD, "a1", b"elsewhere"),
        to(RECEIVER, "r2", b"two"),
    ];
    let first = store
        .write("k", &sends(b"one", 0, held.fence, &queue, 1_000))
        .expect("a first write that queues");
    let entries = all(&store, TO_VIEW);
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert!(
        entries[0].position >= 1,
        "a position is never 0: {entries:?}"
    );
    let kept = |position: u64, key: &str, envelope: &[u8]| QueueEntry {
        position,
        sender: "k".to_string(),
        key: key.to_string(),
        at_ms: 1_000,
        envelope: envelope.to_vec(),
    };
    assert_eq!(
        entries,
        vec![
            kept(entries[0].position, "r1", b"one"),
            kept(entries[1].position, "r2", b"two"),
        ],
        "each envelope as it was given, in the order given"
    );
    let third = Queue {
        sender: SENDER,
        receiver: THIRD,
    };
    let elsewhere = all(&store, third);
    assert_eq!(
        texts(&elsewhere),
        ["elsewhere"],
        "the queue of another receiver"
    );
    assert_eq!(
        first.queued,
        vec![
            Queued {
                receiver: RECEIVER.to_string(),
                key: "r1".to_string(),
                position: entries[0].position,
            },
            Queued {
                receiver: THIRD.to_string(),
                key: "a1".to_string(),
                position: elsewhere[0].position,
            },
            Queued {
                receiver: RECEIVER.to_string(),
                key: "r2".to_string(),
                position: entries[1].position,
            },
        ],
        "where each envelope was kept, in the order given"
    );
    assert!(
        first.appended.is_empty(),
        "a write that appends to no outbox"
    );

    let refused = [to(RECEIVER, "r3", b"refused")];
    assert_eq!(
        conflict(store.write("k", &sends(b"stale", 0, held.fence, &refused, 1_100))),
        Conflict::Version {
            expected: 0,
            current: first.version
        }
    );
    let taken = lease(&store, "k");
    assert_eq!(
        conflict(store.write(
            "k",
            &sends(b"fenced", first.version, held.fence, &refused, 1_100)
        )),
        Conflict::Fence {
            presented: held.fence,
            current: Some(taken.fence)
        }
    );
    assert_eq!(
        conflict(store.write(
            "other",
            &sends(b"unleased", 0, taken.fence, &refused, 1_100)
        )),
        Conflict::Fence {
            presented: taken.fence,
            current: None
        }
    );
    assert_eq!(
        all(&harness.handle(RECEIVER), TO_VIEW),
        entries,
        "a refused write left a row"
    );
    assert_eq!(depth(&store, TO_VIEW), 2);

    let none = store
        .write(
            "k",
            &sends(b"no envelope", first.version, taken.fence, &[], 1_200),
        )
        .expect("a write that queues nothing");
    assert!(none.queued.is_empty(), "{none:?}");
    store
        .put("k", b"no queue", None, none.version, taken.fence)
        .expect("a write that says nothing of the queue");
    assert_eq!(
        all(&store, TO_VIEW),
        entries,
        "a write of no envelope queued one"
    );

    let next = [to(RECEIVER, "r1", b"three")];
    let version = read(&store, "k").expect("the session").version;
    store
        .write("k", &sends(b"three", version, taken.fence, &next, 1_300))
        .expect("a write after the refused ones");
    let after = all(&store, TO_VIEW);
    assert_eq!(texts(&after), ["one", "two", "three"]);
    assert!(
        after[2].position > after[1].position,
        "a position given again: {after:?}"
    );
    assert_eq!(horizon(&store, TO_VIEW), after[2].position);
}

/// D4: the sending machine of a row's queue is the machine of the handle the write is made
/// through, and its sending key the key the write names, a removal's as well; the queues of two
/// directions of one pair of machines are two. Red if a store names a queue by its receiver alone,
/// or takes the sender from anything but the write.
pub fn a_rows_sender_is_the_session_that_wrote_it(harness: &impl QueueHarness) {
    let rooms = harness.handle(SENDER);
    let view = harness.handle(RECEIVER);
    let (room, viewed) = (lease(&rooms, "k"), lease(&view, "k"));
    let to_view = [to(RECEIVER, "v", b"from rooms")];
    let version = rooms
        .write("k", &sends(b"s", 0, room.fence, &to_view, 1_000))
        .expect("a write of rooms")
        .version;
    let back = [to(SENDER, "k", b"from view")];
    view.write("k", &sends(b"s", 0, viewed.fence, &back, 1_000))
        .expect("a write of view");
    let to_rooms = Queue {
        sender: RECEIVER,
        receiver: SENDER,
    };
    let sent = all(&view, TO_VIEW);
    assert_eq!(texts(&sent), ["from rooms"], "the queue from rooms to view");
    assert_eq!(sent[0].sender, "k");
    let returned = all(&rooms, to_rooms);
    assert_eq!(
        texts(&returned),
        ["from view"],
        "the queue from view to rooms"
    );
    assert_eq!(returned[0].sender, "k");

    let other = lease(&rooms, "other");
    let from_other = [to(RECEIVER, "v", b"from other")];
    rooms
        .write("other", &sends(b"s", 0, other.fence, &from_other, 1_100))
        .expect("a write of another session of rooms");
    let last = [to(RECEIVER, "v", b"last words")];
    let removal = Write {
        queue: &last,
        now_ms: 1_200,
        ..Write::delete(version, room.fence)
    };
    let removed = rooms.write("k", &removal).expect("a removal that queues");
    assert_eq!(removed.version, 0, "a removal answers no version");
    assert_eq!(read(&rooms, "k"), None);
    let sent = all(&view, TO_VIEW);
    assert_eq!(
        sent.iter()
            .map(|entry| (entry.sender.as_str(), entry.envelope.as_slice()))
            .collect::<Vec<_>>(),
        [
            ("k", b"from rooms".as_slice()),
            ("other", b"from other".as_slice()),
            ("k", b"last words".as_slice()),
        ],
        "each row's sender is the session whose write appended it"
    );
    assert_eq!(sent[2].at_ms, 1_200);
}

/// A batch appends the envelopes of each write it keeps, in the batch's order, and none of a write
/// it refuses; a key written twice in one batch queues the envelopes of both.
pub fn a_batch_queues_item_by_item(harness: &impl QueueHarness) {
    let store = harness.handle(SENDER);
    let kept = lease(&store, "kept");
    let fenced = lease(&store, "fenced");
    let (first, refused, second) = (
        [to(RECEIVER, "r", b"first")],
        [to(RECEIVER, "r", b"refused")],
        [to(RECEIVER, "r", b"second")],
    );
    let decided = store
        .write_many(&[
            Batched::Write {
                key: "kept",
                write: sends(b"one", 0, kept.fence, &first, 1_000),
            },
            Batched::Write {
                key: "fenced",
                write: sends(b"x", 0, fenced.fence + 1_000, &refused, 1_000),
            },
            Batched::Write {
                key: "kept",
                write: sends(b"two", 0, kept.fence, &refused, 1_000),
            },
        ])
        .expect("a batch");
    assert_eq!(decided.len(), 3);
    let version = written(&decided[0]).version;
    assert!(
        matches!(
            decided[1],
            Err(WriteError::Conflict(Conflict::Fence { .. }))
        ),
        "{:?}",
        decided[1]
    );
    assert!(
        matches!(
            decided[2],
            Err(WriteError::Conflict(Conflict::Version { .. }))
        ),
        "an item judged without the one before it: {:?}",
        decided[2]
    );
    let decided = store
        .write_many(&[Batched::Write {
            key: "kept",
            write: sends(b"two", version, kept.fence, &second, 1_100),
        }])
        .expect("a second batch");
    let queued = &written(&decided[0]).queued;
    let entries = all(&harness.handle(RECEIVER), TO_VIEW);
    assert_eq!(texts(&entries), ["first", "second"]);
    assert_eq!(
        queued,
        &vec![Queued {
            receiver: RECEIVER.to_string(),
            key: "r".to_string(),
            position: entries[1].position,
        }]
    );
}

/// D3: two transactions that took their positions in one queue in one order and commit in the
/// other. While the one of the lower position is open, no read answers the higher, though it
/// committed, and no mark is kept past the lower; once the lower commits, both are read, in the
/// order of their positions, by a reader that went on from its cursor. A transaction that took a
/// position and is refused leaves a gap the horizon passes, and so does one whose writer is gone
/// before it commits. [`Forced::NotApplicable`] for a store that writes one transaction at a time.
pub fn a_reader_waits_for_a_lower_position_still_open(harness: &impl QueueHarness) -> Forced {
    const NOW: u64 = 5_000;
    let store = harness.handle(SENDER);
    let (low, high) = (lease(&store, "low"), lease(&store, "high"));
    let first = [to(RECEIVER, "r", b"before both")];
    let before_both = lease(&store, "before");
    store
        .write("before", &sends(b"b", 0, before_both.fence, &first, NOW))
        .expect("a write before both");
    let begin_at = horizon(&store, TO_VIEW);

    let of_low = [to(RECEIVER, "r", b"low")];
    let Some(commit_low) = harness.begin(SENDER, "low", sends(b"low", 0, low.fence, &of_low, NOW))
    else {
        return Forced::NotApplicable;
    };
    let of_high = [to(RECEIVER, "r", b"high")];
    store
        .write("high", &sends(b"high", 0, high.fence, &of_high, NOW))
        .expect("a write made and committed while the other is open");

    let reader = harness.handle(RECEIVER);
    let while_open = page(&reader, TO_VIEW, begin_at, usize::MAX);
    assert!(
        while_open.entries.is_empty(),
        "a read passed a lower position still open: {:?}",
        while_open.entries
    );
    let marked = reader.keep_queue_read(TO_VIEW, while_open.horizon + 1);
    assert!(
        marked.is_err(),
        "a mark was kept above a lower position still open: {marked:?}"
    );

    commit_low().expect("the transaction of the lower position commits");
    assert_eq!(
        texts(&page(&reader, TO_VIEW, begin_at, usize::MAX).entries),
        ["low", "high"],
        "a reader that waited reads both, the lower position first; another order is a harness \
         that did not begin the transaction it committed"
    );

    // A transaction that took its position and is refused at its commit.
    let of_refused = [to(RECEIVER, "r", b"refused")];
    let commit_refused = harness
        .begin(
            SENDER,
            "low",
            sends(b"stale", 0, low.fence, &of_refused, NOW),
        )
        .expect("a harness that began one transaction begins another");
    let version = read(&store, "high").map_or(0, |stored| stored.version);
    let of_next = [to(RECEIVER, "r", b"next")];
    store
        .write("high", &sends(b"next", version, high.fence, &of_next, NOW))
        .expect("a write committed while the one to be refused is open");
    assert!(
        matches!(
            commit_refused(),
            Err(WriteError::Conflict(Conflict::Version { .. }))
        ),
        "a transaction made from a version that is not the session's is refused at its commit"
    );
    assert_eq!(
        texts(&page(&reader, TO_VIEW, begin_at, usize::MAX).entries),
        ["low", "high", "next"],
        "the horizon passes the position a refused transaction took"
    );

    // A transaction whose writer is gone before it commits.
    let of_gone = [to(RECEIVER, "r", b"gone")];
    drop(
        harness
            .begin(SENDER, "low", sends(b"gone", 0, low.fence, &of_gone, NOW))
            .expect("a harness that began one transaction begins another"),
    );
    let version = read(&store, "high").map_or(0, |stored| stored.version);
    let of_last = [to(RECEIVER, "r", b"last")];
    store
        .write("high", &sends(b"last", version, high.fence, &of_last, NOW))
        .expect("a write committed after the writer of another is gone");
    assert_eq!(
        texts(&page(&reader, TO_VIEW, begin_at, usize::MAX).entries),
        ["low", "high", "next", "last"],
        "the horizon passes the position of a transaction whose writer is gone"
    );
    let top = horizon(&reader, TO_VIEW);
    assert_eq!(
        reader
            .keep_queue_read(TO_VIEW, top)
            .expect("a mark at the horizon"),
        top
    );
    assert!(
        all(&reader, TO_VIEW).is_empty(),
        "a mark at the horizon left a row"
    );
    Forced::Yes
}

/// D3: a queue is read a page at a time up to its horizon, each resumed from the last row of the
/// one before, and a read from the horizon answers nothing; one handle reads what another queued.
pub fn a_page_is_resumed_where_it_ended(harness: &impl QueueHarness) {
    let writer = harness.handle(SENDER);
    let reader = harness.handle(RECEIVER);
    let held = lease(&writer, "k");
    let data: Vec<String> = (1..=5).map(|n| format!("envelope {n}")).collect();
    let queue: Vec<Enqueue<'_>> = data
        .iter()
        .map(|each| to(RECEIVER, "r", each.as_bytes()))
        .collect();
    writer
        .write("k", &sends(b"s", 0, held.fence, &queue, 1_000))
        .expect("a write of five envelopes");
    let mut cursor = 0;
    let mut taken: Vec<QueueEntry> = Vec::new();
    loop {
        let read = page(&reader, TO_VIEW, cursor, 2);
        let short = read.entries.len() < 2;
        if let Some(last) = read.entries.last() {
            cursor = last.position;
        }
        taken.extend(read.entries);
        if short {
            break;
        }
    }
    assert_eq!(texts(&taken), data, "every row once, in order");
    assert_eq!(cursor, horizon(&reader, TO_VIEW));
    assert!(
        page(&reader, TO_VIEW, cursor, 8).entries.is_empty(),
        "a read from the horizon"
    );
    assert!(page(&reader, TO_VIEW, u64::MAX, 8).entries.is_empty());
}

/// D3, D6: the mark of a queue is `0` until it is kept, is kept per queue and read through any
/// handle, never falls, is refused above the horizon and then changes nothing, and once kept the
/// rows at or below it are gone: from every read and from the depth, which counts what is above it.
/// No position is given again after a row is gone. Red if a store keeps a row the mark passed, or
/// lowers a mark.
pub fn the_mark_only_rises_and_takes_what_it_passed(harness: &impl QueueHarness) {
    let writer = harness.handle(SENDER);
    let reader = harness.handle(RECEIVER);
    assert_eq!(
        reader
            .queue_read_through(TO_VIEW)
            .expect("a read of a mark"),
        0,
        "a queue whose mark was never kept"
    );
    let held = lease(&writer, "k");
    let queue = [
        to(RECEIVER, "r1", b"one"),
        to(RECEIVER, "r2", b"two"),
        to(RECEIVER, "r1", b"three"),
        to(THIRD, "a", b"elsewhere"),
    ];
    let version = writer
        .write("k", &sends(b"s", 0, held.fence, &queue, 1_000))
        .expect("a write that queues")
        .version;
    let entries = all(&reader, TO_VIEW);
    assert_eq!(depth(&reader, TO_VIEW), 3);
    let second = entries[1].position;
    assert_eq!(
        reader
            .keep_queue_read(TO_VIEW, second)
            .expect("a mark below the horizon"),
        second
    );
    assert_eq!(
        keys(&all(&reader, TO_VIEW)),
        ["r1"],
        "the rows the mark passed are gone"
    );
    assert_eq!(texts(&all(&writer, TO_VIEW)), ["three"]);
    assert_eq!(
        depth(&writer, TO_VIEW),
        1,
        "the depth counts what is above the mark"
    );
    assert_eq!(
        reader
            .keep_queue_read(TO_VIEW, entries[0].position)
            .expect("a lower mark"),
        second,
        "a mark fell"
    );
    assert_eq!(
        harness
            .handle(SENDER)
            .queue_read_through(TO_VIEW)
            .expect("a read of a mark"),
        second,
        "a mark is the store's, read through any handle"
    );
    let third = Queue {
        sender: SENDER,
        receiver: THIRD,
    };
    assert_eq!(
        reader.queue_read_through(third).expect("a read of a mark"),
        0,
        "a mark is its queue's own"
    );
    assert_eq!(depth(&reader, third), 1, "a mark took another queue's row");

    let top = horizon(&reader, TO_VIEW);
    assert_eq!(top, entries[2].position);
    let past = reader.keep_queue_read(TO_VIEW, top + 1);
    assert!(past.is_err(), "a mark above the horizon was kept: {past:?}");
    assert_eq!(
        reader
            .queue_read_through(TO_VIEW)
            .expect("a read of a mark"),
        second,
        "a refused mark changed what was kept"
    );
    assert_eq!(depth(&reader, TO_VIEW), 1, "a refused mark took a row");
    let never = Queue {
        sender: THIRD,
        receiver: SENDER,
    };
    assert!(
        reader.keep_queue_read(never, 1).is_err(),
        "a mark on a queue that gave no position"
    );

    assert_eq!(
        reader
            .keep_queue_read(TO_VIEW, top)
            .expect("a mark at the horizon"),
        top
    );
    assert!(all(&reader, TO_VIEW).is_empty(), "every row was taken in");
    assert_eq!(depth(&reader, TO_VIEW), 0);
    assert_eq!(
        horizon(&reader, TO_VIEW),
        top,
        "a deletion moved the horizon"
    );
    let next = [to(RECEIVER, "r2", b"four")];
    writer
        .write("k", &sends(b"s", version, held.fence, &next, 1_100))
        .expect("a write after every row was taken in");
    let after = all(&reader, TO_VIEW);
    assert_eq!(texts(&after), ["four"]);
    assert!(
        after[0].position > top,
        "position {} given again after the mark {top}",
        after[0].position
    );
}

/// D1: every handle of one store, of any machine, answers one identity, the same after another
/// handle is opened; `another`, a store of its own, answers another. Red if a store draws its
/// identity per handle, or two stores draw one.
pub fn one_store_is_one_identity(harness: &impl QueueHarness, another: &impl QueueHarness) {
    let first = harness
        .handle(SENDER)
        .identity()
        .expect("the identity of a store");
    assert!(!first.is_empty(), "an empty identity");
    assert_eq!(
        harness.handle(RECEIVER).identity().expect("the identity"),
        first,
        "two handles of one store, of two machines"
    );
    let held = lease(&harness.handle(SENDER), "k");
    let queue = [to(RECEIVER, "r", b"one")];
    harness
        .handle(SENDER)
        .write("k", &sends(b"s", 0, held.fence, &queue, 1_000))
        .expect("a write that queues");
    assert_eq!(
        harness.handle(SENDER).identity().expect("the identity"),
        first,
        "a write moved the identity"
    );
    assert_ne!(
        another.handle(SENDER).identity().expect("the identity"),
        first,
        "two stores of one identity"
    );
}

/// A write whose envelope cannot be made fails and leaves nothing of itself, and a write that
/// fails at any point the harness can make it fail leaves neither its state nor a row, for every
/// handle opened after; once nothing fails, the same write is kept whole.
pub fn a_write_stopped_partway_leaves_its_state_and_its_rows_or_neither(
    harness: &impl QueueHarness,
) {
    let store = harness.handle(SENDER);
    let held = lease(&store, "k");
    let opened = [to(RECEIVER, "r", b"opened")];
    let mut version = store
        .write("k", &sends(b"one", 0, held.fence, &opened, 1_000))
        .expect("a session")
        .version;
    let (state, entries) = (read(&store, "k"), all(&store, TO_VIEW));
    let unmade = [
        to(RECEIVER, "r", b"made"),
        Enqueue {
            envelope: FactData::AtPosition(&CannotBeMade),
            ..to(RECEIVER, "r", b"")
        },
    ];
    assert!(
        matches!(
            store.write("k", &sends(b"two", version, held.fence, &unmade, 2_000)),
            Err(WriteError::Failed(_))
        ),
        "a write whose envelope could not be made"
    );
    for handle in [&store, &harness.handle(SENDER)] {
        assert_eq!(
            (read(handle, "k"), all(handle, TO_VIEW)),
            (state.clone(), entries.clone()),
            "a write whose envelope could not be made left something of itself"
        );
    }
    drop(store);

    for fault in harness.faults() {
        let store = harness.handle(SENDER);
        let before = (read(&store, "k"), all(&store, TO_VIEW));
        let queue = [to(RECEIVER, "r", b"first"), to(RECEIVER, "r", b"second")];
        let write = sends(b"next", version, held.fence, &queue, 3_000);
        (fault.set)();
        assert!(
            matches!(store.write("k", &write), Err(WriteError::Failed(_))),
            "a write that fails at {} was answered otherwise",
            fault.at
        );
        // The process that made it goes, and another opens the store.
        drop(store);
        (fault.clear)();
        let store = harness.handle(SENDER);
        assert_eq!(
            (read(&store, "k"), all(&store, TO_VIEW)),
            before,
            "a write that failed at {} left its state or a row",
            fault.at
        );
        version = store
            .write("k", &write)
            .expect("the same write once nothing fails")
            .version;
        assert_eq!(
            texts(&all(&store, TO_VIEW)[before.1.len()..]),
            ["first", "second"],
            "the write made again after it failed at {}",
            fault.at
        );
    }
}

/// The bytes an envelope makes for its position are the bytes its row keeps, and it is asked for
/// the position the row has.
pub fn an_envelope_is_kept_with_the_bytes_made_for_its_position(harness: &impl QueueHarness) {
    let store = harness.handle(SENDER);
    let held = lease(&store, "k");
    let stamped = Stamped(Mutex::new(Vec::new()));
    let made = Enqueue {
        envelope: FactData::AtPosition(&stamped),
        ..to(RECEIVER, "r", b"")
    };
    let queue = [made, to(RECEIVER, "r", b"given"), made];
    store
        .write("k", &sends(b"s", 0, held.fence, &queue, 1_000))
        .expect("a write of envelopes made at their positions");
    let entries = all(&store, TO_VIEW);
    let expected = |at: usize| format!("made at {}", entries[at].position);
    assert_eq!(
        texts(&entries),
        [expected(0), "given".to_string(), expected(2)]
    );
    let asked = stamped.0.lock().unwrap_or_else(PoisonError::into_inner);
    for at in [0, 2] {
        assert!(
            asked.contains(&entries[at].position),
            "asked for {asked:?}, kept at {}",
            entries[at].position
        );
    }
}

/// ADR 0109, D8: a row's envelope is replaced only from the bytes it holds, every other field kept:
/// a replacement made from bytes another one already replaced writes nothing, and so does one of a
/// row the mark took.
pub fn an_envelope_is_replaced_only_from_what_it_holds(harness: &impl QueueHarness) {
    let store = harness.handle(SENDER);
    let held = lease(&store, "k");
    let queue = [to(RECEIVER, "r1", b"one"), to(RECEIVER, "r2", b"two")];
    store
        .write("k", &sends(b"s", 0, held.fence, &queue, 1_000))
        .expect("two rows");
    let before = all(&store, TO_VIEW);
    let at = before[1].position;
    let replace = |queue: Queue<'_>, position: u64, from: &[u8], to: &[u8]| {
        store
            .reseal_queued(queue, position, from, to)
            .expect("a replacement the store could make or refuse")
    };
    assert!(
        !replace(TO_VIEW, at, b"other bytes", b"two again"),
        "replaced from bytes the row does not hold"
    );
    assert!(
        !replace(TO_VIEW, at + 1, b"two", b"two again"),
        "no row there"
    );
    assert!(!replace(TO_VIEW, 0, b"two", b"two again"), "no row is at 0");
    assert!(!replace(TO_VIEW, u64::MAX, b"two", b"two again"));
    let other = Queue {
        sender: RECEIVER,
        receiver: SENDER,
    };
    assert!(
        !replace(other, at, b"two", b"two again"),
        "another queue's row"
    );
    assert!(replace(TO_VIEW, at, b"two", b"two again"));
    assert!(
        !replace(TO_VIEW, at, b"two", b"stale"),
        "a replacement made from bytes already replaced is refused"
    );
    assert_eq!(
        all(&harness.handle(RECEIVER), TO_VIEW),
        vec![
            before[0].clone(),
            QueueEntry {
                envelope: b"two again".to_vec(),
                ..before[1].clone()
            }
        ],
        "every other field is kept"
    );
    store
        .keep_queue_read(TO_VIEW, before[0].position)
        .expect("a mark");
    assert!(
        !replace(TO_VIEW, before[0].position, b"one", b"one again"),
        "a row the mark took"
    );
}

/// Every queue with a row or a kept mark is listed once, in the order of its sender and then its
/// receiver, a page at a time, each after the last of the page before.
pub fn queues_are_listed_by_their_names(harness: &impl QueueHarness) {
    let rooms = harness.handle(SENDER);
    let view = harness.handle(RECEIVER);
    assert!(
        rooms
            .queues_after(None, 8)
            .expect("a listing of queues")
            .is_empty(),
        "a store nothing was sent in"
    );
    let (room, viewed) = (lease(&rooms, "k"), lease(&view, "k"));
    let from_rooms = [to(THIRD, "a", b"x"), to(RECEIVER, "v", b"y")];
    let from_view = [to(SENDER, "k", b"z")];
    rooms
        .write("k", &sends(b"s", 0, room.fence, &from_rooms, 1_000))
        .expect("a write of rooms");
    view.write("k", &sends(b"s", 0, viewed.fence, &from_view, 1_000))
        .expect("a write of view");
    let name = |sender: &str, receiver: &str| QueueName {
        sender: sender.to_string(),
        receiver: receiver.to_string(),
    };
    let every = vec![
        name(SENDER, THIRD),
        name(SENDER, RECEIVER),
        name(RECEIVER, SENDER),
    ];
    assert_eq!(
        rooms.queues_after(None, 8).expect("a listing of queues"),
        every
    );
    let mut paged: Vec<QueueName> = Vec::new();
    loop {
        let after = paged.last().cloned();
        let page = view
            .queues_after(after.as_ref().map(QueueName::queue), 2)
            .expect("a page of queues");
        if page.is_empty() {
            break;
        }
        assert!(page.len() <= 2, "a page past its limit");
        paged.extend(page);
    }
    assert_eq!(paged, every, "every queue once, a page at a time");
    let top = horizon(&rooms, TO_VIEW);
    view.keep_queue_read(TO_VIEW, top).expect("a mark");
    assert_eq!(
        rooms.queues_after(None, 8).expect("a listing of queues"),
        every,
        "a queue whose rows were taken keeps its mark"
    );
}

/// The kit held to a store whose transactions commit out of the order of their positions: one that
/// keeps the contract, which it must accept, and ones that break it, each in one way, which it must
/// refuse.
#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::{Arc, MutexGuard};
    use std::thread;

    use super::*;
    use crate::{moment, AcquireError, Due, LeaseError, MemoryStore, PastHorizon};

    /// How a store breaks the contract, if it does.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Breach {
        None,
        /// Its horizon is the last position it gave, whatever is still open below it.
        ReadsToItsHead,
        /// A mark is kept above the horizon.
        MarksAboveItsHorizon,
        /// The transaction of a writer that is gone stays open.
        LeavesAnAbandonedTransactionOpen,
        /// The rows of a write refused at its commit are kept.
        KeepsARefusedRow,
        /// The rows a mark passed are kept.
        KeepsWhatTheMarkPassed,
    }

    /// A queue's head: the last position given, the positions of transactions that began and have
    /// not ended, and the mark.
    #[derive(Default)]
    struct Head {
        last: u64,
        open: BTreeSet<u64>,
        mark: u64,
    }

    #[derive(Default)]
    struct Positions {
        heads: BTreeMap<QueueName, Head>,
        rows: BTreeMap<(QueueName, u64), QueueEntry>,
    }

    /// A store that gives a row its position as its transaction begins and makes it visible as it
    /// commits, as one over the sequence of a database server does: its sessions a store in memory,
    /// its queues its own.
    #[derive(Clone)]
    struct PositionsAtBegin {
        sessions: MemoryStore,
        positions: Arc<Mutex<Positions>>,
        breach: Breach,
    }

    impl PositionsAtBegin {
        fn positions(&self) -> MutexGuard<'_, Positions> {
            self.positions
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        }

        fn horizon(&self, head: Option<&Head>) -> u64 {
            let Some(head) = head else {
                return 0;
            };
            if self.breach == Breach::ReadsToItsHead {
                return head.last;
            }
            head.open.first().map_or(head.last, |lowest| lowest - 1)
        }

        /// The positions the envelopes of `write` take as its transaction begins.
        fn begin(&self, write: &Write<'_>) -> Vec<(QueueName, u64)> {
            let mut positions = self.positions();
            write
                .queue
                .iter()
                .map(|enqueue| {
                    let queue = Queue {
                        sender: self.sessions.machine(),
                        receiver: enqueue.receiver,
                    }
                    .to_name();
                    let head = positions.heads.entry(queue.clone()).or_default();
                    head.last += 1;
                    head.open.insert(head.last);
                    (queue, head.last)
                })
                .collect()
        }

        /// Commit the transaction that took `positions`: its rows become visible, or it is refused
        /// and they never do.
        fn commit(
            &self,
            key: &str,
            write: &Write<'_>,
            positions: &[(QueueName, u64)],
        ) -> Result<Written, WriteError> {
            let mut held = self.positions();
            let committed = self.committed(&mut held, key, write, positions);
            for (queue, position) in positions {
                if let Some(head) = held.heads.get_mut(queue) {
                    head.open.remove(position);
                }
            }
            committed
        }

        fn committed(
            &self,
            held: &mut Positions,
            key: &str,
            write: &Write<'_>,
            positions: &[(QueueName, u64)],
        ) -> Result<Written, WriteError> {
            let rows = write
                .queue
                .iter()
                .zip(positions)
                .map(|(enqueue, (queue, position))| {
                    Ok((
                        queue.clone(),
                        QueueEntry {
                            position: *position,
                            sender: key.to_string(),
                            key: enqueue.key.to_string(),
                            at_ms: moment(write.now_ms),
                            envelope: enqueue.envelope.at(*position)?.into_owned(),
                        },
                    ))
                })
                .collect::<Result<Vec<(QueueName, QueueEntry)>, Failure>>()?;
            let written = self.sessions.write(
                key,
                &Write {
                    queue: &[],
                    ..*write
                },
            );
            if written.is_ok() || self.breach == Breach::KeepsARefusedRow {
                for (queue, entry) in rows {
                    held.rows.insert((queue, entry.position), entry);
                }
            }
            let written = written?;
            Ok(Written {
                queued: positions
                    .iter()
                    .zip(write.queue)
                    .map(|((queue, position), enqueue)| Queued {
                        receiver: queue.receiver.clone(),
                        key: enqueue.key.to_string(),
                        position: *position,
                    })
                    .collect(),
                ..written
            })
        }

        /// The rows of `queue` held, in order.
        fn rows_of<'a>(
            held: &'a Positions,
            queue: &'a QueueName,
        ) -> impl Iterator<Item = &'a QueueEntry> + 'a {
            held.rows
                .iter()
                .filter(move |((of, _), _)| of == queue)
                .map(|(_, entry)| entry)
        }
    }

    impl SessionStore for PositionsAtBegin {
        fn machine(&self) -> &str {
            self.sessions.machine()
        }

        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            SessionStore::get(&self.sessions, key)
        }

        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            let positions = self.begin(write);
            // Another transaction may take positions and commit in between.
            thread::yield_now();
            self.commit(key, write, &positions)
        }

        fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
            self.sessions.due_before(ms, limit)
        }

        fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
            self.sessions.indexed_after(after, limit)
        }

        fn acquire(
            &self,
            key: &str,
            owner: &str,
            ttl_ms: u64,
            now_ms: u64,
        ) -> Result<Lease, AcquireError> {
            self.sessions.acquire(key, owner, ttl_ms, now_ms)
        }

        fn renew(
            &self,
            key: &str,
            fence: u64,
            ttl_ms: u64,
            now_ms: u64,
        ) -> Result<Lease, LeaseError> {
            self.sessions.renew(key, fence, ttl_ms, now_ms)
        }

        fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
            self.sessions.release(key, fence)
        }
    }

    impl QueueStore for PositionsAtBegin {
        fn identity(&self) -> Result<String, Failure> {
            self.sessions.identity()
        }

        fn queued(&self, queue: Queue<'_>, after: u64, limit: usize) -> Result<QueuePage, Failure> {
            let held = self.positions();
            let name = queue.to_name();
            let horizon = self.horizon(held.heads.get(&name));
            Ok(QueuePage {
                entries: Self::rows_of(&held, &name)
                    .filter(|entry| entry.position > after && entry.position <= horizon)
                    .take(limit)
                    .cloned()
                    .collect(),
                horizon,
            })
        }

        fn queue_depth(&self, queue: Queue<'_>) -> Result<u64, Failure> {
            let held = self.positions();
            let name = queue.to_name();
            Ok(Self::rows_of(&held, &name).count() as u64)
        }

        fn queue_read_through(&self, queue: Queue<'_>) -> Result<u64, Failure> {
            Ok(self
                .positions()
                .heads
                .get(&queue.to_name())
                .map_or(0, |head| head.mark))
        }

        fn keep_queue_read(&self, queue: Queue<'_>, position: u64) -> Result<u64, Failure> {
            let mut held = self.positions();
            let name = queue.to_name();
            let horizon = self.horizon(held.heads.get(&name));
            if position > horizon && self.breach != Breach::MarksAboveItsHorizon {
                return Err(Failure::refused(PastHorizon {
                    asked: position,
                    horizon,
                }));
            }
            let head = held.heads.entry(name.clone()).or_default();
            head.mark = head.mark.max(position);
            let mark = head.mark;
            if self.breach != Breach::KeepsWhatTheMarkPassed {
                held.rows.retain(|(of, at), _| *of != name || *at > mark);
            }
            Ok(mark)
        }

        fn queues_after(
            &self,
            after: Option<Queue<'_>>,
            limit: usize,
        ) -> Result<Vec<QueueName>, Failure> {
            let after = after.map(Queue::to_name);
            Ok(self
                .positions()
                .heads
                .keys()
                .filter(|name| after.as_ref().is_none_or(|after| *name > after))
                .take(limit)
                .cloned()
                .collect())
        }

        fn reseal_queued(
            &self,
            queue: Queue<'_>,
            position: u64,
            held: &[u8],
            envelope: &[u8],
        ) -> Result<bool, Failure> {
            Ok(
                match self.positions().rows.get_mut(&(queue.to_name(), position)) {
                    Some(entry) if entry.envelope == held => {
                        entry.envelope = envelope.to_vec();
                        true
                    }
                    _ => false,
                },
            )
        }
    }

    /// A transaction that began, ended when its writer is gone.
    struct Began {
        store: PositionsAtBegin,
        positions: Vec<(QueueName, u64)>,
    }

    impl Drop for Began {
        fn drop(&mut self) {
            if self.store.breach == Breach::LeavesAnAbandonedTransactionOpen {
                return;
            }
            let mut held = self.store.positions();
            for (queue, position) in &self.positions {
                if let Some(head) = held.heads.get_mut(queue) {
                    head.open.remove(position);
                }
            }
        }
    }

    struct OutOfOrder(PositionsAtBegin);

    impl QueueHarness for OutOfOrder {
        type Store = PositionsAtBegin;

        fn handle(&self, machine: &str) -> PositionsAtBegin {
            PositionsAtBegin {
                sessions: self.0.sessions.of_machine(machine),
                ..self.0.clone()
            }
        }

        fn begin<'a>(
            &'a self,
            machine: &'a str,
            key: &'a str,
            write: Write<'a>,
        ) -> Option<Commit<'a>> {
            let store = self.handle(machine);
            let positions = store.begin(&write);
            let began = Began { store, positions };
            Some(Box::new(move || {
                began.store.commit(key, &write, &began.positions)
            }))
        }
    }

    fn broken(breach: Breach) -> OutOfOrder {
        OutOfOrder(PositionsAtBegin {
            sessions: MemoryStore::new(),
            positions: Arc::default(),
            breach,
        })
    }

    macro_rules! accepts {
        ($($case:ident),* $(,)?) => {
            $(
                #[test]
                fn $case() {
                    super::$case(&broken(Breach::None));
                }
            )*
        };
    }

    accepts!(
        a_row_is_made_by_its_senders_write_or_not_at_all,
        a_rows_sender_is_the_session_that_wrote_it,
        a_batch_queues_item_by_item,
        a_page_is_resumed_where_it_ended,
        the_mark_only_rises_and_takes_what_it_passed,
        a_write_stopped_partway_leaves_its_state_and_its_rows_or_neither,
        an_envelope_is_kept_with_the_bytes_made_for_its_position,
        an_envelope_is_replaced_only_from_what_it_holds,
        queues_are_listed_by_their_names,
    );

    #[test]
    fn one_store_is_one_identity_is_accepted() {
        one_store_is_one_identity(&broken(Breach::None), &broken(Breach::None));
    }

    #[test]
    fn a_reader_that_waits_for_the_horizon_is_accepted() {
        assert_eq!(
            a_reader_waits_for_a_lower_position_still_open(&broken(Breach::None)),
            Forced::Yes,
            "the fake was not made to commit out of the order of its positions"
        );
    }

    #[test]
    #[should_panic(expected = "a read passed a lower position still open")]
    fn a_store_that_reads_to_its_head_is_refused() {
        a_reader_waits_for_a_lower_position_still_open(&broken(Breach::ReadsToItsHead));
    }

    #[test]
    #[should_panic(expected = "a mark was kept above a lower position still open")]
    fn a_store_that_marks_above_its_horizon_is_refused() {
        a_reader_waits_for_a_lower_position_still_open(&broken(Breach::MarksAboveItsHorizon));
    }

    #[test]
    #[should_panic(
        expected = "the horizon passes the position of a transaction whose writer is gone"
    )]
    fn a_store_that_leaves_an_abandoned_transaction_open_is_refused() {
        a_reader_waits_for_a_lower_position_still_open(&broken(
            Breach::LeavesAnAbandonedTransactionOpen,
        ));
    }

    #[test]
    #[should_panic(expected = "a refused write left a row")]
    fn a_store_that_keeps_a_refused_row_is_refused() {
        super::a_row_is_made_by_its_senders_write_or_not_at_all(&broken(Breach::KeepsARefusedRow));
    }

    #[test]
    #[should_panic(expected = "the rows the mark passed are gone")]
    fn a_store_that_keeps_what_the_mark_passed_is_refused() {
        super::the_mark_only_rises_and_takes_what_it_passed(&broken(
            Breach::KeepsWhatTheMarkPassed,
        ));
    }
}
