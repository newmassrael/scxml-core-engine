// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Both stores of the crate run the value conformance kit (ADR 0152, D2 and D3), function by
//! function, each on a store that holds nothing when it starts: the store in memory, and the SQLite
//! store's file, whose every handle is a connection of its own, as a process started again would
//! open. Red without the value table: no store keeps a changelog.

/// A test per function of the kit, each on a store of its own the function `$made` makes.
macro_rules! kit {
    ($made:ident) => {
        kit!(
            $made,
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
    };
    ($made:ident, [$($case:ident),* $(,)?]) => {
        $(
            #[test]
            fn $case() {
                value_conformance::$case(&$made(stringify!($case)));
            }
        )*
    };
}

mod memory_kit {
    use sce_rust_session_store::value_conformance::{self, ValueHarness};
    use sce_rust_session_store::MemoryStore;

    /// A store in memory; every handle is a clone of it.
    struct InMemory(MemoryStore);

    impl ValueHarness for InMemory {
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
    use sce_rust_session_store::journal_conformance::Fault;
    use sce_rust_session_store::value_conformance::{self, ValueHarness};
    use sce_rust_session_store::SqliteStore;

    use crate::common::Scratch;

    /// A database file of its own; every handle opens a connection to it.
    struct OnSqlite(Scratch);

    impl OnSqlite {
        /// Run `statements` on the file, as another program's connection does.
        fn beside(&self, statements: &str) {
            Connection::open(self.0.database())
                .expect("a connection of another program")
                .execute_batch(statements)
                .expect("its statements");
        }

        /// The fault that refuses what `trigger`, the rest of a trigger's head, names.
        fn refuses(&self, at: &'static str, trigger: &'static str) -> Fault<'_> {
            Fault {
                at,
                set: Box::new(move || {
                    self.beside(&format!(
                        "CREATE TRIGGER refused_by_the_test {trigger} \
                         BEGIN SELECT RAISE(ABORT, 'refused by the test'); END;"
                    ));
                }),
                clear: Box::new(move || self.beside("DROP TRIGGER refused_by_the_test;")),
            }
        }
    }

    impl ValueHarness for OnSqlite {
        type Store = SqliteStore;

        fn handle(&self) -> SqliteStore {
            SqliteStore::open(self.0.database()).expect("opening the store")
        }

        /// Every kind of row a write of values writes, in the order it writes them.
        fn faults(&self) -> Vec<Fault<'_>> {
            vec![
                self.refuses("its state", "AFTER INSERT ON sessions"),
                self.refuses(
                    "the head of a changelog it starts",
                    "AFTER INSERT ON value_logs",
                ),
                self.refuses("a row it keeps", "AFTER INSERT ON value_rows"),
                self.refuses(
                    "a grant of a blob its row names",
                    "AFTER INSERT ON value_blobs",
                ),
                self.refuses(
                    "the marker of a key it removes",
                    "AFTER UPDATE ON value_rows",
                ),
                self.refuses(
                    "the end of a removed row's grant",
                    "AFTER DELETE ON value_blobs",
                ),
                self.refuses("a marker the count drops", "AFTER DELETE ON value_rows"),
                self.refuses("the floor of the changelog", "AFTER UPDATE ON value_logs"),
            ]
        }
    }

    fn on_sqlite(name: &str) -> OnSqlite {
        OnSqlite(Scratch::new(&format!("values-{name}")))
    }

    kit!(on_sqlite);
}
