// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A keyed pool bound to other keyed pools over the store (docs/adr/0182; its protocol is
//! docs/formal/StoreQueue.tla): the machines' sessions are kept in one store, and what a session
//! sends a peer bound over the store reaches the session of the peer it names through the queue of
//! the two machines.
//!
//! * **Sending is an append** (D2). A session's router holds what it sends such a peer as
//!   `<peer>/<key>` ([`store_session`](crate::peers::store_session)), the key read by the peer's
//!   keying when the send names the machine, or the one its origin names; the write that keeps the
//!   checkpoint that sent it appends it to the queue of the two ([`Write::queue`]), in its
//!   transaction, so an envelope is queued exactly when the state that sent it is kept, and is
//!   never released to a transport.
//! * **Receiving is the reader of the journals, reading a queue** (D3). [`Pool::read_queues`]
//!   reads, for each peer bound over the store, the queue from it to this machine with the reader
//!   module `reader` keeps for every stream a pool reads, and hands each envelope to the session
//!   its row names. The session keeps, for each queue by its sending machine, the position of the
//!   last envelope it took in, in its checkpoint ([`Checkpoint::queues`]), written with what that
//!   envelope did: one at or below it is a repeat, dropped.
//! * **A window bounds each queue** (D6). Every session's router takes a place in the window of
//!   the queue to a peer for each envelope it writes to one of the peer's sessions, and is refused
//!   at admit when it finds none; a durable write gives the places of what it appended to the
//!   queue's depth, and wakes the receiving machine's watcher (D7); a session dropped before a
//!   write appended what it sent gives its places back. The windows are the process's
//!   ([`Queues`]).
//! * **The sender is the row's** (D4). The store wrote the sending session, the key of the write
//!   that appended the row, beside the envelope; the session is told the envelope as sent by that
//!   session, whose origin `mesh://<machine>/<key>` a document answers.
//!
//! [`Write::queue`]: sce_rust_session_store::Write::queue
//! [`Checkpoint::queues`]: crate::checkpoint::Checkpoint::queues

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use std::sync::Arc;

use sce_rust_session_store::{Failure, Queue, QueueEntry, QueueStore};

use super::reader::{Item, Open, Reader, Stream};
use super::{hold, sync, Input, Pool, Receipt, SessionFactory};
use crate::checkpoint::{Checkpoint, EndpointSection};
use crate::endpoint::{Environment, Transport};
use crate::peers::{store_session_of, PeerLink};
use crate::queues::Queues;

/// The most envelopes one call of [`Pool::read_queues`] reads from each queue.
pub const QUEUE_PAGE: usize = 256;

/// The most envelopes the reader of one queue holds read and not yet taken in: a receiver that
/// cannot keep up stops the reading here, and nothing is dropped.
pub const QUEUE_WINDOW: usize = 4_096;

/// What a pool bound over the store keeps of its queues.
pub(super) struct QueueSide {
    /// The store the machine's sessions and their queues are kept in.
    pub(super) store: Arc<dyn QueueStore>,
    /// What the pools of the process bound over the store share: the windows of the queues.
    pub(super) queues: Arc<Queues>,
    /// The reader of the queue from each peer bound over the store, by the peer's name.
    pub(super) readers: sync::Mutex<BTreeMap<String, Reader<Entry>>>,
}

/// An envelope of a queue, as the session its row names is handed it.
pub(super) struct Queued {
    /// The machine that sent it: the queue's sending end.
    pub(super) from: String,
    /// The key of the session that sent it.
    pub(super) sender: String,
    pub(super) position: u64,
    pub(super) envelope: Vec<u8>,
    /// Settled once a durable checkpoint holds what the session made of it, or that it was a
    /// repeat; lost when the session is dropped before.
    pub(super) receipt: Receipt,
    /// Whether the inbox's bound counts it: not when it was handed past the bound to a session
    /// whose envelopes wait for the reader of the journals (docs/adr/0116, D5).
    pub(super) counted: bool,
}

/// What an envelope of a queue hands the session its row names, as the reader holds it until it
/// is taken in.
pub(super) struct Entry {
    from: String,
    sender: String,
    envelope: Vec<u8>,
}

impl Item for Entry {
    /// docs/adr/0182, D3: the position of its queue the checkpoint holds.
    fn taken_in(&self, checkpoint: &Checkpoint) -> u64 {
        checkpoint.queues.get(&self.from).copied().unwrap_or(0)
    }

    fn input(&self, position: u64, receipt: Receipt) -> Input {
        Input::Queued(Box::new(Queued {
            from: self.from.clone(),
            sender: self.sender.clone(),
            position,
            envelope: self.envelope.clone(),
            receipt,
            counted: true,
        }))
    }
}

/// The queue from one machine to this one, as its reader reads it.
struct Rows<'a> {
    store: &'a dyn QueueStore,
    queues: &'a Queues,
    queue: Queue<'a>,
}

impl Stream for Rows<'_> {
    type Row = QueueEntry;

    fn read_through(&self) -> Result<u64, Failure> {
        self.store.queue_read_through(self.queue)
    }

    fn after(&self, after: u64, limit: usize) -> Result<Vec<QueueEntry>, Failure> {
        self.store
            .queued(self.queue, after, limit)
            .map(|page| page.entries)
    }

    fn position(row: &QueueEntry) -> u64 {
        row.position
    }

    /// The store deletes what the mark passed, so the window of the queue, when this process
    /// sends on it too, counts it no more (D6).
    fn keep_read(&self, mark: u64) -> Result<u64, Failure> {
        let kept = self.store.keep_queue_read(self.queue, mark)?;
        self.queues.passed(self.store, self.queue);
        Ok(kept)
    }
}

/// An envelope a checkpoint holds for a session of a peer bound over the store, which the write
/// that keeps it appends to their queue (D2).
pub(super) struct Outgoing {
    /// The peer: the queue's receiving end.
    pub(super) receiver: String,
    /// The key of its session the envelope is for.
    pub(super) key: String,
    pub(super) envelope: Vec<u8>,
}

impl<F, T, E> Pool<F, T, E>
where
    F: SessionFactory<T, E>,
    T: Transport + 'static,
    E: Environment + Clone + 'static,
{
    /// The names of the peers the machine is bound to over the store.
    fn store_peers(&self) -> impl Iterator<Item = &'static str> {
        self.machine
            .peers
            .iter()
            .filter(|peer| matches!(peer.link, PeerLink::Store { .. }))
            .map(|peer| peer.name)
    }

    /// Read on in the queue from each peer bound over the store to this machine and hand each
    /// envelope to the session its row names (module `reader` says what makes each one take
    /// effect once): first what was handed and lost, then up to [`QUEUE_PAGE`] envelopes past
    /// the last one read, and keep each reader's mark in the store once it rose. The keys answered
    /// are the sessions to run. A pool bound over no store, or that is stopping, reads nothing.
    pub fn read_queues(&self) -> Vec<String> {
        let Some(side) = self.queue_side.as_ref() else {
            return Vec::new();
        };
        if self.stopping.load(core::sync::atomic::Ordering::SeqCst) {
            return Vec::new();
        }
        let mut readers = hold(&side.readers);
        let mut run = alloc::collections::BTreeSet::new();
        for from in self.store_peers() {
            let reader = readers.entry(from.to_string()).or_insert_with(Reader::new);
            let rows = Rows {
                store: &*side.store,
                queues: &side.queues,
                queue: Queue {
                    sender: from,
                    receiver: self.machine.name,
                },
            };
            run.extend(
                self.read_on(reader, &rows, QUEUE_PAGE, QUEUE_WINDOW, |row| {
                    Some(Open::new(
                        row.key.clone(),
                        Entry {
                            from: from.to_string(),
                            sender: row.sender.clone(),
                            envelope: row.envelope.clone(),
                        },
                    ))
                }),
            );
        }
        run.into_iter().collect()
    }

    /// Take out of `sections`, the endpoint sections of a checkpoint about to be written, what
    /// they hold for the sessions of peers bound over the store (D2): the write appends each to
    /// the queue of this machine and its peer, so the checkpoint holds nothing of it, and its
    /// restore releases nothing of it again.
    pub(super) fn outgoing(&self, sections: &mut [EndpointSection]) -> Vec<Outgoing> {
        if self.queue_side.is_none() {
            return Vec::new();
        }
        let peers: Vec<&str> = self.store_peers().collect();
        let mut outgoing = Vec::new();
        for section in sections {
            let mut kept = Vec::new();
            for unreleased in core::mem::take(&mut section.router.unreleased) {
                let session = store_session_of(&unreleased.peer)
                    .filter(|(receiver, _)| peers.contains(receiver))
                    .map(|(receiver, key)| (receiver.to_string(), key));
                match session {
                    Some((receiver, key)) => outgoing.push(Outgoing {
                        receiver,
                        key,
                        envelope: unreleased.envelope,
                    }),
                    None => kept.push(unreleased),
                }
            }
            section.router.unreleased = kept;
        }
        outgoing
    }

    /// A durable write appended `outgoing` (D6, D7): each queue holds what was appended to it, the
    /// places those envelopes took at admit are given back, and each receiving machine's watcher is
    /// told.
    pub(super) fn appended(&self, outgoing: &[Outgoing]) {
        if let Some(side) = self.queue_side.as_ref() {
            for (receiver, envelopes) in by_receiver(outgoing) {
                let queue = Queue {
                    sender: self.machine.name,
                    receiver,
                };
                side.queues.committed(queue, envelopes);
            }
        }
    }

    /// No write will append `outgoing`: the session that sent it was dropped, and the places it
    /// took are given back (D6).
    pub(super) fn unreserve_outgoing(&self, outgoing: &[Outgoing]) {
        if let Some(side) = self.queue_side.as_ref() {
            for (receiver, envelopes) in by_receiver(outgoing) {
                let queue = Queue {
                    sender: self.machine.name,
                    receiver,
                };
                side.queues.unreserve(queue, envelopes);
            }
        }
    }

    /// A session is dropped unsaved: give back, for each peer bound over the store, the places
    /// taken by what it sent the peer's sessions and no write appended, `held(peer)` of them
    /// (D6).
    pub(super) fn unreserve_held(&self, held: impl Fn(&str) -> usize) {
        if let Some(side) = self.queue_side.as_ref() {
            for receiver in self.store_peers() {
                let queue = Queue {
                    sender: self.machine.name,
                    receiver,
                };
                side.queues.unreserve(queue, held(receiver));
            }
        }
    }
}

/// How many of `outgoing` each receiving machine is sent.
fn by_receiver(outgoing: &[Outgoing]) -> BTreeMap<&str, usize> {
    let mut counted: BTreeMap<&str, usize> = BTreeMap::new();
    for envelope in outgoing {
        *counted.entry(envelope.receiver.as_str()).or_default() += 1;
    }
    counted
}

/// Join `store` to the store bindings of the process (D1): its identity is the one every pool of
/// the process bound over the store shares through `queues`. Refused, as the reason, when the
/// store does not answer it, or a pool joined another store first.
pub(super) fn join(store: &dyn QueueStore, queues: &Queues) -> Result<(), String> {
    let identity = store
        .identity()
        .map_err(|failure| alloc::format!("the store did not answer its identity: {failure}"))?;
    queues.join(&identity)
}
