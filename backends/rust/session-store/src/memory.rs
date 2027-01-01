// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A session store that keeps nothing past the process.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Bound, RangeInclusive};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

mod blobs;

use self::blobs::BlobRecords;
use crate::audit::{
    rules as audit_rules, AuditAppend, AuditCheckpoint, AuditHead, AuditRow, AuditStore,
    NoCheckpointAt,
};
use crate::batch::{Batched, Committed, Decided};
use crate::blob::{
    invocation, journal_entry, rules as blob_rules, session_envelope, CollectedBlob, HolderKind,
};
use crate::exchanges::{
    ExchangeStore, Keeping, KeepingResult, KeptIdentity, KeptRequest, OperationIdentity,
};
use crate::journal::{
    recorded, Actor, AsOf, AsOfCursor, AsOfError, Fact, Journal, JournalEntry, JournalPage,
    JournalStore, Observation, Observed, ObservedStream, PastHorizon, SessionsStream, Stream,
    StreamName,
};
use crate::kv::{rules as kv_rules, Identity, KvEntry, KvStore, Put, PutIf};
use crate::membership::judge::{self, JoinJudged, Judged, OfferJudged};
use crate::membership::{
    AddressSecret, Admission, Ended, Exchange, Join, Joined, Judging, Member, Membership,
    MembershipStore, Offer, Offered, PersonKey, Renewal, Revocation, RevokedMember, Terms,
};
use crate::outbound_credentials::{
    OutboundCredentialRow, OutboundCredentialStore, OutboundWrite, OutboundWritten,
};
use crate::outbox::{
    Append, Appended, Change, Expired, Expiry, Note, Outbox, OutboxEntry, Write, Written,
};
use crate::queue::{Enqueue, Queue, QueueEntry, QueueName, QueuePage, QueueStore, Queued};
use crate::rules::{self, Holding};
use crate::settled::rules::{self as settled_rules, Held as HeldValue, Settled};
use crate::settled::{Changes, Settlement, Settling};
use crate::subscriptions::rules as subscription_rules;
use crate::subscriptions::{Named, Subscribing, Subscription, SubscriptionStore};
use crate::tables::{
    self, Loaded, Stage, Staged, TableChange, TableRow, TableRows, TableWrite, TablesRefused,
};
use crate::values::rules::{self as value_rules, Reading};
use crate::values::{
    Address, CaughtUp, Changelog, Cursor, Edit, Generation, Owed, Owing, Published, Removed, Row,
    RowPlace, SealedRow, ValueRow, ValueStore, ValueWrite,
};
use crate::{
    moment, AcquireError, Conflict, Due, Failure, HeldLease, Lease, LeaseError, SessionStore,
    Stored, WriteError,
};

/// Every position there is: none is `0`.
const EVERY_POSITION: RangeInclusive<u64> = 1..=u64::MAX;

/// A session store in memory, for the tests of a crate that is given a store, and the store of the
/// key-value feature a host keeps when it is given no durable one ([`KvStore`]).
///
/// It keeps the contract as the reference store does, and is held to the same conformance kit: a
/// test that passes over it passes over a durable store for the same reasons. A clone is another
/// handle on the same store, as a second connection is on a database, so a test can give each of
/// its threads one. One lock is a transaction: every call reads and writes under it, and writes
/// only after the rules admitted the call, so a call refused or failed leaves nothing changed.
///
/// A handle keeps the sessions of one machine ([`SessionStore::machine`]): a new store's is of the
/// machine the empty name stands for, and [`Self::of_machine`] gives a handle on the same store of
/// another (ADR 0114, D2).
#[derive(Clone, Default)]
pub struct MemoryStore {
    shared: Arc<Mutex<Records>>,
    /// The machine whose sessions this handle keeps.
    machine: String,
}

/// What names a session: its machine and its key (ADR 0114, D2).
type Session = (String, String);

/// The session of `machine` that `key` names.
fn session(machine: &str, key: &str) -> Session {
    (machine.to_string(), key.to_string())
}

/// A client's outbox, without its entries: the incarnation it numbers in, its next number, and
/// when an append or an acknowledgement last changed it.
#[derive(Clone)]
struct Head {
    incarnation: String,
    next: u64,
    touched_ms: u64,
}

/// What names a changelog: its session, the value it publishes and its viewer (module
/// [`crate::values`]).
type ValuePlace = (Session, String, String);

/// The changelog `of` of `session`.
fn value_place(session: &Session, of: Published<'_>) -> ValuePlace {
    (session.clone(), of.value.to_string(), of.viewer.to_string())
}

/// A changelog's head: the number its rows are kept under, and what [`Changelog`] answers of it
/// but its count of markers.
#[derive(Clone)]
struct LogHead {
    log: u64,
    generation: Generation,
    floor: u64,
    changed: u64,
    dropped_early: u64,
}

/// A key of a changelog: the version at which it last changed, what was given with the key in a
/// store that seals it ([`Row::sealed_key`]), and its row or its removal's marker.
#[derive(Clone)]
struct HeldRow {
    version: u64,
    sealed_key: Vec<u8>,
    kept: Kept,
}

impl HeldRow {
    /// What was given beside the key and its value.
    fn sealed(&self) -> SealedRow {
        SealedRow {
            key: self.sealed_key.clone(),
            value: match &self.kept {
                Kept::Row { sealed, .. } => sealed.clone(),
                Kept::Removed { .. } => Vec::new(),
            },
        }
    }
}

/// What a key of a changelog holds.
#[derive(Clone)]
enum Kept {
    /// A row: its bytes, the addresses of the blobs it names, and what was given with them in a
    /// store that seals them ([`Row::sealed`]).
    Row {
        bytes: Vec<u8>,
        blobs: Vec<Address>,
        sealed: Vec<u8>,
    },
    /// A removal's marker, written at `removed_ms`.
    Removed { removed_ms: u64 },
}

/// What names a table kept by its rows: its session and its name (module [`crate::tables`]).
type TablePlace = (Session, String);

/// The rows of a table by their keys, each its place and its value.
type HeldRows = BTreeMap<Vec<u8>, (u64, Vec<u8>)>;

/// The rows of a table that are staged ([`SessionStore::stage`]): the number they are under, and the
/// fence of the lease they are staged by.
struct StagedRows {
    number: u64,
    fence: u64,
    rows: HeldRows,
}

/// `rows` as the store holds them.
fn held_rows(rows: &[TableRow]) -> impl Iterator<Item = (Vec<u8>, (u64, Vec<u8>))> + '_ {
    rows.iter()
        .map(|row| (row.key.clone(), (row.place, row.value.clone())))
}

/// The row of `key`, held as `row`.
fn table_row(key: &[u8], row: &(u64, Vec<u8>)) -> TableRow {
    let (place, value) = row;
    TableRow {
        key: key.to_vec(),
        place: *place,
        value: value.clone(),
    }
}

/// A note an expiry wrote, with the session it is for.
#[derive(Clone)]
struct NoteRow {
    session: Session,
    note: Note,
}

#[derive(Default)]
struct Records {
    sessions: BTreeMap<Session, Stored>,
    leases: BTreeMap<Session, Holding>,
    /// Every client's outbox head, and its entries by client and number.
    heads: BTreeMap<String, Head>,
    entries: BTreeMap<(String, u64), OutboxEntry>,
    /// The machine of the session that sent each entry, by client and number: which machine's
    /// session an expiry's note is for.
    senders: BTreeMap<(String, u64), String>,
    /// The notes of expiries, by their number.
    notes: BTreeMap<u64, NoteRow>,
    /// The last number the store handed out, a version, a fence or a note's.
    last: u64,
    /// The values of the key-value feature, by key (module [`crate::kv`]). A `BTreeMap` of
    /// `String` orders keys by their UTF-8 bytes.
    values: BTreeMap<String, KvEntry>,
    /// The last number a write or a removal of a value took: the feature's own counter.
    values_last: u64,
    /// The first result of each put-if, by its identity: session, incarnation, invoke, start.
    first_results: BTreeMap<IdentityKey, PutIf>,
    /// The request each outbound exchange kept, by its identity (module [`crate::exchanges`]), whose
    /// order is the listing's.
    exchange_requests: BTreeMap<KeptIdentity, KeptRequest>,
    /// The result each invocation that made a blob kept, in the same order.
    invocation_results: BTreeMap<KeptIdentity, Vec<u8>>,
    /// The credentials of outbound exchanges, by name (module [`crate::outbound_credentials`]).
    outbound: BTreeMap<String, OutboundCredentialRow>,
    /// The audit log (module [`crate::audit`]): each stream's head, its rows and its
    /// checkpoints by stream and sequence, and the sequence each identity was appended at.
    audit_heads: BTreeMap<String, AuditHead>,
    audit_rows: BTreeMap<(String, u64), AuditRow>,
    audit_checkpoints: BTreeMap<(String, u64), AuditCheckpoint>,
    audit_identities: BTreeMap<IdentityKey, u64>,
    /// The journal (module [`crate::journal`]): each entry by its position, the positions of each
    /// stream, the position each identity of an observed entry (its stream's name, its origin id
    /// and its version) is kept at, and the last position and recorded moment given.
    journal: BTreeMap<u64, JournalEntry>,
    journal_streams: BTreeSet<(StreamName, u64)>,
    journal_origins: BTreeMap<ObservedIdentity, u64>,
    journal_last: u64,
    journal_recorded_ms: u64,
    /// The members of open machines and the offers that wait for an exchange to confirm them
    /// (module [`crate::membership`]), by the member's name.
    members: BTreeMap<String, Member>,
    offers: BTreeMap<String, Offer>,
    /// The secret the tags of addresses are made under, if one was kept.
    address_secret: Option<Vec<u8>>,
    /// The values of the deployment the store holds its servers to (module [`crate::settled`]), by
    /// their names.
    settled: BTreeMap<String, HeldValue>,
    /// The live subscriptions of members (module [`crate::subscriptions`]) by their incarnation
    /// and number, and the highest number each incarnation made.
    subscriptions: BTreeMap<(u64, u64), Subscription>,
    subscriptions_highest: BTreeMap<u64, u64>,
    /// How far each reader of the journal has taken it in, by its name.
    readers: BTreeMap<String, u64>,
    /// The changelogs of published values (module [`crate::values`]): each one's head by what
    /// names it, its keys by its number and the key, the same by its number, their version and the
    /// key, and the last number a changelog took.
    value_logs: BTreeMap<ValuePlace, LogHead>,
    value_rows: BTreeMap<(u64, Vec<u8>), HeldRow>,
    value_versions: BTreeSet<(u64, u64, Vec<u8>)>,
    value_logs_last: u64,
    /// The tables of sessions that are kept by their rows (module [`crate::tables`]), each that has
    /// a row.
    tables: BTreeMap<TablePlace, HeldRows>,
    /// The tables whose rows are staged, and the last number a staging took.
    staged: BTreeMap<TablePlace, StagedRows>,
    staged_last: u64,
    /// The queues of store bindings (module [`crate::queue`]): each queue's head, and its rows by
    /// the queue and their positions.
    queue_heads: BTreeMap<QueueName, QueueHead>,
    queue_rows: BTreeMap<(QueueName, u64), QueueEntry>,
    /// The blobs (module [`crate::blob`]).
    blobs: BlobRecords,
    /// The identity the store drew (ADR 0182, D1), from the first time it is asked: no handle can
    /// tell a store that drew it when it was made from one that drew it then.
    identity: Option<String>,
}

/// The identity of an observed entry (ADR 0243, D3): its stream's name, its origin id and its
/// version.
type ObservedIdentity = (String, String, Vec<u8>);

/// What the observations of a write did, and the entries of those it keeps, in their order.
type ObservedEntries = (Vec<Observation>, Vec<JournalEntry>);

/// A queue's head: the last position it gave, and its mark.
#[derive(Clone, Copy, Default)]
struct QueueHead {
    issued: u64,
    mark: u64,
}

/// How many stores in memory this process made: what tells their identities apart.
static STORES_DRAWN: AtomicU64 = AtomicU64::new(0);

/// The identity of a store in memory: this process's and a number no other store of it took. A
/// store in memory is never shared with another process, so the two are unique to it.
fn drawn_identity() -> String {
    let number = STORES_DRAWN.fetch_add(1, Ordering::Relaxed);
    format!("memory:{}:{number}", std::process::id())
}

impl Records {
    /// Whether `member` stands under `incarnation` at `now_ms`.
    fn stands_under(&self, member: &str, incarnation: u64, now_ms: u64) -> bool {
        self.members.get(member).is_some_and(|held| {
            held.incarnation == incarnation && judge::member_stands(held, now_ms)
        })
    }

    /// Drop what the store holds of the subscriptions of `incarnation`, which ended.
    fn end_subscriptions(&mut self, incarnation: u64) {
        let numbers: Vec<(u64, u64)> = self
            .subscriptions
            .range((incarnation, 0)..=(incarnation, u64::MAX))
            .map(|(place, _)| *place)
            .collect();
        for place in numbers {
            self.subscriptions.remove(&place);
        }
        self.subscriptions_highest.remove(&incarnation);
    }

    fn next_number(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    /// Write the credential `name` with `secrets`, whatever its row held, no access token and no
    /// claim: the generation it is written at.
    fn provision(&mut self, name: &str, secrets: &[u8]) -> u64 {
        let generation = self.next_number();
        self.outbound.insert(
            name.to_string(),
            OutboundCredentialRow {
                name: name.to_string(),
                secrets: secrets.to_vec(),
                expires_ms: 0,
                claimed_until_ms: 0,
                generation,
            },
        );
        generation
    }

    /// Move the end of the lease of `fence` on `session` to `ttl_ms` past `now_ms`, unless it is no
    /// longer the one held or it ran out.
    fn renew(
        &mut self,
        session: &Session,
        fence: u64,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Lease, LeaseError> {
        let held = self.leases.get_mut(session);
        rules::admit_renew(held.as_deref(), fence, now_ms)?;
        let expires_ms = rules::expiry(now_ms, ttl_ms);
        if let Some(held) = held {
            held.expires_ms = expires_ms;
        }
        Ok(Lease { fence, expires_ms })
    }

    fn version_of(&self, session: &Session) -> u64 {
        self.sessions
            .get(session)
            .map_or(0, |stored| stored.version)
    }

    /// Append `appends` at `now_ms`, each to its client's outbox, opened in the append's
    /// incarnation when it is not held, each sent by a session of `machine`. One written for an
    /// incarnation its client no longer stands under, or addressed to another than stands there, is
    /// let go in place of it.
    fn append(
        &mut self,
        machine: &str,
        appends: &[Append<'_>],
        now_ms: u64,
    ) -> Vec<Option<Appended>> {
        let at_ms = moment(now_ms);
        appends
            .iter()
            .map(|append| {
                if !judge::receives(
                    self.members.get(append.client),
                    append.under,
                    append.addressed,
                ) {
                    let entry = OutboxEntry {
                        number: 0,
                        at_ms,
                        sender: append.sender.map(str::to_string),
                        envelope: append.envelope.to_vec(),
                    };
                    self.let_go(machine, append.client, &entry);
                    return None;
                }
                let head = self
                    .heads
                    .entry(append.client.to_string())
                    .or_insert_with(|| Head {
                        incarnation: append.incarnation.to_string(),
                        next: 1,
                        touched_ms: at_ms,
                    });
                let number = head.next;
                head.next += 1;
                head.touched_ms = at_ms;
                let incarnation = head.incarnation.clone();
                self.senders
                    .insert((append.client.to_string(), number), machine.to_string());
                self.entries.insert(
                    (append.client.to_string(), number),
                    OutboxEntry {
                        number,
                        at_ms,
                        sender: append.sender.map(str::to_string),
                        envelope: append.envelope.to_vec(),
                    },
                );
                self.blobs.carry(
                    HolderKind::OutboxEnvelope,
                    &blob_rules::outbox_envelope(append.client, number),
                    append.blobs,
                );
                Some(Appended {
                    client: append.client.to_string(),
                    incarnation,
                    number,
                })
            })
            .collect()
    }

    /// Let go of `entry`, which a session of `machine` sent `client` and which is not delivered:
    /// a note for that session, which makes it due at once, while the store holds it. One that
    /// ended has no next run.
    fn let_go(&mut self, machine: &str, client: &str, entry: &OutboxEntry) {
        let Some(sender) = entry
            .sender
            .as_deref()
            .map(|sender| session(machine, sender))
        else {
            return;
        };
        if !self.sessions.contains_key(&sender) {
            return;
        }
        let id = self.next_number();
        if let Some(stored) = self.sessions.get_mut(&sender) {
            stored.earliest_due = Some(rules::DUE_AT_ONCE);
        }
        self.notes.insert(
            id,
            NoteRow {
                session: sender,
                note: Note {
                    id,
                    client: client.to_string(),
                    number: entry.number,
                    at_ms: entry.at_ms,
                    envelope: entry.envelope.clone(),
                },
            },
        );
    }

    /// The outbox of `client`, if one is held.
    fn outbox(&self, client: &str) -> Option<Outbox> {
        let head = self.heads.get(client)?;
        Some(Outbox {
            incarnation: head.incarnation.clone(),
            next: head.next,
            entries: self.entries_of(client).cloned().collect(),
        })
    }

    /// The entries of `client`'s outbox, oldest first.
    fn entries_of<'a>(&'a self, client: &str) -> impl Iterator<Item = &'a OutboxEntry> + 'a {
        let from = (client.to_string(), 0);
        let to = (client.to_string(), u64::MAX);
        self.entries.range(from..=to).map(|(_, entry)| entry)
    }

    /// End the grants of the envelope `number` of `client`'s outbox, which is deleted.
    fn put_down_envelope(&mut self, client: &str, number: u64) {
        self.blobs.put_down(
            HolderKind::OutboxEnvelope,
            &blob_rules::outbox_envelope(client, number),
        );
    }

    /// What [`SessionStore::expire`] does to the outbox of `client`.
    fn expire(&mut self, client: &str, before_ms: u64, limit: usize) -> Expiry {
        let old: Vec<OutboxEntry> = self
            .entries_of(client)
            .filter(|entry| entry.at_ms < before_ms)
            .take(limit)
            .cloned()
            .collect();
        let mut expiry = Expiry::default();
        for entry in old {
            let place = (client.to_string(), entry.number);
            self.entries.remove(&place);
            self.put_down_envelope(client, entry.number);
            let machine = self.senders.remove(&place).unwrap_or_default();
            self.let_go(&machine, client, &entry);
            expiry.expired.push(Expired {
                client: client.to_string(),
                entry,
            });
        }
        self.blobs.settle();
        let empty = self.entries_of(client).next().is_none();
        let untouched = self
            .heads
            .get(client)
            .is_some_and(|head| head.touched_ms < before_ms);
        if empty && untouched {
            self.heads.remove(client);
            expiry.closed = true;
        }
        expiry
    }

    /// End the outbox of `client`, a member whose incarnation ended: every envelope it still owes
    /// is let go as [`Self::expire`] lets one go, and it is closed. Answers those.
    fn end_outbox(&mut self, client: &str) -> Vec<Expired> {
        self.expire(client, u64::MAX, usize::MAX).expired
    }

    /// End every member `revocation` names, by the rule both a write's revocation and a host's are
    /// ([`judge::revoke`]), and answer those it ended, by name.
    fn revoke(&mut self, revocation: &Revocation<'_>) -> Vec<RevokedMember> {
        self.end_each(|name, held| judge::revoke(revocation, name, held))
    }

    /// Put what `ends` makes of each member in its place, where it ends one, and answer those it
    /// ended, by name.
    fn end_each(&mut self, ends: impl Fn(&str, &Member) -> Option<Member>) -> Vec<RevokedMember> {
        let mut ended = Vec::new();
        for (name, held) in &mut self.members {
            if let Some(revoked) = ends(name, held) {
                *held = revoked;
                ended.push(RevokedMember {
                    member: name.clone(),
                    incarnation: held.incarnation,
                });
            }
        }
        ended
    }

    /// Remove the member `name` held under `incarnation`, and with it what ends with its
    /// incarnation: its subscriptions, and the outbox and the grants of a client of its name.
    fn end_member(&mut self, name: String, incarnation: u64) -> Ended {
        self.members.remove(&name);
        self.end_subscriptions(incarnation);
        let undelivered = self.end_outbox(&name);
        self.blobs.put_down(HolderKind::Client, &name);
        self.blobs.settle();
        Ended {
            member: name,
            incarnation,
            undelivered,
        }
    }

    /// Whether anything was made under `settling` or the value `held` under its name: a session or
    /// an entry of the journal of a machine either is settled for, or a member that acts for a
    /// person; and under a number that is the most a session holds, a session alone.
    fn relies_on(&self, held: Option<&HeldValue>, settling: &Settling<'_>) -> bool {
        let of = |machine: &str| {
            settling.machines.contains(&machine)
                || held.is_some_and(|held| held.machines.contains(machine))
        };
        let kept = self.sessions.keys().any(|(machine, _)| of(machine));
        match settling.changes {
            Changes::Upwards => kept,
            Changes::OnPurpose { .. } => {
                kept || self
                    .members
                    .values()
                    .any(|member| member.delegation.is_some())
                    || self.journal_streams.iter().any(|(stream, _)| match stream {
                        StreamName::Session { machine, .. } => of(machine),
                        StreamName::Observed { .. } => false,
                    })
            }
        }
    }

    /// What [`SessionStore::write`] does to the session of `machine` that `key` names, on these
    /// records: nothing unless the rules admit it and the bytes of each of its facts could be made.
    fn write(
        &mut self,
        machine: &str,
        key: &str,
        write: &Write<'_>,
    ) -> Result<Written, WriteError> {
        let named = session(machine, key);
        rules::admit_write(
            self.leases.get(&named),
            write.fence,
            self.version_of(&named),
            write.expected_version,
        )?;
        for under in write.under {
            judge::admit_under(
                self.members.get(under.member),
                under.incarnation,
                write.now_ms,
            )?;
        }
        blob_rules::admit_changes(write.blobs)?;
        if write
            .named_blobs()
            .any(|address| !self.blobs.keeps(address))
        {
            return Err(WriteError::Conflict(Conflict::Collected));
        }
        let held: Vec<bool> = write
            .values
            .iter()
            .map(|value| self.value_logs.contains_key(&value_place(&named, value.of)))
            .collect();
        value_rules::admit(matches!(write.change, Change::Remove), write.values, &held)
            .map_err(Failure::refused)?;
        tables::admit(write).map_err(Failure::refused)?;
        for each in write.tables {
            if let TableChange::Staged { number, .. } = each.change {
                self.staged_under(&named, each.table, write.fence, number)?;
            }
        }
        // Before anything is changed, since a fact's or an envelope's bytes may fail to be made.
        // The observations take their positions first, the facts after them.
        let (observed, observed_entries) = self.observed_entries(write.observed, write.now_ms)?;
        let journaled = match &write.journal {
            Some(journal) => {
                if !journal.facts.is_empty()
                    && write
                        .observed
                        .iter()
                        .any(|each| each.name == journal.machine)
                {
                    return Err(Failure::refused(ObservedStream {
                        name: journal.machine.to_string(),
                    })
                    .into());
                }
                let after = observed_entries
                    .last()
                    .map_or(self.journal_last, |entry| entry.position);
                self.journaled(key, journal, after, write.now_ms)?
            }
            None => Vec::new(),
        };
        let queued = self.queued_rows(machine, key, write.queue, write.now_ms)?;
        let version = match write.change {
            Change::Keep {
                state,
                earliest_due,
            } => {
                let version = self.next_number();
                self.sessions.insert(
                    named.clone(),
                    Stored {
                        state: state.to_vec(),
                        version,
                        earliest_due: earliest_due.map(moment),
                    },
                );
                self.take_notes(&named, Some(write.notes_through));
                self.keep_values(&named, write.values, version, write.now_ms);
                self.keep_tables(&named, write.tables);
                version
            }
            Change::Remove => {
                self.sessions.remove(&named);
                self.take_notes(&named, None);
                self.drop_values_of(&named);
                self.drop_tables_of(&named);
                self.first_results
                    .retain(|(session, ..), _| !write.sessions.contains(&session.as_str()));
                let removed = |kept: &KeptIdentity| {
                    matches!(kept, KeptIdentity::Invocation { session, .. }
                        if write.sessions.contains(&session.as_str()))
                };
                self.exchange_requests.retain(|kept, _| !removed(kept));
                self.invocation_results.retain(|kept, _| !removed(kept));
                for &session in write.sessions {
                    let (from, to) = blob_rules::invocations_of(session);
                    self.blobs
                        .put_down_between(HolderKind::Invocation, &from, &to);
                }
                self.audit_identities
                    .retain(|(session, ..), _| !write.sessions.contains(&session.as_str()));
                0
            }
        };
        if !write.left.is_empty() {
            // ADR 0243, D6: the calls the machine made for the entries the session left, of this
            // store's journal. A store that drew no identity gave none a request could name.
            let own = self.identity.clone();
            self.exchange_requests.retain(|kept, _| {
                !matches!(kept, KeptIdentity::Fact { store, position, machine: carrier, .. }
                    if Some(store) == own.as_ref()
                        && carrier == machine
                        && write.left.contains(position))
            });
        }
        for operation in write.over {
            self.exchange_requests.remove(operation);
            self.invocation_results.remove(operation);
            if let OperationIdentity::Invocation(identity) = operation.identity() {
                self.blobs
                    .put_down(HolderKind::Invocation, &invocation(&identity));
            }
        }
        let appended = self.append(machine, write.outbox, write.now_ms);
        for (observation, each) in observed.iter().zip(write.observed) {
            if let Observation::Kept { position } = observation {
                self.carry_journaled(*position, each.fact.blobs);
            }
        }
        let facts = write.journal.map_or(&[][..], |journal| journal.facts);
        for (entry, fact) in journaled.iter().zip(facts) {
            self.carry_journaled(entry.position, fact.blobs);
        }
        for entry in observed_entries.into_iter().chain(journaled) {
            self.keep_journaled(entry);
        }
        let queued = queued
            .into_iter()
            .zip(write.queue)
            .map(|((queue, entry), enqueue)| {
                self.blobs.carry(
                    HolderKind::SessionEnvelope,
                    &session_envelope(&queue.sender, &queue.receiver, entry.position),
                    enqueue.blobs,
                );
                self.keep_queued(queue, entry)
            })
            .collect();
        self.blobs.change(write.blobs);
        self.blobs.settle();
        for under in write.under {
            if let Some(member) = self.members.get_mut(under.member) {
                *member = judge::kept(member, write.now_ms);
            }
        }
        for &person in write.revoked {
            self.revoke(&Revocation::Person(person));
        }
        Ok(Written {
            version,
            appended,
            queued,
            observed,
            bound: Vec::new(),
        })
    }

    /// The rows `enqueued` are, as a write of the session `key` of `machine` at `now_ms` appends
    /// them, each at the next position of its queue; nothing is kept, and no position given,
    /// until each is kept ([`Self::keep_queued`]).
    fn queued_rows(
        &self,
        machine: &str,
        key: &str,
        enqueued: &[Enqueue<'_>],
        now_ms: u64,
    ) -> Result<Vec<(QueueName, QueueEntry)>, Failure> {
        let mut issued: BTreeMap<QueueName, u64> = BTreeMap::new();
        enqueued
            .iter()
            .map(|enqueue| {
                let queue = Queue {
                    sender: machine,
                    receiver: enqueue.receiver,
                }
                .to_name();
                let last = issued
                    .get(&queue)
                    .copied()
                    .unwrap_or_else(|| self.queue_head(&queue).issued);
                let position = rules::next_position(last)?;
                issued.insert(queue.clone(), position);
                let entry = QueueEntry {
                    position,
                    sender: key.to_string(),
                    key: enqueue.key.to_string(),
                    at_ms: moment(now_ms),
                    envelope: enqueue.envelope.at(position)?.into_owned(),
                };
                Ok((queue, entry))
            })
            .collect()
    }

    /// Keep `entry` in `queue`, whose last position given is then its own.
    fn keep_queued(&mut self, queue: QueueName, entry: QueueEntry) -> Queued {
        self.queue_heads.entry(queue.clone()).or_default().issued = entry.position;
        let queued = Queued {
            receiver: queue.receiver.clone(),
            key: entry.key.clone(),
            position: entry.position,
        };
        self.queue_rows.insert((queue, entry.position), entry);
        queued
    }

    /// The head of `queue`: none given and no mark for a queue never written.
    fn queue_head(&self, queue: &QueueName) -> QueueHead {
        self.queue_heads.get(queue).copied().unwrap_or_default()
    }

    /// The horizon of `queue`, its last position given, as the journal's is
    /// ([`Self::journal_horizon`]): a position is given, and its row kept, under the one lock that
    /// is the write's transaction.
    fn queue_horizon(&self, queue: &QueueName) -> u64 {
        rules::horizon(self.queue_head(queue).issued)
    }

    /// The rows of `queue` at `positions`, in the order of their positions.
    fn queue_of<'a>(
        &'a self,
        queue: &QueueName,
        positions: RangeInclusive<u64>,
    ) -> impl Iterator<Item = &'a QueueEntry> + 'a {
        let from = (queue.clone(), *positions.start());
        let to = (queue.clone(), *positions.end());
        self.queue_rows.range(from..=to).map(|(_, entry)| entry)
    }

    /// The journal's horizon, the last position given. A position is given, and its entry kept,
    /// under the one lock that is the write's transaction, which a read takes too: a read never runs
    /// between the two, however many threads write, so every position given is visible and nothing
    /// can still appear at or below the last one.
    fn journal_horizon(&self) -> u64 {
        rules::horizon(self.journal_last)
    }

    /// The entries the facts of `journal` are, as a write of the session `key` at `now_ms` appends
    /// them, each at the position after the one before, the first after `after`; nothing is kept,
    /// and no position given, until each is kept ([`Self::keep_journaled`]).
    fn journaled(
        &self,
        key: &str,
        journal: &Journal<'_>,
        after: u64,
        now_ms: u64,
    ) -> Result<Vec<JournalEntry>, Failure> {
        if journal.facts.is_empty() {
            return Ok(Vec::new());
        }
        if self.holds_observed(journal.machine) {
            return Err(Failure::refused(ObservedStream {
                name: journal.machine.to_string(),
            }));
        }
        let stream = Stream::Session {
            machine: journal.machine,
            key,
        };
        let mut position = after;
        journal
            .facts
            .iter()
            .map(|fact| {
                position = rules::next_position(position)?;
                self.entry_at(position, stream, None, &[], fact, now_ms)
            })
            .collect()
    }

    /// What each of `observed` does, as a write at `now_ms` appends them, and the entries of those
    /// it keeps, each at the position after the one before, the first after the last position the
    /// journal gave: one whose identity the journal holds, or an observation before it in
    /// `observed`, is answered with the position of that entry and appends nothing (ADR 0243, D3).
    /// Nothing is kept, and no position given, until each entry is kept ([`Self::keep_journaled`]).
    fn observed_entries(
        &self,
        observed: &[Observed<'_>],
        now_ms: u64,
    ) -> Result<ObservedEntries, Failure> {
        let mut answered = Vec::with_capacity(observed.len());
        let mut entries: Vec<JournalEntry> = Vec::new();
        for each in observed {
            let given = entries.iter().find(|entry| entry.is_of(each));
            let (observation, entry) = match given {
                Some(entry) => (
                    Observation::Repeated {
                        position: entry.position,
                    },
                    None,
                ),
                None => {
                    let after = entries
                        .last()
                        .map_or(self.journal_last, |entry| entry.position);
                    self.observation(each, after, now_ms)?
                }
            };
            answered.push(observation);
            entries.extend(entry);
        }
        Ok((answered, entries))
    }

    /// What `observed` does when the journal's last position is `after`, and the entry it is when
    /// it is kept, at the position after `after`: refused as [`Observed::admitted`] refuses it, then
    /// answered with the position of the entry the journal holds for its identity (ADR 0243, D3),
    /// then refused when a machine of its stream's name has entries in the journal.
    fn observation(
        &self,
        observed: &Observed<'_>,
        after: u64,
        now_ms: u64,
    ) -> Result<(Observation, Option<JournalEntry>), Failure> {
        observed.admitted()?;
        let identity = (
            observed.name.to_string(),
            observed.origin.to_string(),
            observed.version.to_vec(),
        );
        if let Some(position) = self.journal_origins.get(&identity) {
            return Ok((
                Observation::Repeated {
                    position: *position,
                },
                None,
            ));
        }
        if self.holds_sessions_of(observed.name) {
            return Err(Failure::refused(SessionsStream {
                name: observed.name.to_string(),
            }));
        }
        let position = rules::next_position(after)?;
        let entry = self.entry_at(
            position,
            Stream::Observed {
                name: observed.name,
            },
            Some(observed.origin),
            observed.version,
            &observed.fact,
            now_ms,
        )?;
        Ok((Observation::Kept { position }, Some(entry)))
    }

    /// The entry `fact` is in `stream` at `position`, observed under `origin` at `version` when
    /// it is an observed one, recorded at `now_ms`.
    fn entry_at(
        &self,
        position: u64,
        stream: Stream<'_>,
        origin: Option<&str>,
        version: &[u8],
        fact: &Fact<'_>,
        now_ms: u64,
    ) -> Result<JournalEntry, Failure> {
        Ok(JournalEntry {
            position,
            recorded_ms: recorded(self.journal_recorded_ms, now_ms),
            stream: stream.to_name(),
            origin: origin.map(str::to_string),
            version: version.to_vec(),
            schema: fact.schema.to_string(),
            revision: fact.revision,
            valid_ms: fact.valid_ms,
            actor: fact.actor.map(Actor::to_name),
            read: fact.read.to_vec(),
            data: fact.data.at(position)?.into_owned(),
        })
    }

    /// Give the invocation `identity` its grants of `blobs`, which something kept under it names, or
    /// refuse, giving none, where the store keeps no blob at one.
    fn carry_kept(&mut self, identity: &Identity<'_>, blobs: &[Address]) -> Result<(), Failure> {
        if blobs.iter().any(|address| !self.blobs.keeps(address)) {
            return Err(Failure::refused(CollectedBlob));
        }
        self.blobs
            .carry(HolderKind::Invocation, &invocation(identity), blobs);
        Ok(())
    }

    /// Give the entry of the journal at `position` its grants of `blobs`.
    fn carry_journaled(&mut self, position: u64, blobs: &[Address]) {
        self.blobs
            .carry(HolderKind::JournalEntry, &journal_entry(position), blobs);
    }

    /// Keep `entry`, whose position is then the last one given.
    fn keep_journaled(&mut self, entry: JournalEntry) {
        self.journal_last = entry.position;
        self.journal_recorded_ms = entry.recorded_ms;
        self.journal_streams
            .insert((entry.stream.clone(), entry.position));
        if let (StreamName::Observed { name }, Some(origin)) = (&entry.stream, &entry.origin) {
            self.journal_origins.insert(
                (name.clone(), origin.clone(), entry.version.clone()),
                entry.position,
            );
        }
        self.journal.insert(entry.position, entry);
    }

    /// Whether the journal holds an observed stream named `name`.
    fn holds_observed(&self, name: &str) -> bool {
        let observed = Stream::Observed { name }.to_name();
        self.journal_of(&observed, EVERY_POSITION).next().is_some()
    }

    /// Whether the journal holds entries the sessions of the machine `machine` made.
    fn holds_sessions_of(&self, machine: &str) -> bool {
        // The streams of a machine's sessions are next to each other, the one of the empty key
        // first.
        let first = Stream::Session { machine, key: "" }.to_name();
        self.journal_streams
            .range((first, 0_u64)..)
            .next()
            .is_some_and(|(stream, _)| match stream {
                StreamName::Session { machine: held, .. } => held == machine,
                StreamName::Observed { .. } => false,
            })
    }

    /// The entries of `stream` at `positions`, a range whose first position is not past its last,
    /// in the order of their positions.
    fn journal_of<'a>(
        &'a self,
        stream: &StreamName,
        positions: RangeInclusive<u64>,
    ) -> impl Iterator<Item = &'a JournalEntry> + 'a {
        let from = (stream.clone(), *positions.start());
        let to = (stream.clone(), *positions.end());
        self.journal_streams
            .range(from..=to)
            .filter_map(move |(_, position)| self.journal.get(position))
    }

    /// What [`SessionStore::acknowledge`] does, on these records: how many entries it deleted.
    fn acknowledge(&mut self, client: &str, incarnation: &str, through: u64, now_ms: u64) -> u64 {
        if !rules::acknowledges(
            self.heads.get(client).map(|head| head.incarnation.as_str()),
            incarnation,
        ) {
            return 0;
        }
        let covered: Vec<(String, u64)> = self
            .entries_of(client)
            .take_while(|entry| entry.number <= through)
            .map(|entry| (client.to_string(), entry.number))
            .collect();
        for key in &covered {
            self.entries.remove(key);
            self.senders.remove(key);
            self.put_down_envelope(client, key.1);
        }
        self.blobs.settle();
        if !covered.is_empty() {
            if let Some(head) = self.heads.get_mut(client) {
                head.touched_ms = moment(now_ms);
            }
        }
        covered.len() as u64
    }

    /// Take the notes of `session`: those numbered at most `through`, or every one when `through`
    /// is `None`.
    fn take_notes(&mut self, session: &Session, through: Option<u64>) {
        self.notes.retain(|id, row| {
            row.session != *session || through.is_some_and(|through| *id > through)
        });
    }

    /// Keep `value` under `key` at the value counter's next number; that number.
    fn write_value(&mut self, key: &str, value: &[u8]) -> u64 {
        self.values_last += 1;
        let version = self.values_last;
        self.values.insert(
            key.to_string(),
            KvEntry {
                value: value.to_vec(),
                version,
            },
        );
        version
    }

    /// Whether writing `key` would hold more values than `quota` allows.
    fn values_over_quota(&self, key: &str, quota: Option<u64>) -> bool {
        kv_rules::over_quota(
            !self.values.contains_key(key),
            self.values.len() as u64,
            quota,
        )
    }

    /// Write `values`, admitted ([`value_rules::admit`]), to the changelogs of `session`, in
    /// order, each row it changes stamped with `version`, at `now_ms`.
    fn keep_values(
        &mut self,
        session: &Session,
        values: &[ValueWrite<'_>],
        version: u64,
        now_ms: u64,
    ) {
        for value in values {
            let place = value_place(session, value.of);
            match value.edit {
                Edit::Start { generation, rows } => {
                    if let Some(held) = self.value_logs.remove(&place) {
                        self.drop_log(held.log);
                    }
                    self.value_logs_last += 1;
                    let log = self.value_logs_last;
                    for row in rows {
                        self.keep_row(log, row, version);
                    }
                    self.value_logs.insert(
                        place,
                        LogHead {
                            log,
                            generation: *generation,
                            floor: version,
                            changed: version,
                            dropped_early: 0,
                        },
                    );
                }
                Edit::Change {
                    rows,
                    removed,
                    markers,
                } => {
                    // Admitted: an edit before it started it, or the store held it.
                    let Some(mut head) = self.value_logs.get(&place).cloned() else {
                        continue;
                    };
                    let mut changed = false;
                    for row in rows {
                        changed |= self.keep_row(head.log, row, version);
                    }
                    for gone in removed {
                        changed |= self.remove_row(head.log, gone, version, now_ms);
                    }
                    if changed {
                        head.changed = version;
                    }
                    let lapse =
                        value_rules::lapse(self.markers_of(head.log), head.floor, markers, now_ms);
                    for dropped in lapse.dropped {
                        if let Some(row) = self.value_rows.remove(&(head.log, dropped.clone())) {
                            self.value_versions
                                .remove(&(head.log, row.version, dropped));
                        }
                    }
                    head.floor = lapse.floor;
                    head.dropped_early += lapse.early;
                    self.value_logs.insert(place, head);
                }
                Edit::Drop => {
                    if let Some(held) = self.value_logs.remove(&place) {
                        self.drop_log(held.log);
                    }
                }
            }
        }
    }

    /// Keep `row` in the changelog `log` at `version`, unless it holds the same bytes; whether it
    /// changed.
    fn keep_row(&mut self, log: u64, row: &Row<'_>, version: u64) -> bool {
        let place = (log, row.key.to_vec());
        if let Some(held) = self.value_rows.get(&place) {
            if matches!(&held.kept, Kept::Row { bytes, .. } if bytes.as_slice() == row.bytes) {
                return false;
            }
            self.value_versions
                .remove(&(log, held.version, row.key.to_vec()));
        }
        let holder = blob_rules::changelog_row(log, row.key);
        self.blobs.put_down(HolderKind::ChangelogRow, &holder);
        self.blobs
            .carry(HolderKind::ChangelogRow, &holder, row.blobs);
        let blobs: BTreeSet<Address> = row.blobs.iter().copied().collect();
        self.value_versions.insert((log, version, row.key.to_vec()));
        self.value_rows.insert(
            place,
            HeldRow {
                version,
                sealed_key: row.sealed_key.to_vec(),
                kept: Kept::Row {
                    bytes: row.bytes.to_vec(),
                    blobs: blobs.into_iter().collect(),
                    sealed: row.sealed.to_vec(),
                },
            },
        );
        true
    }

    /// Remove `key` from the changelog `log` at `version`, at `now_ms`, leaving its marker, when
    /// it holds a row of it; whether it did.
    fn remove_row(&mut self, log: u64, key: &[u8], version: u64, now_ms: u64) -> bool {
        let place = (log, key.to_vec());
        let Some(row) = self
            .value_rows
            .get_mut(&place)
            .filter(|held| matches!(held.kept, Kept::Row { .. }))
        else {
            return false;
        };
        let held = std::mem::replace(&mut row.version, version);
        row.kept = Kept::Removed {
            removed_ms: moment(now_ms),
        };
        self.value_versions.remove(&(log, held, key.to_vec()));
        self.value_versions.insert((log, version, key.to_vec()));
        self.blobs.put_down(
            HolderKind::ChangelogRow,
            &blob_rules::changelog_row(log, key),
        );
        true
    }

    /// The keys of the changelog `log` whose version is at least `from`, in the order of their
    /// versions and of their keys within one, each with what it holds.
    fn by_version(
        &self,
        log: u64,
        from: u64,
    ) -> impl Iterator<Item = (u64, &Vec<u8>, &HeldRow)> + '_ {
        self.value_versions
            .range((log, from, Vec::new())..)
            .take_while(move |(held, _, _)| *held == log)
            .filter_map(move |(_, version, key)| {
                self.value_rows
                    .get(&(log, key.clone()))
                    .map(|row| (*version, key, row))
            })
    }

    /// The markers of the changelog `log`, in the order of their versions.
    fn markers_of(&self, log: u64) -> Vec<value_rules::Marker> {
        self.by_version(log, 0)
            .filter_map(|(version, key, row)| match row.kept {
                Kept::Removed { removed_ms } => Some(value_rules::Marker {
                    key: key.clone(),
                    version,
                    removed_ms,
                }),
                Kept::Row { .. } => None,
            })
            .collect()
    }

    /// Drop every key of the changelog `log`, its rows, its markers and its grants.
    fn drop_log(&mut self, log: u64) {
        let rows = self.value_rows.range((log, Vec::new())..);
        for ((_, key), _) in rows.take_while(|((held, _), _)| *held == log) {
            self.blobs.put_down(
                HolderKind::ChangelogRow,
                &blob_rules::changelog_row(log, key),
            );
        }
        self.value_rows.retain(|(held, _), _| *held != log);
        self.value_versions.retain(|(held, _, _)| *held != log);
    }

    /// Drop every changelog of `session`.
    fn drop_values_of(&mut self, session: &Session) {
        let ended: Vec<ValuePlace> = self
            .value_logs
            .keys()
            .filter(|(held, _, _)| held == session)
            .cloned()
            .collect();
        for place in ended {
            if let Some(held) = self.value_logs.remove(&place) {
                self.drop_log(held.log);
            }
        }
    }

    /// Write `tables`, admitted ([`tables::admit`]), to the rows of `session`.
    fn keep_tables(&mut self, session: &Session, tables: &[TableWrite<'_>]) {
        for write in tables {
            let place = (session.clone(), write.table.to_string());
            let rows = match write.change {
                TableChange::Moved { removed, put } => {
                    let mut rows = self.tables.remove(&place).unwrap_or_default();
                    for key in removed {
                        rows.remove(key);
                    }
                    rows.extend(held_rows(put));
                    rows
                }
                TableChange::Whole { rows } => held_rows(rows).collect(),
                TableChange::Staged { .. } => self
                    .staged
                    .remove(&place)
                    .map(|staged| staged.rows)
                    .unwrap_or_default(),
                TableChange::Dropped => HeldRows::new(),
            };
            if rows.is_empty() {
                self.tables.remove(&place);
            } else {
                self.tables.insert(place, rows);
            }
        }
    }

    /// The rows `session` stages of `table` under `number` by the lease of `fence`: refused when
    /// there are none.
    fn staged_under(
        &mut self,
        session: &Session,
        table: &str,
        fence: u64,
        number: u64,
    ) -> Result<&mut StagedRows, Failure> {
        self.staged
            .get_mut(&(session.clone(), table.to_string()))
            .filter(|staged| staged.number == number && staged.fence == fence)
            .ok_or_else(|| {
                Failure::refused(TablesRefused::Unstaged {
                    table: table.to_string(),
                })
            })
    }

    /// [`SessionStore::stage`] of a table of `session`.
    fn stage(&mut self, session: &Session, stage: &Stage<'_>) -> Result<u64, WriteError> {
        // The version is judged by the write that names the number, so none is presented here.
        rules::admit_write(self.leases.get(session), stage.fence, 0, 0)?;
        let number = match stage.number {
            Some(number) => number,
            None => {
                self.staged_last += 1;
                self.staged.insert(
                    (session.clone(), stage.table.to_string()),
                    StagedRows {
                        number: self.staged_last,
                        fence: stage.fence,
                        rows: HeldRows::new(),
                    },
                );
                self.staged_last
            }
        };
        self.staged_under(session, stage.table, stage.fence, number)?
            .rows
            .extend(held_rows(stage.rows));
        Ok(number)
    }

    /// Remove every row of the tables of `session`, those it stages among them.
    fn drop_tables_of(&mut self, session: &Session) {
        self.staged.retain(|(of, _), _| of != session);
        let ended: Vec<TablePlace> = self
            .tables_of(session)
            .map(|(name, _)| (session.clone(), name.clone()))
            .collect();
        for place in ended {
            self.tables.remove(&place);
        }
    }

    /// The tables of `session` that have a row, in the order of their names.
    fn tables_of<'a>(
        &'a self,
        session: &'a Session,
    ) -> impl Iterator<Item = (&'a String, &'a HeldRows)> + 'a {
        self.tables
            .range((session.clone(), String::new())..)
            .take_while(move |((held, _), _)| held == session)
            .map(|((_, name), rows)| (name, rows))
    }

    /// The head of `held`, as [`ValueStore::changelog`] answers it.
    fn changelog_of(&self, held: &LogHead) -> Changelog {
        Changelog {
            generation: held.generation,
            floor: held.floor,
            changed: held.changed,
            markers: self.markers_of(held.log).len() as u64,
            dropped_early: held.dropped_early,
        }
    }

    /// What the changelog `log` changed above `from`: its rows and its markers, each in the order
    /// of their versions.
    fn changes_of(&self, log: u64, from: u64) -> (Vec<ValueRow>, Vec<Removed>) {
        let mut rows = Vec::new();
        let mut removed = Vec::new();
        let Some(above) = from.checked_add(1) else {
            return (rows, removed);
        };
        for (version, key, row) in self.by_version(log, above) {
            match &row.kept {
                Kept::Row {
                    bytes,
                    blobs,
                    sealed,
                } => rows.push(ValueRow {
                    key: key.clone(),
                    version,
                    bytes: bytes.clone(),
                    blobs: blobs.clone(),
                    sealed_key: row.sealed_key.clone(),
                    sealed: sealed.clone(),
                }),
                Kept::Removed { .. } => removed.push(Removed {
                    key: key.clone(),
                    version,
                    sealed_key: row.sealed_key.clone(),
                }),
            }
        }
        (rows, removed)
    }

    /// The key of a changelog kept at `place`, a session of `machine`.
    fn row_at(&mut self, machine: &str, place: &RowPlace) -> Option<&mut HeldRow> {
        let named = (
            session(machine, &place.session),
            place.value.clone(),
            place.viewer.clone(),
        );
        let log = self.value_logs.get(&named)?.log;
        self.value_rows.get_mut(&(log, place.key.clone()))
    }

    /// A page of the rows of the changelog `log` after `after`, or from its first key, in the
    /// order of the keys' bytes, of at most `limit` rows ([`value_rules::page_rows`]), and whether
    /// it is the last.
    fn page_of(&self, log: u64, after: Option<&[u8]>, limit: usize) -> (Vec<ValueRow>, bool) {
        let taken = value_rules::page_rows(limit);
        let from = match after {
            Some(after) => Bound::Excluded((log, after.to_vec())),
            None => Bound::Included((log, Vec::new())),
        };
        let mut rows: Vec<ValueRow> = self
            .value_rows
            .range((from, Bound::Unbounded))
            .take_while(|((held, _), _)| *held == log)
            .filter_map(|((_, key), row)| match &row.kept {
                Kept::Row {
                    bytes,
                    blobs,
                    sealed,
                } => Some(ValueRow {
                    key: key.clone(),
                    version: row.version,
                    bytes: bytes.clone(),
                    blobs: blobs.clone(),
                    sealed_key: row.sealed_key.clone(),
                    sealed: sealed.clone(),
                }),
                Kept::Removed { .. } => None,
            })
            .take(taken.saturating_add(1))
            .collect();
        let last = rows.len() <= taken;
        rows.truncate(taken);
        (rows, last)
    }
}

/// The key a first result, or the sequence of an append, is kept under: the session, the
/// incarnation as a store keeps it ([`Identity::kept_incarnation`]), the invoke and the start.
type IdentityKey = (String, Vec<u8>, String, u64);

/// The key a first result is kept under.
fn identity_key(identity: &Identity<'_>) -> IdentityKey {
    (
        identity.session.to_string(),
        identity.kept_incarnation().to_vec(),
        identity.invoke.to_string(),
        identity.start,
    )
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// A handle on the same store that keeps the sessions of `machine` (ADR 0114, D2): every call
    /// that names a key names the session of `machine` and that key, and what the handles share
    /// (the journal, the outboxes, the counter that numbers versions and fences) is one.
    pub fn of_machine(&self, machine: &str) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            machine: machine.to_string(),
        }
    }

    /// The session of this handle's machine that `key` names.
    fn session(&self, key: &str) -> Session {
        session(&self.machine, key)
    }

    /// Whether something may be kept in `records` for a start made under the lease `under`, or under
    /// none.
    fn admits_keep(&self, records: &Records, under: Option<HeldLease<'_>>) -> bool {
        under.is_none_or(|lease| {
            let holding = records.leases.get(&self.session(lease.key));
            rules::admits_keep(holding, lease.fence)
        })
    }

    /// The records, whatever a thread that panicked while it held them left: nothing, since every
    /// call changes them only after its checks, in steps that do not panic.
    fn records(&self) -> MutexGuard<'_, Records> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SessionStore for MemoryStore {
    fn machine(&self) -> &str {
        &self.machine
    }

    fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
        Ok(self.records().sessions.get(&self.session(key)).cloned())
    }

    fn load(&self, key: &str) -> Result<Option<Loaded>, Failure> {
        let named = self.session(key);
        let records = self.records();
        let Some(stored) = records.sessions.get(&named) else {
            return Ok(None);
        };
        let tables = records
            .tables_of(&named)
            .map(|(name, held)| {
                let mut rows: Vec<TableRow> =
                    held.iter().map(|(key, row)| table_row(key, row)).collect();
                rows.sort_by_key(|row| row.place);
                TableRows {
                    table: name.clone(),
                    rows,
                }
            })
            .collect();
        Ok(Some(Loaded {
            tables,
            ..Loaded::from(stored.clone())
        }))
    }

    fn rows_of(
        &self,
        key: &str,
        table: &str,
        keys: &[Vec<u8>],
    ) -> Result<Vec<Option<TableRow>>, Failure> {
        let place = (self.session(key), table.to_string());
        let records = self.records();
        let held = records.tables.get(&place);
        Ok(keys
            .iter()
            .map(|key| {
                held.and_then(|rows| rows.get(key))
                    .map(|row| table_row(key, row))
            })
            .collect())
    }

    fn rows_after(
        &self,
        key: &str,
        after: Option<(&str, &[u8])>,
        limit: usize,
    ) -> Result<Vec<TableRows>, Failure> {
        let named = self.session(key);
        let records = self.records();
        let mut left = limit;
        let mut pages = Vec::new();
        for (name, held) in records.tables_of(&named) {
            let from = match after {
                Some((table, _)) if name.as_str() < table => continue,
                Some((table, key)) if name.as_str() == table => Bound::Excluded(key.to_vec()),
                _ => Bound::Unbounded,
            };
            let rows: Vec<TableRow> = held
                .range((from, Bound::Unbounded))
                .take(left)
                .map(|(key, row)| table_row(key, row))
                .collect();
            left -= rows.len();
            if !rows.is_empty() {
                pages.push(TableRows {
                    table: name.clone(),
                    rows,
                });
            }
        }
        Ok(pages)
    }

    fn stage(&self, key: &str, stage: &Stage<'_>) -> Result<Staged, WriteError> {
        let number = self.records().stage(&self.session(key), stage)?;
        Ok(Staged {
            number,
            bound: Vec::new(),
        })
    }

    /// The rows a write takes from a session are dropped by that write, whatever their number, so
    /// what is left to let go of is what a staging given up holds: as much of it as there is, since
    /// nobody waits for a disk here.
    fn let_go(&self, now_ms: u64, _limit: usize) -> Result<bool, Failure> {
        let mut records = self.records();
        let Records { staged, leases, .. } = &mut *records;
        staged.retain(|(session, _), staged| {
            leases
                .get(session)
                .is_some_and(|held| held.fence == staged.fence && held.expires_ms > now_ms)
        });
        Ok(false)
    }

    fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        self.records().write(&self.machine, key, write)
    }

    /// Every item under the one lock that is the batch's transaction, each decided by the same
    /// steps as a call of its own, which change nothing before the rules admitted the item.
    fn write_many(&self, batch: &[Batched<'_>]) -> Result<Vec<Decided>, Failure> {
        let mut records = self.records();
        Ok(batch
            .iter()
            .map(|item| match *item {
                Batched::Write { key, write } => records
                    .write(&self.machine, key, &write)
                    .map(Committed::Written),
                Batched::Acknowledge {
                    client,
                    incarnation,
                    through,
                    now_ms,
                } => Ok(Committed::Acknowledged(records.acknowledge(
                    client,
                    incarnation,
                    through,
                    now_ms,
                ))),
            })
            .collect())
    }

    fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
        let records = self.records();
        let mut listed: Vec<Due> = records
            .sessions
            .iter()
            .filter(|((machine, _), _)| *machine == self.machine)
            .filter_map(|((_, key), stored)| {
                stored.earliest_due.filter(|&due| due <= ms).map(|due| Due {
                    key: key.clone(),
                    due,
                })
            })
            .collect();
        // The map is in the order of the keys, and a stable sort keeps it among equal dues.
        listed.sort_by_key(|entry| entry.due);
        listed.truncate(limit);
        Ok(listed)
    }

    fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        let records = self.records();
        let from = match after {
            Some(after) => Bound::Excluded(self.session(after)),
            None => Bound::Included(self.session("")),
        };
        Ok(records
            .sessions
            .range((from, Bound::Unbounded))
            .take_while(|((machine, _), _)| *machine == self.machine)
            .take(limit)
            .map(|((_, key), _)| key.clone())
            .collect())
    }

    fn acquire(
        &self,
        key: &str,
        owner: &str,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Lease, AcquireError> {
        let named = self.session(key);
        let mut records = self.records();
        rules::admit_acquire(records.leases.get(&named), owner, now_ms)?;
        let lease = Lease {
            fence: records.next_number(),
            expires_ms: rules::expiry(now_ms, ttl_ms),
        };
        records.leases.insert(
            named,
            Holding {
                owner: owner.to_string(),
                fence: lease.fence,
                expires_ms: lease.expires_ms,
            },
        );
        Ok(lease)
    }

    fn renew(&self, key: &str, fence: u64, ttl_ms: u64, now_ms: u64) -> Result<Lease, LeaseError> {
        self.records()
            .renew(&self.session(key), fence, ttl_ms, now_ms)
    }

    fn renew_many(
        &self,
        held: &[HeldLease<'_>],
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Vec<Result<Lease, LeaseError>>, Failure> {
        let mut records = self.records();
        Ok(held
            .iter()
            .map(|lease| records.renew(&self.session(lease.key), lease.fence, ttl_ms, now_ms))
            .collect())
    }

    fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
        let named = self.session(key);
        let mut records = self.records();
        rules::admit_release(records.leases.get(&named), fence)?;
        records.leases.remove(&named);
        Ok(())
    }

    fn release_many(&self, held: &[HeldLease<'_>]) -> Result<Vec<Result<(), LeaseError>>, Failure> {
        let mut records = self.records();
        Ok(held
            .iter()
            .map(|lease| -> Result<(), LeaseError> {
                let named = self.session(lease.key);
                rules::admit_release(records.leases.get(&named), lease.fence)?;
                records.leases.remove(&named);
                Ok(())
            })
            .collect())
    }

    fn append(
        &self,
        appends: &[Append<'_>],
        now_ms: u64,
    ) -> Result<Vec<Option<Appended>>, Failure> {
        let mut records = self.records();
        let mut named = appends.iter().flat_map(|append| append.blobs);
        if named.any(|address| !records.blobs.keeps(address)) {
            return Err(Failure::refused(CollectedBlob));
        }
        Ok(records.append(&self.machine, appends, now_ms))
    }

    fn outbox(&self, client: &str) -> Result<Option<Outbox>, Failure> {
        Ok(self.records().outbox(client))
    }

    fn open_outbox(&self, client: &str, incarnation: &str, now_ms: u64) -> Result<Outbox, Failure> {
        let mut records = self.records();
        records
            .heads
            .entry(client.to_string())
            .or_insert_with(|| Head {
                incarnation: incarnation.to_string(),
                next: 1,
                touched_ms: moment(now_ms),
            });
        Ok(records
            .outbox(client)
            .expect("the outbox was opened in this transaction"))
    }

    fn acknowledge(
        &self,
        client: &str,
        incarnation: &str,
        through: u64,
        now_ms: u64,
    ) -> Result<u64, Failure> {
        Ok(self
            .records()
            .acknowledge(client, incarnation, through, now_ms))
    }

    fn expire(&self, client: &str, before_ms: u64, limit: usize) -> Result<Expiry, Failure> {
        Ok(self.records().expire(client, before_ms, limit))
    }

    fn notes(&self, key: &str) -> Result<Vec<Note>, Failure> {
        let named = self.session(key);
        let records = self.records();
        Ok(records
            .notes
            .values()
            .filter(|row| row.session == named)
            .map(|row| row.note.clone())
            .collect())
    }

    fn outbox_clients_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<String>, Failure> {
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        Ok(self
            .records()
            .heads
            .range::<str, _>((from, Bound::Unbounded))
            .take(limit)
            .map(|(client, _)| client.clone())
            .collect())
    }

    fn reseal_entry(
        &self,
        client: &str,
        number: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        let mut records = self.records();
        Ok(
            match records.entries.get_mut(&(client.to_string(), number)) {
                Some(entry) if entry.envelope == held => {
                    entry.envelope = envelope.to_vec();
                    true
                }
                _ => false,
            },
        )
    }

    fn reseal_note(
        &self,
        key: &str,
        id: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        let named = self.session(key);
        let mut records = self.records();
        Ok(match records.notes.get_mut(&id) {
            Some(row) if row.session == named && row.note.envelope == held => {
                row.note.envelope = envelope.to_vec();
                true
            }
            _ => false,
        })
    }
}

/// The members, kept beside the sessions so that a write made under an incarnation is judged
/// against them under the one lock that is its transaction.
impl MembershipStore for MemoryStore {
    fn offer_as(
        &self,
        member: &str,
        join: &Join<'_>,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Joined, Failure> {
        let mut records = self.records();
        let offer = records.offers.get(member);
        let credential = match judge::join(records.members.get(member), offer, join, now_ms) {
            JoinJudged::Again(offered) => return Ok(Joined::Offered(offered)),
            JoinJudged::Held => return Ok(Joined::Held),
            JoinJudged::Offer { credential } => credential,
        };
        let offered = Offered {
            incarnation: records.next_number(),
            expires_ms: rules::expiry(now_ms, ttl_ms),
        };
        records.offers.insert(
            member.to_string(),
            Offer {
                incarnation: offered.incarnation,
                nonce: join.nonce.to_string(),
                expires_ms: offered.expires_ms,
                offered_ms: moment(now_ms),
                joining: join.joining,
                credential,
                judged: 0,
            },
        );
        Ok(Joined::Offered(offered))
    }

    fn admit_as(
        &self,
        member: &str,
        exchange: &Exchange<'_>,
        terms: Terms,
        now_ms: u64,
    ) -> Result<Admission, Failure> {
        let mut records = self.records();
        let others = records
            .members
            .iter()
            .filter(|(name, held)| name.as_str() != member && judge::member_stands(held, now_ms))
            .count() as u64;
        let judged = judge::admit(
            records.members.get(member),
            records.offers.get(member),
            others,
            exchange,
            terms,
            now_ms,
        );
        let undelivered = match judged {
            Judged::Confirm { .. } => records.end_outbox(member),
            Judged::Renew { .. } | Judged::Refuse(_) => Vec::new(),
        };
        let admission = judged.admission(&undelivered);
        match judged {
            Judged::Renew { member: renewed } => {
                records.members.insert(member.to_string(), renewed);
            }
            Judged::Confirm {
                member: confirmed,
                ended,
            } => {
                records.members.insert(member.to_string(), confirmed);
                records.offers.remove(member);
                if let Some(ended) = ended {
                    records.end_subscriptions(ended);
                }
            }
            Judged::Refuse(_) => {}
        }
        Ok(admission)
    }

    fn judge_offer(
        &self,
        member: &str,
        incarnation: u64,
        most: u32,
        now_ms: u64,
    ) -> Result<Judging, Failure> {
        let mut records = self.records();
        let judged = judge::one_more_proof(records.offers.get(member), incarnation, most, now_ms);
        match judged {
            OfferJudged::Count { number, .. } => {
                if let Some(offer) = records.offers.get_mut(member) {
                    offer.judged = number;
                }
            }
            OfferJudged::End => {
                records.offers.remove(member);
            }
            OfferJudged::Nothing => {}
        }
        Ok(judged.judging())
    }

    fn membership(&self, member: &str) -> Result<Membership, Failure> {
        let records = self.records();
        Ok(Membership {
            member: records.members.get(member).cloned(),
            offer: records.offers.get(member).cloned(),
        })
    }

    fn end_expired(&self, before_ms: u64, limit: usize) -> Result<Vec<Ended>, Failure> {
        let mut records = self.records();
        let mut members: Vec<(u64, String, u64)> = records
            .members
            .iter()
            .filter(|(_, held)| held.ends_ms() <= before_ms)
            .map(|(name, held)| (held.ends_ms(), name.clone(), held.incarnation))
            .collect();
        members.sort();
        members.truncate(limit);
        let mut offers: Vec<(u64, String)> = records
            .offers
            .iter()
            .filter(|(_, offer)| offer.expires_ms <= before_ms)
            .map(|(name, offer)| (offer.expires_ms, name.clone()))
            .collect();
        offers.sort();
        offers.truncate(limit);
        for (_, name) in &offers {
            records.offers.remove(name);
        }
        let mut ended: Vec<Ended> = Vec::with_capacity(members.len());
        let mut let_go = 0;
        for (_, name, incarnation) in members {
            if let_go >= limit {
                break;
            }
            let gone = records.end_member(name, incarnation);
            let_go += gone.undelivered.len();
            ended.push(gone);
        }
        Ok(ended)
    }

    fn end_revoked(&self, revocation: Revocation<'_>) -> Result<Vec<RevokedMember>, Failure> {
        let mut records = self.records();
        records
            .offers
            .retain(|name, offer| !judge::withdraws(&revocation, name, offer));
        Ok(records.revoke(&revocation))
    }

    fn renew_delegation(
        &self,
        member: &str,
        incarnation: u64,
        person: PersonKey<'_>,
        until_ms: u64,
        now_ms: u64,
    ) -> Result<Renewal, Failure> {
        let mut records = self.records();
        let (renewal, renewed) = judge::renew(
            records.members.get(member),
            incarnation,
            person,
            until_ms,
            now_ms,
        );
        if let Some(renewed) = renewed {
            records.members.insert(member.to_string(), renewed);
        }
        Ok(renewal)
    }

    fn delegated_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        let records = self.records();
        Ok(records
            .members
            .iter()
            .filter(|(name, held)| {
                held.delegation.is_some() && after.is_none_or(|after| name.as_str() > after)
            })
            .map(|(name, _)| name.clone())
            .take(limit)
            .collect())
    }

    fn reseal_delegation(
        &self,
        member: &str,
        incarnation: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        let mut records = self.records();
        let Some(delegation) = records
            .members
            .get_mut(member)
            .filter(|kept| kept.incarnation == incarnation)
            .and_then(|kept| kept.delegation.as_mut())
            .filter(|delegation| delegation.sealed == held)
        else {
            return Ok(false);
        };
        delegation.sealed = sealed.to_vec();
        Ok(true)
    }

    fn credential_entry(&self, credential: &str) -> String {
        credential.to_string()
    }

    fn settle(&self, settling: &[Settling<'_>]) -> Result<Settlement, Failure> {
        let mut records = self.records();
        let mut replaced = false;
        for settling in settling {
            let held = records.settled.get(settling.name);
            let relied_on = records.relies_on(held, settling);
            match settled_rules::settle(held, settling, relied_on) {
                Settled::Keep => {}
                Settled::Replace => replaced = true,
                Settled::Refuse { held } => {
                    return Ok(Settlement::Refused {
                        name: settling.name.to_string(),
                        held,
                    })
                }
            }
        }
        for settling in settling {
            let held = records
                .settled
                .entry(settling.name.to_string())
                .or_insert_with(|| HeldValue {
                    value: String::new(),
                    machines: BTreeSet::new(),
                });
            held.value = settling.value.to_string();
            held.machines.extend(
                settling
                    .machines
                    .iter()
                    .map(|machine| (*machine).to_string()),
            );
        }
        let ended = if replaced {
            records.end_each(|_, held| judge::proved_under_another(held))
        } else {
            Vec::new()
        };
        Ok(Settlement::Kept { ended })
    }

    fn keep_address_secret(&self, drawn: &[u8]) -> Result<AddressSecret, Failure> {
        let mut records = self.records();
        if let Some(held) = &records.address_secret {
            return Ok(AddressSecret {
                secret: held.clone(),
                ended: Vec::new(),
            });
        }
        records.address_secret = Some(drawn.to_vec());
        Ok(AddressSecret {
            secret: drawn.to_vec(),
            ended: records.end_each(|_, held| judge::addressed_before(held)),
        })
    }

    fn address_secret(&self) -> Result<Option<Vec<u8>>, Failure> {
        Ok(self.records().address_secret.clone())
    }

    fn reseal_address_secret(&self, held: &[u8], sealed: &[u8]) -> Result<bool, Failure> {
        let mut records = self.records();
        match records.address_secret.as_mut() {
            Some(kept) if kept == held => {
                *kept = sealed.to_vec();
                Ok(true)
            }
            Some(_) | None => Ok(false),
        }
    }
}

/// The values of the key-value feature, kept beside the sessions so that a removal of a session
/// deletes its identities' first results under the one lock that is its transaction.
impl KvStore for MemoryStore {
    fn get(&self, key: &str) -> Result<Option<KvEntry>, Failure> {
        Ok(self.records().values.get(key).cloned())
    }

    fn put(&self, key: &str, value: &[u8], quota: Option<u64>) -> Result<Put, Failure> {
        let mut records = self.records();
        if records.values_over_quota(key, quota) {
            return Ok(Put::OverQuota);
        }
        let replaced = records.values.contains_key(key);
        let version = records.write_value(key, value);
        Ok(Put::Written { replaced, version })
    }

    fn put_if(
        &self,
        key: &str,
        value: &[u8],
        expected: Option<u64>,
        quota: Option<u64>,
        identity: Option<&Identity<'_>>,
    ) -> Result<PutIf, Failure> {
        let mut records = self.records();
        if let Some(identity) = identity {
            if let Some(first) = records.first_results.get(&identity_key(identity)) {
                return Ok(first.clone());
            }
        }
        let current = records.values.get(key).map_or(0, |entry| entry.version);
        let result = if !kv_rules::matches(expected, current) {
            PutIf::Unwritten { version: current }
        } else if records.values_over_quota(key, quota) {
            PutIf::OverQuota
        } else {
            PutIf::Written {
                version: records.write_value(key, value),
            }
        };
        if let Some(identity) = identity {
            records
                .first_results
                .insert(identity_key(identity), result.clone());
        }
        Ok(result)
    }

    fn delete(&self, key: &str) -> Result<bool, Failure> {
        let mut records = self.records();
        let existed = records.values.remove(key).is_some();
        if existed {
            records.values_last += 1;
        }
        Ok(existed)
    }

    fn next_key(&self, after: &str, prefix: &str) -> Result<Option<String>, Failure> {
        // Keys with the prefix are contiguous in this order, so the walk starts at the later of
        // the prefix and `after`, and the first key it meets answers or ends it.
        let from = if after.is_empty() || after < prefix {
            Bound::Included(prefix)
        } else {
            Bound::Excluded(after)
        };
        Ok(self
            .records()
            .values
            .range::<str, _>((from, Bound::Unbounded))
            .map(|(key, _)| key)
            .next()
            .filter(|key| kv_rules::walks_to(key, after, prefix))
            .cloned())
    }

    fn entries_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<(String, KvEntry)>, Failure> {
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        Ok(self
            .records()
            .values
            .range::<str, _>((from, Bound::Unbounded))
            .take(limit)
            .map(|(key, entry)| (key.clone(), entry.clone()))
            .collect())
    }

    fn first_result(&self, identity: &Identity<'_>) -> Result<Option<PutIf>, Failure> {
        Ok(self
            .records()
            .first_results
            .get(&identity_key(identity))
            .cloned())
    }

    fn keep_first(&self, identity: &Identity<'_>, result: &PutIf) -> Result<PutIf, Failure> {
        Ok(self
            .records()
            .first_results
            .entry(identity_key(identity))
            .or_insert_with(|| result.clone())
            .clone())
    }

    fn reseal(&self, key: &str, held: &[u8], value: &[u8]) -> Result<bool, Failure> {
        let mut records = self.records();
        Ok(match records.values.get_mut(key) {
            Some(entry) if entry.value == held => {
                entry.value = value.to_vec();
                true
            }
            _ => false,
        })
    }
}

/// The requests of outbound exchanges, kept beside the sessions so that a removal of a session
/// deletes its identities' requests under the one lock that is its transaction.
impl ExchangeStore for MemoryStore {
    fn keep_request(
        &self,
        identity: &OperationIdentity<'_>,
        under: Option<HeldLease<'_>>,
        request: &KeptRequest,
    ) -> Result<Keeping, Failure> {
        let mut records = self.records();
        if !self.admits_keep(&records, under) {
            return Ok(Keeping::Superseded);
        }
        Ok(
            match records.exchange_requests.entry(KeptIdentity::of(identity)) {
                Entry::Occupied(held) => Keeping::Held(held.get().clone()),
                Entry::Vacant(place) => {
                    place.insert(request.clone());
                    Keeping::Kept
                }
            },
        )
    }

    fn keep_request_holding(
        &self,
        identity: &Identity<'_>,
        under: Option<HeldLease<'_>>,
        request: &KeptRequest,
        blobs: &[Address],
    ) -> Result<Keeping, Failure> {
        let mut records = self.records();
        if !self.admits_keep(&records, under) {
            return Ok(Keeping::Superseded);
        }
        let named = KeptIdentity::of(&OperationIdentity::Invocation(*identity));
        if let Some(held) = records.exchange_requests.get(&named) {
            return Ok(Keeping::Held(held.clone()));
        }
        records.carry_kept(identity, blobs)?;
        records.exchange_requests.insert(named, request.clone());
        Ok(Keeping::Kept)
    }

    fn keep_result(
        &self,
        identity: &Identity<'_>,
        under: Option<HeldLease<'_>>,
        result: &[u8],
        blobs: &[Address],
    ) -> Result<KeepingResult, Failure> {
        let mut records = self.records();
        if !self.admits_keep(&records, under) {
            return Ok(KeepingResult::Superseded);
        }
        let named = KeptIdentity::of(&OperationIdentity::Invocation(*identity));
        if let Some(held) = records.invocation_results.get(&named) {
            return Ok(KeepingResult::Held(held.clone()));
        }
        records.carry_kept(identity, blobs)?;
        records.invocation_results.insert(named, result.to_vec());
        Ok(KeepingResult::Kept)
    }

    fn kept_result(&self, identity: &Identity<'_>) -> Result<Option<Vec<u8>>, Failure> {
        let named = KeptIdentity::of(&OperationIdentity::Invocation(*identity));
        Ok(self.records().invocation_results.get(&named).cloned())
    }

    fn results_after(
        &self,
        after: Option<&KeptIdentity>,
        limit: usize,
    ) -> Result<Vec<(KeptIdentity, Vec<u8>)>, Failure> {
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        Ok(self
            .records()
            .invocation_results
            .range::<KeptIdentity, _>((from, Bound::Unbounded))
            .take(limit)
            .map(|(kept, result)| (kept.clone(), result.clone()))
            .collect())
    }

    fn reseal_result(
        &self,
        identity: &Identity<'_>,
        held: &[u8],
        result: &[u8],
    ) -> Result<bool, Failure> {
        let named = KeptIdentity::of(&OperationIdentity::Invocation(*identity));
        let mut records = self.records();
        Ok(match records.invocation_results.get_mut(&named) {
            Some(kept) if kept == held => {
                *kept = result.to_vec();
                true
            }
            _ => false,
        })
    }

    fn kept_request(
        &self,
        identity: &OperationIdentity<'_>,
    ) -> Result<Option<KeptRequest>, Failure> {
        Ok(self
            .records()
            .exchange_requests
            .get(&KeptIdentity::of(identity))
            .cloned())
    }

    fn requests_after(
        &self,
        after: Option<&KeptIdentity>,
        limit: usize,
    ) -> Result<Vec<(KeptIdentity, KeptRequest)>, Failure> {
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        Ok(self
            .records()
            .exchange_requests
            .range::<KeptIdentity, _>((from, Bound::Unbounded))
            .take(limit)
            .map(|(kept, request)| (kept.clone(), request.clone()))
            .collect())
    }

    fn reseal_request(
        &self,
        identity: &OperationIdentity<'_>,
        held: &[u8],
        request: &[u8],
    ) -> Result<bool, Failure> {
        let mut records = self.records();
        Ok(
            match records
                .exchange_requests
                .get_mut(&KeptIdentity::of(identity))
            {
                Some(kept) if kept.request == held => {
                    kept.request = request.to_vec();
                    true
                }
                _ => false,
            },
        )
    }
}

/// The credentials of outbound exchanges (module [`crate::outbound_credentials`]), each row's
/// generation a number of the store's counter, so a row provisioned again after its removal does
/// not take a generation it had.
impl OutboundCredentialStore for MemoryStore {
    fn provision_outbound(&self, name: &str, secrets: &[u8]) -> Result<u64, Failure> {
        Ok(self.records().provision(name, secrets))
    }

    fn provision_outbound_first(&self, name: &str, secrets: &[u8]) -> Result<Option<u64>, Failure> {
        let mut records = self.records();
        if records.outbound.contains_key(name) {
            return Ok(None);
        }
        Ok(Some(records.provision(name, secrets)))
    }

    fn outbound_credential(&self, name: &str) -> Result<Option<OutboundCredentialRow>, Failure> {
        Ok(self.records().outbound.get(name).cloned())
    }

    fn write_outbound(
        &self,
        name: &str,
        read: u64,
        write: &OutboundWrite,
    ) -> Result<OutboundWritten, Failure> {
        let mut records = self.records();
        match records.outbound.get(name) {
            None => return Ok(OutboundWritten::Gone),
            Some(row) if row.generation != read => return Ok(OutboundWritten::Moved(row.clone())),
            Some(_) => (),
        }
        let generation = records.next_number();
        let row = records
            .outbound
            .get_mut(name)
            .expect("the row was read under the lock");
        if let Some(secrets) = &write.secrets {
            row.secrets = secrets.clone();
        }
        row.expires_ms = moment(write.expires_ms);
        row.claimed_until_ms = moment(write.claimed_until_ms);
        row.generation = generation;
        Ok(OutboundWritten::Written { generation })
    }

    fn remove_outbound(&self, name: &str) -> Result<bool, Failure> {
        Ok(self.records().outbound.remove(name).is_some())
    }

    fn outbound_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OutboundCredentialRow>, Failure> {
        let from = after.map_or(Bound::Unbounded, |after| Bound::Excluded(after.to_string()));
        Ok(self
            .records()
            .outbound
            .range((from, Bound::Unbounded))
            .take(limit)
            .map(|(_, row)| row.clone())
            .collect())
    }

    fn reseal_outbound(&self, name: &str, held: &[u8], secrets: &[u8]) -> Result<bool, Failure> {
        let mut records = self.records();
        Ok(match records.outbound.get_mut(name) {
            Some(row) if row.secrets == held => {
                row.secrets = secrets.to_vec();
                true
            }
            _ => false,
        })
    }
}

/// The audit log, kept beside the sessions so that a removal of a session deletes its
/// identities under the one lock that is its transaction.
impl AuditStore for MemoryStore {
    fn audit_head(&self, stream: &str) -> Result<AuditHead, Failure> {
        Ok(self
            .records()
            .audit_heads
            .get(stream)
            .copied()
            .unwrap_or(AuditHead::EMPTY))
    }

    fn audit_append(
        &self,
        row: &AuditRow,
        checkpoint: Option<&[u8]>,
        identity: Option<&Identity<'_>>,
    ) -> Result<AuditAppend, Failure> {
        let mut records = self.records();
        if let Some(identity) = identity {
            if let Some(sequence) = records.audit_identities.get(&identity_key(identity)) {
                return Ok(AuditAppend::Repeated {
                    sequence: *sequence,
                });
            }
        }
        let head = records
            .audit_heads
            .get(&row.stream)
            .copied()
            .unwrap_or(AuditHead::EMPTY);
        if let Err(moved) = audit_rules::follows(&head, row) {
            return Ok(moved);
        }
        records.audit_heads.insert(
            row.stream.clone(),
            AuditHead {
                sequence: row.sequence,
                chain: row.chain,
            },
        );
        records
            .audit_rows
            .insert((row.stream.clone(), row.sequence), row.clone());
        if let Some(signature) = checkpoint {
            records.audit_checkpoints.insert(
                (row.stream.clone(), row.sequence),
                AuditCheckpoint {
                    stream: row.stream.clone(),
                    sequence: row.sequence,
                    chain: row.chain,
                    signature: signature.to_vec(),
                },
            );
        }
        if let Some(identity) = identity {
            records
                .audit_identities
                .insert(identity_key(identity), row.sequence);
        }
        Ok(AuditAppend::Appended)
    }

    fn audit_checkpoint(&self, checkpoint: &AuditCheckpoint) -> Result<bool, Failure> {
        let mut records = self.records();
        let key = (checkpoint.stream.clone(), checkpoint.sequence);
        if records.audit_checkpoints.contains_key(&key) {
            return Ok(false);
        }
        records.audit_checkpoints.insert(key, checkpoint.clone());
        Ok(true)
    }

    fn audit_rows(&self, stream: &str, after: u64, limit: usize) -> Result<Vec<AuditRow>, Failure> {
        let records = self.records();
        let Some(from) = after.checked_add(1) else {
            return Ok(Vec::new());
        };
        Ok(records
            .audit_rows
            .range((stream.to_string(), from)..=(stream.to_string(), u64::MAX))
            .take(limit)
            .map(|(_, row)| row.clone())
            .collect())
    }

    fn audit_checkpoints(&self, stream: &str) -> Result<Vec<AuditCheckpoint>, Failure> {
        let records = self.records();
        Ok(records
            .audit_checkpoints
            .range((stream.to_string(), 0)..=(stream.to_string(), u64::MAX))
            .map(|(_, checkpoint)| checkpoint.clone())
            .collect())
    }

    fn audit_drop_through(&self, stream: &str, through: u64) -> Result<u64, Failure> {
        let mut records = self.records();
        if !records
            .audit_checkpoints
            .contains_key(&(stream.to_string(), through))
        {
            return Err(Failure::refused(NoCheckpointAt {
                stream: stream.to_string(),
                sequence: through,
            }));
        }
        let before = records.audit_rows.len();
        records
            .audit_rows
            .retain(|(of, sequence), _| of != stream || *sequence > through);
        records
            .audit_checkpoints
            .retain(|(of, sequence), _| of != stream || *sequence >= through);
        Ok((before - records.audit_rows.len()) as u64)
    }

    fn audit_first(&self, identity: &Identity<'_>) -> Result<Option<u64>, Failure> {
        Ok(self
            .records()
            .audit_identities
            .get(&identity_key(identity))
            .copied())
    }

    fn audit_streams_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<String>, Failure> {
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        Ok(self
            .records()
            .audit_heads
            .range::<str, _>((from, Bound::Unbounded))
            .take(limit)
            .map(|(stream, _)| stream.clone())
            .collect())
    }

    fn audit_reseal_row(
        &self,
        stream: &str,
        sequence: u64,
        held: &[u8],
        entry: &[u8],
    ) -> Result<bool, Failure> {
        let mut records = self.records();
        Ok(
            match records.audit_rows.get_mut(&(stream.to_string(), sequence)) {
                Some(row) if row.entry == held => {
                    row.entry = entry.to_vec();
                    true
                }
                _ => false,
            },
        )
    }

    fn audit_reseal_checkpoint(
        &self,
        stream: &str,
        sequence: u64,
        held: &[u8],
        signature: &[u8],
    ) -> Result<bool, Failure> {
        let mut records = self.records();
        Ok(
            match records
                .audit_checkpoints
                .get_mut(&(stream.to_string(), sequence))
            {
                Some(checkpoint) if checkpoint.signature == held => {
                    checkpoint.signature = signature.to_vec();
                    true
                }
                _ => false,
            },
        )
    }
}

/// The journal, kept beside the sessions so that a write keeps its state and its entries under the
/// one lock that is its transaction.
impl JournalStore for MemoryStore {
    fn store_identity(&self) -> Result<String, Failure> {
        QueueStore::identity(self)
    }

    fn after(&self, position: u64, limit: usize) -> Result<JournalPage, Failure> {
        let records = self.records();
        let horizon = records.journal_horizon();
        let entries = match rules::readable(position, horizon) {
            Some(positions) => records
                .journal
                .range(positions)
                .take(limit)
                .map(|(_, entry)| entry.clone())
                .collect(),
            None => Vec::new(),
        };
        Ok(JournalPage { entries, horizon })
    }

    fn stream(&self, stream: Stream<'_>, after: u64, limit: usize) -> Result<JournalPage, Failure> {
        let records = self.records();
        let horizon = records.journal_horizon();
        let entries = match rules::readable(after, horizon) {
            Some(positions) => records
                .journal_of(&stream.to_name(), positions)
                .take(limit)
                .cloned()
                .collect(),
            None => Vec::new(),
        };
        Ok(JournalPage { entries, horizon })
    }

    fn position_at(&self, ms: u64) -> Result<u64, Failure> {
        let records = self.records();
        let Some(positions) = rules::readable(0, records.journal_horizon()) else {
            return Ok(0);
        };
        // The moments of a store that gives its positions in the order of its commits rise with
        // the positions, so the first entry found from the horizon down is the one.
        Ok(records
            .journal
            .range(positions)
            .rev()
            .find(|(_, entry)| entry.recorded_ms <= ms)
            .map_or(0, |(position, _)| *position))
    }

    fn as_of(
        &self,
        stream: Stream<'_>,
        as_of: &AsOf,
        after: AsOfCursor,
        limit: usize,
    ) -> Result<JournalPage, AsOfError> {
        let records = self.records();
        let horizon = records.journal_horizon();
        as_of.admitted(horizon)?;
        let mut held: Vec<&JournalEntry> = records
            .journal_of(&stream.to_name(), EVERY_POSITION)
            .filter(|entry| as_of.includes(entry) && entry.cursor() > after)
            .collect();
        held.sort_by_key(|entry| entry.cursor());
        Ok(JournalPage {
            entries: held.into_iter().take(limit).cloned().collect(),
            horizon,
        })
    }

    fn observe(
        &self,
        name: &str,
        origin: &str,
        version: &[u8],
        fact: &Fact<'_>,
        now_ms: u64,
    ) -> Result<Observation, Failure> {
        let observed = Observed {
            name,
            origin,
            version,
            fact: *fact,
        };
        let mut records = self.records();
        if fact.blobs.iter().any(|blob| !records.blobs.keeps(blob)) {
            return Err(Failure::refused(CollectedBlob));
        }
        let after = records.journal_last;
        let (observation, entry) = records.observation(&observed, after, now_ms)?;
        if let Some(entry) = entry {
            records.carry_journaled(entry.position, fact.blobs);
            records.keep_journaled(entry);
        }
        Ok(observation)
    }

    fn reseal_journaled(&self, position: u64, held: &[u8], data: &[u8]) -> Result<bool, Failure> {
        let mut records = self.records();
        Ok(match records.journal.get_mut(&position) {
            Some(entry) if entry.data == held => {
                entry.data = data.to_vec();
                true
            }
            _ => false,
        })
    }

    fn read_through(&self, reader: &str) -> Result<u64, Failure> {
        Ok(self.records().readers.get(reader).copied().unwrap_or(0))
    }

    fn keep_read(&self, reader: &str, position: u64) -> Result<u64, Failure> {
        let mut records = self.records();
        let horizon = records.journal_horizon();
        if position > horizon {
            return Err(Failure::refused(PastHorizon {
                asked: position,
                horizon,
            }));
        }
        let kept = records.readers.entry(reader.to_string()).or_insert(0);
        *kept = (*kept).max(position);
        Ok(*kept)
    }
}

/// The queues, kept beside the sessions so that a write keeps its state and its rows under the one
/// lock that is its transaction (ADR 0182, D2).
impl QueueStore for MemoryStore {
    fn identity(&self) -> Result<String, Failure> {
        let mut records = self.records();
        Ok(records.identity.get_or_insert_with(drawn_identity).clone())
    }

    fn queued(&self, queue: Queue<'_>, after: u64, limit: usize) -> Result<QueuePage, Failure> {
        let records = self.records();
        let name = queue.to_name();
        let horizon = records.queue_horizon(&name);
        let entries = match rules::readable(after, horizon) {
            Some(positions) => records
                .queue_of(&name, positions)
                .take(limit)
                .cloned()
                .collect(),
            None => Vec::new(),
        };
        Ok(QueuePage { entries, horizon })
    }

    fn queue_depth(&self, queue: Queue<'_>) -> Result<u64, Failure> {
        let records = self.records();
        Ok(records.queue_of(&queue.to_name(), EVERY_POSITION).count() as u64)
    }

    fn queue_read_through(&self, queue: Queue<'_>) -> Result<u64, Failure> {
        Ok(self.records().queue_head(&queue.to_name()).mark)
    }

    fn keep_queue_read(&self, queue: Queue<'_>, position: u64) -> Result<u64, Failure> {
        let mut records = self.records();
        let name = queue.to_name();
        let horizon = records.queue_horizon(&name);
        if position > horizon {
            return Err(Failure::refused(PastHorizon {
                asked: position,
                horizon,
            }));
        }
        let head = records.queue_heads.entry(name.clone()).or_default();
        head.mark = head.mark.max(position);
        let mark = head.mark;
        let passed: Vec<(QueueName, u64)> = records
            .queue_of(&name, 0..=mark)
            .map(|entry| (name.clone(), entry.position))
            .collect();
        for row in &passed {
            records.queue_rows.remove(row);
            records.blobs.put_down(
                HolderKind::SessionEnvelope,
                &session_envelope(queue.sender, queue.receiver, row.1),
            );
        }
        records.blobs.settle();
        Ok(mark)
    }

    fn queues_after(
        &self,
        after: Option<Queue<'_>>,
        limit: usize,
    ) -> Result<Vec<QueueName>, Failure> {
        let from = after.map_or(Bound::Unbounded, |after| Bound::Excluded(after.to_name()));
        Ok(self
            .records()
            .queue_heads
            .range((from, Bound::Unbounded))
            .take(limit)
            .map(|(name, _)| name.clone())
            .collect())
    }

    fn reseal_queued(
        &self,
        queue: Queue<'_>,
        position: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        let mut records = self.records();
        Ok(
            match records.queue_rows.get_mut(&(queue.to_name(), position)) {
                Some(entry) if entry.envelope == held => {
                    entry.envelope = envelope.to_vec();
                    true
                }
                _ => false,
            },
        )
    }
}

/// The changelogs, kept beside the sessions so that a write keeps its state and its values under
/// the one lock that is its transaction, and a read answers them at one version of the session.
/// The subscriptions, kept beside the members whose incarnations they belong to, under the one
/// lock that is a transaction.
impl SubscriptionStore for MemoryStore {
    fn subscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        named: Named<'_>,
        max_subscriptions: u64,
        now_ms: u64,
    ) -> Result<Subscribing, Failure> {
        let mut records = self.records();
        let standing = records.stands_under(member, incarnation, now_ms);
        let highest = records
            .subscriptions_highest
            .get(&incarnation)
            .copied()
            .unwrap_or(0);
        let live = records
            .subscriptions
            .range((incarnation, 0)..=(incarnation, u64::MAX))
            .count() as u64;
        let judged = subscription_rules::subscribe(
            standing,
            highest,
            records.subscriptions.get(&(incarnation, number)),
            live,
            number,
            named,
            max_subscriptions,
        );
        if let Some(highest) = judged.highest {
            records.subscriptions_highest.insert(incarnation, highest);
        }
        if judged.make {
            records.subscriptions.insert(
                (incarnation, number),
                Subscription {
                    number,
                    machine: named.machine.to_string(),
                    key: named.key.to_string(),
                    value: named.value.to_string(),
                    viewer: named.viewer.to_string(),
                    sealed: named.sealed.to_vec(),
                },
            );
        }
        Ok(judged.answer)
    }

    fn unsubscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        now_ms: u64,
    ) -> Result<bool, Failure> {
        let mut records = self.records();
        if !records.stands_under(member, incarnation, now_ms) {
            return Ok(false);
        }
        let highest = records
            .subscriptions_highest
            .get(&incarnation)
            .copied()
            .unwrap_or(0);
        records
            .subscriptions_highest
            .insert(incarnation, subscription_rules::ended(highest, number));
        Ok(records
            .subscriptions
            .remove(&(incarnation, number))
            .is_some())
    }

    fn subscriptions(
        &self,
        member: &str,
        incarnation: u64,
        now_ms: u64,
    ) -> Result<Vec<Subscription>, Failure> {
        let records = self.records();
        if !records.stands_under(member, incarnation, now_ms) {
            return Ok(Vec::new());
        }
        Ok(records
            .subscriptions
            .range((incarnation, 0)..=(incarnation, u64::MAX))
            .map(|(_, held)| held.clone())
            .collect())
    }

    fn subscribed_after(
        &self,
        after: Option<(u64, u64)>,
        limit: usize,
    ) -> Result<Vec<(u64, Subscription)>, Failure> {
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        Ok(self
            .records()
            .subscriptions
            .range((from, Bound::Unbounded))
            .take(limit)
            .map(|((incarnation, _), held)| (*incarnation, held.clone()))
            .collect())
    }

    fn reseal_subscription(
        &self,
        incarnation: u64,
        number: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        let mut records = self.records();
        let Some(live) = records
            .subscriptions
            .get_mut(&(incarnation, number))
            .filter(|live| live.sealed == held)
        else {
            return Ok(false);
        };
        live.sealed = sealed.to_vec();
        Ok(true)
    }
}

impl ValueStore for MemoryStore {
    fn changelog(&self, key: &str, of: Published<'_>) -> Result<Option<Changelog>, Failure> {
        let records = self.records();
        Ok(records
            .value_logs
            .get(&value_place(&self.session(key), of))
            .map(|held| records.changelog_of(held)))
    }

    /// Under the records' one lock, so every changelog is read at one version of the session.
    fn owed_together(
        &self,
        key: &str,
        asked: &[(Published<'_>, Cursor<'_>)],
        limit: usize,
    ) -> Result<Vec<Option<Owing>>, Failure> {
        let records = self.records();
        let named = self.session(key);
        let version = records.version_of(&named);
        Ok(asked
            .iter()
            .map(|(of, cursor)| {
                let held = records.value_logs.get(&value_place(&named, *of))?;
                Some(
                    match value_rules::reading(&held.generation, held.floor, version, *cursor) {
                        Reading::Changes { from } => {
                            let (rows, removed) = records.changes_of(held.log, from);
                            Owing {
                                owed: Owed::Changes {
                                    generation: held.generation,
                                    version,
                                    from,
                                    rows,
                                    removed,
                                },
                                caught_up: None,
                            }
                        }
                        Reading::Page { first, after } => {
                            let (rows, last) = records.page_of(held.log, after, limit);
                            let caught_up = last.then(|| {
                                let (rows, removed) = records.changes_of(held.log, first);
                                CaughtUp { rows, removed }
                            });
                            Owing {
                                owed: Owed::Page {
                                    generation: held.generation,
                                    version,
                                    first,
                                    after: after.map(<[u8]>::to_vec),
                                    rows,
                                    last,
                                },
                                caught_up,
                            }
                        }
                    },
                )
            })
            .collect())
    }

    /// In the order of the sessions' keys, the values, the viewers and the keys.
    fn value_rows_after(
        &self,
        after: Option<&RowPlace>,
        limit: usize,
    ) -> Result<Vec<RowPlace>, Failure> {
        let records = self.records();
        let from = after.map_or_else(
            || (self.session(""), String::new(), String::new()),
            |after| {
                (
                    self.session(&after.session),
                    after.value.clone(),
                    after.viewer.clone(),
                )
            },
        );
        Ok(records
            .value_logs
            .range(from..)
            .take_while(|(((machine, _), _, _), _)| *machine == self.machine)
            .flat_map(|(((_, key), value, viewer), head)| {
                records
                    .value_rows
                    .range((head.log, Vec::new())..)
                    .take_while(move |((log, _), _)| *log == head.log)
                    .map(move |((_, row), _)| RowPlace {
                        session: key.clone(),
                        value: value.clone(),
                        viewer: viewer.clone(),
                        key: row.clone(),
                    })
            })
            .filter(|place| after.is_none_or(|after| place > after))
            .take(limit)
            .collect())
    }

    fn sealed_value_row(&self, place: &RowPlace) -> Result<Option<SealedRow>, Failure> {
        Ok(self
            .records()
            .row_at(&self.machine, place)
            .map(|row| row.sealed()))
    }

    fn reseal_value_row(
        &self,
        place: &RowPlace,
        held: &SealedRow,
        sealed: &SealedRow,
    ) -> Result<bool, Failure> {
        let mut records = self.records();
        let Some(row) = records
            .row_at(&self.machine, place)
            .filter(|row| row.sealed() == *held)
        else {
            return Ok(false);
        };
        row.sealed_key.clone_from(&sealed.key);
        match &mut row.kept {
            Kept::Row { sealed: kept, .. } => kept.clone_from(&sealed.value),
            Kept::Removed { .. } => {}
        }
        Ok(true)
    }
}
