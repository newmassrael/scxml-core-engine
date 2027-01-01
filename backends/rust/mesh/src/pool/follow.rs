// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A keyed pool that follows journals (docs/adr/0114, D4; its protocol is
//! docs/formal/EventJournal.tla, `Follow` with `CursorAtomic`).
//!
//! The pool reads the journal of its store ([`KeptIn::journal`](super::KeptIn::journal)) in the order of its positions,
//! up to the horizon, and hands each entry of a journal its machine follows ([`Follows`]) to the
//! session the entry's key field names, or to the one session of a pool that keeps one
//! ([`KeyFrom::One`], whose key is the empty key), as an external event of the entry's event,
//! whose data is the entry's record read by the record the build described ([`FollowedEntry`])
//! and whose origin is `journal://<machine>/<key>/<position>` (the key an empty segment for the
//! one session of a machine that keeps one, `journal://<machine>//<position>`), or
//! `journal://<stream>/<position>` for an observed stream. What decides that each entry takes
//! effect once is the session's, not the reader's:
//!
//! * A session keeps, for each journal it follows, the position of the last entry it took in, in
//!   its checkpoint ([`Checkpoint::followed`](crate::checkpoint::Checkpoint::followed)), written
//!   with what that entry did. An entry at or
//!   below it is a repeat, dropped. A restore reads it back, so whatever the reader hands again
//!   after a crash takes effect once.
//! * The reader hands a session the entries of its key in the order of their positions, so a
//!   session that took an entry took every one of its key below it: an entry handed and lost (its
//!   session dropped before a durable checkpoint held it) is handed again before any later entry
//!   of its key, and none of those is handed to a session the key no longer runs in while it is
//!   out.
//! * The reader's mark, kept in the store under the machine's name
//!   ([`JournalStore::keep_read`]), is the position through which every entry it read was taken
//!   in by a durable checkpoint; a pool that starts reads on from it, and a view rebuilt under a
//!   new name reads from the start. A mark kept late repeats entries, which their sessions drop.
//! * An entry of a key another process holds is that process's to hand: it is taken in once that
//!   session's stored checkpoint holds its position, and handed here once the lease runs out.
//! * A follower that cannot keep up stops the reader: a session's inbox at `sessions.max_inbox`
//!   holds back the later entries of its key, a pool at `sessions.max_live` stops the reading, and
//!   the reader holds at most [`FOLLOW_WINDOW`] entries not yet taken in. Nothing is dropped.
//!
//! The reader that hands the entries is the one module `reader` keeps for every stream a pool
//! reads; what is here is what a journal's entry is and what its session makes of it.
//!
//! An entry that can be handed to no session (its schema no kind the build described, its data no
//! value of its record, its key unreadable) is told to the host ([`PoolError::Unfollowed`]) and
//! passed.
//!
//! What a session decides is made on what it read (docs/adr/0116, D5): a request may carry a
//! position of the journals the machine follows, which an earlier answer told, in the field
//! `sessions.position_from` names, and the pool holds it in its session's inbox until the reader's
//! mark, as the store keeps it, has passed the position, so that the session has taken in every
//! entry at or below it first (Pang et al. 2019, the zookie: a change made after a removal is not
//! judged by the list before it). The session's other inputs, the entries the reader hands it
//! among them, are taken past what waits, and an entry is handed to it past the inbox's bound
//! while an envelope of it waits, so that what the mark waits for is never behind what waits for
//! the mark. Each call of [`Pool::follow`] answers the sessions whose envelopes the mark passed.
//! A position above the journal's horizon was told by no answer, and the reader would never pass
//! it: it is refused where it is received.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use sce_rust_runtime::{EventMetadata, EventOrigin, EventType};
use sce_rust_session_store::blob::{journal_entry, Holder, HolderKind};
use sce_rust_session_store::{Failure, JournalEntry as StoredEntry, JournalStore, StreamName};

use super::blobs::Blob;
use super::reader::{Item, Open, Stream, Unhanded};
use super::{hold, Input, Pool, PoolError, Receipt, SessionFactory};
use crate::checkpoint::Checkpoint;
use crate::endpoint::{EngineCall, EngineEvent, Environment, Transport};
use crate::key::{bounded, key_in};
use crate::peers::{key_segment, FollowedEntry, Follows, KeyFrom};

/// The most entries one call of [`Pool::follow`] reads from the journal.
pub const FOLLOW_PAGE: usize = 256;

/// The most entries the reader holds read and not yet taken in: a follower that cannot keep up
/// stops the reading here, and nothing is dropped.
pub const FOLLOW_WINDOW: usize = 4_096;

/// The `_event.origintype` of an entry a session is handed: the processor of the journal, the type
/// a fact is said by.
pub const JOURNAL_ORIGIN_TYPE: &str = "sce:journal";

/// An entry of a followed journal, as the session its key names is handed it.
pub(super) struct Followed {
    /// The journal it is of: a machine's name, or an observed stream's.
    pub(super) journal: String,
    pub(super) position: u64,
    /// The event it is delivered as, its data and its origin.
    pub(super) event: String,
    pub(super) data: String,
    pub(super) origin: String,
    /// Settled once a durable checkpoint holds what the session made of it, or that it was a
    /// repeat; lost when the session is dropped before.
    pub(super) receipt: Receipt,
    /// Whether the inbox's bound counts it: not when it was handed past the bound to a session
    /// whose envelopes wait for the reader (docs/adr/0116, D5).
    pub(super) counted: bool,
    /// The blobs its data names that the entry holds (docs/adr/0153, D4).
    pub(super) brought: Vec<Blob>,
}

impl Followed {
    /// The external event the session is told.
    pub(super) fn call(&self) -> EngineCall {
        EngineCall::Raise(EngineEvent {
            name: self.event.clone(),
            metadata: EventMetadata {
                data: self.data.clone(),
                event_type: EventType::External,
                origin: Some(EventOrigin::new(JOURNAL_ORIGIN_TYPE, self.origin.clone())),
                ..EventMetadata::default()
            },
            // docs/adr/0116, D3: an entry of a journal is said for nobody.
            principal: None,
        })
    }
}

/// What an entry of a followed journal hands the session its key names, as the reader holds it
/// until it is taken in.
pub(super) struct Entry {
    /// The journal it is of: a machine's name, or an observed stream's.
    journal: String,
    /// The event it is delivered as, its data and its origin.
    event: String,
    data: String,
    origin: String,
}

impl Item for Entry {
    /// docs/adr/0114, D4: the position of its journal the checkpoint holds.
    fn taken_in(&self, checkpoint: &Checkpoint) -> u64 {
        checkpoint.followed.get(&self.journal).copied().unwrap_or(0)
    }

    /// An entry is handed whenever its session has room for it, and the store answers what it holds of
    /// the blobs it names.
    fn input<F, T, E>(
        &self,
        pool: &Pool<F, T, E>,
        position: u64,
        receipt: Receipt,
        _placeless: &mut bool,
    ) -> Result<Input, Unhanded>
    where
        F: SessionFactory<T, E>,
        T: Transport + 'static,
        E: Environment + Clone + 'static,
    {
        let brought = match &pool.blob_side {
            Some(side) => {
                let entry = journal_entry(position);
                let carrier = Holder {
                    kind: HolderKind::JournalEntry,
                    id: &entry,
                };
                pool.brought(side, carrier, &self.event, &self.data)?
            }
            None => Vec::new(),
        };
        Ok(Input::Followed(Box::new(Followed {
            journal: self.journal.clone(),
            position,
            event: self.event.clone(),
            data: self.data.clone(),
            origin: self.origin.clone(),
            receipt,
            counted: true,
            brought,
        })))
    }
}

/// The event journal of the store, as the reader of the pool's machine reads it: every entry in
/// the order of its positions, the reader's mark kept under the machine's name
/// ([`JournalStore::keep_read`]).
struct Journals<'a> {
    store: &'a dyn JournalStore,
    machine: &'a str,
}

impl Stream for Journals<'_> {
    type Row = StoredEntry;

    fn read_through(&self) -> Result<u64, Failure> {
        self.store.read_through(self.machine)
    }

    fn after(&self, after: u64, limit: usize) -> Result<Vec<StoredEntry>, Failure> {
        self.store.after(after, limit).map(|page| page.entries)
    }

    fn position(row: &StoredEntry) -> u64 {
        row.position
    }

    fn keep_read(&self, mark: u64) -> Result<u64, Failure> {
        self.store.keep_read(self.machine, mark)
    }
}

/// The journal `entry` is of, and the origin a session is told it by (D4): an entry of the one
/// session of a machine that keeps one, whose key is the empty key, is told by
/// `journal://<machine>//<position>`, the key an empty segment.
fn journal_and_origin(entry: &StoredEntry) -> (&str, String) {
    match &entry.stream {
        StreamName::Session { machine, key } => (
            machine.as_str(),
            alloc::format!(
                "journal://{machine}/{}/{}",
                key_segment(key),
                entry.position
            ),
        ),
        StreamName::Observed { name } => (
            name.as_str(),
            alloc::format!("journal://{name}/{}", entry.position),
        ),
    }
}

impl<F, T, E> Pool<F, T, E>
where
    F: SessionFactory<T, E>,
    T: Transport + 'static,
    E: Environment + Clone + 'static,
{
    /// Read on in the journals the machine follows and hand each entry to the session its key
    /// names (module `reader` says what makes each entry take effect once): first what was handed
    /// and lost, then up to [`FOLLOW_PAGE`] entries past the last one read, and keep the reader's
    /// mark in the store once it rose. The keys answered are the sessions to run. A pool that
    /// follows none, or that is stopping, reads nothing.
    pub fn follow(&self) -> Vec<String> {
        let Some(journal) = self.journal.clone() else {
            return Vec::new();
        };
        let follows = self.sessions.follows;
        if follows.journals.is_empty() || self.stopping.load(core::sync::atomic::Ordering::SeqCst) {
            return Vec::new();
        }
        let mut reader = hold(&self.reader);
        let journals = Journals {
            store: &*journal,
            machine: self.machine.name,
        };
        let mut run = self.read_on(
            &mut *reader,
            &journals,
            FOLLOW_PAGE,
            FOLLOW_WINDOW,
            |entry| self.opened(&follows, entry),
        );
        // docs/adr/0116, D5: the envelopes that waited for the mark the store now keeps are taken.
        run.extend(self.passed(reader.kept()));
        run.into_iter().collect()
    }

    /// The entry `entry` of the journal, as the reader holds it until it is taken in: `None` for
    /// one of a journal the machine does not follow, and for one no session can be handed, which
    /// is told to the host.
    fn opened(&self, follows: &Follows, entry: &StoredEntry) -> Option<Open<Entry>> {
        let (journal, origin) = journal_and_origin(entry);
        if !follows.follows(journal) {
            return None;
        }
        let unfollowed = |reason: String| {
            self.error(PoolError::Unfollowed {
                journal: journal.to_string(),
                position: entry.position,
                reason,
            });
            None
        };
        let Some(&FollowedEntry { event, record }) = follows.entry(&entry.schema) else {
            return unfollowed(alloc::format!(
                "its schema '{}' is of no entry the machine follows",
                entry.schema
            ));
        };
        let data = match sce_rust_runtime::record_cbor::decode(&entry.data, record) {
            Ok(data) => data,
            Err(refusal) => {
                return unfollowed(alloc::format!(
                    "its data is no record of '{event}': '{}' {}",
                    refusal.pointer,
                    refusal.reason
                ))
            }
        };
        let key = match self.sessions.key_from {
            KeyFrom::Field(field) => {
                key_in(&data, field).and_then(|key| bounded(key, self.sessions.max_key_bytes))
            }
            KeyFrom::Client => Err("the pool is keyed by its clients' names".to_string()),
            // docs/adr/0114, D4: every entry is the one session's, whatever its data holds; the
            // reader's rules hold of it with that one key.
            KeyFrom::One => Ok(String::new()),
        };
        let key = match key {
            Ok(key) => key,
            Err(reason) => return unfollowed(alloc::format!("it names no session: {reason}")),
        };
        Some(Open::new(
            key,
            Entry {
                journal: journal.to_string(),
                event: event.to_string(),
                data,
                origin,
            },
        ))
    }
}
