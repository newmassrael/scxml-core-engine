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
                a_holder_is_charged_whole_for_what_it_holds,
                a_row_is_sealed_again_only_from_what_it_holds,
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
