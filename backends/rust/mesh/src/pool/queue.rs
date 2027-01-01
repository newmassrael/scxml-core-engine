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
//! * **An envelope waits for the position it carries, or is refused by the session it was sent to**
//!   (docs/adr/0116, D5, and its "Amendment of 2026-12-25"), where the machine names the field a
//!   position is read from (`sessions.position_from`). The position is judged as the envelope is
//!   handed to its session ([`Pool::judge_stored`]). One the reader of the journals will pass is
//!   waited for in the session's inbox, the later envelopes of the same queue behind it, since the
//!   session keeps one position of the queue; one that will not come is handed as a refusal
//!   ([`Refused`]): the session takes it in and tells the session that sent it by a notice, and
//!   its machine nothing. A notice needs a place in the queue the other way, taken as the refusal
//!   is handed out and in the order of the rows; without one, and while the store does not answer
//!   the journal's horizon, the row stays and is judged again at the next reading.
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

use sce_forge_runtime::codec::SceCursor;
use sce_rust_session_store::blob::{session_envelope, Holder, HolderKind};
use sce_rust_session_store::{Failure, Queue, QueueEntry, QueueStore};

use super::blobs::{event_of, Blob};
use super::reader::{Item, Open, Reader, Stream, Unhanded};
use super::{hold, sync, Input, Pool, Receipt, Refusal, SessionFactory};
use crate::checkpoint::{Append, Checkpoint, EndpointSection};
use crate::endpoint::{Environment, Transport};
use crate::generated::envelope::Envelope;
use crate::generated::pattern_kind::PatternKind;
use crate::generated::rpc_status::RpcStatus;
use crate::peers::PeerLink;
use crate::queues::Queues;
use crate::router::{names_link, StoredRefusal};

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
    /// What its position of the journals made of it.
    pub(super) judged: Judged,
    /// The blobs its event names that its row holds (docs/adr/0153, D4).
    pub(super) brought: Vec<Blob>,
}

/// What the position of the journals an envelope of a queue carries makes of it, as
/// [`Pool::judge_stored`] judged it when it was handed out: nothing for one that carries none.
#[derive(Default)]
pub(super) struct Judged {
    /// The position the session waits for the reader of the journals to pass before it takes the
    /// envelope in.
    pub(super) after: Option<u64>,
    /// The refusal the session sends back in place of taking it in.
    pub(super) refused: Option<Refused>,
}

/// An envelope of a queue whose position will not come: why it is refused, and the place its
/// notice holds in the queue back.
pub(super) struct Refused {
    pub(super) why: StoredRefusal,
    pub(super) place: Place,
}

/// A place a notice of a refusal holds in the window of the queue it goes back through, given
/// back when it is dropped: the envelope was not handed, its session was dropped before it took
/// it, or it was a repeat.
pub(super) struct Place {
    queues: Arc<Queues>,
    sender: &'static str,
    receiver: String,
    /// Whether the place is this one's to give back.
    held: bool,
}

impl Place {
    /// The session's endpoint holds the notice: its place is given back as that of any envelope
    /// the session sent is, by the write that appends it or by the session's drop.
    pub(super) fn hand_over(mut self) {
        self.held = false;
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        if self.held {
            let queue = Queue {
                sender: self.sender,
                receiver: &self.receiver,
            };
            self.queues.unreserve(queue, 1);
        }
    }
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

    /// `None` for an envelope whose position cannot be judged now, or that is refused and whose
    /// notice finds no place (docs/adr/0116, "Amendment of 2026-12-25").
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
        E: Environment + Clone + 'static,
    {
        // Read before a place is taken for a notice, which one that is not handed gives back.
        let brought = pool.brought_by_row(&self.from, position, &self.envelope)?;
        let judged = pool.judge_stored(&self.from, &self.envelope, placeless)?;
        Ok(Input::Queued(Box::new(Queued {
            from: self.from.clone(),
            sender: self.sender.clone(),
            position,
            envelope: self.envelope.clone(),
            receipt,
            counted: true,
            judged,
            brought,
        })))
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

    /// The blobs the event of `envelope` names that its row at `position` of the queue from `from`
    /// holds (docs/adr/0153, D4), which whoever takes it in is given a grant of its own of.
    fn brought_by_row(
        &self,
        from: &str,
        position: u64,
        envelope: &[u8],
    ) -> Result<Vec<Blob>, Unhanded> {
        let Some(side) = &self.blob_side else {
            return Ok(Vec::new());
        };
        let Some((event, data)) = event_of(envelope) else {
            return Ok(Vec::new());
        };
        let row = session_envelope(from, self.machine.name, position);
        let carrier = Holder {
            kind: HolderKind::SessionEnvelope,
            id: &row,
        };
        self.brought(side, carrier, &event, &data)
    }

    /// Judge `bytes`, an envelope a session of the machine `from` sent, by the position of the
    /// journals it carries (docs/adr/0116, D5 and its "Amendment of 2026-12-25"), as it is handed
    /// to its session. Unhanded, it stays in its queue, to be judged at the next reading: the store
    /// did not answer the journal's horizon, which the host is told, or it is to be refused and
    /// its notice finds no place in the queue back. A store that was away ends this reading
    /// (docs/adr/0248, D4). `placeless` is whether an earlier row of this reading found no place:
    /// the places go to the notices in the order of the rows, so a later one is not given the
    /// place an earlier one waits for.
    ///
    /// Not judged is an envelope that carries nothing to judge or that the router refuses by its
    /// own rules: a notice of a refusal, which no notice answers, one that cannot be read, and one
    /// that names another machine as its sender.
    fn judge_stored(
        &self,
        from: &str,
        bytes: &[u8],
        placeless: &mut bool,
    ) -> Result<Judged, Unhanded> {
        if self.sessions.position_from.is_none() {
            return Ok(Judged::default());
        }
        let Some(envelope) = Envelope::decode(&mut SceCursor::new(bytes))
            .ok()
            .filter(|envelope| {
                envelope.pattern != PatternKind::SendRefused && names_link(envelope, from)
            })
        else {
            return Ok(Judged::default());
        };
        let refusal = match self
            .position_of(&envelope)
            .map_err(|reason| Refusal::new(RpcStatus::InvalidArgument, reason))
            .and_then(|position| self.waits_for(position))
        {
            Ok(after) => {
                return Ok(Judged {
                    after,
                    refused: None,
                })
            }
            Err(refusal) if refusal.store_away => return Err(Unhanded::StoreAway),
            Err(refusal) if refusal.status == RpcStatus::Unavailable => {
                return Err(Unhanded::NotNow);
            }
            Err(refusal) => refusal,
        };
        let place = if *placeless {
            None
        } else {
            self.notice_place(from)?
        };
        let Some(place) = place else {
            *placeless = true;
            return Err(Unhanded::NotNow);
        };
        Ok(Judged {
            after: None,
            refused: Some(Refused {
                why: StoredRefusal {
                    status: refusal.status,
                    reason: refusal.reason,
                },
                place,
            }),
        })
    }

    /// A place for the notice of a refusal in the queue from this machine to `receiver`, a peer
    /// bound over the store ([`Queues::reserve_notice`]); `None` when it has none, or when the
    /// store refused its depth, which the host is told, as it is of a store that was away.
    fn notice_place(&self, receiver: &str) -> Result<Option<Place>, Unhanded> {
        let Some(side) = self.queue_side.as_ref() else {
            return Ok(None);
        };
        let window = self.machine.peers.iter().find_map(|peer| match peer.link {
            PeerLink::Store { window, .. } if peer.name == receiver => Some(window as usize),
            _ => None,
        });
        let Some(window) = window else {
            return Ok(None);
        };
        let queue = Queue {
            sender: self.machine.name,
            receiver,
        };
        match side.queues.reserve_notice(&*side.store, queue, window) {
            Ok(true) => Ok(Some(Place {
                queues: Arc::clone(&side.queues),
                sender: self.machine.name,
                receiver: receiver.to_string(),
                held: true,
            })),
            Ok(false) => Ok(None),
            Err(failure) => match self.away(None, failure) {
                Some(_) => Err(Unhanded::StoreAway),
                None => Ok(None),
            },
        }
    }

    /// Take out of `sections`, the endpoint sections of a checkpoint about to be written, what
    /// they hold for the sessions of peers bound over the store (D2): the write appends each to
    /// the queue of this machine and its peer, so the checkpoint holds nothing of it, and its
    /// restore releases nothing of it again.
    pub(super) fn outgoing(&self, sections: &mut [EndpointSection]) -> Vec<Append> {
        if self.queue_side.is_none() {
            return Vec::new();
        }
        let peers: Vec<&str> = self.store_peers().collect();
        sections
            .iter_mut()
            .flat_map(|section| section.take_appends(|receiver| peers.contains(&receiver)))
            .collect()
    }

    /// A durable write appended `outgoing` (D6, D7): each queue holds what was appended to it, the
    /// places those envelopes took at admit are given back, and each receiving machine's watcher is
    /// told.
    pub(super) fn appended(&self, outgoing: &[Append]) {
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
fn by_receiver(outgoing: &[Append]) -> BTreeMap<&str, usize> {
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
