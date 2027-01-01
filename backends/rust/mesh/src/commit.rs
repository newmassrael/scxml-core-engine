// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The committer of a session store (docs/adr/0109, D15; SCE_MESH.md section 10.11): the
//! checkpoints of many sessions committed together, and nothing released before its commit.
//!
//! Group commit, as a database writes the commits of many transactions in one flush of its log
//! and answers each after it (PostgreSQL's `commit_delay`, InnoDB's group commit). A session
//! seals its checkpoint (section 10.11, step 1) and hands the write to the committer
//! ([`Committer::write`]); the committer writes everything handed to it since its last commit in
//! one transaction of the store ([`SessionStore::write_many`]), one savepoint per write, so a write
//! whose version or fence the store refuses is answered refused and the others commit; and it
//! answers each write once the transaction is durable, which is when the session that handed it
//! tells its endpoint (step 3) and releases what the checkpoint holds. An acknowledgement of a
//! durable client's outbox (docs/adr/0109, D10) is handed the same way
//! ([`Committer::acknowledge`]) and joins the same batches. A caller that has many writes at once,
//! a pool that stops (docs/adr/0248, D6), hands them together (`Committer::write_together`), so
//! that one commit takes them all, or as few as hold the rows they move.
//!
//! No thread of its own runs it: the first caller that finds no commit going on leads one. It
//! takes everything handed so far, writes it, answers it, and lets the next caller that finds its
//! write unanswered lead the next commit, which therefore starts as soon as the one before it
//! ended and takes what arrived meanwhile. Under load a commit holds as many writes as arrived
//! while the one before it was written; alone, a write is committed at once, as it would be
//! without the committer. So no delay is added, unless the deployment asks for one
//! (`sessions.commit_delay_us`): a leader then waits that long before it takes its batch, so that
//! writes arriving in that time join it. A commit moves no more rows of the tables of sessions
//! than one transaction may, for the other processes that wait for it (docs/adr/0249, D10): the
//! writes past that are the next commit's.
//!
//! The durability of each write is the one it would have had alone: a write is answered only
//! once the transaction that holds it is durable, and a caller blocks until then, as it would on
//! the store. What a batch shares is the cost of making it durable.
//!
//! Each commit reports how long the store took to make it durable and how many items it held
//! (docs/adr/0109, D16): `sce_store_commit_duration_seconds` and `sce_store_commit_batch_size`.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use sce_rust_metrics::{Histogram, Metrics};
use sce_rust_runtime::saved_state::{SavedRow, SavedRows, SavedTable};
use sce_rust_session_store::blob::{Grant, GrantChange, Holder, HolderKind};
use sce_rust_session_store::tables::IN_ONE_WRITE;
use sce_rust_session_store::{
    ActorName, Address, Addressee, Append, Batched, Change, Committed, Decided, Edit, Enqueue,
    Extent, Fact, FactData, Failure, FailureKind, Generation, Journal, KeptIdentity, Markers,
    Observed, PersonKey, Published, Read, Row, SessionStore, Staged, TableChange, TableRow,
    TableWrite, Under, ValueWrite, Write, WriteError, Written,
};

/// The committer of one store. See the module documentation.
pub struct Committer {
    store: Arc<dyn SessionStore>,
    /// How long a leader waits before it takes its batch: deploy.yaml's
    /// `sessions.commit_delay_us`.
    delay: Duration,
    queue: Mutex<Queue>,
    /// Signalled whenever a commit ended: its answers are in the queue, and no commit is going on.
    ended: Condvar,
    /// What each commit is reported to (docs/adr/0109, D16), and what the pool and the outboxes
    /// that commit through it report to.
    metrics: Arc<dyn Metrics>,
}

/// What the committer holds between its callers.
#[derive(Default)]
struct Queue {
    /// What was handed and is in no commit yet, each with its ticket, in the order handed.
    handed: Vec<(u64, Item)>,
    /// Whether a commit is going on.
    leading: bool,
    /// The ticket the next item handed takes.
    next_ticket: u64,
    /// The decision of each item a commit ended, by its ticket, until its caller takes it.
    answers: BTreeMap<u64, Decided>,
}

impl Queue {
    /// Hand `item` over to the next commit, and the ticket its decision is answered under.
    fn hand(&mut self, item: Item) -> u64 {
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        self.handed.push((ticket, item));
        ticket
    }

    /// Take the items of the next commit from what was handed: all of it, unless they move more
    /// rows of tables than one transaction may ([`IN_ONE_WRITE`], docs/adr/0249, D10). Then those
    /// handed first that do not, or the first alone, and the rest is the commit's after it.
    fn next_batch(&mut self) -> Vec<(u64, Item)> {
        let mut room = IN_ONE_WRITE;
        let within = self
            .handed
            .iter()
            .take_while(|(_, item)| match room.less(item.extent()) {
                Some(less) => {
                    room = less;
                    true
                }
                None => false,
            })
            .count();
        let rest = self.handed.split_off(within.max(1).min(self.handed.len()));
        core::mem::replace(&mut self.handed, rest)
    }
}

/// One item handed to the committer, owned: the caller that handed it waits, and the leader that
/// writes it may be another thread.
enum Item {
    Write {
        key: String,
        /// Boxed, since a write holds far more than an acknowledgement and the queue holds its
        /// items by value.
        write: Box<HeldWrite>,
    },
    Acknowledge {
        client: String,
        incarnation: String,
        through: u64,
        now_ms: u64,
    },
}

impl Item {
    /// How much of the rows of tables it moves.
    fn extent(&self) -> Extent {
        match self {
            Item::Write { write, .. } => write
                .tables
                .iter()
                .map(HeldTable::extent)
                .fold(Extent::NONE, Extent::with),
            Item::Acknowledge { .. } => Extent::NONE,
        }
    }
}

/// A [`Write`] as the committer holds it, and as a pool that seals many before it hands any holds
/// each of them.
pub(crate) struct HeldWrite {
    /// The state and earliest due of a write that keeps the session; `None` for a removal.
    keep: Option<(Vec<u8>, Option<u64>)>,
    expected_version: u64,
    fence: u64,
    outbox: Vec<HeldAppend>,
    journal: Option<HeldJournal>,
    /// The changes of other systems it observes (docs/adr/0243, D2).
    observed: Vec<HeldObserved>,
    notes_through: u64,
    now_ms: u64,
    sessions: Vec<String>,
    /// The entries of the journal the session left (docs/adr/0243, D6), by their positions.
    left: Vec<u64>,
    /// The operations the session is done with (docs/adr/0150, the amendment of 2026-12-27).
    over: Vec<KeptIdentity>,
    /// The incarnations the write was made under (docs/adr/0113, D5), each with its member's name.
    under: Vec<(String, u64)>,
    /// What it does to the changelogs of the session's values (docs/adr/0152, D2).
    values: Vec<HeldValue>,
    /// The envelopes it queues over store bindings (docs/adr/0182, D2).
    queue: Vec<HeldEnqueue>,
    /// The persons whose delegations it ends (docs/adr/0238, step 8), each by its issuer and its
    /// subject.
    revoked: Vec<(String, String)>,
    /// What it does to the tables the session keeps by their rows (docs/adr/0249, D3).
    tables: Vec<HeldTable>,
    /// The grants of blobs it gives and ends (docs/adr/0153, D3).
    blobs: Vec<HeldGrant>,
    /// What the store said binds those rows, at the session's write before.
    bound: Vec<u8>,
}

/// A [`TableWrite`] as the committer holds it (docs/adr/0249, D3).
pub(crate) struct HeldTable {
    table: String,
    rows: u64,
    change: HeldTableChange,
}

/// A [`TableChange`] as the committer holds it.
enum HeldTableChange {
    Moved {
        removed: Vec<Vec<u8>>,
        put: Vec<TableRow>,
    },
    Whole {
        rows: Vec<TableRow>,
    },
    Staged {
        number: u64,
        bound: Vec<u8>,
    },
    Dropped,
}

impl HeldTable {
    fn of(write: &TableWrite<'_>) -> Self {
        HeldTable {
            table: write.table.to_string(),
            rows: write.rows,
            change: match write.change {
                TableChange::Moved { removed, put } => HeldTableChange::Moved {
                    removed: removed.to_vec(),
                    put: put.to_vec(),
                },
                TableChange::Whole { rows } => HeldTableChange::Whole {
                    rows: rows.to_vec(),
                },
                TableChange::Staged { number, bound } => HeldTableChange::Staged {
                    number,
                    bound: bound.to_vec(),
                },
                TableChange::Dropped => HeldTableChange::Dropped,
            },
        }
    }

    /// The name of the table.
    pub(crate) fn name(&self) -> &str {
        &self.table
    }

    /// Every row of the table, when the write gives it whole.
    pub(crate) fn whole(&self) -> Option<&[TableRow]> {
        match &self.change {
            HeldTableChange::Whole { rows } => Some(rows),
            HeldTableChange::Moved { .. }
            | HeldTableChange::Staged { .. }
            | HeldTableChange::Dropped => None,
        }
    }

    /// Have `arrange` put the rows of the table, which is given its name, in another order, when the
    /// write gives it whole.
    pub(crate) fn arrange(&mut self, arrange: impl FnOnce(&str, &mut [TableRow])) {
        if let HeldTableChange::Whole { rows } = &mut self.change {
            arrange(&self.table, rows);
        }
    }

    /// How much the write moves of the table's rows: none by naming them, or by taking them from the
    /// session.
    pub(crate) fn extent(&self) -> Extent {
        match &self.change {
            HeldTableChange::Moved { removed, put } => Extent::of(put).with(Extent {
                rows: removed.len(),
                bytes: removed.iter().map(Vec::len).sum(),
            }),
            HeldTableChange::Whole { rows } => Extent::of(rows),
            HeldTableChange::Staged { .. } | HeldTableChange::Dropped => Extent::NONE,
        }
    }

    /// The table given whole, whose rows were staged as `staged` says (docs/adr/0249, D10): the
    /// write names them.
    pub(crate) fn staged(self, staged: Staged) -> Self {
        HeldTable {
            change: HeldTableChange::Staged {
                number: staged.number,
                bound: staged.bound,
            },
            ..self
        }
    }

    /// What a write that keeps the machine that saved `table` does to it (docs/adr/0249, D3):
    /// nothing, when no row of it moved since the store kept the last.
    pub(crate) fn of_saved(table: SavedTable) -> Option<Self> {
        fn rows(saved: Vec<SavedRow>) -> Vec<TableRow> {
            saved
                .into_iter()
                .map(|SavedRow { key, place, value }| TableRow { key, place, value })
                .collect()
        }
        if !table.has_moved() {
            return None;
        }
        Some(HeldTable {
            table: table.table.to_string(),
            rows: table.rows,
            change: match table.saved {
                SavedRows::Moved { removed, put } => HeldTableChange::Moved {
                    removed,
                    put: rows(put),
                },
                SavedRows::Whole(whole) => HeldTableChange::Whole { rows: rows(whole) },
            },
        })
    }

    /// The table `table` the store holds of a session whose machine keeps none by that name
    /// (docs/adr/0249, D5): its rows go.
    pub(crate) fn dropped(table: &str) -> Self {
        HeldTable {
            table: table.to_string(),
            rows: 0,
            change: HeldTableChange::Dropped,
        }
    }

    /// What the write does to the table, as a [`Write`] names it.
    pub(crate) fn table(&self) -> TableWrite<'_> {
        TableWrite {
            table: &self.table,
            rows: self.rows,
            change: match &self.change {
                HeldTableChange::Moved { removed, put } => TableChange::Moved { removed, put },
                HeldTableChange::Whole { rows } => TableChange::Whole { rows },
                HeldTableChange::Staged { number, bound } => TableChange::Staged {
                    number: *number,
                    bound,
                },
                HeldTableChange::Dropped => TableChange::Dropped,
            },
        }
    }
}

/// A [`GrantChange`] as the committer holds it.
enum HeldGrant {
    Give {
        address: Address,
        holder: (HolderKind, String),
        handle: String,
        until_ms: Option<u64>,
        by: Option<ActorName>,
        sealed: Vec<u8>,
    },
    Lease {
        address: Address,
        holder: (HolderKind, String),
        handle: String,
        until_ms: u64,
        sealed: Vec<u8>,
    },
    End {
        holder: (HolderKind, String),
        handle: String,
    },
    EndAll {
        holder: (HolderKind, String),
    },
}

impl HeldGrant {
    fn of(change: &GrantChange<'_>) -> Self {
        let held = |holder: &Holder<'_>| (holder.kind, holder.id.to_string());
        match change {
            GrantChange::Give { address, grant } => HeldGrant::Give {
                address: **address,
                holder: held(&grant.holder),
                handle: grant.handle.to_string(),
                until_ms: grant.until_ms,
                by: grant.by.map(|by| by.to_name()),
                sealed: grant.sealed.to_vec(),
            },
            GrantChange::Lease {
                address,
                holder,
                handle,
                until_ms,
                sealed,
            } => HeldGrant::Lease {
                address: **address,
                holder: held(holder),
                handle: handle.to_string(),
                until_ms: *until_ms,
                sealed: sealed.to_vec(),
            },
            GrantChange::End { holder, handle } => HeldGrant::End {
                holder: held(holder),
                handle: handle.to_string(),
            },
            GrantChange::EndAll { holder } => HeldGrant::EndAll {
                holder: held(holder),
            },
        }
    }

    /// The change it is, as a [`Write`] names it.
    fn change(&self) -> GrantChange<'_> {
        fn of((kind, id): &(HolderKind, String)) -> Holder<'_> {
            Holder { kind: *kind, id }
        }
        match self {
            HeldGrant::Give {
                address,
                holder,
                handle,
                until_ms,
                by,
                sealed,
            } => GrantChange::Give {
                address,
                grant: Grant {
                    holder: of(holder),
                    handle,
                    until_ms: *until_ms,
                    by: by.as_ref().map(ActorName::actor),
                    sealed,
                },
            },
            HeldGrant::Lease {
                address,
                holder,
                handle,
                until_ms,
                sealed,
            } => GrantChange::Lease {
                address,
                holder: of(holder),
                handle,
                until_ms: *until_ms,
                sealed,
            },
            HeldGrant::End { holder, handle } => GrantChange::End {
                holder: of(holder),
                handle,
            },
            HeldGrant::EndAll { holder } => GrantChange::EndAll { holder: of(holder) },
        }
    }
}

/// An [`Enqueue`] as the committer holds it.
struct HeldEnqueue {
    receiver: String,
    key: String,
    envelope: Vec<u8>,
    blobs: Vec<Address>,
}

impl HeldEnqueue {
    /// Refused for an envelope whose bytes are made at its position, as a fact is
    /// ([`HeldJournal::of`]): the committer holds bytes alone.
    fn of(enqueue: &Enqueue<'_>) -> Result<Self, Failure> {
        match enqueue.envelope {
            FactData::Bytes(envelope) => Ok(HeldEnqueue {
                receiver: enqueue.receiver.to_string(),
                key: enqueue.key.to_string(),
                envelope: envelope.to_vec(),
                blobs: enqueue.blobs.to_vec(),
            }),
            FactData::AtPosition(_) => Err(Failure::refused(
                "an envelope handed to the committer gives its bytes, not what makes them",
            )),
        }
    }
}

/// A [`ValueWrite`] as the committer holds it.
struct HeldValue {
    value: String,
    viewer: String,
    edit: HeldEdit,
}

/// An [`Edit`] as the committer holds it.
enum HeldEdit {
    Start {
        generation: Generation,
        rows: Vec<HeldRow>,
    },
    Change {
        rows: Vec<HeldRow>,
        removed: Vec<Vec<u8>>,
        markers: Markers,
    },
    Drop,
}

/// A [`Row`] as the committer holds it.
struct HeldRow {
    key: Vec<u8>,
    bytes: Vec<u8>,
    blobs: Vec<Address>,
    sealed_key: Vec<u8>,
    sealed: Vec<u8>,
}

impl HeldRow {
    /// `rows`, held.
    fn all(rows: &[Row<'_>]) -> Vec<Self> {
        rows.iter()
            .map(|row| HeldRow {
                key: row.key.to_vec(),
                bytes: row.bytes.to_vec(),
                blobs: row.blobs.to_vec(),
                sealed_key: row.sealed_key.to_vec(),
                sealed: row.sealed.to_vec(),
            })
            .collect()
    }

    /// The row it is, as a [`ValueWrite`] names it.
    fn row(&self) -> Row<'_> {
        Row {
            key: &self.key,
            bytes: &self.bytes,
            blobs: &self.blobs,
            sealed_key: &self.sealed_key,
            sealed: &self.sealed,
        }
    }
}

impl HeldValue {
    fn of(value: &ValueWrite<'_>) -> Self {
        HeldValue {
            value: value.of.value.to_string(),
            viewer: value.of.viewer.to_string(),
            edit: match value.edit {
                Edit::Start { generation, rows } => HeldEdit::Start {
                    generation: *generation,
                    rows: HeldRow::all(rows),
                },
                Edit::Change {
                    rows,
                    removed,
                    markers,
                } => HeldEdit::Change {
                    rows: HeldRow::all(rows),
                    removed: removed.iter().map(|key| key.to_vec()).collect(),
                    markers,
                },
                Edit::Drop => HeldEdit::Drop,
            },
        }
    }
}

/// A [`Journal`] as the committer holds it (docs/adr/0114).
struct HeldJournal {
    machine: String,
    facts: Vec<HeldFact>,
}

/// A [`Fact`] as the committer holds it.
struct HeldFact {
    schema: String,
    revision: u32,
    data: Vec<u8>,
    valid_ms: Option<i64>,
    /// Who the fact was said for (docs/adr/0116, D7).
    actor: Option<ActorName>,
    /// What it was decided having read (docs/adr/0116, D5).
    read: Vec<Read>,
    /// The blobs its data names (docs/adr/0153, D3).
    blobs: Vec<Address>,
}

impl HeldFact {
    /// Refused for a fact whose bytes are made at its position: the maker is its caller's, and the
    /// leader that writes the batch may be another thread, so the committer holds bytes alone. A
    /// store that makes them wraps the store the committer commits to, below it.
    fn of(fact: &Fact<'_>) -> Result<Self, Failure> {
        match fact.data {
            FactData::Bytes(data) => Ok(HeldFact {
                schema: fact.schema.to_string(),
                revision: fact.revision,
                data: data.to_vec(),
                valid_ms: fact.valid_ms,
                actor: fact.actor.map(|actor| actor.to_name()),
                read: fact.read.to_vec(),
                blobs: fact.blobs.to_vec(),
            }),
            FactData::AtPosition(_) => Err(Failure::refused(
                "a fact handed to the committer gives its bytes, not what makes them",
            )),
        }
    }

    /// The fact it is, as a [`Write`] names it.
    fn fact(&self) -> Fact<'_> {
        Fact {
            schema: &self.schema,
            revision: self.revision,
            data: FactData::Bytes(&self.data),
            valid_ms: self.valid_ms,
            actor: self.actor.as_ref().map(ActorName::actor),
            read: &self.read,
            blobs: &self.blobs,
        }
    }
}

impl HeldJournal {
    /// Refused for a fact whose bytes are made at its position ([`HeldFact::of`]).
    fn of(journal: &Journal<'_>) -> Result<Self, Failure> {
        Ok(HeldJournal {
            machine: journal.machine.to_string(),
            facts: journal
                .facts
                .iter()
                .map(HeldFact::of)
                .collect::<Result<Vec<HeldFact>, Failure>>()?,
        })
    }
}

/// An [`Observed`] as the committer holds it (docs/adr/0243, D2).
struct HeldObserved {
    name: String,
    origin: String,
    version: Vec<u8>,
    fact: HeldFact,
}

impl HeldObserved {
    /// Refused for a fact whose bytes are made at its position ([`HeldFact::of`]).
    fn of(observed: &Observed<'_>) -> Result<Self, Failure> {
        Ok(HeldObserved {
            name: observed.name.to_string(),
            origin: observed.origin.to_string(),
            version: observed.version.to_vec(),
            fact: HeldFact::of(&observed.fact)?,
        })
    }

    /// The observation it is, as a [`Write`] names it.
    fn observed(&self) -> Observed<'_> {
        Observed {
            name: &self.name,
            origin: &self.origin,
            version: &self.version,
            fact: self.fact.fact(),
        }
    }
}

/// What a [`HeldWrite`] gives the store in place of what it holds, each made by it
/// ([`HeldWrite::appends`], [`HeldWrite::facts`], [`HeldWrite::observed`], [`HeldWrite::ended`],
/// [`HeldWrite::unders`], [`HeldWrite::values`], [`HeldWrite::enqueued`],
/// [`HeldWrite::revoked`], [`HeldWrite::tables`] and [`HeldWrite::grants`]) and held while the store
/// is given it.
#[derive(Clone, Copy)]
struct Given<'a> {
    appends: &'a [Append<'a>],
    facts: &'a [Fact<'a>],
    observed: &'a [Observed<'a>],
    ended: &'a [&'a str],
    under: &'a [Under<'a>],
    values: &'a [ValueWrite<'a>],
    queue: &'a [Enqueue<'a>],
    revoked: &'a [PersonKey<'a>],
    tables: &'a [TableWrite<'a>],
    blobs: &'a [GrantChange<'a>],
}

/// An [`Append`] as the committer holds it.
struct HeldAppend {
    client: String,
    incarnation: String,
    sender: Option<String>,
    under: Option<u64>,
    addressed: Addressee,
    envelope: Vec<u8>,
    blobs: Vec<Address>,
}

impl HeldWrite {
    /// `write`, held. Refused for one with a fact or an envelope whose bytes are made at its
    /// position ([`HeldFact::of`]).
    pub(crate) fn of(write: &Write<'_>) -> Result<Self, Failure> {
        Ok(HeldWrite {
            keep: match write.change {
                Change::Keep {
                    state,
                    earliest_due,
                } => Some((state.to_vec(), earliest_due)),
                Change::Remove => None,
            },
            expected_version: write.expected_version,
            fence: write.fence,
            outbox: write
                .outbox
                .iter()
                .map(|append| HeldAppend {
                    client: append.client.to_string(),
                    incarnation: append.incarnation.to_string(),
                    sender: append.sender.map(str::to_string),
                    under: append.under,
                    addressed: append.addressed,
                    envelope: append.envelope.to_vec(),
                    blobs: append.blobs.to_vec(),
                })
                .collect(),
            journal: write.journal.as_ref().map(HeldJournal::of).transpose()?,
            observed: write
                .observed
                .iter()
                .map(HeldObserved::of)
                .collect::<Result<Vec<HeldObserved>, Failure>>()?,
            notes_through: write.notes_through,
            now_ms: write.now_ms,
            sessions: write.sessions.iter().map(|id| id.to_string()).collect(),
            left: write.left.to_vec(),
            over: write.over.to_vec(),
            under: write
                .under
                .iter()
                .map(|under| (under.member.to_string(), under.incarnation))
                .collect(),
            values: write.values.iter().map(HeldValue::of).collect(),
            queue: write
                .queue
                .iter()
                .map(HeldEnqueue::of)
                .collect::<Result<Vec<HeldEnqueue>, Failure>>()?,
            revoked: write
                .revoked
                .iter()
                .map(|person| (person.issuer.to_string(), person.subject.to_string()))
                .collect(),
            tables: write.tables.iter().map(HeldTable::of).collect(),
            blobs: write.blobs.iter().map(HeldGrant::of).collect(),
            bound: write.bound.to_vec(),
        })
    }

    /// Its envelopes, as a [`Write`] names them.
    fn enqueued(&self) -> Vec<Enqueue<'_>> {
        self.queue
            .iter()
            .map(|held| Enqueue {
                receiver: &held.receiver,
                key: &held.key,
                envelope: FactData::Bytes(&held.envelope),
                blobs: &held.blobs,
            })
            .collect()
    }

    /// Its appends, as a [`Write`] names them.
    fn appends(&self) -> Vec<Append<'_>> {
        self.outbox
            .iter()
            .map(|append| Append {
                client: &append.client,
                incarnation: &append.incarnation,
                sender: append.sender.as_deref(),
                under: append.under,
                addressed: append.addressed,
                envelope: &append.envelope,
                blobs: &append.blobs,
            })
            .collect()
    }

    /// Its facts, as a [`Write`] names them.
    fn facts(&self) -> Vec<Fact<'_>> {
        self.journal
            .iter()
            .flat_map(|journal| &journal.facts)
            .map(HeldFact::fact)
            .collect()
    }

    /// Its observations, as a [`Write`] names them.
    fn observed(&self) -> Vec<Observed<'_>> {
        self.observed.iter().map(HeldObserved::observed).collect()
    }

    /// The sessions a removal ends, as a [`Write`] names them.
    fn ended(&self) -> Vec<&str> {
        self.sessions.iter().map(String::as_str).collect()
    }

    /// The incarnations it was made under, as a [`Write`] names them.
    fn unders(&self) -> Vec<Under<'_>> {
        self.under
            .iter()
            .map(|(member, incarnation)| Under {
                member: member.as_str(),
                incarnation: *incarnation,
            })
            .collect()
    }

    /// The persons whose delegations it ends, as a [`Write`] names them.
    fn revoked(&self) -> Vec<PersonKey<'_>> {
        self.revoked
            .iter()
            .map(|(issuer, subject)| PersonKey { issuer, subject })
            .collect()
    }

    /// What it does to the session's tables, as a [`Write`] names it.
    fn tables(&self) -> Vec<TableWrite<'_>> {
        self.tables.iter().map(HeldTable::table).collect()
    }

    /// The grants of blobs it gives and ends, as a [`Write`] names them.
    fn grants(&self) -> Vec<GrantChange<'_>> {
        self.blobs.iter().map(HeldGrant::change).collect()
    }

    /// The rows each of its values keeps, as a [`ValueWrite`] names them, in the order of its values.
    fn value_rows(&self) -> Vec<Vec<Row<'_>>> {
        self.values
            .iter()
            .map(|value| match &value.edit {
                HeldEdit::Start { rows, .. } | HeldEdit::Change { rows, .. } => {
                    rows.iter().map(HeldRow::row).collect()
                }
                HeldEdit::Drop => Vec::new(),
            })
            .collect()
    }

    /// The keys each of its values removes, in the order of its values.
    fn value_removals(&self) -> Vec<Vec<&[u8]>> {
        self.values
            .iter()
            .map(|value| match &value.edit {
                HeldEdit::Change { removed, .. } => removed.iter().map(Vec::as_slice).collect(),
                HeldEdit::Start { .. } | HeldEdit::Drop => Vec::new(),
            })
            .collect()
    }

    /// Its values, as a [`Write`] names them, with `rows` and `removed` as
    /// [`Self::value_rows`] and [`Self::value_removals`] gave them.
    fn values<'a>(
        &'a self,
        rows: &'a [Vec<Row<'a>>],
        removed: &'a [Vec<&'a [u8]>],
    ) -> Vec<ValueWrite<'a>> {
        self.values
            .iter()
            .zip(rows.iter().zip(removed))
            .map(|(value, (rows, removed))| ValueWrite {
                of: Published {
                    value: &value.value,
                    viewer: &value.viewer,
                },
                edit: match &value.edit {
                    HeldEdit::Start { generation, .. } => Edit::Start {
                        generation,
                        rows: rows.as_slice(),
                    },
                    HeldEdit::Change { markers, .. } => Edit::Change {
                        rows: rows.as_slice(),
                        removed: removed.as_slice(),
                        markers: *markers,
                    },
                    HeldEdit::Drop => Edit::Drop,
                },
            })
            .collect()
    }

    /// The [`Write`] it is, with what `given` holds in place of what it holds.
    fn written<'a>(&'a self, given: Given<'a>) -> Write<'a> {
        Write {
            change: match &self.keep {
                Some((state, earliest_due)) => Change::Keep {
                    state: state.as_slice(),
                    earliest_due: *earliest_due,
                },
                None => Change::Remove,
            },
            expected_version: self.expected_version,
            fence: self.fence,
            outbox: given.appends,
            journal: self.journal.as_ref().map(|journal| Journal {
                machine: &journal.machine,
                facts: given.facts,
            }),
            observed: given.observed,
            notes_through: self.notes_through,
            now_ms: self.now_ms,
            sessions: given.ended,
            left: &self.left,
            over: &self.over,
            under: given.under,
            values: given.values,
            queue: given.queue,
            revoked: given.revoked,
            tables: given.tables,
            blobs: given.blobs,
            bound: &self.bound,
        }
    }
}

/// The batch a commit writes, answered when it is dropped: with what the store decided once the
/// commit ended, or, when the leader unwound before it ended (a store that panicked), with a
/// failure for each item, so that no caller waits for a commit that will never end.
struct Leading<'a> {
    committer: &'a Committer,
    tickets: Vec<u64>,
    decided: Option<Vec<Decided>>,
}

impl Drop for Leading<'_> {
    fn drop(&mut self) {
        let decided = self.decided.take();
        let mut queue = lock(&self.committer.queue);
        queue.leading = false;
        match decided {
            Some(decided) => queue
                .answers
                .extend(self.tickets.iter().copied().zip(decided)),
            None => {
                for ticket in &self.tickets {
                    queue.answers.insert(
                        *ticket,
                        Err(WriteError::Failed(Failure::new(
                            "the commit that held this write did not end: its writer unwound",
                        ))),
                    );
                }
            }
        }
        drop(queue);
        self.committer.ended.notify_all();
    }
}

impl Committer {
    /// The committer of `store`, whose leader waits `delay` before it takes a batch: deploy.yaml's
    /// `sessions.commit_delay_us`, `Duration::ZERO` for none.
    pub fn new(store: Arc<dyn SessionStore>, delay: Duration) -> Self {
        Self::observed(store, delay, sce_rust_metrics::none())
    }

    /// [`Self::new`], reporting each commit's duration and size to `metrics` (docs/adr/0109,
    /// D16).
    pub fn observed(
        store: Arc<dyn SessionStore>,
        delay: Duration,
        metrics: Arc<dyn Metrics>,
    ) -> Self {
        Committer {
            store,
            delay,
            queue: Mutex::new(Queue::default()),
            ended: Condvar::new(),
            metrics,
        }
    }

    /// The store it commits to, which its callers read directly: a read waits for no commit.
    pub fn store(&self) -> &Arc<dyn SessionStore> {
        &self.store
    }

    /// What it reports to, which the pool and the outboxes that commit through it report to too.
    pub fn metrics(&self) -> &Arc<dyn Metrics> {
        &self.metrics
    }

    /// Whether the store answers a read now: the readiness of what keeps its state in it
    /// (docs/adr/0109, D16). The read is a listing of the sessions due at the first moment of the
    /// epoch, one row at most, which every store serves from its index of dues and whose answer
    /// is not looked at; it waits for no commit, and blocks for as long as the store does.
    pub fn store_answers(&self) -> bool {
        self.store.due_before(0, 1).is_ok()
    }

    /// Commit `write` to the session `key` names, with whatever else is handed meanwhile, and
    /// answer what [`SessionStore::write`] would have answered, once the transaction that holds
    /// it is durable. A write refused for its version or its fence is refused alone.
    pub fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        self.write_held(key, HeldWrite::of(write).map_err(WriteError::Failed)?)
    }

    /// [`Self::write`], of a write already held.
    pub(crate) fn write_held(&self, key: &str, write: HeldWrite) -> Result<Written, WriteError> {
        written(self.commit(Item::Write {
            key: key.to_string(),
            write: Box::new(write),
        }))
    }

    /// Commit every one of `writes`, each to the session its key names, in one transaction, or in as
    /// few as hold the rows of tables they move, with whatever else is handed meanwhile, and answer each as [`Self::write`] would, in their order
    /// (docs/adr/0248, D6).
    pub(crate) fn write_together(
        &self,
        writes: Vec<(String, HeldWrite)>,
    ) -> Vec<Result<Written, WriteError>> {
        // Handed with the queue held, so that no commit takes some and leaves room for the others.
        let mut queue = lock(&self.queue);
        let tickets: Vec<u64> = writes
            .into_iter()
            .map(|(key, write)| {
                queue.hand(Item::Write {
                    key,
                    write: Box::new(write),
                })
            })
            .collect();
        let mut answers = Vec::with_capacity(tickets.len());
        for ticket in tickets {
            let (back, decided) = self.decision(queue, ticket);
            queue = back;
            answers.push(written(decided));
        }
        answers
    }

    /// Commit the acknowledgement of `client`'s outbox through `through` in `incarnation` at
    /// `now_ms`, with whatever else is handed meanwhile, and answer how many entries it deleted,
    /// once the transaction that holds it is durable (docs/adr/0109, D10).
    pub fn acknowledge(
        &self,
        client: &str,
        incarnation: &str,
        through: u64,
        now_ms: u64,
    ) -> Result<u64, Failure> {
        let item = Item::Acknowledge {
            client: client.to_string(),
            incarnation: incarnation.to_string(),
            through,
            now_ms,
        };
        match self.commit(item) {
            Ok(Committed::Acknowledged(deleted)) => Ok(deleted),
            Ok(Committed::Written(_)) => Err(Failure::new(
                "the store answered an acknowledgement as a write",
            )),
            Err(WriteError::Failed(failure)) => Err(failure),
            // An acknowledgement carries no version or fence; a store that refuses one for
            // either has failed to keep the contract.
            Err(WriteError::Conflict(conflict)) => Err(Failure::new(conflict)),
        }
    }

    /// How many items were handed and are in no commit yet: what the next commit takes.
    pub fn waiting(&self) -> usize {
        lock(&self.queue).handed.len()
    }

    /// Hand `item` over and wait for its decision.
    fn commit(&self, item: Item) -> Decided {
        let mut queue = lock(&self.queue);
        let ticket = queue.hand(item);
        self.decision(queue, ticket).1
    }

    /// The decision of the item handed under `ticket`, once there is one: lead a commit whenever
    /// none is going on and it is not answered yet. Gives `queue` back with it.
    fn decision<'a>(
        &'a self,
        mut queue: MutexGuard<'a, Queue>,
        ticket: u64,
    ) -> (MutexGuard<'a, Queue>, Decided) {
        loop {
            if let Some(decided) = queue.answers.remove(&ticket) {
                return (queue, decided);
            }
            if queue.leading {
                queue = self
                    .ended
                    .wait(queue)
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            queue.leading = true;
            drop(queue);
            self.lead();
            queue = lock(&self.queue);
        }
    }

    /// Lead one commit: wait the delay, take everything handed that one transaction may hold
    /// ([`Queue::next_batch`]), write it in one and answer each item ([`Leading`]).
    fn lead(&self) {
        if !self.delay.is_zero() {
            std::thread::sleep(self.delay);
        }
        let batch = lock(&self.queue).next_batch();
        let mut leading = Leading {
            committer: self,
            tickets: batch.iter().map(|(ticket, _)| *ticket).collect(),
            decided: None,
        };
        leading.decided = Some(self.write_batch(&batch));
    }

    /// Write `batch` in one transaction of the store, and the decision of each item, in order. A
    /// transaction the store could not make, or an answer that is not one per item, fails each
    /// item: nothing of the batch is known to be durable.
    fn write_batch(&self, batch: &[(u64, Item)]) -> Vec<Decided> {
        let appends: Vec<Vec<Append<'_>>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.appends(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let facts: Vec<Vec<Fact<'_>>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.facts(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let observed: Vec<Vec<Observed<'_>>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.observed(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let ended: Vec<Vec<&str>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.ended(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let unders: Vec<Vec<Under<'_>>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.unders(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let value_rows: Vec<Vec<Vec<Row<'_>>>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.value_rows(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let value_removals: Vec<Vec<Vec<&[u8]>>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.value_removals(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let values: Vec<Vec<ValueWrite<'_>>> = batch
            .iter()
            .zip(value_rows.iter().zip(&value_removals))
            .map(|((_, item), (rows, removed))| match item {
                Item::Write { write, .. } => write.values(rows, removed),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let queues: Vec<Vec<Enqueue<'_>>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.enqueued(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let revoked: Vec<Vec<PersonKey<'_>>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.revoked(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let tables: Vec<Vec<TableWrite<'_>>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.tables(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let blobs: Vec<Vec<GrantChange<'_>>> = batch
            .iter()
            .map(|(_, item)| match item {
                Item::Write { write, .. } => write.grants(),
                Item::Acknowledge { .. } => Vec::new(),
            })
            .collect();
        let given: Vec<Batched<'_>> = batch
            .iter()
            .enumerate()
            .map(|(at, (_, item))| match item {
                Item::Write { key, write } => Batched::Write {
                    key: key.as_str(),
                    write: write.written(Given {
                        appends: &appends[at],
                        facts: &facts[at],
                        observed: &observed[at],
                        ended: &ended[at],
                        under: &unders[at],
                        values: &values[at],
                        queue: &queues[at],
                        revoked: &revoked[at],
                        tables: &tables[at],
                        blobs: &blobs[at],
                    }),
                },
                Item::Acknowledge {
                    client,
                    incarnation,
                    through,
                    now_ms,
                } => Batched::Acknowledge {
                    client: client.as_str(),
                    incarnation: incarnation.as_str(),
                    through: *through,
                    now_ms: *now_ms,
                },
            })
            .collect();
        // docs/adr/0109, D16: how long the store took to make the batch durable, and how many
        // items it held, whatever it answered.
        let began = Instant::now();
        let written = self.store.write_many(&given);
        self.metrics
            .observe(Histogram::CommitDuration, began.elapsed().as_secs_f64());
        self.metrics
            .observe(Histogram::CommitBatchSize, given.len() as f64);
        let (kind, reason) = match written {
            Ok(decided) if decided.len() == given.len() => return decided,
            Ok(decided) => (
                FailureKind::Away,
                alloc::format!(
                    "the store answered {} items of a batch of {}",
                    decided.len(),
                    given.len()
                ),
            ),
            Err(failure) => (
                failure.kind(),
                alloc::format!("the batch's transaction failed: {failure}"),
            ),
        };
        given
            .iter()
            .map(|_| Err(WriteError::Failed(Failure::of(kind, reason.clone()))))
            .collect()
    }
}

/// What the store answered a write that was `decided`.
fn written(decided: Decided) -> Result<Written, WriteError> {
    match decided? {
        Committed::Written(written) => Ok(written),
        Committed::Acknowledged(_) => Err(WriteError::Failed(Failure::new(
            "the store answered a write as an acknowledgement",
        ))),
    }
}

/// `mutex`'s value, whatever a thread that panicked while it held it left: the queue is changed in
/// steps that leave it whole.
fn lock<V>(mutex: &Mutex<V>) -> MutexGuard<'_, V> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicBool, Ordering};
    use sce_rust_session_store::{
        AcquireError, Conflict, Due, Lease, LeaseError, MemoryStore, Stored, LATEST_MOMENT,
    };
    use std::sync::mpsc;
    use std::thread::JoinHandle;

    /// A store in memory that notes the size of every commit, and, until the test opens it, holds
    /// its first commit, as a slow medium would; or, when `unwinds`, whose first commit panics.
    struct Gated {
        inner: MemoryStore,
        open: Mutex<bool>,
        opened: Condvar,
        unwinds: AtomicBool,
        /// Of which kind every commit fails whole, when it does.
        fails: Mutex<Option<FailureKind>>,
        /// How many items each commit took, in the order they began.
        batches: Mutex<Vec<usize>>,
    }

    impl Gated {
        fn over(inner: MemoryStore) -> Self {
            Gated {
                inner,
                open: Mutex::new(false),
                opened: Condvar::new(),
                unwinds: AtomicBool::new(false),
                fails: Mutex::new(None),
                batches: Mutex::new(Vec::new()),
            }
        }

        /// Let every commit, the held one included, end.
        fn open(&self) {
            *lock(&self.open) = true;
            self.opened.notify_all();
        }

        fn batches(&self) -> Vec<usize> {
            lock(&self.batches).clone()
        }
    }

    impl SessionStore for Gated {
        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            self.inner.get(key)
        }

        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            self.inner.write(key, write)
        }

        fn write_many(&self, batch: &[Batched<'_>]) -> Result<Vec<Decided>, Failure> {
            let first = {
                let mut batches = lock(&self.batches);
                batches.push(batch.len());
                batches.len() == 1
            };
            if first && self.unwinds.load(Ordering::SeqCst) {
                panic!("the medium's writer unwound");
            }
            if first {
                let deadline = Instant::now() + Duration::from_secs(5);
                let mut open = lock(&self.open);
                while !*open {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    open = self
                        .opened
                        .wait_timeout(open, left)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0;
                }
            }
            if let Some(kind) = *lock(&self.fails) {
                return Err(Failure::of(kind, "the transaction was not made"));
            }
            self.inner.write_many(batch)
        }

        fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
            self.inner.due_before(ms, limit)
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
            self.inner.acquire(key, owner, ttl_ms, now_ms)
        }

        fn renew(
            &self,
            key: &str,
            fence: u64,
            ttl_ms: u64,
            now_ms: u64,
        ) -> Result<Lease, LeaseError> {
            self.inner.renew(key, fence, ttl_ms, now_ms)
        }

        fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
            self.inner.release(key, fence)
        }
    }

    /// A committer of `gated`, whose leader waits `delay`.
    fn committer(gated: &Arc<Gated>, delay: Duration) -> Arc<Committer> {
        let store: Arc<dyn SessionStore> = Arc::clone(gated) as Arc<dyn SessionStore>;
        Arc::new(Committer::new(store, delay))
    }

    /// The lease on `key`, granted to this process again whenever it asks.
    fn lease(store: &MemoryStore, key: &str) -> Lease {
        SessionStore::acquire(store, key, "p", LATEST_MOMENT, 0).expect("a lease")
    }

    /// A first write of the session `key` under `fence`, committed on a thread of its own.
    fn write_on_a_thread(
        committer: &Arc<Committer>,
        key: &'static str,
        fence: u64,
    ) -> JoinHandle<Result<Written, WriteError>> {
        let committer = Arc::clone(committer);
        std::thread::spawn(move || {
            committer.write(key, &Write::put(key.as_bytes(), None, 0, fence))
        })
    }

    /// docs/adr/0249, D10: a commit takes the writes handed first whose rows one transaction may
    /// hold, and leaves the rest to the next; one that moves more alone is made alone. Every write
    /// is answered in its place. Red if a commit takes everything handed, however many rows it
    /// moves: the saves of another process then wait for all of them at once.
    #[test]
    fn a_commit_moves_no_more_rows_than_one_transaction_may() {
        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let part = IN_ONE_WRITE.bytes / 4;
        let writes = [("a", 3), ("b", 1), ("c", 1), ("d", 5), ("e", 0)].map(|(key, parts)| {
            let rows = [TableRow {
                key: Vec::new(),
                place: 0,
                value: vec![0; parts * part],
            }];
            let tables = [TableWrite {
                table: "accounts",
                rows: 1,
                change: TableChange::Whole { rows: &rows },
            }];
            let write = Write {
                tables: &tables,
                ..Write::put(b"state", None, 0, lease(&store, key).fence)
            };
            (key.to_string(), HeldWrite::of(&write).expect("held"))
        });
        let answers = committer.write_together(writes.into());
        assert_eq!(answers.len(), 5);
        assert!(answers.iter().all(Result::is_ok), "{answers:?}");
        assert_eq!(gated.batches(), [2, 1, 1, 1]);
    }

    /// Wait, at most five seconds, until `holds`; whether it did.
    fn eventually(holds: impl Fn() -> bool) -> bool {
        let until = Instant::now() + Duration::from_secs(5);
        while !holds() {
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        true
    }

    /// docs/adr/0109, D15: while one commit is written, the writes handed meanwhile wait, and
    /// the next commit, which starts as soon as it ended, takes all of them in one transaction.
    /// A write in that batch under a fence another grant replaced is answered refused, alone:
    /// the write beside it is kept, and neither waits for the other to be judged. Red if the
    /// committer writes each item in a transaction of its own (`[1, 1, 1]`), or answers a whole
    /// batch with one item's refusal.
    #[test]
    fn a_fence_refused_inside_a_batch_refuses_only_its_item() {
        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        let committer = committer(&gated, Duration::ZERO);
        let first = lease(&store, "first");
        let kept = lease(&store, "kept");
        let fenced = lease(&store, "fenced");
        // The process asks again, as one that started again does: the earlier grant is fenced
        // out.
        let taken = lease(&store, "fenced");

        let holding = write_on_a_thread(&committer, "first", first.fence);
        assert!(
            eventually(|| gated.batches().len() == 1),
            "the first write began no commit"
        );
        let kept_write = write_on_a_thread(&committer, "kept", kept.fence);
        let fenced_write = write_on_a_thread(&committer, "fenced", fenced.fence);
        assert!(
            eventually(|| committer.waiting() == 2),
            "the writes handed while a commit is written wait for the next"
        );
        gated.open();

        holding
            .join()
            .expect("no writer panicked")
            .expect("the first write");
        let kept_written = kept_write
            .join()
            .expect("no writer panicked")
            .expect("the write beside the refused one is kept");
        match fenced_write.join().expect("no writer panicked") {
            Err(WriteError::Conflict(conflict)) => assert_eq!(
                conflict,
                Conflict::Fence {
                    presented: fenced.fence,
                    current: Some(taken.fence)
                }
            ),
            other => panic!("a write under a replaced fence gave {other:?}"),
        }
        assert_eq!(
            gated.batches(),
            vec![1, 2],
            "the second commit took both writes handed while the first was written"
        );
        assert_eq!(
            SessionStore::get(&store, "kept")
                .expect("a read")
                .map(|stored| stored.version),
            Some(kept_written.version)
        );
        assert_eq!(
            SessionStore::get(&store, "fenced").expect("a read"),
            None,
            "a refused write was kept"
        );
        assert_eq!(committer.waiting(), 0);
    }

    /// docs/adr/0248, D4: each write of a batch whose transaction failed is told a failure of the
    /// kind the store's was. Red if the committer answers every one as a store that is away.
    #[test]
    fn a_batch_that_failed_tells_each_write_of_which_kind() {
        for kind in [FailureKind::Away, FailureKind::Refused] {
            let store = MemoryStore::new();
            let gated = Arc::new(Gated::over(store.clone()));
            gated.open();
            *lock(&gated.fails) = Some(kind);
            let fence = lease(&store, "k").fence;
            let answered =
                committer(&gated, Duration::ZERO).write("k", &Write::put(b"state", None, 0, fence));
            match answered {
                Err(WriteError::Failed(failure)) => assert_eq!(failure.kind(), kind, "{failure}"),
                other => panic!("a write of a batch that failed gave {other:?}"),
            }
        }
    }

    /// docs/adr/0248, D6: writes handed together are one transaction, answered in the order they were
    /// handed in, and one that is refused is refused alone. Red if each is committed by itself
    /// (`[1, 1, 1]`), or if an answer is given to another's write.
    #[test]
    fn writes_handed_together_are_one_commit() {
        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let keys = ["a", "fenced", "b"];
        let fences = keys.map(|key| lease(&store, key).fence);
        // The process asks again: the earlier grant of this key is fenced out.
        lease(&store, "fenced");
        let writes = keys
            .into_iter()
            .zip(fences)
            .map(|(key, fence)| {
                let write = HeldWrite::of(&Write::put(key.as_bytes(), None, 0, fence));
                (key.to_string(), write.expect("a write that is held"))
            })
            .collect();
        let answers = committer.write_together(writes);
        assert_eq!(gated.batches(), vec![3]);
        let [Ok(a), Err(WriteError::Conflict(Conflict::Fence { .. })), Ok(b)] = answers.as_slice()
        else {
            panic!("{answers:?}");
        };
        for (key, written) in [("a", a), ("b", b)] {
            let stored = SessionStore::get(&store, key).expect("a read");
            let stored = stored.expect("a session that was saved");
            assert_eq!(
                (stored.state.as_slice(), stored.version),
                (key.as_bytes(), written.version)
            );
        }
        assert!(committer.write_together(Vec::new()).is_empty());
        assert_eq!(gated.batches().len(), 1, "no writes are no commit");
    }

    /// docs/adr/0109, D15, `sessions.commit_delay_us`: a leader waits its delay before it takes
    /// its batch, so a write handed during the wait joins the same commit. Red if the delay is
    /// not waited: the leader takes its own write alone and the second makes a commit of its
    /// own (`[1, 1]`).
    #[test]
    fn a_commit_waits_its_delay_and_takes_what_arrived_in_it() {
        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::from_millis(300));
        let a = lease(&store, "a");
        let b = lease(&store, "b");
        let first = write_on_a_thread(&committer, "a", a.fence);
        assert!(eventually(|| committer.waiting() == 1));
        let second = write_on_a_thread(&committer, "b", b.fence);
        first.join().expect("no writer panicked").expect("a");
        second.join().expect("no writer panicked").expect("b");
        assert_eq!(gated.batches(), vec![2]);
    }

    /// docs/adr/0114, D1: the facts a write gives the committer are appended with it, as it gave
    /// them, through the batch that commits it; a fact whose bytes are made at its position is
    /// refused, and its write with it. Red if the committer drops a write's journal, which loses
    /// the entries of a state that is kept, who a fact was said for (docs/adr/0116, D7), or what it
    /// was decided having read (D5).
    #[test]
    fn a_write_handed_to_the_committer_keeps_its_facts() {
        use sce_rust_session_store::{Actor, AtPosition, JournalStore, Stream};

        struct Made;
        impl AtPosition for Made {
            fn bytes(&self, _: u64) -> Result<Vec<u8>, Failure> {
                Ok(Vec::new())
            }
        }

        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let k = lease(&store, "k");
        let read = [Read {
            journal: "directory".to_string(),
            through: 41,
        }];
        let fact = Fact {
            schema: "entry.recorded",
            revision: 2,
            data: FactData::Bytes(b"opened"),
            valid_ms: Some(-5),
            actor: Some(Actor {
                instance: "a1",
                issuer: "https://id.example",
                subject: "alice",
                proved_ms: 7,
                method: "pwd",
            }),
            read: &read,
            blobs: &[],
        };
        let made = Fact {
            data: FactData::AtPosition(&Made),
            ..fact
        };
        let (kept, refused) = ([fact], [made]);
        let given = |facts| Write {
            journal: Some(Journal {
                machine: "ledger",
                facts,
            }),
            now_ms: 1_000,
            ..Write::put(b"k", None, 0, k.fence)
        };
        assert!(
            matches!(
                committer.write("k", &given(&refused)),
                Err(WriteError::Failed(_))
            ),
            "a fact whose bytes are made at its position is refused"
        );
        assert_eq!(SessionStore::get(&store, "k").expect("a read"), None);
        committer
            .write("k", &given(&kept))
            .expect("a write that appends");
        let entries = store
            .stream(
                Stream::Session {
                    machine: "ledger",
                    key: "k",
                },
                0,
                10,
            )
            .expect("its stream")
            .entries;
        assert_eq!(entries.len(), 1);
        assert_eq!(
            (
                entries[0].schema.as_str(),
                entries[0].revision,
                entries[0].data.as_slice(),
                entries[0].valid_ms,
                entries[0].recorded_ms
            ),
            ("entry.recorded", 2, &b"opened"[..], Some(-5), 1_000)
        );
        assert_eq!(
            entries[0]
                .actor
                .as_ref()
                .map(|actor| (actor.instance.as_str(), actor.person.subject.as_str())),
            Some(("a1", "alice")),
            "the committer dropped who the fact was said for"
        );
        assert_eq!(
            entries[0].read, read,
            "the committer dropped what the fact was decided having read"
        );
    }

    /// docs/adr/0243, D6: the entries of the journal a write left reach the store through the batch
    /// that commits it, which deletes the requests its machine's calls for them kept. Red if the
    /// committer drops them, which keeps a request no start asks for again until the store is gone.
    #[test]
    fn a_write_handed_to_the_committer_leaves_the_entries_it_left() {
        use sce_rust_session_store::{
            ExchangeStore, FactIdentity, KeptRequest, OperationIdentity, QueueStore,
        };

        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let k = lease(&store, "k");
        let own = QueueStore::identity(&store).expect("the store's identity");
        let carried = |position| {
            OperationIdentity::Fact(FactIdentity {
                store: &own,
                position,
                machine: "",
                seam: "tracker",
                operation: "create",
            })
        };
        for position in [7, 8] {
            store
                .keep_request(
                    &carried(position),
                    None,
                    &KeptRequest {
                        request: b"POST".to_vec(),
                        kept_ms: 1,
                    },
                )
                .expect("a keep");
        }
        committer
            .write(
                "k",
                &Write {
                    left: &[7],
                    ..Write::put(b"k", None, 0, k.fence)
                },
            )
            .expect("a write that takes the next entry");
        assert_eq!(store.kept_request(&carried(7)).expect("a read"), None);
        assert!(store.kept_request(&carried(8)).expect("a read").is_some());
    }

    /// docs/adr/0150, the amendment of 2026-12-27: the operations a write says its session is done
    /// with reach the store through the batch that commits it, which deletes what each kept. Red if
    /// the committer drops them: the pool forgets them once the write is answered, and their
    /// requests stay until the session is removed.
    #[test]
    fn a_write_handed_to_the_committer_ends_the_operations_it_names() {
        use sce_rust_session_store::{ExchangeStore, Identity, KeptRequest, OperationIdentity};

        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let k = lease(&store, "k");
        let made = |start| {
            OperationIdentity::Invocation(Identity {
                session: "s",
                incarnation: None,
                invoke: "post",
                start,
            })
        };
        for start in [1, 2] {
            store
                .keep_request(
                    &made(start),
                    None,
                    &KeptRequest {
                        request: b"POST".to_vec(),
                        kept_ms: 1,
                    },
                )
                .expect("a keep");
        }
        committer
            .write(
                "k",
                &Write {
                    over: &[KeptIdentity::of(&made(1))],
                    ..Write::put(b"k", None, 0, k.fence)
                },
            )
            .expect("a write that keeps the first one's end");
        assert_eq!(store.kept_request(&made(1)).expect("a read"), None);
        assert!(store.kept_request(&made(2)).expect("a read").is_some());
    }

    /// docs/adr/0249, D3: what a write does to the tables of its session reaches the store through
    /// the batch that commits it, each of the three things it may do. Red if the committer drops
    /// one, which keeps a state whose rows are of another version.
    #[test]
    fn a_write_handed_to_the_committer_moves_the_rows_it_moved() {
        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let k = lease(&store, "k");
        let row = |key: &str, place| TableRow {
            key: key.as_bytes().to_vec(),
            place,
            value: b"held".to_vec(),
        };
        let kept = |version, tables: &[TableWrite<'_>]| {
            committer
                .write(
                    "k",
                    &Write {
                        tables,
                        ..Write::put(b"k", None, version, k.fence)
                    },
                )
                .expect("a write the store keeps")
                .version
        };
        let held = || -> Vec<(String, Vec<TableRow>)> {
            store
                .load("k")
                .expect("a read")
                .expect("a session")
                .tables
                .into_iter()
                .map(|table| (table.table, table.rows))
                .collect()
        };
        let (first, second) = ([row("a", 1), row("b", 2)], [row("c", 1)]);
        let whole = |table, rows| TableWrite {
            table,
            rows: 1,
            change: TableChange::Whole { rows },
        };
        let version = kept(
            0,
            &[
                TableWrite {
                    rows: 2,
                    ..whole("accounts", &first)
                },
                whole("names", &second),
            ],
        );
        assert_eq!(
            held(),
            [
                ("accounts".to_string(), first.to_vec()),
                ("names".to_string(), second.to_vec()),
            ]
        );
        kept(
            version,
            &[
                TableWrite {
                    table: "accounts",
                    rows: 2,
                    change: TableChange::Moved {
                        removed: &[b"a".to_vec()],
                        put: &[row("c", 3)],
                    },
                },
                TableWrite {
                    table: "names",
                    rows: 0,
                    change: TableChange::Dropped,
                },
            ],
        );
        assert_eq!(
            held(),
            [("accounts".to_string(), [row("b", 2), row("c", 3)].to_vec())]
        );
    }

    /// docs/adr/0243, D2: the observations a write gives the committer are appended with it, as it
    /// gave them, through the batch that commits it, and answered as the store answered each; one
    /// whose bytes are made at its position is refused, and its write with it. Red if the
    /// committer drops a write's observations, which loses what a pull read while its cursor is
    /// kept, or their versions (D3).
    #[test]
    fn a_write_handed_to_the_committer_keeps_its_observations() {
        use sce_rust_session_store::{AtPosition, JournalStore, Observation, Stream};

        struct Made;
        impl AtPosition for Made {
            fn bytes(&self, _: u64) -> Result<Vec<u8>, Failure> {
                Ok(Vec::new())
            }
        }

        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let k = lease(&store, "k");
        let fact = Fact {
            schema: "transfer.seen",
            revision: 1,
            data: FactData::Bytes(b"seen"),
            valid_ms: Some(50),
            actor: None,
            read: &[],
            blobs: &[],
        };
        let kept = [Observed {
            name: "bank",
            origin: "tx-1",
            version: b"v1",
            fact,
        }];
        let refused = [Observed {
            fact: Fact {
                data: FactData::AtPosition(&Made),
                ..fact
            },
            ..kept[0]
        }];
        let given = |observed| Write {
            observed,
            now_ms: 1_000,
            ..Write::put(b"k", None, 0, k.fence)
        };
        assert!(
            matches!(
                committer.write("k", &given(&refused)),
                Err(WriteError::Failed(_))
            ),
            "an observation whose bytes are made at its position is refused"
        );
        assert_eq!(SessionStore::get(&store, "k").expect("a read"), None);
        let written = committer
            .write("k", &given(&kept))
            .expect("a write that observes");
        let entries = store
            .stream(Stream::Observed { name: "bank" }, 0, 10)
            .expect("its stream")
            .entries;
        assert_eq!(
            written.observed,
            [Observation::Kept {
                position: entries.first().map_or(0, |entry| entry.position)
            }]
        );
        assert_eq!(
            entries
                .iter()
                .map(|entry| (
                    entry.origin.as_deref(),
                    entry.version.as_slice(),
                    entry.data.as_slice(),
                    entry.valid_ms
                ))
                .collect::<Vec<_>>(),
            [(Some("tx-1"), &b"v1"[..], &b"seen"[..], Some(50))],
            "the committer dropped an observation or its version"
        );
    }

    /// docs/adr/0238, step 8: the persons a write says stand no more end with it, through the batch
    /// that commits it. Red if the committer drops them: a session's write is always handed to it,
    /// so none would ever be ended.
    #[test]
    fn a_write_handed_to_the_committer_ends_whom_it_revokes() {
        use sce_rust_session_store::{
            Admission, Delegation, Exchange, MembershipStore, Person, Terms,
        };

        const TERMS: Terms = Terms {
            lease_ms: 60_000,
            provisional_ms: 60_000,
            max_members: 2,
            proof_required: false,
        };
        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let k = lease(&store, "k");
        let offered = store
            .offer("phone/a1", "n1", TERMS.provisional_ms, 1_000)
            .expect("a join is answered");
        let alice = Delegation {
            person: Person {
                issuer: "https://id.example".to_string(),
                subject: "alice".to_string(),
                proved_ms: 1_000,
                method: "pwd".to_string(),
            },
            until_ms: 50_000,
            sealed: Vec::new(),
            tag: None,
        };
        let confirming = Exchange {
            incarnation: offered.incarnation,
            mark: 1,
            credential: None,
            delegation: Some(&alice),
        };
        store
            .admit_as("phone/a1", &confirming, TERMS, 1_000)
            .expect("an offer is judged");
        let revoked = [alice.person.key()];
        committer
            .write(
                "k",
                &Write {
                    revoked: &revoked,
                    now_ms: 1_000,
                    ..Write::put(b"k", None, 0, k.fence)
                },
            )
            .expect("a write that revokes");
        assert_eq!(
            store
                .admit("phone/a1", offered.incarnation, 1, TERMS, 1_000)
                .expect("an exchange is judged"),
            Admission::Fenced { current: None }
        );
    }

    /// docs/adr/0182, D2: the envelopes a write gives the committer are queued with it, as it gave
    /// them, in their order, through the batch that commits it, and answered where each was kept;
    /// an envelope whose bytes are made at its position is refused, and its write with it. Red if
    /// the committer drops a write's queue, which loses what a kept checkpoint sent.
    #[test]
    fn a_write_handed_to_the_committer_keeps_its_envelopes() {
        use sce_rust_session_store::{AtPosition, Queue, QueueStore};

        struct Made;
        impl AtPosition for Made {
            fn bytes(&self, _: u64) -> Result<Vec<u8>, Failure> {
                Ok(Vec::new())
            }
        }

        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let k = lease(&store, "k");
        let made = [Enqueue {
            receiver: "view",
            key: "r",
            envelope: FactData::AtPosition(&Made),
            blobs: &[],
        }];
        let kept = [
            Enqueue {
                receiver: "view",
                key: "r1",
                envelope: FactData::Bytes(b"one"),
                blobs: &[],
            },
            Enqueue {
                receiver: "view",
                key: "r2",
                envelope: FactData::Bytes(b"two"),
                blobs: &[],
            },
        ];
        let given = |queue| Write {
            queue,
            now_ms: 1_000,
            ..Write::put(b"k", None, 0, k.fence)
        };
        assert!(
            matches!(
                committer.write("k", &given(&made)),
                Err(WriteError::Failed(_))
            ),
            "an envelope whose bytes are made at its position is refused"
        );
        assert_eq!(SessionStore::get(&store, "k").expect("a read"), None);
        let written = committer
            .write("k", &given(&kept))
            .expect("a write that queues");
        let rows = store
            .queued(
                Queue {
                    sender: "",
                    receiver: "view",
                },
                0,
                10,
            )
            .expect("its queue")
            .entries;
        assert_eq!(
            rows.iter()
                .map(|row| (
                    row.sender.as_str(),
                    row.key.as_str(),
                    row.envelope.as_slice()
                ))
                .collect::<Vec<_>>(),
            [("k", "r1", &b"one"[..]), ("k", "r2", &b"two"[..])],
            "the committer dropped or reordered the write's envelopes"
        );
        assert_eq!(
            written
                .queued
                .iter()
                .map(|queued| queued.position)
                .collect::<Vec<_>>(),
            rows.iter().map(|row| row.position).collect::<Vec<_>>()
        );
    }

    /// docs/adr/0109, D16: each commit reports how long the store took to make it durable and how
    /// many items it held, once per commit and not per item. Red if the committer reports nothing,
    /// or reports each item as a batch of its own (`[1, 1, 1]`).
    #[test]
    fn each_commit_reports_its_duration_and_its_size() {
        use sce_rust_metrics::recording::Recording;

        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        let recording = Arc::new(Recording::new());
        let committer = Arc::new(Committer::observed(
            Arc::clone(&gated) as Arc<dyn SessionStore>,
            Duration::ZERO,
            Arc::clone(&recording) as Arc<dyn Metrics>,
        ));
        let first = lease(&store, "first");
        let a = lease(&store, "a");
        let b = lease(&store, "b");
        let holding = write_on_a_thread(&committer, "first", first.fence);
        assert!(eventually(|| gated.batches().len() == 1));
        let a_write = write_on_a_thread(&committer, "a", a.fence);
        let b_write = write_on_a_thread(&committer, "b", b.fence);
        assert!(eventually(|| committer.waiting() == 2));
        gated.open();
        for writer in [holding, a_write, b_write] {
            writer
                .join()
                .expect("no writer panicked")
                .expect("each write is kept");
        }
        assert_eq!(
            recording.observed(Histogram::CommitBatchSize),
            vec![1.0, 2.0]
        );
        let durations = recording.observed(Histogram::CommitDuration);
        assert_eq!(durations.len(), 2, "{durations:?}");
        assert!(durations.iter().all(|seconds| *seconds >= 0.0));
    }

    /// A commit whose writer unwound (a store that panicked) leaves no commit going on: the
    /// committer still commits the next write, and no caller waits for a commit that will never
    /// end. Red if a leader that unwinds leaves the committer marked as committing: the next
    /// write then waits forever, and is not answered within five seconds.
    #[test]
    fn a_commit_whose_writer_unwound_leaves_the_committer_working() {
        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        gated.unwinds.store(true, Ordering::SeqCst);
        let committer = committer(&gated, Duration::ZERO);
        let a = lease(&store, "a");
        let b = lease(&store, "b");
        assert!(
            write_on_a_thread(&committer, "a", a.fence).join().is_err(),
            "the write whose commit unwound unwinds its caller"
        );
        let (answered, answer) = mpsc::channel();
        std::thread::spawn({
            let committer = Arc::clone(&committer);
            move || {
                let _ = answered.send(committer.write("b", &Write::put(b"b", None, 0, b.fence)));
            }
        });
        answer
            .recv_timeout(Duration::from_secs(5))
            .expect("a commit after one that unwound")
            .expect("the write after it is kept");
        assert_eq!(gated.batches(), vec![1, 1]);
    }

    /// docs/adr/0153, D3: the grants a write gives and ends, and the blobs its facts, its envelopes
    /// and its queue name, reach the store through the committer. Red if the committer's held write
    /// leaves one of them out: nothing then holds the blob, or what ended holds it still.
    #[test]
    fn a_write_changes_the_grants_of_blobs_through_the_committer() {
        use sce_rust_session_store::blob_conformance::{holders_of, keep_one};
        use sce_rust_session_store::{Actor, BlobStore};

        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let k = lease(&store, "k");
        let address = [7_u8; 32];
        let of = |kind, id| Holder { kind, id };
        let client = of(HolderKind::Client, "phone/alice");
        let session = of(HolderKind::Session, "s");
        keep_one(&store, &address, client, "h");
        keep_one(&store, &address, client, "i");
        keep_one(&store, &address, of(HolderKind::Upload, "u"), "h");
        let person = Actor {
            instance: "a1",
            issuer: "https://id.example",
            subject: "alice",
            proved_ms: 7,
            method: "pwd",
        };
        let named = [address];
        let facts = [Fact {
            schema: "entry.recorded",
            revision: 1,
            data: FactData::Bytes(b"opened"),
            valid_ms: None,
            actor: None,
            read: &[],
            blobs: &named,
        }];
        let written = committer
            .write(
                "k",
                &Write {
                    journal: Some(Journal {
                        machine: "ledger",
                        facts: &facts,
                    }),
                    outbox: &[Append {
                        client: "phone/alice",
                        incarnation: "i",
                        sender: None,
                        under: None,
                        addressed: Addressee::Incarnation,
                        envelope: b"e",
                        blobs: &named,
                    }],
                    queue: &[Enqueue {
                        receiver: "lobby",
                        key: "r",
                        envelope: FactData::Bytes(b"e"),
                        blobs: &named,
                    }],
                    blobs: &[
                        GrantChange::End {
                            holder: client,
                            handle: "h",
                        },
                        GrantChange::EndAll {
                            holder: of(HolderKind::Upload, "u"),
                        },
                        GrantChange::Give {
                            address: &address,
                            grant: Grant {
                                holder: session,
                                handle: "s",
                                until_ms: Some(9),
                                by: Some(person),
                                sealed: b"beside",
                            },
                        },
                        GrantChange::Lease {
                            address: &address,
                            holder: client,
                            handle: "j",
                            until_ms: 5,
                            sealed: b"leased",
                        },
                    ],
                    ..Write::put(b"k", None, 0, k.fence)
                },
            )
            .expect("a write that names a blob");
        assert_eq!(written.queued.len(), 1);
        let kinds: Vec<HolderKind> = holders_of(&store, &address)
            .iter()
            .map(|place| place.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                HolderKind::Session,
                HolderKind::Client,
                HolderKind::Client,
                HolderKind::JournalEntry,
                HolderKind::OutboxEnvelope,
                HolderKind::SessionEnvelope,
            ]
        );
        let given = store.blob_grants_of(session).expect("its grants");
        assert_eq!(given[0].place.handle, "s");
        assert_eq!(given[0].until_ms, Some(9));
        assert_eq!(given[0].by.as_ref().map(ActorName::actor), Some(person));
        assert_eq!(given[0].sealed, b"beside");
        let left = store.blob_grants_of(client).expect("its grants");
        assert_eq!(left.len(), 2);
        assert_eq!(left[0].place.handle, "i");
        assert_eq!(left[1].place.handle, "j");
        assert_eq!(left[1].until_ms, Some(5));
        assert_eq!(left[1].sealed, b"leased");
    }

    /// docs/adr/0152, D2: what a write does to the changelogs of the session's values reaches the
    /// store through the committer, in the order given: a start with its rows and the blobs they
    /// name, and a change of it after in the same write. Red if the committer's held write leaves
    /// the values out: the store then holds no changelog.
    #[test]
    fn a_write_keeps_its_values_through_the_committer() {
        use sce_rust_session_store::blob_conformance::{holders_of, keep_one};
        use sce_rust_session_store::{Cursor, Owed, ValueRow, ValueStore};

        let store = MemoryStore::new();
        let gated = Arc::new(Gated::over(store.clone()));
        gated.open();
        let committer = committer(&gated, Duration::ZERO);
        let k = lease(&store, "k");
        let room = Published {
            value: "room",
            viewer: "",
        };
        let address = [7_u8; 32];
        let keeper = Holder {
            kind: HolderKind::Upload,
            id: "keeper",
        };
        keep_one(&store, &address, keeper, "h");
        let blobs = [address];
        let rows = [
            Row {
                sealed_key: b"the key's record",
                sealed: b"the value's record",
                ..Row::new(b"a", b"one", &blobs)
            },
            Row::new(b"b", b"two", &[]),
        ];
        let removed: [&[u8]; 1] = [b"b"];
        let values = [
            ValueWrite {
                of: room,
                edit: Edit::Start {
                    generation: &[3; 16],
                    rows: &rows,
                },
            },
            ValueWrite {
                of: room,
                edit: Edit::Change {
                    rows: &[],
                    removed: &removed,
                    markers: Markers {
                        tombstones: 4,
                        retention_ms: 60_000,
                    },
                },
            },
        ];
        let written = committer
            .write(
                "k",
                &Write {
                    values: &values,
                    now_ms: 1_000,
                    ..Write::put(b"k", None, 0, k.fence)
                },
            )
            .expect("a write that keeps values");
        let changelog = store
            .changelog("k", room)
            .expect("a read")
            .expect("the changelog the write started");
        assert_eq!(
            (changelog.generation, changelog.floor, changelog.markers),
            ([3; 16], written.version, 1)
        );
        let holders = holders_of(&store, &address);
        assert_eq!(holders.len(), 2, "the keeper and the row: {holders:?}");
        assert_eq!(
            store.owed("k", room, Cursor::Nothing, 8).expect("a read"),
            Some(Owed::Page {
                generation: [3; 16],
                version: written.version,
                first: written.version,
                after: None,
                rows: vec![ValueRow {
                    sealed_key: b"the key's record".to_vec(),
                    sealed: b"the value's record".to_vec(),
                    ..ValueRow::new(
                        b"a".to_vec(),
                        written.version,
                        b"one".to_vec(),
                        vec![address],
                    )
                }],
                last: true,
            })
        );
    }
}
