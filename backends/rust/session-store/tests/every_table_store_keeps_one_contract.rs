// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Both stores of the crate run the conformance kit of the tables a session keeps by their rows
//! (ADR 0249, D3, D4 and D6), function by function, each on a store that holds nothing when it
//! starts: the store in memory, and the SQLite store's file, whose every handle is a connection of
//! its own, as a process started again would open.

/// A test per function of the kit, each on a store of its own the function `$made` makes.
macro_rules! kit {
    ($made:ident) => {
        kit!(
            $made,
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
    };
    ($made:ident, [$($case:ident),* $(,)?]) => {
        $(
            #[test]
            fn $case() {
                table_conformance::$case(&$made(stringify!($case)));
            }
        )*
    };
}

mod memory_kit {
    use sce_rust_session_store::table_conformance::{self, TableHarness};
    use sce_rust_session_store::MemoryStore;

    /// A store in memory; every handle is a clone of it.
    struct InMemory(MemoryStore);

    impl TableHarness for InMemory {
        type Store = MemoryStore;

        fn handle(&self) -> MemoryStore {
            self.0.clone()
        }
    }

    fn in_memory(_: &str) -> InMemory {
        InMemory(MemoryStore::new())
    }

    kit!(in_memory);

    #[test]
    fn a_session_of_another_machine_has_rows_of_its_own() {
        let store = MemoryStore::new();
        table_conformance::a_session_of_another_machine_has_rows_of_its_own(
            &store.of_machine("rooms"),
            &store.of_machine("view"),
        );
    }
}

#[cfg(feature = "sqlite")]
mod common;

#[cfg(feature = "sqlite")]
mod sqlite_kit {
    use rusqlite::Connection;
    use sce_rust_session_store::journal_conformance::Fault;
    use sce_rust_session_store::table_conformance::{self, TableHarness};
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

    impl TableHarness for OnSqlite {
        type Store = SqliteStore;

        fn handle(&self) -> SqliteStore {
            SqliteStore::open(self.0.database()).expect("opening the store")
        }

        /// Every kind of row a write of tables writes.
        fn faults(&self) -> Vec<Fault<'_>> {
            vec![
                self.refuses("its state", "AFTER INSERT ON sessions"),
                self.refuses(
                    "a table it is the first to put in",
                    "AFTER INSERT ON session_tables",
                ),
                self.refuses("a row it puts", "AFTER INSERT ON session_rows"),
                self.refuses("a row it removes", "AFTER DELETE ON session_rows"),
                self.refuses(
                    "a table it drops, or names the staged rows of",
                    "AFTER UPDATE ON session_tables",
                ),
            ]
        }
    }

    fn on_sqlite(name: &str) -> OnSqlite {
        OnSqlite(Scratch::new(&format!("tables-{name}")))
    }

    kit!(on_sqlite);

    #[test]
    fn a_session_of_another_machine_has_rows_of_its_own() {
        let scratch = Scratch::new("tables-of-two-machines");
        let store = SqliteStore::open(scratch.database()).expect("opening the store");
        table_conformance::a_session_of_another_machine_has_rows_of_its_own(
            &store.of_machine("rooms"),
            &store.of_machine("view"),
        );
    }
}
