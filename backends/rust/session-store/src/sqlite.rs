// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reference session store: SQLite in WAL mode.

use std::error::Error as _;
use std::ops::Deref;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};

use crate::audit::{
    rules as audit_rules, AuditAppend, AuditCheckpoint, AuditHead, AuditRow, AuditStore, Chain,
    NoCheckpointAt, CHAIN_BYTES,
};
use crate::batch::{Batched, Committed, Decided};
use crate::blob::{
    invocation, journal_entry, rules as blob_rules, session_envelope, CollectedBlob, HolderKind,
};
use crate::credentials::{
    CredentialStore, Digest, PinRow, PinStore, Revoked, TokenRow, TokenStore, DIGEST_BYTES,
};
use crate::exchanges::{
    ExchangeStore, FactIdentity, Keeping, KeepingResult, KeptIdentity, KeptRequest,
    OperationIdentity,
};
use crate::journal::{
    holds_from, recorded, ActorName, AsOf, AsOfCursor, AsOfError, Fact, Journal, JournalEntry,
    JournalPage, JournalStore, Observation, Observed, ObservedStream, PastHorizon, Read,
    SessionsStream, Stream, StreamName,
};
use crate::keys::{KeyRow, KeyState, KeyStore, KeyUse};
use crate::kv::{rules as kv_rules, Identity, KvEntry, KvStore, Put, PutIf};
use crate::membership::judge::{self, JoinJudged, Judged, OfferJudged};
use crate::membership::{
    AddressSecret, Addressee, Admission, Delegation, Ended, Exchange, Join, Joined, Joining,
    Judging, Member, Membership, MembershipStore, Offer, Offered, Person, PersonKey, PersonTag,
    Renewal, Revocation, RevokedMember, Terms,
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
use crate::tables::{self, Loaded, Stage, Staged, TableChange, TableRow, TableRows, TablesRefused};
use crate::values::rules::{self as value_rules, Reading};
use crate::values::{
    Address, CaughtUp, Changelog, Cursor, Edit, Generation, Owed, Owing, Published, Removed, Row,
    RowPlace, SealedRow, ValueRow, ValueStore, ValueWrite, ValuesRefused,
};
use crate::{
    moment, AcquireError, Conflict, Due, Failure, FailureKind, HeldLease, Lease, LeaseError,
    SessionStore, Stored, WriteError,
};

mod blobs;
mod processes;
mod turns;

#[cfg(test)]
mod tests;

use blobs::LAYOUT_30;
use processes::{reading_only, SharedFile, WriteTransaction};
use turns::{Asks, Turn, Turns};

/// The layout this store writes, kept in the database's `user_version`; a database of a layout a
/// later build wrote is refused rather than read as this one, and one of an earlier layout is
/// brought to this one when it is opened, in one transaction.
const LAYOUT_VERSION: i64 = 31;

/// The tables of layout 1. A session's state, version and earliest due are one row, so
/// that the index of dues, which SQLite keeps in the transaction that writes the row, cannot
/// disagree with the states. A lease is a row of its own, outliving a deleted session; the numbers
/// handed out come from the one row of `numbers`, so that a version or a fence is never given
/// twice, even for a key whose session or lease was removed and made again.
const LAYOUT_1: &str = "
    CREATE TABLE sessions (
        session TEXT PRIMARY KEY NOT NULL,
        state BLOB NOT NULL,
        version INTEGER NOT NULL,
        earliest_due INTEGER
    );
    CREATE INDEX sessions_by_due ON sessions (earliest_due, session)
        WHERE earliest_due IS NOT NULL;
    CREATE TABLE leases (
        session TEXT PRIMARY KEY NOT NULL,
        owner TEXT NOT NULL,
        fence INTEGER NOT NULL,
        expires_ms INTEGER NOT NULL
    );
    CREATE TABLE numbers (
        id INTEGER PRIMARY KEY CHECK (id = 0),
        issued INTEGER NOT NULL
    );
    INSERT INTO numbers (id, issued) VALUES (0, 0);
";

/// What layout 2 adds to layout 1: the keys of [`KeyStore`] (ADR 0109, D7), each row its material
/// wrapped under a key-encryption key the file never holds; which key each generation made, so a
/// generation repeated under its identity answers its first key; and the one wrapped naming key
/// a derived key's id is computed under.
const LAYOUT_2: &str = "
    CREATE TABLE keys (
        id TEXT PRIMARY KEY NOT NULL,
        key_use TEXT NOT NULL,
        algorithm TEXT NOT NULL,
        wrapped BLOB NOT NULL,
        label TEXT NOT NULL,
        created_ms INTEGER NOT NULL,
        state TEXT NOT NULL
    );
    CREATE TABLE key_generations (
        generation TEXT PRIMARY KEY NOT NULL,
        key TEXT NOT NULL REFERENCES keys (id)
    );
    CREATE TABLE key_naming (
        id INTEGER PRIMARY KEY CHECK (id = 0),
        wrapped BLOB NOT NULL
    );
";

/// What layout 3 adds to layout 2: the credentials of [`CredentialStore`] (ADR 0109, D3), each the
/// SHA-256 of its secret and never the secret. A pin is a name to the digest of its installation
/// secret; a token is found by the digest of its text, and the tokens of a name by the index on
/// it, which revocation reads.
const LAYOUT_3: &str = "
    CREATE TABLE credential_pins (
        name TEXT PRIMARY KEY NOT NULL,
        digest BLOB NOT NULL
    );
    CREATE TABLE credential_tokens (
        digest BLOB PRIMARY KEY NOT NULL,
        name TEXT NOT NULL,
        issued_ms INTEGER NOT NULL,
        expires_ms INTEGER NOT NULL,
        revoked INTEGER NOT NULL
    );
    CREATE INDEX credential_tokens_by_name ON credential_tokens (name);
";

/// What layout 4 adds to layout 3: beside each token, the bytes a store that wraps this one keeps
/// the token's sealed record in (ADR 0109, D8; [`TokenRow::sealed`]), empty for a token its issuer
/// wrote. A pin's `digest` column already holds any bytes: the digest, or its sealing.
const LAYOUT_4: &str = "
    ALTER TABLE credential_tokens ADD COLUMN sealed BLOB NOT NULL DEFAULT x'';
";

/// What layout 5 adds to layout 4: the outboxes of the clients of a durable `https` binding (ADR
/// 0109, D10). A head per client keeps the incarnation its outbox numbers in and the number its
/// next entry takes, so both outlive the process; an entry is found by its client and number,
/// and an expiry's note by the session it is for. A note's id is a number of the store's counter.
const LAYOUT_5: &str = "
    CREATE TABLE outbox_heads (
        client TEXT PRIMARY KEY NOT NULL,
        incarnation TEXT NOT NULL,
        next INTEGER NOT NULL,
        touched_ms INTEGER NOT NULL
    );
    CREATE TABLE outbox_entries (
        client TEXT NOT NULL,
        number INTEGER NOT NULL,
        at_ms INTEGER NOT NULL,
        sender TEXT,
        envelope BLOB NOT NULL,
        PRIMARY KEY (client, number)
    );
    CREATE TABLE outbox_notes (
        id INTEGER PRIMARY KEY NOT NULL,
        session TEXT NOT NULL,
        client TEXT NOT NULL,
        number INTEGER NOT NULL,
        at_ms INTEGER NOT NULL,
        envelope BLOB NOT NULL
    );
    CREATE INDEX outbox_notes_by_session ON outbox_notes (session, id);
";

/// What layout 6 adds to layout 5: the values of the key-value feature (ADR 0109, D13), each at
/// the version a number of the feature's own counter gave it, so that its versions do not share
/// the sessions' counter; and the first result of each put-if by the identity of its invocation,
/// written in the transaction that judged it, which a removal of a session deletes by its session.
const LAYOUT_6: &str = "
    CREATE TABLE kv_values (
        key TEXT PRIMARY KEY NOT NULL,
        value BLOB NOT NULL,
        version INTEGER NOT NULL
    );
    CREATE TABLE kv_numbers (
        id INTEGER PRIMARY KEY CHECK (id = 0),
        issued INTEGER NOT NULL
    );
    INSERT INTO kv_numbers (id, issued) VALUES (0, 0);
    CREATE TABLE kv_first_results (
        session TEXT NOT NULL,
        invoke TEXT NOT NULL,
        start INTEGER NOT NULL,
        outcome TEXT NOT NULL,
        version INTEGER NOT NULL,
        PRIMARY KEY (session, invoke, start)
    );
";

/// What layout 7 adds to layout 6: the audit log (ADR 0109, D14). A stream's head outlives the
/// rows retention deletes, so the next row is numbered and chained on; a row and a checkpoint are
/// found by their stream and sequence; and the identity an append was made under names the
/// sequence it was appended at, which a removal of its session deletes.
const LAYOUT_7: &str = "
    CREATE TABLE audit_heads (
        stream TEXT PRIMARY KEY NOT NULL,
        sequence INTEGER NOT NULL,
        chain BLOB NOT NULL
    );
    CREATE TABLE audit_rows (
        stream TEXT NOT NULL,
        sequence INTEGER NOT NULL,
        at_ms INTEGER NOT NULL,
        entry BLOB NOT NULL,
        chain BLOB NOT NULL,
        PRIMARY KEY (stream, sequence)
    );
    CREATE TABLE audit_checkpoints (
        stream TEXT NOT NULL,
        sequence INTEGER NOT NULL,
        chain BLOB NOT NULL,
        signature BLOB NOT NULL,
        PRIMARY KEY (stream, sequence)
    );
    CREATE TABLE audit_identities (
        session TEXT NOT NULL,
        invoke TEXT NOT NULL,
        start INTEGER NOT NULL,
        sequence INTEGER NOT NULL,
        PRIMARY KEY (session, invoke, start)
    );
";

/// What layout 8 adds to layout 7: the journal (ADR 0114). The one row of its head is the last
/// position given and the last moment recorded, which the write that gives the next moves, so a
/// position is never given twice and a moment never goes back, after a restart either. An entry
/// is of a session's stream (the machine and the key) or of an observed stream's (its name, with
/// the id the other system gave), never of both; `holds_ms` is its valid time, or its recorded
/// moment where it has none, which an answer as of a moment is ordered by. Every index ends with
/// the position, which is the table's row id.
const LAYOUT_8: &str = "
    CREATE TABLE journal_head (
        id INTEGER PRIMARY KEY CHECK (id = 0),
        issued INTEGER NOT NULL,
        recorded_ms INTEGER NOT NULL
    );
    INSERT INTO journal_head (id, issued, recorded_ms) VALUES (0, 0, 0);
    CREATE TABLE journal_entries (
        position INTEGER PRIMARY KEY NOT NULL,
        recorded_ms INTEGER NOT NULL,
        name TEXT NOT NULL,
        key TEXT,
        origin TEXT,
        schema TEXT NOT NULL,
        revision INTEGER NOT NULL,
        valid_ms INTEGER,
        holds_ms INTEGER NOT NULL,
        data BLOB NOT NULL,
        CHECK ((key IS NULL) <> (origin IS NULL))
    );
    CREATE INDEX journal_by_stream ON journal_entries (name, key);
    CREATE INDEX journal_by_valid ON journal_entries (name, key, holds_ms);
    CREATE INDEX journal_by_moment ON journal_entries (recorded_ms);
    CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin)
        WHERE origin IS NOT NULL;
";

/// What layout 9 adds to layout 8: the members of open machines (ADR 0113, D4 and D5). A member is
/// one row by its name, its incarnation a number of the store's counter, so no two rows share one;
/// an offer that waits is a row of its own beside it, which its confirmation deletes. Both are
/// found by when they run out, which a sweep of what ended reads.
const LAYOUT_9: &str = "
    CREATE TABLE members (
        member TEXT PRIMARY KEY NOT NULL,
        incarnation INTEGER NOT NULL,
        mark INTEGER NOT NULL,
        expires_ms INTEGER NOT NULL,
        kept INTEGER NOT NULL,
        lease_ms INTEGER NOT NULL
    );
    CREATE UNIQUE INDEX members_by_incarnation ON members (incarnation);
    CREATE INDEX members_by_expiry ON members (expires_ms, member);
    CREATE TABLE member_offers (
        member TEXT PRIMARY KEY NOT NULL,
        incarnation INTEGER NOT NULL,
        nonce TEXT NOT NULL,
        expires_ms INTEGER NOT NULL
    );
    CREATE INDEX member_offers_by_expiry ON member_offers (expires_ms, member);
";

/// What layout 10 adds to layout 9: the person a member's incarnation acts for (ADR 0116, D1 and
/// D6), in the member's row, empty for one that acts for nobody: the person's issuer and subject,
/// by which a revocation finds every incarnation that acts for them, the moment and method of the
/// proof, the delegation's `until`, and the bytes a store that wraps this one seals the person in.
/// A member ends at its lease or at its `until`, whichever comes first: that moment is kept as
/// `ends_ms`, by which the members that stand are counted and those that ran out are swept, so
/// the sweep stays one range of an index. A member of layout 9 acts for nobody and ends at its
/// lease.
const LAYOUT_10: &str = "
    ALTER TABLE members ADD COLUMN person_issuer TEXT;
    ALTER TABLE members ADD COLUMN person_subject TEXT;
    ALTER TABLE members ADD COLUMN proved_ms INTEGER;
    ALTER TABLE members ADD COLUMN method TEXT;
    ALTER TABLE members ADD COLUMN until_ms INTEGER;
    ALTER TABLE members ADD COLUMN person_sealed BLOB;
    ALTER TABLE members ADD COLUMN ends_ms INTEGER NOT NULL DEFAULT 0;
    UPDATE members SET ends_ms = expires_ms;
    DROP INDEX members_by_expiry;
    CREATE INDEX members_by_end ON members (ends_ms, member);
    CREATE INDEX members_by_person ON members (person_issuer, person_subject);
";

/// What layout 11 adds to layout 10: whether an offer waits for a proof of a person (ADR 0116,
/// D2), `1` when it does. An offer of layout 10 waits for an exchange.
const LAYOUT_11: &str = "
    ALTER TABLE member_offers ADD COLUMN proof INTEGER NOT NULL DEFAULT 0;
";

/// What layout 12 changes of layout 11: a session is its machine and its key (ADR 0114, D2), so the
/// rows of a session, its lease and the notes an expiry wrote for it are each found by both, and an
/// outbox entry keeps the machine of the session that sent it, which its note is written for. The
/// rows a file of an earlier layout holds are the machine the empty name stands for, the one
/// machine of a store that kept one. Beside them, how far each reader of the journal has taken
/// in every entry it reads (D4), which only rises.
const LAYOUT_12: &str = "
    CREATE TABLE sessions_of_machines (
        machine TEXT NOT NULL,
        session TEXT NOT NULL,
        state BLOB NOT NULL,
        version INTEGER NOT NULL,
        earliest_due INTEGER,
        PRIMARY KEY (machine, session)
    );
    INSERT INTO sessions_of_machines (machine, session, state, version, earliest_due)
        SELECT '', session, state, version, earliest_due FROM sessions;
    DROP TABLE sessions;
    ALTER TABLE sessions_of_machines RENAME TO sessions;
    CREATE INDEX sessions_by_due ON sessions (machine, earliest_due, session)
        WHERE earliest_due IS NOT NULL;
    CREATE TABLE leases_of_machines (
        machine TEXT NOT NULL,
        session TEXT NOT NULL,
        owner TEXT NOT NULL,
        fence INTEGER NOT NULL,
        expires_ms INTEGER NOT NULL,
        PRIMARY KEY (machine, session)
    );
    INSERT INTO leases_of_machines (machine, session, owner, fence, expires_ms)
        SELECT '', session, owner, fence, expires_ms FROM leases;
    DROP TABLE leases;
    ALTER TABLE leases_of_machines RENAME TO leases;
    ALTER TABLE outbox_notes ADD COLUMN machine TEXT NOT NULL DEFAULT '';
    DROP INDEX outbox_notes_by_session;
    CREATE INDEX outbox_notes_by_session ON outbox_notes (machine, session, id);
    ALTER TABLE outbox_entries ADD COLUMN machine TEXT NOT NULL DEFAULT '';
    CREATE TABLE journal_readers (
        reader TEXT PRIMARY KEY NOT NULL,
        position INTEGER NOT NULL
    );
";

/// What layout 13 adds to layout 12: who each fact of the journal was said for (ADR 0116, D7), the
/// instance and the person of the delegation the run that said it was made under, all five
/// columns or none. An entry of layout 12 was said for nobody, as every observed one is.
const LAYOUT_13: &str = "
    ALTER TABLE journal_entries ADD COLUMN actor_instance TEXT;
    ALTER TABLE journal_entries ADD COLUMN actor_issuer TEXT;
    ALTER TABLE journal_entries ADD COLUMN actor_subject TEXT;
    ALTER TABLE journal_entries ADD COLUMN actor_proved_ms INTEGER;
    ALTER TABLE journal_entries ADD COLUMN actor_method TEXT;
";

/// What layout 14 adds to layout 13: what each fact of the journal was decided having read (ADR
/// 0116, D5), a row for each journal its session follows, numbered `n` from 0 in the order the
/// write gave them, with the position of the last entry of it the session had taken in. An entry
/// of layout 13 names none, as every observed one does.
const LAYOUT_14: &str = "
    CREATE TABLE journal_reads (
        position INTEGER NOT NULL,
        n INTEGER NOT NULL,
        journal TEXT NOT NULL,
        through INTEGER NOT NULL,
        PRIMARY KEY (position, n)
    ) WITHOUT ROWID;
";

/// What layout 15 adds to layout 14: the changelogs of published values (ADR 0152, D2). A
/// changelog's head is a row by its session (the machine and the key), its value and its viewer,
/// numbered by its row id; a key of it is a row of `value_rows`, its bytes or, for a removal's
/// marker, none and the moment of the removal, found by its key and by its version, so what a
/// cursor is owed is read in the order of the versions above it. `value_blobs` was for the blobs a
/// row names, before any was kept; layout 30 keeps them as grants and ends it.
const LAYOUT_15: &str = "
    CREATE TABLE value_logs (
        log INTEGER PRIMARY KEY NOT NULL,
        machine TEXT NOT NULL,
        session TEXT NOT NULL,
        value TEXT NOT NULL,
        viewer TEXT NOT NULL,
        generation BLOB NOT NULL,
        floor INTEGER NOT NULL,
        changed INTEGER NOT NULL,
        dropped_early INTEGER NOT NULL
    );
    CREATE UNIQUE INDEX value_logs_by_value ON value_logs (machine, session, value, viewer);
    CREATE TABLE value_rows (
        log INTEGER NOT NULL,
        key BLOB NOT NULL,
        version INTEGER NOT NULL,
        bytes BLOB,
        removed_ms INTEGER,
        PRIMARY KEY (log, key),
        CHECK ((bytes IS NULL) = (removed_ms IS NOT NULL))
    ) WITHOUT ROWID;
    CREATE INDEX value_rows_by_version ON value_rows (log, version, key);
    CREATE TABLE value_blobs (
        log INTEGER NOT NULL,
        key BLOB NOT NULL,
        n INTEGER NOT NULL,
        address BLOB NOT NULL,
        PRIMARY KEY (log, key, n)
    ) WITHOUT ROWID;
    CREATE INDEX value_blobs_by_address ON value_blobs (address, log, key);
";

/// What layout 16 adds to layout 15: the queues of store bindings (ADR 0182, D1 to D3, D6) and the
/// store's identity (D1). A queue's head is a row by its sending and its receiving machine, with the
/// last position it gave, which the write that gives the next moves, so a position is never given
/// twice, after a restart or a deletion either, and its mark, which only rises; a row of it is found
/// by the queue and its position, with the sending key and the receiving key its sender's process
/// wrote. The identity is drawn once, by the transaction that makes the layout, from SQLite's own
/// random source, and no write moves it.
const LAYOUT_16: &str = "
    CREATE TABLE store_identity (
        id INTEGER PRIMARY KEY CHECK (id = 0),
        identity TEXT NOT NULL
    );
    INSERT INTO store_identity (id, identity) VALUES (0, lower(hex(randomblob(16))));
    CREATE TABLE queue_heads (
        sender TEXT NOT NULL,
        receiver TEXT NOT NULL,
        issued INTEGER NOT NULL,
        mark INTEGER NOT NULL,
        PRIMARY KEY (sender, receiver)
    ) WITHOUT ROWID;
    CREATE TABLE queue_rows (
        sender TEXT NOT NULL,
        receiver TEXT NOT NULL,
        position INTEGER NOT NULL,
        sending_key TEXT NOT NULL,
        key TEXT NOT NULL,
        at_ms INTEGER NOT NULL,
        envelope BLOB NOT NULL,
        PRIMARY KEY (sender, receiver, position)
    ) WITHOUT ROWID;
";

/// What layout 17 adds to layout 16: the subscriptions of members (ADR 0152, D3). A live
/// subscription is a row by its incarnation and its number, naming the machine, the key of the
/// session, the value and the viewer; the highest number each incarnation made is a row of its
/// own, which outlives the subscriptions it counts. Both are deleted where the incarnation ends.
const LAYOUT_17: &str = "
    CREATE TABLE subscriptions (
        incarnation INTEGER NOT NULL,
        number INTEGER NOT NULL,
        machine TEXT NOT NULL,
        session TEXT NOT NULL,
        value TEXT NOT NULL,
        viewer TEXT NOT NULL,
        PRIMARY KEY (incarnation, number)
    ) WITHOUT ROWID;
    CREATE TABLE subscription_heads (
        incarnation INTEGER PRIMARY KEY NOT NULL,
        highest INTEGER NOT NULL
    );
";

/// What layout 18 changes in layout 17: the version of an observed change (ADR 0243, D3). An entry
/// keeps the version the source stated, empty where it stated none, and an observed entry is one
/// per stream, origin id and version; an entry of an earlier layout has the empty version, so what
/// it held is one per stream and origin id as before.
const LAYOUT_18: &str = "
    ALTER TABLE journal_entries ADD COLUMN version BLOB NOT NULL DEFAULT X'';
    DROP INDEX journal_by_origin;
    CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin, version)
        WHERE origin IS NOT NULL;
";

/// What layout 19 changes in layout 18: the identity of an invocation, under which a put-if's
/// first result and an append's sequence are kept, gains the incarnation of its session's root (ADR
/// 0150, D6), as the bytes [`Identity::kept_incarnation`] gives, and is the key of both tables. A
/// row a build of an earlier layout kept is of an identity with no incarnation, no bytes, which is
/// the identity a session restored from a saved state of that build still starts under.
const LAYOUT_19: &str = "
    CREATE TABLE kv_first_results_19 (
        session TEXT NOT NULL,
        incarnation BLOB NOT NULL,
        invoke TEXT NOT NULL,
        start INTEGER NOT NULL,
        outcome TEXT NOT NULL,
        version INTEGER NOT NULL,
        PRIMARY KEY (session, incarnation, invoke, start)
    );
    INSERT INTO kv_first_results_19 (session, incarnation, invoke, start, outcome, version)
        SELECT session, x'', invoke, start, outcome, version FROM kv_first_results;
    DROP TABLE kv_first_results;
    ALTER TABLE kv_first_results_19 RENAME TO kv_first_results;
    CREATE TABLE audit_identities_19 (
        session TEXT NOT NULL,
        incarnation BLOB NOT NULL,
        invoke TEXT NOT NULL,
        start INTEGER NOT NULL,
        sequence INTEGER NOT NULL,
        PRIMARY KEY (session, incarnation, invoke, start)
    );
    INSERT INTO audit_identities_19 (session, incarnation, invoke, start, sequence)
        SELECT session, x'', invoke, start, sequence FROM audit_identities;
    DROP TABLE audit_identities;
    ALTER TABLE audit_identities_19 RENAME TO audit_identities;
";

/// What layout 20 adds to layout 19: the request each outbound exchange kept before its first
/// attempt was sent (ADR 0150, D6; module [`crate::exchanges`]), by the identity of its invocation,
/// with the time of the host's clock it was kept at, which a removal of its session deletes.
const LAYOUT_20: &str = "
    CREATE TABLE exchange_requests (
        session TEXT NOT NULL,
        incarnation BLOB NOT NULL,
        invoke TEXT NOT NULL,
        start INTEGER NOT NULL,
        request BLOB NOT NULL,
        kept_ms INTEGER NOT NULL,
        PRIMARY KEY (session, incarnation, invoke, start)
    ) WITHOUT ROWID;
";

/// What layout 21 adds to layout 20: the credentials outbound exchanges present (ADR 0150, D5;
/// module [`crate::outbound_credentials`]), by name: their secrets as the host writes them, when
/// the access token they hold expires, until when a refresh of them is claimed, and the generation
/// a conditional write is made over.
const LAYOUT_21: &str = "
    CREATE TABLE outbound_credentials (
        name TEXT NOT NULL PRIMARY KEY,
        secrets BLOB NOT NULL,
        expires_ms INTEGER NOT NULL,
        claimed_until_ms INTEGER NOT NULL,
        generation INTEGER NOT NULL
    ) WITHOUT ROWID;
";

/// What layout 22 adds to layout 21: the request each call a follower made for the entry of a
/// journal kept before its first attempt was sent (ADR 0243, D6; module [`crate::exchanges`]), by
/// the entry (the store's identity and the position), the follower's machine, the seam and the
/// operation, with the time of the host's clock it was kept at, which the write that leaves the
/// entry deletes.
const LAYOUT_22: &str = "
    CREATE TABLE fact_requests (
        store TEXT NOT NULL,
        position INTEGER NOT NULL,
        machine TEXT NOT NULL,
        seam TEXT NOT NULL,
        operation TEXT NOT NULL,
        request BLOB NOT NULL,
        kept_ms INTEGER NOT NULL,
        PRIMARY KEY (store, position, machine, seam, operation)
    ) WITHOUT ROWID;
";

/// What layout 23 adds to layout 22: the credential a member's name is held by while the member or
/// the offer stands (ADR 0113, D4, amended 2026-12-27), in the row of each, empty where none was
/// brought. A member and an offer of layout 22 hold their names by none until an exchange of theirs
/// brings one.
const LAYOUT_23: &str = "
    ALTER TABLE members ADD COLUMN credential TEXT;
    ALTER TABLE member_offers ADD COLUMN credential TEXT;
";

/// What layout 24 adds to layout 23: the rows of the tables of sessions that are kept by their
/// rows (ADR 0249, D3; module [`crate::tables`]). A table is a row by its session (the machine and
/// the key) and its name, numbered by its row id, which is never given twice; a row of it is found
/// by that number and the entry's key, and holds the entry's place and its value. `standing` says
/// whether the session finds the table by the number (0), stages rows under it (1), or nobody has
/// it any more and its rows are deleted (2); `fence` is that of the lease the number was given
/// under (ADR 0249, D10; [`Standing`]). A session of layout 23 is kept whole and has none, and is
/// not written here: it changes its form at its own next write.
const LAYOUT_24: &str = "
    CREATE TABLE session_tables (
        number INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
        machine TEXT NOT NULL,
        session TEXT NOT NULL,
        name TEXT NOT NULL,
        standing INTEGER NOT NULL,
        fence INTEGER NOT NULL
    );
    CREATE UNIQUE INDEX session_tables_by_name ON session_tables (machine, session, name)
        WHERE standing = 0;
    CREATE INDEX session_tables_unnamed ON session_tables (standing, number)
        WHERE standing > 0;
    CREATE TABLE session_rows (
        number INTEGER NOT NULL,
        key BLOB NOT NULL,
        place INTEGER NOT NULL,
        value BLOB NOT NULL,
        PRIMARY KEY (number, key)
    );
";

/// What layout 25 adds to layout 24: what a store that wraps this one and seals what it keeps (ADR
/// 0109, D8) gives beside a key of a changelog ([`Row::sealed_key`]), beside its value
/// ([`Row::sealed`]) and beside the names of a subscription ([`Named::sealed`]), each empty for what
/// was given in the clear and for a row of an earlier layout.
const LAYOUT_25: &str = "
    ALTER TABLE value_rows ADD COLUMN sealed_key BLOB NOT NULL DEFAULT x'';
    ALTER TABLE value_rows ADD COLUMN sealed BLOB NOT NULL DEFAULT x'';
    ALTER TABLE subscriptions ADD COLUMN sealed BLOB NOT NULL DEFAULT x'';
";

/// What layout 26 adds to layout 25: how many proofs of a person were judged for an offer (ADR
/// 0116, the amendment of 2026-12-27). None is counted for an offer of layout 25.
const LAYOUT_26: &str = "
    ALTER TABLE member_offers ADD COLUMN judged INTEGER NOT NULL DEFAULT 0;
";

/// What layout 27 adds to layout 26: the values of the deployment the store holds its servers to
/// (module [`crate::settled`]; ADR 0116, the amendment of 2026-12-27), each under its name, and the
/// machines each was settled for.
const LAYOUT_27: &str = "
    CREATE TABLE settled_values (
        name TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    ) WITHOUT ROWID;
    CREATE TABLE settled_machines (
        name TEXT NOT NULL,
        machine TEXT NOT NULL,
        PRIMARY KEY (name, machine)
    ) WITHOUT ROWID;
";

/// What layout 28 adds to layout 27: when an offer was made, and whether its join announced a proof
/// of a new authentication (docs/adr/0117, point 9 of the amendment of 2026-12-27). An offer of
/// layout 27 has the latest moment there is, so that its proof is held to its age alone.
const LAYOUT_28: &str = "
    ALTER TABLE member_offers ADD COLUMN offered_ms INTEGER NOT NULL DEFAULT 9223372036854775807;
    ALTER TABLE member_offers ADD COLUMN fresh INTEGER NOT NULL DEFAULT 0;
";

/// What layout 29 adds to layout 28: how an address names the person of a member, and the one secret
/// such names are made under (docs/adr/0116, the amendment of 2026-12-28). No address names the
/// person of a delegation of layout 28, and the first secret kept ends it with every other member.
const LAYOUT_29: &str = "
    ALTER TABLE members ADD COLUMN person_tag BLOB;
    CREATE TABLE address_secret (
        id INTEGER PRIMARY KEY CHECK (id = 0),
        secret BLOB NOT NULL
    );
";

/// What layout 31 adds to layout 30: the result each invocation that made a blob kept (ADR 0153,
/// "What ADR 0150 must change"), by the identity of the invocation, as layout 20 keeps its request.
/// What it names it holds by the grants of its invocation, in `blob_grants`.
const LAYOUT_31: &str = "
    CREATE TABLE invocation_results (
        session TEXT NOT NULL,
        incarnation BLOB NOT NULL,
        invoke TEXT NOT NULL,
        start INTEGER NOT NULL,
        result BLOB NOT NULL,
        PRIMARY KEY (session, incarnation, invoke, start)
    ) WITHOUT ROWID;
";

/// A session store in one SQLite database file.
///
/// The database is in WAL mode, so that reads go on while a write is made, with
/// `synchronous=FULL`, so that the log is synced to the disk before a commit returns: a put that
/// returned survives a power loss, which is what lets the host core release a reply only once the
/// checkpoint that produced it is written (ADR 0107, D5).
///
/// A handle is one connection that writes, and one that only reads, so that no read waits for a write,
/// of this process or of another (docs/adr/0248, D1). A write answers after its commit, and
/// a read begun after that sees it. A read is one transaction however many statements it makes, so
/// what it answers is of one commit; what a write reads to decide by, it reads in its own. Several
/// handles may be open on one file, in one process or in several, which is how two server processes
/// share a store; SQLite's locks keep their transactions apart, and the leases' fences keep their
/// sessions apart.
///
/// A handle keeps the sessions of one machine ([`SessionStore::machine`]): the one
/// [`Self::open`] gives is of the machine the empty name stands for, and [`Self::of_machine`]
/// gives one of another machine on the same connections, so the machines of a deployment keep
/// their sessions in one file and an equal key of two of them names two sessions (ADR 0114, D2).
/// Every write is an
/// `IMMEDIATE` transaction: it takes the database's write lock before it reads the lease and the
/// version it checks, so that what it read is still what is there when it writes. A deferred
/// transaction would read first and, when another connection committed in between, fail at its
/// first write in a way the busy timeout cannot wait out.
///
/// The writes of a process take turns at the connection that writes (docs/adr/0248, D2). A call
/// waits for its turn and for the database's lock as one, no longer than the bound the store was
/// opened with, and says that it failed then. A renewal of leases takes the next turn, ahead of the
/// writes that wait.
///
/// The processes that write one file take turns at it as well (docs/adr/0248, D7), by a lock on an
/// empty file beside it, `<file>-turns`: a process that writes on and on, as one under load does,
/// does not pass another that waits.
///
/// The log is written back into the database by a write that finds it a thousand pages long, before
/// its own transaction and while it holds the write lock (docs/adr/0248, D8), by a third connection of
/// the handle. No connection does so by itself. SQLite before 3.51.3 may lose a commit where one
/// process writes the log back as another starts it again, and nobody starts it without that lock.
pub struct SqliteStore {
    /// The connection every read goes through and no write: SQLite refuses it one.
    reading: Arc<Mutex<Connection>>,
    writer: Arc<Writer>,
    /// The machine whose sessions this handle keeps.
    machine: String,
}

impl SqliteStore {
    /// How long a write waits before it fails, for the writes of its own process before it and for
    /// another connection's to end, unless the store was opened with another bound. What a write
    /// may wait of it for the turn of its process among those of the file is half of what is left
    /// when its own turn in the process came: it then asks for the database without one, so that a
    /// process that was stopped while it had the turn fails no write of another (docs/adr/0248, D7).
    pub const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

    /// Open the store in the file at `path`, making it if it does not exist, with
    /// [`Self::BUSY_TIMEOUT`].
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Failure> {
        Self::open_with_busy_timeout(path, Self::BUSY_TIMEOUT)
    }

    /// Open the store in the file at `path`, making it if it does not exist; a write waits
    /// `busy_timeout` at most before it fails, for the writes of its own process before it and for
    /// another connection's that holds the database locked, as [`Self::BUSY_TIMEOUT`] says.
    ///
    /// Refused when the database is in memory, when the file its processes take turns by,
    /// `<path>-turns`, cannot be made or locked, when the database cannot be put in WAL mode (a file
    /// system without the shared memory WAL needs), when it holds a layout this build does not know,
    /// and when it holds tables this store did not make.
    pub fn open_with_busy_timeout(
        path: impl AsRef<Path>,
        busy_timeout: Duration,
    ) -> Result<Self, Failure> {
        let path = path.as_ref();
        let mut file = SharedFile::of(Connection::open(path)?, path)?;
        // Before the journal mode is changed, so that a file this store refuses is left as it was
        // found.
        lay_out(&mut file, busy_timeout)?;
        let connection = &file.database;
        // The change of journal mode is no transaction, so it waits as SQLite does for another
        // connection that writes.
        connection.busy_timeout(busy_timeout)?;
        let journal: String =
            connection.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))?;
        if !journal.eq_ignore_ascii_case("wal") {
            return Err(Failure::new(format!(
                "the database could not be put in WAL mode; it is in '{journal}' mode"
            )));
        }
        connection.pragma_update(None, "synchronous", "FULL")?;
        // FULL is 2. A build of SQLite that took the setting differently would make every put
        // a promise it does not keep, so the store does not open.
        let synchronous: i64 =
            connection.pragma_query_value(None, "synchronous", |row| row.get(0))?;
        if synchronous != 2 {
            return Err(Failure::new(format!(
                "the database did not take synchronous=FULL; it is at {synchronous}"
            )));
        }
        // Opened once the file is in WAL mode, where a read sees the last commit made before it and
        // waits for no write. It has the bound too: SQLite answers a reader that the database is
        // busy while a log is recovered, or while the last other connection closes.
        let reading = reading_only(path)?;
        reading.busy_timeout(busy_timeout)?;
        Ok(Self {
            reading: Arc::new(Mutex::new(reading)),
            writer: Arc::new(Writer {
                turns: Turns::default(),
                file: Mutex::new(file),
                bound: busy_timeout,
            }),
            machine: String::new(),
        })
    }

    /// A handle on the same connections that keeps the sessions of `machine` (ADR 0114, D2): every
    /// call that names a key names the session of `machine` and that key, and what the handles
    /// share (the journal, the outboxes, the counter that numbers versions and fences) is one.
    pub fn of_machine(&self, machine: &str) -> Self {
        Self {
            reading: Arc::clone(&self.reading),
            writer: Arc::clone(&self.writer),
            machine: machine.to_string(),
        }
    }

    /// The connection that writes, for one write, at its turn.
    fn writing(&self) -> Result<Writing<'_>, Failure> {
        self.writer.take(Asks::Write)
    }

    /// Put one piece of a table that is staged, in a transaction of its own.
    fn stage_piece(&self, key: &str, stage: &Stage<'_>) -> Result<Staged, WriteError> {
        let mut writing = self.writing()?;
        let left = writing.turn.left();
        let mut unsynced = writing.file.unsynced()?;
        let transaction = unsynced.begin(left)?;
        let number = stage_in(&transaction, &self.machine, key, stage)?;
        transaction.commit()?;
        Ok(Staged {
            number,
            bound: Vec::new(),
        })
    }

    /// Write one session, in a transaction of its own.
    fn write_alone(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let written = write_in(&transaction, &self.machine, key, write)?;
        transaction.commit()?;
        Ok(written)
    }

    /// What [`SessionStore::write_many`] does, but for the rows it leaves of a medium that is full.
    fn write_batch(&self, batch: &[Batched<'_>]) -> Result<Vec<Decided>, Failure> {
        let mut connection = self.writing()?;
        let mut transaction = begin(&mut connection)?;
        let mut decided = Vec::with_capacity(batch.len());
        for item in batch {
            let savepoint = transaction.savepoint()?;
            let done = match *item {
                Batched::Write { key, write } => {
                    write_in(&savepoint, &self.machine, key, &write).map(Committed::Written)
                }
                Batched::Acknowledge {
                    client,
                    incarnation,
                    through,
                    now_ms,
                } => acknowledge_in(&savepoint, client, incarnation, through, now_ms)
                    .map(Committed::Acknowledged)
                    .map_err(WriteError::from),
            };
            // A savepoint that cannot be released or rolled back leaves the transaction in a
            // state no item can be judged against: the batch fails whole, and keeps nothing.
            decided.push(match done {
                Ok(committed) => {
                    savepoint.commit()?;
                    Ok(committed)
                }
                Err(error) => match (savepoint.finish(), error) {
                    (Ok(()), error) => Err(error),
                    // SQLite ends the transaction itself for some failures of a medium, one that
                    // is full among them: what it failed of is what there is to say.
                    (Err(_), WriteError::Failed(failure)) => return Err(failure),
                    (Err(ended), WriteError::Conflict(_)) => return Err(ended.into()),
                },
            });
        }
        transaction.commit()?;
        Ok(decided)
    }

    /// Give up what the session `key` has staged under `fence` when `error` is that of a medium with
    /// no room left (docs/adr/0249, D10): the next staging would need the room those rows take, and
    /// would fail before it gave them up. A failure of this is not said beside the one it follows:
    /// it leaves the rows to the end of the lease, as a process that stopped does.
    fn leave_room(&self, key: &str, fence: u64, error: &WriteError) {
        let WriteError::Failed(failure) = error else {
            return;
        };
        if out_of_room(failure) {
            let _ = self.give_up_staged(key, fence);
        }
    }

    /// Give up every table the session `key` has staged under `fence`. The commit does not sync the
    /// log, as that of a piece does not.
    fn give_up_staged(&self, key: &str, fence: u64) -> Result<(), Failure> {
        let mut writing = self.writing()?;
        let left = writing.turn.left();
        let mut unsynced = writing.file.unsynced()?;
        let transaction = unsynced.begin(left)?;
        transaction.execute(
            "UPDATE session_tables SET standing = 2 WHERE standing > 0 AND standing = 1 \
             AND machine = ?1 AND session = ?2 AND fence = ?3",
            (&self.machine, key, fence),
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// The connection that writes, for a renewal of leases, at the next turn.
    fn renewing(&self) -> Result<Writing<'_>, Failure> {
        self.writer.take(Asks::Renewal)
    }

    /// Whether something may be kept in the transaction `connection` holds for a start made under
    /// the lease `under`, or under none.
    fn admits_keep(
        &self,
        connection: &Connection,
        under: Option<HeldLease<'_>>,
    ) -> Result<bool, Failure> {
        let Some(lease) = under else {
            return Ok(true);
        };
        let holding = holding(connection, &self.machine, lease.key)?;
        Ok(rules::admits_keep(holding.as_ref(), lease.fence))
    }

    /// A read, in a transaction of its own on the connection that only reads. It waits for the
    /// other reads of the process and for no write.
    fn reading(&self) -> Result<ReadTransaction<'_>, Failure> {
        let connection = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
        // One an earlier read could not end, which would go on answering from its commit.
        end_read(&connection)?;
        connection.execute_batch("BEGIN DEFERRED")?;
        Ok(ReadTransaction(connection))
    }
}

/// The connection every write of a process goes through, with what a write reads to decide by, and
/// the turns the writes take at it.
struct Writer {
    turns: Turns,
    file: Mutex<SharedFile>,
    /// How long a call waits, for its turn and for the database's lock together.
    bound: Duration,
}

impl Writer {
    /// Wait for the turn of a call that asks for `asks`. What remains of the bound is [`begin`]'s,
    /// to wait for the lock another connection may hold.
    fn take(&self, asks: Asks) -> Result<Writing<'_>, Failure> {
        let Some(turn) = self.turns.take(asks, self.bound) else {
            return Err(Failure::new(format!(
                "the writes this process asked for before it took all of {:?}, the longest a \
                 write waits",
                self.bound
            )));
        };
        // Whatever a thread that panicked while it held the connection left: nothing, since a
        // transaction that is dropped unfinished, as unwinding drops it, is rolled back.
        let file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(Writing { file, turn })
    }
}

/// The connection that writes, for as long as a call has its turn at it. Nothing is written by it but
/// in a transaction of [`begin`], which waits for the turn of this process.
struct Writing<'a> {
    // Let go of before the turn is, so that the next call finds it free.
    file: MutexGuard<'a, SharedFile>,
    turn: Turn<'a>,
}

/// One read of a [`SqliteStore`], however many statements it makes: a transaction on the connection
/// that only reads, which sees the last commit made before its first statement and no later one. It
/// ends as this is dropped, and is open for no longer than a page or a row takes, or, when a session
/// is restored, the rows of its tables ([`SessionStore::load`]): while it is, the log cannot be
/// started again from its beginning.
struct ReadTransaction<'a>(MutexGuard<'a, Connection>);

impl Deref for ReadTransaction<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.0
    }
}

impl Drop for ReadTransaction<'_> {
    fn drop(&mut self) {
        // One that cannot be ended here is ended by the next read, which says why if it cannot.
        let _ = end_read(&self.0);
    }
}

/// End the transaction of a read on `connection`, if one is open: it kept nothing, so it is let go
/// of and not committed.
fn end_read(connection: &Connection) -> rusqlite::Result<()> {
    if connection.is_autocommit() {
        return Ok(());
    }
    connection.execute_batch("ROLLBACK")
}

/// Make the tables in a database that has none, bring one of an earlier layout to
/// [`LAYOUT_VERSION`], or check that the ones there are this store's. A database is changed in one
/// transaction, so a failed upgrade leaves it at the layout it had. Another connection that holds
/// the database is waited for `within` at most.
fn lay_out(file: &mut SharedFile, within: Duration) -> Result<(), Failure> {
    // Each layout's additions, in order: layout `n` is the first `n` of them.
    const ADDITIONS: [&str; 31] = [
        LAYOUT_1, LAYOUT_2, LAYOUT_3, LAYOUT_4, LAYOUT_5, LAYOUT_6, LAYOUT_7, LAYOUT_8, LAYOUT_9,
        LAYOUT_10, LAYOUT_11, LAYOUT_12, LAYOUT_13, LAYOUT_14, LAYOUT_15, LAYOUT_16, LAYOUT_17,
        LAYOUT_18, LAYOUT_19, LAYOUT_20, LAYOUT_21, LAYOUT_22, LAYOUT_23, LAYOUT_24, LAYOUT_25,
        LAYOUT_26, LAYOUT_27, LAYOUT_28, LAYOUT_29, LAYOUT_30, LAYOUT_31,
    ];
    let transaction = file.begin(within)?;
    let layout: i64 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    match layout {
        LAYOUT_VERSION => return Ok(()),
        0 => {
            let tables: i64 =
                transaction
                    .query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get(0))?;
            if tables != 0 {
                return Err(Failure::new(
                    "the database holds tables a session store did not make",
                ));
            }
            for addition in ADDITIONS {
                transaction.execute_batch(addition)?;
            }
        }
        1..LAYOUT_VERSION => {
            let held = usize::try_from(layout).unwrap_or(ADDITIONS.len());
            for addition in &ADDITIONS[held..] {
                transaction.execute_batch(addition)?;
            }
        }
        _ => {
            return Err(Failure::new(format!(
                "the database is laid out as session store {layout}, which this build does not know"
            )))
        }
    }
    transaction.pragma_update(None, "user_version", LAYOUT_VERSION)?;
    transaction.commit()?;
    Ok(())
}

/// A transaction that holds the write lock from its start (see [`SqliteStore`]). It is waited for no
/// longer than what is left of the call's bound.
fn begin<'a>(writing: &'a mut Writing<'_>) -> rusqlite::Result<WriteTransaction<'a>> {
    let left = writing.turn.left();
    writing.file.begin(left)
}

/// The lease held on the session of `machine` that `key` names, if one is.
fn holding(connection: &Connection, machine: &str, key: &str) -> rusqlite::Result<Option<Holding>> {
    connection
        .prepare_cached(
            "SELECT owner, fence, expires_ms FROM leases WHERE machine = ?1 AND session = ?2",
        )?
        .query_row((machine, key), |row| {
            Ok(Holding {
                owner: row.get(0)?,
                fence: row.get(1)?,
                expires_ms: row.get(2)?,
            })
        })
        .optional()
}

/// What [`SessionStore::renew`] does to the lease on the session of `machine` that `key` names, in
/// the transaction `connection` holds: one refused writes nothing.
fn renew_in(
    connection: &Connection,
    machine: &str,
    key: &str,
    fence: u64,
    ttl_ms: u64,
    now_ms: u64,
) -> Result<Lease, LeaseError> {
    rules::admit_renew(holding(connection, machine, key)?.as_ref(), fence, now_ms)?;
    let expires_ms = rules::expiry(now_ms, ttl_ms);
    connection
        .prepare_cached("UPDATE leases SET expires_ms = ?3 WHERE machine = ?1 AND session = ?2")?
        .execute((machine, key, expires_ms))?;
    Ok(Lease { fence, expires_ms })
}

/// What [`SessionStore::release`] does to the lease on the session of `machine` that `key` names,
/// in the transaction `connection` holds: one refused writes nothing.
fn release_in(
    connection: &Connection,
    machine: &str,
    key: &str,
    fence: u64,
) -> Result<(), LeaseError> {
    rules::admit_release(holding(connection, machine, key)?.as_ref(), fence)?;
    connection
        .prepare_cached("DELETE FROM leases WHERE machine = ?1 AND session = ?2")?
        .execute((machine, key))?;
    Ok(())
}

/// The version of the session of `machine` that `key` names, `0` when there is none.
fn version_of(connection: &Connection, machine: &str, key: &str) -> rusqlite::Result<u64> {
    let version = connection
        .prepare_cached("SELECT version FROM sessions WHERE machine = ?1 AND session = ?2")?
        .query_row((machine, key), |row| row.get(0))
        .optional()?;
    Ok(version.unwrap_or(0))
}

/// The next number of the store's counter, a version or a fence.
fn next_number(connection: &Connection) -> rusqlite::Result<u64> {
    connection
        .prepare_cached("UPDATE numbers SET issued = issued + 1 WHERE id = 0")?
        .execute([])?;
    connection
        .prepare_cached("SELECT issued FROM numbers WHERE id = 0")?
        .query_row([], |row| row.get(0))
}

impl SessionStore for SqliteStore {
    fn machine(&self) -> &str {
        &self.machine
    }

    fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
        let connection = self.reading()?;
        Ok(stored_of(&connection, &self.machine, key)?)
    }

    fn load(&self, key: &str) -> Result<Option<Loaded>, Failure> {
        let connection = self.reading()?;
        let Some(stored) = stored_of(&connection, &self.machine, key)? else {
            return Ok(None);
        };
        let mut tables = Vec::new();
        for (number, table) in tables_of(&connection, &self.machine, key)? {
            let mut rows = rows_from(&connection, number, None, usize::MAX)?;
            if rows.is_empty() {
                continue;
            }
            rows.sort_by_key(|row| row.place);
            tables.push(TableRows { table, rows });
        }
        Ok(Some(Loaded {
            tables,
            ..Loaded::from(stored)
        }))
    }

    fn rows_of(
        &self,
        key: &str,
        table: &str,
        keys: &[Vec<u8>],
    ) -> Result<Vec<Option<TableRow>>, Failure> {
        let connection = self.reading()?;
        let Some(number) = table_of(&connection, &self.machine, key, table)? else {
            return Ok(vec![None; keys.len()]);
        };
        let mut statement = connection.prepare_cached(
            "SELECT key, place, value FROM session_rows WHERE number = ?1 AND key = ?2",
        )?;
        let rows = keys
            .iter()
            .map(|key| {
                statement
                    .query_row((number, key.as_slice()), table_row)
                    .optional()
            })
            .collect::<rusqlite::Result<Vec<Option<TableRow>>>>()?;
        Ok(rows)
    }

    fn rows_after(
        &self,
        key: &str,
        after: Option<(&str, &[u8])>,
        limit: usize,
    ) -> Result<Vec<TableRows>, Failure> {
        let connection = self.reading()?;
        let mut left = limit;
        let mut pages = Vec::new();
        for (number, table) in tables_of(&connection, &self.machine, key)? {
            let from = match after {
                Some((last, _)) if table.as_str() < last => continue,
                Some((last, key)) if table == last => Some(key),
                _ => None,
            };
            let rows = rows_from(&connection, number, from, left)?;
            left -= rows.len();
            if !rows.is_empty() {
                pages.push(TableRows { table, rows });
            }
        }
        Ok(pages)
    }

    /// The commit does not sync the log: that of the write that names the rows does
    /// (`SharedFile::unsynced`).
    fn stage(&self, key: &str, stage: &Stage<'_>) -> Result<Staged, WriteError> {
        let staged = self.stage_piece(key, stage);
        if let Err(error) = &staged {
            self.leave_room(key, stage.fence, error);
        }
        staged
    }

    /// By their keys, which is the order of the index they are found by.
    fn arrange(&self, _key: &str, _table: &str, rows: &mut [TableRow]) {
        rows.sort_by(|a, b| a.key.cmp(&b.key));
    }

    /// It asks for no turn when there is nothing to delete. Nor does the commit sync the log: rows
    /// that a loss of power brings back are nobody's still.
    fn let_go(&self, now_ms: u64, limit: usize) -> Result<bool, Failure> {
        if !unnamed(&*self.reading()?, now_ms)? {
            return Ok(false);
        }
        let mut writing = self.writing()?;
        let left = writing.turn.left();
        let mut unsynced = writing.file.unsynced()?;
        let transaction = unsynced.begin(left)?;
        let_go_in(&transaction, now_ms, limit)?;
        let more = unnamed(&transaction, now_ms)?;
        transaction.commit()?;
        Ok(more)
    }

    fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        let written = self.write_alone(key, write);
        if let Err(error) = &written {
            if names_staged_rows(write) {
                self.leave_room(key, write.fence, error);
            }
        }
        written
    }

    /// One `IMMEDIATE` transaction, one savepoint per item: an item refused or failed is rolled
    /// back to its savepoint, and the others are kept. The commit syncs the log once
    /// (`synchronous=FULL`), so the batch is durable as a whole when this returns.
    fn write_many(&self, batch: &[Batched<'_>]) -> Result<Vec<Decided>, Failure> {
        let decided = self.write_batch(batch);
        for (at, item) in batch.iter().enumerate() {
            let Batched::Write { key, write } = item else {
                continue;
            };
            if !names_staged_rows(write) {
                continue;
            }
            match &decided {
                Ok(decided) => {
                    if let Err(error) = &decided[at] {
                        self.leave_room(key, write.fence, error);
                    }
                }
                Err(failure) if out_of_room(failure) => {
                    let _ = self.give_up_staged(key, write.fence);
                }
                Err(_) => {}
            }
        }
        decided
    }

    fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
        let connection = self.reading()?;
        let mut statement = connection.prepare_cached(
            "SELECT session, earliest_due FROM sessions \
             WHERE machine = ?1 AND earliest_due IS NOT NULL AND earliest_due <= ?2 \
             ORDER BY earliest_due, session LIMIT ?3",
        )?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let listed = statement
            .query_map((self.machine.as_str(), moment(ms), limit), |row| {
                Ok(Due {
                    key: row.get(0)?,
                    due: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<Due>>>()?;
        Ok(listed)
    }

    fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        let connection = self.reading()?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        // A key is TEXT compared by the BINARY collation, which is the order of its UTF-8 bytes.
        let listed = match after {
            Some(after) => {
                let mut statement = connection.prepare_cached(
                    "SELECT session FROM sessions WHERE machine = ?1 AND session > ?2 \
                     ORDER BY session LIMIT ?3",
                )?;
                let rows =
                    statement.query_map((self.machine.as_str(), after, limit), |row| row.get(0))?;
                rows.collect::<rusqlite::Result<Vec<String>>>()?
            }
            None => {
                let mut statement = connection.prepare_cached(
                    "SELECT session FROM sessions WHERE machine = ?1 ORDER BY session LIMIT ?2",
                )?;
                let rows = statement.query_map((self.machine.as_str(), limit), |row| row.get(0))?;
                rows.collect::<rusqlite::Result<Vec<String>>>()?
            }
        };
        Ok(listed)
    }

    fn acquire(
        &self,
        key: &str,
        owner: &str,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Lease, AcquireError> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        rules::admit_acquire(
            holding(&transaction, &self.machine, key)?.as_ref(),
            owner,
            now_ms,
        )?;
        let lease = Lease {
            fence: next_number(&transaction)?,
            expires_ms: rules::expiry(now_ms, ttl_ms),
        };
        transaction
            .prepare_cached(
                "INSERT OR REPLACE INTO leases (machine, session, owner, fence, expires_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute((
                self.machine.as_str(),
                key,
                owner,
                lease.fence,
                lease.expires_ms,
            ))?;
        transaction.commit()?;
        Ok(lease)
    }

    fn renew(&self, key: &str, fence: u64, ttl_ms: u64, now_ms: u64) -> Result<Lease, LeaseError> {
        let mut connection = self.renewing()?;
        let transaction = begin(&mut connection)?;
        let renewed = renew_in(&transaction, &self.machine, key, fence, ttl_ms, now_ms)?;
        transaction.commit()?;
        Ok(renewed)
    }

    fn renew_many(
        &self,
        held: &[HeldLease<'_>],
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Vec<Result<Lease, LeaseError>>, Failure> {
        let mut connection = self.renewing()?;
        let transaction = begin(&mut connection)?;
        let mut decided = Vec::with_capacity(held.len());
        for lease in held {
            match renew_in(
                &transaction,
                &self.machine,
                lease.key,
                lease.fence,
                ttl_ms,
                now_ms,
            ) {
                // SQLite did not answer, or ended the transaction with its refusal: what was
                // renewed before this lease is not kept, so none is.
                Err(LeaseError::Failed(failure))
                    if failure.kind() == FailureKind::Away || transaction.is_autocommit() =>
                {
                    return Err(failure);
                }
                // A statement that is refused leaves nothing of itself, and the others stand.
                one => decided.push(one),
            }
        }
        transaction.commit()?;
        Ok(decided)
    }

    fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        release_in(&transaction, &self.machine, key, fence)?;
        transaction.commit()?;
        Ok(())
    }

    fn release_many(&self, held: &[HeldLease<'_>]) -> Result<Vec<Result<(), LeaseError>>, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let mut decided = Vec::with_capacity(held.len());
        for lease in held {
            match release_in(&transaction, &self.machine, lease.key, lease.fence) {
                // As in `renew_many`: what was given up before this lease is not kept.
                Err(LeaseError::Failed(failure))
                    if failure.kind() == FailureKind::Away || transaction.is_autocommit() =>
                {
                    return Err(failure);
                }
                one => decided.push(one),
            }
        }
        transaction.commit()?;
        Ok(decided)
    }

    fn append(
        &self,
        appends: &[Append<'_>],
        now_ms: u64,
    ) -> Result<Vec<Option<Appended>>, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if !blobs::keeps_each(&transaction, appends.iter().flat_map(|append| append.blobs))? {
            return Err(Failure::refused(CollectedBlob));
        }
        let appended = append_in(&transaction, &self.machine, appends, now_ms)?;
        transaction.commit()?;
        Ok(appended)
    }

    fn outbox(&self, client: &str) -> Result<Option<Outbox>, Failure> {
        let connection = self.reading()?;
        Ok(outbox_of(&connection, client)?)
    }

    fn open_outbox(&self, client: &str, incarnation: &str, now_ms: u64) -> Result<Outbox, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        transaction
            .prepare_cached(
                "INSERT OR IGNORE INTO outbox_heads (client, incarnation, next, touched_ms) \
                 VALUES (?1, ?2, 1, ?3)",
            )?
            .execute((client, incarnation, moment(now_ms)))?;
        let opened = outbox_of(&transaction, client)?;
        transaction.commit()?;
        opened.ok_or_else(|| Failure::new("the outbox opened in this transaction is not held"))
    }

    fn acknowledge(
        &self,
        client: &str,
        incarnation: &str,
        through: u64,
        now_ms: u64,
    ) -> Result<u64, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let removed = acknowledge_in(&transaction, client, incarnation, through, now_ms)?;
        transaction.commit()?;
        Ok(removed)
    }

    fn expire(&self, client: &str, before_ms: u64, limit: usize) -> Result<Expiry, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let expiry = expire_in(&transaction, client, before_ms, limit)?;
        transaction.commit()?;
        Ok(expiry)
    }

    fn notes(&self, key: &str) -> Result<Vec<Note>, Failure> {
        let connection = self.reading()?;
        let mut statement = connection.prepare_cached(
            "SELECT id, client, number, at_ms, envelope FROM outbox_notes \
             WHERE machine = ?1 AND session = ?2 ORDER BY id",
        )?;
        let notes = statement
            .query_map((self.machine.as_str(), key), |row| {
                Ok(Note {
                    id: row.get(0)?,
                    client: row.get(1)?,
                    number: row.get(2)?,
                    at_ms: row.get(3)?,
                    envelope: row.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<Note>>>()?;
        Ok(notes)
    }

    fn outbox_clients_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<String>, Failure> {
        let connection = self.reading()?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        // A client is TEXT compared by the BINARY collation, which is the order of its UTF-8 bytes.
        let listed = match after {
            Some(after) => {
                let mut statement = connection.prepare_cached(
                    "SELECT client FROM outbox_heads WHERE client > ?1 ORDER BY client LIMIT ?2",
                )?;
                let rows = statement.query_map((after, limit), |row| row.get(0))?;
                rows.collect::<rusqlite::Result<Vec<String>>>()?
            }
            None => {
                let mut statement = connection
                    .prepare_cached("SELECT client FROM outbox_heads ORDER BY client LIMIT ?1")?;
                let rows = statement.query_map((limit,), |row| row.get(0))?;
                rows.collect::<rusqlite::Result<Vec<String>>>()?
            }
        };
        Ok(listed)
    }

    fn reseal_entry(
        &self,
        client: &str,
        number: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE outbox_entries SET envelope = ?4 \
                 WHERE client = ?1 AND number = ?2 AND envelope = ?3",
            )?
            .execute((client, number, held, envelope))?;
        transaction.commit()?;
        Ok(changed == 1)
    }

    fn reseal_note(
        &self,
        key: &str,
        id: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE outbox_notes SET envelope = ?4 \
                 WHERE id = ?1 AND machine = ?5 AND session = ?2 AND envelope = ?3",
            )?
            .execute((id, key, held, envelope, self.machine.as_str()))?;
        transaction.commit()?;
        Ok(changed == 1)
    }
}

/// What [`SessionStore::write`] does with `write` to the session of `machine` that `key` names,
/// in the transaction (or the savepoint of one) `connection` holds: refused before it writes
/// anything unless the rules admit it. A statement that fails after that leaves what the ones
/// before it wrote, which the caller rolls back with the rest of its transaction or savepoint.
fn write_in(
    connection: &Connection,
    machine: &str,
    key: &str,
    write: &Write<'_>,
) -> Result<Written, WriteError> {
    rules::admit_write(
        holding(connection, machine, key)?.as_ref(),
        write.fence,
        version_of(connection, machine, key)?,
        write.expected_version,
    )?;
    for under in write.under {
        judge::admit_under(
            member_of(connection, under.member)?.as_ref(),
            under.incarnation,
            write.now_ms,
        )?;
    }
    blob_rules::admit_changes(write.blobs)?;
    if !blobs::keeps_each(connection, write.named_blobs())? {
        return Err(WriteError::Conflict(Conflict::Collected));
    }
    let held = write
        .values
        .iter()
        .map(|value| value_log_of(connection, machine, key, value.of).map(|head| head.is_some()))
        .collect::<Result<Vec<bool>, Failure>>()?;
    value_rules::admit(matches!(write.change, Change::Remove), write.values, &held)
        .map_err(Failure::refused)?;
    tables::admit(write).map_err(Failure::refused)?;
    let version = match write.change {
        Change::Keep {
            state,
            earliest_due,
        } => {
            let version = next_number(connection)?;
            connection
                .prepare_cached(
                    "INSERT OR REPLACE INTO sessions \
                     (machine, session, state, version, earliest_due) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )?
                .execute((machine, key, state, version, earliest_due.map(moment)))?;
            connection
                .prepare_cached(
                    "DELETE FROM outbox_notes WHERE machine = ?1 AND session = ?2 AND id <= ?3",
                )?
                .execute((machine, key, write.notes_through))?;
            values_in(
                connection,
                machine,
                key,
                write.values,
                version,
                write.now_ms,
            )?;
            tables_in(connection, machine, key, write)?;
            version
        }
        Change::Remove => {
            connection
                .prepare_cached("DELETE FROM sessions WHERE machine = ?1 AND session = ?2")?
                .execute((machine, key))?;
            connection
                .prepare_cached("DELETE FROM outbox_notes WHERE machine = ?1 AND session = ?2")?
                .execute((machine, key))?;
            drop_values_of(connection, machine, key)?;
            drop_tables_of(connection, machine, key)?;
            for &session in write.sessions {
                connection
                    .prepare_cached("DELETE FROM kv_first_results WHERE session = ?1")?
                    .execute((session,))?;
                connection
                    .prepare_cached("DELETE FROM audit_identities WHERE session = ?1")?
                    .execute((session,))?;
                connection
                    .prepare_cached("DELETE FROM exchange_requests WHERE session = ?1")?
                    .execute((session,))?;
                connection
                    .prepare_cached("DELETE FROM invocation_results WHERE session = ?1")?
                    .execute((session,))?;
                let (from, to) = blob_rules::invocations_of(session);
                blobs::put_down(connection, HolderKind::Invocation, &from, &to)?;
            }
            0
        }
    };
    // ADR 0243, D6: the calls the machine made for the entries of this store's journal the
    // session left.
    for &position in write.left {
        connection
            .prepare_cached(
                "DELETE FROM fact_requests \
                 WHERE store = (SELECT identity FROM store_identity WHERE id = 0) \
                 AND position = ?1 AND machine = ?2",
            )?
            .execute((position, machine))?;
    }
    for operation in write.over {
        delete_operation(connection, &operation.identity())?;
    }
    let appended = append_in(connection, machine, write.outbox, write.now_ms)?;
    // ADR 0243, D2: the observations before the facts, so a stream a write observes is one its
    // facts cannot be appended under ([`journal_in`]).
    let observed = write
        .observed
        .iter()
        .map(|each| observed_in(connection, each, write.now_ms))
        .collect::<Result<Vec<Observation>, Failure>>()?;
    if let Some(journal) = &write.journal {
        journal_in(connection, key, journal, write.now_ms)?;
    }
    let queued = queue_in(connection, machine, key, write.queue, write.now_ms)?;
    for under in write.under {
        if let Some(held) = member_of(connection, under.member)? {
            put_member(connection, under.member, &judge::kept(&held, write.now_ms))?;
        }
    }
    for &person in write.revoked {
        revoke_in(connection, &Revocation::Person(person))?;
    }
    if !blobs::change_in(connection, write.blobs)? {
        return Err(WriteError::Conflict(Conflict::Collected));
    }
    blobs::settle(connection)?;
    Ok(Written {
        version,
        appended,
        queued,
        observed,
        bound: Vec::new(),
    })
}

/// Append each of `enqueued`, sent by the session of `machine` that `key` names at `now_ms`, to
/// the queue from `machine` to its receiver, in the transaction `connection` holds; where each was
/// kept.
///
/// A position is given inside that transaction, which holds the database's one write lock from its
/// start to its end ([`begin`]), as a fact's is ([`fact_in`]): positions are committed in their own
/// order, so a queue's horizon is the last position it gave ([`queue_horizon_of`]).
fn queue_in(
    connection: &Connection,
    machine: &str,
    key: &str,
    enqueued: &[Enqueue<'_>],
    now_ms: u64,
) -> Result<Vec<Queued>, Failure> {
    let mut queued = Vec::with_capacity(enqueued.len());
    for enqueue in enqueued {
        let queue = Queue {
            sender: machine,
            receiver: enqueue.receiver,
        };
        let issued = queue_head_of(connection, queue)?.map_or(0, |(issued, _)| issued);
        let position = rules::next_position(issued)?;
        connection
            .prepare_cached(
                "INSERT OR IGNORE INTO queue_heads (sender, receiver, issued, mark) \
                 VALUES (?1, ?2, 0, 0)",
            )?
            .execute((machine, enqueue.receiver))?;
        connection
            .prepare_cached(
                "UPDATE queue_heads SET issued = ?3 WHERE sender = ?1 AND receiver = ?2",
            )?
            .execute((machine, enqueue.receiver, position))?;
        let envelope = enqueue.envelope.at(position)?;
        connection
            .prepare_cached(
                "INSERT INTO queue_rows \
                 (sender, receiver, position, sending_key, key, at_ms, envelope) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?
            .execute(rusqlite::params![
                machine,
                enqueue.receiver,
                position,
                key,
                enqueue.key,
                moment(now_ms),
                &*envelope,
            ])?;
        blobs::carry(
            connection,
            HolderKind::SessionEnvelope,
            &session_envelope(machine, enqueue.receiver, position),
            enqueue.blobs,
        )?;
        queued.push(Queued {
            receiver: enqueue.receiver.to_string(),
            key: enqueue.key.to_string(),
            position,
        });
    }
    Ok(queued)
}

/// The last position `queue` gave and its mark, or `None` for a queue the store holds no head of.
fn queue_head_of(
    connection: &Connection,
    queue: Queue<'_>,
) -> rusqlite::Result<Option<(u64, u64)>> {
    connection
        .prepare_cached("SELECT issued, mark FROM queue_heads WHERE sender = ?1 AND receiver = ?2")?
        .query_row((queue.sender, queue.receiver), |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()
}

/// The horizon of `queue` in `connection`: the last position a committed transaction gave it,
/// as the journal's is ([`journal_horizon_of`]).
fn queue_horizon_of(connection: &Connection, queue: Queue<'_>) -> rusqlite::Result<u64> {
    let issued = queue_head_of(connection, queue)?.map_or(0, |(issued, _)| issued);
    Ok(rules::horizon(issued))
}

/// The name of a queue from its columns, read in the order `sender, receiver`.
fn queue_name(row: &rusqlite::Row<'_>) -> rusqlite::Result<QueueName> {
    Ok(QueueName {
        sender: row.get(0)?,
        receiver: row.get(1)?,
    })
}

/// A row of a queue from its columns, read in the order `position, sending_key, key, at_ms,
/// envelope`.
fn queue_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<QueueEntry> {
    Ok(QueueEntry {
        position: row.get(0)?,
        sender: row.get(1)?,
        key: row.get(2)?,
        at_ms: row.get(3)?,
        envelope: row.get(4)?,
    })
}

/// The member `member` names, whether or not it still stands.
fn member_of(connection: &Connection, member: &str) -> rusqlite::Result<Option<Member>> {
    connection
        .prepare_cached(
            "SELECT incarnation, mark, expires_ms, kept, lease_ms, person_issuer, person_subject, \
             proved_ms, method, until_ms, person_sealed, credential, person_tag FROM members \
             WHERE member = ?1",
        )?
        .query_row((member,), |row| {
            // A member that acts for nobody has no subject, and none of the person's columns.
            let subject: Option<String> = row.get(6)?;
            let delegation = subject
                .map(|subject| {
                    Ok::<_, rusqlite::Error>(Delegation {
                        person: Person {
                            issuer: row.get(5)?,
                            subject,
                            proved_ms: row.get(7)?,
                            method: row.get(8)?,
                        },
                        until_ms: row.get(9)?,
                        sealed: row.get(10)?,
                        tag: row
                            .get::<_, Option<[u8; PersonTag::BYTES]>>(12)?
                            .map(PersonTag),
                    })
                })
                .transpose()?;
            Ok(Member {
                incarnation: row.get(0)?,
                mark: row.get(1)?,
                expires_ms: row.get(2)?,
                kept: row.get(3)?,
                lease_ms: row.get(4)?,
                delegation,
                credential: row.get(11)?,
            })
        })
        .optional()
}

/// The offer that waits for `member`, whether or not it still stands.
/// Whether `member` stands under `incarnation` at `now_ms`.
fn stands_under(
    connection: &Connection,
    member: &str,
    incarnation: u64,
    now_ms: u64,
) -> rusqlite::Result<bool> {
    Ok(member_of(connection, member)?
        .is_some_and(|held| held.incarnation == incarnation && judge::member_stands(&held, now_ms)))
}

/// Delete what the store holds of the subscriptions of `incarnation`, which ended.
fn end_subscriptions(connection: &Connection, incarnation: u64) -> rusqlite::Result<()> {
    connection
        .prepare_cached("DELETE FROM subscriptions WHERE incarnation = ?1")?
        .execute((incarnation,))?;
    connection
        .prepare_cached("DELETE FROM subscription_heads WHERE incarnation = ?1")?
        .execute((incarnation,))?;
    Ok(())
}

/// The highest number `incarnation` made, 0 for none.
fn highest_subscription(connection: &Connection, incarnation: u64) -> rusqlite::Result<u64> {
    Ok(connection
        .prepare_cached("SELECT highest FROM subscription_heads WHERE incarnation = ?1")?
        .query_row((incarnation,), |row| row.get(0))
        .optional()?
        .unwrap_or(0))
}

/// Keep `highest` as the highest number `incarnation` made.
fn put_highest_subscription(
    connection: &Connection,
    incarnation: u64,
    highest: u64,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO subscription_heads (incarnation, highest) VALUES (?1, ?2)",
        )?
        .execute((incarnation, highest))?;
    Ok(())
}

/// The live subscription of `incarnation` numbered `number`.
fn subscription_of(
    connection: &Connection,
    incarnation: u64,
    number: u64,
) -> rusqlite::Result<Option<Subscription>> {
    connection
        .prepare_cached(
            "SELECT machine, session, value, viewer, sealed FROM subscriptions \
             WHERE incarnation = ?1 AND number = ?2",
        )?
        .query_row((incarnation, number), |row| {
            Ok(Subscription {
                number,
                machine: row.get(0)?,
                key: row.get(1)?,
                value: row.get(2)?,
                viewer: row.get(3)?,
                sealed: row.get(4)?,
            })
        })
        .optional()
}

fn offer_of(connection: &Connection, member: &str) -> rusqlite::Result<Option<Offer>> {
    connection
        .prepare_cached(
            "SELECT incarnation, nonce, expires_ms, proof, credential, judged, offered_ms, fresh \
             FROM member_offers WHERE member = ?1",
        )?
        .query_row((member,), |row| {
            let (proof, fresh): (bool, bool) = (row.get(3)?, row.get(7)?);
            Ok(Offer {
                incarnation: row.get(0)?,
                nonce: row.get(1)?,
                expires_ms: row.get(2)?,
                offered_ms: row.get(6)?,
                joining: match (proof, fresh) {
                    (false, _) => Joining::Exchange,
                    (true, false) => Joining::Proof,
                    (true, true) => Joining::FreshProof,
                },
                credential: row.get(4)?,
                judged: row.get(5)?,
            })
        })
        .optional()
}

/// Keep `held` as the member `member` names, in place of the one before, with the moment it ends
/// ([`Member::ends_ms`]) beside it.
fn put_member(connection: &Connection, member: &str, held: &Member) -> rusqlite::Result<()> {
    let delegation = held.delegation.as_ref();
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO members \
             (member, incarnation, mark, expires_ms, kept, lease_ms, person_issuer, \
              person_subject, proved_ms, method, until_ms, person_sealed, ends_ms, credential, \
              person_tag) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        )?
        .execute(rusqlite::params![
            member,
            held.incarnation,
            held.mark,
            held.expires_ms,
            held.kept,
            held.lease_ms,
            delegation.map(|delegation| delegation.person.issuer.as_str()),
            delegation.map(|delegation| delegation.person.subject.as_str()),
            delegation.map(|delegation| delegation.person.proved_ms),
            delegation.map(|delegation| delegation.person.method.as_str()),
            delegation.map(|delegation| delegation.until_ms),
            delegation.map(|delegation| delegation.sealed.as_slice()),
            held.ends_ms(),
            held.credential,
            delegation
                .and_then(|delegation| delegation.tag.as_ref())
                .map(|tag| tag.0.as_slice()),
        ])?;
    Ok(())
}

/// The names of the members that act for `person`, in the order of their UTF-8 bytes, found by the
/// index of persons.
fn members_for(connection: &Connection, person: PersonKey<'_>) -> rusqlite::Result<Vec<String>> {
    let mut statement = connection.prepare_cached(
        "SELECT member FROM members WHERE person_issuer = ?1 AND person_subject = ?2 \
         ORDER BY member",
    )?;
    let rows = statement.query_map((person.issuer, person.subject), |row| row.get(0))?;
    rows.collect()
}

/// Remove the offer `revocation` withdraws ([`judge::withdraws`]), if it names one that waits.
fn withdraw_in(connection: &Connection, revocation: &Revocation<'_>) -> rusqlite::Result<()> {
    // Only one that names an incarnation withdraws an offer, and it names the member it is of.
    let Revocation::Incarnation { member, .. } = *revocation else {
        return Ok(());
    };
    if offer_of(connection, member)?
        .is_some_and(|offer| judge::withdraws(revocation, member, &offer))
    {
        connection
            .prepare_cached("DELETE FROM member_offers WHERE member = ?1")?
            .execute((member,))?;
    }
    Ok(())
}

/// End every member `revocation` names, in the transaction (or the savepoint of one) `connection`
/// holds, and answer those it ended, by name: what a write's revocation and a host's both do.
fn revoke_in(
    connection: &Connection,
    revocation: &Revocation<'_>,
) -> rusqlite::Result<Vec<RevokedMember>> {
    // The names a revocation may end: every member of the person, found by the index of persons,
    // or the one member it names. Each is then judged by the rule every store reads.
    let named: Vec<String> = match *revocation {
        Revocation::Person(person) => members_for(connection, person)?,
        Revocation::Instance(member) | Revocation::Incarnation { member, .. } => {
            vec![member.to_string()]
        }
    };
    let mut ended = Vec::new();
    for name in named {
        let Some(held) = member_of(connection, &name)? else {
            continue;
        };
        if let Some(revoked) = judge::revoke(revocation, &name, &held) {
            put_member(connection, &name, &revoked)?;
            ended.push(RevokedMember {
                member: name,
                incarnation: held.incarnation,
            });
        }
    }
    Ok(ended)
}

/// End every member of `connection` that acts for a person, as [`revoke_in`] ends one, since the
/// value each was proved under was replaced, and answer those it ended, by name.
fn end_the_proved(connection: &Connection) -> rusqlite::Result<Vec<RevokedMember>> {
    end_each(
        connection,
        "SELECT member FROM members WHERE person_subject IS NOT NULL ORDER BY member",
        judge::proved_under_another,
    )
}

/// Put what `ends` makes of each member `named` selects in its place, where it ends one, and answer
/// those it ended, in the order they were selected in.
fn end_each(
    connection: &Connection,
    named: &str,
    ends: impl Fn(&Member) -> Option<Member>,
) -> rusqlite::Result<Vec<RevokedMember>> {
    let names: Vec<String> = connection
        .prepare_cached(named)?
        .query_map((), |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut ended = Vec::new();
    for name in names {
        let Some(held) = member_of(connection, &name)? else {
            continue;
        };
        if let Some(revoked) = ends(&held) {
            put_member(connection, &name, &revoked)?;
            ended.push(RevokedMember {
                member: name,
                incarnation: held.incarnation,
            });
        }
    }
    Ok(ended)
}

/// The secret for addresses `connection` holds, if it holds one.
fn address_secret_of(connection: &Connection) -> rusqlite::Result<Option<Vec<u8>>> {
    connection
        .prepare_cached("SELECT secret FROM address_secret WHERE id = 0")?
        .query_row((), |row| row.get(0))
        .optional()
}

/// The value of the deployment `connection` holds under `name`, if it holds one.
fn settled_value(connection: &Connection, name: &str) -> rusqlite::Result<Option<HeldValue>> {
    let value: Option<String> = connection
        .prepare_cached("SELECT value FROM settled_values WHERE name = ?1")?
        .query_row((name,), |row| row.get(0))
        .optional()?;
    let Some(value) = value else {
        return Ok(None);
    };
    let mut statement =
        connection.prepare_cached("SELECT machine FROM settled_machines WHERE name = ?1")?;
    let machines = statement
        .query_map((name,), |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(HeldValue { value, machines }))
}

/// Whether anything was made under `settling` or the value `held` under its name: a session or an
/// entry of the journal of a machine either is settled for, or a member that acts for a person; and
/// under a number that is the most a session holds, a session alone.
fn relies_on(
    connection: &Connection,
    held: Option<&HeldValue>,
    settling: &Settling<'_>,
) -> rusqlite::Result<bool> {
    let made = match settling.changes {
        Changes::OnPurpose { .. } => {
            let proved: bool = connection
                .prepare_cached(
                    "SELECT EXISTS (SELECT 1 FROM members WHERE person_subject IS NOT NULL)",
                )?
                .query_row((), |row| row.get(0))?;
            if proved {
                return Ok(true);
            }
            "SELECT EXISTS (SELECT 1 FROM sessions WHERE machine = ?1) \
             OR EXISTS (SELECT 1 FROM journal_entries WHERE name = ?1 AND key IS NOT NULL)"
        }
        Changes::Upwards => "SELECT EXISTS (SELECT 1 FROM sessions WHERE machine = ?1)",
    };
    let mut made = connection.prepare_cached(made)?;
    let machines = held
        .into_iter()
        .flat_map(|held| held.machines.iter().map(String::as_str))
        .chain(settling.machines.iter().copied());
    for machine in machines {
        if made.query_row((machine,), |row| row.get(0))? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What [`SessionStore::acknowledge`] does, in the transaction (or the savepoint of one)
/// `connection` holds: how many entries it deleted.
fn acknowledge_in(
    connection: &Connection,
    client: &str,
    incarnation: &str,
    through: u64,
    now_ms: u64,
) -> rusqlite::Result<u64> {
    let held: Option<String> = connection
        .prepare_cached("SELECT incarnation FROM outbox_heads WHERE client = ?1")?
        .query_row((client,), |row| row.get(0))
        .optional()?;
    if !rules::acknowledges(held.as_deref(), incarnation) {
        return Ok(0);
    }
    let removed = connection
        .prepare_cached("DELETE FROM outbox_entries WHERE client = ?1 AND number <= ?2")?
        .execute((client, through))?;
    if removed > 0 {
        connection
            .prepare_cached("UPDATE outbox_heads SET touched_ms = ?2 WHERE client = ?1")?
            .execute((client, moment(now_ms)))?;
        put_down_envelopes(connection, client, 0, through)?;
        blobs::settle(connection)?;
    }
    Ok(u64::try_from(removed).unwrap_or(u64::MAX))
}

/// End the grants of the envelopes of `client`'s outbox numbered `from` to `to`, which are deleted.
fn put_down_envelopes(
    connection: &Connection,
    client: &str,
    from: u64,
    to: u64,
) -> rusqlite::Result<()> {
    blobs::put_down(
        connection,
        HolderKind::OutboxEnvelope,
        &blob_rules::outbox_envelope(client, from),
        &blob_rules::outbox_envelope(client, to),
    )
}

/// Append `appends` at `now_ms` in the transaction `connection` holds, each to its client's
/// outbox, opened in the append's incarnation when the store holds none for the client, each sent
/// by a session of `machine`. One written for an incarnation its client no longer stands under, or
/// addressed to another than stands there, is let go in place of it.
fn append_in(
    connection: &Connection,
    machine: &str,
    appends: &[Append<'_>],
    now_ms: u64,
) -> Result<Vec<Option<Appended>>, Failure> {
    let at_ms = moment(now_ms);
    let mut appended = Vec::with_capacity(appends.len());
    for append in appends {
        // The member is read only for an envelope that names an incarnation of one, or who stands
        // behind it.
        let receives = match (append.under, append.addressed) {
            (None, Addressee::Incarnation) => true,
            (under, addressed) => {
                let held = member_of(connection, append.client)?;
                judge::receives(held.as_ref(), under, addressed)
            }
        };
        if !receives {
            let entry = OutboxEntry {
                number: 0,
                at_ms,
                sender: append.sender.map(str::to_string),
                envelope: append.envelope.to_vec(),
            };
            let_go(connection, machine, append.client, &entry)?;
            appended.push(None);
            continue;
        }
        connection
            .prepare_cached(
                "INSERT OR IGNORE INTO outbox_heads (client, incarnation, next, touched_ms) \
                 VALUES (?1, ?2, 1, ?3)",
            )?
            .execute((append.client, append.incarnation, at_ms))?;
        let (incarnation, number): (String, u64) = connection
            .prepare_cached("SELECT incarnation, next FROM outbox_heads WHERE client = ?1")?
            .query_row((append.client,), |row| Ok((row.get(0)?, row.get(1)?)))?;
        connection
            .prepare_cached(
                "UPDATE outbox_heads SET next = next + 1, touched_ms = ?2 WHERE client = ?1",
            )?
            .execute((append.client, at_ms))?;
        connection
            .prepare_cached(
                "INSERT INTO outbox_entries (client, number, at_ms, sender, envelope, machine) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?
            .execute((
                append.client,
                number,
                at_ms,
                append.sender,
                append.envelope,
                machine,
            ))?;
        blobs::carry(
            connection,
            HolderKind::OutboxEnvelope,
            &blob_rules::outbox_envelope(append.client, number),
            append.blobs,
        )?;
        appended.push(Some(Appended {
            client: append.client.to_string(),
            incarnation,
            number,
        }));
    }
    Ok(appended)
}

/// Let go of `entry`, which a session of `machine` sent `client` and which is not delivered, in the
/// transaction `connection` holds: a note for that session, which makes it due at once, while the
/// store holds it. One that ended has no next run.
fn let_go(
    connection: &Connection,
    machine: &str,
    client: &str,
    entry: &OutboxEntry,
) -> rusqlite::Result<()> {
    let Some(sender) = &entry.sender else {
        return Ok(());
    };
    if version_of(connection, machine, sender)? == 0 {
        return Ok(());
    }
    let id = next_number(connection)?;
    connection
        .prepare_cached(
            "INSERT INTO outbox_notes \
             (id, machine, session, client, number, at_ms, envelope) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?
        .execute((
            id,
            machine,
            sender,
            client,
            entry.number,
            entry.at_ms,
            &entry.envelope,
        ))?;
    connection
        .prepare_cached(
            "UPDATE sessions SET earliest_due = ?3 WHERE machine = ?1 AND session = ?2",
        )?
        .execute((machine, sender, rules::DUE_AT_ONCE))?;
    Ok(())
}

/// What [`SessionStore::expire`] does to the outbox of `client`, in the transaction `connection`
/// holds.
fn expire_in(
    connection: &Connection,
    client: &str,
    before_ms: u64,
    limit: usize,
) -> rusqlite::Result<Expiry> {
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let old = {
        let mut statement = connection.prepare_cached(
            "SELECT number, at_ms, sender, envelope, machine FROM outbox_entries \
             WHERE client = ?1 AND at_ms < ?2 ORDER BY number LIMIT ?3",
        )?;
        let rows = statement.query_map((client, moment(before_ms), limit), |row| {
            Ok((entry_row(row)?, row.get::<_, String>(4)?))
        })?;
        rows.collect::<rusqlite::Result<Vec<(OutboxEntry, String)>>>()?
    };
    let mut expiry = Expiry::default();
    for (entry, machine) in old {
        connection
            .prepare_cached("DELETE FROM outbox_entries WHERE client = ?1 AND number = ?2")?
            .execute((client, entry.number))?;
        put_down_envelopes(connection, client, entry.number, entry.number)?;
        let_go(connection, &machine, client, &entry)?;
        expiry.expired.push(Expired {
            client: client.to_string(),
            entry,
        });
    }
    blobs::settle(connection)?;
    let left: i64 = connection
        .prepare_cached("SELECT count(*) FROM outbox_entries WHERE client = ?1")?
        .query_row((client,), |row| row.get(0))?;
    if left == 0 {
        let closed = connection
            .prepare_cached("DELETE FROM outbox_heads WHERE client = ?1 AND touched_ms < ?2")?
            .execute((client, moment(before_ms)))?;
        expiry.closed = closed == 1;
    }
    Ok(expiry)
}

/// End the outbox of `client`, a member whose incarnation ended, in the transaction `connection`
/// holds: every envelope it still owes is let go as [`expire_in`] lets one go, and it is closed.
/// Answers those.
fn end_outbox(connection: &Connection, client: &str) -> rusqlite::Result<Vec<Expired>> {
    Ok(expire_in(connection, client, u64::MAX, usize::MAX)?.expired)
}

/// Remove the member `name` held under `incarnation`, in the transaction `connection` holds, and
/// with it what ends with its incarnation: its subscriptions, and the outbox and the grants of a
/// client of its name.
fn end_member(connection: &Connection, name: String, incarnation: u64) -> rusqlite::Result<Ended> {
    connection
        .prepare_cached("DELETE FROM members WHERE member = ?1")?
        .execute((&name,))?;
    end_subscriptions(connection, incarnation)?;
    let undelivered = end_outbox(connection, &name)?;
    blobs::put_down(connection, HolderKind::Client, &name, &name)?;
    blobs::settle(connection)?;
    Ok(Ended {
        member: name,
        incarnation,
        undelivered,
    })
}

/// An outbox entry from its columns, read in the order `number, at_ms, sender, envelope`.
fn entry_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<OutboxEntry> {
    Ok(OutboxEntry {
        number: row.get(0)?,
        at_ms: row.get(1)?,
        sender: row.get(2)?,
        envelope: row.get(3)?,
    })
}

/// The outbox of `client` in `connection`, if it holds one.
fn outbox_of(connection: &Connection, client: &str) -> rusqlite::Result<Option<Outbox>> {
    let head: Option<(String, u64)> = connection
        .prepare_cached("SELECT incarnation, next FROM outbox_heads WHERE client = ?1")?
        .query_row((client,), |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let Some((incarnation, next)) = head else {
        return Ok(None);
    };
    let mut statement = connection.prepare_cached(
        "SELECT number, at_ms, sender, envelope FROM outbox_entries \
         WHERE client = ?1 ORDER BY number",
    )?;
    let entries = statement
        .query_map((client,), entry_row)?
        .collect::<rusqlite::Result<Vec<OutboxEntry>>>()?;
    Ok(Some(Outbox {
        incarnation,
        next,
        entries,
    }))
}

/// The columns of a key row as SQLite gives them, before their names are read.
type KeyColumns = (String, String, String, Vec<u8>, String, u64, String);

/// The key `id` names in `connection`, if it holds one.
fn key_of(connection: &Connection, id: &str) -> Result<Option<KeyRow>, Failure> {
    let columns: Option<KeyColumns> = connection
        .prepare_cached(
            "SELECT id, key_use, algorithm, wrapped, label, created_ms, state FROM keys \
             WHERE id = ?1",
        )?
        .query_row((id,), |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        })
        .optional()?;
    columns.map(key_row).transpose()
}

/// A key row from its columns, refused when a name in it is none this build writes.
fn key_row(
    (id, key_use, algorithm, wrapped, label, created_ms, state): KeyColumns,
) -> Result<KeyRow, Failure> {
    let key_use = KeyUse::from_name(&key_use).ok_or_else(|| {
        Failure::refused(format!(
            "the key {id} is of the use '{key_use}', which this build does not know"
        ))
    })?;
    let state = KeyState::from_name(&state).ok_or_else(|| {
        Failure::refused(format!(
            "the key {id} is in the state '{state}', which this build does not know"
        ))
    })?;
    Ok(KeyRow {
        id,
        key_use,
        algorithm,
        wrapped,
        label,
        created_ms,
        state,
    })
}

/// The wrapped naming key `connection` holds, if it holds one.
fn naming_key_of(connection: &Connection) -> rusqlite::Result<Option<Vec<u8>>> {
    connection
        .prepare_cached("SELECT wrapped FROM key_naming WHERE id = 0")?
        .query_row([], |row| row.get(0))
        .optional()
}

impl KeyStore for SqliteStore {
    fn key(&self, id: &str) -> Result<Option<KeyRow>, Failure> {
        let connection = self.reading()?;
        key_of(&connection, id)
    }

    fn ids(&self) -> Result<Vec<String>, Failure> {
        let connection = self.reading()?;
        let mut statement = connection.prepare_cached("SELECT id FROM keys ORDER BY id")?;
        let ids = statement
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(ids)
    }

    fn generated_by(&self, generation: &str) -> Result<Option<String>, Failure> {
        let connection = self.reading()?;
        let made = connection
            .prepare_cached("SELECT key FROM key_generations WHERE generation = ?1")?
            .query_row((generation,), |row| row.get(0))
            .optional()?;
        Ok(made)
    }

    fn insert(&self, row: &KeyRow, generation: Option<&str>) -> Result<KeyRow, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if let Some(generation) = generation {
            let made: Option<String> = transaction
                .prepare_cached("SELECT key FROM key_generations WHERE generation = ?1")?
                .query_row((generation,), |row| row.get(0))
                .optional()?;
            if let Some(made) = made {
                if let Some(held) = key_of(&transaction, &made)? {
                    return Ok(held);
                }
            }
        }
        if let Some(held) = key_of(&transaction, &row.id)? {
            return Ok(held);
        }
        transaction
            .prepare_cached(
                "INSERT INTO keys (id, key_use, algorithm, wrapped, label, created_ms, state) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?
            .execute((
                &row.id,
                row.key_use.name(),
                &row.algorithm,
                &row.wrapped,
                &row.label,
                moment(row.created_ms),
                row.state.name(),
            ))?;
        if let Some(generation) = generation {
            transaction
                .prepare_cached("INSERT INTO key_generations (generation, key) VALUES (?1, ?2)")?
                .execute((generation, &row.id))?;
        }
        transaction.commit()?;
        Ok(row.clone())
    }

    fn retire(&self, id: &str) -> Result<Option<bool>, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let Some(held) = key_of(&transaction, id)? else {
            return Ok(None);
        };
        transaction
            .prepare_cached("UPDATE keys SET state = ?2 WHERE id = ?1")?
            .execute((id, KeyState::Retired.name()))?;
        transaction.commit()?;
        Ok(Some(held.state == KeyState::Active))
    }

    fn rewrap(&self, id: &str, wrapped: &[u8]) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached("UPDATE keys SET wrapped = ?2 WHERE id = ?1")?
            .execute((id, wrapped))?;
        transaction.commit()?;
        Ok(changed == 1)
    }

    fn naming_key(&self) -> Result<Option<Vec<u8>>, Failure> {
        let connection = self.reading()?;
        Ok(naming_key_of(&connection)?)
    }

    fn keep_naming_key(&self, wrapped: &[u8]) -> Result<Vec<u8>, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if let Some(held) = naming_key_of(&transaction)? {
            return Ok(held);
        }
        transaction
            .prepare_cached("INSERT INTO key_naming (id, wrapped) VALUES (0, ?1)")?
            .execute((wrapped,))?;
        transaction.commit()?;
        Ok(wrapped.to_vec())
    }

    fn rewrap_naming_key(&self, wrapped: &[u8]) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached("UPDATE key_naming SET wrapped = ?1 WHERE id = 0")?
            .execute((wrapped,))?;
        transaction.commit()?;
        Ok(changed == 1)
    }
}

/// A digest as a column holds it, refused when it is not [`DIGEST_BYTES`] long: a row this build
/// did not write.
fn digest_of(column: Vec<u8>) -> Result<Digest, Failure> {
    Digest::try_from(column.as_slice()).map_err(|_| {
        Failure::refused(format!(
            "a credential's digest is {} bytes, not {DIGEST_BYTES}",
            column.len()
        ))
    })
}

/// The columns of a token row as SQLite gives them, before its digest is read.
type TokenColumns = (Vec<u8>, String, u64, u64, bool, Vec<u8>);

/// A token row from its columns.
fn token_row(
    (digest, name, issued_ms, expires_ms, revoked, sealed): TokenColumns,
) -> Result<TokenRow, Failure> {
    Ok(TokenRow {
        digest: digest_of(digest)?,
        name,
        issued_ms,
        expires_ms,
        revoked,
        sealed,
    })
}

/// The columns of a token row, read in the order [`TokenColumns`] names.
fn token_columns(row: &rusqlite::Row<'_>) -> rusqlite::Result<TokenColumns> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
    ))
}

/// The token whose digest is `digest` in `connection`, if it holds one.
fn token_of(connection: &Connection, digest: &Digest) -> Result<Option<TokenRow>, Failure> {
    let columns = connection
        .prepare_cached(
            "SELECT digest, name, issued_ms, expires_ms, revoked, sealed FROM credential_tokens \
             WHERE digest = ?1",
        )?
        .query_row((&digest[..],), token_columns)
        .optional()?;
    columns.map(token_row).transpose()
}

/// The bytes `name` is pinned to in `connection`, if it is pinned.
fn pin_of(connection: &Connection, name: &str) -> Result<Option<Vec<u8>>, Failure> {
    Ok(connection
        .prepare_cached("SELECT digest FROM credential_pins WHERE name = ?1")?
        .query_row((name,), |row| row.get(0))
        .optional()?)
}

impl PinStore for SqliteStore {
    fn pinned(&self, name: &str) -> Result<Option<Vec<u8>>, Failure> {
        let connection = self.reading()?;
        pin_of(&connection, name)
    }

    fn pin(&self, name: &str, pin: &[u8]) -> Result<Vec<u8>, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if let Some(held) = pin_of(&transaction, name)? {
            return Ok(held);
        }
        transaction
            .prepare_cached("INSERT INTO credential_pins (name, digest) VALUES (?1, ?2)")?
            .execute((name, pin))?;
        transaction.commit()?;
        Ok(pin.to_vec())
    }

    fn pins(&self) -> Result<Vec<PinRow>, Failure> {
        let connection = self.reading()?;
        let mut statement =
            connection.prepare_cached("SELECT name, digest FROM credential_pins ORDER BY name")?;
        let rows = statement.query_map([], |row| {
            Ok(PinRow {
                name: row.get(0)?,
                pin: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<PinRow>>>()?)
    }

    fn repin(&self, name: &str, held: &[u8], pin: &[u8]) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE credential_pins SET digest = ?3 WHERE name = ?1 AND digest = ?2",
            )?
            .execute((name, held, pin))?;
        transaction.commit()?;
        Ok(changed == 1)
    }

    fn unpin(&self, name: &str) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let removed = transaction
            .prepare_cached("DELETE FROM credential_pins WHERE name = ?1")?
            .execute((name,))?;
        transaction.commit()?;
        Ok(removed == 1)
    }
}

impl TokenStore for SqliteStore {
    fn token(&self, digest: &Digest) -> Result<Option<TokenRow>, Failure> {
        let connection = self.reading()?;
        token_of(&connection, digest)
    }

    fn issue(&self, row: &TokenRow) -> Result<TokenRow, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if let Some(held) = token_of(&transaction, &row.digest)? {
            return Ok(held);
        }
        let kept = TokenRow {
            issued_ms: moment(row.issued_ms),
            expires_ms: moment(row.expires_ms),
            ..row.clone()
        };
        transaction
            .prepare_cached(
                "INSERT INTO credential_tokens \
                 (digest, name, issued_ms, expires_ms, revoked, sealed) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?
            .execute((
                &kept.digest[..],
                &kept.name,
                kept.issued_ms,
                kept.expires_ms,
                kept.revoked,
                &kept.sealed,
            ))?;
        transaction.commit()?;
        Ok(kept)
    }

    fn tokens(&self) -> Result<Vec<TokenRow>, Failure> {
        let connection = self.reading()?;
        let mut statement = connection.prepare_cached(
            "SELECT digest, name, issued_ms, expires_ms, revoked, sealed FROM credential_tokens \
             ORDER BY digest",
        )?;
        let columns = statement
            .query_map([], token_columns)?
            .collect::<rusqlite::Result<Vec<TokenColumns>>>()?;
        columns.into_iter().map(token_row).collect()
    }

    fn reseal(&self, digest: &Digest, held: &[u8], sealed: &[u8]) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE credential_tokens SET sealed = ?3 WHERE digest = ?1 AND sealed = ?2",
            )?
            .execute((&digest[..], held, sealed))?;
        transaction.commit()?;
        Ok(changed == 1)
    }
}

impl CredentialStore for SqliteStore {
    fn revoke(&self, name: &str) -> Result<Revoked, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let tokens = transaction
            .prepare_cached(
                "UPDATE credential_tokens SET revoked = 1 WHERE name = ?1 AND revoked = 0",
            )?
            .execute((name,))?;
        let pins = transaction
            .prepare_cached("DELETE FROM credential_pins WHERE name = ?1")?
            .execute((name,))?;
        transaction.commit()?;
        Ok(Revoked {
            tokens: u32::try_from(tokens).unwrap_or(u32::MAX),
            pin: pins == 1,
        })
    }
}

/// The value `key` names in `connection`, if it holds one.
fn value_of(connection: &Connection, key: &str) -> rusqlite::Result<Option<KvEntry>> {
    connection
        .prepare_cached("SELECT value, version FROM kv_values WHERE key = ?1")?
        .query_row((key,), |row| {
            Ok(KvEntry {
                value: row.get(0)?,
                version: row.get(1)?,
            })
        })
        .optional()
}

/// The next number of the key-value feature's counter.
fn next_value_number(connection: &Connection) -> rusqlite::Result<u64> {
    connection
        .prepare_cached("UPDATE kv_numbers SET issued = issued + 1 WHERE id = 0")?
        .execute([])?;
    connection
        .prepare_cached("SELECT issued FROM kv_numbers WHERE id = 0")?
        .query_row([], |row| row.get(0))
}

/// Whether writing a key would hold more values than `quota` allows, in `connection`: `held` is
/// whether the store holds a value of the key, which a write replaces.
fn values_over_quota(
    connection: &Connection,
    held: bool,
    quota: Option<u64>,
) -> rusqlite::Result<bool> {
    if held || quota.is_none() {
        return Ok(false);
    }
    let count: u64 = connection
        .prepare_cached("SELECT count(*) FROM kv_values")?
        .query_row([], |row| row.get(0))?;
    Ok(kv_rules::over_quota(true, count, quota))
}

/// Keep `value` under `key` at the counter's next number in `connection`; that number.
fn write_value(connection: &Connection, key: &str, value: &[u8]) -> rusqlite::Result<u64> {
    let version = next_value_number(connection)?;
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO kv_values (key, value, version) VALUES (?1, ?2, ?3)",
        )?
        .execute((key, value, version))?;
    Ok(version)
}

/// The first result `connection` keeps under `identity`, if it keeps one.
fn first_result_of(
    connection: &Connection,
    identity: &Identity<'_>,
) -> Result<Option<PutIf>, Failure> {
    let kept: Option<(String, u64)> = connection
        .prepare_cached(
            "SELECT outcome, version FROM kv_first_results \
             WHERE session = ?1 AND incarnation = ?2 AND invoke = ?3 AND start = ?4",
        )?
        .query_row(
            (
                identity.session,
                identity.kept_incarnation(),
                identity.invoke,
                identity.start,
            ),
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    kept.map(|(outcome, version)| {
        PutIf::from_kept(&outcome, version).ok_or_else(|| {
            Failure::refused(format!(
                "a first result is kept as '{outcome}', which this build does not know"
            ))
        })
    })
    .transpose()
}

/// Keep `result` under `identity` in `connection`; the caller found none kept there.
fn keep_first_in(
    connection: &Connection,
    identity: &Identity<'_>,
    result: &PutIf,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached(
            "INSERT INTO kv_first_results (session, incarnation, invoke, start, outcome, version) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute((
            identity.session,
            identity.kept_incarnation(),
            identity.invoke,
            identity.start,
            result.outcome(),
            result.version(),
        ))?;
    Ok(())
}

/// The requests of outbound exchanges, in the same file as the sessions, so that a removal of a
/// session deletes its identities' requests in its transaction, and the write that leaves the entry
/// of a journal the ones a call for it kept. An invocation's are kept in `exchange_requests`, its
/// result in `invocation_results`, and a call's made for an entry in `fact_requests`.
impl ExchangeStore for SqliteStore {
    fn keep_request(
        &self,
        identity: &OperationIdentity<'_>,
        under: Option<HeldLease<'_>>,
        request: &KeptRequest,
    ) -> Result<Keeping, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if !self.admits_keep(&transaction, under)? {
            return Ok(Keeping::Superseded);
        }
        if let Some(held) = kept_request_of(&transaction, identity)? {
            return Ok(Keeping::Held(held));
        }
        match identity {
            OperationIdentity::Invocation(identity) => {
                insert_request(&transaction, identity, request)?;
            }
            OperationIdentity::Fact(fact) => {
                transaction
                    .prepare_cached(
                        "INSERT INTO fact_requests \
                     (store, position, machine, seam, operation, request, kept_ms) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    )?
                    .execute((
                        fact.store,
                        fact.position,
                        fact.machine,
                        fact.seam,
                        fact.operation,
                        &request.request,
                        request.kept_ms,
                    ))?;
            }
        }
        transaction.commit()?;
        Ok(Keeping::Kept)
    }

    fn keep_request_holding(
        &self,
        identity: &Identity<'_>,
        under: Option<HeldLease<'_>>,
        request: &KeptRequest,
        blobs: &[Address],
    ) -> Result<Keeping, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if !self.admits_keep(&transaction, under)? {
            return Ok(Keeping::Superseded);
        }
        let operation = OperationIdentity::Invocation(*identity);
        if let Some(held) = kept_request_of(&transaction, &operation)? {
            return Ok(Keeping::Held(held));
        }
        insert_request(&transaction, identity, request)?;
        carry_kept(&transaction, identity, blobs)?;
        transaction.commit()?;
        Ok(Keeping::Kept)
    }

    fn keep_result(
        &self,
        identity: &Identity<'_>,
        under: Option<HeldLease<'_>>,
        result: &[u8],
        blobs: &[Address],
    ) -> Result<KeepingResult, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if !self.admits_keep(&transaction, under)? {
            return Ok(KeepingResult::Superseded);
        }
        if let Some(held) = kept_result_of(&transaction, identity)? {
            return Ok(KeepingResult::Held(held));
        }
        transaction
            .prepare_cached(
                "INSERT INTO invocation_results (session, incarnation, invoke, start, result) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute((
                identity.session,
                identity.kept_incarnation(),
                identity.invoke,
                identity.start,
                result,
            ))?;
        carry_kept(&transaction, identity, blobs)?;
        transaction.commit()?;
        Ok(KeepingResult::Kept)
    }

    fn kept_result(&self, identity: &Identity<'_>) -> Result<Option<Vec<u8>>, Failure> {
        let connection = self.reading()?;
        Ok(kept_result_of(&connection, identity)?)
    }

    fn results_after(
        &self,
        after: Option<&KeptIdentity>,
        limit: usize,
    ) -> Result<Vec<(KeptIdentity, Vec<u8>)>, Failure> {
        let after = match after.map(KeptIdentity::identity) {
            None => None,
            Some(OperationIdentity::Invocation(identity)) => Some(identity),
            // A fact's identity is after every invocation's.
            Some(OperationIdentity::Fact(_)) => return Ok(Vec::new()),
        };
        let connection = self.reading()?;
        let results = ("invocation_results", "result");
        invocations_after(&connection, results, after.as_ref(), limit, |row| {
            row.get(4)
        })
    }

    fn reseal_result(
        &self,
        identity: &Identity<'_>,
        held: &[u8],
        result: &[u8],
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE invocation_results SET result = ?5 \
                 WHERE session = ?1 AND incarnation = ?2 AND invoke = ?3 AND start = ?4 \
                 AND result = ?6",
            )?
            .execute((
                identity.session,
                identity.kept_incarnation(),
                identity.invoke,
                identity.start,
                result,
                held,
            ))?;
        transaction.commit()?;
        Ok(changed == 1)
    }

    fn kept_request(
        &self,
        identity: &OperationIdentity<'_>,
    ) -> Result<Option<KeptRequest>, Failure> {
        let connection = self.reading()?;
        kept_request_of(&connection, identity)
    }

    fn requests_after(
        &self,
        after: Option<&KeptIdentity>,
        limit: usize,
    ) -> Result<Vec<(KeptIdentity, KeptRequest)>, Failure> {
        let connection = self.reading()?;
        // The invocations come first, and the facts' after the last of them.
        let (mut page, fact) = match after.map(KeptIdentity::identity) {
            None => (requests_of_invocations(&connection, None, limit)?, None),
            Some(OperationIdentity::Invocation(identity)) => (
                requests_of_invocations(&connection, Some(&identity), limit)?,
                None,
            ),
            Some(OperationIdentity::Fact(fact)) => (Vec::new(), Some(fact)),
        };
        let left = limit - page.len();
        if left > 0 {
            page.extend(facts_after(&connection, fact.as_ref(), left)?);
        }
        Ok(page)
    }

    fn reseal_request(
        &self,
        identity: &OperationIdentity<'_>,
        held: &[u8],
        request: &[u8],
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = match identity {
            OperationIdentity::Invocation(identity) => transaction
                .prepare_cached(
                    "UPDATE exchange_requests SET request = ?5 \
                     WHERE session = ?1 AND incarnation = ?2 AND invoke = ?3 AND start = ?4 \
                     AND request = ?6",
                )?
                .execute((
                    identity.session,
                    identity.kept_incarnation(),
                    identity.invoke,
                    identity.start,
                    request,
                    held,
                ))?,
            OperationIdentity::Fact(fact) => transaction
                .prepare_cached(
                    "UPDATE fact_requests SET request = ?6 \
                     WHERE store = ?1 AND position = ?2 AND machine = ?3 AND seam = ?4 \
                     AND operation = ?5 AND request = ?7",
                )?
                .execute((
                    fact.store,
                    fact.position,
                    fact.machine,
                    fact.seam,
                    fact.operation,
                    request,
                    held,
                ))?,
        };
        transaction.commit()?;
        Ok(changed == 1)
    }
}

/// Delete what `connection` keeps under `identity`: its request, and an invocation's result and
/// grants.
fn delete_operation(
    connection: &Connection,
    identity: &OperationIdentity<'_>,
) -> rusqlite::Result<()> {
    match identity {
        OperationIdentity::Invocation(identity) => {
            for delete in [
                "DELETE FROM exchange_requests \
                 WHERE session = ?1 AND incarnation = ?2 AND invoke = ?3 AND start = ?4",
                "DELETE FROM invocation_results \
                 WHERE session = ?1 AND incarnation = ?2 AND invoke = ?3 AND start = ?4",
            ] {
                connection.prepare_cached(delete)?.execute((
                    identity.session,
                    identity.kept_incarnation(),
                    identity.invoke,
                    identity.start,
                ))?;
            }
            let holder = invocation(identity);
            blobs::put_down(connection, HolderKind::Invocation, &holder, &holder)?;
        }
        OperationIdentity::Fact(fact) => {
            connection
                .prepare_cached(
                    "DELETE FROM fact_requests \
                 WHERE store = ?1 AND position = ?2 AND machine = ?3 AND seam = ?4 \
                 AND operation = ?5",
                )?
                .execute((
                    fact.store,
                    fact.position,
                    fact.machine,
                    fact.seam,
                    fact.operation,
                ))?;
        }
    }
    Ok(())
}

/// Give the invocation `identity` its grants of `blobs`, which something `connection` keeps under it
/// names, or refuse, where the store keeps no blob at one.
fn carry_kept(
    connection: &Connection,
    identity: &Identity<'_>,
    blobs: &[Address],
) -> Result<(), Failure> {
    blobs::carry(
        connection,
        HolderKind::Invocation,
        &invocation(identity),
        blobs,
    )
}

/// Keep `request` under `identity`, under which `connection` keeps none.
fn insert_request(
    connection: &Connection,
    identity: &Identity<'_>,
    request: &KeptRequest,
) -> rusqlite::Result<()> {
    connection
        .prepare_cached(
            "INSERT INTO exchange_requests \
             (session, incarnation, invoke, start, request, kept_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute((
            identity.session,
            identity.kept_incarnation(),
            identity.invoke,
            identity.start,
            &request.request,
            request.kept_ms,
        ))?;
    Ok(())
}

/// The result `connection` keeps under `identity`, if it keeps one.
fn kept_result_of(
    connection: &Connection,
    identity: &Identity<'_>,
) -> rusqlite::Result<Option<Vec<u8>>> {
    connection
        .prepare_cached(
            "SELECT result FROM invocation_results \
             WHERE session = ?1 AND incarnation = ?2 AND invoke = ?3 AND start = ?4",
        )?
        .query_row(
            (
                identity.session,
                identity.kept_incarnation(),
                identity.invoke,
                identity.start,
            ),
            |row| row.get(0),
        )
        .optional()
}

/// The identity of a row a listing reads: the session, the incarnation (empty for none), the invoke
/// id and the start, its first four columns.
type NamedRow = (String, Vec<u8>, String, u64);

/// At most `limit` of the rows `connection` keeps for invocations in `table`, in the order of their
/// identities, each after `after` when it is given, with what `read` reads of `columns`, which
/// follow the identity's four.
fn invocations_after<T>(
    connection: &Connection,
    (table, columns): (&str, &str),
    after: Option<&Identity<'_>>,
    limit: usize,
    read: impl Fn(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<(KeptIdentity, T)>, Failure> {
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<(NamedRow, T)> {
        let named = (row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?);
        Ok((named, read(row)?))
    };
    let listed = format!("SELECT session, incarnation, invoke, start, {columns} FROM {table}");
    let rows: Vec<(NamedRow, T)> = match after {
        None => connection
            .prepare_cached(&format!(
                "{listed} ORDER BY session, incarnation, invoke, start LIMIT ?1"
            ))?
            .query_map((limit,), row)?
            .collect::<rusqlite::Result<_>>()?,
        // The identities after `after` in the order of the key, written out rather than as a
        // row value, which the SQLite this store links from 3.14 does not read.
        Some(after) => connection
            .prepare_cached(&format!(
                "{listed} WHERE session > ?1 OR (session = ?1 AND (incarnation > ?2 \
                     OR (incarnation = ?2 AND (invoke > ?3 \
                         OR (invoke = ?3 AND start > ?4))))) \
                 ORDER BY session, incarnation, invoke, start LIMIT ?5"
            ))?
            .query_map(
                (
                    after.session,
                    after.kept_incarnation(),
                    after.invoke,
                    after.start,
                    limit,
                ),
                row,
            )?
            .collect::<rusqlite::Result<_>>()?,
    };
    rows.into_iter()
        .map(|((session, incarnation, invoke, start), kept)| {
            let incarnation = if incarnation.is_empty() {
                None
            } else {
                Some(<[u8; 16]>::try_from(incarnation.as_slice()).map_err(|_| {
                    Failure::refused("a kept request names an incarnation that is not 16 bytes")
                })?)
            };
            let identity = KeptIdentity::Invocation {
                session,
                incarnation,
                invoke,
                start,
            };
            Ok((identity, kept))
        })
        .collect()
}

/// The requests of [`invocations_after`].
fn requests_of_invocations(
    connection: &Connection,
    after: Option<&Identity<'_>>,
    limit: usize,
) -> Result<Vec<(KeptIdentity, KeptRequest)>, Failure> {
    let requests = ("exchange_requests", "request, kept_ms");
    invocations_after(connection, requests, after, limit, |row| {
        Ok(KeptRequest {
            request: row.get(4)?,
            kept_ms: row.get(5)?,
        })
    })
}

/// A row of `fact_requests` as a listing reads it.
fn fact_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<(KeptIdentity, KeptRequest)> {
    Ok((
        KeptIdentity::Fact {
            store: row.get(0)?,
            position: row.get(1)?,
            machine: row.get(2)?,
            seam: row.get(3)?,
            operation: row.get(4)?,
        },
        KeptRequest {
            request: row.get(5)?,
            kept_ms: row.get(6)?,
        },
    ))
}

/// At most `limit` of the requests `connection` keeps for calls made for entries of a journal, in
/// the order of their identities, each after `after` when it is given.
fn facts_after(
    connection: &Connection,
    after: Option<&FactIdentity<'_>>,
    limit: usize,
) -> Result<Vec<(KeptIdentity, KeptRequest)>, Failure> {
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let rows: Vec<(KeptIdentity, KeptRequest)> = match after {
        None => connection
            .prepare_cached(
                "SELECT store, position, machine, seam, operation, request, kept_ms \
                 FROM fact_requests \
                 ORDER BY store, position, machine, seam, operation LIMIT ?1",
            )?
            .query_map((limit,), fact_row)?
            .collect::<rusqlite::Result<_>>()?,
        // Written out rather than as a row value, as in `invocations_after`.
        Some(after) => connection
            .prepare_cached(
                "SELECT store, position, machine, seam, operation, request, kept_ms \
                 FROM fact_requests \
                 WHERE store > ?1 OR (store = ?1 AND (position > ?2 \
                     OR (position = ?2 AND (machine > ?3 \
                         OR (machine = ?3 AND (seam > ?4 \
                             OR (seam = ?4 AND operation > ?5))))))) \
                 ORDER BY store, position, machine, seam, operation LIMIT ?6",
            )?
            .query_map(
                (
                    after.store,
                    after.position,
                    after.machine,
                    after.seam,
                    after.operation,
                    limit,
                ),
                fact_row,
            )?
            .collect::<rusqlite::Result<_>>()?,
    };
    Ok(rows)
}

/// The request `connection` keeps under `identity`, if it keeps one.
fn kept_request_of(
    connection: &Connection,
    identity: &OperationIdentity<'_>,
) -> Result<Option<KeptRequest>, Failure> {
    Ok(match identity {
        OperationIdentity::Invocation(identity) => connection
            .prepare_cached(
                "SELECT request, kept_ms FROM exchange_requests \
                 WHERE session = ?1 AND incarnation = ?2 AND invoke = ?3 AND start = ?4",
            )?
            .query_row(
                (
                    identity.session,
                    identity.kept_incarnation(),
                    identity.invoke,
                    identity.start,
                ),
                request_row,
            )
            .optional()?,
        OperationIdentity::Fact(fact) => connection
            .prepare_cached(
                "SELECT request, kept_ms FROM fact_requests \
                 WHERE store = ?1 AND position = ?2 AND machine = ?3 AND seam = ?4 \
                 AND operation = ?5",
            )?
            .query_row(
                (
                    fact.store,
                    fact.position,
                    fact.machine,
                    fact.seam,
                    fact.operation,
                ),
                request_row,
            )
            .optional()?,
    })
}

/// The request a row of either table holds, read as its bytes and the moment it was kept.
fn request_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeptRequest> {
    Ok(KeptRequest {
        request: row.get(0)?,
        kept_ms: row.get(1)?,
    })
}

/// The credentials of outbound exchanges (module [`crate::outbound_credentials`]), each row's
/// generation a number of the store's counter, so a row provisioned again after its removal does
/// not take a generation it had.
impl OutboundCredentialStore for SqliteStore {
    fn provision_outbound(&self, name: &str, secrets: &[u8]) -> Result<u64, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let generation = provision(&transaction, name, secrets)?;
        transaction.commit()?;
        Ok(generation)
    }

    fn provision_outbound_first(&self, name: &str, secrets: &[u8]) -> Result<Option<u64>, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if outbound_credential_of(&transaction, name)?.is_some() {
            return Ok(None);
        }
        let generation = provision(&transaction, name, secrets)?;
        transaction.commit()?;
        Ok(Some(generation))
    }

    fn outbound_credential(&self, name: &str) -> Result<Option<OutboundCredentialRow>, Failure> {
        let connection = self.reading()?;
        outbound_credential_of(&connection, name)
    }

    fn write_outbound(
        &self,
        name: &str,
        read: u64,
        write: &OutboundWrite,
    ) -> Result<OutboundWritten, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        match outbound_credential_of(&transaction, name)? {
            None => return Ok(OutboundWritten::Gone),
            Some(row) if row.generation != read => return Ok(OutboundWritten::Moved(row)),
            Some(_) => (),
        }
        let generation = next_number(&transaction)?;
        transaction
            .prepare_cached(
                "UPDATE outbound_credentials SET secrets = COALESCE(?2, secrets), \
                 expires_ms = ?3, claimed_until_ms = ?4, generation = ?5 WHERE name = ?1",
            )?
            .execute((
                name,
                write.secrets.as_deref(),
                moment(write.expires_ms),
                moment(write.claimed_until_ms),
                generation,
            ))?;
        transaction.commit()?;
        Ok(OutboundWritten::Written { generation })
    }

    fn remove_outbound(&self, name: &str) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let removed = transaction
            .prepare_cached("DELETE FROM outbound_credentials WHERE name = ?1")?
            .execute((name,))?;
        transaction.commit()?;
        Ok(removed == 1)
    }

    fn outbound_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<OutboundCredentialRow>, Failure> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let connection = self.reading()?;
        let rows: Vec<OutboundCredentialRow> = match after {
            None => connection
                .prepare_cached(
                    "SELECT name, secrets, expires_ms, claimed_until_ms, generation \
                     FROM outbound_credentials ORDER BY name LIMIT ?1",
                )?
                .query_map((limit,), outbound_row)?
                .collect::<rusqlite::Result<_>>()?,
            Some(after) => connection
                .prepare_cached(
                    "SELECT name, secrets, expires_ms, claimed_until_ms, generation \
                     FROM outbound_credentials WHERE name > ?1 ORDER BY name LIMIT ?2",
                )?
                .query_map((after, limit), outbound_row)?
                .collect::<rusqlite::Result<_>>()?,
        };
        Ok(rows)
    }

    fn reseal_outbound(&self, name: &str, held: &[u8], secrets: &[u8]) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE outbound_credentials SET secrets = ?3 WHERE name = ?1 AND secrets = ?2",
            )?
            .execute((name, held, secrets))?;
        transaction.commit()?;
        Ok(changed == 1)
    }
}

/// A row of `outbound_credentials`.
fn outbound_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<OutboundCredentialRow> {
    Ok(OutboundCredentialRow {
        name: row.get(0)?,
        secrets: row.get(1)?,
        expires_ms: row.get(2)?,
        claimed_until_ms: row.get(3)?,
        generation: row.get(4)?,
    })
}

/// Write the credential `name` with `secrets` in `connection`, whatever its row held, no access token
/// and no claim: the generation it is written at.
fn provision(connection: &Connection, name: &str, secrets: &[u8]) -> Result<u64, Failure> {
    let generation = next_number(connection)?;
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO outbound_credentials \
             (name, secrets, expires_ms, claimed_until_ms, generation) \
             VALUES (?1, ?2, 0, 0, ?3)",
        )?
        .execute((name, secrets, generation))?;
    Ok(generation)
}

/// The row of the credential `name` in `connection`, if it holds one.
fn outbound_credential_of(
    connection: &Connection,
    name: &str,
) -> Result<Option<OutboundCredentialRow>, Failure> {
    Ok(connection
        .prepare_cached(
            "SELECT name, secrets, expires_ms, claimed_until_ms, generation \
             FROM outbound_credentials WHERE name = ?1",
        )?
        .query_row((name,), outbound_row)
        .optional()?)
}

/// The members, in the same file as the sessions, so that a write made under an incarnation is
/// judged against them in its own transaction.
impl MembershipStore for SqliteStore {
    fn offer_as(
        &self,
        member: &str,
        join: &Join<'_>,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Joined, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let held = member_of(&transaction, member)?;
        let offer = offer_of(&transaction, member)?;
        let credential = match judge::join(held.as_ref(), offer.as_ref(), join, now_ms) {
            JoinJudged::Again(offered) => return Ok(Joined::Offered(offered)),
            JoinJudged::Held => return Ok(Joined::Held),
            JoinJudged::Offer { credential } => credential,
        };
        let offered = Offered {
            incarnation: next_number(&transaction)?,
            expires_ms: rules::expiry(now_ms, ttl_ms),
        };
        transaction
            .prepare_cached(
                "INSERT OR REPLACE INTO member_offers \
                 (member, incarnation, nonce, expires_ms, proof, credential, offered_ms, fresh) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?
            .execute((
                member,
                offered.incarnation,
                join.nonce,
                offered.expires_ms,
                join.joining.awaits_a_proof(),
                credential,
                moment(now_ms),
                join.joining == Joining::FreshProof,
            ))?;
        transaction.commit()?;
        Ok(Joined::Offered(offered))
    }

    fn admit_as(
        &self,
        member: &str,
        exchange: &Exchange<'_>,
        terms: Terms,
        now_ms: u64,
    ) -> Result<Admission, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let held = member_of(&transaction, member)?;
        let offered = offer_of(&transaction, member)?;
        let others: i64 = transaction
            .prepare_cached("SELECT count(*) FROM members WHERE ends_ms > ?1 AND member <> ?2")?
            .query_row((moment(now_ms), member), |row| row.get(0))?;
        let judged = judge::admit(
            held.as_ref(),
            offered.as_ref(),
            u64::try_from(others).unwrap_or(0),
            exchange,
            terms,
            now_ms,
        );
        let undelivered = match &judged {
            Judged::Renew { member: renewed } => {
                put_member(&transaction, member, renewed)?;
                Vec::new()
            }
            Judged::Confirm {
                member: confirmed,
                ended,
            } => {
                put_member(&transaction, member, confirmed)?;
                transaction
                    .prepare_cached("DELETE FROM member_offers WHERE member = ?1")?
                    .execute((member,))?;
                if let Some(ended) = ended {
                    end_subscriptions(&transaction, *ended)?;
                }
                end_outbox(&transaction, member)?
            }
            Judged::Refuse(_) => Vec::new(),
        };
        transaction.commit()?;
        Ok(judged.admission(&undelivered))
    }

    fn judge_offer(
        &self,
        member: &str,
        incarnation: u64,
        most: u32,
        now_ms: u64,
    ) -> Result<Judging, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let offer = offer_of(&transaction, member)?;
        let judged = judge::one_more_proof(offer.as_ref(), incarnation, most, now_ms);
        match judged {
            OfferJudged::Count { number, .. } => {
                transaction
                    .prepare_cached("UPDATE member_offers SET judged = ?2 WHERE member = ?1")?
                    .execute((member, number))?;
            }
            OfferJudged::End => {
                transaction
                    .prepare_cached("DELETE FROM member_offers WHERE member = ?1")?
                    .execute((member,))?;
            }
            OfferJudged::Nothing => {}
        }
        transaction.commit()?;
        Ok(judged.judging())
    }

    fn membership(&self, member: &str) -> Result<Membership, Failure> {
        let connection = self.reading()?;
        Ok(Membership {
            member: member_of(&connection, member)?,
            offer: offer_of(&connection, member)?,
        })
    }

    fn end_expired(&self, before_ms: u64, limit: usize) -> Result<Vec<Ended>, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let most = i64::try_from(limit).unwrap_or(i64::MAX);
        let ran_out = {
            let mut statement = transaction.prepare_cached(
                "SELECT member, incarnation FROM members WHERE ends_ms <= ?1 \
                 ORDER BY ends_ms, member LIMIT ?2",
            )?;
            let rows = statement.query_map((moment(before_ms), most), |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?;
            rows.collect::<rusqlite::Result<Vec<(String, u64)>>>()?
        };
        let mut ended: Vec<Ended> = Vec::with_capacity(ran_out.len());
        let mut let_go = 0;
        for (name, incarnation) in ran_out {
            if let_go >= limit {
                break;
            }
            let gone = end_member(&transaction, name, incarnation)?;
            let_go += gone.undelivered.len();
            ended.push(gone);
        }
        transaction
            .prepare_cached(
                "DELETE FROM member_offers WHERE member IN (SELECT member FROM member_offers \
                 WHERE expires_ms <= ?1 ORDER BY expires_ms, member LIMIT ?2)",
            )?
            .execute((moment(before_ms), most))?;
        transaction.commit()?;
        Ok(ended)
    }

    fn end_revoked(&self, revocation: Revocation<'_>) -> Result<Vec<RevokedMember>, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        withdraw_in(&transaction, &revocation)?;
        let ended = revoke_in(&transaction, &revocation)?;
        transaction.commit()?;
        Ok(ended)
    }

    fn renew_delegation(
        &self,
        member: &str,
        incarnation: u64,
        person: PersonKey<'_>,
        until_ms: u64,
        now_ms: u64,
    ) -> Result<Renewal, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let (renewal, renewed) = judge::renew(
            member_of(&transaction, member)?.as_ref(),
            incarnation,
            person,
            until_ms,
            now_ms,
        );
        if let Some(renewed) = renewed {
            put_member(&transaction, member, &renewed)?;
        }
        transaction.commit()?;
        Ok(renewal)
    }

    fn delegated_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        let connection = self.reading()?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        // A name is TEXT compared by the BINARY collation, which is the order of its UTF-8 bytes.
        let listed = match after {
            Some(after) => {
                let mut statement = connection.prepare_cached(
                    "SELECT member FROM members WHERE person_subject IS NOT NULL AND member > ?1 \
                     ORDER BY member LIMIT ?2",
                )?;
                let rows = statement.query_map((after, limit), |row| row.get(0))?;
                rows.collect::<rusqlite::Result<Vec<String>>>()?
            }
            None => {
                let mut statement = connection.prepare_cached(
                    "SELECT member FROM members WHERE person_subject IS NOT NULL \
                     ORDER BY member LIMIT ?1",
                )?;
                let rows = statement.query_map((limit,), |row| row.get(0))?;
                rows.collect::<rusqlite::Result<Vec<String>>>()?
            }
        };
        Ok(listed)
    }

    fn reseal_delegation(
        &self,
        member: &str,
        incarnation: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let replaced = transaction
            .prepare_cached(
                "UPDATE members SET person_sealed = ?4 WHERE member = ?1 AND incarnation = ?2 \
                 AND person_subject IS NOT NULL AND person_sealed = ?3",
            )?
            .execute((member, incarnation, held, sealed))?;
        transaction.commit()?;
        Ok(replaced == 1)
    }

    fn credential_entry(&self, credential: &str) -> String {
        credential.to_string()
    }

    fn settle(&self, settling: &[Settling<'_>]) -> Result<Settlement, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let mut replaced = false;
        for settling in settling {
            let held = settled_value(&transaction, settling.name)?;
            let relied_on = relies_on(&transaction, held.as_ref(), settling)?;
            match settled_rules::settle(held.as_ref(), settling, relied_on) {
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
            transaction
                .prepare_cached(
                    "INSERT OR REPLACE INTO settled_values (name, value) VALUES (?1, ?2)",
                )?
                .execute((settling.name, settling.value))?;
            let mut settled_for = transaction.prepare_cached(
                "INSERT OR IGNORE INTO settled_machines (name, machine) VALUES (?1, ?2)",
            )?;
            for machine in settling.machines {
                settled_for.execute((settling.name, machine))?;
            }
        }
        let ended = if replaced {
            end_the_proved(&transaction)?
        } else {
            Vec::new()
        };
        transaction.commit()?;
        Ok(Settlement::Kept { ended })
    }

    fn keep_address_secret(&self, drawn: &[u8]) -> Result<AddressSecret, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if let Some(held) = address_secret_of(&transaction)? {
            return Ok(AddressSecret {
                secret: held,
                ended: Vec::new(),
            });
        }
        transaction
            .prepare_cached("INSERT INTO address_secret (id, secret) VALUES (0, ?1)")?
            .execute((drawn,))?;
        let ended = end_each(
            &transaction,
            "SELECT member FROM members ORDER BY member",
            judge::addressed_before,
        )?;
        transaction.commit()?;
        Ok(AddressSecret {
            secret: drawn.to_vec(),
            ended,
        })
    }

    fn address_secret(&self) -> Result<Option<Vec<u8>>, Failure> {
        let connection = self.reading()?;
        Ok(address_secret_of(&connection)?)
    }

    fn reseal_address_secret(&self, held: &[u8], sealed: &[u8]) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let replaced = transaction
            .prepare_cached("UPDATE address_secret SET secret = ?2 WHERE id = 0 AND secret = ?1")?
            .execute((held, sealed))?;
        transaction.commit()?;
        Ok(replaced == 1)
    }
}

impl KvStore for SqliteStore {
    fn get(&self, key: &str) -> Result<Option<KvEntry>, Failure> {
        let connection = self.reading()?;
        Ok(value_of(&connection, key)?)
    }

    fn put(&self, key: &str, value: &[u8], quota: Option<u64>) -> Result<Put, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let replaced = value_of(&transaction, key)?.is_some();
        if values_over_quota(&transaction, replaced, quota)? {
            return Ok(Put::OverQuota);
        }
        let version = write_value(&transaction, key, value)?;
        transaction.commit()?;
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
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if let Some(identity) = identity {
            if let Some(first) = first_result_of(&transaction, identity)? {
                return Ok(first);
            }
        }
        let held = value_of(&transaction, key)?;
        let current = held.as_ref().map_or(0, |entry| entry.version);
        let result = if !kv_rules::matches(expected, current) {
            PutIf::Unwritten { version: current }
        } else if values_over_quota(&transaction, held.is_some(), quota)? {
            PutIf::OverQuota
        } else {
            PutIf::Written {
                version: write_value(&transaction, key, value)?,
            }
        };
        if let Some(identity) = identity {
            keep_first_in(&transaction, identity, &result)?;
        }
        transaction.commit()?;
        Ok(result)
    }

    fn delete(&self, key: &str) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let removed = transaction
            .prepare_cached("DELETE FROM kv_values WHERE key = ?1")?
            .execute((key,))?;
        if removed == 1 {
            next_value_number(&transaction)?;
        }
        transaction.commit()?;
        Ok(removed == 1)
    }

    fn next_key(&self, after: &str, prefix: &str) -> Result<Option<String>, Failure> {
        // A key is TEXT compared by the BINARY collation, which is the order of its UTF-8 bytes;
        // the keys with the prefix are contiguous in it, so the walk starts at the later of the
        // prefix and `after` and the first key it meets answers or ends it.
        let connection = self.reading()?;
        let found: Option<String> = if after.is_empty() || after < prefix {
            connection
                .prepare_cached("SELECT key FROM kv_values WHERE key >= ?1 ORDER BY key LIMIT 1")?
                .query_row((prefix,), |row| row.get(0))
                .optional()?
        } else {
            connection
                .prepare_cached("SELECT key FROM kv_values WHERE key > ?1 ORDER BY key LIMIT 1")?
                .query_row((after,), |row| row.get(0))
                .optional()?
        };
        Ok(found.filter(|key| kv_rules::walks_to(key, after, prefix)))
    }

    fn entries_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<(String, KvEntry)>, Failure> {
        let connection = self.reading()?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let entry = |row: &rusqlite::Row<'_>| -> rusqlite::Result<(String, KvEntry)> {
            Ok((
                row.get(0)?,
                KvEntry {
                    value: row.get(1)?,
                    version: row.get(2)?,
                },
            ))
        };
        let listed = match after {
            Some(after) => {
                let mut statement = connection.prepare_cached(
                    "SELECT key, value, version FROM kv_values WHERE key > ?1 \
                     ORDER BY key LIMIT ?2",
                )?;
                let rows = statement.query_map((after, limit), entry)?;
                rows.collect::<rusqlite::Result<Vec<(String, KvEntry)>>>()?
            }
            None => {
                let mut statement = connection.prepare_cached(
                    "SELECT key, value, version FROM kv_values ORDER BY key LIMIT ?1",
                )?;
                let rows = statement.query_map((limit,), entry)?;
                rows.collect::<rusqlite::Result<Vec<(String, KvEntry)>>>()?
            }
        };
        Ok(listed)
    }

    fn first_result(&self, identity: &Identity<'_>) -> Result<Option<PutIf>, Failure> {
        let connection = self.reading()?;
        first_result_of(&connection, identity)
    }

    fn keep_first(&self, identity: &Identity<'_>, result: &PutIf) -> Result<PutIf, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if let Some(first) = first_result_of(&transaction, identity)? {
            return Ok(first);
        }
        keep_first_in(&transaction, identity, result)?;
        transaction.commit()?;
        Ok(result.clone())
    }

    fn reseal(&self, key: &str, held: &[u8], value: &[u8]) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached("UPDATE kv_values SET value = ?3 WHERE key = ?1 AND value = ?2")?
            .execute((key, held, value))?;
        transaction.commit()?;
        Ok(changed == 1)
    }
}

/// A chain as a column holds it, refused when it is not [`CHAIN_BYTES`] long: a row this build did
/// not write.
fn chain_of(column: Vec<u8>) -> Result<Chain, Failure> {
    Chain::try_from(column.as_slice()).map_err(|_| {
        Failure::refused(format!(
            "an audit chain is {} bytes, not {CHAIN_BYTES}",
            column.len()
        ))
    })
}

/// The head of `stream` in `connection`.
fn audit_head_of(connection: &Connection, stream: &str) -> Result<AuditHead, Failure> {
    let held: Option<(u64, Vec<u8>)> = connection
        .prepare_cached("SELECT sequence, chain FROM audit_heads WHERE stream = ?1")?
        .query_row((stream,), |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    match held {
        None => Ok(AuditHead::EMPTY),
        Some((sequence, chain)) => Ok(AuditHead {
            sequence,
            chain: chain_of(chain)?,
        }),
    }
}

/// The sequence `connection` keeps for `identity`, if it keeps one.
fn audit_first_of(
    connection: &Connection,
    identity: &Identity<'_>,
) -> rusqlite::Result<Option<u64>> {
    connection
        .prepare_cached(
            "SELECT sequence FROM audit_identities \
             WHERE session = ?1 AND incarnation = ?2 AND invoke = ?3 AND start = ?4",
        )?
        .query_row(
            (
                identity.session,
                identity.kept_incarnation(),
                identity.invoke,
                identity.start,
            ),
            |row| row.get(0),
        )
        .optional()
}

/// The columns of an audit row as SQLite gives them, before its chain is read.
type AuditColumns = (String, u64, u64, Vec<u8>, Vec<u8>);

/// The columns of a checkpoint as SQLite gives them, before its chain is read.
type CheckpointColumns = (String, u64, Vec<u8>, Vec<u8>);

impl AuditStore for SqliteStore {
    fn audit_head(&self, stream: &str) -> Result<AuditHead, Failure> {
        let connection = self.reading()?;
        audit_head_of(&connection, stream)
    }

    fn audit_append(
        &self,
        row: &AuditRow,
        checkpoint: Option<&[u8]>,
        identity: Option<&Identity<'_>>,
    ) -> Result<AuditAppend, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if let Some(identity) = identity {
            if let Some(sequence) = audit_first_of(&transaction, identity)? {
                return Ok(AuditAppend::Repeated { sequence });
            }
        }
        let head = audit_head_of(&transaction, &row.stream)?;
        if let Err(moved) = audit_rules::follows(&head, row) {
            return Ok(moved);
        }
        transaction
            .prepare_cached(
                "INSERT OR REPLACE INTO audit_heads (stream, sequence, chain) VALUES (?1, ?2, ?3)",
            )?
            .execute((&row.stream, row.sequence, &row.chain[..]))?;
        transaction
            .prepare_cached(
                "INSERT INTO audit_rows (stream, sequence, at_ms, entry, chain) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute((
                &row.stream,
                row.sequence,
                moment(row.at_ms),
                &row.entry,
                &row.chain[..],
            ))?;
        if let Some(signature) = checkpoint {
            transaction
                .prepare_cached(
                    "INSERT INTO audit_checkpoints (stream, sequence, chain, signature) \
                     VALUES (?1, ?2, ?3, ?4)",
                )?
                .execute((&row.stream, row.sequence, &row.chain[..], signature))?;
        }
        if let Some(identity) = identity {
            transaction
                .prepare_cached(
                    "INSERT INTO audit_identities (session, incarnation, invoke, start, sequence) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )?
                .execute((
                    identity.session,
                    identity.kept_incarnation(),
                    identity.invoke,
                    identity.start,
                    row.sequence,
                ))?;
        }
        transaction.commit()?;
        Ok(AuditAppend::Appended)
    }

    fn audit_checkpoint(&self, checkpoint: &AuditCheckpoint) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let kept = transaction
            .prepare_cached(
                "INSERT OR IGNORE INTO audit_checkpoints (stream, sequence, chain, signature) \
                 VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute((
                &checkpoint.stream,
                checkpoint.sequence,
                &checkpoint.chain[..],
                &checkpoint.signature,
            ))?;
        transaction.commit()?;
        Ok(kept == 1)
    }

    fn audit_rows(&self, stream: &str, after: u64, limit: usize) -> Result<Vec<AuditRow>, Failure> {
        let connection = self.reading()?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        // A sequence past the largest signed 64-bit number is none SQLite holds.
        let Ok(after) = i64::try_from(after) else {
            return Ok(Vec::new());
        };
        let mut statement = connection.prepare_cached(
            "SELECT stream, sequence, at_ms, entry, chain FROM audit_rows \
             WHERE stream = ?1 AND sequence > ?2 ORDER BY sequence LIMIT ?3",
        )?;
        let columns = statement
            .query_map((stream, after, limit), |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<AuditColumns>>>()?;
        columns
            .into_iter()
            .map(|(stream, sequence, at_ms, entry, chain)| {
                Ok(AuditRow {
                    stream,
                    sequence,
                    at_ms,
                    entry,
                    chain: chain_of(chain)?,
                })
            })
            .collect()
    }

    fn audit_checkpoints(&self, stream: &str) -> Result<Vec<AuditCheckpoint>, Failure> {
        let connection = self.reading()?;
        let mut statement = connection.prepare_cached(
            "SELECT stream, sequence, chain, signature FROM audit_checkpoints \
             WHERE stream = ?1 ORDER BY sequence",
        )?;
        let columns = statement
            .query_map((stream,), |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })?
            .collect::<rusqlite::Result<Vec<CheckpointColumns>>>()?;
        columns
            .into_iter()
            .map(|(stream, sequence, chain, signature)| {
                Ok(AuditCheckpoint {
                    stream,
                    sequence,
                    chain: chain_of(chain)?,
                    signature,
                })
            })
            .collect()
    }

    fn audit_drop_through(&self, stream: &str, through: u64) -> Result<u64, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let anchored: i64 = transaction
            .prepare_cached(
                "SELECT count(*) FROM audit_checkpoints WHERE stream = ?1 AND sequence = ?2",
            )?
            .query_row((stream, through), |row| row.get(0))?;
        if anchored == 0 {
            return Err(Failure::refused(NoCheckpointAt {
                stream: stream.to_string(),
                sequence: through,
            }));
        }
        let removed = transaction
            .prepare_cached("DELETE FROM audit_rows WHERE stream = ?1 AND sequence <= ?2")?
            .execute((stream, through))?;
        transaction
            .prepare_cached("DELETE FROM audit_checkpoints WHERE stream = ?1 AND sequence < ?2")?
            .execute((stream, through))?;
        transaction.commit()?;
        Ok(u64::try_from(removed).unwrap_or(u64::MAX))
    }

    fn audit_first(&self, identity: &Identity<'_>) -> Result<Option<u64>, Failure> {
        let connection = self.reading()?;
        Ok(audit_first_of(&connection, identity)?)
    }

    fn audit_streams_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<String>, Failure> {
        let connection = self.reading()?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        // A stream is TEXT compared by the BINARY collation, which is the order of its UTF-8 bytes.
        let listed = match after {
            Some(after) => {
                let mut statement = connection.prepare_cached(
                    "SELECT stream FROM audit_heads WHERE stream > ?1 ORDER BY stream LIMIT ?2",
                )?;
                let rows = statement.query_map((after, limit), |row| row.get(0))?;
                rows.collect::<rusqlite::Result<Vec<String>>>()?
            }
            None => {
                let mut statement = connection
                    .prepare_cached("SELECT stream FROM audit_heads ORDER BY stream LIMIT ?1")?;
                let rows = statement.query_map((limit,), |row| row.get(0))?;
                rows.collect::<rusqlite::Result<Vec<String>>>()?
            }
        };
        Ok(listed)
    }

    fn audit_reseal_row(
        &self,
        stream: &str,
        sequence: u64,
        held: &[u8],
        entry: &[u8],
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE audit_rows SET entry = ?4 \
                 WHERE stream = ?1 AND sequence = ?2 AND entry = ?3",
            )?
            .execute((stream, sequence, held, entry))?;
        transaction.commit()?;
        Ok(changed == 1)
    }

    fn audit_reseal_checkpoint(
        &self,
        stream: &str,
        sequence: u64,
        held: &[u8],
        signature: &[u8],
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE audit_checkpoints SET signature = ?4 \
                 WHERE stream = ?1 AND sequence = ?2 AND signature = ?3",
            )?
            .execute((stream, sequence, held, signature))?;
        transaction.commit()?;
        Ok(changed == 1)
    }
}

/// Append the facts of `journal` to the stream of the session `key` at `now_ms`, in the transaction
/// (or the savepoint of one) `connection` holds.
fn journal_in(
    connection: &Connection,
    key: &str,
    journal: &Journal<'_>,
    now_ms: u64,
) -> Result<(), Failure> {
    if journal.facts.is_empty() {
        return Ok(());
    }
    let observed: bool = connection
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM journal_entries WHERE name = ?1 AND key IS NULL)",
        )?
        .query_row((journal.machine,), |row| row.get(0))?;
    if observed {
        return Err(Failure::refused(ObservedStream {
            name: journal.machine.to_string(),
        }));
    }
    let stream = Stream::Session {
        machine: journal.machine,
        key,
    };
    for fact in journal.facts {
        fact_in(connection, stream, None, &[], fact, now_ms)?;
    }
    Ok(())
}

/// What `observed` does at `now_ms`, in the transaction `connection` holds: refused as
/// [`Observed::admitted`] refuses it, then answered with the position of the entry its stream holds
/// for its origin id and version (ADR 0243, D3), an observation before it in the same transaction
/// among them, then refused when a machine of its stream's name has entries in the journal, and
/// otherwise appended.
fn observed_in(
    connection: &Connection,
    observed: &Observed<'_>,
    now_ms: u64,
) -> Result<Observation, Failure> {
    observed.admitted()?;
    let held: Option<u64> = connection
        .prepare_cached(
            "SELECT position FROM journal_entries \
             WHERE name = ?1 AND origin = ?2 AND version = ?3",
        )?
        .query_row((observed.name, observed.origin, observed.version), |row| {
            row.get(0)
        })
        .optional()?;
    if let Some(position) = held {
        return Ok(Observation::Repeated { position });
    }
    let sessions: bool = connection
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM journal_entries \
             WHERE name = ?1 AND key IS NOT NULL)",
        )?
        .query_row((observed.name,), |row| row.get(0))?;
    if sessions {
        return Err(Failure::refused(SessionsStream {
            name: observed.name.to_string(),
        }));
    }
    let position = fact_in(
        connection,
        Stream::Observed {
            name: observed.name,
        },
        Some(observed.origin),
        observed.version,
        &observed.fact,
        now_ms,
    )?;
    Ok(Observation::Kept { position })
}

/// Append `fact` to `stream`, observed under `origin` at `version` when it is an observed one, at
/// `now_ms`, in the transaction `connection` holds; the position it was given.
///
/// The position is given inside that transaction, which holds the database's one write lock from
/// its start to its end ([`begin`]): no other transaction gives one until this one has committed
/// or rolled back, and one that rolls back gives back what it took, which no reader saw. So
/// positions are committed in their own order and become visible in it, which is why the horizon
/// is the last one committed ([`journal_horizon_of`]).
fn fact_in(
    connection: &Connection,
    stream: Stream<'_>,
    origin: Option<&str>,
    version: &[u8],
    fact: &Fact<'_>,
    now_ms: u64,
) -> Result<u64, Failure> {
    let (issued, last_ms): (u64, u64) = connection
        .prepare_cached("SELECT issued, recorded_ms FROM journal_head WHERE id = 0")?
        .query_row([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let position = rules::next_position(issued)?;
    let recorded_ms = recorded(last_ms, now_ms);
    connection
        .prepare_cached("UPDATE journal_head SET issued = ?1, recorded_ms = ?2 WHERE id = 0")?
        .execute((position, recorded_ms))?;
    let data = fact.data.at(position)?;
    let (name, key) = stream_columns(stream);
    let actor = fact.actor;
    connection
        .prepare_cached(
            "INSERT INTO journal_entries (position, recorded_ms, name, key, origin, schema, \
             revision, valid_ms, holds_ms, data, actor_instance, actor_issuer, actor_subject, \
             actor_proved_ms, actor_method, version) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        )?
        .execute(rusqlite::params![
            position,
            recorded_ms,
            name,
            key,
            origin,
            fact.schema,
            fact.revision,
            fact.valid_ms,
            holds_from(fact.valid_ms, recorded_ms),
            &*data,
            actor.map(|actor| actor.instance),
            actor.map(|actor| actor.issuer),
            actor.map(|actor| actor.subject),
            actor.map(|actor| actor.proved_ms),
            actor.map(|actor| actor.method),
            version,
        ])?;
    // ADR 0116, D5: what the decision had read, in the order the write gave it.
    let mut read = connection.prepare_cached(
        "INSERT INTO journal_reads (position, n, journal, through) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (n, each) in (0_u64..).zip(fact.read) {
        read.execute((position, n, each.journal.as_str(), each.through))?;
    }
    blobs::carry(
        connection,
        HolderKind::JournalEntry,
        &journal_entry(position),
        fact.blobs,
    )?;
    Ok(position)
}

/// Give each of `entries` what its fact was decided having read (ADR 0116, D5), from the rows
/// layout 14 keeps of it, in the order its write gave them.
fn with_reads(connection: &Connection, entries: &mut [JournalEntry]) -> rusqlite::Result<()> {
    let mut statement = connection.prepare_cached(
        "SELECT journal, through FROM journal_reads WHERE position = ?1 ORDER BY n",
    )?;
    for entry in entries {
        entry.read = statement
            .query_map((entry.position,), |row| {
                Ok(Read {
                    journal: row.get(0)?,
                    through: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<Read>>>()?;
    }
    Ok(())
}

/// The journal's horizon in `connection`: the last position a committed transaction gave, since
/// this store writes one transaction at a time and gives a position inside it ([`fact_in`]), so
/// nothing can still appear at or below it. A read ([`ReadTransaction`]) is of one commit, so the
/// horizon it answers is the one its entries were read under.
fn journal_horizon_of(connection: &Connection) -> rusqlite::Result<u64> {
    let issued: u64 = connection
        .prepare_cached("SELECT issued FROM journal_head WHERE id = 0")?
        .query_row([], |row| row.get(0))?;
    Ok(rules::horizon(issued))
}

/// The columns `name` and `key` of the entries of `stream`.
fn stream_columns(stream: Stream<'_>) -> (&str, Option<&str>) {
    match stream {
        Stream::Session { machine, key } => (machine, Some(key)),
        Stream::Observed { name } => (name, None),
    }
}

/// An entry of the journal from its columns, read in the order `position, recorded_ms, name, key,
/// origin, schema, revision, valid_ms, data, actor_instance, actor_issuer, actor_subject,
/// actor_proved_ms, actor_method, version`.
fn journal_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<JournalEntry> {
    let name: String = row.get(2)?;
    let key: Option<String> = row.get(3)?;
    // An entry said for nobody has no instance, and none of the actor's columns.
    let instance: Option<String> = row.get(9)?;
    let actor = instance
        .map(|instance| {
            Ok::<_, rusqlite::Error>(ActorName {
                instance,
                person: Person {
                    issuer: row.get(10)?,
                    subject: row.get(11)?,
                    proved_ms: row.get(12)?,
                    method: row.get(13)?,
                },
            })
        })
        .transpose()?;
    Ok(JournalEntry {
        position: row.get(0)?,
        recorded_ms: row.get(1)?,
        stream: match key {
            Some(key) => StreamName::Session { machine: name, key },
            None => StreamName::Observed { name },
        },
        origin: row.get(4)?,
        version: row.get(14)?,
        schema: row.get(5)?,
        revision: row.get(6)?,
        valid_ms: row.get(7)?,
        actor,
        // Read apart, from the rows of `journal_reads` ([`with_reads`]).
        read: Vec::new(),
        data: row.get(8)?,
    })
}

impl JournalStore for SqliteStore {
    fn store_identity(&self) -> Result<String, Failure> {
        QueueStore::identity(self)
    }

    fn after(&self, position: u64, limit: usize) -> Result<JournalPage, Failure> {
        let connection = self.reading()?;
        let horizon = journal_horizon_of(&connection)?;
        // A cursor at the horizon or past it has nothing after it to read; the positions read are
        // at or below the horizon, so each is one SQLite holds.
        let Some(positions) = rules::readable(position, horizon) else {
            return Ok(JournalPage {
                entries: Vec::new(),
                horizon,
            });
        };
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut statement = connection.prepare_cached(
            "SELECT position, recorded_ms, name, key, origin, schema, revision, valid_ms, data, \
             actor_instance, actor_issuer, actor_subject, actor_proved_ms, actor_method, version \
             FROM journal_entries WHERE position >= ?1 AND position <= ?2 \
             ORDER BY position LIMIT ?3",
        )?;
        let mut entries = statement
            .query_map((*positions.start(), *positions.end(), limit), journal_row)?
            .collect::<rusqlite::Result<Vec<JournalEntry>>>()?;
        with_reads(&connection, &mut entries)?;
        Ok(JournalPage { entries, horizon })
    }

    fn stream(&self, stream: Stream<'_>, after: u64, limit: usize) -> Result<JournalPage, Failure> {
        let connection = self.reading()?;
        let horizon = journal_horizon_of(&connection)?;
        let Some(positions) = rules::readable(after, horizon) else {
            return Ok(JournalPage {
                entries: Vec::new(),
                horizon,
            });
        };
        let (name, key) = stream_columns(stream);
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut statement = connection.prepare_cached(
            "SELECT position, recorded_ms, name, key, origin, schema, revision, valid_ms, data, \
             actor_instance, actor_issuer, actor_subject, actor_proved_ms, actor_method, version \
             FROM journal_entries \
             WHERE name = ?1 AND key IS ?2 AND position >= ?3 AND position <= ?4 \
             ORDER BY position LIMIT ?5",
        )?;
        let mut entries = statement
            .query_map(
                (name, key, *positions.start(), *positions.end(), limit),
                journal_row,
            )?
            .collect::<rusqlite::Result<Vec<JournalEntry>>>()?;
        with_reads(&connection, &mut entries)?;
        Ok(JournalPage { entries, horizon })
    }

    fn position_at(&self, ms: u64) -> Result<u64, Failure> {
        let connection = self.reading()?;
        let horizon = journal_horizon_of(&connection)?;
        let Some(positions) = rules::readable(0, horizon) else {
            return Ok(0);
        };
        // The moments rise with the positions, since both are given in the order of the commits:
        // the latest moment's largest position is the largest of all.
        let position = connection
            .prepare_cached(
                "SELECT position FROM journal_entries \
                 WHERE recorded_ms <= ?1 AND position >= ?2 AND position <= ?3 \
                 ORDER BY recorded_ms DESC, position DESC LIMIT 1",
            )?
            .query_row((moment(ms), *positions.start(), *positions.end()), |row| {
                row.get(0)
            })
            .optional()?;
        Ok(position.unwrap_or(0))
    }

    fn as_of(
        &self,
        stream: Stream<'_>,
        as_of: &AsOf,
        after: AsOfCursor,
        limit: usize,
    ) -> Result<JournalPage, AsOfError> {
        let connection = self.reading()?;
        let horizon = journal_horizon_of(&connection)?;
        as_of.admitted(horizon)?;
        let (name, key) = stream_columns(stream);
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut statement = connection.prepare_cached(
            "SELECT position, recorded_ms, name, key, origin, schema, revision, valid_ms, data, \
             actor_instance, actor_issuer, actor_subject, actor_proved_ms, actor_method, version \
             FROM journal_entries \
             WHERE name = ?1 AND key IS ?2 AND position <= ?3 \
             AND holds_ms >= ?5 AND holds_ms <= ?4 AND (holds_ms > ?5 OR position > ?6) \
             ORDER BY holds_ms, position LIMIT ?7",
        )?;
        let mut entries = statement
            .query_map(
                (
                    name,
                    key,
                    as_of.position,
                    as_of.valid_ms,
                    after.valid_ms,
                    // Past the largest signed 64-bit number there is no position to come after.
                    i64::try_from(after.position).unwrap_or(i64::MAX),
                    limit,
                ),
                journal_row,
            )?
            .collect::<rusqlite::Result<Vec<JournalEntry>>>()?;
        with_reads(&connection, &mut entries)?;
        Ok(JournalPage { entries, horizon })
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
        // Before the transaction, so a refused observation takes no lock.
        observed.admitted()?;
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if !blobs::keeps_each(&transaction, fact.blobs)? {
            return Err(Failure::refused(CollectedBlob));
        }
        let observation = observed_in(&transaction, &observed, now_ms)?;
        if let Observation::Kept { .. } = observation {
            transaction.commit()?;
        }
        Ok(observation)
    }

    fn reseal_journaled(&self, position: u64, held: &[u8], data: &[u8]) -> Result<bool, Failure> {
        // A position past the largest signed 64-bit number is none SQLite holds.
        let Ok(position) = i64::try_from(position) else {
            return Ok(false);
        };
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE journal_entries SET data = ?3 WHERE position = ?1 AND data = ?2",
            )?
            .execute((position, held, data))?;
        transaction.commit()?;
        Ok(changed == 1)
    }

    fn read_through(&self, reader: &str) -> Result<u64, Failure> {
        let position: Option<u64> = self
            .reading()?
            .prepare_cached("SELECT position FROM journal_readers WHERE reader = ?1")?
            .query_row((reader,), |row| row.get(0))
            .optional()?;
        Ok(position.unwrap_or(0))
    }

    fn keep_read(&self, reader: &str, position: u64) -> Result<u64, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let horizon = journal_horizon_of(&transaction)?;
        if position > horizon {
            return Err(Failure::refused(PastHorizon {
                asked: position,
                horizon,
            }));
        }
        let held: Option<u64> = transaction
            .prepare_cached("SELECT position FROM journal_readers WHERE reader = ?1")?
            .query_row((reader,), |row| row.get(0))
            .optional()?;
        let kept = held.map_or(position, |held| held.max(position));
        transaction
            .prepare_cached(
                "INSERT OR REPLACE INTO journal_readers (reader, position) VALUES (?1, ?2)",
            )?
            .execute((reader, kept))?;
        transaction.commit()?;
        Ok(kept)
    }
}

impl QueueStore for SqliteStore {
    fn identity(&self) -> Result<String, Failure> {
        let identity = self
            .reading()?
            .prepare_cached("SELECT identity FROM store_identity WHERE id = 0")?
            .query_row([], |row| row.get(0))?;
        Ok(identity)
    }

    fn queued(&self, queue: Queue<'_>, after: u64, limit: usize) -> Result<QueuePage, Failure> {
        let connection = self.reading()?;
        let horizon = queue_horizon_of(&connection, queue)?;
        let Some(positions) = rules::readable(after, horizon) else {
            return Ok(QueuePage {
                entries: Vec::new(),
                horizon,
            });
        };
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let entries = connection
            .prepare_cached(
                "SELECT position, sending_key, key, at_ms, envelope FROM queue_rows \
                 WHERE sender = ?1 AND receiver = ?2 AND position >= ?3 AND position <= ?4 \
                 ORDER BY position LIMIT ?5",
            )?
            .query_map(
                (
                    queue.sender,
                    queue.receiver,
                    *positions.start(),
                    *positions.end(),
                    limit,
                ),
                queue_row,
            )?
            .collect::<rusqlite::Result<Vec<QueueEntry>>>()?;
        Ok(QueuePage { entries, horizon })
    }

    fn queue_depth(&self, queue: Queue<'_>) -> Result<u64, Failure> {
        let depth: u64 = self
            .reading()?
            .prepare_cached("SELECT count(*) FROM queue_rows WHERE sender = ?1 AND receiver = ?2")?
            .query_row((queue.sender, queue.receiver), |row| row.get(0))?;
        Ok(depth)
    }

    fn queue_read_through(&self, queue: Queue<'_>) -> Result<u64, Failure> {
        let connection = self.reading()?;
        Ok(queue_head_of(&connection, queue)?.map_or(0, |(_, mark)| mark))
    }

    fn keep_queue_read(&self, queue: Queue<'_>, position: u64) -> Result<u64, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let head = queue_head_of(&transaction, queue)?;
        let horizon = rules::horizon(head.map_or(0, |(issued, _)| issued));
        if position > horizon {
            return Err(Failure::refused(PastHorizon {
                asked: position,
                horizon,
            }));
        }
        let kept = head.map_or(position, |(_, mark)| mark.max(position));
        transaction
            .prepare_cached(
                "INSERT OR IGNORE INTO queue_heads (sender, receiver, issued, mark) \
                 VALUES (?1, ?2, 0, 0)",
            )?
            .execute((queue.sender, queue.receiver))?;
        transaction
            .prepare_cached("UPDATE queue_heads SET mark = ?3 WHERE sender = ?1 AND receiver = ?2")?
            .execute((queue.sender, queue.receiver, kept))?;
        transaction
            .prepare_cached(
                "DELETE FROM queue_rows WHERE sender = ?1 AND receiver = ?2 AND position <= ?3",
            )?
            .execute((queue.sender, queue.receiver, kept))?;
        blobs::put_down(
            &transaction,
            HolderKind::SessionEnvelope,
            &session_envelope(queue.sender, queue.receiver, 0),
            &session_envelope(queue.sender, queue.receiver, kept),
        )?;
        blobs::settle(&transaction)?;
        transaction.commit()?;
        Ok(kept)
    }

    fn queues_after(
        &self,
        after: Option<Queue<'_>>,
        limit: usize,
    ) -> Result<Vec<QueueName>, Failure> {
        let connection = self.reading()?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        // TEXT compares by its bytes (SQLite's BINARY collation), which is the UTF-8 order of the
        // names the contract asks for.
        let names = match after {
            Some(after) => connection
                .prepare_cached(
                    "SELECT sender, receiver FROM queue_heads \
                     WHERE sender > ?1 OR (sender = ?1 AND receiver > ?2) \
                     ORDER BY sender, receiver LIMIT ?3",
                )?
                .query_map((after.sender, after.receiver, limit), queue_name)?
                .collect::<rusqlite::Result<Vec<QueueName>>>()?,
            None => connection
                .prepare_cached(
                    "SELECT sender, receiver FROM queue_heads ORDER BY sender, receiver LIMIT ?1",
                )?
                .query_map((limit,), queue_name)?
                .collect::<rusqlite::Result<Vec<QueueName>>>()?,
        };
        Ok(names)
    }

    fn reseal_queued(
        &self,
        queue: Queue<'_>,
        position: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        // A position past the largest signed 64-bit number is none SQLite holds.
        let Ok(position) = i64::try_from(position) else {
            return Ok(false);
        };
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE queue_rows SET envelope = ?5 \
                 WHERE sender = ?1 AND receiver = ?2 AND position = ?3 AND envelope = ?4",
            )?
            .execute((queue.sender, queue.receiver, position, held, envelope))?;
        transaction.commit()?;
        Ok(changed == 1)
    }
}

/// A changelog's head as `value_logs` keeps it: its row id, and what [`Changelog`] answers of it
/// but its count of markers.
struct LogHead {
    log: i64,
    generation: Generation,
    floor: u64,
    changed: u64,
    dropped_early: u64,
}

/// The columns of a changelog's head as SQLite gives them, before its generation is read.
type LogColumns = (i64, Vec<u8>, u64, u64, u64);

/// The columns of a key of a changelog as SQLite gives them: its key, its version, its bytes, none
/// for a removal's marker, and what was given beside its key and its value.
type KeyedColumns = (Vec<u8>, u64, Option<Vec<u8>>, Vec<u8>, Vec<u8>);

/// The columns of [`KeyedColumns`], in their order.
const KEYED: &str = "key, version, bytes, sealed_key, sealed";

/// A generation as a column holds it, refused when it is not 16 bytes long: a row this build did
/// not write.
fn generation_of(column: Vec<u8>) -> Result<Generation, Failure> {
    Generation::try_from(column.as_slice()).map_err(|_| {
        Failure::refused(format!(
            "a changelog's generation is {} bytes, not 16",
            column.len()
        ))
    })
}

/// A blob's address as a column holds it, refused when it is not 32 bytes long.
fn address_of(column: Vec<u8>) -> Result<Address, Failure> {
    Address::try_from(column.as_slice()).map_err(|_| {
        Failure::refused(format!(
            "a blob's address is {} bytes, not 32",
            column.len()
        ))
    })
}

/// The head of the changelog `of` of the session of `machine` that `key` names, if one is kept.
fn value_log_of(
    connection: &Connection,
    machine: &str,
    key: &str,
    of: Published<'_>,
) -> Result<Option<LogHead>, Failure> {
    let held: Option<LogColumns> = connection
        .prepare_cached(
            "SELECT log, generation, floor, changed, dropped_early FROM value_logs \
             WHERE machine = ?1 AND session = ?2 AND value = ?3 AND viewer = ?4",
        )?
        .query_row((machine, key, of.value, of.viewer), |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })
        .optional()?;
    held.map(|(log, generation, floor, changed, dropped_early)| {
        Ok::<_, Failure>(LogHead {
            log,
            generation: generation_of(generation)?,
            floor,
            changed,
            dropped_early,
        })
    })
    .transpose()
}

/// Write `values`, admitted ([`value_rules::admit`]), to the changelogs of the session of
/// `machine` that `key` names, in order, each row it changes stamped with `version`, at `now_ms`,
/// in the transaction (or the savepoint of one) `connection` holds.
fn values_in(
    connection: &Connection,
    machine: &str,
    key: &str,
    values: &[ValueWrite<'_>],
    version: u64,
    now_ms: u64,
) -> Result<(), Failure> {
    for value in values {
        let held = value_log_of(connection, machine, key, value.of)?;
        match value.edit {
            Edit::Start { generation, rows } => {
                if let Some(held) = held {
                    drop_value_log(connection, held.log)?;
                }
                connection
                    .prepare_cached(
                        "INSERT INTO value_logs \
                         (machine, session, value, viewer, generation, floor, changed, \
                          dropped_early) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, 0)",
                    )?
                    .execute((
                        machine,
                        key,
                        value.of.value,
                        value.of.viewer,
                        generation.as_slice(),
                        version,
                    ))?;
                let log = connection.last_insert_rowid();
                for row in rows {
                    keep_value_row(connection, log, row, version)?;
                }
            }
            Edit::Change {
                rows,
                removed,
                markers,
            } => {
                let Some(head) = held else {
                    return Err(Failure::refused(ValuesRefused::Unstarted {
                        value: value.of.value.to_string(),
                        viewer: value.of.viewer.to_string(),
                    }));
                };
                let mut changed = false;
                for row in rows {
                    changed |= keep_value_row(connection, head.log, row, version)?;
                }
                for gone in removed {
                    changed |= remove_value_row(connection, head.log, gone, version, now_ms)?;
                }
                let lapse = value_rules::lapse(
                    value_markers_of(connection, head.log)?,
                    head.floor,
                    markers,
                    now_ms,
                );
                for dropped in &lapse.dropped {
                    connection
                        .prepare_cached("DELETE FROM value_rows WHERE log = ?1 AND key = ?2")?
                        .execute((head.log, dropped.as_slice()))?;
                }
                connection
                    .prepare_cached(
                        "UPDATE value_logs SET floor = ?2, changed = ?3, \
                         dropped_early = dropped_early + ?4 WHERE log = ?1",
                    )?
                    .execute((
                        head.log,
                        lapse.floor,
                        if changed { version } else { head.changed },
                        lapse.early,
                    ))?;
            }
            Edit::Drop => {
                if let Some(held) = held {
                    drop_value_log(connection, held.log)?;
                }
            }
        }
    }
    Ok(())
}

/// Keep `row` in the changelog `log` at `version`, with a grant of each blob it names in place of
/// the ones it held, unless it holds the same bytes; whether it changed.
fn keep_value_row(
    connection: &Connection,
    log: i64,
    row: &Row<'_>,
    version: u64,
) -> Result<bool, Failure> {
    let held: Option<Option<Vec<u8>>> = connection
        .prepare_cached("SELECT bytes FROM value_rows WHERE log = ?1 AND key = ?2")?
        .query_row((log, row.key), |found| found.get(0))
        .optional()?;
    if held.flatten().as_deref() == Some(row.bytes) {
        return Ok(false);
    }
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO value_rows \
             (log, key, version, bytes, removed_ms, sealed_key, sealed) \
             VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6)",
        )?
        .execute((log, row.key, version, row.bytes, row.sealed_key, row.sealed))?;
    let holder = blob_rules::changelog_row(log, row.key);
    blobs::put_down(connection, HolderKind::ChangelogRow, &holder, &holder)?;
    blobs::carry(connection, HolderKind::ChangelogRow, &holder, row.blobs)?;
    Ok(true)
}

/// Remove `key` from the changelog `log` at `version`, at `now_ms`, leaving its marker and ending
/// the grants of its row, when it holds a row of it; whether it did.
fn remove_value_row(
    connection: &Connection,
    log: i64,
    key: &[u8],
    version: u64,
    now_ms: u64,
) -> rusqlite::Result<bool> {
    let removed = connection
        .prepare_cached(
            "UPDATE value_rows SET version = ?3, bytes = NULL, removed_ms = ?4, sealed = x'' \
             WHERE log = ?1 AND key = ?2 AND bytes IS NOT NULL",
        )?
        .execute((log, key, version, moment(now_ms)))?;
    if removed == 0 {
        return Ok(false);
    }
    let holder = blob_rules::changelog_row(log, key);
    blobs::put_down(connection, HolderKind::ChangelogRow, &holder, &holder)?;
    Ok(true)
}

/// The markers of the changelog `log`, in the order of their versions.
fn value_markers_of(
    connection: &Connection,
    log: i64,
) -> rusqlite::Result<Vec<value_rules::Marker>> {
    let mut statement = connection.prepare_cached(
        "SELECT key, version, removed_ms FROM value_rows \
         WHERE log = ?1 AND bytes IS NULL ORDER BY version, key",
    )?;
    let markers = statement
        .query_map((log,), |row| {
            Ok(value_rules::Marker {
                key: row.get(0)?,
                version: row.get(1)?,
                removed_ms: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<value_rules::Marker>>>()?;
    Ok(markers)
}

/// Drop the changelog `log`: its grants, its rows and markers, and its head.
fn drop_value_log(connection: &Connection, log: i64) -> rusqlite::Result<()> {
    let (from, to) = blob_rules::changelog_rows(log);
    blobs::put_down(connection, HolderKind::ChangelogRow, &from, &to)?;
    connection
        .prepare_cached("DELETE FROM value_rows WHERE log = ?1")?
        .execute((log,))?;
    connection
        .prepare_cached("DELETE FROM value_logs WHERE log = ?1")?
        .execute((log,))?;
    Ok(())
}

/// Drop every changelog of the session of `machine` that `key` names.
fn drop_values_of(connection: &Connection, machine: &str, key: &str) -> rusqlite::Result<()> {
    let logs: Vec<i64> = connection
        .prepare_cached("SELECT log FROM value_logs WHERE machine = ?1 AND session = ?2")?
        .query_map((machine, key), |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for log in logs {
        drop_value_log(connection, log)?;
    }
    Ok(())
}

/// The session of `machine` that `key` names, in the transaction `connection` holds.
fn stored_of(
    connection: &Connection,
    machine: &str,
    key: &str,
) -> rusqlite::Result<Option<Stored>> {
    connection
        .prepare_cached(
            "SELECT state, version, earliest_due FROM sessions \
             WHERE machine = ?1 AND session = ?2",
        )?
        .query_row((machine, key), |row| {
            Ok(Stored {
                state: row.get(0)?,
                version: row.get(1)?,
                earliest_due: row.get(2)?,
            })
        })
        .optional()
}

/// Write the tables of `write`, admitted ([`tables::admit`]), to the rows of the session of
/// `machine` that `key` names, in the transaction (or the savepoint of one) `connection` holds.
///
/// The rows a table no longer has are left where they are, under a number no session names, and
/// deleted later a piece at a time ([`SessionStore::let_go`]): this transaction is as long as what
/// the write puts, and not as long as what it takes the place of.
fn tables_in(
    connection: &Connection,
    machine: &str,
    key: &str,
    write: &Write<'_>,
) -> Result<(), Failure> {
    let fence = write.fence;
    for write in write.tables {
        let held = table_of(connection, machine, key, write.table)?;
        let put = match write.change {
            TableChange::Moved { removed, put } => {
                if let Some(number) = held {
                    let mut statement = connection.prepare_cached(
                        "DELETE FROM session_rows WHERE number = ?1 AND key = ?2",
                    )?;
                    for key in removed {
                        statement.execute((number, key.as_slice()))?;
                    }
                }
                put
            }
            TableChange::Whole { rows } => {
                if let Some(number) = held {
                    leave(connection, number)?;
                }
                rows
            }
            TableChange::Staged { number, .. } => {
                if let Some(number) = held {
                    leave(connection, number)?;
                }
                let staging = Staging {
                    machine,
                    key,
                    table: write.table,
                    fence,
                };
                if !staging.stands(connection, number)? {
                    return Err(Failure::refused(TablesRefused::Unstaged {
                        table: write.table.to_string(),
                    }));
                }
                stand(connection, number, Standing::Named)?;
                continue;
            }
            TableChange::Dropped => {
                if let Some(number) = held {
                    leave(connection, number)?;
                }
                continue;
            }
        };
        // A table is numbered by the first write that puts a row in it.
        if put.is_empty() {
            continue;
        }
        let number = match (write.change, held) {
            (TableChange::Moved { .. }, Some(number)) => number,
            _ => {
                let staging = Staging {
                    machine,
                    key,
                    table: write.table,
                    fence,
                };
                staging.number(connection, Standing::Named)?
            }
        };
        put_rows(connection, number, put)?;
    }
    Ok(())
}

/// What a number of `session_tables` stands for: `standing`, as the statements write it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// Its session finds the table's rows by it.
    Named = 0,
    /// Rows are staged under it ([`SessionStore::stage`]).
    Staged = 1,
    /// Its rows are nobody's, and are deleted ([`SessionStore::let_go`]).
    Left = 2,
}

/// Have `number` stand for `standing`.
fn stand(connection: &Connection, number: u64, standing: Standing) -> rusqlite::Result<()> {
    connection
        .prepare_cached("UPDATE session_tables SET standing = ?2 WHERE number = ?1")?
        .execute((number, standing as i64))?;
    Ok(())
}

/// Take `number` from its session, its rows to be deleted.
fn leave(connection: &Connection, number: u64) -> rusqlite::Result<()> {
    stand(connection, number, Standing::Left)
}

/// The table a write of the session of `machine` that `key` names gives a number, under the lease of
/// `fence`.
struct Staging<'a> {
    machine: &'a str,
    key: &'a str,
    table: &'a str,
    fence: u64,
}

impl Staging<'_> {
    /// A number of its own for the table, that stands for `standing`: one above every number given
    /// before, those of rows deleted since included.
    fn number(&self, connection: &Connection, standing: Standing) -> rusqlite::Result<u64> {
        connection
            .prepare_cached(
                "INSERT INTO session_tables (machine, session, name, standing, fence) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?
            .execute((
                self.machine,
                self.key,
                self.table,
                standing as i64,
                self.fence,
            ))?;
        Ok(connection.last_insert_rowid().unsigned_abs())
    }

    /// Whether rows of the table are staged under `number`, for this session and by this lease.
    fn stands(&self, connection: &Connection, number: u64) -> rusqlite::Result<bool> {
        connection
            .prepare_cached(
                "SELECT count(*) FROM session_tables WHERE number = ?1 AND machine = ?2 \
                 AND session = ?3 AND name = ?4 AND fence = ?5 AND standing = 1",
            )?
            .query_row(
                (number, self.machine, self.key, self.table, self.fence),
                |row| row.get(0),
            )
    }

    /// Give up whatever the session was staging the table under.
    fn give_up(&self, connection: &Connection) -> rusqlite::Result<()> {
        connection
            .prepare_cached(
                "UPDATE session_tables SET standing = 2 \
                 WHERE standing > 0 AND standing = 1 \
                 AND machine = ?1 AND session = ?2 AND name = ?3",
            )?
            .execute((self.machine, self.key, self.table))?;
        Ok(())
    }
}

/// Put the piece `stage` of a table of the session of `machine` that `key` names under its number, in
/// the transaction `connection` holds; the number.
fn stage_in(
    connection: &Connection,
    machine: &str,
    key: &str,
    stage: &Stage<'_>,
) -> Result<u64, WriteError> {
    // The version is judged by the write that names the number, so none is presented here.
    rules::admit_write(
        holding(connection, machine, key)?.as_ref(),
        stage.fence,
        0,
        0,
    )?;
    let staging = Staging {
        machine,
        key,
        table: stage.table,
        fence: stage.fence,
    };
    let number = match stage.number {
        Some(number) if staging.stands(connection, number)? => number,
        Some(_) => {
            return Err(Failure::refused(TablesRefused::Unstaged {
                table: stage.table.to_string(),
            })
            .into())
        }
        None => {
            staging.give_up(connection)?;
            staging.number(connection, Standing::Staged)?
        }
    };
    put_rows(connection, number, stage.rows)?;
    Ok(number)
}

/// The stagings whose lease is no longer held at `now_ms`: that of another grant is, or none, or it
/// ran out. As every condition on numbers no session names, it says so (`standing > 0`) in the
/// words of the index they are found by.
const ABANDONED: &str = "standing > 0 AND standing = 1 AND NOT EXISTS (SELECT 1 FROM leases \
     WHERE leases.machine = session_tables.machine AND leases.session = session_tables.session \
     AND leases.fence = session_tables.fence AND leases.expires_ms > ?1)";

/// Whether `connection` finds rows that no session names and that may be deleted at `now_ms`.
fn unnamed(connection: &Connection, now_ms: u64) -> rusqlite::Result<bool> {
    connection
        .prepare_cached(&unnamed_query())?
        .query_row((now_ms,), |row| row.get(0))
}

/// The statement of [`unnamed`], which every host asks again and again.
fn unnamed_query() -> String {
    format!(
        "SELECT EXISTS (SELECT 1 FROM session_tables WHERE standing > 0 AND standing = 2) \
         OR EXISTS (SELECT 1 FROM session_tables WHERE {ABANDONED})"
    )
}

/// Delete at most `limit` rows that no session names at `now_ms`, in the transaction `connection`
/// holds.
fn let_go_in(connection: &Connection, now_ms: u64, limit: usize) -> rusqlite::Result<()> {
    connection
        .prepare_cached(&format!(
            "UPDATE session_tables SET standing = 2 WHERE {ABANDONED}"
        ))?
        .execute((now_ms,))?;
    let mut left = limit;
    while left > 0 {
        let number: Option<u64> = connection
            .prepare_cached(
                "SELECT number FROM session_tables WHERE standing > 0 AND standing = 2 \
                 ORDER BY number LIMIT 1",
            )?
            .query_row([], |row| row.get(0))
            .optional()?;
        let Some(number) = number else {
            break;
        };
        let deleted = connection
            .prepare_cached(
                "DELETE FROM session_rows WHERE rowid IN \
                 (SELECT rowid FROM session_rows WHERE number = ?1 LIMIT ?2)",
            )?
            .execute((number, i64::try_from(left).unwrap_or(i64::MAX)))?;
        if deleted < left {
            // None is left under it.
            connection
                .prepare_cached("DELETE FROM session_tables WHERE number = ?1")?
                .execute((number,))?;
        }
        // A table that had no row costs a piece one all the same, so that a call ends.
        left -= deleted.max(1);
    }
    Ok(())
}

/// Put `rows` in the table `number`, each in place of the row of its key. They go in by the order of
/// their keys, so that the pages of the index they are found by are each written once.
fn put_rows(connection: &Connection, number: u64, rows: &[TableRow]) -> rusqlite::Result<()> {
    let mut statement = connection.prepare_cached(
        "INSERT OR REPLACE INTO session_rows (number, key, place, value) \
         VALUES (?1, ?2, ?3, ?4)",
    )?;
    let mut by_key: Vec<&TableRow> = rows.iter().collect();
    by_key.sort_by(|a, b| a.key.cmp(&b.key));
    for row in by_key {
        statement.execute((number, row.key.as_slice(), row.place, row.value.as_slice()))?;
    }
    Ok(())
}

/// Take every table of the session of `machine` that `key` names from it, and those it stages.
fn drop_tables_of(connection: &Connection, machine: &str, key: &str) -> rusqlite::Result<()> {
    // Those it finds, and those it stages, each by its own index.
    for standing in ["standing = 0", "standing > 0 AND standing = 1"] {
        connection
            .prepare_cached(&format!(
                "UPDATE session_tables SET standing = 2 \
                 WHERE machine = ?1 AND session = ?2 AND {standing}"
            ))?
            .execute((machine, key))?;
    }
    Ok(())
}

/// The number of the table `name` of the session of `machine` that `key` names, if the store
/// holds one.
fn table_of(
    connection: &Connection,
    machine: &str,
    key: &str,
    name: &str,
) -> rusqlite::Result<Option<u64>> {
    connection
        .prepare_cached(
            "SELECT number FROM session_tables \
             WHERE machine = ?1 AND session = ?2 AND name = ?3 AND standing = 0",
        )?
        .query_row((machine, key, name), |row| row.get(0))
        .optional()
}

/// The tables the store holds of the session of `machine` that `key` names, each its number and its
/// name, in the order of the names' bytes. One whose rows were all removed is among them.
fn tables_of(
    connection: &Connection,
    machine: &str,
    key: &str,
) -> rusqlite::Result<Vec<(u64, String)>> {
    connection
        .prepare_cached(
            "SELECT number, name FROM session_tables \
             WHERE machine = ?1 AND session = ?2 AND standing = 0 ORDER BY name",
        )?
        .query_map((machine, key), |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// At most `limit` rows of the table `number`, in the order of their keys' bytes, each after
/// `after` when it is given.
fn rows_from(
    connection: &Connection,
    number: u64,
    after: Option<&[u8]>,
    limit: usize,
) -> rusqlite::Result<Vec<TableRow>> {
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    match after {
        Some(after) => connection
            .prepare_cached(
                "SELECT key, place, value FROM session_rows \
                 WHERE number = ?1 AND key > ?2 ORDER BY key LIMIT ?3",
            )?
            .query_map((number, after, limit), table_row)?
            .collect(),
        None => connection
            .prepare_cached(
                "SELECT key, place, value FROM session_rows \
                 WHERE number = ?1 ORDER BY key LIMIT ?2",
            )?
            .query_map((number, limit), table_row)?
            .collect(),
    }
}

/// A row of `session_rows` read as its key, its place and its value.
fn table_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TableRow> {
    Ok(TableRow {
        key: row.get(0)?,
        place: row.get(1)?,
        value: row.get(2)?,
    })
}

/// The addresses of the blobs the row `key` of the changelog `log` names.
fn value_blobs_of(connection: &Connection, log: i64, key: &[u8]) -> Result<Vec<Address>, Failure> {
    blobs::carried_by(
        connection,
        HolderKind::ChangelogRow,
        &blob_rules::changelog_row(log, key),
    )
}

/// The keys of the changelog `log` `statement` reads with `params`, each with its version, its
/// bytes, none for a marker, and what was given beside them ([`KEYED`]).
fn keyed_of(
    statement: &mut rusqlite::CachedStatement<'_>,
    params: impl rusqlite::Params,
) -> rusqlite::Result<Vec<KeyedColumns>> {
    statement
        .query_map(params, |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?
        .collect()
}

/// The rows and markers of the changelog `log` whose version is above `from`, in the order of
/// their versions and of their keys' bytes within one.
fn changes_since(
    connection: &Connection,
    log: i64,
    from: u64,
) -> Result<(Vec<ValueRow>, Vec<Removed>), Failure> {
    let keyed = keyed_of(
        &mut connection.prepare_cached(&format!(
            "SELECT {KEYED} FROM value_rows \
             WHERE log = ?1 AND version > ?2 ORDER BY version, key",
        ))?,
        (log, from),
    )?;
    let mut rows = Vec::new();
    let mut removed = Vec::new();
    for (key, version, bytes, sealed_key, sealed) in keyed {
        match bytes {
            Some(bytes) => rows.push(ValueRow {
                blobs: value_blobs_of(connection, log, &key)?,
                key,
                version,
                bytes,
                sealed_key,
                sealed,
            }),
            None => removed.push(Removed {
                key,
                version,
                sealed_key,
            }),
        }
    }
    Ok((rows, removed))
}

/// What a client that holds `cursor` of the changelog `held` is owed at the session's version
/// `version` (`ValueStore::owed_together`), read in the transaction `connection` is in.
fn owing_of(
    connection: &Connection,
    held: &LogHead,
    version: u64,
    cursor: Cursor<'_>,
    limit: usize,
) -> Result<Owing, Failure> {
    Ok(
        match value_rules::reading(&held.generation, held.floor, version, cursor) {
            Reading::Changes { from } => {
                let (rows, removed) = changes_since(connection, held.log, from)?;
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
                let taken = value_rules::page_rows(limit);
                let asked = i64::try_from(taken.saturating_add(1)).unwrap_or(i64::MAX);
                let keyed = match after {
                    Some(after) => keyed_of(
                        &mut connection.prepare_cached(&format!(
                            "SELECT {KEYED} FROM value_rows \
                             WHERE log = ?1 AND key > ?2 AND bytes IS NOT NULL \
                             ORDER BY key LIMIT ?3",
                        ))?,
                        (held.log, after, asked),
                    )?,
                    None => keyed_of(
                        &mut connection.prepare_cached(&format!(
                            "SELECT {KEYED} FROM value_rows \
                             WHERE log = ?1 AND bytes IS NOT NULL ORDER BY key LIMIT ?2",
                        ))?,
                        (held.log, asked),
                    )?,
                };
                let last = keyed.len() <= taken;
                let mut rows = Vec::with_capacity(taken.min(keyed.len()));
                for (key, version, bytes, sealed_key, sealed) in keyed.into_iter().take(taken) {
                    rows.push(ValueRow {
                        blobs: value_blobs_of(connection, held.log, &key)?,
                        key,
                        version,
                        bytes: bytes.unwrap_or_default(),
                        sealed_key,
                        sealed,
                    });
                }
                let caught_up = if last {
                    let (rows, removed) = changes_since(connection, held.log, first)?;
                    Some(CaughtUp { rows, removed })
                } else {
                    None
                };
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
}

/// The subscriptions, in the same file as the members, so that one is made or read in the
/// transaction that judges its incarnation.
impl SubscriptionStore for SqliteStore {
    fn subscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        named: Named<'_>,
        max_subscriptions: u64,
        now_ms: u64,
    ) -> Result<Subscribing, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let standing = stands_under(&transaction, member, incarnation, now_ms)?;
        let highest = highest_subscription(&transaction, incarnation)?;
        let held = subscription_of(&transaction, incarnation, number)?;
        let live: i64 = transaction
            .prepare_cached("SELECT count(*) FROM subscriptions WHERE incarnation = ?1")?
            .query_row((incarnation,), |row| row.get(0))?;
        let judged = subscription_rules::subscribe(
            standing,
            highest,
            held.as_ref(),
            u64::try_from(live).unwrap_or(0),
            number,
            named,
            max_subscriptions,
        );
        if let Some(highest) = judged.highest {
            put_highest_subscription(&transaction, incarnation, highest)?;
        }
        if judged.make {
            transaction
                .prepare_cached(
                    "INSERT INTO subscriptions (incarnation, number, machine, session, value, \
                     viewer, sealed) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                )?
                .execute((
                    incarnation,
                    number,
                    named.machine,
                    named.key,
                    named.value,
                    named.viewer,
                    named.sealed,
                ))?;
        }
        transaction.commit()?;
        Ok(judged.answer)
    }

    fn unsubscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        now_ms: u64,
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        if !stands_under(&transaction, member, incarnation, now_ms)? {
            return Ok(false);
        }
        let highest = highest_subscription(&transaction, incarnation)?;
        put_highest_subscription(
            &transaction,
            incarnation,
            subscription_rules::ended(highest, number),
        )?;
        let removed = transaction
            .prepare_cached("DELETE FROM subscriptions WHERE incarnation = ?1 AND number = ?2")?
            .execute((incarnation, number))?;
        transaction.commit()?;
        Ok(removed == 1)
    }

    fn subscriptions(
        &self,
        member: &str,
        incarnation: u64,
        now_ms: u64,
    ) -> Result<Vec<Subscription>, Failure> {
        let connection = self.reading()?;
        if !stands_under(&connection, member, incarnation, now_ms)? {
            return Ok(Vec::new());
        }
        let mut statement = connection.prepare_cached(
            "SELECT number, machine, session, value, viewer, sealed FROM subscriptions \
             WHERE incarnation = ?1 ORDER BY number",
        )?;
        let rows = statement.query_map((incarnation,), |row| {
            Ok(Subscription {
                number: row.get(0)?,
                machine: row.get(1)?,
                key: row.get(2)?,
                value: row.get(3)?,
                viewer: row.get(4)?,
                sealed: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<Subscription>>>()?)
    }

    fn subscribed_after(
        &self,
        after: Option<(u64, u64)>,
        limit: usize,
    ) -> Result<Vec<(u64, Subscription)>, Failure> {
        let connection = self.reading()?;
        // An incarnation is a number of the store's counter, which begins at 1, so no
        // subscription is at or before the pair of zeros. Written out rather than as a row value,
        // as in `invocations_after`.
        let (incarnation, number) = after.unwrap_or((0, 0));
        let mut statement = connection.prepare_cached(
            "SELECT incarnation, number, machine, session, value, viewer, sealed \
             FROM subscriptions \
             WHERE incarnation > ?1 OR (incarnation = ?1 AND number > ?2) \
             ORDER BY incarnation, number LIMIT ?3",
        )?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let rows = statement.query_map((incarnation, number, limit), |row| {
            Ok((
                row.get(0)?,
                Subscription {
                    number: row.get(1)?,
                    machine: row.get(2)?,
                    key: row.get(3)?,
                    value: row.get(4)?,
                    viewer: row.get(5)?,
                    sealed: row.get(6)?,
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<(u64, Subscription)>>>()?)
    }

    fn reseal_subscription(
        &self,
        incarnation: u64,
        number: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let changed = transaction
            .prepare_cached(
                "UPDATE subscriptions SET sealed = ?4 \
                 WHERE incarnation = ?1 AND number = ?2 AND sealed = ?3",
            )?
            .execute((incarnation, number, held, sealed))?;
        transaction.commit()?;
        Ok(changed == 1)
    }
}

impl ValueStore for SqliteStore {
    fn changelog(&self, key: &str, of: Published<'_>) -> Result<Option<Changelog>, Failure> {
        let connection = self.reading()?;
        let Some(held) = value_log_of(&connection, &self.machine, key, of)? else {
            return Ok(None);
        };
        let markers: u64 = connection
            .prepare_cached("SELECT count(*) FROM value_rows WHERE log = ?1 AND bytes IS NULL")?
            .query_row((held.log,), |row| row.get(0))?;
        Ok(Some(Changelog {
            generation: held.generation,
            floor: held.floor,
            changed: held.changed,
            markers,
            dropped_early: held.dropped_early,
        }))
    }

    /// One read transaction, so every head, the session's version and the rows are of one
    /// commit.
    fn owed_together(
        &self,
        key: &str,
        asked: &[(Published<'_>, Cursor<'_>)],
        limit: usize,
    ) -> Result<Vec<Option<Owing>>, Failure> {
        let connection = self.reading()?;
        let version = version_of(&connection, &self.machine, key)?;
        let mut owing = Vec::with_capacity(asked.len());
        for (of, cursor) in asked {
            let Some(held) = value_log_of(&connection, &self.machine, key, *of)? else {
                owing.push(None);
                continue;
            };
            owing.push(Some(owing_of(&connection, &held, version, *cursor, limit)?));
        }
        Ok(owing)
    }

    /// In the order of the sessions' keys, the values, the viewers and the keys, each by its bytes:
    /// the changelogs by their index, and the keys of each by its own.
    fn value_rows_after(
        &self,
        after: Option<&RowPlace>,
        limit: usize,
    ) -> Result<Vec<RowPlace>, Failure> {
        let connection = self.reading()?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let read = |row: &rusqlite::Row<'_>| {
            Ok(RowPlace {
                session: row.get(0)?,
                value: row.get(1)?,
                viewer: row.get(2)?,
                key: row.get(3)?,
            })
        };
        let places = match after {
            // Written out rather than as a row value, as in `invocations_after`.
            Some(after) => connection
                .prepare_cached(
                    "SELECT l.session, l.value, l.viewer, r.key \
                     FROM value_logs AS l CROSS JOIN value_rows AS r ON r.log = l.log \
                     WHERE l.machine = ?1 AND l.session >= ?2 AND (l.session > ?2 OR \
                     (l.session = ?2 AND (l.value > ?3 OR \
                     (l.value = ?3 AND (l.viewer > ?4 OR \
                     (l.viewer = ?4 AND r.key > ?5)))))) \
                     ORDER BY l.session, l.value, l.viewer, r.key LIMIT ?6",
                )?
                .query_map(
                    (
                        &self.machine,
                        &after.session,
                        &after.value,
                        &after.viewer,
                        after.key.as_slice(),
                        limit,
                    ),
                    read,
                )?
                .collect::<rusqlite::Result<Vec<RowPlace>>>()?,
            None => connection
                .prepare_cached(
                    "SELECT l.session, l.value, l.viewer, r.key \
                     FROM value_logs AS l CROSS JOIN value_rows AS r ON r.log = l.log \
                     WHERE l.machine = ?1 \
                     ORDER BY l.session, l.value, l.viewer, r.key LIMIT ?2",
                )?
                .query_map((&self.machine, limit), read)?
                .collect::<rusqlite::Result<Vec<RowPlace>>>()?,
        };
        Ok(places)
    }

    fn sealed_value_row(&self, place: &RowPlace) -> Result<Option<SealedRow>, Failure> {
        let connection = self.reading()?;
        let Some(log) = value_log_of(&connection, &self.machine, &place.session, place.of())?
        else {
            return Ok(None);
        };
        let sealed = connection
            .prepare_cached(
                "SELECT sealed_key, sealed FROM value_rows WHERE log = ?1 AND key = ?2",
            )?
            .query_row((log.log, place.key.as_slice()), |row| {
                Ok(SealedRow {
                    key: row.get(0)?,
                    value: row.get(1)?,
                })
            })
            .optional()?;
        Ok(sealed)
    }

    fn reseal_value_row(
        &self,
        place: &RowPlace,
        held: &SealedRow,
        sealed: &SealedRow,
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let Some(log) = value_log_of(&transaction, &self.machine, &place.session, place.of())?
        else {
            return Ok(false);
        };
        // A marker keeps nothing of the value it removed, whatever the replacement says.
        let changed = transaction
            .prepare_cached(
                "UPDATE value_rows \
                 SET sealed_key = ?5, sealed = CASE WHEN bytes IS NULL THEN x'' ELSE ?6 END \
                 WHERE log = ?1 AND key = ?2 AND sealed_key = ?3 AND sealed = ?4",
            )?
            .execute((
                log.log,
                place.key.as_slice(),
                held.key.as_slice(),
                held.value.as_slice(),
                sealed.key.as_slice(),
                sealed.value.as_slice(),
            ))?;
        transaction.commit()?;
        Ok(changed == 1)
    }
}

impl From<rusqlite::Error> for Failure {
    fn from(error: rusqlite::Error) -> Self {
        Self::of(kind_of(&error), error)
    }
}

/// Whether `failure` is that of a database with no room left, on its disk or under its bound.
fn out_of_room(failure: &Failure) -> bool {
    let cause = failure
        .source()
        .and_then(|cause| cause.downcast_ref::<rusqlite::Error>());
    cause.and_then(rusqlite::Error::sqlite_error_code) == Some(rusqlite::ErrorCode::DiskFull)
}

/// Whether `write` names rows that were staged for it.
fn names_staged_rows(write: &Write<'_>) -> bool {
    write
        .tables
        .iter()
        .any(|table| matches!(table.change, TableChange::Staged { .. }))
}

/// What `error` of SQLite says of the next call (ADR 0248, D4), named here and nowhere else.
///
/// A code this build does not name, and a use of SQLite that is this store's mistake, count as a
/// store that is away: a pass over many that ends for one goes on after it the next time, while one
/// that went on past a store that is away would wait for it once a session.
fn kind_of(error: &rusqlite::Error) -> FailureKind {
    use rusqlite::{Error, ErrorCode};

    match error {
        Error::SqliteFailure(answered, _) => match answered.code {
            // The statement's own: a value longer than a row holds, one its table does not take.
            ErrorCode::TooBig
            | ErrorCode::ConstraintViolation
            | ErrorCode::TypeMismatch
            | ErrorCode::ParameterOutOfRange => FailureKind::Refused,
            // Held by another connection for longer than the bound, or ended by one.
            ErrorCode::DatabaseBusy
            | ErrorCode::DatabaseLocked
            | ErrorCode::FileLockingProtocolFailed
            | ErrorCode::OperationInterrupted
            | ErrorCode::OperationAborted
            // The file, its disk and what may be done to it.
            | ErrorCode::CannotOpen
            | ErrorCode::SystemIoFailure
            | ErrorCode::DiskFull
            | ErrorCode::ReadOnly
            | ErrorCode::PermissionDenied
            | ErrorCode::NoLargeFileSupport
            | ErrorCode::DatabaseCorrupt
            | ErrorCode::NotADatabase
            // SQLite itself, and this store's use of it.
            | ErrorCode::OutOfMemory
            | ErrorCode::InternalMalfunction
            | ErrorCode::SchemaChanged
            | ErrorCode::NotFound
            | ErrorCode::AuthorizationForStatementDenied
            | ErrorCode::ApiMisuse
            | ErrorCode::Unknown => FailureKind::Away,
            _ => FailureKind::Away,
        },
        // A value SQLite cannot keep, or a row that is none of this build's.
        Error::ToSqlConversionFailure(_)
        | Error::FromSqlConversionFailure(..)
        | Error::IntegralValueOutOfRange(..)
        | Error::InvalidColumnType(..)
        | Error::Utf8Error(_)
        | Error::QueryReturnedNoRows
        | Error::QueryReturnedMoreThanOneRow => FailureKind::Refused,
        _ => FailureKind::Away,
    }
}

impl From<rusqlite::Error> for WriteError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Failed(error.into())
    }
}

impl From<rusqlite::Error> for AcquireError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Failed(error.into())
    }
}

impl From<rusqlite::Error> for LeaseError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Failed(error.into())
    }
}

impl From<rusqlite::Error> for AsOfError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Failed(error.into())
    }
}
