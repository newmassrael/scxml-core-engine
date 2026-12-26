// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Both stores of the crate run the conformance kit of the credentials outbound exchanges present
//! (ADR 0150, D5), function by function, each on a store that holds nothing when it starts: the
//! store in memory a host keeps when it is given no durable one, and the SQLite store's file, whose
//! every handle is a connection of its own, as a second process's would be.

/// A test per function of the kit, each on a store of its own the function `$made` makes.
macro_rules! kit {
    ($made:ident) => {
        kit!(
            $made,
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
    };
    ($made:ident, [$($case:ident),* $(,)?]) => {
        $(
            #[test]
            fn $case() {
                outbound_credential_conformance::$case(&$made(stringify!($case)));
            }
        )*
    };
}

mod memory_kit {
    use sce_rust_session_store::outbound_credential_conformance::{
        self, OutboundCredentialHarness,
    };
    use sce_rust_session_store::MemoryStore;

    /// A store in memory; every handle is a clone of it.
    struct InMemory(MemoryStore);

    impl OutboundCredentialHarness for InMemory {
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
    use sce_rust_session_store::outbound_credential_conformance::{
        self, OutboundCredentialHarness,
    };
    use sce_rust_session_store::SqliteStore;

    use crate::common::Scratch;

    /// A database file of its own; every handle opens a connection to it.
    struct OnSqlite(Scratch);

    impl OutboundCredentialHarness for OnSqlite {
        type Store = SqliteStore;

        fn handle(&self) -> SqliteStore {
            SqliteStore::open(self.0.database()).expect("opening the store")
        }
    }

    fn on_sqlite(name: &str) -> OnSqlite {
        OnSqlite(Scratch::new(&format!("outbound-{name}")))
    }

    kit!(on_sqlite);
}
