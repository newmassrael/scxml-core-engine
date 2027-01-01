// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A sealing store (ADR 0109, D8; docs/SCE_SEALED_RECORD.md): its records are the bytes of
//! `tests/host_features/sealed_cross_language.json`, whose values libsodium computed apart from
//! this crate and which the C++ host is held to as well; every store contract it wraps keeps its
//! conformance kit under it, in memory and in the SQLite file; a row moved to another key, changed
//! by a byte or opened under another key is refused; the file holds none of what was saved; and a
//! re-seal pass moves every row to the active key, so a retired one may go. The person a member's
//! incarnation acts for (ADR 0116, D7) is held to the same.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sce_rust_crypto::bytes_of_hex;
use sce_rust_crypto::keyring::Keyring;
use sce_rust_crypto::random::ScriptedRandom;
use sce_rust_crypto::sealed::{
    keyed_digest, open_record, record_key_id, seal_record, Resealed, SealError, Sealed, SealingKey,
    SealingKeys, INDEX_KEY_ID, RECORD_MAGIC, SEALING_PREFIX,
};
use sce_rust_crypto::wrap::KeyEncryptionKey;
use sce_rust_session_store::audit_conformance::{self, AuditHarness};
use sce_rust_session_store::blob_conformance::{self, BlobHarness};
use sce_rust_session_store::conformance::{self, Harness};
use sce_rust_session_store::credential_conformance::{self, CredentialHarness};
use sce_rust_session_store::exchange_conformance::{self, ExchangeHarness};
use sce_rust_session_store::journal_conformance::{self, JournalHarness};
use sce_rust_session_store::key_conformance::{self, KeyHarness};
use sce_rust_session_store::kv_conformance::{self, KvHarness};
use sce_rust_session_store::membership_conformance::{self, MembershipHarness};
use sce_rust_session_store::outbound_credential_conformance::{self, OutboundCredentialHarness};
use sce_rust_session_store::outbox_conformance;
use sce_rust_session_store::queue_conformance::{self, QueueHarness};
use sce_rust_session_store::subscription_conformance::{self, SubscriptionHarness};
use sce_rust_session_store::table_conformance::{self, TableHarness};
use sce_rust_session_store::value_conformance::{self, ValueHarness};
use sce_rust_session_store::{
    Addressee, Admission, Append, Conflict, CredentialStore, KeyRow, KeyState, KeyStore, KeyUse,
    MembershipStore, MemoryCredentials, MemoryKeys, MemoryStore, PinStore, SessionStore,
    SqliteStore, Terms, TokenRow, TokenStore, Under, Write, WriteError, LATEST_MOMENT,
};
use serde_json::Value;

fn vectors() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/host_features/sealed_cross_language.json");
    let text = std::fs::read_to_string(&path).expect("the vector file is readable");
    serde_json::from_str(&text).expect("the vector file is JSON")
}

fn hex(value: &Value) -> Vec<u8> {
    bytes_of_hex(value.as_str().expect("a hexadecimal text")).expect("hexadecimal")
}

fn text(value: &Value) -> &str {
    value.as_str().expect("a text")
}

fn array<const N: usize>(value: &Value) -> [u8; N] {
    hex(value)
        .try_into()
        .expect("as many bytes as the field holds")
}

/// The index key of the vectors.
const INDEX: [u8; 32] = [
    0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x2b, 0x2c, 0x2d, 0x2e, 0x2f,
    0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f,
];
/// The first sealing key of the vectors and its id.
const ID_1: &str = "sealing:000102030405060708090a0b0c0d0e0f";
const KEY_1: [u8; 32] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f,
];
/// The second sealing key of the vectors and its id.
const ID_2: &str = "sealing:808182838485868788898a8b8c8d8e8f";
const KEY_2: [u8; 32] = [
    0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8c, 0x8d, 0x8e, 0x8f,
    0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0x9b, 0x9c, 0x9d, 0x9e, 0x9f,
];

/// The keys of a store sealed under `active`, holding `held`, its index key the vectors'. The digest
/// key of each is another key: here the sealing key with every bit the other way.
fn keys_of(active: &str, held: &[(&str, [u8; 32])]) -> SealingKeys {
    SealingKeys::new(
        INDEX,
        active,
        held.iter()
            .map(|(id, key)| (id.to_string(), SealingKey::new(*key, key.map(|byte| !byte)))),
    )
    .expect("the active key is one of the keys held")
}

/// The keys every store of a kit is sealed under: the first key of the vectors.
fn first_keys() -> SealingKeys {
    keys_of(ID_1, &[(ID_1, KEY_1)])
}

#[test]
fn every_record_of_the_vectors_is_sealed_and_opened_to_its_bytes() {
    let records = vectors()["records"].as_array().expect("records").clone();
    assert_eq!(records.len(), 4);
    for vector in &records {
        let key: [u8; 32] = array(&vector["key"]);
        let nonce: [u8; 24] = array(&vector["nonce"]);
        let (store, indexed) = (text(&vector["store"]), hex(&vector["indexed"]));
        let record = seal_record(
            text(&vector["key_id"]),
            &key,
            &nonce,
            store,
            &indexed,
            &hex(&vector["plaintext"]),
        )
        .expect("a sealing");
        assert_eq!(record, hex(&vector["record"]), "{}", text(&vector["about"]));
        assert!(record.starts_with(RECORD_MAGIC));
        assert_eq!(record_key_id(&record), Ok(text(&vector["key_id"])));
        assert_eq!(
            open_record(&key, store, &indexed, &record)
                .expect("the record opens")
                .as_slice(),
            hex(&vector["plaintext"]).as_slice()
        );
    }
}

#[test]
fn a_record_opened_for_another_row_changed_or_under_another_key_does_not_open() {
    let vector = vectors()["records"][0].clone();
    let key: [u8; 32] = array(&vector["key"]);
    let record = hex(&vector["record"]);
    let indexed = hex(&vector["indexed"]);
    let store = text(&vector["store"]);
    let refused = |key: &[u8; 32], store: &str, indexed: &[u8], record: &[u8]| {
        open_record(key, store, indexed, record).err()
    };
    let mut other_entry = indexed.clone();
    other_entry[0] ^= 0x01;
    assert_eq!(
        refused(&key, store, other_entry.as_slice(), record.as_slice()),
        Some(SealError::Refused),
        "the record of another row"
    );
    assert_eq!(
        refused(
            &key,
            "credential_pins",
            indexed.as_slice(),
            record.as_slice()
        ),
        Some(SealError::Refused),
        "the record of another store"
    );
    for at in [RECORD_MAGIC.len() + 1, record.len() - 30, record.len() - 1] {
        let mut changed = record.clone();
        changed[at] ^= 0x01;
        assert!(
            refused(&key, store, indexed.as_slice(), changed.as_slice()).is_some(),
            "a byte changed at {at}"
        );
    }
    assert_eq!(
        refused(&KEY_2, store, indexed.as_slice(), record.as_slice()),
        Some(SealError::Refused),
        "another key"
    );
    assert_eq!(
        refused(
            &key,
            store,
            indexed.as_slice(),
            &record[..RECORD_MAGIC.len() + 20]
        ),
        Some(SealError::Malformed),
        "too short for a nonce and a tag"
    );
    assert_eq!(
        refused(&key, store, indexed.as_slice(), &b"not a record"[..]),
        Some(SealError::Malformed)
    );
    assert_eq!(
        seal_record("", &key, &[0; 24], store, &indexed, b"x"),
        Err(SealError::Unnameable),
        "a key with no id"
    );
}

#[test]
fn every_key_is_kept_under_its_keyed_digest() {
    let vectors = vectors();
    let sealed = Sealed::new(MemoryStore::new(), first_keys());
    let digests = vectors["digests"].as_array().expect("digests");
    assert_eq!(digests.len(), 4);
    for digest in digests {
        assert_eq!(
            sealed.digest_of(text(&digest["key"])),
            text(&digest["digest"]),
            "the entry of {:?}",
            digest["key"]
        );
    }
    assert_eq!(
        keyed_digest(&INDEX, &hex(&vectors["token_digest"])).to_vec(),
        hex(&vectors["token_entry"])
    );
    assert_eq!(
        sealed.indexed("r1"),
        sealed.digest_of("r1"),
        "a session is listed by its entry"
    );
}

/// A directory of its own for a test's database, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "sce-crypto-sealed-{name}-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        Self(dir)
    }

    fn database(&self) -> PathBuf {
        self.0.join("sealed.db")
    }

    /// Every byte of every file in the directory: the database, its log and its index.
    fn every_byte(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for entry in std::fs::read_dir(&self.0).expect("the scratch directory") {
            let path = entry.expect("an entry").path();
            if path.is_file() {
                bytes.extend(std::fs::read(path).expect("a file"));
            }
        }
        bytes
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Stores in memory, sealed under the first key; every handle shares the one store.
struct SealedInMemory {
    sessions: MemoryStore,
    credentials: MemoryCredentials,
    keys: MemoryKeys,
}

fn in_memory(_: &str) -> SealedInMemory {
    SealedInMemory {
        sessions: MemoryStore::new(),
        credentials: MemoryCredentials::new(),
        keys: MemoryKeys::new(),
    }
}

impl Harness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

impl CredentialHarness for SealedInMemory {
    type Store = Sealed<MemoryCredentials>;

    fn handle(&self) -> Sealed<MemoryCredentials> {
        Sealed::new(self.credentials.clone(), first_keys())
    }
}

impl KeyHarness for SealedInMemory {
    type Store = Sealed<MemoryKeys>;

    fn handle(&self) -> Sealed<MemoryKeys> {
        Sealed::new(self.keys.clone(), first_keys())
    }
}

/// The values of the key-value feature are kept beside the sessions, so that a removal of a
/// session deletes its identities' first results: one store serves both kits.
impl KvHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

/// A database file of its own, sealed under the first key; every handle opens a connection to it.
struct SealedOnSqlite(Scratch);

fn on_sqlite(name: &str) -> SealedOnSqlite {
    SealedOnSqlite(Scratch::new(name))
}

impl SealedOnSqlite {
    fn sealed(&self) -> Sealed<SqliteStore> {
        Sealed::new(
            SqliteStore::open(self.0.database()).expect("opening the store"),
            first_keys(),
        )
    }
}

impl Harness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

impl CredentialHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

impl KeyHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

impl KvHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

/// The requests of outbound exchanges are kept beside the sessions, so that a removal of a session
/// deletes its identities' requests: one store serves both kits.
impl ExchangeHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

impl ExchangeHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

/// The credentials of outbound exchanges are kept in the store of the sessions, as a deployment
/// that names them keeps them in the file it keeps its sessions in.
impl OutboundCredentialHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

impl OutboundCredentialHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

/// The audit log is kept beside the sessions, so that a removal of a session deletes its
/// identities: one store serves both kits.
impl AuditHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

impl AuditHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

/// The journal is appended to by the sessions' writes: one store serves both kits.
impl JournalHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

impl JournalHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

/// The members are kept beside the sessions whose writes are made under them: one store serves
/// both kits.
impl MembershipHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

impl MembershipHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

/// The queues are appended to by the sessions' writes: each handle is one of a machine of its own
/// over the one store.
impl QueueHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self, machine: &str) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.of_machine(machine), first_keys())
    }
}

impl QueueHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self, machine: &str) -> Sealed<SqliteStore> {
        Sealed::new(
            SqliteStore::open(self.0.database())
                .expect("opening the store")
                .of_machine(machine),
            first_keys(),
        )
    }
}

/// The rows of a session's tables are kept beside its state: one store serves both kits.
impl TableHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

impl TableHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

/// The changelogs are kept by the sessions' writes, and the subscriptions beside the members whose
/// incarnations made them: one store serves the kits.
impl ValueHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

impl ValueHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

impl SubscriptionHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

impl SubscriptionHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

impl BlobHarness for SealedInMemory {
    type Store = Sealed<MemoryStore>;

    fn handle(&self) -> Sealed<MemoryStore> {
        Sealed::new(self.sessions.clone(), first_keys())
    }
}

impl BlobHarness for SealedOnSqlite {
    type Store = Sealed<SqliteStore>;

    fn handle(&self) -> Sealed<SqliteStore> {
        self.sealed()
    }
}

/// A test per function of a kit, each on a store of its own the harness `$made` makes.
macro_rules! kit {
    ($kit:ident, $made:ident, [$($case:ident),* $(,)?]) => {
        $(
            #[test]
            fn $case() {
                $kit::$case(&super::$made(stringify!($case)));
            }
        )*
    };
}

mod blobs_in_memory {
    use super::blob_conformance;
    kit!(
        blob_conformance,
        in_memory,
        [
            an_upload_is_found_by_nobody_until_one_write_makes_it_a_blob,
            an_upload_past_its_lease_keeps_nothing_and_is_swept,
            a_finish_over_a_kept_blob_gives_that_one,
            a_finish_over_a_corrupt_blob_gives_it_the_uploads_chunks,
            a_blob_is_kept_while_any_holder_has_it_and_collected_after_the_last,
            an_upload_of_a_blob_that_is_being_swept_is_another_blob,
            changes_of_grants_are_one_write,
            a_grant_is_its_holders_alone,
            a_leased_grant_ends_by_itself_and_is_renewed_by_giving_it_again,
            a_lease_moves_the_end_of_a_grant_and_nothing_else,
            a_holder_is_charged_whole_for_what_it_holds,
            a_row_is_sealed_again_only_from_what_it_holds,
            a_grant_of_the_stores_own_holders_is_given_by_no_caller,
            what_the_store_keeps_holds_the_blobs_it_names,
            a_sessions_grants_change_with_its_state_or_not_at_all,
            a_write_that_names_a_collected_blob_is_refused_whole,
            the_end_of_a_membership_ends_the_grants_of_its_client,
            every_step_is_kept_by_another_handle,
        ]
    );
}

mod blobs_on_sqlite {
    use super::blob_conformance;
    kit!(
        blob_conformance,
        on_sqlite,
        [
            an_upload_is_found_by_nobody_until_one_write_makes_it_a_blob,
            an_upload_past_its_lease_keeps_nothing_and_is_swept,
            a_finish_over_a_kept_blob_gives_that_one,
            a_finish_over_a_corrupt_blob_gives_it_the_uploads_chunks,
            a_blob_is_kept_while_any_holder_has_it_and_collected_after_the_last,
            an_upload_of_a_blob_that_is_being_swept_is_another_blob,
            changes_of_grants_are_one_write,
            a_grant_is_its_holders_alone,
            a_leased_grant_ends_by_itself_and_is_renewed_by_giving_it_again,
            a_lease_moves_the_end_of_a_grant_and_nothing_else,
            a_holder_is_charged_whole_for_what_it_holds,
            a_row_is_sealed_again_only_from_what_it_holds,
            a_grant_of_the_stores_own_holders_is_given_by_no_caller,
            what_the_store_keeps_holds_the_blobs_it_names,
            a_sessions_grants_change_with_its_state_or_not_at_all,
            a_write_that_names_a_collected_blob_is_refused_whole,
            the_end_of_a_membership_ends_the_grants_of_its_client,
            every_step_is_kept_by_another_handle,
        ]
    );
}

mod sessions_in_memory {
    use super::conformance;
    kit!(
        conformance,
        in_memory,
        [
            versions_are_compared_and_set,
            a_write_needs_the_current_fence,
            a_lease_runs_out_and_is_taken_over,
            due_sessions_are_listed_earliest_first,
            state_and_due_are_written_together,
            concurrent_writers_never_both_win,
            no_update_is_lost,
            handles_share_one_store,
            every_session_is_listed_by_its_entry_and_named_by_its_key,
            a_batch_is_decided_item_by_item,
            a_batch_sees_its_earlier_items_and_is_seen_whole_on_return,
            many_leases_are_renewed_lease_by_lease,
            many_leases_are_given_up_lease_by_lease,
        ]
    );
}

mod sessions_on_sqlite {
    use super::conformance;
    kit!(
        conformance,
        on_sqlite,
        [
            versions_are_compared_and_set,
            a_write_needs_the_current_fence,
            a_lease_runs_out_and_is_taken_over,
            due_sessions_are_listed_earliest_first,
            state_and_due_are_written_together,
            concurrent_writers_never_both_win,
            no_update_is_lost,
            handles_share_one_store,
            every_session_is_listed_by_its_entry_and_named_by_its_key,
            a_batch_is_decided_item_by_item,
            a_batch_sees_its_earlier_items_and_is_seen_whole_on_return,
            many_leases_are_renewed_lease_by_lease,
            many_leases_are_given_up_lease_by_lease,
        ]
    );
}

mod outbox_in_memory {
    use super::outbox_conformance;
    kit!(
        outbox_conformance,
        in_memory,
        [
            an_outbox_is_appended_to_by_its_sessions_write_or_not_at_all,
            an_outbox_is_opened_once_and_numbers_on,
            an_acknowledgement_deletes_what_it_covers_in_its_incarnation,
            an_old_entry_expires_and_its_sender_is_noted,
            an_entry_and_a_note_are_replaced_only_from_what_they_hold,
            a_batch_appends_and_acknowledges_item_by_item,
        ]
    );
}

mod outbox_on_sqlite {
    use super::outbox_conformance;
    kit!(
        outbox_conformance,
        on_sqlite,
        [
            an_outbox_is_appended_to_by_its_sessions_write_or_not_at_all,
            an_outbox_is_opened_once_and_numbers_on,
            an_acknowledgement_deletes_what_it_covers_in_its_incarnation,
            an_old_entry_expires_and_its_sender_is_noted,
            an_entry_and_a_note_are_replaced_only_from_what_they_hold,
            a_batch_appends_and_acknowledges_item_by_item,
        ]
    );
}

mod published_in_memory {
    use super::value_conformance;
    kit!(
        value_conformance,
        in_memory,
        [
            a_value_is_kept_with_its_session_one_changelog_per_value_and_viewer,
            a_write_refused_for_its_fence_or_its_version_changes_no_row_of_a_value,
            one_write_keeps_the_state_and_the_changelog_or_neither,
            what_is_owed_after_a_version_is_exactly_the_rows_and_markers_above_it,
            a_marker_is_dropped_past_its_time_and_past_the_count_and_the_floor_follows,
            a_version_below_the_floor_is_answered_as_a_reset,
            a_session_is_owed_at_one_version_and_a_last_page_is_caught_up,
            a_row_held_through_a_reset_is_read_by_one_page_of_it,
            what_seals_a_row_is_kept_beside_it_and_replaced_from_what_it_holds,
            a_changelog_started_again_has_a_new_generation_and_ends_what_it_held,
            a_row_holds_a_grant_of_each_blob_it_names,
            a_restart_keeps_every_version,
        ]
    );
}

mod published_on_sqlite {
    use super::value_conformance;
    kit!(
        value_conformance,
        on_sqlite,
        [
            a_value_is_kept_with_its_session_one_changelog_per_value_and_viewer,
            a_write_refused_for_its_fence_or_its_version_changes_no_row_of_a_value,
            one_write_keeps_the_state_and_the_changelog_or_neither,
            what_is_owed_after_a_version_is_exactly_the_rows_and_markers_above_it,
            a_marker_is_dropped_past_its_time_and_past_the_count_and_the_floor_follows,
            a_version_below_the_floor_is_answered_as_a_reset,
            a_session_is_owed_at_one_version_and_a_last_page_is_caught_up,
            a_row_held_through_a_reset_is_read_by_one_page_of_it,
            what_seals_a_row_is_kept_beside_it_and_replaced_from_what_it_holds,
            a_changelog_started_again_has_a_new_generation_and_ends_what_it_held,
            a_row_holds_a_grant_of_each_blob_it_names,
            a_restart_keeps_every_version,
        ]
    );
}

mod subscriptions_in_memory {
    use super::subscription_conformance;
    kit!(
        subscription_conformance,
        in_memory,
        [
            a_number_is_made_once,
            a_number_at_or_below_the_highest_is_never_made_again,
            no_subscription_is_made_past_the_bound,
            subscriptions_end_with_their_incarnation,
            every_handle_reads_the_subscriptions,
            what_seals_a_subscription_is_kept_beside_it_and_replaced_from_what_it_holds,
        ]
    );
}

mod subscriptions_on_sqlite {
    use super::subscription_conformance;
    kit!(
        subscription_conformance,
        on_sqlite,
        [
            a_number_is_made_once,
            a_number_at_or_below_the_highest_is_never_made_again,
            no_subscription_is_made_past_the_bound,
            subscriptions_end_with_their_incarnation,
            every_handle_reads_the_subscriptions,
            what_seals_a_subscription_is_kept_beside_it_and_replaced_from_what_it_holds,
        ]
    );
}

/// ADR 0152, D2 and D3, under ADR 0109, D8: the values a session publishes and the subscriptions to
/// them, kept with nothing of them in the clear, each record bound to its row, and moved to the
/// active key by a re-seal pass that owes no subscriber anything.
mod published_sealed {
    use sce_rust_crypto::sealed::{record_key_id, Resealed, Sealed};
    use sce_rust_session_store::blob::{Holder, HolderKind};
    use sce_rust_session_store::{
        BlobStore, Cursor, Edit, Markers, Named, Owed, Owing, Published, Row, RowPlace, SealedRow,
        SessionStore, SqliteStore, Subscribing, Subscription, SubscriptionStore, Terms, ValueStore,
        ValueWrite, Write, LATEST_MOMENT,
    };

    use super::{blob_conformance, keys_of, on_sqlite, SealedOnSqlite, ID_1, ID_2, KEY_1, KEY_2};

    const BOARD_OF_ALICE: Published<'static> = Published {
        value: "board",
        viewer: "viewer-alice",
    };
    const GENERATION: [u8; 16] = [7; 16];
    const BLOB: [u8; 32] = *b"the-address-of-a-blob-of-alice-1";
    /// Who keeps it beside the row that names it.
    const KEEPER: Holder<'static> = Holder {
        kind: HolderKind::Upload,
        id: "keeper",
    };
    const MEMBER: &str = "phone/a1";
    const TERMS: Terms = Terms {
        lease_ms: 60_000,
        provisional_ms: 60_000,
        max_members: 4,
        proof_required: false,
    };

    fn rooms(harness: &SealedOnSqlite) -> Sealed<SqliteStore> {
        Sealed::new(
            SqliteStore::open(harness.0.database())
                .expect("opening the store")
                .of_machine("rooms"),
            super::first_keys(),
        )
    }

    /// The session `key` keeps the board of alice with three rows, then changes one and removes one:
    /// the version of each write.
    fn published(store: &(impl SessionStore + BlobStore), key: &str) -> [u64; 2] {
        let lease = store.acquire(key, "a", LATEST_MOMENT, 0).expect("a lease");
        blob_conformance::keep_one(store, &BLOB, KEEPER, "blob");
        let blobs = [BLOB];
        let mut version = 0;
        let mut keep = |edit: Edit<'_>| {
            let values = [ValueWrite {
                of: BOARD_OF_ALICE,
                edit,
            }];
            version = store
                .write(
                    key,
                    &Write {
                        values: &values,
                        now_ms: 1_000,
                        ..Write::put(b"state", None, version, lease.fence)
                    },
                )
                .expect("a write that gives values")
                .version;
            version
        };
        let first = keep(Edit::Start {
            generation: &GENERATION,
            rows: &[
                Row::new(b"card-of-alice", b"the text of alice", &blobs),
                Row::new(b"card-of-bob", b"the text of bob", &[]),
                Row::new(b"card-of-carol", b"the text of carol", &[]),
            ],
        });
        let second = keep(Edit::Change {
            rows: &[
                Row::new(b"card-of-alice", b"the text of alice", &blobs),
                Row::new(b"card-of-bob", b"another text of bob", &[]),
            ],
            removed: &[b"card-of-carol"],
            markers: Markers {
                tombstones: 8,
                retention_ms: LATEST_MOMENT,
            },
        });
        [first, second]
    }

    /// What a client that held the board at `from` is owed of the session `key`, and the whole
    /// board, their rows and markers by their keys.
    fn board(store: &impl ValueStore, key: &str, from: u64) -> Vec<Owing> {
        let whole = Cursor::Whole {
            generation: &GENERATION,
            version: from,
        };
        store
            .owed_together(
                key,
                &[(BOARD_OF_ALICE, whole), (BOARD_OF_ALICE, Cursor::Nothing)],
                8,
            )
            .expect("a read")
            .into_iter()
            .map(|owing| owing.expect("the changelog is held"))
            .collect()
    }

    /// Alice's instance joined and subscribed to the board of `key`.
    fn subscribed(store: &impl SubscriptionStore, key: &str) -> u64 {
        let offered = store
            .offer(MEMBER, "n", TERMS.provisional_ms, 0)
            .expect("a join");
        store
            .admit(MEMBER, offered.incarnation, 1, TERMS, 0)
            .expect("a confirmation");
        let named = Named::new("rooms", key, BOARD_OF_ALICE.value, BOARD_OF_ALICE.viewer);
        assert_eq!(
            store
                .subscribe(MEMBER, offered.incarnation, 1, named, 4, 10)
                .expect("a subscribe"),
            Subscribing::Made
        );
        offered.incarnation
    }

    fn held(store: &impl SubscriptionStore, incarnation: u64) -> Vec<Subscription> {
        store
            .subscriptions(MEMBER, incarnation, 20)
            .expect("a read")
    }

    /// Every row and marker the wrapped store keeps, with its records.
    fn kept(store: &Sealed<SqliteStore>) -> Vec<(RowPlace, SealedRow)> {
        store
            .inner()
            .value_rows_after(None, 100)
            .expect("a listing")
            .into_iter()
            .map(|place| {
                let sealed = store
                    .inner()
                    .sealed_value_row(&place)
                    .expect("a read")
                    .expect("a listed row");
                (place, sealed)
            })
            .collect()
    }

    /// The file holds neither the session's key, nor a viewer, a row's key, its value or the
    /// address of its blob, in the changelog or in the subscription, and none of a value that was
    /// changed or removed under them; a handle that holds the keys answers all of it, and the
    /// wrapped store told the row given again with its bytes apart from the one that changed. Red
    /// if the wrapped store is given a name or a value as it was written, or compares the records.
    #[test]
    fn a_file_read_without_the_key_holds_none_of_what_is_published() {
        let harness = on_sqlite("published-medium");
        let store = rooms(&harness);
        let [first, second] = published(&store, "room-of-alice");
        let incarnation = subscribed(&store, "room-of-alice");
        drop(store);
        let medium = harness.0.every_byte();
        for clear in [
            &b"room-of-alice"[..],
            b"viewer-alice",
            b"card-of-",
            b"the text of",
            b"another text of",
            &BLOB,
        ] {
            assert!(
                !medium.windows(clear.len()).any(|window| window == clear),
                "{} is in the clear on the medium",
                String::from_utf8_lossy(clear)
            );
        }

        let store = rooms(&harness);
        let owing = board(&store, "room-of-alice", first);
        let Owed::Changes { rows, removed, .. } = &owing[0].owed else {
            panic!("a version the changelog knows: {:?}", owing[0]);
        };
        assert_eq!(
            rows.iter()
                .map(|row| (row.key.as_slice(), row.version, row.bytes.as_slice()))
                .collect::<Vec<_>>(),
            [(&b"card-of-bob"[..], second, &b"another text of bob"[..])],
            "a row given again with the bytes it holds is owed to no one"
        );
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].key, b"card-of-carol");
        assert_eq!(
            blob_conformance::holders_of(&store, &BLOB).len(),
            2,
            "the keeper and the row"
        );
        assert_eq!(
            blob_conformance::holders_of(store.inner(), &BLOB),
            [],
            "the wrapped store holds the grant under the address's entry"
        );
        let live = held(&store, incarnation);
        assert_eq!(live.len(), 1);
        assert_eq!(
            live[0].named(),
            Named::new("rooms", "room-of-alice", "board", "viewer-alice")
        );
    }

    /// Equal bytes kept in two rows give the wrapped store two digests, whichever of the names of a
    /// row tells the two apart: the key, the viewer, the value, the session or the machine. So the
    /// file shows no two rows to hold one value. The digest is the row's own and stays while its
    /// bytes do. Red if any of the five is left out of what the digest is made of.
    #[test]
    fn equal_bytes_of_two_rows_have_two_digests() {
        let harness = on_sqlite("published-digests");
        let board = |viewer| Published {
            value: "board",
            viewer,
        };
        let places: [(&str, &str, Published<'_>, &[u8]); 7] = [
            ("rooms", "k", board("alice"), b"a"),
            ("rooms", "k", board("alice"), b"b"),
            ("rooms", "k", board("bob"), b"a"),
            ("rooms", "k", board(""), b"a"),
            (
                "rooms",
                "k",
                Published {
                    value: "seats",
                    viewer: "alice",
                },
                b"a",
            ),
            ("rooms", "other", board("alice"), b"a"),
            ("halls", "k", board("alice"), b"a"),
        ];
        let kept = || -> Vec<Vec<u8>> {
            places
                .iter()
                .map(|(machine, session, of, key)| {
                    let store = Sealed::new(
                        SqliteStore::open(harness.0.database())
                            .expect("opening the store")
                            .of_machine(machine),
                        super::first_keys(),
                    );
                    let lease = store
                        .acquire(session, "a", LATEST_MOMENT, 0)
                        .expect("a lease");
                    let version = SessionStore::get(&store, session)
                        .expect("a read")
                        .map_or(0, |stored| stored.version);
                    // Each row in a changelog started anew, so that one is read alone.
                    let rows = [Row::new(key, b"one value of all", &[])];
                    let values = [ValueWrite {
                        of: *of,
                        edit: Edit::Start {
                            generation: &GENERATION,
                            rows: &rows,
                        },
                    }];
                    store
                        .write(
                            session,
                            &Write {
                                values: &values,
                                now_ms: 1_000,
                                ..Write::put(b"state", None, version, lease.fence)
                            },
                        )
                        .expect("a write that gives a value");
                    let viewer = match of.viewer {
                        "" => String::new(),
                        viewer => store.digest_of(viewer),
                    };
                    let under = Published {
                        value: of.value,
                        viewer: &viewer,
                    };
                    let owed = store
                        .inner()
                        .owed(&store.digest_of(session), under, Cursor::Nothing, 8)
                        .expect("a read of the wrapped store");
                    let Some(Owed::Page { rows, .. }) = owed else {
                        panic!("the wrapped store holds the changelog: {owed:?}");
                    };
                    assert_eq!(rows.len(), 1);
                    rows[0].bytes.clone()
                })
                .collect()
        };
        let digests = kept();
        for (at, digest) in digests.iter().enumerate() {
            for (other, of_other) in digests.iter().enumerate().skip(at + 1) {
                assert_ne!(
                    digest, of_other,
                    "{:?} and {:?} show that they hold one value",
                    places[at], places[other]
                );
            }
        }
        assert_eq!(kept(), digests, "the same bytes of the same row");
    }

    /// A row's records moved, in the wrapped store, to another row of the changelog, to the equal
    /// row of another session, or a key's to a value's, do not open there. Red if a record is bound
    /// to less than its changelog and its row.
    #[test]
    fn a_record_moved_to_another_row_does_not_open() {
        let harness = on_sqlite("published-moved");
        let store = rooms(&harness);
        published(&store, "k");
        published(&store, "other");
        let rows: Vec<(RowPlace, SealedRow)> = kept(&store)
            .into_iter()
            .filter(|(place, sealed)| {
                place.session == store.digest_of("k") && !sealed.value.is_empty()
            })
            .collect();
        let (at, own) = rows[0].clone();
        let entries = |place: &RowPlace| (place.value.clone(), place.key.clone());
        let elsewhere: Vec<(RowPlace, SealedRow)> = kept(&store)
            .into_iter()
            .filter(|(place, sealed)| {
                place.session == store.digest_of("other") && !sealed.value.is_empty()
            })
            .collect();
        assert!(
            elsewhere
                .iter()
                .all(|(place, _)| entries(place) != entries(&at)),
            "an equal key of two sessions has two entries"
        );
        let given = |sealed: SealedRow| {
            let before = store
                .inner()
                .sealed_value_row(&at)
                .expect("a read")
                .expect("the row");
            assert!(store
                .inner()
                .reseal_value_row(&at, &before, &sealed)
                .expect("a replacement in the wrapped store"));
            store.owed_together("k", &[(BOARD_OF_ALICE, Cursor::Nothing)], 8)
        };
        for (moved, why) in [
            (rows[1].1.clone(), "both records of another row"),
            (
                SealedRow {
                    key: rows[1].1.key.clone(),
                    ..own.clone()
                },
                "the record of another row's key",
            ),
            (
                SealedRow {
                    value: rows[1].1.value.clone(),
                    ..own.clone()
                },
                "the record of another row's value",
            ),
            (
                SealedRow {
                    key: own.value.clone(),
                    value: own.key.clone(),
                },
                "the two records in each other's place",
            ),
            (
                elsewhere[0].1.clone(),
                "the records of another session's row",
            ),
            (
                elsewhere[1].1.clone(),
                "the records of another session's row",
            ),
        ] {
            assert!(given(moved).is_err(), "{why} opened");
        }
        assert!(given(own).is_ok(), "the row's own records open");

        let incarnation = subscribed(&store, "k");
        assert_eq!(
            store
                .subscribe(
                    MEMBER,
                    incarnation,
                    2,
                    Named::new("rooms", "other", "board", "viewer-alice"),
                    4,
                    10
                )
                .expect("a subscribe"),
            Subscribing::Made
        );
        let live = store
            .inner()
            .subscribed_after(None, 8)
            .expect("the wrapped store's subscriptions");
        assert!(store
            .inner()
            .reseal_subscription(incarnation, 1, &live[0].1.sealed, &live[1].1.sealed)
            .expect("a replacement in the wrapped store"));
        assert!(
            store.subscriptions(MEMBER, incarnation, 20).is_err(),
            "the record of another subscription opened"
        );
    }

    /// Both passes move every record of the handle's machine to the active key, a marker's too, and
    /// owe no subscriber anything: what the changelog and the subscriptions answer is what they
    /// answered. A row written between a pass's read and its replacement is left as it was written,
    /// another machine's rows are its own handle's to move, and the new key alone then opens all.
    #[test]
    fn a_reseal_pass_moves_every_published_row_and_subscription_to_the_active_key() {
        let harness = on_sqlite("published-reseal");
        let store = rooms(&harness);
        let [first, _] = published(&store, "k");
        let incarnation = subscribed(&store, "k");
        let halls = Sealed::new(
            SqliteStore::open(harness.0.database())
                .expect("opening the store")
                .of_machine("halls"),
            super::first_keys(),
        );
        published(&halls, "k");
        let before = (board(&store, "k", first), held(&store, incarnation));
        let (stale_at, stale) = kept(&store).remove(0);

        store.set_keys(keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)]));
        assert_eq!(
            store.reseal_changelogs().expect("a pass"),
            Resealed {
                resealed: 3,
                left: 0,
                refused: 0,
            },
            "two rows and a marker, and none of another machine's"
        );
        assert_eq!(
            store.reseal_subscriptions().expect("a pass"),
            Resealed {
                resealed: 1,
                left: 0,
                refused: 0,
            }
        );
        let moved = kept(&store);
        assert_eq!(moved.len(), 3);
        assert_eq!(
            moved
                .iter()
                .filter(|(_, sealed)| sealed.value.is_empty())
                .count(),
            1,
            "the marker keeps nothing of the value removed"
        );
        for (_, sealed) in &moved {
            assert_eq!(record_key_id(&sealed.key).expect("a record"), ID_2);
            if !sealed.value.is_empty() {
                assert_eq!(record_key_id(&sealed.value).expect("a record"), ID_2);
            }
        }
        for (_, sealed) in kept(&halls) {
            assert_eq!(record_key_id(&sealed.key).expect("a record"), ID_1);
        }
        assert!(
            !store
                .inner()
                .reseal_value_row(&stale_at, &stale, &stale)
                .expect("a replacement from the records before the pass"),
            "a change made in between is not overwritten"
        );
        assert_eq!(
            store.reseal_changelogs().expect("a second pass"),
            Resealed::default()
        );
        assert_eq!(
            store.reseal_subscriptions().expect("a second pass"),
            Resealed::default()
        );
        store.set_keys(keys_of(ID_2, &[(ID_2, KEY_2)]));
        assert_eq!(
            (board(&store, "k", first), held(&store, incarnation)),
            before,
            "the new key alone opens all of it, and nothing is owed for the pass"
        );
        assert_eq!(
            store.reseal_changelogs().expect("a pass with one key"),
            Resealed::default()
        );
        halls.set_keys(keys_of(ID_2, &[(ID_2, KEY_2)]));
        assert_eq!(
            halls
                .reseal_changelogs()
                .expect("a pass without the old key"),
            Resealed {
                resealed: 0,
                left: 0,
                refused: 3,
            },
            "what does not open is counted and left"
        );
    }
}

/// ADR 0113, D4 and D5, under ADR 0109, D8: a member of an open machine is kept under the entry of
/// its name, a write made under its incarnation names it by the same entry and is judged by it, and
/// the file holds no member's name. Red if the sealing store hands the wrapped store a member's
/// name in the clear, in a join, an exchange or a write.
#[test]
fn a_member_is_kept_under_the_entry_of_its_name_and_a_write_names_it_so() {
    const TERMS: Terms = Terms {
        lease_ms: 10_000,
        provisional_ms: 1_000,
        max_members: 4,
        proof_required: false,
    };
    let scratch = Scratch::new("membership-entry");
    let sealed = Sealed::new(
        SqliteStore::open(scratch.database()).expect("opening the store"),
        first_keys(),
    );
    let member = "phone/an-instance-named-by-its-host";
    let offered = sealed
        .offer(member, "n1", TERMS.provisional_ms, 100)
        .expect("a join is answered");
    assert!(matches!(
        sealed
            .admit(member, offered.incarnation, 1, TERMS, 100)
            .expect("an exchange is judged"),
        Admission::Confirmed { .. }
    ));
    let clear = sealed.inner().membership(member).expect("reading");
    assert!(
        clear.member.is_none() && clear.offer.is_none(),
        "nothing is kept under the name"
    );
    assert!(sealed
        .inner()
        .membership(&sealed.digest_of(member))
        .expect("reading")
        .member
        .is_some());
    assert_eq!(sealed.member_entry(member), sealed.digest_of(member));
    let lease = sealed
        .acquire("k", "p", 60_000, 100)
        .expect("a lease on a free key");
    let standing = [Under {
        member,
        incarnation: offered.incarnation,
    }];
    let written = sealed
        .write(
            "k",
            &Write {
                now_ms: 200,
                under: &standing,
                ..Write::put(b"state", None, 0, lease.fence)
            },
        )
        .expect("a write under the incarnation the member stands under is kept");
    let other = [Under {
        member,
        incarnation: offered.incarnation + 1,
    }];
    assert!(matches!(
        sealed.write(
            "k",
            &Write {
                now_ms: 300,
                under: &other,
                ..Write::put(b"state", None, written.version, lease.fence)
            },
        ),
        Err(WriteError::Conflict(Conflict::Incarnation {
            current: Some(current),
            ..
        })) if current == offered.incarnation
    ));
    let medium = scratch.every_byte();
    assert!(
        !medium
            .windows(member.len())
            .any(|window| window == member.as_bytes()),
        "the file holds no member's name"
    );
}

mod credentials_in_memory {
    use super::credential_conformance;
    kit!(
        credential_conformance,
        in_memory,
        [
            a_name_is_pinned_to_its_first_secret,
            an_unpinned_name_is_pinned_again,
            a_token_is_kept_once_under_its_digest,
            a_token_expires_at_its_moment,
            a_revoked_name_keeps_no_live_token_and_no_pin,
            handles_share_the_credentials,
            a_pin_is_replaced_only_from_the_bytes_it_holds,
            a_tokens_sealed_bytes_are_replaced_only_from_what_it_holds,
        ]
    );
}

mod credentials_on_sqlite {
    use super::credential_conformance;
    kit!(
        credential_conformance,
        on_sqlite,
        [
            a_name_is_pinned_to_its_first_secret,
            an_unpinned_name_is_pinned_again,
            a_token_is_kept_once_under_its_digest,
            a_token_expires_at_its_moment,
            a_revoked_name_keeps_no_live_token_and_no_pin,
            handles_share_the_credentials,
            a_pin_is_replaced_only_from_the_bytes_it_holds,
            a_tokens_sealed_bytes_are_replaced_only_from_what_it_holds,
        ]
    );
}

mod keys_in_memory {
    use super::key_conformance;
    kit!(
        key_conformance,
        in_memory,
        [
            a_key_is_kept_once_under_its_id,
            a_generation_makes_one_key,
            a_retired_key_stays_retired,
            a_key_is_rewrapped_in_place,
            the_first_naming_key_is_kept,
            handles_share_the_keys,
        ]
    );
}

mod keys_on_sqlite {
    use super::key_conformance;
    kit!(
        key_conformance,
        on_sqlite,
        [
            a_key_is_kept_once_under_its_id,
            a_generation_makes_one_key,
            a_retired_key_stays_retired,
            a_key_is_rewrapped_in_place,
            the_first_naming_key_is_kept,
            handles_share_the_keys,
        ]
    );
}

mod values_in_memory {
    use super::kv_conformance;
    kit!(
        kv_conformance,
        in_memory,
        [
            a_value_is_read_at_the_version_its_write_gave_it,
            a_put_if_writes_only_over_the_version_it_names,
            the_quota_is_judged_only_for_a_write_that_would_be_made,
            a_put_if_repeated_under_its_identity_answers_its_first_result,
            the_keys_are_walked_in_the_order_of_their_bytes,
            the_values_are_listed_a_page_at_a_time,
            a_value_is_replaced_only_from_the_bytes_it_holds,
            handles_share_the_values,
            a_removal_of_a_session_deletes_its_identities_first_results,
        ]
    );
}

mod values_on_sqlite {
    use super::kv_conformance;
    kit!(
        kv_conformance,
        on_sqlite,
        [
            a_value_is_read_at_the_version_its_write_gave_it,
            a_put_if_writes_only_over_the_version_it_names,
            the_quota_is_judged_only_for_a_write_that_would_be_made,
            a_put_if_repeated_under_its_identity_answers_its_first_result,
            the_keys_are_walked_in_the_order_of_their_bytes,
            the_values_are_listed_a_page_at_a_time,
            a_value_is_replaced_only_from_the_bytes_it_holds,
            handles_share_the_values,
            a_removal_of_a_session_deletes_its_identities_first_results,
        ]
    );
}

mod exchanges_in_memory {
    use super::exchange_conformance;
    kit!(
        exchange_conformance,
        in_memory,
        [
            a_request_is_kept_once_under_its_identity,
            a_call_made_for_an_entry_keeps_one_request,
            the_requests_are_listed_a_page_at_a_time,
            a_request_is_replaced_only_from_the_bytes_it_holds,
            handles_share_the_requests,
            a_removal_of_a_session_deletes_its_identities_requests,
            a_write_that_leaves_an_entry_deletes_its_requests,
            a_write_deletes_the_requests_of_the_operations_it_names,
            a_request_is_kept_only_under_the_lease_held,
            a_result_is_kept_once_under_its_invocation,
            what_an_invocation_keeps_holds_the_blobs_it_names,
        ]
    );
}

mod exchanges_on_sqlite {
    use super::exchange_conformance;
    kit!(
        exchange_conformance,
        on_sqlite,
        [
            a_request_is_kept_once_under_its_identity,
            a_call_made_for_an_entry_keeps_one_request,
            the_requests_are_listed_a_page_at_a_time,
            a_request_is_replaced_only_from_the_bytes_it_holds,
            handles_share_the_requests,
            a_removal_of_a_session_deletes_its_identities_requests,
            a_write_that_leaves_an_entry_deletes_its_requests,
            a_write_deletes_the_requests_of_the_operations_it_names,
            a_request_is_kept_only_under_the_lease_held,
            a_result_is_kept_once_under_its_invocation,
            what_an_invocation_keeps_holds_the_blobs_it_names,
        ]
    );
}

/// ADR 0150, D6 under ADR 0109, D8: the file of a sealed store holds none of a kept request nor
/// the session and invoke its identity names; a request moved to another identity does not open;
/// and a re-seal pass moves every request to the active key, its time kept.
mod exchanges_sealed {
    use sce_rust_crypto::sealed::{record_key_id, Sealed};
    use sce_rust_session_store::{
        ExchangeStore, FactIdentity, Identity, Keeping, KeptIdentity, KeptRequest,
        OperationIdentity, SqliteStore,
    };

    use super::{keys_of, on_sqlite, ID_1, ID_2, KEY_1, KEY_2};

    /// Start `start` of an exchange of alice's in the session of alice.
    const fn of_alice(start: u64) -> OperationIdentity<'static> {
        OperationIdentity::Invocation(Identity {
            session: "session-of-alice",
            incarnation: None,
            invoke: "exchange-of-alice",
            start,
        })
    }

    /// The first start of the exchange.
    const FIRST: OperationIdentity<'static> = of_alice(1);

    /// The second start of the same exchange.
    const SECOND: OperationIdentity<'static> = of_alice(2);

    /// The invocation `identity` is of.
    fn invocation_of(identity: &OperationIdentity<'static>) -> Identity<'static> {
        match identity {
            OperationIdentity::Invocation(invocation) => *invocation,
            OperationIdentity::Fact(_) => panic!("the identity of an invocation"),
        }
    }

    /// The call the machine `order_out` makes for the entry at `position`.
    const fn carried(position: u64) -> OperationIdentity<'static> {
        OperationIdentity::Fact(FactIdentity {
            store: "store-1",
            position,
            machine: "order_out",
            seam: "tracker",
            operation: "create",
        })
    }

    /// A request of `text` kept at `kept_ms`.
    fn request(text: &[u8], kept_ms: u64) -> KeptRequest {
        KeptRequest {
            request: text.to_vec(),
            kept_ms,
        }
    }

    #[test]
    fn a_file_read_without_the_key_holds_none_of_a_kept_request() {
        let harness = on_sqlite("exchange-medium");
        let store = harness.sealed();
        assert_eq!(
            store
                .keep_request(&FIRST, None, &request(b"POST a pizza for alice", 1_000))
                .expect("a keep"),
            Keeping::Kept
        );
        drop(store);
        let medium = harness.0.every_byte();
        for clear in [
            &b"POST a pizza for alice"[..],
            b"session-of-alice",
            b"exchange-of-alice",
        ] {
            assert!(
                !medium.windows(clear.len()).any(|window| window == clear),
                "{} is in the clear on the medium",
                String::from_utf8_lossy(clear)
            );
        }
        let store = harness.sealed();
        assert_eq!(
            store.kept_request(&FIRST).expect("read back"),
            Some(request(b"POST a pizza for alice", 1_000))
        );
    }

    #[test]
    fn a_request_moved_to_another_identity_does_not_open() {
        let harness = on_sqlite("exchange-moved");
        let store = harness.sealed();
        store
            .keep_request(&FIRST, None, &request(b"first", 1))
            .expect("a keep");
        let inner = store.inner();
        let indexed_first = inner
            .requests_after(None, 1)
            .expect("the wrapped listing")
            .remove(0);
        let OperationIdentity::Invocation(indexed) = indexed_first.0.identity() else {
            panic!("an invocation's identity: {:?}", indexed_first.0)
        };
        let second_entry = OperationIdentity::Invocation(Identity {
            start: 2,
            ..indexed
        });
        assert_eq!(
            inner
                .keep_request(&second_entry, None, &indexed_first.1)
                .expect("the record copied under another identity"),
            Keeping::Kept
        );
        assert!(
            store.kept_request(&SECOND).is_err(),
            "a record moved to another identity is refused"
        );
        assert!(
            store.kept_request(&FIRST).is_ok(),
            "the identity it came from still opens"
        );
    }

    /// ADR 0243, D6: a request a call made for an entry of a journal kept is sealed and bound to
    /// the entry, the follower and the call as an invocation's is to the invocation. Red if it is
    /// kept in the clear, or if the bytes it is sealed for leave a member of the identity out.
    #[test]
    fn a_request_kept_for_an_entry_is_sealed_and_bound_to_the_entry() {
        let harness = on_sqlite("exchange-entry");
        let store = harness.sealed();
        store
            .keep_request(
                &carried(7),
                None,
                &request(b"POST a pizza for alice", 1_000),
            )
            .expect("a keep for an entry");
        let medium = harness.0.every_byte();
        assert!(
            !medium
                .windows(b"pizza for alice".len())
                .any(|window| window == b"pizza for alice"),
            "the request is in the clear on the medium"
        );
        assert_eq!(
            store.kept_request(&carried(7)).expect("read back"),
            Some(request(b"POST a pizza for alice", 1_000))
        );
        let record = store
            .inner()
            .kept_request(&carried(7))
            .expect("the wrapped read")
            .expect("a record");
        for moved in [
            carried(8),
            OperationIdentity::Fact(FactIdentity {
                store: "store-1",
                position: 7,
                machine: "order_out",
                seam: "tracker",
                operation: "post",
            }),
        ] {
            assert_eq!(
                store
                    .inner()
                    .keep_request(&moved, None, &record)
                    .expect("the record copied under another identity"),
                Keeping::Kept
            );
            assert!(
                store.kept_request(&moved).is_err(),
                "a record moved to {moved:?} is refused"
            );
        }
    }

    #[test]
    fn a_reseal_pass_moves_every_request_to_the_active_key() {
        let harness = on_sqlite("exchange-reseal");
        let first = harness.sealed();
        first
            .keep_request(&FIRST, None, &request(b"1", 10))
            .expect("a request");
        first
            .keep_request(&SECOND, None, &request(b"2", 20))
            .expect("another");
        first
            .keep_request(&carried(7), None, &request(b"3", 30))
            .expect("one for an entry");
        drop(first);
        let rotated = Sealed::new(
            SqliteStore::open(harness.0.database()).expect("the store"),
            keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)]),
        );
        let resealed = rotated.reseal_requests().expect("a pass");
        assert_eq!(
            (resealed.resealed, resealed.left, resealed.refused),
            (3, 0, 0)
        );
        for (_, row) in rotated
            .inner()
            .requests_after(None, 10)
            .expect("the wrapped rows")
        {
            assert_eq!(record_key_id(&row.request).expect("a record"), ID_2);
        }
        assert_eq!(
            rotated.kept_request(&SECOND).expect("read back"),
            Some(request(b"2", 20)),
            "a pass keeps the time"
        );
        assert_eq!(
            rotated
                .requests_after(Some(&KeptIdentity::of(&FIRST)), 10)
                .expect("the listing after the first")
                .into_iter()
                .map(|(identity, _)| identity)
                .collect::<Vec<_>>(),
            vec![KeptIdentity::of(&SECOND), KeptIdentity::of(&carried(7))],
            "the sealing store lists the identities, not their entries"
        );
        assert_eq!(
            rotated.reseal_requests().expect("a second pass").resealed,
            0,
            "nothing is left under the retired key"
        );
    }

    #[test]
    fn a_reseal_pass_moves_every_result_to_the_active_key() {
        let harness = on_sqlite("exchange-reseal-results");
        let first = harness.sealed();
        let results = [
            (invocation_of(&FIRST), &b"1"[..]),
            (invocation_of(&SECOND), &b"2"[..]),
        ];
        for (of, result) in results {
            first.keep_result(&of, None, result, &[]).expect("a result");
        }
        first
            .keep_request(&FIRST, None, &request(b"3", 10))
            .expect("a request under the identity of a result");
        drop(first);
        let rotated = Sealed::new(
            SqliteStore::open(harness.0.database()).expect("the store"),
            keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)]),
        );
        let resealed = rotated.reseal_results().expect("a pass");
        assert_eq!(
            (resealed.resealed, resealed.left, resealed.refused),
            (2, 0, 0)
        );
        let kept = rotated
            .inner()
            .results_after(None, 10)
            .expect("the wrapped rows");
        assert_eq!(kept.len(), results.len());
        for (_, record) in kept {
            assert_eq!(record_key_id(&record).expect("a record"), ID_2);
        }
        for (of, result) in results {
            assert_eq!(
                rotated.kept_result(&of).expect("read back").as_deref(),
                Some(result)
            );
        }
        assert_eq!(
            rotated.reseal_results().expect("a second pass").resealed,
            0,
            "nothing is left under the retired key"
        );
        assert_eq!(
            rotated
                .reseal_requests()
                .expect("the requests' pass")
                .resealed,
            1,
            "a request is moved by the pass of its own"
        );
    }
}

mod outbound_in_memory {
    use super::outbound_credential_conformance;
    kit!(
        outbound_credential_conformance,
        in_memory,
        [
            a_provisioned_credential_is_read_back,
            a_first_provisioning_is_made_only_where_none_is,
            a_write_is_made_only_over_the_generation_it_read,
            of_two_writes_over_one_generation_one_is_made,
            a_credential_removed_and_provisioned_again_takes_a_new_generation,
            the_credentials_are_listed_a_page_at_a_time,
            secrets_are_replaced_only_from_the_bytes_they_hold,
            a_moment_past_the_latest_is_kept_as_the_latest,
        ]
    );
}

mod outbound_on_sqlite {
    use super::outbound_credential_conformance;
    kit!(
        outbound_credential_conformance,
        on_sqlite,
        [
            a_provisioned_credential_is_read_back,
            a_first_provisioning_is_made_only_where_none_is,
            a_write_is_made_only_over_the_generation_it_read,
            of_two_writes_over_one_generation_one_is_made,
            a_credential_removed_and_provisioned_again_takes_a_new_generation,
            the_credentials_are_listed_a_page_at_a_time,
            secrets_are_replaced_only_from_the_bytes_they_hold,
            a_moment_past_the_latest_is_kept_as_the_latest,
        ]
    );
}

/// ADR 0150, D5 under ADR 0109, D8: the file of a sealed store holds neither the secrets of a
/// credential nor its name; secrets moved to another credential's row do not open; and a re-seal
/// pass moves every credential to the active key, its generation kept, so a refresh that claimed
/// the row before the pass still writes.
mod outbound_sealed {
    use sce_rust_crypto::sealed::{record_key_id, Sealed};
    use sce_rust_session_store::{
        OutboundCredentialStore, OutboundWrite, OutboundWritten, SqliteStore,
    };

    use super::{keys_of, on_sqlite, ID_1, ID_2, KEY_1, KEY_2};

    #[test]
    fn a_file_read_without_the_key_holds_no_secret_of_a_credential() {
        let harness = on_sqlite("outbound-medium");
        let store = harness.sealed();
        let generation = store
            .provision_outbound("billing-of-alice", b"client-secret-of-alice")
            .expect("a provisioning");
        assert!(matches!(
            store
                .write_outbound(
                    "billing-of-alice",
                    generation,
                    &OutboundWrite {
                        secrets: Some(b"access-token-of-alice".to_vec()),
                        expires_ms: 9_000,
                        claimed_until_ms: 0,
                    },
                )
                .expect("a refresh"),
            OutboundWritten::Written { .. }
        ));
        drop(store);
        let medium = harness.0.every_byte();
        for clear in [
            &b"client-secret-of-alice"[..],
            b"access-token-of-alice",
            b"billing-of-alice",
        ] {
            assert!(
                !medium.windows(clear.len()).any(|window| window == clear),
                "{} is in the clear on the medium",
                String::from_utf8_lossy(clear)
            );
        }
        let row = harness
            .sealed()
            .outbound_credential("billing-of-alice")
            .expect("read back")
            .expect("the credential");
        assert_eq!(row.secrets, b"access-token-of-alice");
        assert_eq!(row.expires_ms, 9_000);
    }

    #[test]
    fn secrets_moved_to_another_credential_do_not_open() {
        let harness = on_sqlite("outbound-moved");
        let store = harness.sealed();
        store
            .provision_outbound("billing", b"the billing secret")
            .expect("a provisioning");
        store
            .provision_outbound("mail", b"the mail secret")
            .expect("another");
        let inner: &SqliteStore = store.inner();
        let (billing, mail) = (store.digest_of("billing"), store.digest_of("mail"));
        let of_billing = inner
            .outbound_credential(&billing)
            .expect("the wrapped row")
            .expect("held");
        let of_mail = inner
            .outbound_credential(&mail)
            .expect("the wrapped row")
            .expect("held");
        assert!(inner
            .reseal_outbound(&mail, &of_mail.secrets, &of_billing.secrets)
            .expect("the record copied over another credential's"));
        assert!(
            store.outbound_credential("mail").is_err(),
            "secrets moved to another credential are refused"
        );
        assert!(
            store.outbound_credential("billing").is_ok(),
            "the credential they came from still opens"
        );
    }

    #[test]
    fn a_reseal_pass_moves_every_credential_to_the_active_key() {
        let harness = on_sqlite("outbound-reseal");
        let first = harness.sealed();
        first
            .provision_outbound("billing", b"1")
            .expect("a provisioning");
        let claimed = match first
            .write_outbound(
                "billing",
                first
                    .outbound_credential("billing")
                    .expect("read")
                    .expect("held")
                    .generation,
                &OutboundWrite {
                    secrets: None,
                    expires_ms: 0,
                    claimed_until_ms: 60_000,
                },
            )
            .expect("a claim")
        {
            OutboundWritten::Written { generation } => generation,
            other => panic!("the claim was answered {other:?}"),
        };
        first.provision_outbound("mail", b"2").expect("another");
        drop(first);
        let rotated = Sealed::new(
            SqliteStore::open(harness.0.database()).expect("the store"),
            keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)]),
        );
        let resealed = rotated.reseal_outbound_credentials().expect("a pass");
        assert_eq!(
            (resealed.resealed, resealed.left, resealed.refused),
            (2, 0, 0)
        );
        for row in rotated
            .inner()
            .outbound_after(None, 10)
            .expect("the wrapped rows")
        {
            assert_eq!(record_key_id(&row.secrets).expect("a record"), ID_2);
        }
        assert!(
            matches!(
                rotated
                    .write_outbound(
                        "billing",
                        claimed,
                        &OutboundWrite {
                            secrets: Some(b"refreshed".to_vec()),
                            expires_ms: 9_000,
                            claimed_until_ms: 0,
                        },
                    )
                    .expect("the claim's write"),
                OutboundWritten::Written { .. }
            ),
            "a pass moves no generation"
        );
        assert_eq!(
            rotated
                .outbound_after(Some("billing"), 10)
                .expect("the listing after billing")
                .into_iter()
                .map(|row| row.name)
                .collect::<Vec<_>>(),
            vec!["mail".to_string()],
            "the sealing store lists the names, not their entries"
        );
        assert_eq!(
            rotated
                .reseal_outbound_credentials()
                .expect("a second pass")
                .resealed,
            0,
            "nothing is left under the retired key, the refresh's write sealed under the active one"
        );
    }
}

mod audit_in_memory {
    use super::audit_conformance;
    kit!(
        audit_conformance,
        in_memory,
        [
            rows_are_appended_one_past_the_head,
            a_checkpoint_is_kept_with_its_row_or_on_its_own,
            an_append_repeated_under_its_identity_answers_its_first_sequence,
            a_segment_is_deleted_whole_up_to_a_checkpoint,
            streams_are_kept_apart,
            handles_share_the_log,
            an_entry_and_a_signature_are_replaced_only_from_what_they_hold,
            a_removal_of_a_session_deletes_its_identities_and_no_row,
        ]
    );
}

mod audit_on_sqlite {
    use super::audit_conformance;
    kit!(
        audit_conformance,
        on_sqlite,
        [
            rows_are_appended_one_past_the_head,
            a_checkpoint_is_kept_with_its_row_or_on_its_own,
            an_append_repeated_under_its_identity_answers_its_first_sequence,
            a_segment_is_deleted_whole_up_to_a_checkpoint,
            streams_are_kept_apart,
            handles_share_the_log,
            an_entry_and_a_signature_are_replaced_only_from_what_they_hold,
            a_removal_of_a_session_deletes_its_identities_and_no_row,
        ]
    );
}

mod journal_in_memory {
    use super::journal_conformance;
    kit!(
        journal_conformance,
        in_memory,
        [
            an_entry_is_made_by_its_sessions_write_or_not_at_all,
            a_batch_appends_item_by_item,
            a_removed_session_keeps_its_journal,
            an_input_makes_one_entry_and_a_reader_misses_none,
            a_reader_waits_for_a_lower_number_still_open,
            a_page_is_resumed_where_it_ended,
            a_moment_is_never_below_the_one_before_it,
            an_answer_as_of_a_position_does_not_change,
            an_observed_entry_is_kept_once_for_its_origin,
            an_origin_id_is_held_to_its_bound,
            an_observed_change_is_kept_once_per_origin_and_version,
            observations_are_appended_by_the_write_that_keeps_the_checkpoint,
            a_session_and_an_observed_stream_share_no_name,
            a_write_stopped_partway_leaves_its_state_and_its_entries_or_neither,
            a_fact_is_kept_with_the_bytes_made_for_its_position,
            who_a_fact_was_said_for_is_kept_with_it,
            what_a_fact_was_decided_having_read_is_kept_with_it,
            data_is_replaced_only_from_what_it_holds,
            handles_share_the_journal,
            a_reader_keeps_how_far_it_read,
            every_handle_answers_the_stores_identity,
        ]
    );
}

mod journal_on_sqlite {
    use super::journal_conformance;
    kit!(
        journal_conformance,
        on_sqlite,
        [
            an_entry_is_made_by_its_sessions_write_or_not_at_all,
            a_batch_appends_item_by_item,
            a_removed_session_keeps_its_journal,
            an_input_makes_one_entry_and_a_reader_misses_none,
            a_reader_waits_for_a_lower_number_still_open,
            a_page_is_resumed_where_it_ended,
            a_moment_is_never_below_the_one_before_it,
            an_answer_as_of_a_position_does_not_change,
            an_observed_entry_is_kept_once_for_its_origin,
            an_origin_id_is_held_to_its_bound,
            an_observed_change_is_kept_once_per_origin_and_version,
            observations_are_appended_by_the_write_that_keeps_the_checkpoint,
            a_session_and_an_observed_stream_share_no_name,
            a_write_stopped_partway_leaves_its_state_and_its_entries_or_neither,
            a_fact_is_kept_with_the_bytes_made_for_its_position,
            who_a_fact_was_said_for_is_kept_with_it,
            what_a_fact_was_decided_having_read_is_kept_with_it,
            data_is_replaced_only_from_what_it_holds,
            handles_share_the_journal,
            a_reader_keeps_how_far_it_read,
            every_handle_answers_the_stores_identity,
        ]
    );
}

mod queue_in_memory {
    use super::queue_conformance;
    kit!(
        queue_conformance,
        in_memory,
        [
            a_row_is_made_by_its_senders_write_or_not_at_all,
            a_rows_sender_is_the_session_that_wrote_it,
            a_batch_queues_item_by_item,
            a_reader_waits_for_a_lower_position_still_open,
            a_page_is_resumed_where_it_ended,
            the_mark_only_rises_and_takes_what_it_passed,
            a_write_stopped_partway_leaves_its_state_and_its_rows_or_neither,
            an_envelope_is_kept_with_the_bytes_made_for_its_position,
            an_envelope_is_replaced_only_from_what_it_holds,
            queues_are_listed_by_their_names,
        ]
    );

    #[test]
    fn one_store_is_one_identity() {
        queue_conformance::one_store_is_one_identity(
            &super::in_memory("identity"),
            &super::in_memory("another-identity"),
        );
    }
}

mod queue_on_sqlite {
    use super::queue_conformance;
    kit!(
        queue_conformance,
        on_sqlite,
        [
            a_row_is_made_by_its_senders_write_or_not_at_all,
            a_rows_sender_is_the_session_that_wrote_it,
            a_batch_queues_item_by_item,
            a_reader_waits_for_a_lower_position_still_open,
            a_page_is_resumed_where_it_ended,
            the_mark_only_rises_and_takes_what_it_passed,
            a_write_stopped_partway_leaves_its_state_and_its_rows_or_neither,
            an_envelope_is_kept_with_the_bytes_made_for_its_position,
            an_envelope_is_replaced_only_from_what_it_holds,
            queues_are_listed_by_their_names,
        ]
    );

    #[test]
    fn one_store_is_one_identity() {
        queue_conformance::one_store_is_one_identity(
            &super::on_sqlite("identity"),
            &super::on_sqlite("another-identity"),
        );
    }
}

mod members_in_memory {
    use super::membership_conformance;
    kit!(
        membership_conformance,
        in_memory,
        [
            a_join_offers_and_the_exchange_that_names_it_confirms,
            a_repeated_join_is_offered_the_same_incarnation,
            a_late_join_puts_no_live_member_out,
            what_the_store_does_not_hold_is_fenced,
            a_mark_only_rises_and_every_handle_reads_it,
            a_write_keeps_a_run_only_under_an_incarnation_the_store_holds,
            no_member_is_taken_past_the_bound,
            what_ran_out_is_swept_and_told,
            a_removed_members_outbox_ends_in_the_write_that_removes_it,
            an_envelope_is_kept_for_the_incarnation_it_was_written_for_alone,
            an_incarnation_given_up_is_ended_before_it_is_confirmed_too,
            an_ended_member_is_ended_to_every_handle,
            a_batch_judges_each_write_by_its_own_incarnations,
            a_name_is_held_by_its_credential_while_its_offer_or_its_member_stands,
            an_offer_for_a_proof_is_confirmed_by_one_alone,
            a_member_acts_for_a_person_where_a_proof_is_required,
            an_offer_is_judged_by_as_many_proofs_as_may_be,
            a_confirmation_binds_its_person_to_its_incarnation_alone,
            a_confirmation_ends_the_outbox_of_the_incarnation_before,
            a_delegation_ends_its_incarnation_at_until,
            a_revocation_ends_what_it_names_in_one_write,
            a_write_that_revokes_a_person_ends_whom_it_names_with_its_state,
            a_renewal_moves_until_alone_and_only_for_its_person,
            a_delegations_bytes_are_replaced_only_from_what_they_hold,
            a_settled_value_is_changed_by_its_own_before_it_is_used_and_by_name_after,
            a_settled_value_holds_while_a_fact_was_said_under_it,
            a_number_settled_as_the_most_shrinks_only_where_no_session_is_kept,
            an_envelope_is_kept_for_the_one_it_was_addressed_to_alone,
            the_first_secret_for_addresses_ends_every_member_and_stays,
        ]
    );
}

mod members_on_sqlite {
    use super::membership_conformance;
    kit!(
        membership_conformance,
        on_sqlite,
        [
            a_join_offers_and_the_exchange_that_names_it_confirms,
            a_repeated_join_is_offered_the_same_incarnation,
            a_late_join_puts_no_live_member_out,
            what_the_store_does_not_hold_is_fenced,
            a_mark_only_rises_and_every_handle_reads_it,
            a_write_keeps_a_run_only_under_an_incarnation_the_store_holds,
            no_member_is_taken_past_the_bound,
            what_ran_out_is_swept_and_told,
            a_removed_members_outbox_ends_in_the_write_that_removes_it,
            an_envelope_is_kept_for_the_incarnation_it_was_written_for_alone,
            an_incarnation_given_up_is_ended_before_it_is_confirmed_too,
            an_ended_member_is_ended_to_every_handle,
            a_batch_judges_each_write_by_its_own_incarnations,
            a_name_is_held_by_its_credential_while_its_offer_or_its_member_stands,
            an_offer_for_a_proof_is_confirmed_by_one_alone,
            a_member_acts_for_a_person_where_a_proof_is_required,
            an_offer_is_judged_by_as_many_proofs_as_may_be,
            a_confirmation_binds_its_person_to_its_incarnation_alone,
            a_confirmation_ends_the_outbox_of_the_incarnation_before,
            a_delegation_ends_its_incarnation_at_until,
            a_revocation_ends_what_it_names_in_one_write,
            a_write_that_revokes_a_person_ends_whom_it_names_with_its_state,
            a_renewal_moves_until_alone_and_only_for_its_person,
            a_delegations_bytes_are_replaced_only_from_what_they_hold,
            a_settled_value_is_changed_by_its_own_before_it_is_used_and_by_name_after,
            a_settled_value_holds_while_a_fact_was_said_under_it,
            a_number_settled_as_the_most_shrinks_only_where_no_session_is_kept,
            an_envelope_is_kept_for_the_one_it_was_addressed_to_alone,
            the_first_secret_for_addresses_ends_every_member_and_stays,
        ]
    );
}

/// ADR 0116, D7 under ADR 0109, D8: the file of a sealed store holds nothing of the person a
/// member's incarnation acts for in the clear, and a renewal and a revocation find the person by
/// their entry; a person moved to another member's row does not open; and a re-seal pass moves
/// every person to the active key and changes no answer. The secret addresses name them under (ADR
/// 0116, the amendment of 2026-12-28) is not in the clear there either, and moves with them.
mod members_sealed {
    use sce_rust_crypto::sealed::{record_key_id, Sealed};
    use sce_rust_session_store::{
        Admission, Delegation, Ended, Exchange, Join, Joined, Joining, MembershipStore, Person,
        PersonKey, PersonTag, Renewal, Revocation, RevokedMember, SqliteStore, Terms,
    };

    use super::{keys_of, on_sqlite, ID_1, ID_2, KEY_1, KEY_2};

    const TERMS: Terms = Terms {
        lease_ms: 10_000,
        provisional_ms: 1_000,
        max_members: 8,
        proof_required: false,
    };

    /// The delegation to the person `subject`, proved at 50 with a passkey, until 60000.
    fn delegation(subject: &str) -> Delegation {
        Delegation {
            person: Person {
                issuer: "https://id.example".to_string(),
                subject: subject.to_string(),
                proved_ms: 50,
                method: "webauthn".to_string(),
            },
            until_ms: 60_000,
            sealed: Vec::new(),
            tag: Some(PersonTag([5; PersonTag::BYTES])),
        }
    }

    /// The incarnation `member` is a member under once its join and the exchange that carried a
    /// proof of `subject`, both at 100, confirmed it.
    fn joined(store: &impl MembershipStore, member: &str, subject: &str) -> u64 {
        let offered = store.offer(member, "n1", 1_000, 100).expect("a join");
        let exchange = Exchange {
            incarnation: offered.incarnation,
            mark: 1,
            credential: None,
            delegation: Some(&delegation(subject)),
        };
        assert!(matches!(
            store.admit_as(member, &exchange, TERMS, 100),
            Ok(Admission::Confirmed { .. })
        ));
        offered.incarnation
    }

    /// The person `member` acts for, as `store` holds it.
    fn person_of(store: &impl MembershipStore, member: &str) -> Option<Delegation> {
        store
            .membership(member)
            .expect("reading a membership")
            .member
            .and_then(|held| held.delegation)
    }

    #[test]
    fn a_file_read_without_the_key_holds_none_of_the_person() {
        const SECRET: &[u8] = b"the-secret-addresses-are-made-of";
        let harness = on_sqlite("members-medium");
        let store = harness.sealed();
        store.keep_address_secret(SECRET).expect("a secret");
        let phone = joined(&store, "phone/a1", "alice-subject-0001");
        let join = Join {
            nonce: "n1",
            joining: Joining::Exchange,
            credential: Some("key-of-the-phone"),
        };
        let Ok(Joined::Offered(offered)) = store.offer_as("phone/c3", &join, 1_000, 100) else {
            panic!("a join of a name nobody holds");
        };
        let exchange = Exchange {
            incarnation: offered.incarnation,
            mark: 1,
            credential: join.credential,
            delegation: None,
        };
        assert!(matches!(
            store.admit_as("phone/c3", &exchange, TERMS, 100),
            Ok(Admission::Confirmed { .. })
        ));
        drop(store);
        let medium = harness.0.every_byte();
        for clear in [
            &b"https://id.example"[..],
            b"alice-subject-0001",
            b"webauthn",
            b"key-of-the-phone",
            SECRET,
        ] {
            assert!(
                !medium.windows(clear.len()).any(|window| window == clear),
                "{} is in the clear on the medium",
                String::from_utf8_lossy(clear)
            );
        }
        let store = harness.sealed();
        assert_eq!(
            person_of(&store, "phone/a1"),
            Some(delegation("alice-subject-0001"))
        );
        assert_eq!(
            store.address_secret().expect("reading the secret"),
            Some(SECRET.to_vec())
        );
        let alice = PersonKey {
            issuer: "https://id.example",
            subject: "alice-subject-0001",
        };
        assert_eq!(
            store
                .renew_delegation("phone/a1", phone, alice, 90_000, 200)
                .expect("renewing"),
            Renewal::Renewed { until_ms: 90_000 },
            "a renewal finds the person by their entry"
        );
        assert_eq!(
            store
                .end_revoked(Revocation::Person(alice))
                .expect("revoking"),
            vec![RevokedMember {
                member: store.member_entry("phone/a1"),
                incarnation: phone,
            }],
            "and so does a revocation, which names the member by its entry"
        );
        assert_eq!(
            store.end_expired(0, 1).expect("sweeping"),
            vec![Ended {
                member: store.member_entry("phone/a1"),
                incarnation: phone,
                undelivered: Vec::new(),
            }],
            "as the sweep that removes it does"
        );
    }

    #[test]
    fn a_person_moved_to_another_member_does_not_open() {
        let harness = on_sqlite("members-moved");
        let store = harness.sealed();
        joined(&store, "phone/a1", "alice");
        let other = joined(&store, "phone/b2", "bob");
        let inner: &SqliteStore = store.inner();
        let (phone_entry, other_entry) = (store.digest_of("phone/a1"), store.digest_of("phone/b2"));
        let of_phone = person_of(inner, &phone_entry).expect("a person in the wrapped row");
        let of_other = person_of(inner, &other_entry).expect("a person in the wrapped row");
        assert!(inner
            .reseal_delegation(&other_entry, other, &of_other.sealed, &of_phone.sealed)
            .expect("the record copied over another member's"));
        assert!(
            store.membership("phone/b2").is_err(),
            "a person moved to another member is refused"
        );
        assert!(
            store.membership("phone/a1").is_ok(),
            "the member it came from still opens"
        );
    }

    #[test]
    fn a_reseal_pass_moves_every_person_to_the_active_key() {
        let harness = on_sqlite("members-reseal");
        let first = harness.sealed();
        first.keep_address_secret(b"secret").expect("a secret");
        joined(&first, "phone/a1", "alice");
        joined(&first, "phone/b2", "bob");
        drop(first);
        let rotated = Sealed::new(
            SqliteStore::open(harness.0.database()).expect("the store"),
            keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)]),
        );
        let resealed = rotated.reseal_members().expect("a pass");
        assert_eq!(
            (resealed.resealed, resealed.left, resealed.refused),
            (3, 0, 0),
            "the two people and the secret for their addresses"
        );
        let secret = rotated
            .inner()
            .address_secret()
            .expect("reading")
            .expect("a secret");
        assert_eq!(record_key_id(&secret).expect("a record"), ID_2);
        assert_eq!(
            rotated.address_secret().expect("reading the secret"),
            Some(b"secret".to_vec())
        );
        for (member, subject) in [("phone/a1", "alice"), ("phone/b2", "bob")] {
            let held = person_of(rotated.inner(), &rotated.digest_of(member))
                .expect("a person in the wrapped row");
            assert_eq!(record_key_id(&held.sealed).expect("a record"), ID_2);
            assert_eq!(person_of(&rotated, member), Some(delegation(subject)));
        }
        assert_eq!(
            rotated.reseal_members().expect("a second pass").resealed,
            0,
            "nothing is left under the retired key"
        );
    }
}

/// ADR 0114, D8: an entry is sealed for its stream and its position, its valid time inside; the
/// file holds nothing a session or another system said in the clear, the version of an observed
/// change among it (ADR 0243, D3); and a re-seal pass moves every entry to the active key and
/// changes no answer.
mod journal_sealed {
    use sce_rust_crypto::sealed::{record_key_id, Resealed, Sealed};
    use sce_rust_session_store::{
        Actor, AsOf, AsOfCursor, Fact, FactData, Journal, JournalEntry, JournalStore, MemoryStore,
        Read, SessionStore, Stream, StreamName, Write, LATEST_MOMENT,
    };

    use super::{first_keys, keys_of, on_sqlite, ID_1, ID_2, KEY_1, KEY_2};

    fn fact(data: &[u8], valid_ms: Option<i64>) -> Fact<'_> {
        Fact {
            schema: "account.opened",
            revision: 4,
            data: FactData::Bytes(data),
            valid_ms,
            actor: None,
            read: &[],
            blobs: &[],
        }
    }

    /// A first write of the session `key` that appends `facts`.
    fn written(store: &impl SessionStore, key: &str, facts: &[Fact<'_>]) {
        let lease = store.acquire(key, "a", LATEST_MOMENT, 0).expect("a lease");
        store
            .write(
                key,
                &Write {
                    journal: Some(Journal {
                        machine: "ledger-of-alice",
                        facts,
                    }),
                    now_ms: 1_000,
                    ..Write::put(b"state", None, 0, lease.fence)
                },
            )
            .expect("a write that appends");
    }

    fn all(store: &impl JournalStore) -> Vec<JournalEntry> {
        store.after(0, 100).expect("the journal").entries
    }

    #[test]
    fn a_file_read_without_the_key_holds_none_of_the_facts() {
        let harness = on_sqlite("journal-medium");
        let store = harness.sealed();
        written(
            &store,
            "account-of-alice",
            &[fact(b"the balance of alice", Some(-5))],
        );
        store
            .observe(
                "bank-of-alice",
                "transfer-of-alice",
                b"version-of-the-transfer",
                &fact(b"the bank said", None),
                2_000,
            )
            .expect("an observation");
        let kept = store.inner().after(0, 10).expect("the wrapped journal");
        // ADR 0243, D3: the version is kept by its keyed digest, and the entry of a session by none.
        assert_eq!(
            kept.entries
                .iter()
                .map(|entry| entry.version.len())
                .collect::<Vec<_>>(),
            [0, 32],
            "the version of an observed change is kept as its digest"
        );
        assert_eq!(kept.entries.len(), 2);
        assert_eq!(
            kept.entries[0].stream,
            StreamName::Session {
                machine: store.digest_of("ledger-of-alice"),
                key: store.digest_of("account-of-alice"),
            },
            "a stream is kept under its entries"
        );
        assert_eq!(
            kept.entries[1].origin,
            Some(store.digest_of("transfer-of-alice"))
        );
        for entry in &kept.entries {
            assert_eq!(
                (entry.schema.as_str(), entry.revision, entry.valid_ms),
                ("", 0, None),
                "a schema, a revision and a valid time are inside the record"
            );
        }
        assert_eq!(
            (kept.entries[0].position, kept.entries[0].recorded_ms),
            (1, 1_000),
            "the position and the recorded moment are the wrapped store's"
        );
        drop(store);
        let medium = harness.0.every_byte();
        for clear in [
            &b"ledger-of-alice"[..],
            b"account-of-alice",
            b"the balance of alice",
            b"account.opened",
            b"bank-of-alice",
            b"transfer-of-alice",
            b"version-of-the-transfer",
            b"the bank said",
        ] {
            assert!(
                !medium.windows(clear.len()).any(|window| window == clear),
                "{} is in the clear on the medium",
                String::from_utf8_lossy(clear)
            );
        }
        let entries = all(&harness.sealed());
        assert_eq!(entries[0].data, b"the balance of alice".to_vec());
        assert_eq!(
            (entries[0].schema.as_str(), entries[0].revision),
            ("account.opened", 4)
        );
        assert_eq!(entries[0].valid_ms, Some(-5));
        assert_eq!(entries[1].origin.as_deref(), Some("transfer-of-alice"));
        assert_eq!(entries[1].version, b"version-of-the-transfer".to_vec());
        assert!(entries[0].version.is_empty());
    }

    /// ADR 0116, D7: who a fact was said for is sealed inside its record, with a valid time or
    /// without one: the wrapped store is given no one, the file holds neither the instance nor the
    /// person in the clear, and the sealing store answers them. Red if the payload leaves the actor
    /// out, or the wrapped store is given it.
    #[test]
    fn who_a_fact_was_said_for_is_inside_its_record() {
        let harness = on_sqlite("journal-actor");
        let store = harness.sealed();
        let alice = Actor {
            instance: "device-of-alice",
            issuer: "https://issuer-of-alice.example",
            subject: "subject-of-alice",
            proved_ms: 1_700_000_000_000,
            method: "method-of-alice",
        };
        written(
            &store,
            "k",
            &[
                Fact {
                    actor: Some(alice),
                    ..fact(b"undated", None)
                },
                Fact {
                    actor: Some(alice),
                    ..fact(b"dated", Some(-5))
                },
            ],
        );
        let kept = store.inner().after(0, 10).expect("the wrapped journal");
        assert!(
            kept.entries.iter().all(|entry| entry.actor.is_none()),
            "the wrapped store was given who a fact was said for"
        );
        drop(store);
        let medium = harness.0.every_byte();
        for clear in [
            &b"device-of-alice"[..],
            b"issuer-of-alice",
            b"subject-of-alice",
            b"method-of-alice",
        ] {
            assert!(
                !medium.windows(clear.len()).any(|window| window == clear),
                "{} is in the clear on the medium",
                String::from_utf8_lossy(clear)
            );
        }
        let entries = all(&harness.sealed());
        assert_eq!(
            entries
                .iter()
                .map(|entry| (entry.valid_ms, entry.actor.clone()))
                .collect::<Vec<_>>(),
            [
                (None, Some(alice.to_name())),
                (Some(-5), Some(alice.to_name()))
            ]
        );
    }

    /// ADR 0116, D5: what a fact was decided having read is sealed inside its record, with a valid
    /// time and who it was said for or without either: the wrapped store is given no read, the
    /// file holds the name of no journal a fact read in the clear, and the sealing store answers
    /// them. Red if the payload leaves the read out, or the wrapped store is given it.
    #[test]
    fn what_a_fact_was_decided_having_read_is_inside_its_record() {
        let harness = on_sqlite("journal-read");
        let store = harness.sealed();
        let read = [Read {
            journal: "journal-of-the-directory".to_string(),
            through: 41,
        }];
        let alice = Actor {
            instance: "a1",
            issuer: "https://id.example",
            subject: "alice",
            proved_ms: 1_700_000_000_000,
            method: "pwd",
        };
        written(
            &store,
            "k",
            &[
                Fact {
                    read: &read,
                    ..fact(b"undated", None)
                },
                Fact {
                    read: &read,
                    actor: Some(alice),
                    ..fact(b"dated", Some(-5))
                },
            ],
        );
        let kept = store.inner().after(0, 10).expect("the wrapped journal");
        assert!(
            kept.entries.iter().all(|entry| entry.read.is_empty()),
            "the wrapped store was given what a fact was decided having read"
        );
        drop(store);
        let medium = harness.0.every_byte();
        let clear = b"journal-of-the-directory";
        assert!(
            !medium.windows(clear.len()).any(|window| window == clear),
            "a journal a fact read is in the clear on the medium"
        );
        let entries = all(&harness.sealed());
        assert_eq!(
            entries
                .iter()
                .map(|entry| (entry.valid_ms, entry.actor.clone(), entry.read.clone()))
                .collect::<Vec<_>>(),
            [
                (None, None, read.to_vec()),
                (Some(-5), Some(alice.to_name()), read.to_vec())
            ]
        );
    }

    #[test]
    fn an_entry_moved_to_another_position_or_stream_does_not_open() {
        let store = Sealed::new(MemoryStore::new(), first_keys());
        written(&store, "k", &[fact(b"one", None), fact(b"two", None)]);
        let kept = store.inner().after(0, 10).expect("the wrapped journal");
        let (one, two) = (&kept.entries[0], &kept.entries[1]);
        assert!(store
            .inner()
            .reseal_journaled(two.position, &two.data, &one.data)
            .expect("the record copied over another position of its stream"));
        assert!(
            store.after(one.position, 1).is_err(),
            "a record moved to another position is refused"
        );
        assert!(
            store.after(0, 1).is_ok(),
            "the entry it came from still opens"
        );

        // The same position of another store's other stream.
        let other = Sealed::new(MemoryStore::new(), first_keys());
        written(&other, "o", &[fact(b"one", None)]);
        let held = all(other.inner()).remove(0);
        assert_eq!(held.position, one.position);
        assert!(other
            .inner()
            .reseal_journaled(held.position, &held.data, &one.data)
            .expect("the record copied to another stream at its position"));
        assert!(
            other.after(0, 1).is_err(),
            "a record moved to another stream is refused"
        );
    }

    #[test]
    fn a_reseal_pass_moves_every_entry_to_the_active_key_and_changes_no_answer() {
        let harness = on_sqlite("journal-reseal");
        let first = harness.sealed();
        written(
            &first,
            "k",
            &[fact(b"late", None), fact(b"early", Some(-7))],
        );
        first
            .observe("bank", "tx-1", b"", &fact(b"observed", None), 2_000)
            .expect("an observation");
        let before = all(&first);
        let asked = AsOf {
            position: 3,
            valid_ms: i64::MAX,
        };
        let stream = Stream::Session {
            machine: "ledger-of-alice",
            key: "k",
        };
        let answer = |store: &Sealed<sce_rust_session_store::SqliteStore>| {
            store
                .as_of(stream, &asked, AsOfCursor::START, 10)
                .expect("an answer")
                .entries
                .into_iter()
                .map(|entry| entry.data)
                .collect::<Vec<_>>()
        };
        let given = answer(&first);
        assert_eq!(given, vec![b"early".to_vec(), b"late".to_vec()]);
        let stale = first
            .inner()
            .after(0, 1)
            .expect("the wrapped journal")
            .entries
            .remove(0);

        first.set_keys(keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)]));
        assert_eq!(
            first.reseal_journal().expect("a pass"),
            Resealed {
                resealed: 3,
                left: 0,
                refused: 0,
            }
        );
        for kept in all(first.inner()) {
            assert_eq!(record_key_id(&kept.data).expect("a record"), ID_2);
        }
        assert!(
            !first
                .inner()
                .reseal_journaled(stale.position, &stale.data, &stale.data)
                .expect("a replacement from the bytes before the pass"),
            "a change made in between is not overwritten"
        );
        assert_eq!(
            first.reseal_journal().expect("a second pass"),
            Resealed::default()
        );
        first.set_keys(keys_of(ID_2, &[(ID_2, KEY_2)]));
        assert_eq!(all(&first), before, "the new key alone opens every entry");
        assert_eq!(answer(&first), given, "a pass changes no answer");
    }
}

/// ADR 0182 under ADR 0109, D8: a queued envelope is sealed for its queue and its position, its
/// keys kept as their entries, and a re-seal pass moves every row to the active key.
mod queue_sealed {
    use sce_rust_crypto::sealed::{record_key_id, Resealed, Sealed};
    use sce_rust_session_store::{
        Enqueue, FactData, Queue, QueueEntry, QueueStore, SessionStore, SqliteStore, Write,
        LATEST_MOMENT,
    };

    use super::{keys_of, on_sqlite, ID_1, ID_2, KEY_1, KEY_2};

    const TO_VIEW: Queue<'static> = Queue {
        sender: "rooms",
        receiver: "view",
    };

    /// A first write of the session `key` that queues `envelopes` to the sessions of `view`
    /// their receiving keys name.
    fn sent(store: &impl SessionStore, key: &str, envelopes: &[(&str, &[u8])]) {
        let lease = store.acquire(key, "a", LATEST_MOMENT, 0).expect("a lease");
        let queue: Vec<Enqueue<'_>> = envelopes
            .iter()
            .map(|(receiving, envelope)| Enqueue {
                receiver: "view",
                key: receiving,
                envelope: FactData::Bytes(envelope),
                blobs: &[],
            })
            .collect();
        store
            .write(
                key,
                &Write {
                    queue: &queue,
                    now_ms: 1_000,
                    ..Write::put(b"state", None, 0, lease.fence)
                },
            )
            .expect("a write that queues");
    }

    fn all(store: &impl QueueStore) -> Vec<QueueEntry> {
        store.queued(TO_VIEW, 0, 100).expect("the queue").entries
    }

    fn rooms(harness: &super::SealedOnSqlite) -> Sealed<SqliteStore> {
        Sealed::new(
            SqliteStore::open(harness.0.database())
                .expect("opening the store")
                .of_machine("rooms"),
            super::first_keys(),
        )
    }

    /// The file holds neither a session's key nor an envelope in the clear: the wrapped store keeps
    /// the keys' entries and a record, and the sealing store answers them. Red if the wrapped store
    /// is given the write's queue as it was written.
    #[test]
    fn a_file_read_without_the_key_holds_none_of_the_envelopes() {
        let harness = on_sqlite("queue-medium");
        let store = rooms(&harness);
        sent(
            &store,
            "room-of-alice",
            &[("view-of-alice", &b"the message of alice"[..])],
        );
        let kept = all(store.inner());
        assert_eq!(kept.len(), 1);
        assert_eq!(
            (kept[0].sender.clone(), kept[0].key.clone()),
            (
                store.digest_of("room-of-alice"),
                store.digest_of("view-of-alice")
            ),
            "the keys are kept as their entries"
        );
        assert_eq!(record_key_id(&kept[0].envelope).expect("a record"), ID_1);
        drop(store);
        let medium = harness.0.every_byte();
        for clear in [
            &b"room-of-alice"[..],
            b"view-of-alice",
            b"the message of alice",
        ] {
            assert!(
                !medium.windows(clear.len()).any(|window| window == clear),
                "{} is in the clear on the medium",
                String::from_utf8_lossy(clear)
            );
        }
        let entries = all(&rooms(&harness));
        assert_eq!(
            (
                entries[0].sender.as_str(),
                entries[0].key.as_str(),
                entries[0].envelope.as_slice()
            ),
            (
                "room-of-alice",
                "view-of-alice",
                b"the message of alice".as_slice()
            )
        );
    }

    /// A record moved, in the wrapped store, to another position of its queue does not open there.
    /// Red if the seal binds the queue alone.
    #[test]
    fn an_envelope_moved_to_another_position_does_not_open() {
        let harness = on_sqlite("queue-moved");
        let store = rooms(&harness);
        sent(&store, "k", &[("r", &b"first"[..]), ("r", &b"second"[..])]);
        let kept = all(store.inner());
        assert!(
            store
                .inner()
                .reseal_queued(
                    TO_VIEW,
                    kept[1].position,
                    &kept[1].envelope,
                    &kept[0].envelope
                )
                .expect("a replacement in the wrapped store"),
            "the wrapped store replaced the second row's record"
        );
        assert!(
            store.queued(TO_VIEW, 0, 100).is_err(),
            "a record moved to another position opened"
        );
    }

    #[test]
    fn a_reseal_pass_moves_every_row_to_the_active_key() {
        let harness = on_sqlite("queue-reseal");
        let first = rooms(&harness);
        sent(&first, "k", &[("r1", &b"one"[..]), ("r2", &b"two"[..])]);
        let before = all(&first);
        let stale = all(first.inner()).remove(0);

        first.set_keys(keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)]));
        assert_eq!(
            first.reseal_queues().expect("a pass"),
            Resealed {
                resealed: 2,
                left: 0,
                refused: 0,
            }
        );
        for kept in all(first.inner()) {
            assert_eq!(record_key_id(&kept.envelope).expect("a record"), ID_2);
        }
        assert!(
            !first
                .inner()
                .reseal_queued(TO_VIEW, stale.position, &stale.envelope, &stale.envelope)
                .expect("a replacement from the bytes before the pass"),
            "a change made in between is not overwritten"
        );
        assert_eq!(
            first.reseal_queues().expect("a second pass"),
            Resealed::default()
        );
        first.set_keys(keys_of(ID_2, &[(ID_2, KEY_2)]));
        assert_eq!(all(&first), before, "the new key alone opens every row");
    }
}

/// ADR 0109, D14 under D8: a sealed audit log is verified through the sealing store as it is
/// without one, and its file holds neither an entry nor a stream's name in the clear.
mod audit_sealed {
    use sce_rust_crypto::audit::{verify, Verdict, Writer};
    use sce_rust_crypto::keyring::{Keyring, AUDIT_SIGNING_KEY_ID};
    use sce_rust_crypto::random::ScriptedRandom;
    use sce_rust_session_store::AuditStore;

    use super::on_sqlite;

    #[test]
    fn a_sealed_stream_is_verified_and_holds_nothing_in_the_clear() {
        let harness = on_sqlite("audit-medium");
        let store = harness.sealed();
        let keyring = Keyring::in_memory();
        let mut random = ScriptedRandom::new();
        for (n, entry) in ["{\"who\":\"alice\"}", "{\"who\":\"bob\"}"]
            .iter()
            .enumerate()
        {
            let mut writer = Writer {
                store: &store,
                keyring: &keyring,
                random: &mut random,
                now_ms: 1_000 + n as u64,
            };
            writer
                .append("sign-ins-of-a-tenant", entry.as_bytes(), 2, None)
                .expect("an append");
        }
        let public_key = keyring
            .public_key(AUDIT_SIGNING_KEY_ID)
            .expect("the audit key");
        assert_eq!(
            verify(&store, "sign-ins-of-a-tenant", &public_key).expect("a reading"),
            Verdict::Verified {
                from: 1,
                through: 2,
                checkpoints: 1
            }
        );
        assert_eq!(
            store
                .audit_rows("sign-ins-of-a-tenant", 0, 10)
                .expect("the rows")[1]
                .entry,
            b"{\"who\":\"bob\"}".to_vec(),
            "an entry opens to what was appended"
        );
        drop(store);
        let medium = harness.0.every_byte();
        for clear in [&b"alice"[..], b"bob", b"sign-ins-of-a-tenant"] {
            assert!(
                !medium.windows(clear.len()).any(|window| window == clear),
                "{} is in the clear on the medium",
                String::from_utf8_lossy(clear)
            );
        }
    }
}

/// ADR 0109, D13 under D8: the file of a sealed store holds none of the keys and values a host
/// wrote, nor the session an identity names; a value moved to another key does not open; and a
/// re-seal pass moves every value to the active key, its version kept.
mod values_sealed {
    use sce_rust_crypto::sealed::{record_key_id, Sealed};
    use sce_rust_session_store::{Identity, KvStore, PutIf, SqliteStore};

    use super::{keys_of, on_sqlite, ID_1, ID_2, KEY_1, KEY_2};

    #[test]
    fn a_file_read_without_the_key_holds_none_of_the_values() {
        let harness = on_sqlite("kv-medium");
        let store = harness.sealed();
        let start = Identity {
            session: "session-of-alice",
            incarnation: None,
            invoke: "claim",
            start: 1,
        };
        store
            .put("alice@example.org", b"the value of alice", None)
            .expect("a value");
        assert_eq!(
            store
                .put_if("ticket", b"seat 14", Some(0), None, Some(&start))
                .expect("a put-if under an identity"),
            PutIf::Written { version: 2 }
        );
        drop(store);
        let medium = harness.0.every_byte();
        for clear in [
            &b"alice@example.org"[..],
            b"the value of alice",
            b"seat 14",
            b"session-of-alice",
        ] {
            assert!(
                !medium.windows(clear.len()).any(|window| window == clear),
                "{} is in the clear on the medium",
                String::from_utf8_lossy(clear)
            );
        }
        let store = harness.sealed();
        assert_eq!(
            store
                .get("alice@example.org")
                .expect("read back")
                .map(|entry| entry.value),
            Some(b"the value of alice".to_vec())
        );
        assert_eq!(
            store.first_result(&start).expect("its first result"),
            Some(PutIf::Written { version: 2 })
        );
        assert_eq!(
            store.next_key("", "").expect("a walk"),
            Some("alice@example.org".to_string()),
            "the walk is by the keys, not by their entries"
        );
    }

    #[test]
    fn a_value_moved_to_another_key_does_not_open() {
        let harness = on_sqlite("kv-moved");
        let store = harness.sealed();
        store.put("a", b"of a", None).expect("a value");
        store.put("b", b"of b", None).expect("another");
        let inner: &SqliteStore = store.inner();
        let of_a = inner
            .get(&store.digest_of("a"))
            .expect("the wrapped row")
            .expect("held");
        assert!(inner
            .reseal(
                &store.digest_of("b"),
                &inner
                    .get(&store.digest_of("b"))
                    .expect("the wrapped row")
                    .expect("held")
                    .value,
                &of_a.value
            )
            .expect("the record copied over another row"));
        assert!(
            store.get("b").is_err(),
            "a record moved to another key is refused"
        );
        assert!(store.get("a").is_ok(), "the row it came from still opens");
    }

    #[test]
    fn a_reseal_pass_moves_every_value_to_the_active_key() {
        let harness = on_sqlite("kv-reseal");
        let first = harness.sealed();
        first.put("a", b"1", None).expect("a value");
        first.put("b", b"2", None).expect("another");
        drop(first);
        let rotated = Sealed::new(
            SqliteStore::open(harness.0.database()).expect("the store"),
            keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)]),
        );
        let resealed = rotated.reseal_values().expect("a pass");
        assert_eq!(
            (resealed.resealed, resealed.left, resealed.refused),
            (2, 0, 0)
        );
        for key in ["a", "b"] {
            let row = rotated
                .inner()
                .get(&rotated.digest_of(key))
                .expect("the wrapped row")
                .expect("held");
            assert_eq!(record_key_id(&row.value).expect("a record"), ID_2);
        }
        assert_eq!(
            rotated
                .get("a")
                .expect("read back")
                .map(|entry| entry.version),
            Some(1),
            "a pass keeps the version"
        );
        assert_eq!(
            rotated.reseal_values().expect("a second pass").resealed,
            0,
            "nothing is left under the retired key"
        );
    }
}

/// A session written under a lease the writer gives back: its version.
fn saved(store: &impl SessionStore, key: &str, state: &[u8]) -> u64 {
    let lease = store
        .acquire(key, "writer", LATEST_MOMENT, 0)
        .expect("a lease");
    let version = store
        .put(key, state, Some(5_000), 0, lease.fence)
        .expect("a session written");
    store
        .release(key, lease.fence)
        .expect("the lease given back");
    version
}

/// A token of `digest` for `name`.
fn token(digest: [u8; 32], name: &str) -> TokenRow {
    TokenRow {
        digest,
        name: name.to_string(),
        issued_ms: 1_000,
        expires_ms: 61_000,
        revoked: false,
        sealed: Vec::new(),
    }
}

/// A key of `id`, labelled `label`, wrapped as `wrapped`.
fn key_row(id: &str, label: &str, wrapped: &[u8]) -> KeyRow {
    KeyRow {
        id: id.to_string(),
        key_use: KeyUse::Seal,
        algorithm: "ChaCha20-Poly1305".to_string(),
        wrapped: wrapped.to_vec(),
        label: label.to_string(),
        created_ms: 1_000,
        state: KeyState::Active,
    }
}

/// ADR 0109, D8: a row's record moved to another key's row, a record changed by a byte, and a
/// record read under another key of its id, or under keys that lack its id, are each refused; a
/// pin, a token and a key moved to another row are refused as a session is.
#[test]
fn a_row_moved_to_another_key_changed_or_read_under_another_key_is_refused() {
    let inner = MemoryStore::new();
    let sealed = Sealed::new(inner.clone(), first_keys());
    saved(&sealed, "alice", b"the state of alice");
    saved(&sealed, "bob", b"the state of bob");
    let (alice, bob) = (sealed.digest_of("alice"), sealed.digest_of("bob"));
    let record_of = |entry: &str| inner.get(entry).expect("read").expect("held");

    let lease = inner
        .acquire(&bob, "medium", LATEST_MOMENT, 0)
        .expect("a lease");
    let moved = record_of(&alice).state;
    inner
        .put(&bob, &moved, None, record_of(&bob).version, lease.fence)
        .expect("alice's record written as bob's row");
    let refused = sealed
        .get("bob")
        .expect_err("a record moved to another key");
    assert!(refused.to_string().contains("does not open"), "{refused}");
    assert!(sealed.key_of(&bob).is_err(), "nor is its key read from it");

    let mut changed = record_of(&alice).state;
    let last = changed.len() - 1;
    changed[last] ^= 0x01;
    let lease = inner
        .acquire(&alice, "medium", LATEST_MOMENT, 0)
        .expect("a lease");
    let version = record_of(&alice).version;
    inner
        .put(&alice, &changed, None, version, lease.fence)
        .expect("a byte of alice's record changed");
    assert!(sealed.get("alice").is_err(), "a changed byte");

    saved(&sealed, "carol", b"the state of carol");
    let other_key = Sealed::new(inner.clone(), keys_of(ID_1, &[(ID_1, KEY_2)]));
    assert!(other_key.get("carol").is_err(), "another key of its id");
    let lacking = Sealed::new(inner.clone(), keys_of(ID_2, &[(ID_2, KEY_2)]));
    let unknown = lacking.get("carol").expect_err("keys that lack its id");
    assert!(
        unknown.to_string().contains(ID_1),
        "the key it names is told: {unknown}"
    );
    assert_eq!(
        sealed
            .get("carol")
            .expect("carol")
            .map(|stored| stored.state),
        Some(b"the state of carol".to_vec()),
        "the right key opens it"
    );

    let pins = MemoryCredentials::new();
    let sealed_pins = Sealed::new(pins.clone(), first_keys());
    sealed_pins.pin("phone", &[0xA1; 32]).expect("phone's pin");
    let phone_pin = pins
        .pinned(&sealed_pins.digest_of("phone"))
        .expect("read")
        .expect("held");
    pins.pin(&sealed_pins.digest_of("tablet"), &phone_pin)
        .expect("phone's pin written as tablet's");
    assert!(
        sealed_pins.pinned("tablet").is_err(),
        "a pin moved to another name"
    );
    sealed_pins
        .issue(&token([0x11; 32], "phone"))
        .expect("phone's token");
    let held = pins.tokens().expect("the tokens").remove(0);
    pins.issue(&TokenRow {
        digest: keyed_digest(&INDEX, &[0x22; 32]),
        ..held
    })
    .expect("phone's token row written as another token's");
    assert!(
        sealed_pins.token(&[0x22; 32]).is_err(),
        "a token moved to another digest"
    );

    let keys = MemoryKeys::new();
    let sealed_keys = Sealed::new(keys.clone(), first_keys());
    sealed_keys
        .insert(&key_row("generated:a", "of a", b"material of a"), None)
        .expect("a key");
    let row = keys
        .key(&sealed_keys.digest_of("generated:a"))
        .expect("read")
        .expect("held");
    keys.insert(
        &KeyRow {
            id: sealed_keys.digest_of("generated:b"),
            ..row
        },
        None,
    )
    .expect("a's row written as b's");
    assert!(
        sealed_keys.key("generated:b").is_err(),
        "a key moved to another id"
    );
}

/// ADR 0114, D2: a session's record is bound to its machine as well as to its key: one moved, in the
/// wrapped store, to the session of an equal key of another machine does not open there. Red if the
/// seal binds the entry of the key alone.
#[test]
fn a_record_moved_to_another_machines_session_does_not_open() {
    let inner = MemoryStore::new();
    let rooms = Sealed::new(inner.of_machine("rooms"), first_keys());
    let view = Sealed::new(inner.of_machine("view"), first_keys());
    saved(&rooms, "k", b"the state of the room");
    saved(&view, "k", b"the state of the view");
    let entry = rooms.digest_of("k");
    assert_eq!(
        entry,
        view.digest_of("k"),
        "one key's entry under one index key"
    );
    let (rooms_inner, view_inner) = (inner.of_machine("rooms"), inner.of_machine("view"));
    let moved = rooms_inner.get(&entry).expect("read").expect("held").state;
    let held = view_inner.get(&entry).expect("read").expect("held");
    let lease = view_inner
        .acquire(&entry, "medium", LATEST_MOMENT, 0)
        .expect("a lease");
    view_inner
        .put(&entry, &moved, None, held.version, lease.fence)
        .expect("the room's record written as the view's");
    assert!(
        view.get("k").is_err(),
        "a record moved to another machine's session"
    );
    assert_eq!(
        rooms.get("k").expect("the room").map(|stored| stored.state),
        Some(b"the state of the room".to_vec()),
        "the record opens where it was sealed"
    );
}

/// ADR 0109, D8: a file the sealing store wrote, read without its keys, holds none of the values
/// saved in it, no session's key, no name a credential proves, no key's id, label or material;
/// what it holds is entries and records.
#[test]
fn a_file_read_without_the_key_holds_none_of_the_saved_values() {
    let scratch = Scratch::new("at-rest");
    let secrets: [&[u8]; 9] = [
        b"alice@example.org",
        b"the balance of alice is 1234",
        b"the pin of alice's phone 0123456",
        b"phone-of-alice",
        b"a token digest of alice 01234567",
        b"generated:alice",
        b"the key alice generated",
        b"the wrapped material of alice",
        b"the naming key of the store",
    ];
    let entry = {
        let store = Sealed::new(
            SqliteStore::open(scratch.database()).expect("making the store"),
            first_keys(),
        );
        let lease = store
            .acquire("alice@example.org", "server", LATEST_MOMENT, 0)
            .expect("a lease");
        store
            .put(
                "alice@example.org",
                b"the balance of alice is 1234",
                Some(9_000),
                0,
                lease.fence,
            )
            .expect("alice's session");
        store
            .pin("phone-of-alice", b"the pin of alice's phone 0123456")
            .expect("a pin");
        store
            .issue(&token(
                *b"a token digest of alice 01234567",
                "alice@example.org",
            ))
            .expect("a token");
        store
            .insert(
                &key_row(
                    "generated:alice",
                    "the key alice generated",
                    b"the wrapped material of alice",
                ),
                Some("alice@example.org/generate/1"),
            )
            .expect("a key");
        store
            .keep_naming_key(b"the naming key of the store")
            .expect("a naming key");
        assert_eq!(
            store
                .get("alice@example.org")
                .expect("read back")
                .map(|stored| stored.state),
            Some(b"the balance of alice is 1234".to_vec()),
            "the store reads back what it sealed"
        );
        store.digest_of("alice@example.org")
    };
    let bytes = scratch.every_byte();
    let holds = |needle: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
    assert!(
        holds(entry.as_bytes()),
        "the file holds the session's entry: the read reached the rows"
    );
    assert!(holds(RECORD_MAGIC), "the file holds records");
    for secret in secrets {
        assert!(
            !holds(secret),
            "the file holds {:?} in the clear",
            String::from_utf8_lossy(secret)
        );
    }
}

/// ADR 0109, D10 under D8: an envelope a session's write appends to an outbox is a record sealed
/// for its client's entry, with the client's name and the sending session's key inside it; moved
/// to another client's outbox it does not open, and the file holds neither the envelope, nor the
/// client's name, nor the session's key, in the clear. An expiry's note is opened back to the
/// client's name and the envelope.
#[test]
fn an_outbox_envelope_is_sealed_for_its_client_and_nothing_of_it_is_in_the_clear() {
    let scratch = Scratch::new("sealed-outbox");
    let envelope: &[u8] = b"an envelope only bob's phone may read";
    let incarnation = "00112233445566778899aabbccddeeff";
    {
        let store = Sealed::new(
            SqliteStore::open(scratch.database()).expect("making the store"),
            first_keys(),
        );
        let lease = store
            .acquire("session-of-bob", "server", LATEST_MOMENT, 0)
            .expect("a lease");
        let written = store
            .write(
                "session-of-bob",
                &Write {
                    outbox: &[Append {
                        client: "phone-of-bob",
                        incarnation,
                        sender: Some("session-of-bob"),
                        under: None,
                        addressed: Addressee::Incarnation,
                        envelope,
                        blobs: &[],
                    }],
                    now_ms: 1_000,
                    ..Write::put(b"the state of bob's session", None, 0, lease.fence)
                },
            )
            .expect("a write that appends");
        let kept = written.appended[0]
            .as_ref()
            .expect("an append that was kept");
        assert_eq!(kept.client, "phone-of-bob");
        let outbox = store
            .outbox("phone-of-bob")
            .expect("the outbox")
            .expect("an outbox held");
        assert_eq!(outbox.entries[0].envelope, envelope.to_vec());
        assert_eq!(
            outbox.entries[0].sender.as_deref(),
            Some("session-of-bob"),
            "the sender is read back by its key"
        );

        let held = store
            .inner()
            .outbox(&store.digest_of("phone-of-bob"))
            .expect("the wrapped store's outbox")
            .expect("held under the client's entry");
        assert_ne!(held.entries[0].envelope, envelope.to_vec());
        assert_eq!(
            held.entries[0].sender,
            Some(store.digest_of("session-of-bob")),
            "the sender is kept as its entry"
        );
        store
            .inner()
            .append(
                &[Append {
                    client: &store.digest_of("tablet-of-eve"),
                    incarnation,
                    sender: None,
                    under: None,
                    addressed: Addressee::Incarnation,
                    envelope: &held.entries[0].envelope,
                    blobs: &[],
                }],
                2_000,
            )
            .expect("the record moved to another client's outbox");
        assert!(
            store.outbox("tablet-of-eve").is_err(),
            "a record moved to another client's outbox does not open"
        );

        let expiry = store
            .expire("phone-of-bob", 1_500, 10)
            .expect("an expiry of bob's envelope");
        assert_eq!(expiry.expired[0].client, "phone-of-bob");
        assert_eq!(expiry.expired[0].entry.envelope, envelope.to_vec());
        let notes = store.notes("session-of-bob").expect("the session's notes");
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].client, "phone-of-bob");
        assert_eq!(notes[0].envelope, envelope.to_vec());
    }
    let bytes = scratch.every_byte();
    let holds = |needle: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
    assert!(holds(RECORD_MAGIC), "the file holds records");
    for secret in [
        envelope,
        b"phone-of-bob".as_slice(),
        b"session-of-bob".as_slice(),
    ] {
        assert!(
            !holds(secret),
            "the file holds {:?} in the clear",
            String::from_utf8_lossy(secret)
        );
    }
}

/// ADR 0109, D8: the keys a sealing store seals and indexes under are keys of the key ring kept
/// in its key store, wrapped under the key-encryption key: drawn once, the same at every later
/// read; a rotation makes a new active key and retires the one before, which still opens.
#[test]
fn the_keys_are_kept_in_the_key_ring_and_a_rotation_retires_the_one_before() {
    let ring = Keyring::new(
        Box::new(MemoryKeys::new()),
        Box::new(KeyEncryptionKey::new([7; 32])),
    );
    let mut random = ScriptedRandom::new();
    let first = SealingKeys::from_keyring(&ring, 1_000, &mut random).expect("the first keys");
    assert!(first.active().starts_with(SEALING_PREFIX), "{first:?}");
    assert_eq!(first.ids().count(), 1);
    let again = SealingKeys::from_keyring(&ring, 2_000, &mut random).expect("the keys again");
    assert_eq!(again.active(), first.active(), "a second read draws none");
    let index = ring
        .store()
        .key(INDEX_KEY_ID)
        .expect("read")
        .expect("the index key is kept");
    assert_eq!(index.key_use, KeyUse::Mac);
    assert!(
        !format!("{first:?}").contains("0x"),
        "the keys are never printed"
    );

    let rotated = SealingKeys::rotate(&ring, 3_000, &mut random).expect("a rotation");
    assert_ne!(rotated, first.active());
    let keys = SealingKeys::from_keyring(&ring, 4_000, &mut random).expect("the keys after it");
    assert_eq!(keys.active(), rotated, "the new key seals");
    assert_eq!(keys.ids().count(), 2, "the retired one still opens");
    assert_eq!(
        ring.store()
            .key(first.active())
            .expect("read")
            .map(|row| row.state),
        Some(KeyState::Retired)
    );

    let before = Sealed::new(MemoryStore::new(), first.clone());
    saved(&before, "k", b"sealed before the rotation");
    let after = Sealed::new(before.inner().clone(), keys);
    assert_eq!(
        after.digest_of("k"),
        before.digest_of("k"),
        "a rotation keeps the index key"
    );
    assert_eq!(
        after.get("k").expect("read").map(|stored| stored.state),
        Some(b"sealed before the rotation".to_vec()),
        "a row sealed under the retired key opens"
    );
}

/// ADR 0109, D8: once the active key changes, a re-seal pass writes every row sealed under the
/// key before again under it, each through the store's own write: a session under a lease the
/// pass takes and gives back, from the version it read, and one another process holds is left for
/// a later pass; pins, tokens, keys and the naming key alike. Then a store given the new key alone
/// reads everything.
#[test]
fn a_reseal_pass_moves_every_row_to_the_active_key() {
    let (sessions, credentials, key_rows) = (
        MemoryStore::new(),
        MemoryCredentials::new(),
        MemoryKeys::new(),
    );
    let one = first_keys();
    let s = Sealed::new(sessions.clone(), one.clone());
    let c = Sealed::new(credentials.clone(), one.clone());
    let k = Sealed::new(key_rows.clone(), one);
    saved(&s, "a", b"the state of a");
    saved(&s, "b", b"the state of b");
    c.pin("phone", &[0xA1; 32]).expect("a pin");
    c.issue(&token([0x11; 32], "phone")).expect("a token");
    k.insert(&key_row("generated:a", "of a", b"material of a"), None)
        .expect("a key");
    k.keep_naming_key(b"the naming key").expect("a naming key");

    let both = keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)]);
    s.set_keys(both.clone());
    c.set_keys(both.clone());
    k.set_keys(both);
    let held = s
        .acquire("b", "another process", LATEST_MOMENT, 0)
        .expect("b held elsewhere");
    let sealed_under = |key: &str| {
        let record = sessions
            .get(&s.digest_of(key))
            .expect("read")
            .expect("held")
            .state;
        record_key_id(&record).expect("a record").to_string()
    };
    assert_eq!(
        s.reseal_sessions("resealer", 1_000, 10)
            .expect("a re-seal pass"),
        Resealed {
            resealed: 1,
            left: 1,
            refused: 0,
        },
        "the session another process holds is left"
    );
    assert_eq!(sealed_under("a"), ID_2);
    assert_eq!(sealed_under("b"), ID_1);
    s.acquire("a", "server", 1_000, 20)
        .expect("the pass gave back the lease it took");
    s.release("b", held.fence).expect("b given back");
    assert_eq!(
        s.reseal_sessions("resealer", 1_000, 30)
            .expect("a second pass"),
        Resealed {
            resealed: 1,
            left: 0,
            refused: 0,
        }
    );
    assert_eq!(sealed_under("b"), ID_2);
    assert_eq!(
        s.reseal_sessions("resealer", 1_000, 40)
            .expect("a third pass"),
        Resealed::default(),
        "nothing is left under the key before"
    );
    assert_eq!(
        c.reseal_credentials().expect("the credentials' pass"),
        Resealed {
            resealed: 2,
            left: 0,
            refused: 0,
        },
        "the pin and the token"
    );
    assert_eq!(
        k.reseal_keys().expect("the keys' pass"),
        Resealed {
            resealed: 2,
            left: 0,
            refused: 0,
        },
        "the key and the naming key"
    );

    let only = keys_of(ID_2, &[(ID_2, KEY_2)]);
    let s = Sealed::new(sessions, only.clone());
    let c = Sealed::new(credentials, only.clone());
    let k = Sealed::new(key_rows, only);
    for (key, state) in [("a", &b"the state of a"[..]), ("b", &b"the state of b"[..])] {
        let stored = s.get(key).expect("read").expect("held");
        assert_eq!(stored.state, state);
        assert_eq!(stored.earliest_due, Some(5_000), "its due is kept");
    }
    assert_eq!(
        c.pinned("phone").expect("the pin"),
        Some([0xA1; 32].to_vec())
    );
    assert_eq!(
        c.token(&[0x11; 32]).expect("the token"),
        Some(token([0x11; 32], "phone"))
    );
    assert_eq!(
        k.key("generated:a").expect("the key"),
        Some(key_row("generated:a", "of a", b"material of a"))
    );
    assert_eq!(
        k.naming_key().expect("the naming key"),
        Some(b"the naming key".to_vec())
    );
    assert_eq!(
        c.revoke("phone").expect("revoking phone").count(),
        2,
        "the revocation finds the token and the pin by the name's entry"
    );
}

/// ADR 0109, D8: the outboxes and the audit log are re-sealed as every other row is: each
/// envelope of an outbox and of an expiry's note, each audit row's entry and each checkpoint's
/// signature is written again under the active key, by a replacement from the bytes the pass
/// read, its number, its moment, its sender and its chain kept, so the stream still verifies. A
/// replacement made from the bytes a pass already replaced writes nothing, and a store given the
/// new key alone reads everything.
#[test]
fn a_reseal_pass_moves_every_envelope_and_audit_record_to_the_active_key() {
    use sce_rust_crypto::audit::{verify, Verdict, Writer};
    use sce_rust_crypto::keyring::AUDIT_SIGNING_KEY_ID;
    use sce_rust_session_store::AuditStore;

    let store = MemoryStore::new();
    let s = Sealed::new(store.clone(), first_keys());
    saved(&s, "k", b"the sending session");
    let incarnation = "00112233445566778899aabbccddeeff";
    let append =
        |client: &'static str, sender: Option<&'static str>, envelope: &'static [u8]| Append {
            client,
            incarnation,
            sender,
            under: None,
            addressed: Addressee::Incarnation,
            envelope,
            blobs: &[],
        };
    s.append(
        &[
            append("phone", Some("k"), &b"one"[..]),
            append("phone", Some("k"), &b"two"[..]),
            append("tablet", None, &b"three"[..]),
        ],
        1_000,
    )
    .expect("three appends");
    s.expire("phone", 1_500, 1)
        .expect("an expiry of the first, which writes a note for its sender");
    let keyring = Keyring::in_memory();
    let mut random = ScriptedRandom::new();
    for (n, entry) in [&b"{\"n\":1}"[..], &b"{\"n\":2}"[..]].iter().enumerate() {
        let mut writer = Writer {
            store: &s,
            keyring: &keyring,
            random: &mut random,
            now_ms: 2_000 + n as u64,
        };
        writer
            .append("log", entry, 2, None)
            .expect("an append, the second with its checkpoint");
    }
    let log = s.digest_of("log");
    let rows_before = store.audit_rows(&log, 0, 10).expect("the wrapped rows");
    let stale_envelope = store
        .outbox(&s.digest_of("phone"))
        .expect("read")
        .expect("held")
        .entries[0]
        .envelope
        .clone();

    s.set_keys(keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)]));
    assert_eq!(
        s.reseal_outboxes().expect("the outboxes' pass"),
        Resealed {
            resealed: 3,
            left: 0,
            refused: 0,
        },
        "the entry of each client and the note"
    );
    assert_eq!(
        s.reseal_audit().expect("the audit log's pass"),
        Resealed {
            resealed: 3,
            left: 0,
            refused: 0,
        },
        "the two rows and the checkpoint"
    );

    for client in ["phone", "tablet"] {
        let outbox = store
            .outbox(&s.digest_of(client))
            .expect("read")
            .expect("held");
        for entry in &outbox.entries {
            assert_eq!(record_key_id(&entry.envelope).expect("a record"), ID_2);
        }
    }
    let notes = store.notes(&s.digest_of("k")).expect("the wrapped notes");
    assert_eq!(notes.len(), 1);
    assert_eq!(record_key_id(&notes[0].envelope).expect("a record"), ID_2);
    let rows = store.audit_rows(&log, 0, 10).expect("the wrapped rows");
    for row in &rows {
        assert_eq!(record_key_id(&row.entry).expect("a record"), ID_2);
    }
    assert_eq!(
        rows.iter()
            .map(|row| (row.sequence, row.at_ms, row.chain))
            .collect::<Vec<_>>(),
        rows_before
            .iter()
            .map(|row| (row.sequence, row.at_ms, row.chain))
            .collect::<Vec<_>>(),
        "the sequences, the moments and the chain are kept"
    );
    let checkpoints = store
        .audit_checkpoints(&log)
        .expect("the wrapped checkpoints");
    assert_eq!(checkpoints.len(), 1);
    assert_eq!(
        record_key_id(&checkpoints[0].signature).expect("a record"),
        ID_2
    );

    assert!(
        !store
            .reseal_entry(&s.digest_of("phone"), 2, &stale_envelope, &stale_envelope)
            .expect("a replacement from the bytes before the pass"),
        "a change made in between is not overwritten"
    );
    assert!(
        !store
            .audit_reseal_row(&log, 1, &rows_before[0].entry, &rows_before[0].entry)
            .expect("a replacement from the bytes before the pass"),
        "a change made in between is not overwritten"
    );
    assert_eq!(
        s.reseal_outboxes().expect("a second pass"),
        Resealed::default()
    );
    assert_eq!(
        s.reseal_audit().expect("a second pass"),
        Resealed::default()
    );

    let only = Sealed::new(store, keys_of(ID_2, &[(ID_2, KEY_2)]));
    assert_eq!(
        only.outbox("phone")
            .expect("read")
            .expect("held")
            .entries
            .iter()
            .map(|entry| (
                entry.number,
                entry.at_ms,
                entry.sender.as_deref(),
                entry.envelope.clone()
            ))
            .collect::<Vec<_>>(),
        vec![(2, 1_000, Some("k"), b"two".to_vec())]
    );
    assert_eq!(
        only.outbox("tablet").expect("read").expect("held").entries[0].envelope,
        b"three".to_vec()
    );
    assert_eq!(
        only.notes("k").expect("the notes")[0].envelope,
        b"one".to_vec()
    );
    let public_key = keyring
        .public_key(AUDIT_SIGNING_KEY_ID)
        .expect("the audit key");
    assert_eq!(
        verify(&only, "log", &public_key).expect("a reading"),
        Verdict::Verified {
            from: 1,
            through: 2,
            checkpoints: 1
        },
        "the stream verifies under the new key alone"
    );
}

/// ADR 0248, D4: a batch is decided item by item by the sealing store as by the one it wraps. A
/// write that is refused, here for the change of a changelog never started, is refused alone, in its
/// place, and the ones before and after it are kept; so a session whose write is refused each time
/// does not hold up the ones that share its batch. Red if the batch fails whole, or if an answer is
/// another item's.
#[test]
fn a_write_refused_under_the_sealing_store_leaves_the_others_of_its_batch() {
    use sce_rust_session_store::{
        Batched, Committed, Edit, FailureKind, Markers, Published, ValueWrite,
    };

    let sealed = Sealed::new(MemoryStore::new(), first_keys());
    let values = [ValueWrite {
        of: Published {
            value: "room",
            viewer: "",
        },
        edit: Edit::Change {
            rows: &[],
            removed: &[],
            markers: Markers {
                tombstones: 1,
                retention_ms: 1,
            },
        },
    }];
    let batch = ["first", "refused", "last"].map(|key| {
        let lease = sealed
            .acquire(key, "p", 60_000, 0)
            .expect("a lease on a free key");
        let mut write = Write::put(b"state", None, 0, lease.fence);
        if key == "refused" {
            write.values = &values;
        }
        Batched::Write { key, write }
    });
    let answered: Vec<Result<u64, FailureKind>> = sealed
        .write_many(&batch)
        .expect("a batch that was written")
        .into_iter()
        .map(|decided| match decided {
            Ok(Committed::Written(written)) => Ok(written.version),
            Err(WriteError::Failed(failure)) => Err(failure.kind()),
            other => panic!("a write under a lease that is held gave {other:?}"),
        })
        .collect();
    let version = |key| {
        SessionStore::get(&sealed, key)
            .expect("a read")
            .map(|stored| stored.version)
    };
    assert_eq!(
        answered,
        [
            Ok(version("first").expect("the write before the refused one is kept")),
            Err(FailureKind::Refused),
            Ok(version("last").expect("the write after the refused one is kept")),
        ]
    );
    assert_eq!(version("refused"), None);
}

/// ADR 0249, D7: the kit of the tables a session keeps by their rows, over a store that seals them.
mod tables_in_memory {
    use super::*;

    kit!(
        table_conformance,
        in_memory,
        [
            rows_are_kept_with_the_state_and_read_in_the_order_of_their_places,
            any_history_of_writes_leaves_the_rows_its_machine_holds,
            a_session_changes_its_form_by_one_write,
            a_refused_write_moves_no_row,
            a_write_whose_tables_say_two_things_is_refused,
            one_write_keeps_the_state_and_its_rows_or_neither,
            a_removal_takes_every_row_of_its_session_and_of_no_other,
            a_table_staged_in_pieces_is_the_sessions_once_a_write_names_it,
            a_staging_given_up_is_let_go_of_and_its_next_piece_refused,
            a_load_is_of_one_version,
            rows_are_read_by_their_keys_and_a_page_at_a_time,
        ]
    );

    #[test]
    fn a_session_of_another_machine_has_rows_of_its_own() {
        let store = MemoryStore::new();
        table_conformance::a_session_of_another_machine_has_rows_of_its_own(
            &Sealed::new(store.of_machine("rooms"), first_keys()),
            &Sealed::new(store.of_machine("view"), first_keys()),
        );
    }
}

mod tables_on_sqlite {
    use super::*;

    kit!(
        table_conformance,
        on_sqlite,
        [
            rows_are_kept_with_the_state_and_read_in_the_order_of_their_places,
            any_history_of_writes_leaves_the_rows_its_machine_holds,
            a_session_changes_its_form_by_one_write,
            a_refused_write_moves_no_row,
            a_write_whose_tables_say_two_things_is_refused,
            one_write_keeps_the_state_and_its_rows_or_neither,
            a_removal_takes_every_row_of_its_session_and_of_no_other,
            a_table_staged_in_pieces_is_the_sessions_once_a_write_names_it,
            a_staging_given_up_is_let_go_of_and_its_next_piece_refused,
            a_load_is_of_one_version,
            rows_are_read_by_their_keys_and_a_page_at_a_time,
        ]
    );

    #[test]
    fn a_session_of_another_machine_has_rows_of_its_own() {
        let scratch = Scratch::new("tables-of-two-machines");
        let store = SqliteStore::open(scratch.database()).expect("opening the store");
        table_conformance::a_session_of_another_machine_has_rows_of_its_own(
            &Sealed::new(store.of_machine("rooms"), first_keys()),
            &Sealed::new(store.of_machine("view"), first_keys()),
        );
    }
}

/// ADR 0249, D7: the rows of a session's tables are bound to its record. Whoever writes the medium
/// by hand has no key, and knows every record it ever held: each test here puts some of them where
/// they are not, with as many rows as there were, and the session is refused whole.
mod tables_sealed {
    use std::error::Error;

    use sce_rust_crypto::sealed::DIGEST_PREFIX;
    use sce_rust_session_store::{
        Failure, FailureKind, Loaded, Stage, Staged, TableChange, TableRow, TableWrite,
        TablesRefused, Written,
    };

    use super::*;

    /// The row of `key` at `place`, holding `value`.
    fn row(key: &str, place: u64, value: &str) -> TableRow {
        TableRow {
            key: key.as_bytes().to_vec(),
            place,
            value: value.as_bytes().to_vec(),
        }
    }

    /// `table`, whose rows are `rows`.
    fn whole<'a>(table: &'a str, rows: &'a [TableRow]) -> TableWrite<'a> {
        TableWrite {
            table,
            rows: rows.len() as u64,
            change: TableChange::Whole { rows },
        }
    }

    /// `put` put in `table`, which leaves it `rows` rows.
    fn putting<'a>(table: &'a str, rows: u64, put: &'a [TableRow]) -> TableWrite<'a> {
        TableWrite {
            table,
            rows,
            change: TableChange::Moved { removed: &[], put },
        }
    }

    /// `theirs` in `table` in place of the rows whose entries are `gone`: as many as there were.
    fn in_place_of<'a>(
        table: &'a str,
        rows: u64,
        gone: &'a [Vec<u8>],
        theirs: &'a [TableRow],
    ) -> TableWrite<'a> {
        TableWrite {
            table,
            rows,
            change: TableChange::Moved {
                removed: gone,
                put: theirs,
            },
        }
    }

    /// A session as the process that runs it holds it: its lease, the version of its last write and
    /// what binds its rows.
    struct Running<'s> {
        store: &'s Sealed<MemoryStore>,
        key: &'s str,
        fence: u64,
        version: u64,
        bound: Vec<u8>,
    }

    impl<'s> Running<'s> {
        /// The session `key` names, leased, as the store holds it.
        fn of(store: &'s Sealed<MemoryStore>, key: &'s str) -> Self {
            let lease = store
                .acquire(key, "a", LATEST_MOMENT, 0)
                .expect("a lease on the key");
            let held = store
                .inner()
                .get(&store.digest_of(key))
                .expect("a read of the medium");
            let bound = match store.load(key) {
                Ok(Some(loaded)) => loaded.bound,
                Ok(None) | Err(_) => Vec::new(),
            };
            Self {
                store,
                key,
                fence: lease.fence,
                version: held.map_or(0, |held| held.version),
                bound,
            }
        }

        /// The answer to a write of `state` with `tables`.
        fn write(&self, state: &str, tables: &[TableWrite<'_>]) -> Result<Written, WriteError> {
            self.store.write(
                self.key,
                &Write {
                    tables,
                    bound: &self.bound,
                    ..Write::put(state.as_bytes(), None, self.version, self.fence)
                },
            )
        }

        /// The answer to the piece `rows` of the table `accounts`, after the one answered `staged`.
        fn stage(&self, staged: Option<&Staged>, rows: &[TableRow]) -> Result<Staged, WriteError> {
            self.store.stage(
                self.key,
                &Stage {
                    fence: self.fence,
                    table: "accounts",
                    number: staged.map(|staged| staged.number),
                    rows,
                    bound: staged.map_or(&[], |staged| &staged.bound),
                },
            )
        }

        /// Keep `state` with `tables`.
        fn keep(&mut self, state: &str, tables: &[TableWrite<'_>]) {
            let written = self.write(state, tables).expect("a write the store keeps");
            self.version = written.version;
            self.bound = written.bound;
        }

        /// The rows of `table` as the medium holds them, in the order of their places.
        fn on_medium(&self, table: &str) -> Vec<TableRow> {
            self.store
                .inner()
                .load(&self.store.digest_of(self.key))
                .expect("a read of the medium")
                .expect("a session")
                .tables
                .into_iter()
                .find(|held| held.table == table)
                .map_or_else(Vec::new, |held| held.rows)
        }

        /// Do `tables` to the medium by hand, and put `record` there as the session's record when it
        /// is given. A hand leaves the version as it was; the store in memory gives this write
        /// another, which the process takes for the one it knows.
        fn by_hand(&mut self, record: Option<&[u8]>, tables: &[TableWrite<'_>]) {
            let entry = self.store.digest_of(self.key);
            let medium = self.store.inner();
            let held = medium
                .get(&entry)
                .expect("a read of the medium")
                .expect("a session");
            let record = record.unwrap_or(&held.state);
            self.version = medium
                .write(
                    &entry,
                    &Write {
                        tables,
                        ..Write::put(record, None, held.version, self.fence)
                    },
                )
                .expect("a write of the medium")
                .version;
        }

        /// Give the lease back.
        fn ended(self) {
            self.store
                .release(self.key, self.fence)
                .expect("the lease given back");
        }

        /// What a load of the session answers: the values of `table`, in their order.
        fn values(&self, table: &str) -> Vec<String> {
            values(&self.store.load(self.key), table)
        }

        /// The table whose rows a load of the session refuses it for.
        fn refused_for(&self) -> String {
            unbound(&self.store.load(self.key))
        }
    }

    /// The values of `table` as `answer`, a load, gives them, in their order.
    fn values(answer: &Result<Option<Loaded>, Failure>, table: &str) -> Vec<String> {
        let loaded = match answer {
            Ok(Some(loaded)) => loaded,
            other => panic!("a session that was to load answered {other:?}"),
        };
        loaded
            .tables
            .iter()
            .filter(|held| held.table == table)
            .flat_map(|held| &held.rows)
            .map(|row| String::from_utf8_lossy(&row.value).into_owned())
            .collect()
    }

    /// The table whose rows `answer`, a load, was refused for.
    fn unbound(answer: &Result<Option<Loaded>, Failure>) -> String {
        let Err(failure) = answer else {
            panic!("a session whose rows are not its own loaded: {answer:?}");
        };
        assert_eq!(failure.kind(), FailureKind::Refused, "{failure}");
        match failure.source().and_then(|cause| cause.downcast_ref()) {
            Some(SealError::Unbound { table }) => table.clone(),
            other => panic!("refused for another reason: {other:?}, {failure}"),
        }
    }

    fn sealed() -> Sealed<MemoryStore> {
        Sealed::new(MemoryStore::new(), first_keys())
    }

    /// The table `accounts`, whose rows are the `rows` that `staged` answers for.
    fn named(rows: u64, staged: &Staged) -> TableWrite<'_> {
        TableWrite {
            table: "accounts",
            rows,
            change: TableChange::Staged {
                number: staged.number,
                bound: &staged.bound,
            },
        }
    }

    /// Why the store refused `answer` for the tables of a session.
    fn refused_tables<T: std::fmt::Debug>(answer: Result<T, WriteError>) -> TablesRefused {
        let Err(WriteError::Failed(failure)) = answer else {
            panic!("what should have been refused was answered {answer:?}");
        };
        assert_eq!(failure.kind(), FailureKind::Refused, "{failure}");
        failure
            .source()
            .and_then(|cause| cause.downcast_ref::<TablesRefused>())
            .cloned()
            .unwrap_or_else(|| panic!("refused for another reason: {failure}"))
    }

    /// The keys that hold both sealing keys and seal under the second.
    fn both_keys() -> SealingKeys {
        keys_of(ID_2, &[(ID_1, KEY_1), (ID_2, KEY_2)])
    }

    /// How many of `rows` are sealed under the key `id`.
    fn sealed_under(rows: &[TableRow], id: &str) -> usize {
        rows.iter()
            .filter(|row| record_key_id(&row.value) == Ok(id))
            .count()
    }

    /// Red when nothing binds the rows: the earlier row is one the store sealed for this very key,
    /// and opens.
    #[test]
    fn a_row_of_an_earlier_version_put_back_is_refused() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep(
            "one",
            &[whole("accounts", &[row("x", 1, "one"), row("y", 2, "why")])],
        );
        let earlier = run.on_medium("accounts")[..1].to_vec();
        run.keep("two", &[putting("accounts", 2, &[row("x", 1, "two")])]);
        let later = run.on_medium("accounts")[..1].to_vec();
        assert_eq!(run.values("accounts"), ["two", "why"]);

        run.by_hand(None, &[putting("accounts", 2, &earlier)]);
        assert_eq!(
            store
                .rows_of("k", "accounts", &[b"x".to_vec()])
                .expect("the row alone"),
            [Some(row("x", 1, "one"))],
            "it is the session's own row, of another time"
        );
        assert_eq!(run.refused_for(), "accounts");

        run.by_hand(None, &[putting("accounts", 2, &later)]);
        assert_eq!(run.values("accounts"), ["two", "why"], "its own again");
        let mut elsewhere = later;
        elsewhere[0].place = 3;
        run.by_hand(None, &[putting("accounts", 2, &elsewhere)]);
        assert_eq!(run.refused_for(), "accounts", "a row in another's place");
    }

    /// Red when a table's digest is of its values alone, or a row's entry is not of its session.
    #[test]
    fn a_row_of_another_session_is_refused() {
        let store = sealed();
        let mut one = Running::of(&store, "one");
        let mut other = Running::of(&store, "other");
        one.keep("state", &[whole("accounts", &[row("x", 1, "mine")])]);
        other.keep("state", &[whole("accounts", &[row("x", 1, "theirs")])]);
        let mine = one.on_medium("accounts");
        let theirs = other.on_medium("accounts");
        assert_ne!(mine[0].key, theirs[0].key, "one key of two sessions");

        let gone = [mine[0].key.clone()];
        one.by_hand(None, &[in_place_of("accounts", 1, &gone, &theirs)]);
        assert_eq!(one.refused_for(), "accounts");
        assert_eq!(other.values("accounts"), ["theirs"]);

        // Under the entry of the row it stands in for.
        let gone = [theirs[0].key.clone()];
        let disguised = [TableRow {
            key: mine[0].key.clone(),
            ..theirs[0].clone()
        }];
        one.by_hand(None, &[in_place_of("accounts", 1, &gone, &disguised)]);
        assert_eq!(one.refused_for(), "accounts");
        assert!(
            store.rows_of("one", "accounts", &[b"x".to_vec()]).is_err(),
            "its record opens under its own entry alone"
        );
    }

    /// docs/adr/0249, D7: what a row is bound by is told apart by the lengths of its parts and by no
    /// byte between them, which a key or a value could hold. Red when an entry is of the table's name
    /// and the key joined, or a record of the key and the value joined: two rows would then be one, or
    /// one would open as the other.
    #[test]
    fn the_parts_a_row_is_bound_by_are_told_apart_by_their_lengths() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep(
            "state",
            &[
                whole("a", &[row("bc", 1, "one")]),
                whole("ab", &[row("c", 1, "two")]),
                whole("t", &[row("x", 1, "yz"), row("xy", 2, "z")]),
                whole("t:x", &[row("\u{0}", 1, ":\u{0}\",")]),
            ],
        );
        assert_ne!(run.on_medium("a")[0].key, run.on_medium("ab")[0].key);
        for (table, key, place, value) in [
            ("a", "bc", 1, "one"),
            ("ab", "c", 1, "two"),
            ("t", "x", 1, "yz"),
            ("t", "xy", 2, "z"),
            ("t:x", "\u{0}", 1, ":\u{0}\","),
        ] {
            assert_eq!(
                store
                    .rows_of("k", table, &[key.as_bytes().to_vec()])
                    .expect("the row alone"),
                [Some(row(key, place, value))],
                "{table}, {key:?}"
            );
        }
        assert_eq!(run.values("t"), ["yz", "z"]);
    }

    /// Red when one digest is of every table of a session: the rows are all its own, and as many.
    #[test]
    fn two_rows_of_two_tables_exchanged_are_refused() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep(
            "state",
            &[
                whole("accounts", &[row("x", 1, "an account")]),
                whole("names", &[row("x", 1, "a name")]),
            ],
        );
        let (account, name) = (run.on_medium("accounts"), run.on_medium("names"));
        assert_ne!(account[0].key, name[0].key, "one key of two tables");
        let (the_account, the_name) = ([account[0].key.clone()], [name[0].key.clone()]);
        run.by_hand(
            None,
            &[
                in_place_of("accounts", 1, &the_account, &name),
                in_place_of("names", 1, &the_name, &account),
            ],
        );
        assert_eq!(run.refused_for(), "accounts");
        run.by_hand(
            None,
            &[
                in_place_of("accounts", 1, &the_name, &account),
                in_place_of("names", 1, &the_account, &name),
            ],
        );
        assert_eq!(run.values("accounts"), ["an account"]);
        assert_eq!(run.values("names"), ["a name"]);
    }

    /// Red when the item of a row is of its value: a value written again would be counted as the
    /// row that held it before, and the row put back before the write that replaced it would be
    /// made good by the write that brings its value back.
    #[test]
    fn a_row_put_back_before_the_write_that_replaces_it_is_refused_whatever_is_written_after() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep(
            "one",
            &[whole(
                "accounts",
                &[row("x", 1, "first"), row("y", 2, "why")],
            )],
        );
        let first = run.on_medium("accounts")[..1].to_vec();
        run.keep("two", &[putting("accounts", 2, &[row("x", 1, "second")])]);
        let second = run.on_medium("accounts")[..1].to_vec();

        run.by_hand(None, &[putting("accounts", 2, &first)]);
        run.keep("three", &[putting("accounts", 2, &[row("x", 1, "third")])]);
        assert_eq!(run.refused_for(), "accounts", "the write took away another");
        run.keep("four", &[putting("accounts", 2, &[row("x", 1, "first")])]);
        assert_eq!(run.refused_for(), "accounts", "its value is there again");
        run.by_hand(None, &[putting("accounts", 2, &second)]);
        assert_eq!(run.refused_for(), "accounts", "the second value, once more");
    }

    /// A table that is left with no row has no sum left: the write that takes away its last one, and
    /// comes upon another in its place, is refused itself. Red when a digest that counts nothing is
    /// dropped unread, which would forget what it was off by.
    #[test]
    fn a_write_that_ends_the_last_row_of_a_table_is_refused_another_in_its_place() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep("one", &[whole("accounts", &[row("x", 1, "first")])]);
        let first = run.on_medium("accounts");
        run.keep("two", &[putting("accounts", 1, &[row("x", 1, "second")])]);
        run.by_hand(None, &[putting("accounts", 1, &first)]);
        let ended = [b"x".to_vec()];
        let Err(WriteError::Failed(failure)) =
            run.write("three", &[in_place_of("accounts", 0, &ended, &[])])
        else {
            panic!("a write that ended a row that was not there was kept");
        };
        assert_eq!(failure.kind(), FailureKind::Refused);
        assert_eq!(
            failure.source().and_then(|cause| cause.downcast_ref()),
            Some(&SealError::Unbound {
                table: "accounts".to_string(),
            })
        );
        assert_eq!(run.on_medium("accounts"), first, "nothing was written");
    }

    /// Red when a write reads the digests from the medium: the earlier record and the earlier rows
    /// are of one version, and a write made over them would bind them to what it writes.
    #[test]
    fn an_earlier_record_put_back_while_its_session_runs_is_refused() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep(
            "one",
            &[whole("accounts", &[row("x", 1, "one"), row("y", 2, "why")])],
        );
        let entry = store.digest_of("k");
        let record = store
            .inner()
            .get(&entry)
            .expect("a read of the medium")
            .expect("a session")
            .state;
        let earlier = run.on_medium("accounts");
        run.keep("two", &[putting("accounts", 2, &[row("x", 1, "two")])]);

        run.by_hand(Some(&record), &[putting("accounts", 2, &earlier)]);
        run.keep("three", &[putting("accounts", 2, &[row("y", 2, "three")])]);
        assert_eq!(run.refused_for(), "accounts");
    }

    /// Red when the store takes its own count for the machine's: the row hidden from the write is
    /// put back after it, beside the one that replaced it.
    #[test]
    fn a_row_hidden_from_the_write_that_replaces_it_is_a_write_refused() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep(
            "one",
            &[whole("accounts", &[row("x", 1, "one"), row("y", 2, "why")])],
        );
        let gone = [run.on_medium("accounts")[0].key.clone()];
        run.by_hand(None, &[in_place_of("accounts", 1, &gone, &[])]);
        let Err(WriteError::Failed(failure)) =
            run.write("two", &[putting("accounts", 2, &[row("x", 1, "two")])])
        else {
            panic!("a write whose row was hidden from it was kept");
        };
        assert_eq!(failure.kind(), FailureKind::Refused);
        assert_eq!(
            failure.source().and_then(|cause| cause.downcast_ref()),
            Some(&TablesRefused::Miscounted {
                table: "accounts".to_string(),
                said: 2,
                held: 3,
            })
        );
        assert_eq!(run.on_medium("accounts").len(), 1, "nothing was written");
        assert_eq!(run.refused_for(), "accounts", "a row fewer");
    }

    /// A pass that seals again what is under a key to be destroyed looks at the rows of sessions, and
    /// staged rows are of none yet. So once another key seals, no piece is put after those of the key
    /// before and no write names them, and the table is staged again. Red if the write that names
    /// them takes the digest as it is: the session would hold rows of a key the pass had answered for.
    #[test]
    fn rows_staged_under_a_key_that_seals_no_more_are_staged_again() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep("whole", &[]);
        let rows = [row("x", 1, "one"), row("y", 2, "why")];
        let earlier = run.stage(None, &rows[..1]).expect("a piece");
        store.set_keys(both_keys());
        let unstaged = TablesRefused::Unstaged {
            table: "accounts".to_string(),
        };
        assert_eq!(
            refused_tables(run.stage(Some(&earlier), &rows[1..])),
            unstaged
        );
        assert_eq!(
            refused_tables(run.write("by rows", &[named(1, &earlier)])),
            unstaged
        );
        let staged = run.stage(None, &rows[..1]).expect("a piece");
        let staged = run.stage(Some(&staged), &rows[1..]).expect("a piece");
        run.keep("by rows", &[named(2, &staged)]);
        assert_eq!(run.values("accounts"), ["one", "why"]);
        assert_eq!(sealed_under(&run.on_medium("accounts"), ID_2), 2);
    }

    /// docs/adr/0249, D10: the medium finds a row by its entry, and the entries of keys that follow
    /// each other are far apart, so it is by them that the rows of a table are put in order before it
    /// is staged. The table itself is as it was, since each row keeps its place. Red if the rows are
    /// arranged by their keys, or left as they are given.
    #[test]
    fn a_table_is_arranged_by_the_entries_the_medium_finds_its_rows_by() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep("whole", &[]);
        let names: Vec<String> = (0..16).map(|n| format!("name-{n:02}")).collect();
        let given: Vec<TableRow> = names
            .iter()
            .zip(1..)
            .map(|(name, place)| row(name, place, name))
            .collect();
        let mut arranged = given.clone();
        store.arrange("k", "accounts", &mut arranged);
        assert_eq!(arranged.len(), given.len());
        assert!(given.iter().all(|row| arranged.contains(row)));

        let staged = run.stage(None, &arranged[..9]).expect("a piece");
        let staged = run.stage(Some(&staged), &arranged[9..]).expect("a piece");
        run.keep("by rows", &[named(16, &staged)]);
        assert_eq!(run.values("accounts"), names);
        let held = run.on_medium("accounts");
        let entries: Vec<&[u8]> = arranged
            .iter()
            .map(|row| {
                let held = held.iter().find(|held| held.place == row.place);
                held.expect("the row of the place").key.as_slice()
            })
            .collect();
        assert!(entries.windows(2).all(|two| two[0] < two[1]), "{entries:?}");
    }

    /// The machine counts the rows of a table staged as it does those of any write: one whose pieces
    /// gave another number of them is not named. Red if the digest of the pieces is taken uncounted.
    #[test]
    fn a_table_staged_with_another_count_of_rows_is_not_named() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep("whole", &[]);
        let staged = run.stage(None, &[row("x", 1, "one")]).expect("a piece");
        assert_eq!(
            refused_tables(run.write("by rows", &[named(2, &staged)])),
            TablesRefused::Miscounted {
                table: "accounts".to_string(),
                said: 2,
                held: 1,
            }
        );
        run.keep("by rows", &[named(1, &staged)]);
        assert_eq!(run.values("accounts"), ["one"]);
    }

    /// A session keeps the record it always had until a table of it has a row, and has it again
    /// once none has: what binds rows is in the record of a session that has some.
    #[test]
    fn a_record_holds_digests_while_a_table_has_a_row() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        let items = |store: &Sealed<MemoryStore>| {
            let entry = store.digest_of("k");
            let record = store
                .inner()
                .get(&entry)
                .expect("a read of the medium")
                .expect("a session")
                .state;
            let payload = open_record(&KEY_1, "sessions", entry.as_bytes(), &record)
                .expect("the session's record");
            // The head of a CBOR array of up to 23 items is 0x80 and how many it has.
            payload[0] - 0x80
        };
        run.keep("whole", &[]);
        assert_eq!((items(&store), run.bound.is_empty()), (2, true));
        run.keep("rows", &[whole("accounts", &[row("x", 1, "one")])]);
        assert_eq!((items(&store), run.bound.is_empty()), (3, false));
        run.keep(
            "whole again",
            &[TableWrite {
                table: "accounts",
                rows: 0,
                change: TableChange::Dropped,
            }],
        );
        assert_eq!((items(&store), run.bound.is_empty()), (2, true));
    }

    /// The names of a session's tables are a document's; their keys and values are a person's.
    #[test]
    fn a_file_read_without_the_key_holds_no_key_and_no_value_of_a_row() {
        let harness = on_sqlite("tables-medium");
        let store = harness.sealed();
        let lease = store
            .acquire("k", "a", LATEST_MOMENT, 0)
            .expect("a lease on the key");
        store
            .write(
                "k",
                &Write {
                    tables: &[whole(
                        "accounts",
                        &[row("alice@example", 1, "Alice Liddell")],
                    )],
                    ..Write::put(b"state", None, 0, lease.fence)
                },
            )
            .expect("a write the store keeps");
        drop(store);
        let medium = harness.0.every_byte();
        let shows = |clear: &[u8]| medium.windows(clear.len()).any(|window| window == clear);
        assert!(shows(b"accounts"));
        for clear in [&b"alice@example"[..], b"Alice Liddell"] {
            assert!(!shows(clear), "{}", String::from_utf8_lossy(clear));
        }
        assert_eq!(
            values(&harness.sealed().load("k"), "accounts"),
            ["Alice Liddell"]
        );
    }

    /// How many rows a session has that a pass moves in two pages, and how many the first moves.
    const ROWS: u64 = 300;
    const PAGE: usize = 256;

    /// A pass writes a page of rows at a time, each with the record that counts them under their new
    /// key: one that ends after a page leaves a session that opens, and the next goes on. Then the
    /// key before opens nothing. Here a row of the second page is changed on the medium, which ends
    /// the first pass there; it is put right, and the second pass moves the rest.
    #[test]
    fn a_reseal_pass_that_ends_between_two_pages_leaves_a_session_that_opens() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        let rows: Vec<TableRow> = (1..=ROWS)
            .map(|at| row(&format!("key {at}"), at, &format!("value {at}")))
            .collect();
        let expected: Vec<String> = (1..=ROWS).map(|at| format!("value {at}")).collect();
        run.keep("state", &[whole("accounts", &rows)]);
        let last = run
            .on_medium("accounts")
            .into_iter()
            .max_by(|a, b| a.key.cmp(&b.key))
            .expect("a row");
        let mut changed = last.clone();
        if let Some(byte) = changed.value.last_mut() {
            *byte ^= 1;
        }
        run.by_hand(None, &[putting("accounts", ROWS, &[changed])]);
        run.ended();

        store.set_keys(both_keys());
        assert_eq!(
            store
                .reseal_sessions("resealer", 1_000, 10)
                .expect("a pass that comes upon the changed row"),
            Resealed {
                resealed: 0,
                left: 0,
                refused: 1,
            }
        );
        let mut run = Running::of(&store, "k");
        let held = run.on_medium("accounts");
        assert_eq!(sealed_under(&held, ID_2), PAGE, "a page of them");
        run.by_hand(None, &[putting("accounts", ROWS, &[last])]);
        assert_eq!(run.values("accounts"), expected, "under two keys");
        run.ended();

        // The session is written on between the two passes, as it is served.
        let mut run = Running::of(&store, "k");
        run.keep("state", &[putting("accounts", ROWS, &rows[..1])]);
        assert_eq!(run.values("accounts"), expected);
        run.ended();
        assert_eq!(
            store
                .reseal_sessions("resealer", 1_000, 20)
                .expect("the next pass"),
            Resealed {
                resealed: 1,
                left: 0,
                refused: 0,
            }
        );
        assert_eq!(
            store
                .reseal_sessions("resealer", 1_000, 30)
                .expect("a pass that finds nothing"),
            Resealed::default()
        );
        let only = Sealed::new(store.inner().clone(), keys_of(ID_2, &[(ID_2, KEY_2)]));
        assert_eq!(values(&only.load("k"), "accounts"), expected);
        let held = Running::of(&only, "k").on_medium("accounts");
        assert_eq!(sealed_under(&held, ID_2), held.len());
    }

    /// Red when a pass sums what it finds anew: a row put back before it would be the session's
    /// after it, and one taken away would be missed by nobody.
    #[test]
    fn a_reseal_pass_binds_no_row_that_was_not_the_sessions() {
        let store = sealed();
        let mut run = Running::of(&store, "k");
        run.keep(
            "one",
            &[whole("accounts", &[row("x", 1, "one"), row("y", 2, "why")])],
        );
        let earlier = run.on_medium("accounts")[..1].to_vec();
        run.keep("two", &[putting("accounts", 2, &[row("x", 1, "two")])]);
        let later = run.on_medium("accounts")[..1].to_vec();
        let refused = Resealed {
            resealed: 0,
            left: 0,
            refused: 1,
        };

        run.by_hand(None, &[putting("accounts", 2, &earlier)]);
        run.ended();
        store.set_keys(both_keys());
        assert_eq!(
            store
                .reseal_sessions("resealer", 1_000, 10)
                .expect("a pass over an earlier row"),
            refused
        );
        let mut run = Running::of(&store, "k");
        assert_eq!(run.refused_for(), "accounts");

        let gone = [earlier[0].key.clone()];
        run.by_hand(None, &[in_place_of("accounts", 1, &gone, &[])]);
        run.ended();
        assert_eq!(
            store
                .reseal_sessions("resealer", 1_000, 20)
                .expect("a pass over a row fewer"),
            refused
        );
        let mut run = Running::of(&store, "k");
        assert_eq!(run.refused_for(), "accounts");

        run.by_hand(None, &[putting("accounts", 2, &later)]);
        assert_eq!(run.values("accounts"), ["two", "why"], "its own again");
        run.ended();
        assert_eq!(
            store
                .reseal_sessions("resealer", 1_000, 30)
                .expect("a pass over its own rows"),
            Resealed {
                resealed: 1,
                left: 0,
                refused: 0,
            }
        );
    }

    /// The digest key of each sealing key is a key of the ring: drawn once, retired when its sealing
    /// key is, and drawn for the sealing keys of a store an earlier build made.
    #[test]
    fn a_sealing_key_has_a_digest_key_drawn_once_and_retired_with_it() {
        let ring_of = |keys: MemoryKeys| {
            Keyring::new(Box::new(keys), Box::new(KeyEncryptionKey::new([7; 32])))
        };
        let digest_keys = |ring: &Keyring| -> Vec<(String, KeyUse, KeyState)> {
            let ids = ring.store().ids().expect("the ids");
            ids.iter()
                .filter(|id| id.starts_with(DIGEST_PREFIX))
                .map(|id| ring.store().key(id).expect("a read").expect("a key"))
                .map(|row| (row.id, row.key_use, row.state))
                .collect()
        };
        let named = |sealing: &str| {
            let own = sealing.strip_prefix(SEALING_PREFIX).expect("a sealing key");
            format!("{DIGEST_PREFIX}{own}")
        };
        let mut random = ScriptedRandom::new();
        let ring = ring_of(MemoryKeys::new());
        let first = SealingKeys::from_keyring(&ring, 1_000, &mut random).expect("the first keys");
        let one = named(first.active());
        assert_eq!(
            digest_keys(&ring),
            [(one.clone(), KeyUse::Mac, KeyState::Active)]
        );

        // What one read of the ring bound, another holds to.
        let before = Sealed::new(MemoryStore::new(), first);
        Running::of(&before, "k").keep("state", &[whole("accounts", &[row("x", 1, "one")])]);
        let again = SealingKeys::from_keyring(&ring, 2_000, &mut random).expect("the keys again");
        let after = Sealed::new(before.inner().clone(), again);
        assert_eq!(values(&after.load("k"), "accounts"), ["one"]);

        let rotated = SealingKeys::rotate(&ring, 3_000, &mut random).expect("a rotation");
        let two = named(&rotated);
        let mut expected = [
            (one, KeyUse::Mac, KeyState::Retired),
            (two, KeyUse::Mac, KeyState::Active),
        ];
        expected.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(digest_keys(&ring), expected);
        let keys = SealingKeys::from_keyring(&ring, 4_000, &mut random).expect("both keys");
        after.set_keys(keys);
        assert_eq!(values(&after.load("k"), "accounts"), ["one"]);

        let earlier = MemoryKeys::new();
        for id in ring.store().ids().expect("the ids") {
            if !id.starts_with(DIGEST_PREFIX) {
                let row = ring.store().key(&id).expect("a read").expect("a key");
                earlier.insert(&row, None).expect("a key kept");
            }
        }
        let ring = ring_of(earlier);
        assert!(digest_keys(&ring).is_empty());
        SealingKeys::from_keyring(&ring, 5_000, &mut random).expect("an earlier build's keys");
        assert_eq!(digest_keys(&ring), expected);
    }
}
