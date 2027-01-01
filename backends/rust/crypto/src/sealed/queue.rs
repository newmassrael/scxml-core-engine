// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The queues of store bindings of ADR 0182 sealed (ADR 0109, D8).
//!
//! - A queue is named by its sending and its receiving machine in the clear, as the wrapped store
//!   names the sessions of a machine: the wrapped handle's machine is the queue's sender, and the
//!   wrapped store orders, reads and marks a queue by them.
//! - A row's sending key and receiving key are kept as their entries ([`Sealed::digest_of`]), so
//!   no session's key is in the clear on the medium.
//! - A row's envelope is the record of the payload `[sending key, receiving key, envelope]`, a CBOR
//!   array of the two keys' texts and the envelope's bytes, sealed for the store [`STORE_QUEUE`] and
//!   the queue and the position ([`binding`]), so an envelope moved to another position or another
//!   queue does not open, nor one whose keys' entries were changed on the medium.
//! - Its position, its moment and the queue's mark are the wrapped store's, in the clear.
//!
//! The wrapped store gives a position inside the transaction that writes the row, so the record is
//! made there, by the wrapped store's call ([`AtPosition`]), as a journal entry's is.

use sce_forge_runtime::cbor::{read_bytes, read_text, write_array_head, write_bytes, write_text};
use sce_rust_session_store::{
    Address, AtPosition, Enqueue, FactData, Failure, Queue, QueueEntry, QueueName, QueuePage,
    QueueStore, Queued, SessionStore,
};
use zeroize::Zeroizing;

use super::{decoded, encoded, expect_items, Reseal, Resealed, SealError, Sealed};
use crate::cose::put;

/// The name the rows of a `QueueStore` are sealed for.
pub const STORE_QUEUE: &str = "queue";

/// How many queues, and how many rows of one, a re-seal pass reads at a time.
const PAGE: usize = 256;

/// What the row of `queue` at `position` is sealed for: the length of the sending machine's name
/// and the name, the same of the receiving machine's, and the position, each length and the
/// position as eight bytes, most significant first, so no two rows bind alike.
fn binding(queue: Queue<'_>, position: u64) -> Vec<u8> {
    let mut bound = Vec::with_capacity(24 + queue.sender.len() + queue.receiver.len());
    for name in [queue.sender, queue.receiver] {
        bound.extend_from_slice(&(name.len() as u64).to_be_bytes());
        bound.extend_from_slice(name.as_bytes());
    }
    bound.extend_from_slice(&position.to_be_bytes());
    bound
}

/// The payload of `envelope`, sent by the session `sender` to the receiving key `key`.
fn payload(sender: &str, key: &str, envelope: &[u8]) -> Zeroizing<Vec<u8>> {
    encoded(sender.len() + key.len() + envelope.len() + 27, |w| {
        put(write_array_head(w, 3));
        put(write_text(w, sender));
        put(write_text(w, key));
        put(write_bytes(w, envelope));
    })
}

/// What a row's payload holds.
struct Opened {
    sender: String,
    key: String,
    envelope: Vec<u8>,
}

/// What the payload `plaintext` holds.
fn opened(plaintext: &[u8]) -> Result<Opened, SealError> {
    decoded(plaintext, |c| {
        expect_items(c, 3)?;
        let sender = read_text(c, None)?.to_string();
        let key = read_text(c, None)?.to_string();
        let envelope = read_bytes(c, None)?.to_vec();
        Ok(Opened {
            sender,
            key,
            envelope,
        })
    })
}

/// An envelope as the wrapped store is given it: the queue it goes to, the session that sends it,
/// its receiving key and the entry of that key, and the envelope, whose record is made once its
/// position is known.
pub(super) struct SealedEnqueue<'a, S> {
    sealed: &'a Sealed<S>,
    sender: String,
    receiver: &'a str,
    sending_key: &'a str,
    key: &'a str,
    entry: String,
    envelope: FactData<'a>,
    blobs: Vec<Address>,
}

impl<S: SessionStore> AtPosition for SealedEnqueue<'_, S> {
    fn bytes(&self, position: u64) -> Result<Vec<u8>, Failure> {
        let envelope = self.envelope.at(position)?;
        let queue = Queue {
            sender: &self.sender,
            receiver: self.receiver,
        };
        self.sealed.seal(
            STORE_QUEUE,
            &binding(queue, position),
            &payload(self.sending_key, self.key, &envelope),
        )
    }
}

impl<S: SessionStore> SealedEnqueue<'_, S> {
    /// The envelope the wrapped store is given: to the entry of its receiving key, its bytes the
    /// record made at its position.
    pub(super) fn given(&self) -> Enqueue<'_> {
        Enqueue {
            receiver: self.receiver,
            key: &self.entry,
            envelope: FactData::AtPosition(self),
            blobs: &self.blobs,
        }
    }
}

impl<S: SessionStore> Sealed<S> {
    /// The envelopes a write of the session `key` queues, as the wrapped store is given them.
    pub(super) fn seal_queue<'a>(
        &'a self,
        key: &'a str,
        queue: &[Enqueue<'a>],
    ) -> Vec<SealedEnqueue<'a, S>> {
        let sender = self.inner.machine().to_string();
        queue
            .iter()
            .map(|enqueue| SealedEnqueue {
                sealed: self,
                sender: sender.clone(),
                receiver: enqueue.receiver,
                sending_key: key,
                key: enqueue.key,
                entry: self.digest_of(enqueue.key),
                envelope: enqueue.envelope,
                blobs: self.blob_entries(enqueue.blobs),
            })
            .collect()
    }

    /// Where each envelope of `queue` was kept, as the wrapped store answered `queued`, under
    /// its receiving key in the clear.
    pub(super) fn named_queued(queued: Vec<Queued>, queue: &[Enqueue<'_>]) -> Vec<Queued> {
        queued
            .into_iter()
            .zip(queue)
            .map(|(kept, enqueue)| Queued {
                key: enqueue.key.to_string(),
                ..kept
            })
            .collect()
    }
}

impl<S> Sealed<S> {
    /// What the record of `stored`, a row of `queue` in the wrapped store, holds; refused when it
    /// was sealed for another queue or another position, or when its keys are not the ones whose
    /// entries the row is kept under.
    fn open_queued(&self, queue: Queue<'_>, stored: &QueueEntry) -> Result<Opened, Failure> {
        let plaintext = self.open(
            STORE_QUEUE,
            &binding(queue, stored.position),
            &stored.envelope,
        )?;
        let held = opened(&plaintext)?;
        if self.digest_of(&held.sender) != stored.sender || self.digest_of(&held.key) != stored.key
        {
            return Err(SealError::Refused.into());
        }
        Ok(held)
    }

    /// `stored`, a row of `queue` in the wrapped store, opened.
    fn opened_queued(&self, queue: Queue<'_>, stored: QueueEntry) -> Result<QueueEntry, Failure> {
        let held = self.open_queued(queue, &stored)?;
        Ok(QueueEntry {
            position: stored.position,
            sender: held.sender,
            key: held.key,
            at_ms: stored.at_ms,
            envelope: held.envelope,
        })
    }
}

impl<S: QueueStore> Sealed<S> {
    /// The row of `queue` at `position` as the wrapped store keeps it, if it holds one.
    fn queued_at(&self, queue: Queue<'_>, position: u64) -> Result<Option<QueueEntry>, Failure> {
        let Some(before) = position.checked_sub(1) else {
            return Ok(None);
        };
        Ok(self
            .inner
            .queued(queue, before, 1)?
            .entries
            .into_iter()
            .find(|stored| stored.position == position))
    }

    /// Write every row of every queue sealed under a key other than the active one again under the
    /// active one, each by the wrapped store's replacement from the bytes the pass read: one
    /// another process changed or took in between is left for a later pass. One that does not open
    /// is counted and left. A row keeps its position, its moment and its keys' entries.
    ///
    /// The pass reads each queue up to the horizon it is told, as [`Sealed::reseal_journal`] reads
    /// the journal: a pass that answers nothing left is the last one once the horizon passed every
    /// position given while a process still sealed under the key before.
    pub fn reseal_queues(&self) -> Result<Resealed, Failure> {
        let mut resealed = Resealed::default();
        let mut after_queue: Option<QueueName> = None;
        loop {
            let queues = self
                .inner
                .queues_after(after_queue.as_ref().map(QueueName::queue), PAGE)?;
            let Some(last_queue) = queues.last().cloned() else {
                break;
            };
            for name in &queues {
                let queue = name.queue();
                let mut after = 0;
                loop {
                    let page = self.inner.queued(queue, after, PAGE)?.entries;
                    let Some(last) = page.last().map(|stored| stored.position) else {
                        break;
                    };
                    for stored in page {
                        let at = binding(queue, stored.position);
                        match self.reseal_record(STORE_QUEUE, &at, &stored.envelope)? {
                            Reseal::Current => {}
                            Reseal::Refused => resealed.refused += 1,
                            Reseal::Record(record) => resealed.count(self.inner.reseal_queued(
                                queue,
                                stored.position,
                                &stored.envelope,
                                &record,
                            )?),
                        }
                    }
                    after = last;
                }
            }
            after_queue = Some(last_queue);
        }
        Ok(resealed)
    }
}

impl<S: QueueStore> QueueStore for Sealed<S> {
    /// The wrapped store's identity, which says nothing of what the store holds.
    fn identity(&self) -> Result<String, Failure> {
        self.inner.identity()
    }

    fn queued(&self, queue: Queue<'_>, after: u64, limit: usize) -> Result<QueuePage, Failure> {
        let page = self.inner.queued(queue, after, limit)?;
        Ok(QueuePage {
            entries: page
                .entries
                .into_iter()
                .map(|stored| self.opened_queued(queue, stored))
                .collect::<Result<Vec<_>, _>>()?,
            horizon: page.horizon,
        })
    }

    fn queue_depth(&self, queue: Queue<'_>) -> Result<u64, Failure> {
        self.inner.queue_depth(queue)
    }

    fn queue_read_through(&self, queue: Queue<'_>) -> Result<u64, Failure> {
        self.inner.queue_read_through(queue)
    }

    fn keep_queue_read(&self, queue: Queue<'_>, position: u64) -> Result<u64, Failure> {
        self.inner.keep_queue_read(queue, position)
    }

    fn queues_after(
        &self,
        after: Option<Queue<'_>>,
        limit: usize,
    ) -> Result<Vec<QueueName>, Failure> {
        self.inner.queues_after(after, limit)
    }

    /// The row of `queue` at `position`, opened and held to `held`, sealed again with
    /// `envelope`.
    fn reseal_queued(
        &self,
        queue: Queue<'_>,
        position: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        let Some(stored) = self.queued_at(queue, position)? else {
            return Ok(false);
        };
        let opened = self.open_queued(queue, &stored)?;
        if opened.envelope != held {
            return Ok(false);
        }
        let record = self.seal(
            STORE_QUEUE,
            &binding(queue, position),
            &payload(&opened.sender, &opened.key, envelope),
        )?;
        self.inner
            .reseal_queued(queue, position, &stored.envelope, &record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_rows_bind_alike() {
        let at = |sender: &str, receiver: &str, position: u64| {
            binding(Queue { sender, receiver }, position)
        };
        assert_ne!(at("ab", "c", 1), at("a", "bc", 1));
        assert_ne!(at("a", "b", 1), at("a", "b", 2));
        assert_ne!(at("a", "b", 1), at("b", "a", 1));
    }

    #[test]
    fn a_payload_is_read_back_as_it_was_written() {
        let held = opened(&payload("k", "r", b"envelope")).expect("a payload");
        assert_eq!(
            (
                held.sender.as_str(),
                held.key.as_str(),
                held.envelope.as_slice()
            ),
            ("k", "r", b"envelope".as_slice())
        );
        assert!(opened(b"").is_err(), "an empty payload");
    }
}
