// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the SQLite store keeps beyond the contract every store keeps: what it wrote is there when
//! the file is opened again, its numbers go on from where they stopped, a write that fails part of
//! the way through leaves nothing of itself, and a file that is not its own is not taken for one.

mod common;

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};
use sce_rust_session_store::{
    AcquireError, Append, Batched, Committed, CredentialStore, Decided, Due, Held, KeyRow,
    KeyState, KeyStore, KeyUse, PinStore, SessionStore, SqliteStore, Stored, TokenRow, TokenStore,
    Write, WriteError, LATEST_MOMENT,
};

use common::Scratch;

/// The tables a build of layout 1 made, as it made them, with one session in them.
const LAYOUT_1_WITH_A_SESSION: &str = "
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
    INSERT INTO numbers (id, issued) VALUES (0, 1);
    INSERT INTO sessions (session, state, version, earliest_due) VALUES ('k', X'6f6c64', 1, NULL);
    PRAGMA user_version = 1;
";

/// The layout this build writes, which a file of an earlier one is brought to when it is opened.
const LAYOUT: i64 = 22;

/// What layout 22 added (ADR 0243, D6), dropped from a file this build made so that it is left as a
/// build of layout 21 left it: no request of a call made for the entry of a journal. Every
/// `WITHOUT_LAYOUT_` below begins with it, the later layout's first.
const WITHOUT_LAYOUT_22: &str = "DROP TABLE fact_requests;";

/// What layouts 22 and 21 added (ADR 0243, D6; ADR 0150, D5), dropped from a file this build made
/// so that it is left as a build of layout 20 left it: no credential of an outbound exchange. Every
/// `WITHOUT_LAYOUT_` below begins with it, the later layout's first.
const WITHOUT_LAYOUT_21: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials;";

/// What layouts 22 to 20 added (ADR 0243, D6; ADR 0150, D5 and D6), dropped from a file this build made so that it is left as a
/// build of layout 19 left it: no request of an outbound exchange. Every `WITHOUT_LAYOUT_` below
/// begins with it, the later layout's first.
const WITHOUT_LAYOUT_20: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests;";

/// What layouts 22 to 19 changed (ADR 0243, D6; ADR 0150, D5 and D6), undone in a file this build made so that it is left as a
/// build of layout 18 left it: a put-if's first result and an append's sequence kept by an identity
/// with no incarnation. Every `WITHOUT_LAYOUT_` below begins with it, the later layout's first.
const WITHOUT_LAYOUT_19: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities;";

/// What layouts 22 to 18 changed (ADR 0243, D6; ADR 0150, D5 and D6; ADR 0243, D3), undone in a file this build made so
/// that it is left as a build of layout 17 left it: a put-if's first result and an append's sequence
/// kept by an identity with no incarnation, an entry of the journal with no version, and an observed
/// entry one per stream and origin id. Every `WITHOUT_LAYOUT_` below begins with it, the later
/// layout's first.
const WITHOUT_LAYOUT_18: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; \
     ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL;";

/// What layouts 22 to 17 changed (ADR 0243, D6; ADR 0150, D5 and D6; ADR 0243, D3; ADR 0152, D3), undone in a file this build made so
/// that it is left as a build of layout 16 left it: no version of an observed change and no
/// subscription of a member. Every `WITHOUT_LAYOUT_` below begins with it, the later layout's
/// first.
const WITHOUT_LAYOUT_17: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions;";

/// What layouts 22 to 16 changed (ADR 0243, D6; ADR 0150, D5 and D6; ADR 0243, D3; ADR 0152, D3; ADR 0182, D1 to D3), undone in a file
/// this build made so that it is left as a build of layout 15 left it: no version of an observed
/// change, no subscription of a member, no queue of a store binding and no identity. Every `WITHOUT_LAYOUT_` below begins with it, the later
/// layout's first.
const WITHOUT_LAYOUT_16: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions; \
     DROP TABLE queue_rows; DROP TABLE queue_heads; DROP TABLE store_identity;";

/// What layouts 22 to 15 changed (ADR 0243, D6; ADR 0150, D5 and D6; ADR 0243, D3; ADR 0152, D3; ADR 0182, D1 to D3; ADR 0152, D2),
/// undone in a file this build made so that it is left as a build of layout 14 left it: no version,
/// no subscription, no queue, no identity and no changelog of a published value. Every `WITHOUT_LAYOUT_` below begins with it,
/// the later layout's first.
const WITHOUT_LAYOUT_15: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions; \
     DROP TABLE queue_rows; DROP TABLE queue_heads; DROP TABLE store_identity; \
     DROP TABLE value_blobs; DROP TABLE value_rows; DROP TABLE value_logs;";

/// What layouts 15 and 14 added (ADR 0152, D2; ADR 0116, D5), dropped from a file this build made
/// so that it is left as a build of layout 13 left it: no changelog, and an entry of the journal
/// with nothing it was decided having read. Every `WITHOUT_LAYOUT_` below begins with it, the
/// later layout's first.
const WITHOUT_LAYOUT_14: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions; \
     DROP TABLE queue_rows; DROP TABLE queue_heads; DROP TABLE store_identity; \
     DROP TABLE value_blobs; DROP TABLE value_rows; DROP TABLE value_logs; \
     DROP TABLE journal_reads;";

/// What layouts 14 and 13 added (ADR 0116, D5 and D7), dropped from a file this build made so that
/// it is left as a build of layout 12 left it: an entry of the journal with no one it was said for
/// and nothing it was decided having read.
const WITHOUT_LAYOUT_13: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions; \
     DROP TABLE queue_rows; DROP TABLE queue_heads; DROP TABLE store_identity; \
     DROP TABLE value_blobs; DROP TABLE value_rows; DROP TABLE value_logs; \
     DROP TABLE journal_reads; \
     ALTER TABLE journal_entries DROP COLUMN actor_instance; \
     ALTER TABLE journal_entries DROP COLUMN actor_issuer; \
     ALTER TABLE journal_entries DROP COLUMN actor_subject; \
     ALTER TABLE journal_entries DROP COLUMN actor_proved_ms; \
     ALTER TABLE journal_entries DROP COLUMN actor_method;";

/// What layouts 13 and 12 changed (ADR 0114, D2), undone in a file this build made so that it is
/// left as a build of layout 11 left it: a session, its lease and its notes by the key alone, an
/// outbox entry with no machine, and no reader of the journal. Every `WITHOUT_LAYOUT_` below
/// begins with it, the later layout's first.
const WITHOUT_LAYOUT_12: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions; \
     DROP TABLE queue_rows; DROP TABLE queue_heads; DROP TABLE store_identity; \
     DROP TABLE value_blobs; DROP TABLE value_rows; DROP TABLE value_logs; \
     DROP TABLE journal_reads; \
     ALTER TABLE journal_entries DROP COLUMN actor_instance; \
     ALTER TABLE journal_entries DROP COLUMN actor_issuer; \
     ALTER TABLE journal_entries DROP COLUMN actor_subject; \
     ALTER TABLE journal_entries DROP COLUMN actor_proved_ms; \
     ALTER TABLE journal_entries DROP COLUMN actor_method; \
     DROP TABLE journal_readers; \
     CREATE TABLE sessions_9 (session TEXT PRIMARY KEY NOT NULL, state BLOB NOT NULL, \
     version INTEGER NOT NULL, earliest_due INTEGER); \
     INSERT INTO sessions_9 SELECT session, state, version, earliest_due FROM sessions; \
     DROP TABLE sessions; ALTER TABLE sessions_9 RENAME TO sessions; \
     CREATE INDEX sessions_by_due ON sessions (earliest_due, session) \
     WHERE earliest_due IS NOT NULL; \
     CREATE TABLE leases_9 (session TEXT PRIMARY KEY NOT NULL, owner TEXT NOT NULL, \
     fence INTEGER NOT NULL, expires_ms INTEGER NOT NULL); \
     INSERT INTO leases_9 SELECT session, owner, fence, expires_ms FROM leases; \
     DROP TABLE leases; ALTER TABLE leases_9 RENAME TO leases; \
     DROP INDEX outbox_notes_by_session; ALTER TABLE outbox_notes DROP COLUMN machine; \
     CREATE INDEX outbox_notes_by_session ON outbox_notes (session, id); \
     ALTER TABLE outbox_entries DROP COLUMN machine;";

/// The tables layout 9 added (ADR 0113), dropped from a file this build made so that it is left as
/// a build of layout 8 left it.
const WITHOUT_LAYOUT_9: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions; \
     DROP TABLE queue_rows; DROP TABLE queue_heads; DROP TABLE store_identity; \
     DROP TABLE value_blobs; DROP TABLE value_rows; DROP TABLE value_logs; \
     DROP TABLE journal_reads; \
     ALTER TABLE journal_entries DROP COLUMN actor_instance; \
     ALTER TABLE journal_entries DROP COLUMN actor_issuer; \
     ALTER TABLE journal_entries DROP COLUMN actor_subject; \
     ALTER TABLE journal_entries DROP COLUMN actor_proved_ms; \
     ALTER TABLE journal_entries DROP COLUMN actor_method; \
     DROP TABLE journal_readers; \
     CREATE TABLE sessions_9 (session TEXT PRIMARY KEY NOT NULL, state BLOB NOT NULL, \
     version INTEGER NOT NULL, earliest_due INTEGER); \
     INSERT INTO sessions_9 SELECT session, state, version, earliest_due FROM sessions; \
     DROP TABLE sessions; ALTER TABLE sessions_9 RENAME TO sessions; \
     CREATE INDEX sessions_by_due ON sessions (earliest_due, session) \
     WHERE earliest_due IS NOT NULL; \
     CREATE TABLE leases_9 (session TEXT PRIMARY KEY NOT NULL, owner TEXT NOT NULL, \
     fence INTEGER NOT NULL, expires_ms INTEGER NOT NULL); \
     INSERT INTO leases_9 SELECT session, owner, fence, expires_ms FROM leases; \
     DROP TABLE leases; ALTER TABLE leases_9 RENAME TO leases; \
     DROP INDEX outbox_notes_by_session; ALTER TABLE outbox_notes DROP COLUMN machine; \
     CREATE INDEX outbox_notes_by_session ON outbox_notes (session, id); \
     ALTER TABLE outbox_entries DROP COLUMN machine; \
     DROP TABLE member_offers; DROP TABLE members;";

/// The tables layouts 8 (ADR 0114) and 9 (ADR 0113) added, dropped from a file this build made so
/// that it is left as a build of layout 7 left it: the later layout's first.
const WITHOUT_LAYOUT_8: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions; \
     DROP TABLE queue_rows; DROP TABLE queue_heads; DROP TABLE store_identity; \
     DROP TABLE value_blobs; DROP TABLE value_rows; DROP TABLE value_logs; \
     DROP TABLE journal_reads; \
     ALTER TABLE journal_entries DROP COLUMN actor_instance; \
     ALTER TABLE journal_entries DROP COLUMN actor_issuer; \
     ALTER TABLE journal_entries DROP COLUMN actor_subject; \
     ALTER TABLE journal_entries DROP COLUMN actor_proved_ms; \
     ALTER TABLE journal_entries DROP COLUMN actor_method; \
     DROP TABLE journal_readers; \
     CREATE TABLE sessions_9 (session TEXT PRIMARY KEY NOT NULL, state BLOB NOT NULL, \
     version INTEGER NOT NULL, earliest_due INTEGER); \
     INSERT INTO sessions_9 SELECT session, state, version, earliest_due FROM sessions; \
     DROP TABLE sessions; ALTER TABLE sessions_9 RENAME TO sessions; \
     CREATE INDEX sessions_by_due ON sessions (earliest_due, session) \
     WHERE earliest_due IS NOT NULL; \
     CREATE TABLE leases_9 (session TEXT PRIMARY KEY NOT NULL, owner TEXT NOT NULL, \
     fence INTEGER NOT NULL, expires_ms INTEGER NOT NULL); \
     INSERT INTO leases_9 SELECT session, owner, fence, expires_ms FROM leases; \
     DROP TABLE leases; ALTER TABLE leases_9 RENAME TO leases; \
     DROP INDEX outbox_notes_by_session; ALTER TABLE outbox_notes DROP COLUMN machine; \
     CREATE INDEX outbox_notes_by_session ON outbox_notes (session, id); \
     ALTER TABLE outbox_entries DROP COLUMN machine; \
     DROP TABLE member_offers; DROP TABLE members; \
     DROP TABLE journal_entries; DROP TABLE journal_head;";

/// The tables layouts 7 (ADR 0109, D14) to 9 (ADR 0113) added, dropped from a file this build made
/// so that it is left as a build of layout 6 left it: the later layouts' first.
const WITHOUT_LAYOUT_7: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions; \
     DROP TABLE queue_rows; DROP TABLE queue_heads; DROP TABLE store_identity; \
     DROP TABLE value_blobs; DROP TABLE value_rows; DROP TABLE value_logs; \
     DROP TABLE journal_reads; \
     ALTER TABLE journal_entries DROP COLUMN actor_instance; \
     ALTER TABLE journal_entries DROP COLUMN actor_issuer; \
     ALTER TABLE journal_entries DROP COLUMN actor_subject; \
     ALTER TABLE journal_entries DROP COLUMN actor_proved_ms; \
     ALTER TABLE journal_entries DROP COLUMN actor_method; \
     DROP TABLE journal_readers; \
     CREATE TABLE sessions_9 (session TEXT PRIMARY KEY NOT NULL, state BLOB NOT NULL, \
     version INTEGER NOT NULL, earliest_due INTEGER); \
     INSERT INTO sessions_9 SELECT session, state, version, earliest_due FROM sessions; \
     DROP TABLE sessions; ALTER TABLE sessions_9 RENAME TO sessions; \
     CREATE INDEX sessions_by_due ON sessions (earliest_due, session) \
     WHERE earliest_due IS NOT NULL; \
     CREATE TABLE leases_9 (session TEXT PRIMARY KEY NOT NULL, owner TEXT NOT NULL, \
     fence INTEGER NOT NULL, expires_ms INTEGER NOT NULL); \
     INSERT INTO leases_9 SELECT session, owner, fence, expires_ms FROM leases; \
     DROP TABLE leases; ALTER TABLE leases_9 RENAME TO leases; \
     DROP INDEX outbox_notes_by_session; ALTER TABLE outbox_notes DROP COLUMN machine; \
     CREATE INDEX outbox_notes_by_session ON outbox_notes (session, id); \
     ALTER TABLE outbox_entries DROP COLUMN machine; \
     DROP TABLE member_offers; DROP TABLE members; \
     DROP TABLE journal_entries; DROP TABLE journal_head; \
     DROP TABLE audit_identities; DROP TABLE audit_checkpoints; \
     DROP TABLE audit_rows; DROP TABLE audit_heads;";

/// The tables layouts 6 (ADR 0109, D13) to 9 (ADR 0113) added, dropped from a file this build made
/// so that it is left as a build of layout 5 left it: the later layouts' first.
const WITHOUT_LAYOUT_6: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions; \
     DROP TABLE queue_rows; DROP TABLE queue_heads; DROP TABLE store_identity; \
     DROP TABLE value_blobs; DROP TABLE value_rows; DROP TABLE value_logs; \
     DROP TABLE journal_reads; \
     ALTER TABLE journal_entries DROP COLUMN actor_instance; \
     ALTER TABLE journal_entries DROP COLUMN actor_issuer; \
     ALTER TABLE journal_entries DROP COLUMN actor_subject; \
     ALTER TABLE journal_entries DROP COLUMN actor_proved_ms; \
     ALTER TABLE journal_entries DROP COLUMN actor_method; \
     DROP TABLE journal_readers; \
     CREATE TABLE sessions_9 (session TEXT PRIMARY KEY NOT NULL, state BLOB NOT NULL, \
     version INTEGER NOT NULL, earliest_due INTEGER); \
     INSERT INTO sessions_9 SELECT session, state, version, earliest_due FROM sessions; \
     DROP TABLE sessions; ALTER TABLE sessions_9 RENAME TO sessions; \
     CREATE INDEX sessions_by_due ON sessions (earliest_due, session) \
     WHERE earliest_due IS NOT NULL; \
     CREATE TABLE leases_9 (session TEXT PRIMARY KEY NOT NULL, owner TEXT NOT NULL, \
     fence INTEGER NOT NULL, expires_ms INTEGER NOT NULL); \
     INSERT INTO leases_9 SELECT session, owner, fence, expires_ms FROM leases; \
     DROP TABLE leases; ALTER TABLE leases_9 RENAME TO leases; \
     DROP INDEX outbox_notes_by_session; ALTER TABLE outbox_notes DROP COLUMN machine; \
     CREATE INDEX outbox_notes_by_session ON outbox_notes (session, id); \
     ALTER TABLE outbox_entries DROP COLUMN machine; \
     DROP TABLE member_offers; DROP TABLE members; \
     DROP TABLE journal_entries; DROP TABLE journal_head; \
     DROP TABLE audit_identities; DROP TABLE audit_checkpoints; \
     DROP TABLE audit_rows; DROP TABLE audit_heads; \
     DROP TABLE kv_first_results; DROP TABLE kv_numbers; DROP TABLE kv_values;";

/// The tables layouts 5 (ADR 0109, D10) to 9 (ADR 0113) added, dropped from a file this build made
/// so that it is left as a build of layout 4 or earlier left it: the later layouts' first.
const WITHOUT_LAYOUT_5: &str = "DROP TABLE fact_requests; DROP TABLE outbound_credentials; \
     DROP TABLE exchange_requests; \
     CREATE TABLE kv_first_results_18 (session TEXT NOT NULL, \
     invoke TEXT NOT NULL, start INTEGER NOT NULL, outcome TEXT NOT NULL, \
     version INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO kv_first_results_18 SELECT session, invoke, start, outcome, version \
     FROM kv_first_results; \
     DROP TABLE kv_first_results; ALTER TABLE kv_first_results_18 RENAME TO kv_first_results; \
     CREATE TABLE audit_identities_18 (session TEXT NOT NULL, invoke TEXT NOT NULL, \
     start INTEGER NOT NULL, sequence INTEGER NOT NULL, PRIMARY KEY (session, invoke, start)); \
     INSERT INTO audit_identities_18 SELECT session, invoke, start, sequence \
     FROM audit_identities; \
     DROP TABLE audit_identities; ALTER TABLE audit_identities_18 RENAME TO audit_identities; \
     DROP INDEX journal_by_origin; ALTER TABLE journal_entries DROP COLUMN version; \
     CREATE UNIQUE INDEX journal_by_origin ON journal_entries (name, origin) \
     WHERE origin IS NOT NULL; \
     DROP TABLE subscription_heads; DROP TABLE subscriptions; \
     DROP TABLE queue_rows; DROP TABLE queue_heads; DROP TABLE store_identity; \
     DROP TABLE value_blobs; DROP TABLE value_rows; DROP TABLE value_logs; \
     DROP TABLE journal_reads; \
     ALTER TABLE journal_entries DROP COLUMN actor_instance; \
     ALTER TABLE journal_entries DROP COLUMN actor_issuer; \
     ALTER TABLE journal_entries DROP COLUMN actor_subject; \
     ALTER TABLE journal_entries DROP COLUMN actor_proved_ms; \
     ALTER TABLE journal_entries DROP COLUMN actor_method; \
     DROP TABLE journal_readers; \
     CREATE TABLE sessions_9 (session TEXT PRIMARY KEY NOT NULL, state BLOB NOT NULL, \
     version INTEGER NOT NULL, earliest_due INTEGER); \
     INSERT INTO sessions_9 SELECT session, state, version, earliest_due FROM sessions; \
     DROP TABLE sessions; ALTER TABLE sessions_9 RENAME TO sessions; \
     CREATE INDEX sessions_by_due ON sessions (earliest_due, session) \
     WHERE earliest_due IS NOT NULL; \
     CREATE TABLE leases_9 (session TEXT PRIMARY KEY NOT NULL, owner TEXT NOT NULL, \
     fence INTEGER NOT NULL, expires_ms INTEGER NOT NULL); \
     INSERT INTO leases_9 SELECT session, owner, fence, expires_ms FROM leases; \
     DROP TABLE leases; ALTER TABLE leases_9 RENAME TO leases; \
     DROP INDEX outbox_notes_by_session; ALTER TABLE outbox_notes DROP COLUMN machine; \
     CREATE INDEX outbox_notes_by_session ON outbox_notes (session, id); \
     ALTER TABLE outbox_entries DROP COLUMN machine; \
     DROP TABLE member_offers; DROP TABLE members; \
     DROP TABLE journal_entries; DROP TABLE journal_head; \
     DROP TABLE audit_identities; DROP TABLE audit_checkpoints; \
     DROP TABLE audit_rows; DROP TABLE audit_heads; \
     DROP TABLE kv_first_results; DROP TABLE kv_numbers; DROP TABLE kv_values; \
     DROP INDEX outbox_notes_by_session; DROP TABLE outbox_notes; \
     DROP TABLE outbox_entries; DROP TABLE outbox_heads;";

/// ADR 0109, Open question 1: a file of layout 1 is brought to this build's layout when it is
/// opened, its sessions and its counter kept, and the keys of layout 2, the credentials of
/// layouts 3 and 4 and the outboxes of layout 5 are then kept in it.
#[test]
fn a_file_of_layout_1_is_brought_to_layout_5_with_its_sessions() {
    let scratch = Scratch::new("layout-1");
    Connection::open(scratch.database())
        .expect("a database of a build of layout 1")
        .execute_batch(LAYOUT_1_WITH_A_SESSION)
        .expect("its tables");
    let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 1");
    assert_eq!(
        store.get("k").expect("its session"),
        Some(Stored {
            state: b"old".to_vec(),
            version: 1,
            earliest_due: None,
        })
    );
    let layout: i64 = Connection::open(scratch.database())
        .expect("a second connection")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("its layout");
    assert_eq!(
        layout, LAYOUT,
        "the file was brought to this build's layout"
    );
    let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
    assert!(
        lease.fence > 1,
        "the counter goes on from the one layout 1 kept"
    );
    assert_eq!(
        store
            .outbox("phone")
            .expect("the outboxes of an upgraded file"),
        None
    );
    assert!(store
        .ids()
        .expect("the keys of an upgraded file")
        .is_empty());
    assert!(store
        .tokens()
        .expect("the tokens of an upgraded file")
        .is_empty());
}

/// ADR 0109, D3: a file of layout 2 is brought to this build's layout when it is opened, its keys
/// kept, and the credentials of layouts 3 and 4 are then kept in it.
#[test]
fn a_file_of_layout_2_is_brought_to_layout_5_with_its_keys() {
    let scratch = Scratch::new("layout-2");
    let kept = KeyRow {
        id: "generated:02".to_string(),
        key_use: KeyUse::Mac,
        algorithm: "HMAC-SHA-256".to_string(),
        wrapped: vec![0x5A; 72],
        label: "of layout 2".to_string(),
        created_ms: 1_000,
        state: KeyState::Active,
    };
    {
        let store = SqliteStore::open(scratch.database()).expect("making the store");
        store.insert(&kept, None).expect("keeping a key");
    }
    // What a build of layout 2 left: its tables and its number, and none of layout 3's or later.
    {
        let connection =
            Connection::open(scratch.database()).expect("a connection of a build of layout 2");
        connection
            .execute_batch(WITHOUT_LAYOUT_5)
            .expect("the file without layout 5's tables");
        connection
            .execute_batch(
                "DROP INDEX credential_tokens_by_name; DROP TABLE credential_tokens; \
                 DROP TABLE credential_pins; PRAGMA user_version = 2;",
            )
            .expect("the file as layout 2 left it");
    }
    let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 2");
    let layout: i64 = Connection::open(scratch.database())
        .expect("a second connection")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("its layout");
    assert_eq!(
        layout, LAYOUT,
        "the file was brought to this build's layout"
    );
    assert_eq!(store.key("generated:02").expect("its key"), Some(kept));
    assert_eq!(
        store
            .pin("phone", &[1; 32])
            .expect("a pin in the upgraded file"),
        [1; 32]
    );
}

/// ADR 0109, D8: a file of layout 3 is brought to this build's layout when it is opened, its
/// tokens kept with no sealed bytes beside them, and a token's sealed bytes are then kept in it.
#[test]
fn a_file_of_layout_3_is_brought_to_layout_5_with_its_tokens() {
    let scratch = Scratch::new("layout-3");
    // What a build of layout 3 left: its tables, a token in them, and its number.
    {
        drop(SqliteStore::open(scratch.database()).expect("making the store"));
        let connection =
            Connection::open(scratch.database()).expect("a connection of a build of layout 3");
        connection
            .execute_batch(WITHOUT_LAYOUT_5)
            .expect("the file without layout 5's tables");
        connection
            .execute_batch(
                "DROP INDEX credential_tokens_by_name; DROP TABLE credential_tokens; \
                 CREATE TABLE credential_tokens ( \
                     digest BLOB PRIMARY KEY NOT NULL, \
                     name TEXT NOT NULL, \
                     issued_ms INTEGER NOT NULL, \
                     expires_ms INTEGER NOT NULL, \
                     revoked INTEGER NOT NULL \
                 ); \
                 CREATE INDEX credential_tokens_by_name ON credential_tokens (name); \
                 INSERT INTO credential_tokens (digest, name, issued_ms, expires_ms, revoked) \
                 VALUES (zeroblob(32), 'phone', 1000, 2000, 0); \
                 PRAGMA user_version = 3;",
            )
            .expect("the file as layout 3 left it");
    }
    let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 3");
    let layout: i64 = Connection::open(scratch.database())
        .expect("a second connection")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("its layout");
    assert_eq!(
        layout, LAYOUT,
        "the file was brought to this build's layout"
    );
    let kept = TokenRow {
        digest: [0; 32],
        name: "phone".to_string(),
        issued_ms: 1_000,
        expires_ms: 2_000,
        revoked: false,
        sealed: Vec::new(),
    };
    assert_eq!(
        store.token(&[0; 32]).expect("its token"),
        Some(kept),
        "a token of layout 3 has no sealed bytes beside it"
    );
    assert!(store
        .reseal(&[0; 32], b"", b"sealed")
        .expect("sealed bytes kept beside it"));
    assert_eq!(
        store
            .token(&[0; 32])
            .expect("its token")
            .map(|row| row.sealed),
        Some(b"sealed".to_vec())
    );
}

/// ADR 0109, D10: a file of layout 4 is brought to layout 5 when it is opened, in place, its
/// sessions kept, and an outbox appended by a session's write is then kept in it.
#[test]
fn a_file_of_layout_4_is_brought_to_layout_5_and_keeps_an_outbox() {
    let scratch = Scratch::new("layout-4");
    let (lease, version) = {
        let store = SqliteStore::open(scratch.database()).expect("making the store");
        let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
        let version = store
            .put("k", b"of layout 4", None, 0, lease.fence)
            .expect("a session");
        (lease, version)
    };
    {
        let connection =
            Connection::open(scratch.database()).expect("a connection of a build of layout 4");
        connection
            .execute_batch(WITHOUT_LAYOUT_5)
            .expect("the file without layout 5's tables");
        connection
            .pragma_update(None, "user_version", 4)
            .expect("the file as layout 4 left it");
    }
    let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 4");
    let layout: i64 = Connection::open(scratch.database())
        .expect("a second connection")
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .expect("its layout");
    assert_eq!(
        layout, LAYOUT,
        "the file was brought to this build's layout"
    );
    assert_eq!(
        store.get("k").expect("its session").map(|held| held.state),
        Some(b"of layout 4".to_vec())
    );
    let written = store
        .write(
            "k",
            &Write {
                outbox: &[Append {
                    client: "phone",
                    incarnation: "0123456789abcdef0123456789abcdef",
                    sender: Some("k"),
                    under: None,
                    envelope: b"reply",
                }],
                now_ms: 5_000,
                ..Write::put(b"after", None, version, lease.fence)
            },
        )
        .expect("a write that appends to an outbox in the upgraded file");
    let numbers: Vec<Option<u64>> = written
        .appended
        .iter()
        .map(|kept| kept.as_ref().map(|kept| kept.number))
        .collect();
    assert_eq!(numbers, [Some(1)]);
}

/// ADR 0109, D10: an outbox is there when its file is opened again, its incarnation and its next
/// number with it, so a server that starts again numbers on where it stopped; so is a note an
/// expiry wrote, until the write of its session takes it.
#[test]
fn an_outbox_and_its_notes_are_there_when_the_file_is_opened_again() {
    let scratch = Scratch::new("outbox-reopen");
    let incarnation = "fedcba9876543210fedcba9876543210";
    let (lease, version) = {
        let store = SqliteStore::open(scratch.database()).expect("making the store");
        let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
        let appends = [
            Append {
                client: "phone",
                incarnation,
                sender: Some("k"),
                under: None,
                envelope: b"one",
            },
            Append {
                client: "phone",
                incarnation,
                sender: Some("k"),
                under: None,
                envelope: b"two",
            },
        ];
        let written = store
            .write(
                "k",
                &Write {
                    outbox: &appends,
                    now_ms: 1_000,
                    ..Write::put(b"sent two", None, 0, lease.fence)
                },
            )
            .expect("a session that sent two");
        let expiry = store
            .expire("phone", 1_001, 1)
            .expect("the first entry expired");
        assert_eq!(expiry.expired.len(), 1);
        (lease, written.version)
    };
    let store = SqliteStore::open(scratch.database()).expect("opening the store again");
    let outbox = store
        .outbox("phone")
        .expect("the outbox")
        .expect("the outbox is kept");
    assert_eq!(outbox.incarnation, incarnation);
    assert_eq!(outbox.next, 3, "the next number is kept");
    assert_eq!(
        outbox
            .entries
            .iter()
            .map(|entry| (entry.number, entry.envelope.clone()))
            .collect::<Vec<_>>(),
        vec![(2, b"two".to_vec())]
    );
    let notes = store.notes("k").expect("the session's notes");
    assert_eq!(notes.len(), 1, "the expiry's note is kept");
    assert_eq!(notes[0].number, 1);
    assert_eq!(
        store
            .get("k")
            .expect("the session")
            .and_then(|held| held.earliest_due),
        Some(0),
        "the session the note is for is due at once"
    );
    let appended = store
        .append(
            &[Append {
                client: "phone",
                incarnation: "another incarnation, not taken",
                sender: None,
                under: None,
                envelope: b"three",
            }],
            2_000,
        )
        .expect("an append after the restart");
    let kept = appended[0].as_ref().expect("an append that was kept");
    assert_eq!(kept.number, 3, "numbering goes on after the restart");
    assert_eq!(kept.incarnation, incarnation);
    store
        .write(
            "k",
            &Write {
                notes_through: notes[0].id,
                ..Write::put(b"told", None, version, lease.fence)
            },
        )
        .expect("a write that takes the note");
    assert!(store.notes("k").expect("the notes").is_empty());
}

/// ADR 0109, D3: the pins and tokens kept in the file are there when it is opened again, as a
/// server process that stops and starts again finds them, revocations included; a second secret
/// is still refused and an expired token is still expired.
#[test]
fn the_credentials_a_store_kept_are_there_when_its_file_is_opened_again() {
    let scratch = Scratch::new("credentials-reopen");
    let live = TokenRow {
        digest: [0x11; 32],
        name: "phone".to_string(),
        issued_ms: 1_000,
        expires_ms: 61_000,
        revoked: false,
        sealed: Vec::new(),
    };
    let revoked = TokenRow {
        digest: [0x22; 32],
        name: "tablet".to_string(),
        ..live.clone()
    };
    {
        let store = SqliteStore::open(scratch.database()).expect("making the store");
        store.pin("phone", &[0xA1; 32]).expect("phone's pin");
        store.pin("tablet", &[0xB2; 32]).expect("tablet's pin");
        store.issue(&live).expect("phone's token");
        store.issue(&revoked).expect("tablet's token");
        assert_eq!(
            store.revoke("tablet").expect("revoking tablet").count(),
            2,
            "tablet's token and its pin"
        );
    }
    let store = SqliteStore::open(scratch.database()).expect("opening the store again");
    assert_eq!(
        store.pinned("phone").expect("phone's pin"),
        Some([0xA1; 32].to_vec())
    );
    assert_eq!(
        store.pin("phone", &[0xFF; 32]).expect("a second secret"),
        [0xA1; 32],
        "the pin kept before the restart refuses a second secret after it"
    );
    assert_eq!(store.pinned("tablet").expect("tablet's pin"), None);
    let held = store
        .token(&[0x11; 32])
        .expect("phone's token")
        .expect("phone's token is kept");
    assert_eq!(held, live);
    assert!(held.live_at(60_999) && !held.live_at(61_000));
    assert_eq!(
        store.token(&[0x22; 32]).expect("tablet's token"),
        Some(TokenRow {
            revoked: true,
            ..revoked
        }),
        "a revocation is kept across the restart"
    );
}

/// The keys kept in the file are there when it is opened again, their generations and the naming
/// key with them (ADR 0109, D7).
#[test]
fn the_keys_a_store_kept_are_there_when_its_file_is_opened_again() {
    let scratch = Scratch::new("keys-reopen");
    let kept = KeyRow {
        id: "generated:00".to_string(),
        key_use: KeyUse::Sign,
        algorithm: "EdDSA".to_string(),
        wrapped: vec![0xAB; 57],
        label: "device".to_string(),
        created_ms: 1_700_000_000_000,
        state: KeyState::Active,
    };
    {
        let store = SqliteStore::open(scratch.database()).expect("making the store");
        store
            .insert(&kept, Some("generation"))
            .expect("keeping a key");
        store.keep_naming_key(&[0xCD; 57]).expect("a naming key");
        store.retire("generated:00").expect("retiring it");
    }
    let store = SqliteStore::open(scratch.database()).expect("opening the store again");
    assert_eq!(
        store.key("generated:00").expect("the key"),
        Some(KeyRow {
            state: KeyState::Retired,
            ..kept
        })
    );
    assert_eq!(
        store.generated_by("generation").expect("its generation"),
        Some("generated:00".to_string())
    );
    assert_eq!(
        store.naming_key().expect("the naming key"),
        Some(vec![0xCD; 57])
    );
}

#[test]
fn what_a_store_wrote_is_there_when_its_file_is_opened_again() {
    let scratch = Scratch::new("reopen");
    let (lease, version) = {
        let store = SqliteStore::open(scratch.database()).expect("making the store");
        let lease = store
            .acquire("k", "a", 1_000, 0)
            .expect("a lease on a new key");
        let version = store
            .put("k", b"saved", Some(500), 0, lease.fence)
            .expect("a first put");
        (lease, version)
    };

    let store = SqliteStore::open(scratch.database()).expect("opening the store again");
    assert_eq!(
        store.get("k").expect("a read"),
        Some(Stored {
            state: b"saved".to_vec(),
            version,
            earliest_due: Some(500),
        })
    );
    assert_eq!(
        store.due_before(LATEST_MOMENT, 10).expect("a listing"),
        vec![Due {
            key: "k".to_string(),
            due: 500
        }]
    );
    match store.acquire("k", "b", 1_000, 10) {
        Err(AcquireError::Held(held)) => assert_eq!(
            held,
            Held {
                owner: "a".to_string(),
                expires_ms: 1_000
            }
        ),
        other => panic!("the lease taken before the store was closed is not held: {other:?}"),
    }
    let next = store
        .put("k", b"again", None, version, lease.fence)
        .expect("a put under the lease taken before the store was closed");
    assert!(
        next > version && next > lease.fence,
        "the store's numbers started again: {next} after version {version} and fence {}",
        lease.fence
    );

    // WAL mode is kept in the file, so a connection that did not ask for it is in it too.
    let raw = Connection::open(scratch.database()).expect("a connection of another program");
    let mode: String = raw
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .expect("the journal mode");
    assert_eq!(mode, "wal");
}

#[test]
fn a_write_that_fails_part_of_the_way_through_leaves_nothing_of_itself() {
    let scratch = Scratch::new("partway");
    let store = SqliteStore::open(scratch.database()).expect("making the store");
    let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
    let version = store
        .put("k", b"before", Some(100), 0, lease.fence)
        .expect("a first put");
    let before = store.get("k").expect("a read");

    // Another program makes the row's write fail after the put has checked the lease and the
    // version and taken its number from the counter: the counter's step must go with the rest.
    let raw = Connection::open(scratch.database()).expect("a connection of another program");
    raw.execute_batch(
        "CREATE TRIGGER refuse_thirteen AFTER INSERT ON sessions WHEN NEW.earliest_due = 13 \
         BEGIN SELECT RAISE(ABORT, 'refused by the test'); END;",
    )
    .expect("the trigger");
    match store.put("k", b"during", Some(13), version, lease.fence) {
        Err(WriteError::Failed(_)) => {}
        other => panic!("a put the database refused gave {other:?}"),
    }
    assert_eq!(store.get("k").expect("a read"), before);
    assert_eq!(
        store.due_before(LATEST_MOMENT, 10).expect("a listing"),
        vec![Due {
            key: "k".to_string(),
            due: 100
        }]
    );

    raw.execute_batch("DROP TRIGGER refuse_thirteen")
        .expect("dropping the trigger");
    let after = store
        .put("k", b"after", Some(13), version, lease.fence)
        .expect("the same put once nothing refuses it");
    assert_eq!(
        after,
        version + 1,
        "the number the failed put took was not given back with the rest of it"
    );
}

/// ADR 0109, D15: an item of a batch the database refuses part of the way through (after it took
/// its number from the counter) is answered failed and leaves nothing of itself, its number
/// included, while the items before and after it are kept; and what the batch kept is there when
/// the file is opened again, so the batch was durable when it answered. Red if the store rolls an
/// item back with the whole transaction (the others lost) or not at all (its number kept).
#[test]
fn a_batch_item_that_fails_partway_leaves_nothing_and_the_rest_is_kept() {
    let scratch = Scratch::new("batch-partway");
    let (before, after, kept_before, kept_after) = {
        let store = SqliteStore::open(scratch.database()).expect("making the store");
        let before = store.acquire("before", "a", 1_000, 0).expect("a lease");
        let during = store.acquire("during", "a", 1_000, 0).expect("a lease");
        let after = store.acquire("after", "a", 1_000, 0).expect("a lease");

        // Another program makes the middle item's row fail after the item checked its lease and
        // its version and took its number from the counter.
        let raw = Connection::open(scratch.database()).expect("a connection of another program");
        raw.execute_batch(
            "CREATE TRIGGER refuse_thirteen AFTER INSERT ON sessions WHEN NEW.earliest_due = 13 \
             BEGIN SELECT RAISE(ABORT, 'refused by the test'); END;",
        )
        .expect("the trigger");
        let decided = store
            .write_many(&[
                Batched::Write {
                    key: "before",
                    write: Write::put(b"before", Some(100), 0, before.fence),
                },
                Batched::Write {
                    key: "during",
                    write: Write::put(b"during", Some(13), 0, during.fence),
                },
                Batched::Write {
                    key: "after",
                    write: Write::put(b"after", Some(300), 0, after.fence),
                },
            ])
            .expect("a batch the store could make");
        let version = |decided: &Decided| match decided {
            Ok(Committed::Written(written)) => written.version,
            other => panic!("an item that should have been kept gave {other:?}"),
        };
        let kept_before = version(&decided[0]);
        assert!(
            matches!(decided[1], Err(WriteError::Failed(_))),
            "an item the database refused gave {:?}",
            decided[1]
        );
        let kept_after = version(&decided[2]);
        assert_eq!(
            kept_after,
            kept_before + 1,
            "the number the failed item took was not given back with the rest of it"
        );
        raw.execute_batch("DROP TRIGGER refuse_thirteen")
            .expect("dropping the trigger");
        (before, after, kept_before, kept_after)
    };

    let store = SqliteStore::open(scratch.database()).expect("opening the store again");
    assert_eq!(
        store.get("before").expect("a read"),
        Some(Stored {
            state: b"before".to_vec(),
            version: kept_before,
            earliest_due: Some(100),
        })
    );
    assert_eq!(store.get("during").expect("a read"), None);
    assert_eq!(
        store.get("after").expect("a read"),
        Some(Stored {
            state: b"after".to_vec(),
            version: kept_after,
            earliest_due: Some(300),
        })
    );
    assert_eq!(
        store.due_before(LATEST_MOMENT, 10).expect("a listing"),
        vec![
            Due {
                key: "before".to_string(),
                due: 100
            },
            Due {
                key: "after".to_string(),
                due: 300
            },
        ]
    );
    store
        .put("before", b"again", None, kept_before, before.fence)
        .expect("a write under the lease taken before the file was opened again");
    store
        .put("after", b"again", None, kept_after, after.fence)
        .expect("a write under the lease taken before the file was opened again");
}

/// The file the child process of the test below opens.
const WAITS_FILE: &str = "SCE_SESSION_STORE_WAITS_FILE";

/// Longer than the child process waits before it is killed, so that nothing but its end lets go of
/// what it has.
const LONG: Duration = Duration::from_secs(60);

/// A child process, killed however the test that started it ends.
struct Killed(Child);

impl Killed {
    fn kill(&mut self) {
        self.0.kill().expect("a process that is killed");
        self.0.wait().expect("the process that was killed");
    }
}

impl Drop for Killed {
    fn drop(&mut self) {
        // One that ended already is no error here.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Whether another process has the turn at the store in `scratch` now (docs/adr/0248, D7).
fn the_turn_is_had(scratch: &Scratch) -> bool {
    let looks = Connection::open(scratch.path().join("sessions.db-turns")).expect("the turns");
    looks
        .busy_timeout(Duration::ZERO)
        .expect("a look that waits for nothing");
    let looked = Transaction::new_unchecked(&looks, TransactionBehavior::Immediate);
    match looked {
        Ok(_) => false,
        Err(error) if error.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => true,
        Err(error) => panic!("the turn could not be looked at: {error}"),
    }
}

/// A process that is killed while it has the turn, waiting for the database, leaves the turn free at
/// once (docs/adr/0248, D7). Red if a turn is anything a process has to give back: the next would
/// wait for a dead one.
#[test]
fn a_process_killed_while_it_has_the_turn_leaves_it_free() {
    if let Ok(file) = std::env::var(WAITS_FILE) {
        // The child: to open the store asks for the database, which is not let go of.
        let opened = SqliteStore::open_with_busy_timeout(file, LONG);
        panic!("the child was not killed: {:?}", opened.err());
    }
    let scratch = Scratch::new("turn-of-a-killed-process");
    let store = SqliteStore::open(scratch.database()).expect("making the store");
    let mut raw = Connection::open(scratch.database()).expect("a connection of another program");
    let holding = raw
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .expect("the write lock");
    let mut child = Killed(
        Command::new(std::env::current_exe().expect("this test's program"))
            .args([
                "--exact",
                "a_process_killed_while_it_has_the_turn_leaves_it_free",
            ])
            .env(WAITS_FILE, scratch.database())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the process that waits"),
    );
    // It has the turn for a moment as it opens the file of turns, and then for as long as it waits.
    let started = Instant::now();
    let mut had = 0;
    while had < 20 {
        assert!(
            started.elapsed() < LONG,
            "the process that waits took no turn"
        );
        std::thread::sleep(Duration::from_millis(5));
        had = if the_turn_is_had(&scratch) {
            had + 1
        } else {
            0
        };
    }

    child.kill();
    assert!(!the_turn_is_had(&scratch), "a dead process has the turn");
    holding.rollback().expect("letting the write lock go");
    store.acquire("k", "a", 1_000, 0).expect("a lease");
}

#[test]
fn a_write_that_cannot_take_the_write_lock_writes_nothing() {
    let scratch = Scratch::new("locked");
    let store = SqliteStore::open_with_busy_timeout(scratch.database(), Duration::ZERO)
        .expect("making the store");
    let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
    let version = store
        .put("k", b"before", Some(100), 0, lease.fence)
        .expect("a first put");

    let mut raw = Connection::open(scratch.database()).expect("a connection of another program");
    let holding = raw
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .expect("the write lock");
    match store.put("k", b"during", Some(5), version, lease.fence) {
        Err(WriteError::Failed(_)) => {}
        other => panic!("a put while another holds the write lock gave {other:?}"),
    }
    match store.acquire("other", "a", 1_000, 0) {
        Err(AcquireError::Failed(_)) => {}
        other => panic!("a lease while another holds the write lock gave {other:?}"),
    }
    holding.rollback().expect("letting the write lock go");

    assert_eq!(
        store.get("k").expect("a read"),
        Some(Stored {
            state: b"before".to_vec(),
            version,
            earliest_due: Some(100),
        })
    );
    store
        .put("k", b"after", Some(5), version, lease.fence)
        .expect("the same put once the lock is free");
}

#[test]
fn a_file_that_is_not_a_session_store_is_not_taken_for_one() {
    let foreign = Scratch::new("foreign");
    Connection::open(foreign.database())
        .expect("a database of another program")
        .execute_batch("CREATE TABLE notes (text TEXT);")
        .expect("its table");
    assert!(
        SqliteStore::open(foreign.database()).is_err(),
        "a database with tables of another program was taken for a session store"
    );

    let later = Scratch::new("later");
    drop(SqliteStore::open(later.database()).expect("making the store"));
    Connection::open(later.database())
        .expect("a connection of a later build")
        .pragma_update(None, "user_version", LAYOUT + 1)
        .expect("a layout of a later build");
    assert!(
        SqliteStore::open(later.database()).is_err(),
        "a database a later build laid out was read as this build's"
    );

    assert!(
        SqliteStore::open(":memory:").is_err(),
        "a database with no file, which cannot be in WAL mode, was taken for a durable store"
    );
}

/// The values of the key-value feature (ADR 0109, D13). The store keeps the session contract too,
/// whose `get`, `put` and `delete` share their names with this one's, so each call here names its
/// contract where both are in reach.
mod kv {
    use rusqlite::Connection;
    use sce_rust_session_store::{
        Identity, KvEntry, KvStore, Put, PutIf, SessionStore, SqliteStore,
    };

    use super::{LAYOUT, WITHOUT_LAYOUT_19, WITHOUT_LAYOUT_6};
    use crate::common::Scratch;

    /// The identity of the first start of the put-if `putif` in the session `s-1`, a session
    /// that holds no incarnation.
    const FIRST: Identity<'static> = Identity {
        session: "s-1",
        incarnation: None,
        invoke: "putif",
        start: 1,
    };

    /// The incarnation of the session `s-1` made again under its id (ADR 0150, D6).
    const MADE_AGAIN: [u8; 16] = [0x1C; 16];

    /// ADR 0109, D13: a file of layout 5 is brought to this build's layout when it is opened, in
    /// place, its sessions kept, and the values of the key-value feature are then kept in it,
    /// numbered from their own counter.
    #[test]
    fn a_file_of_layout_5_is_brought_to_this_layout_and_keeps_values() {
        let scratch = Scratch::new("layout-5");
        {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
            SessionStore::put(&store, "k", b"of layout 5", None, 0, lease.fence)
                .expect("a session");
        }
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 5");
            connection
                .execute_batch(WITHOUT_LAYOUT_6)
                .expect("the file without layout 6's tables");
            connection
                .pragma_update(None, "user_version", 5)
                .expect("the file as layout 5 left it");
        }
        let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 5");
        let layout: i64 = Connection::open(scratch.database())
            .expect("a second connection")
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("its layout");
        assert_eq!(
            layout, LAYOUT,
            "the file was brought to this build's layout"
        );
        assert_eq!(
            SessionStore::get(&store, "k")
                .expect("its session")
                .map(|held| held.state),
            Some(b"of layout 5".to_vec())
        );
        assert_eq!(
            KvStore::put(&store, "key", b"value", None).expect("a value in the upgraded file"),
            Put::Written {
                replaced: false,
                version: 1
            },
            "the feature's counter is its own, and starts at 0"
        );
    }

    /// ADR 0150, D6: a file of layout 18 is brought to this build's layout when it is opened, and
    /// the first result it kept is the first result of the identity with no incarnation, which a
    /// session restored from a saved state that held none still starts under; the same session
    /// made again under its id is another identity, whose first result is kept beside it. Red if
    /// the upgrade loses the rows, or keeps them under an incarnation.
    #[test]
    fn a_file_of_layout_17_keeps_its_first_results_under_the_identity_with_no_incarnation() {
        let scratch = Scratch::new("layout-17");
        {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            assert_eq!(
                store
                    .put_if("k", b"first", Some(0), None, Some(&FIRST))
                    .expect("a put-if"),
                PutIf::Written { version: 1 }
            );
        }
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 18");
            connection
                .execute_batch(WITHOUT_LAYOUT_19)
                .expect("the file as layout 18 laid it out");
            connection
                .pragma_update(None, "user_version", 18)
                .expect("the file as layout 18 left it");
        }
        let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 18");
        let layout: i64 = Connection::open(scratch.database())
            .expect("a second connection")
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("its layout");
        assert_eq!(
            layout, LAYOUT,
            "the file was brought to this build's layout"
        );
        assert_eq!(
            store.first_result(&FIRST).expect("its first result"),
            Some(PutIf::Written { version: 1 }),
            "kept under the identity with no incarnation"
        );
        let made_again = Identity {
            incarnation: Some(&MADE_AGAIN),
            ..FIRST
        };
        assert_eq!(
            store.first_result(&made_again).expect("no first result"),
            None,
            "not under an incarnation"
        );
        assert_eq!(
            store
                .put_if("k", b"again", Some(0), None, Some(&made_again))
                .expect("a put-if of the session made again"),
            PutIf::Unwritten { version: 1 },
            "judged against the store as it is"
        );
        let reopened = SqliteStore::open(scratch.database()).expect("opening the file again");
        assert_eq!(
            reopened
                .first_result(&made_again)
                .expect("its first result"),
            Some(PutIf::Unwritten { version: 1 })
        );
        assert_eq!(
            reopened.first_result(&FIRST).expect("the first one's"),
            Some(PutIf::Written { version: 1 })
        );
    }

    /// ADR 0109, D13: what the store kept of the feature is there when its file is opened again,
    /// and its counter goes on from where it stopped.
    #[test]
    fn the_values_and_first_results_are_there_when_the_file_is_opened_again() {
        let scratch = Scratch::new("kv-reopen");
        {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            KvStore::put(&store, "a", b"1", None).expect("a value");
            store
                .put_if("b", b"2", Some(0), None, Some(&FIRST))
                .expect("a put-if under an identity");
            KvStore::delete(&store, "a").expect("a removal");
        }
        let store = SqliteStore::open(scratch.database()).expect("opening the store again");
        assert_eq!(KvStore::get(&store, "a").expect("a removed key"), None);
        assert_eq!(
            KvStore::get(&store, "b").expect("the put-if's value"),
            Some(KvEntry {
                value: b"2".to_vec(),
                version: 2
            })
        );
        assert_eq!(
            store.first_result(&FIRST).expect("its first result"),
            Some(PutIf::Written { version: 2 })
        );
        assert_eq!(
            KvStore::put(&store, "a", b"3", None).expect("written again"),
            Put::Written {
                replaced: false,
                version: 4
            },
            "the counter goes on past the removal the closed file took"
        );
    }

    /// ADR 0109, D13: a put-if whose process stopped after its write and before its completion
    /// reached the machine is answered, after the restart, with the result the write made, and
    /// writes nothing more; and the write and its result are one transaction, so a process that
    /// stopped inside it left neither.
    #[test]
    fn a_put_if_stopped_between_its_write_and_its_completion_is_answered_with_its_first_result() {
        let scratch = Scratch::new("kv-killed");
        // The first process: the write is made, and the process goes before its answer leaves.
        {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            assert_eq!(
                store
                    .put_if("k", b"first", Some(0), None, Some(&FIRST))
                    .expect("the write"),
                PutIf::Written { version: 1 }
            );
        }
        // The second process: the restore starts the invocation again under its identity.
        let store = SqliteStore::open(scratch.database()).expect("the store after the restart");
        assert_eq!(
            store
                .put_if("k", b"first", Some(0), None, Some(&FIRST))
                .expect("the start repeated"),
            PutIf::Written { version: 1 },
            "its first result, where the store alone would answer a lost race at version 1"
        );
        assert_eq!(
            KvStore::get(&store, "k").expect("the value"),
            Some(KvEntry {
                value: b"first".to_vec(),
                version: 1
            }),
            "written once"
        );

        // A put-if that fails between its write and the keeping of its result leaves neither:
        // another program makes the result's row fail after the value was written.
        let raw = Connection::open(scratch.database()).expect("a connection of another program");
        raw.execute_batch(
            "CREATE TRIGGER refuse_results AFTER INSERT ON kv_first_results \
             BEGIN SELECT RAISE(ABORT, 'refused by the test'); END;",
        )
        .expect("the trigger");
        let second = Identity { start: 2, ..FIRST };
        assert!(
            store
                .put_if("k", b"second", Some(1), None, Some(&second))
                .is_err(),
            "the put-if failed with its result"
        );
        assert_eq!(
            KvStore::get(&store, "k").expect("the value"),
            Some(KvEntry {
                value: b"first".to_vec(),
                version: 1
            }),
            "the write went with its result"
        );
        raw.execute_batch("DROP TRIGGER refuse_results")
            .expect("dropping the trigger");
        assert_eq!(
            store
                .put_if("k", b"second", Some(1), None, Some(&second))
                .expect("the start judged again"),
            PutIf::Written { version: 2 },
            "a start that kept no result is judged again, and the number the failed one took \
             was given back with the rest of it"
        );
    }
}

/// The audit log (ADR 0109, D14).
mod audit {
    use rusqlite::Connection;
    use sce_rust_session_store::{
        AuditAppend, AuditHead, AuditRow, AuditStore, Identity, SessionStore, SqliteStore,
    };

    use super::{LAYOUT, WITHOUT_LAYOUT_7};
    use crate::common::Scratch;

    /// Row `sequence` of the stream `s`, its chain the sequence's bytes.
    fn row(sequence: u64) -> AuditRow {
        let mut chain = [0u8; 32];
        chain[24..].copy_from_slice(&sequence.to_be_bytes());
        AuditRow {
            stream: "s".to_string(),
            sequence,
            at_ms: sequence * 1_000,
            entry: format!("{{\"n\":{sequence}}}").into_bytes(),
            chain,
        }
    }

    /// ADR 0109, D14: a file of layout 6 is brought to this build's layout when it is opened, in
    /// place, its sessions kept, and an audit log is then kept in it.
    #[test]
    fn a_file_of_layout_6_is_brought_to_this_layout_and_keeps_an_audit_log() {
        let scratch = Scratch::new("layout-6");
        {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
            SessionStore::put(&store, "k", b"of layout 6", None, 0, lease.fence)
                .expect("a session");
        }
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 6");
            connection
                .execute_batch(WITHOUT_LAYOUT_7)
                .expect("the file without layout 7's tables");
            connection
                .pragma_update(None, "user_version", 6)
                .expect("the file as layout 6 left it");
        }
        let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 6");
        let layout: i64 = Connection::open(scratch.database())
            .expect("a second connection")
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("its layout");
        assert_eq!(
            layout, LAYOUT,
            "the file was brought to this build's layout"
        );
        assert_eq!(
            SessionStore::get(&store, "k")
                .expect("its session")
                .map(|held| held.state),
            Some(b"of layout 6".to_vec())
        );
        assert_eq!(
            store
                .audit_append(&row(1), None, None)
                .expect("a row in the upgraded file"),
            AuditAppend::Appended
        );
    }

    /// ADR 0109, D14: what the store kept of the log is there when its file is opened again: the
    /// rows, the checkpoints, the identities and the head, which retention left.
    #[test]
    fn the_audit_log_is_there_when_the_file_is_opened_again() {
        let scratch = Scratch::new("audit-reopen");
        let start = Identity {
            session: "s-1",
            incarnation: None,
            invoke: "audit",
            start: 1,
        };
        {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            store
                .audit_append(&row(1), None, Some(&start))
                .expect("a row under an identity");
            store
                .audit_append(&row(2), Some(b"signature"), None)
                .expect("a row with its checkpoint");
            store.audit_append(&row(3), None, None).expect("a row");
            store.audit_drop_through("s", 2).expect("a segment");
        }
        let store = SqliteStore::open(scratch.database()).expect("opening the store again");
        assert_eq!(
            store.audit_head("s").expect("the head"),
            AuditHead {
                sequence: 3,
                chain: row(3).chain
            }
        );
        assert_eq!(
            store.audit_rows("s", 0, 10).expect("the rows"),
            [row(3)],
            "the segment retention deleted is gone, the rest kept as written"
        );
        assert_eq!(
            store.audit_checkpoints("s").expect("the checkpoints").len(),
            1
        );
        assert_eq!(store.audit_first(&start).expect("its identity"), Some(1));
        assert_eq!(
            store
                .audit_append(&row(4), None, None)
                .expect("the next row"),
            AuditAppend::Appended,
            "numbered on from the head the closed file kept"
        );
    }

    /// ADR 0109, D14: an append, its checkpoint and its identity are one transaction, so a process
    /// that stopped inside it left none of them, and the head did not move.
    #[test]
    fn an_append_that_fails_part_of_the_way_through_leaves_nothing_of_itself() {
        let scratch = Scratch::new("audit-partway");
        let store = SqliteStore::open(scratch.database()).expect("making the store");
        store.audit_append(&row(1), None, None).expect("a row");
        let raw = Connection::open(scratch.database()).expect("a connection of another program");
        raw.execute_batch(
            "CREATE TRIGGER refuse_identities AFTER INSERT ON audit_identities \
             BEGIN SELECT RAISE(ABORT, 'refused by the test'); END;",
        )
        .expect("the trigger");
        let start = Identity {
            session: "s-1",
            incarnation: None,
            invoke: "audit",
            start: 1,
        };
        assert!(
            store
                .audit_append(&row(2), Some(b"signature"), Some(&start))
                .is_err(),
            "the append failed with its identity"
        );
        assert_eq!(store.audit_head("s").expect("the head").sequence, 1);
        assert_eq!(store.audit_rows("s", 0, 10).expect("the rows").len(), 1);
        assert!(store.audit_checkpoints("s").expect("none").is_empty());
        raw.execute_batch("DROP TRIGGER refuse_identities")
            .expect("dropping the trigger");
        assert_eq!(
            store
                .audit_append(&row(2), Some(b"signature"), Some(&start))
                .expect("the append made again"),
            AuditAppend::Appended
        );
    }
}

/// The journal (ADR 0114).
mod journal {
    use std::process::Command;
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use rusqlite::Connection;
    use sce_rust_session_store::{
        Actor, ActorName, AtPosition, Fact, FactData, Failure, Journal, JournalStore, Observation,
        Person, Read, SessionStore, SqliteStore, Stream, Write, WriteError, LATEST_MOMENT,
    };

    use super::{LAYOUT, WITHOUT_LAYOUT_13, WITHOUT_LAYOUT_14, WITHOUT_LAYOUT_8};
    use crate::common::Scratch;

    fn fact(data: &[u8]) -> Fact<'_> {
        Fact {
            schema: "entry.recorded",
            revision: 1,
            data: FactData::Bytes(data),
            valid_ms: None,
            actor: None,
            read: &[],
        }
    }

    /// A write that keeps `state` from `version` and appends `facts` at `now_ms`.
    fn keeps<'a>(
        state: &'a [u8],
        version: u64,
        fence: u64,
        facts: &'a [Fact<'a>],
        now_ms: u64,
    ) -> Write<'a> {
        Write {
            journal: Some(Journal {
                machine: "ledger",
                facts,
            }),
            now_ms,
            ..Write::put(state, None, version, fence)
        }
    }

    /// The position, the moment and the data of every entry `store` holds.
    fn entries(store: &SqliteStore) -> Vec<(u64, u64, String)> {
        store
            .after(0, 100)
            .expect("the journal")
            .entries
            .into_iter()
            .map(|entry| {
                (
                    entry.position,
                    entry.recorded_ms,
                    String::from_utf8(entry.data).expect("a text"),
                )
            })
            .collect()
    }

    /// The state of the session `k`, as text.
    fn state(store: &SqliteStore) -> Option<String> {
        store
            .get("k")
            .expect("a read")
            .map(|stored| String::from_utf8(stored.state).expect("a text"))
    }

    /// ADR 0114: a file of layout 7 is brought to this build's layout when it is opened, in place,
    /// its sessions kept, and a journal is then kept in it, from position 1.
    #[test]
    fn a_file_of_layout_7_is_brought_to_this_layout_and_keeps_a_journal() {
        let scratch = Scratch::new("layout-7");
        let (lease, version) = {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
            let version = store
                .put("k", b"of layout 7", None, 0, lease.fence)
                .expect("a session");
            (lease, version)
        };
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 7");
            connection
                .execute_batch(WITHOUT_LAYOUT_8)
                .expect("the file without layout 8's tables");
            connection
                .pragma_update(None, "user_version", 7)
                .expect("the file as layout 7 left it");
        }
        let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 7");
        let layout: i64 = Connection::open(scratch.database())
            .expect("a second connection")
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("its layout");
        assert_eq!(
            layout, LAYOUT,
            "the file was brought to this build's layout"
        );
        assert_eq!(state(&store).as_deref(), Some("of layout 7"));
        assert!(entries(&store).is_empty());
        store
            .write(
                "k",
                &keeps(b"after", version, lease.fence, &[fact(b"one")], 1_000),
            )
            .expect("a write that appends in the upgraded file");
        assert_eq!(entries(&store), [(1, 1_000, "one".to_string())]);
    }

    /// ADR 0116, D7: a file of layout 12 is brought to this build's layout when it is opened, in
    /// place: an entry it kept was said for nobody, and who a fact written after was said for, the
    /// instance and the whole person, is there when the file is opened again. Red if the upgrade
    /// adds no column for the actor, or a write or a read leaves one out.
    #[test]
    fn a_file_of_layout_12_is_brought_to_this_layout_and_keeps_who_a_fact_was_said_for() {
        let scratch = Scratch::new("layout-12");
        let (fence, version) = {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let lease = store.acquire("k", "a", 60_000, 0).expect("a lease");
            let version = store
                .write(
                    "k",
                    &keeps(b"one", 0, lease.fence, &[fact(b"before")], 1_000),
                )
                .expect("a write of layout 12")
                .version;
            (lease.fence, version)
        };
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 12");
            connection
                .execute_batch(WITHOUT_LAYOUT_13)
                .expect("the file as layout 12 laid it out");
            connection
                .pragma_update(None, "user_version", 12)
                .expect("the file as layout 12 left it");
        }
        let alice = Actor {
            instance: "a1",
            issuer: "https://id.example",
            subject: "alice",
            proved_ms: 1_700_000_000_000,
            method: "pwd",
        };
        {
            let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 12");
            let layout: i64 = Connection::open(scratch.database())
                .expect("a second connection")
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .expect("its layout");
            assert_eq!(
                layout, LAYOUT,
                "the file was brought to this build's layout"
            );
            let said = Fact {
                actor: Some(alice),
                ..fact(b"after")
            };
            store
                .write("k", &keeps(b"two", version, fence, &[said], 2_000))
                .expect("a write that appends a fact said for a person");
        }
        let reopened = SqliteStore::open(scratch.database()).expect("opening the file again");
        let actors: Vec<(String, Option<ActorName>)> = reopened
            .stream(
                Stream::Session {
                    machine: "ledger",
                    key: "k",
                },
                0,
                10,
            )
            .expect("the stream")
            .entries
            .into_iter()
            .map(|entry| (String::from_utf8(entry.data).expect("a text"), entry.actor))
            .collect();
        assert_eq!(
            actors,
            [
                ("before".to_string(), None),
                (
                    "after".to_string(),
                    Some(ActorName {
                        instance: "a1".to_string(),
                        person: Person {
                            issuer: "https://id.example".to_string(),
                            subject: "alice".to_string(),
                            proved_ms: 1_700_000_000_000,
                            method: "pwd".to_string(),
                        },
                    })
                ),
            ]
        );
    }

    /// ADR 0116, D5: a file of layout 13 is brought to this build's layout when it is opened, in
    /// place: an entry it kept was decided having read nothing, and what a fact written after was
    /// decided having read, each journal in the order the write gave it, is there when the file is
    /// opened again. Red if the upgrade adds no table for the reads, or a write or a read leaves
    /// them out.
    #[test]
    fn a_file_of_layout_13_is_brought_to_this_layout_and_keeps_what_a_fact_read() {
        let scratch = Scratch::new("layout-13");
        let (fence, version) = {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let lease = store.acquire("k", "a", 60_000, 0).expect("a lease");
            let version = store
                .write(
                    "k",
                    &keeps(b"one", 0, lease.fence, &[fact(b"before")], 1_000),
                )
                .expect("a write of layout 13")
                .version;
            (lease.fence, version)
        };
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 13");
            connection
                .execute_batch(WITHOUT_LAYOUT_14)
                .expect("the file as layout 13 laid it out");
            connection
                .pragma_update(None, "user_version", 13)
                .expect("the file as layout 13 left it");
        }
        // Not in the order of their names: the store keeps the order the write gave.
        let read = [
            Read {
                journal: "tellers".to_string(),
                through: 40,
            },
            Read {
                journal: "directory".to_string(),
                through: 7,
            },
        ];
        {
            let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 13");
            let layout: i64 = Connection::open(scratch.database())
                .expect("a second connection")
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .expect("its layout");
            assert_eq!(
                layout, LAYOUT,
                "the file was brought to this build's layout"
            );
            let said = Fact {
                read: &read,
                ..fact(b"after")
            };
            store
                .write("k", &keeps(b"two", version, fence, &[said], 2_000))
                .expect("a write that appends a fact decided having read");
        }
        let reopened = SqliteStore::open(scratch.database()).expect("opening the file again");
        let reads: Vec<(String, Vec<Read>)> = reopened
            .stream(
                Stream::Session {
                    machine: "ledger",
                    key: "k",
                },
                0,
                10,
            )
            .expect("the stream")
            .entries
            .into_iter()
            .map(|entry| (String::from_utf8(entry.data).expect("a text"), entry.read))
            .collect();
        assert_eq!(
            reads,
            [
                ("before".to_string(), Vec::new()),
                ("after".to_string(), read.to_vec()),
            ]
        );
    }

    /// ADR 0114, D3 and D5: what the store kept of the journal is there when its file is opened
    /// again; its positions go on from where they stopped, its moments do not go back to a clock
    /// that did, and an origin id it kept is a repeat.
    #[test]
    fn the_journal_is_there_when_the_file_is_opened_again() {
        let scratch = Scratch::new("journal-reopen");
        let (fence, version, observed) = {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let lease = store.acquire("k", "a", LATEST_MOMENT, 0).expect("a lease");
            let version = store
                .write("k", &keeps(b"s", 0, lease.fence, &[fact(b"one")], 5_000))
                .expect("a write that appends")
                .version;
            let observed = store
                .observe("bank", "tx-1", b"", &fact(b"two"), 6_000)
                .expect("an observation");
            (lease.fence, version, observed)
        };
        let store = SqliteStore::open(scratch.database()).expect("opening the store again");
        assert_eq!(
            entries(&store),
            [(1, 5_000, "one".to_string()), (2, 6_000, "two".to_string())]
        );
        assert_eq!(store.after(0, 0).expect("the horizon").horizon, 2);
        assert_eq!(
            store
                .observe("bank", "tx-1", b"", &fact(b"again"), 7_000)
                .expect("the observation repeated"),
            Observation::Repeated {
                position: observed.position()
            }
        );
        store
            .write("k", &keeps(b"s", version, fence, &[fact(b"three")], 1_000))
            .expect("a write after the restart, by a clock that went back");
        assert_eq!(
            entries(&store)[2],
            (3, 6_000, "three".to_string()),
            "numbered on and recorded on from what the closed file kept"
        );
    }

    /// What the maker of a fact's bytes sees from inside the transaction that gave the position.
    struct FromInside {
        /// Another connection, which waits for no lock.
        other: SqliteStore,
        fence: u64,
        /// The position given, the horizon another connection is told, and how many entries it
        /// reads.
        seen: Mutex<Vec<(u64, u64, usize)>>,
        /// Whether a write of the other connection, which would be given a position of its own, was
        /// made.
        wrote: Mutex<bool>,
    }

    impl AtPosition for FromInside {
        fn bytes(&self, position: u64) -> Result<Vec<u8>, Failure> {
            let page = self.other.after(0, 100)?;
            self.seen
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((position, page.horizon, page.entries.len()));
            let facts = [fact(b"beside")];
            let beside = self
                .other
                .write("other", &keeps(b"s", 0, self.fence, &facts, 1_000));
            if !matches!(beside, Err(WriteError::Failed(_))) {
                *self.wrote.lock().unwrap_or_else(PoisonError::into_inner) = true;
            }
            Ok(b"made".to_vec())
        }
    }

    /// ADR 0114, D3: the store's horizon is its head because a position is given inside the one
    /// transaction that writes: while it is open, no other transaction can begin, so none takes a
    /// position, and a reader's horizon stands below the position given. Red if a position is
    /// taken before the write lock is held, or the horizon is read from anything a transaction
    /// that has not committed moves.
    #[test]
    fn a_position_is_given_inside_the_transaction_that_commits_it() {
        let scratch = Scratch::new("journal-inside");
        let store = SqliteStore::open(scratch.database()).expect("making the store");
        let lease = store.acquire("k", "a", LATEST_MOMENT, 0).expect("a lease");
        let other = store
            .acquire("other", "a", LATEST_MOMENT, 0)
            .expect("a lease on another key");
        let version = store
            .write("k", &keeps(b"s", 0, lease.fence, &[fact(b"first")], 1_000))
            .expect("a first entry")
            .version;
        let inside = FromInside {
            other: SqliteStore::open_with_busy_timeout(scratch.database(), Duration::ZERO)
                .expect("another connection, opened before the write lock is taken"),
            fence: other.fence,
            seen: Mutex::new(Vec::new()),
            wrote: Mutex::new(false),
        };
        let made = Fact {
            data: FactData::AtPosition(&inside),
            ..fact(b"")
        };
        store
            .write(
                "k",
                &keeps(b"s", version, lease.fence, &[made, made], 1_000),
            )
            .expect("a write whose facts look from inside it");
        assert_eq!(
            *inside.seen.lock().unwrap_or_else(PoisonError::into_inner),
            [(2, 1, 1), (3, 1, 1)],
            "a reader saw a position of a transaction that has not committed"
        );
        assert!(
            !*inside.wrote.lock().unwrap_or_else(PoisonError::into_inner),
            "a second transaction wrote while one was open"
        );
        let page = store.after(0, 100).expect("the journal");
        assert_eq!((page.horizon, page.entries.len()), (3, 3));
        inside
            .other
            .write(
                "other",
                &keeps(b"s", 0, other.fence, &[fact(b"beside")], 1_000),
            )
            .expect("the other connection's write once the first committed");
        assert_eq!(
            entries(&store).last().map(|(position, _, _)| *position),
            Some(4)
        );
    }

    /// The file a child process of the test below writes, and the point it stops at.
    const KILLED_FILE: &str = "SCE_SESSION_STORE_KILLED_FILE";
    const KILLED_AT: &str = "SCE_SESSION_STORE_KILLED_AT";
    /// The points: while the bytes of the first or the second fact of a write are made, inside its
    /// transaction, and once the write answered.
    const POINTS: [&str; 3] = ["first fact", "second fact", "answered"];
    /// What the child's process exits with where it stops.
    const KILLED: i32 = 86;

    /// The bytes of a fact, made by a process that stops there: nothing is unwound, dropped or
    /// rolled back.
    struct Stops;

    impl AtPosition for Stops {
        fn bytes(&self, _: u64) -> Result<Vec<u8>, Failure> {
            std::process::exit(KILLED)
        }
    }

    /// The child: a first write that commits, and a second that stops at `point`.
    fn write_and_stop(file: &str, point: &str) -> ! {
        let store = SqliteStore::open(file).expect("the store of the process that stops");
        let lease = store.acquire("k", "a", LATEST_MOMENT, 0).expect("a lease");
        let version = store
            .write("k", &keeps(b"one", 0, lease.fence, &[fact(b"1")], 1_000))
            .expect("a first write")
            .version;
        let stops = Fact {
            data: FactData::AtPosition(&Stops),
            ..fact(b"")
        };
        let facts = match point {
            "first fact" => [stops, fact(b"3")],
            "second fact" => [fact(b"2"), stops],
            _ => [fact(b"2"), fact(b"3")],
        };
        store
            .write("k", &keeps(b"two", version, lease.fence, &facts, 2_000))
            .expect("a second write");
        std::process::exit(KILLED)
    }

    /// `NothingLost` of docs/formal/EventJournal.tla: a process stopped at any point of a write
    /// left its state and its entries together or neither, whoever opens the file next; and the
    /// positions go on above every one a reader saw.
    #[test]
    fn a_process_stopped_inside_a_write_left_its_state_and_its_entries_or_neither() {
        if let (Ok(file), Ok(point)) = (std::env::var(KILLED_FILE), std::env::var(KILLED_AT)) {
            write_and_stop(&file, &point);
        }
        for point in POINTS {
            let scratch = Scratch::new("journal-killed");
            let stopped = Command::new(std::env::current_exe().expect("this test's program"))
                .args([
                    "--exact",
                    "journal::a_process_stopped_inside_a_write_left_its_state_and_its_entries_or_neither",
                ])
                .env(KILLED_FILE, scratch.database())
                .env(KILLED_AT, point)
                .output()
                .expect("the process that stops");
            assert_eq!(
                stopped.status.code(),
                Some(KILLED),
                "the process did not stop at '{point}': {}",
                String::from_utf8_lossy(&stopped.stdout)
            );
            let store = SqliteStore::open(scratch.database()).expect("the store after the stop");
            let data: Vec<String> = entries(&store).into_iter().map(|entry| entry.2).collect();
            let (expected_state, expected) = if point == "answered" {
                ("two", vec!["1", "2", "3"])
            } else {
                ("one", vec!["1"])
            };
            assert_eq!(
                (state(&store).as_deref(), data),
                (
                    Some(expected_state),
                    expected.into_iter().map(str::to_string).collect()
                ),
                "a process stopped at '{point}' left one without the other"
            );

            let before = entries(&store).last().map_or(0, |entry| entry.0);
            let version = store
                .get("k")
                .expect("a read")
                .map_or(0, |stored| stored.version);
            let lease = store
                .acquire("k", "a", LATEST_MOMENT, 0)
                .expect("the key taken over");
            store
                .write(
                    "k",
                    &keeps(b"three", version, lease.fence, &[fact(b"next")], 3_000),
                )
                .expect("a write after the stop");
            let stream = Stream::Session {
                machine: "ledger",
                key: "k",
            };
            let last = store
                .stream(stream, before, 10)
                .expect("the entries after the stop")
                .entries;
            assert_eq!(last.len(), 1);
            assert!(last[0].position > before);
        }
    }
}

/// The members of open machines (ADR 0113, D4 and D5) in a file of its own.
mod members {
    use rusqlite::Connection;
    use sce_rust_session_store::{
        Admission, Conflict, Delegation, Joining, MembershipStore, Person, SessionStore,
        SqliteStore, Terms, Under, Write, WriteError,
    };

    use super::{LAYOUT, WITHOUT_LAYOUT_9};
    use crate::common::Scratch;

    const TERMS: Terms = Terms {
        lease_ms: 10_000,
        provisional_ms: 1_000,
        max_members: 4,
    };

    /// The members as a build of layout 9 kept them, its tables as it made them, with one member a
    /// session kept, leased until 5000.
    const LAYOUT_9_MEMBERS: &str = "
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
        INSERT INTO members (member, incarnation, mark, expires_ms, kept, lease_ms)
            VALUES ('phone/a1', 7, 3, 5000, 1, 10000);
        INSERT INTO member_offers (member, incarnation, nonce, expires_ms)
            VALUES ('phone/c3', 8, 'n1', 5000);
    ";

    /// ADR 0116, D1: a file of layout 9 is brought to this build's layout when it is opened, in
    /// place: a member it held acts for nobody and ends at its lease, which the upgrade keeps as
    /// the moment it ends, and a member that acts for a person is then kept in it. Red if the
    /// upgrade leaves a member of layout 9 no end, which a sweep takes for one that ran out.
    #[test]
    fn a_file_of_layout_9_is_brought_to_this_layout_and_its_members_act_for_nobody() {
        let scratch = Scratch::new("layout-9");
        drop(SqliteStore::open(scratch.database()).expect("making the store"));
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 9");
            connection
                .execute_batch(WITHOUT_LAYOUT_9)
                .expect("the file without the members of this layout");
            connection
                .execute_batch(LAYOUT_9_MEMBERS)
                .expect("the members as layout 9 kept them");
            connection
                .pragma_update(None, "user_version", 9)
                .expect("the file as layout 9 left it");
        }
        let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 9");
        let layout: i64 = Connection::open(scratch.database())
            .expect("a second connection")
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("its layout");
        assert_eq!(
            layout, LAYOUT,
            "the file was brought to this build's layout"
        );
        let member = store
            .membership("phone/a1")
            .expect("reading")
            .member
            .expect("the member of layout 9");
        assert_eq!(
            (member.incarnation, member.mark, member.expires_ms),
            (7, 3, 5_000)
        );
        assert_eq!(member.delegation, None, "it acts for nobody");
        assert_eq!(
            store
                .membership("phone/c3")
                .expect("reading")
                .offer
                .map(|offer| offer.joining),
            Some(Joining::Exchange),
            "an offer of layout 9 waits for an exchange"
        );
        assert_eq!(
            store.end_expired(4_999, 10).expect("sweeping"),
            Vec::new(),
            "it ends at its lease and not before"
        );
        assert_eq!(
            store
                .admit("phone/a1", 7, 3, TERMS, 4_000)
                .expect("an exchange"),
            Admission::Current { mark: 3 }
        );
        let alice = Delegation {
            person: Person {
                issuer: "https://id.example".to_string(),
                subject: "alice".to_string(),
                proved_ms: 3_900,
                method: "pwd".to_string(),
            },
            until_ms: 9_000,
            sealed: Vec::new(),
        };
        let offered = store
            .offer("phone/b2", "n1", 1_000, 4_000)
            .expect("a join in the upgraded file");
        assert!(matches!(
            store.admit_as(
                "phone/b2",
                offered.incarnation,
                1,
                Some(&alice),
                TERMS,
                4_000
            ),
            Ok(Admission::Confirmed { .. })
        ));
        assert_eq!(
            SqliteStore::open(scratch.database())
                .expect("another connection")
                .membership("phone/b2")
                .expect("reading")
                .member
                .and_then(|member| member.delegation),
            Some(alice)
        );
    }

    /// ADR 0113: a file of layout 8 is brought to this build's layout when it is opened, in place,
    /// its sessions kept, and members are then kept in it.
    #[test]
    fn a_file_of_layout_8_is_brought_to_this_layout_and_keeps_members() {
        let scratch = Scratch::new("layout-8");
        {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
            store
                .put("k", b"of layout 8", None, 0, lease.fence)
                .expect("a session");
        }
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 8");
            connection
                .execute_batch(WITHOUT_LAYOUT_9)
                .expect("the file without layout 9's tables");
            connection
                .pragma_update(None, "user_version", 8)
                .expect("the file as layout 8 left it");
        }
        let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 8");
        let layout: i64 = Connection::open(scratch.database())
            .expect("a second connection")
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("its layout");
        assert_eq!(
            layout, LAYOUT,
            "the file was brought to this build's layout"
        );
        assert_eq!(
            store
                .get("k")
                .expect("its session")
                .map(|stored| stored.state),
            Some(b"of layout 8".to_vec())
        );
        let offered = store
            .offer("phone/a1", "n1", 1_000, 0)
            .expect("a join in the upgraded file");
        assert!(matches!(
            store.admit("phone/a1", offered.incarnation, 1, TERMS, 0),
            Ok(Admission::Confirmed { .. })
        ));
    }

    /// docs/formal/OpenInstances.tla, `SCrash`: what the store holds of a member is there when
    /// its file is opened again, its mark the one it held, and the condition of a write is judged
    /// against it; an incarnation drawn after is above every one drawn before.
    #[test]
    fn the_members_are_there_when_the_file_is_opened_again() {
        let scratch = Scratch::new("members-reopen");
        let (incarnation, fence) = {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let offered = store.offer("phone/a1", "n1", 1_000, 0).expect("a join");
            store
                .admit("phone/a1", offered.incarnation, 4, TERMS, 0)
                .expect("a confirmation");
            assert_eq!(
                store
                    .admit("phone/a1", offered.incarnation, 6, TERMS, 100)
                    .expect("an exchange"),
                Admission::Current { mark: 6 }
            );
            let lease = store.acquire("k", "a", 60_000, 0).expect("a lease");
            (offered.incarnation, lease.fence)
        };
        let store = SqliteStore::open(scratch.database()).expect("opening the store again");
        let member = store
            .membership("phone/a1")
            .expect("reading")
            .member
            .expect("the member outlives the process");
        assert_eq!((member.incarnation, member.mark), (incarnation, 6));
        let under = [Under {
            member: "phone/a1",
            incarnation,
        }];
        let written = store
            .write(
                "k",
                &Write {
                    now_ms: 200,
                    under: &under,
                    ..Write::put(b"kept", None, 0, fence)
                },
            )
            .expect("a write under the member's incarnation");
        let next = store
            .offer("phone/a1", "n2", 1_000, 300)
            .expect("another join");
        assert!(next.incarnation > incarnation);
        store
            .admit("phone/a1", next.incarnation, 1, TERMS, 300)
            .expect("its confirmation");
        assert!(matches!(
            store.write(
                "k",
                &Write {
                    now_ms: 400,
                    under: &under,
                    ..Write::put(b"late", None, written.version, fence)
                },
            ),
            Err(WriteError::Conflict(Conflict::Incarnation { .. }))
        ));
    }
}

/// ADR 0114, D2: a session is its machine and its key, from layout 12.
mod machines {
    use rusqlite::Connection;
    use sce_rust_session_store::{Due, SessionStore, SqliteStore, LATEST_MOMENT};

    use super::{LAYOUT, WITHOUT_LAYOUT_12};
    use crate::common::Scratch;

    /// A file of layout 11 is brought to this build's layout when it is opened, in place: each
    /// session and lease it kept is the one machine's it kept, which the empty name stands for, and
    /// the sessions of another machine are then kept beside them, an equal key apart. Red if the
    /// upgrade loses a session or a lease, or keeps a session by its key alone.
    #[test]
    fn a_file_of_layout_11_is_brought_to_this_layout_and_keeps_machines_apart() {
        let scratch = Scratch::new("layout-11");
        let fence = {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let lease = store.acquire("k", "a", 60_000, 0).expect("a lease");
            store
                .put("k", b"of layout 11", Some(5), 0, lease.fence)
                .expect("a session");
            lease.fence
        };
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 11");
            connection
                .execute_batch(WITHOUT_LAYOUT_12)
                .expect("the file as layout 11 laid it out");
            connection
                .pragma_update(None, "user_version", 11)
                .expect("the file as layout 11 left it");
        }
        let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 11");
        let layout: i64 = Connection::open(scratch.database())
            .expect("a second connection")
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("its layout");
        assert_eq!(
            layout, LAYOUT,
            "the file was brought to this build's layout"
        );
        let stored = store
            .get("k")
            .expect("its session")
            .expect("the session layout 11 kept");
        assert_eq!(stored.state, b"of layout 11".to_vec());
        assert_eq!(
            store.due_before(LATEST_MOMENT, 8).expect("its dues"),
            [Due {
                key: "k".to_string(),
                due: 5,
            }]
        );
        let version = store
            .put("k", b"written again", None, stored.version, fence)
            .expect("a write under the lease layout 11 granted");
        let rooms = store.of_machine("rooms");
        assert_eq!(
            rooms.get("k").expect("a read of another machine's key"),
            None,
            "a session of layout 11 is the one machine's it kept"
        );
        let lease = rooms
            .acquire("k", "b", 60_000, 0)
            .expect("a lease on another machine's key, while the first is held");
        rooms
            .put("k", b"a room", None, 0, lease.fence)
            .expect("another machine's session of the key");
        assert_eq!(
            store.get("k").expect("a read").map(|stored| stored.version),
            Some(version),
            "a session of another machine wrote over the first"
        );
        assert!(
            rooms
                .due_before(LATEST_MOMENT, 8)
                .expect("the other machine's dues")
                .is_empty(),
            "a machine lists another's dues"
        );
    }
}

/// ADR 0152, D2: the changelogs of published values, from layout 15.
mod values {
    use rusqlite::Connection;
    use sce_rust_session_store::{
        Cursor, Edit, Owed, Published, Row, SessionStore, SqliteStore, ValueRow, ValueStore,
        ValueWrite, Write,
    };

    use super::{LAYOUT, WITHOUT_LAYOUT_15};
    use crate::common::Scratch;

    /// A file of layout 14 is brought to this build's layout when it is opened, in place, its
    /// sessions kept, and a changelog is then kept in it, its rows and the grants of the blobs they
    /// name there when the file is opened again. Red if the upgrade adds no table for the
    /// changelogs.
    #[test]
    fn a_file_of_layout_14_is_brought_to_this_layout_and_keeps_values() {
        let scratch = Scratch::new("layout-14");
        let (fence, version) = {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let lease = store.acquire("k", "a", 60_000, 0).expect("a lease");
            let version = store
                .put("k", b"of layout 14", None, 0, lease.fence)
                .expect("a put of layout 14");
            (lease.fence, version)
        };
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 14");
            connection
                .execute_batch(WITHOUT_LAYOUT_15)
                .expect("the file as layout 14 laid it out");
            connection
                .pragma_update(None, "user_version", 14)
                .expect("the file as layout 14 left it");
        }
        let room = Published {
            value: "room",
            viewer: "",
        };
        let address = [9_u8; 32];
        let blobs = [address];
        let rows = [Row {
            key: b"a",
            bytes: b"one",
            blobs: &blobs,
        }];
        let values = [ValueWrite {
            of: room,
            edit: Edit::Start {
                generation: &[5; 16],
                rows: &rows,
            },
        }];
        let written = {
            let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 14");
            let layout: i64 = Connection::open(scratch.database())
                .expect("a second connection")
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .expect("its layout");
            assert_eq!(
                layout, LAYOUT,
                "the file was brought to this build's layout"
            );
            assert_eq!(
                SessionStore::get(&store, "k")
                    .expect("a read")
                    .map(|stored| stored.state),
                Some(b"of layout 14".to_vec())
            );
            store
                .write(
                    "k",
                    &Write {
                        values: &values,
                        now_ms: 1_000,
                        ..Write::put(b"with a value", None, version, fence)
                    },
                )
                .expect("a write that starts a changelog")
                .version
        };
        let reopened = SqliteStore::open(scratch.database()).expect("opening the file again");
        assert_eq!(
            reopened
                .owed("k", room, Cursor::Nothing, 8)
                .expect("a read"),
            Some(Owed::Page {
                generation: [5; 16],
                version: written,
                first: written,
                after: None,
                rows: vec![ValueRow {
                    key: b"a".to_vec(),
                    version: written,
                    bytes: b"one".to_vec(),
                    blobs: vec![address],
                }],
                last: true,
            })
        );
        assert_eq!(reopened.held(&address).expect("a read"), 1);
    }
}

/// ADR 0182, D1 to D3: the queues of store bindings and the store's identity, from layout 16.
mod queues {
    use rusqlite::Connection;
    use sce_rust_session_store::{
        Enqueue, FactData, Queue, QueueStore, SessionStore, SqliteStore, Write,
    };

    use super::{LAYOUT, WITHOUT_LAYOUT_16};
    use crate::common::Scratch;

    /// A file of layout 15 is brought to this build's layout when it is opened, in place, its
    /// sessions kept; it is given an identity once, which every handle opened after answers, and a
    /// write then queues in it, its row there when the file is opened again. Red if the upgrade adds
    /// no table for the queues, or draws the identity again when a file is opened.
    #[test]
    fn a_file_of_layout_15_is_brought_to_this_layout_and_keeps_queues() {
        let scratch = Scratch::new("layout-15");
        let (fence, version) = {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let lease = store.acquire("k", "a", 60_000, 0).expect("a lease");
            let version = store
                .put("k", b"of layout 15", None, 0, lease.fence)
                .expect("a put of layout 15");
            (lease.fence, version)
        };
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 15");
            connection
                .execute_batch(WITHOUT_LAYOUT_16)
                .expect("the file as layout 15 laid it out");
            connection
                .pragma_update(None, "user_version", 15)
                .expect("the file as layout 15 left it");
        }
        let queue = [Enqueue {
            receiver: "view",
            key: "r",
            envelope: FactData::Bytes(b"sent"),
        }];
        let (identity, written) = {
            let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 15");
            let layout: i64 = Connection::open(scratch.database())
                .expect("a second connection")
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .expect("its layout");
            assert_eq!(
                layout, LAYOUT,
                "the file was brought to this build's layout"
            );
            assert_eq!(
                SessionStore::get(&store, "k")
                    .expect("a read")
                    .map(|stored| stored.state),
                Some(b"of layout 15".to_vec())
            );
            let written = store
                .write(
                    "k",
                    &Write {
                        queue: &queue,
                        now_ms: 1_000,
                        ..Write::put(b"with a row", None, version, fence)
                    },
                )
                .expect("a write that queues");
            (store.identity().expect("the identity"), written)
        };
        let reopened = SqliteStore::open(scratch.database()).expect("opening the file again");
        assert_eq!(
            reopened.identity().expect("the identity"),
            identity,
            "the identity was drawn again"
        );
        let page = reopened
            .queued(
                Queue {
                    sender: "",
                    receiver: "view",
                },
                0,
                8,
            )
            .expect("a read of the queue");
        assert_eq!(page.entries.len(), 1, "{page:?}");
        assert_eq!(page.entries[0].position, written.queued[0].position);
        assert_eq!(page.entries[0].envelope, b"sent");
        assert_eq!(page.entries[0].sender, "k");
    }
}

/// ADR 0152, D3: the subscriptions of members, from layout 17.
mod subscriptions {
    use rusqlite::Connection;
    use sce_rust_session_store::{
        MembershipStore, Named, SqliteStore, Subscribing, SubscriptionStore, Terms,
    };

    use super::{LAYOUT, WITHOUT_LAYOUT_17};
    use crate::common::Scratch;

    const TERMS: Terms = Terms {
        lease_ms: 60_000,
        provisional_ms: 60_000,
        max_members: 4,
    };

    const BOARD: Named<'static> = Named {
        machine: "rooms",
        key: "r1",
        value: "board",
        viewer: "",
    };

    /// A file of layout 16 is brought to this build's layout when it is opened, in place, its
    /// members kept, and a subscription of one is then kept in it, there when the file is opened
    /// again. Red if the upgrade adds no table for the subscriptions.
    #[test]
    fn a_file_of_layout_16_is_brought_to_this_layout_and_keeps_subscriptions() {
        let scratch = Scratch::new("layout-16");
        let incarnation = {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            let offered = store
                .offer("phone/a1", "n", TERMS.provisional_ms, 0)
                .expect("a join");
            store
                .admit("phone/a1", offered.incarnation, 1, TERMS, 0)
                .expect("a confirmation");
            offered.incarnation
        };
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 16");
            connection
                .execute_batch(WITHOUT_LAYOUT_17)
                .expect("the file as layout 16 laid it out");
            connection
                .pragma_update(None, "user_version", 16)
                .expect("the file as layout 16 left it");
        }
        {
            let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 16");
            let layout: i64 = Connection::open(scratch.database())
                .expect("a second connection")
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .expect("its layout");
            assert_eq!(
                layout, LAYOUT,
                "the file was brought to this build's layout"
            );
            assert_eq!(
                store
                    .subscribe("phone/a1", incarnation, 1, BOARD, 4, 10)
                    .expect("a subscribe"),
                Subscribing::Made
            );
        }
        let reopened = SqliteStore::open(scratch.database()).expect("opening the file again");
        let held = reopened
            .subscriptions("phone/a1", incarnation, 20)
            .expect("a read");
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].named(), BOARD);
        assert_eq!(
            reopened
                .subscribe("phone/a1", incarnation, 1, BOARD, 4, 30)
                .expect("a subscribe again"),
            Subscribing::Held
        );
    }
}

/// ADR 0243, D3: the version of an observed change, from layout 18.
mod versions {
    use rusqlite::Connection;
    use sce_rust_session_store::{Fact, FactData, JournalStore, Observation, SqliteStore, Stream};

    use super::{LAYOUT, WITHOUT_LAYOUT_18};
    use crate::common::Scratch;

    fn fact(data: &[u8]) -> Fact<'_> {
        Fact {
            schema: "transfer.seen",
            revision: 1,
            data: FactData::Bytes(data),
            valid_ms: None,
            actor: None,
            read: &[],
        }
    }

    /// A file of layout 17 is brought to this build's layout when it is opened, in place: what it
    /// observed is kept, each entry of no version, so an observation of the same id and no version
    /// is still a repeat, and a version of that id is then a second entry, there when the file is
    /// opened again. Red if the upgrade adds no column for the version, or leaves the identity of
    /// an observed entry its stream and origin id.
    #[test]
    fn a_file_of_layout_17_is_brought_to_this_layout_and_keeps_versions() {
        let scratch = Scratch::new("layout-17");
        let observed = {
            SqliteStore::open(scratch.database())
                .expect("making the store")
                .observe("bank", "tx-1", b"", &fact(b"seen before versions"), 1_000)
                .expect("an observation")
        };
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 17");
            connection
                .execute_batch(WITHOUT_LAYOUT_18)
                .expect("the file as layout 17 laid it out");
            connection
                .pragma_update(None, "user_version", 17)
                .expect("the file as layout 17 left it");
        }
        let versioned = {
            let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 17");
            let layout: i64 = Connection::open(scratch.database())
                .expect("a second connection")
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .expect("its layout");
            assert_eq!(
                layout, LAYOUT,
                "the file was brought to this build's layout"
            );
            assert_eq!(
                store
                    .observe("bank", "tx-1", b"", &fact(b"seen again"), 2_000)
                    .expect("an observation of no version"),
                Observation::Repeated {
                    position: observed.position()
                },
                "an entry of layout 17 is of no version"
            );
            let versioned = store
                .observe("bank", "tx-1", b"v2", &fact(b"seen at v2"), 3_000)
                .expect("an observation of a version");
            assert!(
                matches!(versioned, Observation::Kept { .. }),
                "{versioned:?}"
            );
            versioned
        };
        let reopened = SqliteStore::open(scratch.database()).expect("opening the file again");
        let entries = reopened
            .stream(Stream::Observed { name: "bank" }, 0, 10)
            .expect("a read")
            .entries;
        assert_eq!(
            entries
                .iter()
                .map(|entry| (entry.position, entry.version.clone()))
                .collect::<Vec<_>>(),
            vec![
                (observed.position(), Vec::new()),
                (versioned.position(), b"v2".to_vec()),
            ]
        );
        assert_eq!(
            reopened
                .observe("bank", "tx-1", b"v2", &fact(b"seen at v2 again"), 4_000)
                .expect("an observation repeated"),
            Observation::Repeated {
                position: versioned.position()
            }
        );
    }
}

/// The requests outbound exchanges keep (ADR 0150, D6).
mod exchanges {
    use rusqlite::Connection;
    use sce_rust_session_store::{
        ExchangeStore, FactIdentity, HeldLease, Identity, Keeping, KeptIdentity, KeptRequest,
        OperationIdentity, QueueStore, SessionStore, SqliteStore, Write, LATEST_MOMENT,
    };

    use super::{LAYOUT, WITHOUT_LAYOUT_20, WITHOUT_LAYOUT_22};
    use crate::common::Scratch;

    /// The identity of the first start of the exchange `post` in the session `s-1`.
    const FIRST: OperationIdentity<'static> = OperationIdentity::Invocation(Identity {
        session: "s-1",
        incarnation: None,
        invoke: "post",
        start: 1,
    });

    /// The request a first start kept.
    fn first() -> KeptRequest {
        KeptRequest {
            request: b"POST https://api.example.com/items".to_vec(),
            kept_ms: 1_700_000_000_000,
        }
    }

    /// A file of layout 19 is brought to this build's layout when it is opened, with no request
    /// kept; a request kept then is there when the file is opened again, as a restore in another
    /// process finds it, and a repeat there is answered with it. Red if the upgrade makes no table,
    /// or the request does not outlive the handle that kept it.
    #[test]
    fn a_kept_request_is_there_when_the_file_is_opened_again() {
        let scratch = Scratch::new("exchange-layout-19");
        drop(SqliteStore::open(scratch.database()).expect("making the store"));
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 19");
            connection
                .execute_batch(WITHOUT_LAYOUT_20)
                .expect("the file as layout 19 laid it out");
            connection
                .pragma_update(None, "user_version", 19)
                .expect("the file as layout 19 left it");
        }
        {
            let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 19");
            let layout: i64 = Connection::open(scratch.database())
                .expect("a second connection")
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .expect("its layout");
            assert_eq!(
                layout, LAYOUT,
                "the file was brought to this build's layout"
            );
            assert_eq!(store.kept_request(&FIRST).expect("a read"), None);
            assert_eq!(
                store.keep_request(&FIRST, None, &first()).expect("a keep"),
                Keeping::Kept
            );
        }
        let reopened = SqliteStore::open(scratch.database()).expect("opening the file again");
        assert_eq!(
            reopened
                .keep_request(
                    &FIRST,
                    None,
                    &KeptRequest {
                        request: b"POST evaluated again".to_vec(),
                        kept_ms: 1_700_000_005_000,
                    }
                )
                .expect("the repeat a restore makes"),
            Keeping::Held(first())
        );
        // The removal of the session the request was kept for deletes it.
        let lease = reopened
            .acquire("key-1", "owner", LATEST_MOMENT, 0)
            .expect("a lease");
        let version = SessionStore::put(&reopened, "key-1", b"state", None, 0, lease.fence)
            .expect("the session kept");
        reopened
            .write(
                "key-1",
                &Write {
                    sessions: &["s-1"],
                    ..Write::delete(version, lease.fence)
                },
            )
            .expect("the removal");
        assert_eq!(reopened.kept_request(&FIRST).expect("a read"), None);
    }

    /// A file of layout 21 is brought to this build's layout when it is opened, its invocations'
    /// requests kept and none for the entry of a journal; one kept then for an entry is there when
    /// the file is opened again, as a follower another process runs finds it, and the write that
    /// leaves the entry deletes it. Red if the upgrade makes no table, or the request does not
    /// outlive the handle that kept it.
    #[test]
    fn a_request_kept_for_an_entry_is_there_when_the_file_is_opened_again() {
        let scratch = Scratch::new("exchange-layout-21");
        {
            let store = SqliteStore::open(scratch.database()).expect("making the store");
            store.keep_request(&FIRST, None, &first()).expect("a keep");
        }
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 21");
            connection
                .execute_batch(WITHOUT_LAYOUT_22)
                .expect("the file as layout 21 laid it out");
            connection
                .pragma_update(None, "user_version", 21)
                .expect("the file as layout 21 left it");
        }
        let own = {
            let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 21");
            let layout: i64 = Connection::open(scratch.database())
                .expect("a second connection")
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .expect("its layout");
            assert_eq!(
                layout, LAYOUT,
                "the file was brought to this build's layout"
            );
            assert_eq!(store.kept_request(&FIRST).expect("a read"), Some(first()));
            store.identity().expect("the store's identity")
        };
        let entry = OperationIdentity::Fact(FactIdentity {
            store: &own,
            position: 7,
            machine: "order_out",
            seam: "tracker",
            operation: "create",
        });
        {
            let store = SqliteStore::open(scratch.database()).expect("opening the file again");
            assert_eq!(store.kept_request(&entry).expect("a read"), None);
            assert_eq!(
                store.keep_request(&entry, None, &first()).expect("a keep"),
                Keeping::Kept
            );
        }
        let reopened = SqliteStore::open(scratch.database())
            .expect("opening the file in another process")
            .of_machine("order_out");
        assert_eq!(
            reopened.kept_request(&entry).expect("a read"),
            Some(first())
        );
        let lease = reopened
            .acquire("key-1", "owner", LATEST_MOMENT, 0)
            .expect("a lease");
        reopened
            .write(
                "key-1",
                &Write {
                    left: &[7],
                    ..Write::put(b"past the entry", None, 0, lease.fence)
                },
            )
            .expect("the write that takes the next entry");
        assert_eq!(reopened.kept_request(&entry).expect("a read"), None);
        assert_eq!(
            reopened.kept_request(&FIRST).expect("a read"),
            Some(first()),
            "an invocation's stays until its end is durable"
        );
    }

    /// The write that keeps a session past the end of an exchange deletes its request from the
    /// file, and a process that lost the session's lease meanwhile keeps none again (ADR 0150, the
    /// amendment of 2026-12-27). Red if the deletion is not made with the write, or the lease is
    /// not read where the request is kept: a process that was suspended then sends a request a
    /// second time that its session is done with.
    #[test]
    fn a_request_deleted_with_its_calls_end_is_not_kept_again_by_a_process_that_lost_the_session() {
        let scratch = Scratch::new("exchange-over");
        let first_process = SqliteStore::open(scratch.database()).expect("a process's store");
        let lost = first_process
            .acquire("key-1", "p1", 10, 0)
            .expect("the first process's lease");
        let second_process = SqliteStore::open(scratch.database()).expect("another's");
        let held = second_process
            .acquire("key-1", "p2", LATEST_MOMENT, 10)
            .expect("the lease that ran out, taken over");
        let under = |fence| {
            Some(HeldLease {
                key: "key-1",
                fence,
            })
        };
        assert_eq!(
            second_process
                .keep_request(&FIRST, under(held.fence), &first())
                .expect("a keep"),
            Keeping::Kept
        );
        second_process
            .write(
                "key-1",
                &Write {
                    over: &[KeptIdentity::of(&FIRST)],
                    ..Write::put(b"past the exchange", None, 0, held.fence)
                },
            )
            .expect("the write that keeps its end");
        assert_eq!(first_process.kept_request(&FIRST).expect("a read"), None);
        assert_eq!(
            first_process
                .keep_request(&FIRST, under(lost.fence), &first())
                .expect("the late keep"),
            Keeping::Superseded
        );
        assert_eq!(second_process.kept_request(&FIRST).expect("a read"), None);
    }
}

/// The credentials outbound exchanges present (ADR 0150, D5).
mod outbound_credentials {
    use rusqlite::Connection;
    use sce_rust_session_store::{
        OutboundCredentialStore, OutboundWrite, OutboundWritten, SqliteStore,
    };

    use super::{LAYOUT, WITHOUT_LAYOUT_21};
    use crate::common::Scratch;

    /// A file of layout 20 is brought to this build's layout when it is opened, with no credential;
    /// a credential provisioned then, and the refresh written over its generation, are there when
    /// the file is opened again, as another process finds them, and a write over the generation the
    /// refresh moved on from is answered the row. Red if the upgrade makes no table, or a write
    /// does not outlive the handle that made it.
    #[test]
    fn a_credential_and_its_refresh_are_there_when_the_file_is_opened_again() {
        let scratch = Scratch::new("outbound-layout-20");
        drop(SqliteStore::open(scratch.database()).expect("making the store"));
        {
            let connection =
                Connection::open(scratch.database()).expect("a connection of a build of layout 20");
            connection
                .execute_batch(WITHOUT_LAYOUT_21)
                .expect("the file as layout 20 laid it out");
            connection
                .pragma_update(None, "user_version", 20)
                .expect("the file as layout 20 left it");
        }
        let provisioned = {
            let store = SqliteStore::open(scratch.database()).expect("opening a file of layout 20");
            let layout: i64 = Connection::open(scratch.database())
                .expect("a second connection")
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .expect("its layout");
            assert_eq!(
                layout, LAYOUT,
                "the file was brought to this build's layout"
            );
            assert_eq!(store.outbound_credential("api").expect("a read"), None);
            store
                .provision_outbound("api", b"refresh token")
                .expect("a provisioning")
        };
        let refreshed = {
            let store = SqliteStore::open(scratch.database()).expect("opening the file again");
            match store
                .write_outbound(
                    "api",
                    provisioned,
                    &OutboundWrite {
                        secrets: Some(b"rotated".to_vec()),
                        expires_ms: 1_700_003_600_000,
                        claimed_until_ms: 0,
                    },
                )
                .expect("the refresh")
            {
                OutboundWritten::Written { generation } => generation,
                other => panic!("the refresh was answered {other:?}"),
            }
        };
        let reopened = SqliteStore::open(scratch.database()).expect("opening the file again");
        let row = reopened
            .outbound_credential("api")
            .expect("a read")
            .expect("the credential");
        assert_eq!(row.secrets, b"rotated");
        assert_eq!(row.expires_ms, 1_700_003_600_000);
        assert_eq!(row.generation, refreshed);
        assert_eq!(
            reopened
                .write_outbound(
                    "api",
                    provisioned,
                    &OutboundWrite {
                        secrets: Some(b"redeemed twice".to_vec()),
                        expires_ms: 0,
                        claimed_until_ms: 0,
                    },
                )
                .expect("a write over the generation before the refresh"),
            OutboundWritten::Moved(row)
        );
    }
}
