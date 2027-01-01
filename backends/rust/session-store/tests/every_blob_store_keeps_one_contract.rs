// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Every store of the crate that keeps blobs runs the blob conformance kit (ADR 0153, D2 to D5),
//! function by function, each on a store that holds nothing when it starts. Red without the tables
//! of blobs: no store keeps one. What a blob's bytes are checked by, and a blob of a gibibyte, is
//! held over the same stores by `sce_rust_crypto` (`tests/blobs.rs`), which computes the digests.

/// A test per function of the kit, each on a store of its own the function `$made` makes.
macro_rules! kit {
    ($made:ident) => {
        kit!(
            $made,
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
    };
    ($made:ident, [$($case:ident),* $(,)?]) => {
        $(
            #[test]
            fn $case() {
                blob_conformance::$case(&$made(stringify!($case)));
            }
        )*
    };
}

mod memory_kit {
    use sce_rust_session_store::blob_conformance::{self, BlobHarness};
    use sce_rust_session_store::MemoryStore;

    /// A store in memory; every handle is a clone of it.
    struct InMemory(MemoryStore);

    impl BlobHarness for InMemory {
        type Store = MemoryStore;

        fn handle(&self) -> MemoryStore {
            self.0.clone()
        }
    }

    fn in_memory(_: &str) -> InMemory {
        InMemory(MemoryStore::new())
    }

    kit!(in_memory);
}

#[cfg(feature = "sqlite")]
mod common;

#[cfg(feature = "sqlite")]
mod sqlite_kit {
    use rusqlite::Connection;
    use sce_rust_session_store::blob::{Chunk, ChunkPlace, Finishing, Grant, Holder, HolderKind};
    use sce_rust_session_store::blob_conformance::{self, BlobHarness};
    use sce_rust_session_store::{BlobForm, BlobStore, SqliteStore};

    use crate::common::Scratch;

    /// A database file of its own; every handle opens a connection to it.
    struct OnSqlite(Scratch);

    impl BlobHarness for OnSqlite {
        type Store = SqliteStore;

        fn handle(&self) -> SqliteStore {
            SqliteStore::open(self.0.database()).expect("opening the store")
        }
    }

    fn on_sqlite(name: &str) -> OnSqlite {
        OnSqlite(Scratch::new(&format!("blobs-{name}")))
    }

    kit!(on_sqlite);

    const ALICE: Holder<'static> = Holder {
        kind: HolderKind::Client,
        id: "phone/alice",
    };

    /// ADR 0153, D2: the finish is one write. Whichever of its statements the medium refuses, over no
    /// blob of the address and over a corrupt one, nobody has the blob by it, the upload stands, and
    /// the finish made again is kept. Red if the finish is more than one transaction.
    #[test]
    fn a_finish_refused_at_any_of_its_writes_leaves_the_upload_as_it_was() {
        let scratch = Scratch::new("blobs-finish-refused");
        let store = SqliteStore::open(scratch.database()).expect("making the store");
        let beside = |statements: &str| {
            Connection::open(scratch.database())
                .expect("a connection of another program")
                .execute_batch(statements)
                .expect("its statements");
        };
        let staged = |fill: u8| {
            let upload = store.stage_blob(ALICE, 4, 100).expect("an upload");
            let chunk = Chunk {
                last: true,
                digest: vec![fill],
                bytes: vec![fill; 4],
            };
            let place = ChunkPlace {
                chunks: upload,
                index: 0,
            };
            assert!(store.keep_chunk(place, &chunk, 0, 100).expect("a chunk"));
            upload
        };
        let finish = |upload, handle| {
            store.finish_blob(&Finishing {
                upload,
                address: &[1; 32],
                size: 4,
                form: &BlobForm::Clear {
                    chunk_bytes: 4,
                    root: [2; 32],
                },
                grant: Grant {
                    holder: ALICE,
                    handle,
                    until_ms: None,
                    by: None,
                    sealed: &[],
                },
                now_ms: 0,
            })
        };
        let chunks = |handle| {
            store
                .held_blob(ALICE, handle, 0)
                .expect("reading a grant")
                .map(|blob| blob.chunks)
        };
        let first = staged(7);
        for refused in [
            "AFTER DELETE ON blob_uploads",
            "AFTER INSERT ON blobs",
            "AFTER INSERT ON blob_grants",
            "AFTER UPDATE OF grants ON blobs",
        ] {
            beside(&format!(
                "CREATE TRIGGER refused_by_the_test {refused} \
                 BEGIN SELECT RAISE(ABORT, 'refused by the test'); END;"
            ));
            finish(first, "first").expect_err("a finish the medium refuses a part of");
            beside("DROP TRIGGER refused_by_the_test;");
            assert_eq!(chunks("first"), None, "{refused}");
        }
        assert!(finish(first, "first").expect("the finish made again"));
        assert_eq!(chunks("first"), Some(first));
        assert!(store.mark_corrupt(first).expect("a mark"));
        let second = staged(8);
        for refused in [
            "AFTER UPDATE OF chunks ON blobs",
            "AFTER UPDATE OF until_ms ON blob_uploads",
            "AFTER INSERT ON blob_grants",
            "AFTER UPDATE OF grants ON blobs",
        ] {
            beside(&format!(
                "CREATE TRIGGER refused_by_the_test {refused} \
                 BEGIN SELECT RAISE(ABORT, 'refused by the test'); END;"
            ));
            finish(second, "second").expect_err("a repair the medium refuses a part of");
            beside("DROP TRIGGER refused_by_the_test;");
            assert_eq!((chunks("first"), chunks("second")), (Some(first), None));
        }
        assert!(finish(second, "second").expect("the finish made again"));
        assert_eq!(
            (chunks("first"), chunks("second")),
            (Some(second), Some(second))
        );
    }
}
