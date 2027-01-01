// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The contract of a keyed pool over the store it is given (docs/adr/0107, D3), held by its one
//! kit (`sce_rust_mesh::pool_conformance`) over each store a server is given: the one in memory,
//! the file, and the file sealed. The pool is served with every combination of the parts a machine
//! may need its store to keep, killed at every step of its serving.

use std::sync::Arc;

use sce_rust_crypto::blobs::HandleKey;
use sce_rust_crypto::sealed::{Sealed, SealingKey, SealingKeys};
use sce_rust_mesh::pool::{PoolStores, StorePart};
use sce_rust_mesh::pool_conformance::{self as kit, PooledStore};
use sce_rust_mesh::queues::Queues;
use sce_rust_session_store::{MemoryStore, SqliteStore};
use sce_server_suite::scratch::Scratch;

/// What makes the handles of the blobs a store keeps, as every process over it makes them.
fn handles() -> Arc<HandleKey> {
    Arc::new(HandleKey::new([0x07; 32]))
}

/// The store in memory, which the processes of a run share.
struct InMemory(MemoryStore);

fn in_memory() -> InMemory {
    InMemory(MemoryStore::new())
}

impl PooledStore for InMemory {
    type Handle = MemoryStore;

    fn open(&self, machine: &str) -> MemoryStore {
        self.0.of_machine(machine)
    }

    fn keeps(&self) -> &'static [StorePart] {
        &StorePart::EVERY
    }

    fn stores(&self, handle: Arc<MemoryStore>, queues: Arc<Queues>) -> PoolStores {
        PoolStores::of(handle)
            .members()
            .values()
            .queues(queues)
            .journal()
            .blobs(handles())
            .into()
    }
}

/// The file, which each process opens anew.
struct InFile(Scratch);

fn in_file() -> InFile {
    InFile(Scratch::new("pooled"))
}

impl PooledStore for InFile {
    type Handle = SqliteStore;

    fn open(&self, machine: &str) -> SqliteStore {
        SqliteStore::open(self.0.store())
            .expect("the store opens")
            .of_machine(machine)
    }

    fn keeps(&self) -> &'static [StorePart] {
        &StorePart::EVERY
    }

    fn stores(&self, handle: Arc<SqliteStore>, queues: Arc<Queues>) -> PoolStores {
        PoolStores::of(handle)
            .members()
            .values()
            .queues(queues)
            .journal()
            .blobs(handles())
            .into()
    }
}

/// The file sealed, under keys every process holds.
struct SealedFile {
    file: InFile,
    keys: SealingKeys,
}

fn sealed_file() -> SealedFile {
    let active = "sealing:000102030405060708090a0b0c0d0e0f";
    SealedFile {
        file: in_file(),
        keys: SealingKeys::new(
            [0x20; 32],
            active,
            [(active.to_string(), SealingKey::new([0x01; 32], [0x02; 32]))],
        )
        .expect("the active key is one of the keys held"),
    }
}

impl PooledStore for SealedFile {
    type Handle = Sealed<SqliteStore>;

    fn open(&self, machine: &str) -> Sealed<SqliteStore> {
        Sealed::new(self.file.open(machine), self.keys.clone())
    }

    fn keeps(&self) -> &'static [StorePart] {
        &StorePart::EVERY
    }

    fn stores(&self, handle: Arc<Sealed<SqliteStore>>, queues: Arc<Queues>) -> PoolStores {
        PoolStores::of(handle)
            .members()
            .values()
            .queues(queues)
            .journal()
            .blobs(handles())
            .into()
    }
}

#[test]
fn every_combination_is_served_from_memory_as_it_is_killed() {
    kit::every_combination_serves_as_it_is_killed(&in_memory);
}

#[test]
fn every_combination_is_served_from_a_file_as_it_is_killed() {
    kit::every_combination_serves_as_it_is_killed(&in_file);
}

#[test]
fn every_combination_is_served_from_a_sealed_file_as_it_is_killed() {
    kit::every_combination_serves_as_it_is_killed(&sealed_file);
}

/// The deployment a server is given first: a sealed store, a binding over it, an open machine and
/// a journal, and no published value. That it has none is no reason to refuse it.
#[test]
fn a_sealed_file_serves_a_store_binding_an_open_machine_and_a_journal_with_no_value() {
    kit::serves_as_it_is_killed(
        &sealed_file,
        &[StorePart::Members, StorePart::Queues, StorePart::Journal],
    );
}

#[test]
fn a_refused_write_keeps_nothing_of_any_part() {
    kit::a_refused_write_keeps_nothing_of_any_part(&in_memory);
    kit::a_refused_write_keeps_nothing_of_any_part(&in_file);
    kit::a_refused_write_keeps_nothing_of_any_part(&sealed_file);
}

#[test]
fn a_client_names_blobs_by_its_own_handles_alone() {
    kit::a_client_names_blobs_by_its_own_handles_alone(&in_memory);
    kit::a_client_names_blobs_by_its_own_handles_alone(&in_file);
    kit::a_client_names_blobs_by_its_own_handles_alone(&sealed_file);
}

#[test]
fn a_blob_collected_under_a_run_is_held_by_nobody() {
    kit::a_blob_collected_under_a_run_is_held_by_nobody(&in_memory);
    kit::a_blob_collected_under_a_run_is_held_by_nobody(&in_file);
    kit::a_blob_collected_under_a_run_is_held_by_nobody(&sealed_file);
}

#[test]
fn the_end_of_a_session_ends_what_it_held() {
    kit::the_end_of_a_session_ends_what_it_held(&in_memory);
    kit::the_end_of_a_session_ends_what_it_held(&in_file);
    kit::the_end_of_a_session_ends_what_it_held(&sealed_file);
}

#[test]
fn a_machine_that_needs_more_than_its_store_keeps_is_refused_by_every_part_missing() {
    kit::a_machine_that_needs_more_than_the_store_keeps_is_refused(&in_memory);
    kit::a_machine_that_needs_more_than_the_store_keeps_is_refused(&in_file);
    kit::a_machine_that_needs_more_than_the_store_keeps_is_refused(&sealed_file);
}
