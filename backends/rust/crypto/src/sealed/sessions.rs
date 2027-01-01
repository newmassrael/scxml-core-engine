// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The sessions of ADR 0107 sealed (ADR 0109, D8): a session's row is kept under the entry of its
//! key, and its value is the record of the payload `[key, state]`, a CBOR array of the key's text
//! and the saved state's bytes, or, when a table of the session has a row beside it (ADR 0249, D7),
//! of `[key, state, digests]`, what binds the rows as module `tables` says. Its version, earliest due and lease are the wrapped store's, which
//! compares and orders them. What its write appends to an outbox is sealed as module `outbox`
//! says, the facts it appends to the journal as module `journal` says, and the envelopes it queues
//! over store bindings (ADR 0182) as module `queue` says, and the values of its changelogs (ADR
//! 0152, D2) as module `values` says, in the same write. The
//! members a write names the incarnations of (ADR 0113, D5) are named by their entries, as module
//! `membership` keeps them, and so are the persons whose delegations it ends (ADR 0238, step 8).

use sce_forge_runtime::cbor::{
    read_array_len, read_bytes, read_text, write_array_head, write_bytes, write_text,
};
use sce_forge_runtime::codec::CodecError;
use sce_rust_session_store::blob::GrantChange;
use sce_rust_session_store::{
    AcquireError, Append, Appended, Batched, Change, Committed, Decided, Due, Enqueue, Expiry,
    Fact, Failure, FailureKind, HeldLease, Journal, KeptIdentity, Lease, LeaseError, Loaded, Note,
    Observed, Outbox, PersonKey, SessionStore, Stage, Staged, Stored, TableRow, TableRows,
    TableWrite, Under, ValueWrite, Write, WriteError, Written,
};
use zeroize::Zeroizing;

use super::blobs::Changed;
use super::journal::{SealedJournal, SealedObserved};
use super::membership::person_named;
use super::outbox::SealedAppend;
use super::queue::SealedEnqueue;
use super::tables::{Digests, OfSession, SealedTable};
use super::values::{GivenRows, SealedValues};
use super::{decoded, encoded, Resealed, SealError, Sealed, STORE_SESSIONS};
use crate::cose::put;

/// How many sessions, and how many rows of the tables of one, one page of a re-seal pass lists.
const RESEAL_PAGE: usize = 256;

/// The payload of the session `key` whose saved state is `state` and the rows of whose tables have
/// `digests`.
fn payload(key: &str, state: &[u8], digests: &Digests) -> Zeroizing<Vec<u8>> {
    encoded(key.len() + state.len() + 18, |w| {
        put(write_array_head(w, if digests.is_empty() { 2 } else { 3 }));
        put(write_text(w, key));
        put(write_bytes(w, state));
        if !digests.is_empty() {
            digests.write(w);
        }
    })
}

/// What a session's payload holds: its key, its saved state, and the digests of its tables.
struct OpenSession {
    key: String,
    state: Vec<u8>,
    digests: Digests,
}

/// What the payload `plaintext` holds. One whose tables have no row holds no digests, and one form
/// alone: digests of nothing are none of a session's.
fn session_of(plaintext: &[u8]) -> Result<OpenSession, SealError> {
    decoded(plaintext, |c| {
        let items = read_array_len(c)?;
        let key = read_text(c, None)?.to_string();
        let state = read_bytes(c, None)?.to_vec();
        let digests = match items {
            2 => Digests::default(),
            3 => Digests::read(c)?,
            _ => return Err(CodecError::CborWrongLength),
        };
        if items == 3 && digests.is_empty() {
            return Err(CodecError::CborWrongLength);
        }
        Ok(OpenSession {
            key,
            state,
            digests,
        })
    })
}

/// A write as the wrapped store keeps it: the entry of its session's key, the session's record when
/// it keeps one, its appends sealed (module `outbox`), the facts it appends to the journal and the
/// changes of other systems it observes (ADR 0243, D2), each to be sealed at its position (module
/// `journal`), the envelopes it queues, to be sealed at theirs (module `queue`), the values it
/// gives its changelogs (module `values`), the entries of the sessions a removal ends, as the
/// wrapped store keeps their identities (module `kv`), the operations the session is done with, by
/// the identities it keeps their requests under (module `exchanges`), the incarnations the write
/// was made under, each with its member's entry, the entries of the persons whose delegations it
/// ends (module `membership`), the rows of the tables it moves with what binds them once it is
/// kept (module `tables`), and the grants of blobs it gives and ends (module `blobs`).
struct SealedWrite<'s, S> {
    entry: String,
    record: Option<Vec<u8>>,
    appends: Vec<SealedAppend>,
    journal: Option<SealedJournal<'s, S>>,
    observed: Vec<SealedObserved<'s, S>>,
    queue: Vec<SealedEnqueue<'s, S>>,
    values: Vec<SealedValues<'s>>,
    ended: Vec<String>,
    over: Vec<KeptIdentity>,
    under: Vec<(String, u64)>,
    revoked: Vec<String>,
    tables: Vec<SealedTable<'s>>,
    blobs: Vec<Changed>,
    bound: Vec<u8>,
}

impl<S: SessionStore> SealedWrite<'_, S> {
    /// The appends the wrapped store is given, each in the incarnation `write`'s append names.
    fn appends<'a>(&'a self, write: &Write<'a>) -> Vec<Append<'a>> {
        self.appends
            .iter()
            .zip(write.outbox)
            .map(|(held, append)| held.append(append.incarnation))
            .collect()
    }

    /// The facts the wrapped store is given.
    fn facts(&self) -> Vec<Fact<'_>> {
        self.journal
            .as_ref()
            .map_or_else(Vec::new, SealedJournal::facts)
    }

    /// The observations the wrapped store is given.
    fn observed(&self) -> Vec<Observed<'_>> {
        self.observed.iter().map(SealedObserved::given).collect()
    }

    /// The envelopes the wrapped store is given.
    fn enqueued(&self) -> Vec<Enqueue<'_>> {
        self.queue.iter().map(SealedEnqueue::given).collect()
    }

    /// The rows and the removed keys of each edit of a changelog the wrapped store is given.
    fn value_rows(&self) -> Vec<GivenRows<'_>> {
        self.values.iter().map(SealedValues::rows).collect()
    }

    /// The edits of the session's changelogs the wrapped store is given, of `rows`, what
    /// [`Self::value_rows`] answered.
    fn values<'a>(&'a self, rows: &'a [GivenRows<'a>]) -> Vec<ValueWrite<'a>> {
        self.values
            .iter()
            .zip(rows)
            .map(|(held, rows)| held.given(rows))
            .collect()
    }

    /// The entries of the sessions a removal ends.
    fn ended(&self) -> Vec<&str> {
        self.ended.iter().map(String::as_str).collect()
    }

    /// The incarnations the write was made under, each named by its member's entry.
    fn unders(&self) -> Vec<Under<'_>> {
        self.under
            .iter()
            .map(|(member, incarnation)| Under {
                member: member.as_str(),
                incarnation: *incarnation,
            })
            .collect()
    }

    /// The persons whose delegations the write ends, each named by its entry.
    fn revoked(&self) -> Vec<PersonKey<'_>> {
        self.revoked
            .iter()
            .map(|entry| person_named(entry))
            .collect()
    }

    /// What the write does to the tables of its session, by their entries and their records.
    fn tables(&self) -> Vec<TableWrite<'_>> {
        self.tables.iter().map(SealedTable::given).collect()
    }

    /// The grants of blobs the write gives and ends, by the entries they are kept under.
    fn grants(&self) -> Vec<GrantChange<'_>> {
        self.blobs.iter().map(Changed::given).collect()
    }

    /// The write the wrapped store is given: `write`, with the session's record, `appends`,
    /// `facts`, `observed`, `queue`, `values`, `ended`, `over`, `under`, `revoked`, `tables` and
    /// `blobs` in place of what it names in the clear. What binds the rows is in the session's record, and the
    /// wrapped store binds nothing.
    fn given<'a>(&'a self, write: &Write<'a>, held: Held<'a>) -> Write<'a> {
        let change = match (write.change, &self.record) {
            (Change::Keep { earliest_due, .. }, Some(record)) => Change::Keep {
                state: record,
                earliest_due,
            },
            _ => Change::Remove,
        };
        Write {
            change,
            outbox: held.appends,
            journal: self.journal.as_ref().map(|journal| Journal {
                machine: journal.machine(),
                facts: held.facts,
            }),
            observed: held.observed,
            queue: held.queue,
            values: held.values,
            sessions: held.ended,
            over: &self.over,
            under: held.under,
            revoked: held.revoked,
            tables: held.tables,
            blobs: held.blobs,
            bound: &[],
            ..*write
        }
    }
}

/// What a write gives the wrapped store in place of what it names in the clear, each made from the
/// write's [`SealedWrite`] and held while the wrapped store is given it.
#[derive(Clone, Copy)]
struct Held<'a> {
    appends: &'a [Append<'a>],
    facts: &'a [Fact<'a>],
    observed: &'a [Observed<'a>],
    queue: &'a [Enqueue<'a>],
    values: &'a [ValueWrite<'a>],
    ended: &'a [&'a str],
    under: &'a [Under<'a>],
    revoked: &'a [PersonKey<'a>],
    tables: &'a [TableWrite<'a>],
    blobs: &'a [GrantChange<'a>],
}

/// An item of a batch as the wrapped store keeps it, with what it names in the clear.
enum SealedItem<'a, S> {
    Write {
        /// Boxed, since a write holds far more than an acknowledgement and a batch holds its items
        /// by value.
        held: Box<SealedWrite<'a, S>>,
        write: &'a Write<'a>,
    },
    /// An acknowledgement of the outbox of the client whose entry is `client`.
    Acknowledge {
        client: String,
        incarnation: &'a str,
        through: u64,
        now_ms: u64,
    },
}

/// `held`, each lease under its key's name in the wrapped store, which `named` holds in their
/// order.
fn leases_named<'a>(held: &[HeldLease<'_>], named: &'a [String]) -> Vec<HeldLease<'a>> {
    held.iter()
        .zip(named)
        .map(|(lease, key)| HeldLease {
            key,
            fence: lease.fence,
        })
        .collect()
}

impl<S: SessionStore> Sealed<S> {
    /// What the record of the session under `entry` is bound to: the entry of its key, and, for a
    /// wrapped handle of a named machine, that machine (ADR 0114, D2), so that a record moved to
    /// the session of another machine's equal key does not open. The machine is told by its
    /// length, so no two pairs bind alike; a handle of the empty name binds the entry alone, as
    /// before machines were kept apart.
    fn session_binding(&self, entry: &str) -> Vec<u8> {
        let machine = self.inner.machine();
        if machine.is_empty() {
            return entry.as_bytes().to_vec();
        }
        let mut bound = Vec::with_capacity(8 + machine.len() + entry.len());
        bound.extend_from_slice(&(machine.len() as u64).to_be_bytes());
        bound.extend_from_slice(machine.as_bytes());
        bound.extend_from_slice(entry.as_bytes());
        bound
    }

    /// `write` to the session `key` names, as the wrapped store keeps it.
    fn seal_write<'a>(
        &'a self,
        key: &'a str,
        write: &Write<'a>,
    ) -> Result<SealedWrite<'a, S>, Failure> {
        let entry = self.digest_of(key);
        let binding = self.session_binding(&entry);
        let session = OfSession {
            entry: &entry,
            binding: &binding,
        };
        let (tables, digests) = self.seal_tables(&session, write)?;
        let record = match write.change {
            Change::Keep { state, .. } => {
                Some(self.seal(STORE_SESSIONS, &binding, &payload(key, state, &digests))?)
            }
            Change::Remove => None,
        };
        Ok(SealedWrite {
            appends: self.seal_appends(write.outbox)?,
            journal: write
                .journal
                .as_ref()
                .map(|journal| self.seal_journal(key, journal)),
            observed: self.seal_observed(write.observed)?,
            queue: self.seal_queue(key, write.queue),
            values: self.seal_values(&entry, write.values)?,
            ended: write
                .sessions
                .iter()
                .map(|session| self.digest_of(session))
                .collect(),
            over: write
                .over
                .iter()
                .map(|operation| self.indexed_operation(&operation.identity()))
                .collect(),
            under: write
                .under
                .iter()
                .map(|under| (self.digest_of(under.member), under.incarnation))
                .collect(),
            revoked: write
                .revoked
                .iter()
                .map(|&person| self.person_entry(person))
                .collect(),
            tables,
            blobs: self.seal_changes(write.blobs)?,
            bound: digests.bytes(),
            entry,
            record,
        })
    }

    /// `item` of a batch, as the wrapped store keeps it.
    fn seal_item<'a>(&'a self, item: &'a Batched<'a>) -> Result<SealedItem<'a, S>, Failure> {
        Ok(match item {
            Batched::Write { key, write } => SealedItem::Write {
                held: Box::new(self.seal_write(key, write)?),
                write,
            },
            Batched::Acknowledge {
                client,
                incarnation,
                through,
                now_ms,
            } => SealedItem::Acknowledge {
                client: self.digest_of(client),
                incarnation,
                through: *through,
                now_ms: *now_ms,
            },
        })
    }

    /// What the record `record` of the entry `entry` holds.
    fn open_session(&self, entry: &str, record: &[u8]) -> Result<OpenSession, Failure> {
        let plaintext = self.open(STORE_SESSIONS, &self.session_binding(entry), record)?;
        session_of(&plaintext).map_err(Failure::from)
    }

    /// Write every session sealed under a key other than the active one again under the active
    /// one, each through the wrapped store's put: under a lease on its key that the pass takes as
    /// `owner` for `lease_ttl_ms` from `now_ms` and gives back, from the version it read. A
    /// session another process holds is left for a later pass, as is one written between the
    /// pass's read and its put; the lease the pass takes makes a process that served the key
    /// load it again. A session that does not open is counted and left.
    ///
    /// The rows of a session's tables (ADR 0249, D7) are written under the active key a page at a
    /// time, each page in one write with the session's record, whose digests count its rows under
    /// the active key from then on. A pass that ends between two pages therefore leaves a session
    /// that opens, some of whose rows are under the key before; the next pass goes on with them.
    pub fn reseal_sessions(
        &self,
        owner: &str,
        lease_ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Resealed, Failure> {
        let mut resealed = Resealed::default();
        let mut after: Option<String> = None;
        loop {
            let page = self.inner.indexed_after(after.as_deref(), RESEAL_PAGE)?;
            let Some(last) = page.last().cloned() else {
                break;
            };
            for listed in &page {
                // The entry as the wrapped store keys it: the digest this store made.
                let Some(entry) = self.inner.key_of(listed)? else {
                    continue;
                };
                let Some(stored) = self.inner.get(&entry)? else {
                    continue;
                };
                let Ok(open) = self.open_session(&entry, &stored.state) else {
                    resealed.refused += 1;
                    continue;
                };
                if self.is_settled(&stored.state, &open.digests) {
                    continue;
                }
                let lease = match self.inner.acquire(&entry, owner, lease_ttl_ms, now_ms) {
                    Ok(lease) => lease,
                    Err(AcquireError::Held(_)) => {
                        resealed.count(false);
                        continue;
                    }
                    Err(AcquireError::Failed(failure)) => return Err(failure),
                };
                let outcome = self.reseal_session(&entry, lease.fence);
                let released = self.inner.release(&entry, lease.fence);
                match outcome? {
                    Some(written) => resealed.count(written),
                    None => resealed.refused += 1,
                }
                if let Err(LeaseError::Failed(failure)) = released {
                    return Err(failure);
                }
            }
            after = Some(last);
        }
        Ok(resealed)
    }

    /// Whether nothing of the session whose record is `record` and whose digests are `digests` is
    /// sealed under another key than the active one.
    fn is_settled(&self, record: &[u8], digests: &Digests) -> bool {
        self.is_current(record) && !digests.count_under_another(self.keys().active())
    }

    /// Write the session of `entry` and the rows of its tables again under the active key, under the
    /// lease of fence `fence`: whether it was written, `Some(false)` when it changed or went since it
    /// was listed, and `None` when it does not open, or its rows are not the ones its record was
    /// sealed with.
    fn reseal_session(&self, entry: &str, fence: u64) -> Result<Option<bool>, Failure> {
        let Some(mut stored) = self.inner.get(entry)? else {
            return Ok(Some(false));
        };
        let Ok(mut open) = self.open_session(entry, &stored.state) else {
            return Ok(None);
        };
        let mut after: Option<(String, Vec<u8>)> = None;
        while open.digests.count_under_another(self.keys().active()) {
            let from = after
                .as_ref()
                .map(|(table, key)| (table.as_str(), key.as_slice()));
            let page = self.inner.rows_after(entry, from, RESEAL_PAGE)?;
            // The digests count a row under another key, and the medium shows no more rows.
            let Some(last) = last_of(&page) else {
                return Ok(None);
            };
            let tables = match self.reseal_rows(&mut open.digests, &page) {
                Ok(tables) => tables,
                Err(failure) if failure.kind() == FailureKind::Refused => return Ok(None),
                Err(failure) => return Err(failure),
            };
            if !tables.is_empty()
                && !self.keep_resealed(entry, &mut stored, &open, &tables, fence)?
            {
                return Ok(Some(false));
            }
            after = Some(last);
        }
        if self.is_current(&stored.state) {
            return Ok(Some(after.is_some()));
        }
        self.keep_resealed(entry, &mut stored, &open, &[], fence)
            .map(Some)
    }

    /// Write the session of `entry`, which `stored` is and `open` what it holds, again under the active
    /// key with `tables`, rows of it: whether it was written, and `stored` then what the wrapped store
    /// holds; false when it changed or went since it was read.
    fn keep_resealed(
        &self,
        entry: &str,
        stored: &mut Stored,
        open: &OpenSession,
        tables: &[SealedTable<'_>],
        fence: u64,
    ) -> Result<bool, Failure> {
        let record = self.seal(
            STORE_SESSIONS,
            &self.session_binding(entry),
            &payload(&open.key, &open.state, &open.digests),
        )?;
        let given: Vec<TableWrite<'_>> = tables.iter().map(SealedTable::given).collect();
        let write = Write {
            tables: &given,
            ..Write::put(&record, stored.earliest_due, stored.version, fence)
        };
        match self.inner.write(entry, &write) {
            Ok(written) => {
                stored.version = written.version;
                stored.state = record;
                Ok(true)
            }
            Err(WriteError::Conflict(_)) => Ok(false),
            Err(WriteError::Failed(failure)) => Err(failure),
        }
    }
}

/// The table and the entry of the last row of `page`, which the next page begins after.
fn last_of(page: &[TableRows]) -> Option<(String, Vec<u8>)> {
    let last = page.last()?;
    let row = last.rows.last()?;
    Some((last.table.clone(), row.key.clone()))
}

impl<S: SessionStore> SessionStore for Sealed<S> {
    /// The wrapped handle's machine, whose sessions this one keeps sealed.
    fn machine(&self) -> &str {
        self.inner.machine()
    }

    fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
        let entry = self.digest_of(key);
        let Some(stored) = self.inner.get(&entry)? else {
            return Ok(None);
        };
        let open = self.open_session(&entry, &stored.state)?;
        if open.key != key {
            return Err(SealError::Refused.into());
        }
        Ok(Some(Stored {
            state: open.state,
            ..stored
        }))
    }

    /// The session with its rows, each opened, once they are the rows its record was sealed with
    /// (module `tables`): refused otherwise, whole.
    fn load(&self, key: &str) -> Result<Option<Loaded>, Failure> {
        let entry = self.digest_of(key);
        let Some(loaded) = self.inner.load(&entry)? else {
            return Ok(None);
        };
        let open = self.open_session(&entry, &loaded.stored.state)?;
        if open.key != key {
            return Err(SealError::Refused.into());
        }
        let session = OfSession {
            entry: &entry,
            binding: &self.session_binding(&entry),
        };
        Ok(Some(Loaded {
            tables: self.open_tables(&session, &loaded.tables, &open.digests)?,
            bound: open.digests.bytes(),
            stored: Stored {
                state: open.state,
                ..loaded.stored
            },
        }))
    }

    fn rows_of(
        &self,
        key: &str,
        table: &str,
        keys: &[Vec<u8>],
    ) -> Result<Vec<Option<TableRow>>, Failure> {
        let entry = self.digest_of(key);
        let session = OfSession {
            entry: &entry,
            binding: &self.session_binding(&entry),
        };
        self.sealed_rows_of(&session, table, keys)
    }

    fn rows_after(
        &self,
        key: &str,
        after: Option<(&str, &[u8])>,
        limit: usize,
    ) -> Result<Vec<TableRows>, Failure> {
        let entry = self.digest_of(key);
        let session = OfSession {
            entry: &entry,
            binding: &self.session_binding(&entry),
        };
        self.sealed_rows_after(&session, after, limit)
    }

    /// The rows of the piece sealed for the session and the table, and counted by the digest the
    /// caller holds until a write names them (module `tables`).
    fn stage(&self, key: &str, stage: &Stage<'_>) -> Result<Staged, WriteError> {
        let entry = self.digest_of(key);
        let session = OfSession {
            entry: &entry,
            binding: &self.session_binding(&entry),
        };
        self.stage_rows(&session, stage)
    }

    fn arrange(&self, key: &str, table: &str, rows: &mut [TableRow]) {
        let entry = self.digest_of(key);
        let session = OfSession {
            entry: &entry,
            binding: &self.session_binding(&entry),
        };
        self.arrange_rows(&session, table, rows);
    }

    fn let_go(&self, now_ms: u64, limit: usize) -> Result<bool, Failure> {
        self.inner.let_go(now_ms, limit)
    }

    /// The session sealed under the entry of its key, each append sealed for its client's entry
    /// (module `outbox`), and each fact sealed for its stream and the position the wrapped store
    /// gives it (module `journal`), in one write of the wrapped store.
    fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        let sealed = self.seal_write(key, write)?;
        let appends = sealed.appends(write);
        let facts = sealed.facts();
        let observed = sealed.observed();
        let queue = sealed.enqueued();
        let rows = sealed.value_rows();
        let values = sealed.values(&rows);
        let ended = sealed.ended();
        let under = sealed.unders();
        let revoked = sealed.revoked();
        let tables = sealed.tables();
        let blobs = sealed.grants();
        let held = Held {
            appends: &appends,
            facts: &facts,
            observed: &observed,
            queue: &queue,
            values: &values,
            ended: &ended,
            under: &under,
            revoked: &revoked,
            tables: &tables,
            blobs: &blobs,
        };
        let written = self
            .inner
            .write(&sealed.entry, &sealed.given(write, held))?;
        Ok(Written {
            version: written.version,
            appended: Self::named(written.appended, write.outbox),
            queued: Self::named_queued(written.queued, write.queue),
            observed: written.observed,
            bound: sealed.bound,
        })
    }

    /// Every item sealed as [`Self::write`] and [`Self::acknowledge`] seal it, handed to the
    /// wrapped store as one batch (ADR 0109, D15), which decides each item; a write's appends
    /// are answered under their clients' names.
    fn write_many(&self, batch: &[Batched<'_>]) -> Result<Vec<Decided>, Failure> {
        let mut sealed = Vec::with_capacity(batch.len());
        // What this store refuses to seal is refused alone, with its place in the batch: the
        // wrapped store is asked for the others.
        let mut refused = Vec::new();
        for (at, item) in batch.iter().enumerate() {
            match self.seal_item(item) {
                Ok(item) => sealed.push(item),
                Err(failure) => match failure.kind() {
                    FailureKind::Refused => refused.push((at, failure)),
                    FailureKind::Away => return Err(failure),
                },
            }
        }
        let appends: Vec<Vec<Append<'_>>> = sealed
            .iter()
            .map(|item| match item {
                SealedItem::Write { held, write } => held.appends(write),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let facts: Vec<Vec<Fact<'_>>> = sealed
            .iter()
            .map(|item| match item {
                SealedItem::Write { held, .. } => held.facts(),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let observed: Vec<Vec<Observed<'_>>> = sealed
            .iter()
            .map(|item| match item {
                SealedItem::Write { held, .. } => held.observed(),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let queues: Vec<Vec<Enqueue<'_>>> = sealed
            .iter()
            .map(|item| match item {
                SealedItem::Write { held, .. } => held.enqueued(),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let rows: Vec<Vec<GivenRows<'_>>> = sealed
            .iter()
            .map(|item| match item {
                SealedItem::Write { held, .. } => held.value_rows(),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let values: Vec<Vec<ValueWrite<'_>>> = sealed
            .iter()
            .zip(&rows)
            .map(|(item, rows)| match item {
                SealedItem::Write { held, .. } => held.values(rows),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let ended: Vec<Vec<&str>> = sealed
            .iter()
            .map(|item| match item {
                SealedItem::Write { held, .. } => held.ended(),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let under: Vec<Vec<Under<'_>>> = sealed
            .iter()
            .map(|item| match item {
                SealedItem::Write { held, .. } => held.unders(),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let revoked: Vec<Vec<PersonKey<'_>>> = sealed
            .iter()
            .map(|item| match item {
                SealedItem::Write { held, .. } => held.revoked(),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let tables: Vec<Vec<TableWrite<'_>>> = sealed
            .iter()
            .map(|item| match item {
                SealedItem::Write { held, .. } => held.tables(),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let blobs: Vec<Vec<GrantChange<'_>>> = sealed
            .iter()
            .map(|item| match item {
                SealedItem::Write { held, .. } => held.grants(),
                SealedItem::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let given: Vec<Batched<'_>> = sealed
            .iter()
            .enumerate()
            .map(|(at, item)| match item {
                SealedItem::Write { held, write } => Batched::Write {
                    key: &held.entry,
                    write: held.given(
                        write,
                        Held {
                            appends: &appends[at],
                            facts: &facts[at],
                            observed: &observed[at],
                            queue: &queues[at],
                            values: &values[at],
                            ended: &ended[at],
                            under: &under[at],
                            revoked: &revoked[at],
                            tables: &tables[at],
                            blobs: &blobs[at],
                        },
                    ),
                },
                SealedItem::Acknowledge {
                    client,
                    incarnation,
                    through,
                    now_ms,
                } => Batched::Acknowledge {
                    client,
                    incarnation,
                    through: *through,
                    now_ms: *now_ms,
                },
            })
            .collect();
        let decided = self.inner.write_many(&given)?;
        if decided.len() != sealed.len() {
            return Err(Failure::new(format!(
                "the wrapped store answered {} items of a batch of {}",
                decided.len(),
                sealed.len()
            )));
        }
        let mut decided: Vec<Decided> = decided
            .into_iter()
            .zip(&sealed)
            .map(|(decided, item)| match (decided, item) {
                (Ok(Committed::Written(written)), SealedItem::Write { held, write }) => {
                    Ok(Committed::Written(Written {
                        version: written.version,
                        appended: Self::named(written.appended, write.outbox),
                        queued: Self::named_queued(written.queued, write.queue),
                        observed: written.observed,
                        bound: held.bound.clone(),
                    }))
                }
                (decided, _) => decided,
            })
            .collect();
        // In the order of their places, so that each is put where it was given.
        for (at, failure) in refused {
            decided.insert(at, Err(WriteError::Failed(failure)));
        }
        Ok(decided)
    }

    fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
        self.inner.due_before(ms, limit)
    }

    fn indexed(&self, key: &str) -> String {
        self.inner.indexed(&self.digest_of(key))
    }

    fn key_of(&self, indexed: &str) -> Result<Option<String>, Failure> {
        let Some(entry) = self.inner.key_of(indexed)? else {
            return Ok(None);
        };
        let Some(stored) = self.inner.get(&entry)? else {
            return Ok(None);
        };
        Ok(Some(self.open_session(&entry, &stored.state)?.key))
    }

    fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        self.inner.indexed_after(after, limit)
    }

    fn acquire(
        &self,
        key: &str,
        owner: &str,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Lease, AcquireError> {
        self.inner
            .acquire(&self.digest_of(key), owner, ttl_ms, now_ms)
    }

    fn renew(&self, key: &str, fence: u64, ttl_ms: u64, now_ms: u64) -> Result<Lease, LeaseError> {
        self.inner
            .renew(&self.digest_of(key), fence, ttl_ms, now_ms)
    }

    fn renew_many(
        &self,
        held: &[HeldLease<'_>],
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Vec<Result<Lease, LeaseError>>, Failure> {
        let named: Vec<String> = held.iter().map(|lease| self.digest_of(lease.key)).collect();
        self.inner
            .renew_many(&leases_named(held, &named), ttl_ms, now_ms)
    }

    fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
        self.inner.release(&self.digest_of(key), fence)
    }

    fn release_many(&self, held: &[HeldLease<'_>]) -> Result<Vec<Result<(), LeaseError>>, Failure> {
        let named: Vec<String> = held.iter().map(|lease| self.digest_of(lease.key)).collect();
        self.inner.release_many(&leases_named(held, &named))
    }

    fn append(
        &self,
        appends: &[Append<'_>],
        now_ms: u64,
    ) -> Result<Vec<Option<Appended>>, Failure> {
        self.append_sealed(appends, now_ms)
    }

    fn outbox(&self, client: &str) -> Result<Option<Outbox>, Failure> {
        self.outbox_sealed(client)
    }

    fn open_outbox(&self, client: &str, incarnation: &str, now_ms: u64) -> Result<Outbox, Failure> {
        self.open_outbox_sealed(client, incarnation, now_ms)
    }

    fn acknowledge(
        &self,
        client: &str,
        incarnation: &str,
        through: u64,
        now_ms: u64,
    ) -> Result<u64, Failure> {
        self.inner
            .acknowledge(&self.digest_of(client), incarnation, through, now_ms)
    }

    fn expire(&self, client: &str, before_ms: u64, limit: usize) -> Result<Expiry, Failure> {
        let expiry = self
            .inner
            .expire(&self.digest_of(client), before_ms, limit)?;
        Ok(Expiry {
            expired: expiry
                .expired
                .into_iter()
                .map(|expired| self.opened_expired(client, expired))
                .collect(),
            closed: expiry.closed,
        })
    }

    fn notes(&self, key: &str) -> Result<Vec<Note>, Failure> {
        self.inner
            .notes(&self.digest_of(key))?
            .into_iter()
            .map(|note| self.opened_note(note))
            .collect()
    }

    /// The outboxes as the wrapped store keeps them: the entries of their clients' names, which
    /// `SessionStore::indexed` answers for a name.
    fn outbox_clients_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<String>, Failure> {
        self.inner.outbox_clients_after(after, limit)
    }

    fn reseal_entry(
        &self,
        client: &str,
        number: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        self.reseal_entry_sealed(client, number, held, envelope)
    }

    fn reseal_note(
        &self,
        key: &str,
        id: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        self.reseal_note_sealed(key, id, held, envelope)
    }
}
