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
    keyed_digest, open_record, record_key_id, seal_record, Resealed, SealError, Sealed,
    SealingKeys, INDEX_KEY_ID, RECORD_MAGIC, SEALING_PREFIX,
};
use sce_rust_crypto::wrap::KeyEncryptionKey;
use sce_rust_session_store::audit_conformance::{self, AuditHarness};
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
use sce_rust_session_store::{
    Admission, Append, Conflict, CredentialStore, FailureKind, KeyRow, KeyState, KeyStore, KeyUse,
    MembershipStore, MemoryCredentials, MemoryKeys, MemoryStore, PinStore, SessionStore,
    SqliteStore, TableChange, TableWrite, Terms, TokenRow, TokenStore, Under, Write, WriteError,
    LATEST_MOMENT,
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

/// The keys of a store sealed under `active`, holding `held`, its index key the vectors'.
fn keys_of(active: &str, held: &[(&str, [u8; 32])]) -> SealingKeys {
    SealingKeys::new(
        INDEX,
        active,
        held.iter().map(|(id, key)| (id.to_string(), *key)),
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
            an_ended_member_is_ended_to_every_handle,
            a_batch_judges_each_write_by_its_own_incarnations,
            a_name_is_held_by_its_credential_while_its_offer_or_its_member_stands,
            an_offer_for_a_proof_is_confirmed_by_one_alone,
            a_confirmation_binds_its_person_to_its_incarnation_alone,
            a_confirmation_ends_the_outbox_of_the_incarnation_before,
            a_delegation_ends_its_incarnation_at_until,
            a_revocation_ends_what_it_names_in_one_write,
            a_write_that_revokes_a_person_ends_whom_it_names_with_its_state,
            a_renewal_moves_until_alone_and_only_for_its_person,
            a_delegations_bytes_are_replaced_only_from_what_they_hold,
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
            an_ended_member_is_ended_to_every_handle,
            a_batch_judges_each_write_by_its_own_incarnations,
            a_name_is_held_by_its_credential_while_its_offer_or_its_member_stands,
            an_offer_for_a_proof_is_confirmed_by_one_alone,
            a_confirmation_binds_its_person_to_its_incarnation_alone,
            a_confirmation_ends_the_outbox_of_the_incarnation_before,
            a_delegation_ends_its_incarnation_at_until,
            a_revocation_ends_what_it_names_in_one_write,
            a_write_that_revokes_a_person_ends_whom_it_names_with_its_state,
            a_renewal_moves_until_alone_and_only_for_its_person,
            a_delegations_bytes_are_replaced_only_from_what_they_hold,
        ]
    );
}

/// ADR 0116, D7 under ADR 0109, D8: the file of a sealed store holds nothing of the person a
/// member's incarnation acts for in the clear, and a renewal and a revocation find the person by
/// their entry; a person moved to another member's row does not open; and a re-seal pass moves
/// every person to the active key and changes no answer.
mod members_sealed {
    use sce_rust_crypto::sealed::{record_key_id, Sealed};
    use sce_rust_session_store::{
        Admission, Delegation, Ended, Exchange, Join, Joined, Joining, MembershipStore, Person,
        PersonKey, Renewal, Revocation, RevokedMember, SqliteStore, Terms,
    };

    use super::{keys_of, on_sqlite, ID_1, ID_2, KEY_1, KEY_2};

    const TERMS: Terms = Terms {
        lease_ms: 10_000,
        provisional_ms: 1_000,
        max_members: 8,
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
        let harness = on_sqlite("members-medium");
        let store = harness.sealed();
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
            (2, 0, 0)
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
                        envelope,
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
                    envelope: &held.entries[0].envelope,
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
            envelope,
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

/// ADR 0152, D2, under ADR 0109, D8: no record of the sealing store seals a changelog's row, so a
/// write that gives values is refused whole, as a store that keeps no changelog refuses it: the
/// wrapped store keeps neither the session's state nor a row. Red if the sealing store hands the
/// wrapped store the rows in the clear.
#[test]
fn a_write_that_gives_values_is_refused_by_the_sealing_store() {
    use sce_rust_session_store::{Edit, Published, Row, ValueStore, ValueWrite};

    let inner = MemoryStore::new();
    let sealed = Sealed::new(inner.clone(), first_keys());
    let lease = sealed
        .acquire("k", "p", 60_000, 0)
        .expect("a lease on a free key");
    let room = Published {
        value: "room",
        viewer: "",
    };
    let rows = [Row {
        key: b"a",
        bytes: b"a value in the clear",
        blobs: &[],
    }];
    let values = [ValueWrite {
        of: room,
        edit: Edit::Start {
            generation: &[7; 16],
            rows: &rows,
        },
    }];
    assert!(
        matches!(
            sealed.write(
                "k",
                &Write {
                    values: &values,
                    ..Write::put(b"state", None, 0, lease.fence)
                }
            ),
            Err(WriteError::Failed(_))
        ),
        "a write that gives values through the sealing store"
    );
    assert_eq!(SessionStore::get(&sealed, "k").expect("a read"), None);
    let entry = sealed.digest_of("k");
    assert_eq!(SessionStore::get(&inner, &entry).expect("a read"), None);
    assert_eq!(inner.changelog(&entry, room).expect("a read"), None);
    assert_eq!(inner.changelog("k", room).expect("a read"), None);
}

/// ADR 0248, D4: a batch is decided item by item by the sealing store as by the one it wraps. A
/// write it refuses to seal is refused alone, in its place, and the ones before and after it are
/// kept; so a session whose write is refused each time does not hold up the ones that share its
/// batch. Red if the batch fails whole, or if an answer is another item's.
#[test]
fn a_write_the_sealing_store_refuses_leaves_the_others_of_its_batch() {
    use sce_rust_session_store::{Batched, Committed, Edit, FailureKind, Published, ValueWrite};

    let sealed = Sealed::new(MemoryStore::new(), first_keys());
    let values = [ValueWrite {
        of: Published {
            value: "room",
            viewer: "",
        },
        edit: Edit::Start {
            generation: &[7; 16],
            rows: &[],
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

/// ADR 0249, D3: a write that gives the rows of a session's tables is refused, and nothing of it is
/// written: no record of this store seals a row, and the medium is never handed one in the clear.
#[test]
fn a_write_that_gives_tables_is_refused() {
    let sealed = Sealed::new(MemoryStore::new(), first_keys());
    let lease = sealed
        .acquire("k", "a", LATEST_MOMENT, 0)
        .expect("a lease on the key");
    let answer = sealed.write(
        "k",
        &Write {
            tables: &[TableWrite {
                table: "accounts",
                rows: 0,
                change: TableChange::Whole { rows: &[] },
            }],
            ..Write::put(b"state", None, 0, lease.fence)
        },
    );
    assert!(
        matches!(&answer, Err(WriteError::Failed(failure))
            if failure.kind() == FailureKind::Refused),
        "{answer:?}"
    );
    assert_eq!(SessionStore::get(&sealed, "k").expect("a read"), None);
}
