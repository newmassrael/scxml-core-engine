// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Both stores of the crate run the queue conformance kit (ADR 0182), function by function, each
//! on a store that holds nothing when it starts: the store in memory, and the SQLite store's file,
//! whose every handle is a connection of its own, as a second process's would be. Each writes one
//! transaction at a time, so the kit's two transactions committed out of the order of their
//! positions are not applicable to either, which each says; the kit's own tests hold it to a store
//! they are.

/// A test per function of the kit, each on a store of its own the function `$made` makes.
macro_rules! kit {
    ($made:ident) => {
        kit!(
            $made,
            [
                a_row_is_made_by_its_senders_write_or_not_at_all,
                a_rows_sender_is_the_session_that_wrote_it,
                a_batch_queues_item_by_item,
                a_page_is_resumed_where_it_ended,
                the_mark_only_rises_and_takes_what_it_passed,
                a_write_stopped_partway_leaves_its_state_and_its_rows_or_neither,
                an_envelope_is_kept_with_the_bytes_made_for_its_position,
                an_envelope_is_replaced_only_from_what_it_holds,
                queues_are_listed_by_their_names,
            ]
        );

        #[test]
        fn a_second_transaction_does_not_begin_while_one_is_open() {
            assert_eq!(
                queue_conformance::a_reader_waits_for_a_lower_position_still_open(&$made(
                    "out-of-order"
                )),
                Forced::NotApplicable
            );
        }

        #[test]
        fn one_store_is_one_identity() {
            queue_conformance::one_store_is_one_identity(
                &$made("identity"),
                &$made("another-identity"),
            );
        }
    };
    ($made:ident, [$($case:ident),* $(,)?]) => {
        $(
            #[test]
            fn $case() {
                queue_conformance::$case(&$made(stringify!($case)));
            }
        )*
    };
}

mod memory_kit {
    use sce_rust_session_store::journal_conformance::Forced;
    use sce_rust_session_store::queue_conformance::{self, QueueHarness};
    use sce_rust_session_store::MemoryStore;

    /// A store in memory; every handle shares its records.
    struct InMemory(MemoryStore);

    impl QueueHarness for InMemory {
        type Store = MemoryStore;

        fn handle(&self, machine: &str) -> MemoryStore {
            self.0.of_machine(machine)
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
    use sce_rust_session_store::journal_conformance::Forced;
    use sce_rust_session_store::queue_conformance::{self, Fault, QueueHarness};
    use sce_rust_session_store::{QueueStore, SqliteStore};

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

    impl QueueHarness for OnSqlite {
        type Store = SqliteStore;

        fn handle(&self, machine: &str) -> SqliteStore {
            SqliteStore::open(self.0.database())
                .expect("opening the store")
                .of_machine(machine)
        }

        /// Every row a write that queues to a queue it queued to before writes, in the order it
        /// writes them.
        fn faults(&self) -> Vec<Fault<'_>> {
            vec![
                self.refuses("the number of its version", "AFTER UPDATE ON numbers"),
                self.refuses("its state", "AFTER INSERT ON sessions"),
                self.refuses(
                    "the position of its first envelope",
                    "AFTER UPDATE ON queue_heads",
                ),
                self.refuses(
                    "the row of its first envelope",
                    "AFTER INSERT ON queue_rows",
                ),
                self.refuses(
                    "the row of its second envelope",
                    "AFTER INSERT ON queue_rows WHEN EXISTS (SELECT 1 FROM queue_rows \
                     WHERE sender = NEW.sender AND receiver = NEW.receiver \
                     AND position = NEW.position - 1 AND at_ms = NEW.at_ms \
                     AND envelope = X'6669727374')",
                ),
            ]
        }
    }

    fn on_sqlite(name: &str) -> OnSqlite {
        OnSqlite(Scratch::new(&format!("queue-{name}")))
    }

    kit!(on_sqlite);

    /// D1: the identity is drawn when the file is made and kept in it: a handle opened after every
    /// other closed answers the one the first answered.
    #[test]
    fn the_identity_is_kept_in_the_file() {
        let store = on_sqlite("identity-kept");
        let first = store.handle("rooms").identity().expect("the identity");
        let again = store.handle("view").identity().expect("the identity");
        assert_eq!(first, again);
        assert_eq!(
            first.len(),
            32,
            "sixteen random bytes in hexadecimal: {first}"
        );
    }
}
