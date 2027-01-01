// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where the sessions of two machines of one store send to each other: the queue of a store
//! binding (ADR 0182, decisions D1 to D4 and D6; its protocol is docs/formal/StoreQueue.tla).
//!
//! A **queue** is one per store binding in one direction: the machine whose sessions send and the
//! machine whose sessions receive ([`Queue`]). A **row** of it is an envelope, its **position**,
//! the **sending session** and the **receiving key**. The store decides what makes a queue one:
//!
//! * **A row exists exactly when the checkpoint that sent it does** (D2). A session's envelopes
//!   are appended by the write that keeps its checkpoint ([`Write::queue`]), judged by the same
//!   fence and version and kept in the same transaction, so a write the store refuses leaves none
//!   of its rows and no position a reader could see.
//! * **The sender is the write's session, never a field a writer chose** (D4). The queue's sending
//!   machine is the machine of the handle the write is made through ([`SessionStore::machine`]),
//!   and the row's sending key is the key the write names, whose lease and fence the write was
//!   judged under: no session appends a row as another.
//! * **The receiving key is written by the sender** (D2): the reader routes a row by it and never
//!   reads the envelope to do so.
//! * **Positions are one sequence of each queue**, given as the journal's are (module `rules`):
//!   each above every position the queue gave before, none twice, after a crash or a deletion
//!   either; a store that gave the last position there is refuses what would need another
//!   ([`NoPositionLeft`](crate::NoPositionLeft)).
//! * **A reader is told how far it may read** (ADR 0114, D3): every read answers the queue's
//!   **horizon** ([`QueuePage::horizon`]), at or below which nothing can still become visible, and
//!   no read answers a row above it.
//! * **The mark** (D3): the position through which the receiving machine has taken in every row by
//!   a durable checkpoint of the row's key ([`QueueStore::keep_queue_read`]). It only rises, it is
//!   refused above the horizon, and the rows at or below it are deleted in the transaction that
//!   keeps it, so a queue holds only what is not yet taken in, which is its **depth**
//!   ([`QueueStore::queue_depth`], the window's count of D6).
//! * **One store is one identity** (D1): a store draws an identity when it is first made, and
//!   every handle on it answers that one ([`QueueStore::identity`]), so a pool given two handles
//!   of two stores tells before anything is sent.
//! * **Nothing else is changed.** The one replacement is of an envelope's bytes, made only from the
//!   bytes held, every other field kept ([`QueueStore::reseal_queued`]): how a store that seals what
//!   it keeps seals them again under its active key (ADR 0109, D8).
//!
//! * [`crate::MemoryStore`] keeps the queues in the process, beside its sessions.
//! * `SqliteStore` (feature `sqlite`) keeps them in the session store's file (layout 16).
//! * [`crate::queue_conformance`] is what every implementation is held to.
//!
//! [`Write::queue`]: crate::Write::queue

use std::error::Error;
use std::fmt;

use crate::journal::FactData;
use crate::values::Address;
use crate::{Failure, SessionStore};

/// What names a queue: the machine whose sessions send on it and the machine whose sessions
/// receive from it, the two ends of one store binding in one direction (ADR 0182, D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Queue<'a> {
    /// The machine whose sessions append to it.
    pub sender: &'a str,
    /// The machine whose sessions take its rows in.
    pub receiver: &'a str,
}

impl Queue<'_> {
    /// The name, owned.
    pub fn to_name(self) -> QueueName {
        QueueName {
            sender: self.sender.to_string(),
            receiver: self.receiver.to_string(),
        }
    }
}

/// What names a queue, owned.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QueueName {
    pub sender: String,
    pub receiver: String,
}

impl QueueName {
    /// The name, borrowed: what a read of the queue is asked by.
    pub fn queue(&self) -> Queue<'_> {
        Queue {
            sender: &self.sender,
            receiver: &self.receiver,
        }
    }
}

/// One envelope a write appends to a queue ([`Write::queue`](crate::Write::queue)). The queue's
/// sending machine is the machine of the handle the write is made through, and the row's sending
/// session the key the write names: neither is a field here (ADR 0182, D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enqueue<'a> {
    /// The machine whose session receives it: the queue is the one from the write's machine to
    /// this one.
    pub receiver: &'a str,
    /// The receiving key: the session of `receiver` the reader hands the envelope to.
    pub key: &'a str,
    /// The envelope's bytes, or what makes them once the row's position is known, as a fact's are
    /// made (a store that seals what it keeps binds a row to its queue and its position).
    pub envelope: FactData<'a>,
    /// The addresses of the blobs the envelope names (ADR 0153, D3): its row holds a grant of each
    /// until the reader has kept what it read.
    pub blobs: &'a [Address],
}

/// Where an [`Enqueue`] was kept: its receiving machine and key, and its position in the queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queued {
    pub receiver: String,
    pub key: String,
    pub position: u64,
}

/// A row of a queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntry {
    /// Its place in the queue, above every position the queue gave before it; never `0`.
    pub position: u64,
    /// The key of the session whose write appended it: with the queue's sending machine, the
    /// sending session (ADR 0182, D4).
    pub sender: String,
    /// The receiving key the sender wrote.
    pub key: String,
    /// When it was appended, in milliseconds since the Unix epoch: the moment of the write.
    pub at_ms: u64,
    /// The envelope's bytes, which the store keeps and never reads, or, in a store that wraps
    /// another and seals what it keeps (ADR 0109, D8), their sealed record.
    pub envelope: Vec<u8>,
}

/// What a read of a queue answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuePage {
    /// The rows, in the order of their positions, at most as many as the read's limit and none
    /// above the horizon. A page shorter than its limit is the last one up to the horizon.
    pub entries: Vec<QueueEntry>,
    /// The position at or below which nothing can still become visible in the queue, when the
    /// read was made. It never falls.
    pub horizon: u64,
}

/// The refusal of a session store that keeps no queue: what it answers, as
/// [`WriteError::Failed`](crate::WriteError::Failed), a write that appends to one, which it would
/// otherwise lose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoQueue;

impl fmt::Display for NoQueue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the store keeps no queue, so it keeps no write that appends to one (ADR 0182)")
    }
}

impl Error for NoQueue {}

/// A session store that keeps the queues of store bindings. See the module documentation for what
/// it keeps and why.
///
/// A row is appended by [`SessionStore::write`] and [`SessionStore::write_many`]; what is here
/// reads a queue, keeps its mark and tells the store's identity. Every method is one transaction.
/// A handle may be shared between threads, and handles on one store may live in several
/// processes when the implementation says so (`SqliteStore`'s do).
pub trait QueueStore: SessionStore {
    /// The identity the store drew when it was first made (ADR 0182, D1): the same through every
    /// handle on the store, after a restart either, and another for another store. A pool checks
    /// that the handles it is given of two machines answer one.
    fn identity(&self) -> Result<String, Failure>;

    /// The rows of `queue` past the position `after` and at or below the horizon, in the order of
    /// their positions: how a receiving pool reads it, its cursor the position of the last row it
    /// handed.
    fn queued(&self, queue: Queue<'_>, after: u64, limit: usize) -> Result<QueuePage, Failure>;

    /// How many rows `queue` holds: those above its mark, which no durable checkpoint of their
    /// keys has taken in (ADR 0182, D6).
    fn queue_depth(&self, queue: Queue<'_>) -> Result<u64, Failure>;

    /// The mark of `queue`, as its receiving machine last kept it
    /// ([`QueueStore::keep_queue_read`]); `0` for a queue whose mark was never kept. A receiving
    /// pool reads on from here when it starts.
    fn queue_read_through(&self, queue: Queue<'_>) -> Result<u64, Failure>;

    /// Keep that every row of `queue` through `position` was taken in by a durable checkpoint of
    /// its key, delete the rows at or below the mark kept, and answer it: the greater of
    /// `position` and the mark kept before, since what was taken in stays taken in.
    ///
    /// Refused ([`PastHorizon`](crate::PastHorizon)) when `position` is above the horizon: a row
    /// can still appear at or below it.
    fn keep_queue_read(&self, queue: Queue<'_>, position: u64) -> Result<u64, Failure>;

    /// At most `limit` of the queues the store holds a row or a mark of, in the order of their
    /// names (the sender, then the receiver, each by its UTF-8 bytes), each after `after` when it
    /// is given: how a pass over every row (the re-seal of ADR 0109, D8) reads them a page at a
    /// time.
    fn queues_after(
        &self,
        after: Option<Queue<'_>>,
        limit: usize,
    ) -> Result<Vec<QueueName>, Failure>;

    /// Replace the envelope of the row of `queue` at `position` with `envelope` when it is
    /// `held`, every other field kept, and answer whether it did: `false`, writing nothing, when
    /// the queue holds no such row or its envelope is another. This is how a store that seals what
    /// it keeps seals an envelope again under its active key (ADR 0109, D8).
    fn reseal_queued(
        &self,
        queue: Queue<'_>,
        position: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queue_is_named_by_its_sender_and_then_its_receiver() {
        let first = Queue {
            sender: "a",
            receiver: "z",
        };
        let second = Queue {
            sender: "b",
            receiver: "a",
        };
        assert!(first < second, "the sender orders first");
        assert_eq!(first.to_name().queue(), first);
        assert_eq!(
            QueueName {
                sender: "a".to_string(),
                receiver: "z".to_string()
            },
            first.to_name()
        );
    }

    #[test]
    fn a_store_that_keeps_no_queue_says_so() {
        assert!(NoQueue.to_string().contains("ADR 0182"), "{}", NoQueue);
    }
}
