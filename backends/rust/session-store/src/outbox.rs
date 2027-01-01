// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a server keeps for a client of a durable `https` binding until the client acknowledges
//! it: the client's outbox (ADR 0109, D10; SCE_MESH.md sections 10.11 and 22.3).
//!
//! A transactional outbox: what a session sends a client is appended to the client's outbox by
//! the same store transaction that writes the session's checkpoint ([`SessionStore::write`]), so
//! either both are durable or neither is, and the endpoint holds nothing for what was appended
//! once the write answered. An acknowledgement deletes what it covers
//! ([`SessionStore::acknowledge`]); an entry older than the binding's `retain_ms` is deleted by
//! an expiry ([`SessionStore::expire`]), which writes a [`Note`] for the session that sent it in
//! the same transaction, so that session is told at its next run (SCE_MESH.md section 16.7, row
//! 15) and takes the note by the write that holds what it made of it.
//!
//! An outbox numbers its entries 1, 2, 3 and on, in an incarnation: the text the first append or
//! the first exchange gave it when the store held nothing for the client. Both are kept with the
//! entries, so a restart keeps them (section 22.3: "one that restores its mailboxes keeps
//! theirs").
//!
//! The outbox of an instance of an open machine is of one incarnation of its membership (ADR 0113,
//! D4), and what was sent to an incarnation is never given to the next one (ADR 0116, D1). The
//! session that sends it may not have been told yet that another incarnation stands, so the
//! envelope says which one it was written for ([`Append::under`]), and the store, which holds the
//! membership, judges it as it appends: a fencing token, as the lease's is. An incarnation the
//! session was told of is not yet the one whom an address it kept was given for, so the envelope
//! says that beside it ([`Append::addressed`]; ADR 0116, the amendment of 2026-12-28).
//!
//! [`SessionStore::write`]: crate::SessionStore::write
//! [`SessionStore::acknowledge`]: crate::SessionStore::acknowledge
//! [`SessionStore::expire`]: crate::SessionStore::expire

use std::error::Error;
use std::fmt;

use crate::blob::GrantChange;
use crate::exchanges::KeptIdentity;
use crate::journal::{Journal, Observation, Observed};
use crate::membership::{Addressee, PersonKey, Under};
use crate::queue::{Enqueue, Queued};
use crate::tables::TableWrite;
use crate::values::{Address, Edit, ValueWrite};

/// One envelope a write appends to a client's outbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Append<'a> {
    /// The client whose outbox keeps it: the name its exchanges post under.
    pub client: &'a str,
    /// The incarnation the client's outbox numbers in when the store holds none for the client
    /// yet; an outbox the store holds keeps its own.
    pub incarnation: &'a str,
    /// The session that sent it, which an expiry writes its note for; `None` for an envelope no
    /// session sent (an answer the host made in a session's place).
    pub sender: Option<&'a str>,
    /// The incarnation of the client's membership the envelope was written for, the latest its
    /// session knew the client to stand under (ADR 0116, D1): `None` for a client that is no
    /// instance of an open machine. When the store holds the client under another incarnation, or
    /// holds it no more, the envelope is not appended: it is let go as an expiry lets one go, with
    /// a [`Note`] for the session that sent it, in the same transaction.
    pub under: Option<u64>,
    /// Whom its address named. When that is not who stands behind the member the store holds of the
    /// client, the envelope is let go in the same way, so nothing sent to a person, or to nobody,
    /// is given to another (ADR 0116, the amendment of 2026-12-28).
    pub addressed: Addressee,
    /// The envelope's bytes, as the client receives them.
    pub envelope: &'a [u8],
    /// The addresses of the blobs the envelope names (ADR 0153, D3): the entry it is kept as holds a
    /// grant of each until it is deleted.
    pub blobs: &'a [Address],
}

/// Where an [`Append`] was kept: its client, the incarnation the outbox numbers in, and its
/// number there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appended {
    pub client: String,
    pub incarnation: String,
    pub number: u64,
}

/// An envelope an outbox holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxEntry {
    /// Its number in the outbox's incarnation; the entries of an outbox are consecutive.
    pub number: u64,
    /// When it was appended, in milliseconds since the Unix epoch: what its expiry counts from.
    pub at_ms: u64,
    /// The session that sent it, if one did.
    pub sender: Option<String>,
    pub envelope: Vec<u8>,
}

/// A client's outbox: the incarnation it numbers in, the number its next entry takes, and what it
/// holds, oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outbox {
    pub incarnation: String,
    pub next: u64,
    pub entries: Vec<OutboxEntry>,
}

/// An entry an expiry deleted, with the client whose outbox held it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expired {
    pub client: String,
    pub entry: OutboxEntry,
}

/// What [`SessionStore::expire`](crate::SessionStore::expire) did to one client's outbox.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Expiry {
    /// The entries it deleted, oldest first.
    pub expired: Vec<Expired>,
    /// Whether it removed the outbox itself: it held nothing, and nothing was appended to it or
    /// acknowledged of it since the moment the expiry counts from. The next append or exchange
    /// opens it again in a new incarnation, numbering from 1.
    pub closed: bool,
}

/// What an expiry wrote for the session that sent an entry it deleted: the session is told at its
/// next run, and takes the note by the write that holds what it made of it
/// ([`Write::notes_through`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// A number of the store's counter, above every note written before it.
    pub id: u64,
    /// The client the entry was for.
    pub client: String,
    /// The entry's number in the client's outbox; `0` for an envelope that was never in it, written
    /// for an incarnation of the client that had ended ([`Append::under`]) or addressed to another
    /// than stands there ([`Append::addressed`]). Numbers begin at 1.
    pub number: u64,
    /// When the entry was appended, or, for one that never was, when it was to be.
    pub at_ms: u64,
    /// The envelope that was not delivered.
    pub envelope: Vec<u8>,
}

/// What a write does to the session it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change<'a> {
    /// Keep `state` as the session, with `earliest_due` as the earliest moment it acts on its own
    /// once restored (`None` when it waits for nothing).
    Keep {
        state: &'a [u8],
        earliest_due: Option<u64>,
    },
    /// Remove the session, and every note written for it. What it made of the journal stays.
    Remove,
}

/// One write of a session store: what it does to the session, under which version and fence, and
/// what it appends to outboxes, to the journal and to the queues of store bindings, writes of the
/// changelogs of its values and takes of the session's notes, all in one transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Write<'a> {
    pub change: Change<'a>,
    /// The version the write was made from, `0` for a session the store holds none of.
    pub expected_version: u64,
    /// The fence of the lease held on the session's key.
    pub fence: u64,
    /// The envelopes appended to their clients' outboxes, in the order given.
    pub outbox: &'a [Append<'a>],
    /// The facts the session made since its last write, appended to its stream of the journal in
    /// the order given (ADR 0114; module [`crate::journal`]); `None` for a write that makes none. A
    /// store that keeps no journal refuses a write that gives facts, as
    /// [`NoJournal`](crate::NoJournal).
    pub journal: Option<Journal<'a>>,
    /// The changes of other systems the session's macrostep took from a pull (ADR 0243, D2), each
    /// appended to its observed stream unless the stream holds its identity (D3), in the order
    /// given and before the write's facts. The cursor of each stream pulled is in the state the
    /// write keeps, so the entries and the cursor are durable together or not at all. A store that
    /// keeps no journal refuses a write that gives one, as [`NoJournal`](crate::NoJournal).
    pub observed: &'a [Observed<'a>],
    /// Every note of the session numbered at most this is removed: the notes whose rows the state
    /// written holds as raised. `0` takes none.
    pub notes_through: u64,
    /// The moment the appends are kept at and the facts recorded at, in milliseconds since the Unix
    /// epoch.
    pub now_ms: u64,
    /// The ids of the sessions (`_sessionid`) a removal ends: the root and every child its last
    /// state held. A store that keeps the first results of the key-value feature too (module
    /// [`crate::kv`]) deletes every one kept under their identities in the removal's transaction,
    /// and one that keeps an audit log (module [`crate::audit`]) the identities its appends were
    /// kept under, never a row. One that keeps the requests and the results of invocations (module
    /// [`crate::exchanges`]) deletes theirs, and ends the grants of the blobs they name. A keep takes
    /// none.
    pub sessions: &'a [&'a str],
    /// The positions of the entries of the journal the session has left (ADR 0243, D6): one it
    /// took a later entry of the same journal after, and, for a write that removes the session, the
    /// last it took of each. A store that keeps the requests of outbound exchanges too (module
    /// [`crate::exchanges`]) deletes in the write's transaction every one kept for a call the
    /// write's machine made for such an entry, of this store's journal: no start of one is made
    /// again. A session whose machine makes no such call names none.
    pub left: &'a [u64],
    /// The operations the session is done with (ADR 0150, the amendment of 2026-12-27): each ended,
    /// and the state this write keeps starts it again no more, or the write removes the session. A
    /// store that keeps the requests of outbound exchanges too deletes in the write's transaction
    /// the one kept under each, and an invocation's result with the grants of the blobs the two
    /// name, which end as the write gives the session its own ([`Self::blobs`]). Whoever writes names one only once none of its starts may keep a
    /// request any more ([`crate::Tenure::over`]).
    pub over: &'a [KeptIdentity],
    /// The incarnations the run this write keeps was made under (ADR 0113, D5; module
    /// [`crate::membership`]): the write is refused whole, writing nothing, unless the store holds
    /// each at [`Self::now_ms`]. A run of no open machine's instance names none.
    pub under: &'a [Under<'a>],
    /// What the write does to the changelogs of the values the session publishes (ADR 0152, D2;
    /// module [`crate::values`]), in the order given, each row it changes stamped with the version
    /// this write gives, so a changelog is durable exactly when the state that made it is. A store
    /// that keeps no changelog refuses a write that gives any, as [`NoValues`](crate::NoValues);
    /// a removal gives none, and drops every changelog of the session.
    pub values: &'a [ValueWrite<'a>],
    /// The envelopes the session sends over store bindings (ADR 0182, D2; module
    /// [`crate::queue`]), each appended to the queue from the write's machine to its receiver, in
    /// the order given, its sending session the one this write keeps or removes. A store that keeps
    /// no queue refuses a write that appends to one, as [`NoQueue`](crate::NoQueue).
    pub queue: &'a [Enqueue<'a>],
    /// The persons whose delegations the write ends (ADR 0116, D6; ADR 0238, step 8): each
    /// incarnation the store holds that acts for one of them stands no more from this write on,
    /// as one whose delegation ran out does, so nothing said under it is kept, and
    /// [`MembershipStore::end_expired`](crate::MembershipStore::end_expired) removes it and tells
    /// what a host held for it. The write itself is judged by [`Self::under`] before it ends any.
    /// A store that keeps no members refuses a write that names one, as
    /// [`NoMembership`](crate::NoMembership).
    pub revoked: &'a [PersonKey<'a>],
    /// What the write does to the tables of the session that are kept by their rows (ADR 0249, D3;
    /// module [`crate::tables`]), one for each table that moved: every change since the last write
    /// of the session known to be kept. A removal gives none, and removes every row of the session.
    /// A store that keeps no rows refuses a write that gives any, as
    /// [`NoTables`](crate::NoTables).
    pub tables: &'a [TableWrite<'a>],
    /// The grants of blobs that begin and end with the write (ADR 0153, D3; module [`crate::blob`]),
    /// in the order given: those of the sessions whose state it keeps or ends, of what that state
    /// keeps waiting, and of the clients it sends to. What the write's facts, envelopes and rows
    /// name is not among them, since the store gives what it keeps its grants itself. A blob is
    /// marked as collected when no grant of it is left once the whole write is made. A store that
    /// keeps no blob refuses a write that gives any or names one, as [`NoBlobs`](crate::NoBlobs).
    pub blobs: &'a [GrantChange<'a>],
    /// What the store last said the rows of the session's tables are bound by, at the load or the
    /// write the session's version is of ([`Loaded::bound`](crate::Loaded::bound),
    /// [`Written::bound`]), given back as it was with every write of the session, those that move no
    /// row among them; empty for a session kept whole.
    pub bound: &'a [u8],
}

impl<'a> Write<'a> {
    /// A write that keeps `state` and does nothing else: of a session kept whole, since one whose
    /// tables are kept by rows gives what binds them ([`Self::bound`]).
    pub fn put(
        state: &'a [u8],
        earliest_due: Option<u64>,
        expected_version: u64,
        fence: u64,
    ) -> Self {
        Self {
            change: Change::Keep {
                state,
                earliest_due,
            },
            expected_version,
            fence,
            outbox: &[],
            journal: None,
            observed: &[],
            notes_through: 0,
            now_ms: 0,
            sessions: &[],
            left: &[],
            over: &[],
            under: &[],
            values: &[],
            queue: &[],
            revoked: &[],
            tables: &[],
            blobs: &[],
            bound: &[],
        }
    }

    /// A write that removes the session and does nothing else.
    pub fn delete(expected_version: u64, fence: u64) -> Self {
        Self {
            change: Change::Remove,
            expected_version,
            fence,
            outbox: &[],
            journal: None,
            observed: &[],
            notes_through: 0,
            now_ms: 0,
            sessions: &[],
            left: &[],
            over: &[],
            under: &[],
            values: &[],
            queue: &[],
            revoked: &[],
            tables: &[],
            blobs: &[],
            bound: &[],
        }
    }

    /// Every address of a blob the write names: what it gives a grant of, and what its facts, its
    /// observations, its envelopes and its rows name.
    pub(crate) fn named_blobs(&self) -> impl Iterator<Item = &'a Address> {
        let given = self.blobs.iter().filter_map(|change| match change {
            GrantChange::Give { address, .. } | GrantChange::Lease { address, .. } => {
                Some(*address)
            }
            GrantChange::End { .. } | GrantChange::EndAll { .. } => None,
        });
        let facts = self
            .journal
            .map_or(&[][..], |journal| journal.facts)
            .iter()
            .chain(self.observed.iter().map(|observed| &observed.fact))
            .flat_map(|fact| fact.blobs);
        let rows = self.values.iter().flat_map(|value| match value.edit {
            Edit::Start { rows, .. } | Edit::Change { rows, .. } => rows,
            Edit::Drop => &[],
        });
        given
            .chain(facts)
            .chain(self.outbox.iter().flat_map(|append| append.blobs))
            .chain(self.queue.iter().flat_map(|enqueue| enqueue.blobs))
            .chain(rows.flat_map(|row| row.blobs))
    }

    /// Whether the write keeps the session's state and nothing beside it: no append, no change of a
    /// value, no row of a table, no grant of a blob, no entry left, no operation the session is done
    /// with, no incarnation the store is to judge and no person it ends the delegations of. A write that is
    /// one, of the state the store holds already, would make nothing durable that was not (ADR
    /// 0238, step 8), so its writer may leave it out. The notes it takes are the writer's to know: it names the
    /// last one told, and not whether an earlier write took it.
    pub fn keeps_the_state_alone(&self) -> bool {
        // Every field is named, so that one added is judged here before it can be left out.
        let Write {
            change,
            expected_version: _,
            fence: _,
            outbox,
            journal,
            observed,
            notes_through: _,
            now_ms: _,
            sessions,
            left,
            over,
            under,
            values,
            queue,
            revoked,
            tables,
            blobs,
            bound: _,
        } = self;
        matches!(change, Change::Keep { .. })
            && outbox.is_empty()
            && journal.is_none_or(|journal| journal.facts.is_empty())
            && observed.is_empty()
            && sessions.is_empty()
            && left.is_empty()
            && over.is_empty()
            && under.is_empty()
            && values.is_empty()
            && queue.is_empty()
            && revoked.is_empty()
            && tables.is_empty()
            && blobs.is_empty()
    }
}

/// What a write answered: the session's new version (`0` once removed), where each of its appends
/// to an outbox was kept (`None` for one kept nowhere, since it was written for an incarnation of its
/// client that had ended, [`Append::under`]), where each of its envelopes was queued (ADR 0182, D2) and what each of
/// its observations did (ADR 0243, D2), each in their order; and what the rows of its tables are
/// bound by now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub version: u64,
    pub appended: Vec<Option<Appended>>,
    pub queued: Vec<Queued>,
    pub observed: Vec<Observation>,
    /// What binds the rows of the session's tables once the write is kept, for the next write of
    /// the session ([`Write::bound`]); empty from a store that binds nothing, for a session none of
    /// whose tables has a row, and once the session is removed.
    pub bound: Vec<u8>,
}

/// The refusal of a store that keeps no outbox: it serves no durable `https` binding. The store
/// contract's outbox calls answer it by default; every store of this crate keeps one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoOutbox;

impl fmt::Display for NoOutbox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "the store keeps no outbox, so it serves no binding with `receipt: durable` \
             (SCE_MESH.md section 10.11)",
        )
    }
}

impl Error for NoOutbox {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blob::{Holder, HolderKind};
    use crate::journal::{Fact, FactData};
    use crate::tables::TableChange;
    use crate::values::{Edit, Published};

    /// ADR 0238, step 8: a write its session may leave out says nothing beside the state. Red if a
    /// field is not asked, so that what only that field says is never made durable, and the one it
    /// is owed to is answered as though it were.
    #[test]
    fn a_write_that_says_anything_beside_the_state_is_told_from_one_that_does_not() {
        let alone = Write::put(b"state", Some(7), 3, 1);
        assert!(alone.keeps_the_state_alone());
        let taking = Write {
            notes_through: 4,
            now_ms: 9,
            bound: b"what the store said",
            journal: Some(Journal {
                machine: "rooms",
                facts: &[],
            }),
            ..alone
        };
        assert!(taking.keeps_the_state_alone());

        let fact = Fact {
            schema: "opened",
            revision: 1,
            data: FactData::Bytes(b"{}"),
            valid_ms: None,
            actor: None,
            read: &[],
            blobs: &[],
        };
        let facts = [fact];
        let observed = [Observed {
            name: "directory",
            origin: "a",
            version: b"1",
            fact,
        }];
        let outbox = [Append {
            client: "phone",
            incarnation: "i",
            sender: None,
            under: None,
            addressed: Addressee::Incarnation,
            envelope: b"e",
            blobs: &[],
        }];
        let under = [Under {
            member: "kit",
            incarnation: 1,
        }];
        let values = [ValueWrite {
            of: Published {
                value: "members",
                viewer: "",
            },
            edit: Edit::Start {
                generation: &[1; 16],
                rows: &[],
            },
        }];
        let queue = [Enqueue {
            receiver: "lobby",
            key: "r1",
            envelope: FactData::Bytes(b"e"),
            blobs: &[],
        }];
        let revoked = [PersonKey {
            issuer: "https://login.example",
            subject: "ada",
        }];
        let over = [KeptIdentity::Invocation {
            session: "s".to_string(),
            incarnation: None,
            invoke: "work".to_string(),
            start: 1,
        }];
        let tables = [TableWrite {
            table: "accounts",
            rows: 2,
            change: TableChange::Moved {
                removed: &[],
                put: &[],
            },
        }];
        for (said, write) in [
            ("a removal", Write::delete(3, 1)),
            (
                "an append",
                Write {
                    outbox: &outbox,
                    ..alone
                },
            ),
            (
                "a fact",
                Write {
                    journal: Some(Journal {
                        machine: "rooms",
                        facts: &facts,
                    }),
                    ..alone
                },
            ),
            (
                "an observation",
                Write {
                    observed: &observed,
                    ..alone
                },
            ),
            (
                "a session ended",
                Write {
                    sessions: &["s"],
                    ..alone
                },
            ),
            (
                "an entry left",
                Write {
                    left: &[5],
                    ..alone
                },
            ),
            (
                "an operation the session is done with",
                Write {
                    over: &over,
                    ..alone
                },
            ),
            (
                "a grant of a blob",
                Write {
                    blobs: &[GrantChange::EndAll {
                        holder: Holder {
                            kind: HolderKind::Session,
                            id: "s",
                        },
                    }],
                    ..alone
                },
            ),
            (
                "an incarnation",
                Write {
                    under: &under,
                    ..alone
                },
            ),
            (
                "a value",
                Write {
                    values: &values,
                    ..alone
                },
            ),
            (
                "an envelope queued",
                Write {
                    queue: &queue,
                    ..alone
                },
            ),
            (
                "a person revoked",
                Write {
                    revoked: &revoked,
                    ..alone
                },
            ),
            (
                "a row of a table",
                Write {
                    tables: &tables,
                    ..alone
                },
            ),
        ] {
            assert!(!write.keeps_the_state_alone(), "{said}");
        }
    }
}
