// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Both stores of the crate run the conformance kit of the requests outbound exchanges keep (ADR
//! 0150, D6; ADR 0243, D6), function by function, each on a store that holds nothing when it starts: the store in
//! memory a host keeps when it is given no durable one, and the SQLite store's file, whose every
//! handle is a connection of its own, as a second process's would be.

/// A test per function of the kit, each on a store of its own the function `$made` makes.
macro_rules! kit {
    ($made:ident) => {
        kit!(
            $made,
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
    };
    ($made:ident, [$($case:ident),* $(,)?]) => {
        $(
            #[test]
            fn $case() {
                exchange_conformance::$case(&$made(stringify!($case)));
            }
        )*
    };
}

mod memory_kit {
    use sce_rust_session_store::exchange_conformance::{self, ExchangeHarness};
    use sce_rust_session_store::MemoryStore;

    /// A store in memory; every handle is a clone of it.
    struct InMemory(MemoryStore);

    impl ExchangeHarness for InMemory {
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
    use sce_rust_session_store::exchange_conformance::{self, ExchangeHarness};
    use sce_rust_session_store::SqliteStore;

    use crate::common::Scratch;

    /// A database file of its own; every handle opens a connection to it.
    struct OnSqlite(Scratch);

    impl ExchangeHarness for OnSqlite {
        type Store = SqliteStore;

        fn handle(&self) -> SqliteStore {
            SqliteStore::open(self.0.database()).expect("opening the store")
        }
    }

    fn on_sqlite(name: &str) -> OnSqlite {
        OnSqlite(Scratch::new(&format!("exchange-{name}")))
    }

    kit!(on_sqlite);
}
