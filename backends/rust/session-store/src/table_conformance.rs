// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What every implementation of [`SessionStore`] that keeps the tables of a session by their rows
//! is held to (ADR 0249, D3, D4 and D6; module [`tables`](crate::tables)).
//!
//! The contract is the documentation of [`Write::tables`] and of [`SessionStore::load`]; these
//! functions are that documentation as histories with the answers a store must give. The two stores
//! of this crate run them (`tests/every_table_store_keeps_one_contract.rs`), a store that seals what
//! it keeps runs them over each, and a store written elsewhere runs the same functions from its own
//! `#[test]`s, as with [`crate::conformance`].
//!
//! * [`rows_are_kept_with_the_state_and_read_in_the_order_of_their_places`]: what a write moves is
//!   moved and nothing else, a key put again is at its new place, and a table given whole or dropped
//!   ends what it held.
//! * [`any_history_of_writes_leaves_the_rows_its_machine_holds`]: after each write of a long
//!   history, what is read is what the machine holds.
//! * [`a_session_changes_its_form_by_one_write`]: a session kept whole is kept by rows from one
//!   write on, and whole again from another.
//! * [`a_refused_write_moves_no_row`]: a write refused for its version or its fence, alone or in a
//!   batch, leaves every row as it was.
//! * [`a_write_whose_tables_say_two_things_is_refused`]: a table or a key given twice, rows that are
//!   not as many as the write says, what moved of a session the store holds none of, and a removal
//!   that gives tables.
//! * [`one_write_keeps_the_state_and_its_rows_or_neither`]: a write that fails at any point the
//!   harness can make its store fail at leaves neither its state nor a row, for every handle opened
//!   after.
//! * [`a_removal_takes_every_row_of_its_session_and_of_no_other`].
//! * [`a_table_staged_in_pieces_is_the_sessions_once_a_write_names_it`]: until then a load answers
//!   the session as it was, and letting go of rows takes none a session names.
//! * [`a_staging_given_up_is_let_go_of_and_its_next_piece_refused`]: begun again, under a lease that
//!   is held no more, or left by a process that stopped.
//! * [`a_session_of_another_machine_has_rows_of_its_own`].
//! * [`a_load_is_of_one_version`]: a load made while another handle writes answers the state and
//!   the rows of one write.
//! * [`rows_are_read_by_their_keys_and_a_page_at_a_time`].
//!
//! Each function needs a harness whose store holds nothing when it starts. Nothing here waits on
//! time. A failed expectation panics, as a test's does.
//!
//! [`Write::tables`]: crate::Write::tables

use std::collections::BTreeMap;
use std::error::Error;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Barrier;
use std::thread;

use crate::batch::{Batched, Committed};
use crate::journal_conformance::Fault;
use crate::outbox::{Change, Write, Written};
use crate::tables::{
    Loaded, Stage, Staged, TableChange, TableRow, TableRows, TableWrite, TablesRefused,
};
use crate::{Conflict, FailureKind, SessionStore, Stored, WriteError, LATEST_MOMENT};

/// What gives the functions of this module their store.
pub trait TableHarness {
    type Store: SessionStore;

    /// Another handle on the one store this harness holds: it sees everything every other handle
    /// wrote. For a store in a database, a connection of its own, as a process started again would
    /// have.
    fn handle(&self) -> Self::Store;

    /// The points inside a write at which this harness can make its store fail, as a medium that
    /// fails there would: for a store in a database, one for each kind of row a write of tables
    /// writes. None, as it stands, beside the refusals every store is put through.
    fn faults(&self) -> Vec<Fault<'_>> {
        Vec::new()
    }
}

/// The row of `key` at `place`, holding `value`.
fn row(key: &str, place: u64, value: &str) -> TableRow {
    TableRow {
        key: key.as_bytes().to_vec(),
        place,
        value: value.as_bytes().to_vec(),
    }
}

/// The keys `keys` names.
fn keys(keys: &[&str]) -> Vec<Vec<u8>> {
    keys.iter().map(|key| key.as_bytes().to_vec()).collect()
}

/// `removed` removed from `table` and `put` put in it, which leaves it `rows` rows.
fn moved<'a>(
    table: &'a str,
    rows: u64,
    removed: &'a [Vec<u8>],
    put: &'a [TableRow],
) -> TableWrite<'a> {
    TableWrite {
        table,
        rows,
        change: TableChange::Moved { removed, put },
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

/// `table`, whose `rows` rows are the ones `staged` answers for.
fn named<'a>(table: &'a str, rows: u64, staged: &'a Staged) -> TableWrite<'a> {
    TableWrite {
        table,
        rows,
        change: TableChange::Staged {
            number: staged.number,
            bound: &staged.bound,
        },
    }
}

/// Let go of every row no session names, one to a call, `now_ms` being the moment. Panics when a
/// store never comes to an end of it.
fn let_go(store: &impl SessionStore, now_ms: u64) {
    // More calls than any history here leaves rows and tables.
    let ended = (0..64).any(|_| !store.let_go(now_ms, 1).expect("rows let go of"));
    assert!(ended, "there is always more to let go of");
}

/// `table`, no row of which is kept any more.
fn dropped(table: &str) -> TableWrite<'_> {
    TableWrite {
        table,
        rows: 0,
        change: TableChange::Dropped,
    }
}

/// The table `table` as a read answers it.
fn read(table: &str, rows: &[TableRow]) -> TableRows {
    TableRows {
        table: table.to_string(),
        rows: rows.to_vec(),
    }
}

/// A session as the process that runs it holds it: its lease, the version of its last write, and
/// what the store last said its rows are bound by.
struct Holding<'s, S> {
    store: &'s S,
    key: &'s str,
    fence: u64,
    version: u64,
    bound: Vec<u8>,
}

impl<'s, S: SessionStore> Holding<'s, S> {
    /// The session `key` names, leased and never written.
    fn of(store: &'s S, key: &'s str) -> Self {
        let lease = store
            .acquire(key, "a", LATEST_MOMENT, 0)
            .expect("a lease on the key");
        Self {
            store,
            key,
            fence: lease.fence,
            version: 0,
            bound: Vec::new(),
        }
    }

    /// The write of `state` that gives `tables`.
    fn write<'a>(&'a self, state: &'a str, tables: &'a [TableWrite<'a>]) -> Write<'a> {
        Write {
            tables,
            bound: &self.bound,
            ..Write::put(state.as_bytes(), None, self.version, self.fence)
        }
    }

    /// Keep `state` with `tables`, and take what the store answered.
    fn keep(&mut self, state: &str, tables: &[TableWrite<'_>]) {
        let written = self
            .store
            .write(self.key, &self.write(state, tables))
            .expect("a write the store keeps");
        self.take(written);
    }

    /// The answer of the piece `rows` of `table`, after the piece answered `staged` or as the first.
    fn stage(
        &self,
        table: &str,
        staged: Option<&Staged>,
        rows: &[TableRow],
    ) -> Result<Staged, WriteError> {
        self.store.stage(
            self.key,
            &Stage {
                fence: self.fence,
                table,
                number: staged.map(|staged| staged.number),
                rows,
                bound: staged.map_or(&[], |staged| &staged.bound),
            },
        )
    }

    /// Take what the store answered of a write it kept.
    fn take(&mut self, written: Written) {
        self.version = written.version;
        self.bound = written.bound;
    }

    /// Why the store refuses `tables`.
    fn refusal(&self, tables: &[TableWrite<'_>]) -> TablesRefused {
        refusal(self.store.write(self.key, &self.write("refused", tables)))
    }

    /// Hold the store to `state` and `tables`, as every handle reads them.
    fn is(&self, harness: &impl TableHarness, state: &str, tables: &[TableRows], after: &str) {
        let expected = Loaded {
            stored: Stored {
                state: state.as_bytes().to_vec(),
                version: self.version,
                earliest_due: None,
            },
            tables: tables.to_vec(),
            bound: self.bound.clone(),
        };
        let another = harness.handle();
        assert_eq!(
            self.store.load(self.key).expect("a read"),
            Some(expected.clone()),
            "{after}"
        );
        assert_eq!(
            another.load(self.key).expect("a read"),
            Some(expected.clone()),
            "{after}, by another handle"
        );
        assert_eq!(
            another.get(self.key).expect("a read"),
            Some(expected.stored),
            "{after}, the state alone"
        );
    }
}

/// Why the store refused a write for its tables.
fn refusal(answer: Result<Written, WriteError>) -> TablesRefused {
    match answer {
        Err(refused) => refused_for(refused),
        Ok(_) => panic!("a write that should have been refused was answered {answer:?}"),
    }
}

/// What `refused` says of the tables it was refused for.
fn refused_for(refused: WriteError) -> TablesRefused {
    let WriteError::Failed(failure) = refused else {
        panic!("a refusal of the tables was answered {refused:?}");
    };
    assert_eq!(failure.kind(), FailureKind::Refused, "{failure}");
    failure
        .source()
        .and_then(|cause| cause.downcast_ref::<TablesRefused>())
        .cloned()
        .unwrap_or_else(|| panic!("a refusal of another kind: {failure}"))
}

/// A write moves the rows it names and no other: a value replaced keeps its place, a key removed and
/// put again is at its new one, and the rows of a table are read in the order of their places. A
/// table given whole is that and nothing it held before, and one that is dropped, or is left with no
/// row, is not read.
pub fn rows_are_kept_with_the_state_and_read_in_the_order_of_their_places(
    harness: &impl TableHarness,
) {
    let store = harness.handle();
    let mut held = Holding::of(&store, "k");
    // In no order of the keys: the places are what says it.
    let accounts = [row("c", 1, "one"), row("a", 2, "two"), row("b", 3, "three")];
    let names = [row("a", 1, "Ada")];
    held.keep(
        "one",
        &[whole("names", &names), whole("accounts", &accounts)],
    );
    let first = [read("accounts", &accounts), read("names", &names)];
    held.is(harness, "one", &first, "the first write");

    held.keep("two", &[]);
    held.is(harness, "two", &first, "a write that moves no row");

    let gone = keys(&["a"]);
    let put = [row("b", 3, "changed"), row("d", 4, "four")];
    held.keep("three", &[moved("accounts", 3, &gone, &put)]);
    held.is(
        harness,
        "three",
        &[
            read(
                "accounts",
                &[
                    row("c", 1, "one"),
                    row("b", 3, "changed"),
                    row("d", 4, "four"),
                ],
            ),
            read("names", &names),
        ],
        "a row removed, one replaced and one put",
    );

    held.keep("four", &[moved("accounts", 3, &[], &[row("c", 5, "one")])]);
    held.is(
        harness,
        "four",
        &[
            read(
                "accounts",
                &[
                    row("b", 3, "changed"),
                    row("d", 4, "four"),
                    row("c", 5, "one"),
                ],
            ),
            read("names", &names),
        ],
        "a key removed and put again, given as one row at its new place",
    );

    let never = keys(&["never"]);
    held.keep("five", &[moved("accounts", 3, &never, &[])]);
    held.is(
        harness,
        "five",
        &[
            read(
                "accounts",
                &[
                    row("b", 3, "changed"),
                    row("d", 4, "four"),
                    row("c", 5, "one"),
                ],
            ),
            read("names", &names),
        ],
        "a key removed that has no row",
    );

    let other = [row("z", 1, "last"), row("b", 2, "new")];
    held.keep("six", &[whole("accounts", &other), dropped("names")]);
    held.is(
        harness,
        "six",
        &[read("accounts", &other)],
        "a table given whole and one dropped",
    );

    let every = keys(&["z", "b"]);
    held.keep("seven", &[moved("accounts", 0, &every, &[])]);
    held.is(harness, "seven", &[], "a table left with no row");

    held.keep(
        "eight",
        &[moved("accounts", 1, &[], &[row("b", 3, "back")])],
    );
    held.is(
        harness,
        "eight",
        &[read("accounts", &[row("b", 3, "back")])],
        "a row put in a table that had none",
    );
    held.keep("nine", &[whole("accounts", &[]), dropped("never kept")]);
    held.is(harness, "nine", &[], "a table given whole with no row");
}

/// A sequence of numbers that look drawn, the same at every run.
struct Numbers(u64);

impl Numbers {
    /// The next, below `bound`.
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % bound
    }
}

/// After each write of a history of a few tables and a few keys, whatever it removed, replaced, put,
/// gave whole or dropped, every handle reads what the machine that made the write holds.
pub fn any_history_of_writes_leaves_the_rows_its_machine_holds(harness: &impl TableHarness) {
    const TABLES: [&str; 3] = ["accounts", "groups", "names"];
    let store = harness.handle();
    let mut held = Holding::of(&store, "k");
    let mut numbers = Numbers(0x9e37_79b9_7f4a_7c15);
    // What the machine holds: each table's rows by their keys.
    let mut machine: [BTreeMap<String, (u64, String)>; 3] = Default::default();
    let mut place = 0;
    for step in 0..120_u32 {
        let mut removals: [Vec<Vec<u8>>; 3] = Default::default();
        let mut puts: [Vec<TableRow>; 3] = Default::default();
        let mut changes = [0; 3];
        for (at, rows) in machine.iter_mut().enumerate() {
            // The first write of a session gives its tables whole.
            changes[at] = if step == 0 { 0 } else { numbers.below(6) };
            match changes[at] {
                0 => {
                    rows.clear();
                    for _ in 0..numbers.below(4) {
                        let key = format!("k{}", numbers.below(7));
                        place += 1;
                        rows.insert(key, (place, format!("whole {step}")));
                    }
                    puts[at].extend(
                        rows.iter()
                            .map(|(key, (place, value))| row(key, *place, value)),
                    );
                }
                1 => rows.clear(),
                2 => {}
                _ => {
                    for key in 0..7 {
                        let key = format!("k{key}");
                        match numbers.below(4) {
                            0 if rows.remove(&key).is_some() => {
                                removals[at].push(key.into_bytes());
                            }
                            1 => {
                                place += 1;
                                // A value replaced keeps its place, and a key put anew has one of
                                // its own.
                                let entry =
                                    rows.entry(key.clone()).or_insert((place, String::new()));
                                entry.1 = format!("put {step}");
                                puts[at].push(row(&key, entry.0, &entry.1));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        let writes: Vec<TableWrite<'_>> = TABLES
            .iter()
            .enumerate()
            .filter_map(|(at, table)| match changes[at] {
                0 => Some(whole(table, &puts[at])),
                1 => Some(dropped(table)),
                2 => None,
                _ => Some(moved(
                    table,
                    machine[at].len() as u64,
                    &removals[at],
                    &puts[at],
                )),
            })
            .collect();
        let state = format!("state {step}");
        held.keep(&state, &writes);
        let expected: Vec<TableRows> = TABLES
            .iter()
            .zip(&machine)
            .filter(|(_, rows)| !rows.is_empty())
            .map(|(table, rows)| {
                let mut rows: Vec<TableRow> = rows
                    .iter()
                    .map(|(key, (place, value))| row(key, *place, value))
                    .collect();
                rows.sort_by_key(|row| row.place);
                read(table, &rows)
            })
            .collect();
        held.is(harness, &state, &expected, &format!("write {step}"));
    }
}

/// A session kept whole is kept by its rows from one write on, which gives each table whole, and is
/// kept whole again from the write that drops them (ADR 0249, D5): between the two every handle
/// reads one form or the other.
pub fn a_session_changes_its_form_by_one_write(harness: &impl TableHarness) {
    let store = harness.handle();
    let mut held = Holding::of(&store, "k");
    held.keep("whole", &[]);
    held.is(harness, "whole", &[], "a session kept whole");
    assert_eq!(held.bound, b"", "nothing binds rows there are none of");

    let accounts = [row("a", 1, "one")];
    held.keep(
        "by rows",
        &[whole("accounts", &accounts), whole("names", &[])],
    );
    held.is(
        harness,
        "by rows",
        &[read("accounts", &accounts)],
        "the write that gives its tables whole",
    );
    held.keep("whole again", &[dropped("accounts"), dropped("names")]);
    held.is(harness, "whole again", &[], "the write that drops them");
    assert_eq!(held.bound, b"", "nothing binds rows there are none of");
}

/// A write the store refuses for its version or its fence, alone or as an item of a batch, leaves
/// every row as it was; the item beside it is kept, and so is the same change made from the
/// session's version under its fence.
pub fn a_refused_write_moves_no_row(harness: &impl TableHarness) {
    let store = harness.handle();
    let mut held = Holding::of(&store, "k");
    let accounts = [row("a", 1, "one"), row("b", 2, "two")];
    held.keep("one", &[whole("accounts", &accounts)]);
    let before = [read("accounts", &accounts)];
    let gone = keys(&["a"]);
    let put = [row("b", 2, "changed"), row("c", 3, "three")];
    let changes = [moved("accounts", 2, &gone, &put)];

    let stale = Write {
        expected_version: 0,
        tables: &[whole("accounts", &put)],
        ..held.write("stale", &[])
    };
    assert!(
        matches!(
            store.write("k", &stale),
            Err(WriteError::Conflict(Conflict::Version { .. }))
        ),
        "a write from a version another write came after"
    );
    held.is(harness, "one", &before, "a stale write");

    // The holder asks again, as a process that started again does: the first grant is fenced out.
    let taken = store
        .acquire("k", "a", LATEST_MOMENT, 0)
        .expect("a lease its owner asks for again");
    let fenced = held.write("fenced", &changes);
    assert!(
        matches!(
            store.write("k", &fenced),
            Err(WriteError::Conflict(Conflict::Fence { .. }))
        ),
        "a write under a fence another grant replaced"
    );
    held.is(harness, "one", &before, "a fenced write");

    let mut other = Holding::of(&store, "other");
    let others = [row("x", 1, "of the other")];
    let others_tables = [whole("accounts", &others)];
    let decided = store
        .write_many(&[
            Batched::Write {
                key: "k",
                write: fenced,
            },
            Batched::Write {
                key: "other",
                write: other.write("other", &others_tables),
            },
        ])
        .expect("a batch the store could make");
    assert!(
        matches!(decided[0], Err(WriteError::Conflict(_))),
        "an item under a fence another grant replaced"
    );
    let answered = match &decided[1] {
        Ok(Committed::Written(written)) => written.clone(),
        other => panic!("an item that should have been kept gave {other:?}"),
    };
    other.take(answered);
    held.is(harness, "one", &before, "a refused item");
    other.is(
        harness,
        "other",
        &[read("accounts", &others)],
        "a kept item",
    );

    held.fence = taken.fence;
    held.keep("two", &changes);
    held.is(
        harness,
        "two",
        &[read("accounts", &put)],
        "the same change under the lease held",
    );
}

/// A write whose tables say two things, or what the store cannot know, is refused as what it is and
/// writes nothing.
pub fn a_write_whose_tables_say_two_things_is_refused(harness: &impl TableHarness) {
    let store = harness.handle();
    let held = Holding::of(&store, "k");
    let one = [row("a", 1, "one")];
    let accounts = || "accounts".to_string();
    assert_eq!(
        held.refusal(&[moved("accounts", 1, &[], &one)]),
        TablesRefused::Unstarted { table: accounts() },
        "what moved in a table of a session that was never written"
    );
    assert_eq!(store.load("k").expect("a read"), None);

    let mut held = held;
    held.keep("one", &[whole("accounts", &one)]);
    let twice = [row("b", 2, "one"), row("b", 3, "two")];
    let a = keys(&["a"]);
    let b = keys(&["b"]);
    let put_b = [row("b", 2, "two")];
    for (said, tables, refused) in [
        (
            "a table twice",
            vec![
                moved("accounts", 1, &[], &one),
                moved("accounts", 1, &[], &one),
            ],
            TablesRefused::TableTwice { table: accounts() },
        ),
        (
            "a key put twice",
            vec![moved("accounts", 2, &[], &twice)],
            TablesRefused::KeyTwice { table: accounts() },
        ),
        (
            "a key removed and put",
            vec![moved("accounts", 2, &b, &put_b)],
            TablesRefused::KeyTwice { table: accounts() },
        ),
        (
            "a key twice in a table given whole",
            vec![whole("accounts", &twice)],
            TablesRefused::KeyTwice { table: accounts() },
        ),
        (
            "more rows than a table given whole has",
            vec![TableWrite {
                rows: 2,
                ..whole("accounts", &one)
            }],
            TablesRefused::Miscounted {
                table: accounts(),
                said: 2,
                held: 1,
            },
        ),
        (
            "rows of a table that is dropped",
            vec![TableWrite {
                rows: 1,
                ..dropped("accounts")
            }],
            TablesRefused::Miscounted {
                table: accounts(),
                said: 1,
                held: 0,
            },
        ),
    ] {
        // Beside a change that is right, of which nothing is kept either.
        let names = [row("a", 1, "Ada")];
        let mut given = vec![whole("names", &names)];
        given.extend(tables);
        assert_eq!(held.refusal(&given), refused, "{said}");
        held.is(harness, "one", &[read("accounts", &one)], said);
    }

    let removed = [moved("accounts", 0, &a, &[])];
    let removal = Write {
        change: Change::Remove,
        ..held.write("", &removed)
    };
    assert_eq!(
        refusal(store.write("k", &removal)),
        TablesRefused::Removal,
        "a removal that gives a table"
    );
    held.is(
        harness,
        "one",
        &[read("accounts", &one)],
        "a removal that gives a table",
    );
}

/// A write that fails at any point the harness can make its store fail at leaves neither its state
/// nor a row of it, for every handle opened after, and is kept once nothing fails.
pub fn one_write_keeps_the_state_and_its_rows_or_neither(harness: &impl TableHarness) {
    for (at, fault) in harness.faults().into_iter().enumerate() {
        let key = format!("k{at}");
        let store = harness.handle();
        let mut held = Holding::of(&store, &key);
        let accounts = [row("a", 1, "one"), row("b", 2, "two")];
        let names = [row("a", 1, "Ada")];
        let groups = [row("g", 1, "group")];
        held.keep(
            "one",
            &[
                whole("accounts", &accounts),
                whole("groups", &groups),
                whole("names", &names),
            ],
        );
        let before = [
            read("accounts", &accounts),
            read("groups", &groups),
            read("names", &names),
        ];
        // Every kind of row a write moves: one removed, one replaced, one put, a table given whole
        // over what it held, one that is new and one that is dropped.
        let gone = keys(&["a"]);
        let put = [row("b", 2, "changed"), row("c", 3, "three")];
        let regrouped = [row("h", 1, "another")];
        // Staged before the fault: it is the write that names the number whose parts are one.
        let members = [row("m", 1, "member")];
        let staged = held.stage("members", None, &members).expect("a piece");
        let changes = [
            moved("accounts", 2, &gone, &put),
            whole("groups", &regrouped),
            named("members", 1, &staged),
            whole("subjects", &names),
            dropped("names"),
        ];
        (fault.set)();
        assert!(
            matches!(
                store.write(&key, &held.write("through a fault", &changes)),
                Err(WriteError::Failed(_))
            ),
            "a write that fails at {} was answered otherwise",
            fault.at
        );
        (fault.clear)();
        held.is(harness, "one", &before, fault.at);
        held.keep("two", &changes);
        held.is(
            harness,
            "two",
            &[
                read("accounts", &put),
                read("groups", &regrouped),
                read("members", &members),
                read("subjects", &names),
            ],
            "the same write once nothing fails",
        );
    }
}

/// A table staged in pieces is the session's from the write that names its number on, and nothing of
/// it is before: a load answers the session as it was after every piece. Its rows are moved by later
/// writes as any table's are, a table that had rows has the staged ones alone, and letting go of what
/// no session names, a row at a time, takes none of them. Red if the pieces are put where the session
/// finds them, or if the rows of the table before are let go of with the number that replaced it.
pub fn a_table_staged_in_pieces_is_the_sessions_once_a_write_names_it(harness: &impl TableHarness) {
    let store = harness.handle();
    let mut held = Holding::of(&store, "k");
    held.keep("whole", &[]);
    let rows = [row("b", 1, "one"), row("a", 2, "two"), row("c", 3, "three")];
    let first = held
        .stage("accounts", None, &rows[..2])
        .expect("a first piece");
    held.is(harness, "whole", &[], "the first piece");
    let second = held
        .stage("accounts", Some(&first), &rows[2..])
        .expect("a second piece");
    assert_eq!(second.number, first.number, "the pieces are of one staging");
    held.is(harness, "whole", &[], "the last piece");
    held.keep("by rows", &[named("accounts", 3, &second)]);
    held.is(
        harness,
        "by rows",
        &[read("accounts", &rows)],
        "the write that names them",
    );
    let_go(&store, 0);
    held.is(
        harness,
        "by rows",
        &[read("accounts", &rows)],
        "what no session names was let go of",
    );

    let gone = keys(&["b"]);
    held.keep("moved", &[moved("accounts", 2, &gone, &[])]);
    // Staged over a table the session has, beside one written with the state.
    let others = [row("a", 1, "another"), row("d", 2, "four")];
    let staged = held
        .stage("accounts", None, &others)
        .expect("a staging of a table that has rows");
    assert_ne!(staged.number, second.number, "a number is given once");
    held.is(
        harness,
        "moved",
        &[read("accounts", &rows[1..])],
        "a staging of a table that has rows",
    );
    let names = [row("a", 1, "Ada")];
    held.keep(
        "replaced",
        &[named("accounts", 2, &staged), whole("names", &names)],
    );
    let every = [read("accounts", &others), read("names", &names)];
    held.is(harness, "replaced", &every, "the table replaced");
    let_go(&store, 0);
    held.is(harness, "replaced", &every, "the rows it had let go of");
}

/// A staging that was given up is let go of, and nothing more is put in it: one begun again, one
/// whose lease another grant replaced, which a piece is refused under, and one of a process that
/// stopped, whose lease ran out. One under way is let go of by nobody. The session stays as it was
/// through all of it. Red if a piece or the write that names it is judged by its number alone, or if
/// rows are let go of while their lease is held.
pub fn a_staging_given_up_is_let_go_of_and_its_next_piece_refused(harness: &impl TableHarness) {
    let store = harness.handle();
    let mut held = Holding::of(&store, "k");
    let accounts = [row("a", 1, "one")];
    held.keep("one", &[whole("accounts", &accounts)]);
    let before = [read("accounts", &accounts)];
    let rows = [row("b", 1, "two"), row("c", 2, "three")];
    let unstaged = TablesRefused::Unstaged {
        table: "accounts".to_string(),
    };

    let given_up = held.stage("accounts", None, &rows[..1]).expect("a piece");
    let again = held.stage("accounts", None, &rows[..1]).expect("a piece");
    assert_ne!(given_up.number, again.number, "a number is given once");
    let refused = held
        .stage("accounts", Some(&given_up), &rows[1..])
        .expect_err("a piece of the staging given up");
    assert_eq!(refused_for(refused), unstaged);
    assert_eq!(
        held.refusal(&[named("accounts", 1, &given_up)]),
        unstaged,
        "the write that would name it"
    );
    let_go(&store, 0);
    held.is(harness, "one", &before, "the staging given up let go of");
    let again = held
        .stage("accounts", Some(&again), &rows[1..])
        .expect("a piece of the staging under way");

    // The holder asks again, as a process that started again does: the first grant is fenced out.
    let taken = store
        .acquire("k", "a", 1_000, 0)
        .expect("a lease its owner asks for again");
    assert!(
        matches!(
            held.stage("accounts", Some(&again), &rows[1..]),
            Err(WriteError::Conflict(Conflict::Fence { .. }))
        ),
        "a piece under a fence another grant replaced"
    );
    held.fence = taken.fence;
    let refused = held
        .stage("accounts", Some(&again), &rows[1..])
        .expect_err("a piece of a staging another grant began");
    assert_eq!(refused_for(refused), unstaged);

    // A process stops in the middle, and another handle finds its staging once the lease ran out.
    let left = held.stage("accounts", None, &rows[..1]).expect("a piece");
    let another = harness.handle();
    let_go(&another, 999);
    let left = held
        .stage("accounts", Some(&left), &rows[1..])
        .expect("a piece of a staging whose lease is held");
    let_go(&another, 1_000);
    assert_eq!(
        held.refusal(&[named("accounts", 2, &left)]),
        unstaged,
        "its lease ran out"
    );
    held.is(harness, "one", &before, "every staging let go of");
}

/// A removal of a session removes every row of it and none of another session's: the same key
/// started again has no table until a write gives it one.
pub fn a_removal_takes_every_row_of_its_session_and_of_no_other(harness: &impl TableHarness) {
    let store = harness.handle();
    let mut held = Holding::of(&store, "k");
    // A key one longer than the other, so that a removal by what a key begins with is seen.
    let mut other = Holding::of(&store, "kk");
    let accounts = [row("a", 1, "one")];
    let names = [row("a", 1, "Ada")];
    let tables = [whole("accounts", &accounts), whole("names", &names)];
    held.keep("one", &tables);
    other.keep("one", &tables);
    let written = store
        .write(
            "k",
            &Write {
                bound: &held.bound,
                ..Write::delete(held.version, held.fence)
            },
        )
        .expect("a removal the store keeps");
    assert_eq!(
        (written.version, written.bound.as_slice()),
        (0, &b""[..]),
        "nothing binds the rows of a session that is gone"
    );
    held.take(written);
    assert_eq!(harness.handle().load("k").expect("a read"), None);
    let every = [read("accounts", &accounts), read("names", &names)];
    other.is(harness, "one", &every, "the removal of another session");

    held.keep("again", &[]);
    held.is(harness, "again", &[], "the key started again");
    let accounts = [row("b", 1, "of the second life")];
    held.keep("again by rows", &[whole("accounts", &accounts)]);
    held.is(
        harness,
        "again by rows",
        &[read("accounts", &accounts)],
        "the key started again by rows",
    );
}

/// Through `rooms` and `view`, two handles on one store, each of a machine of its own
/// ([`SessionStore::machine`], ADR 0114, D2), an equal key names two sessions, each with its own
/// rows, and the removal of one leaves the other's. Red if a store keeps a table by its session's
/// key alone.
pub fn a_session_of_another_machine_has_rows_of_its_own<S: SessionStore>(rooms: &S, view: &S) {
    let mut room = Holding::of(rooms, "k");
    let mut viewed = Holding::of(view, "k");
    let of_the_room = [row("a", 1, "of the room")];
    let of_the_view = [row("b", 1, "of the view")];
    room.keep("room", &[whole("rows", &of_the_room)]);
    viewed.keep("view", &[whole("rows", &of_the_view)]);
    let tables = |store: &S| {
        store
            .load("k")
            .expect("a read")
            .map_or_else(Vec::new, |loaded| loaded.tables)
    };
    assert_eq!(tables(rooms), [read("rows", &of_the_room)]);
    assert_eq!(tables(view), [read("rows", &of_the_view)]);
    rooms
        .delete("k", room.version, room.fence)
        .expect("a removal the store keeps");
    assert_eq!(rooms.load("k").expect("a read"), None);
    assert_eq!(tables(view), [read("rows", &of_the_view)]);
}

/// A load made while another handle writes answers the state and the rows of one write: never the
/// rows of one version with the state of another.
pub fn a_load_is_of_one_version(harness: &impl TableHarness) {
    const WRITES: u64 = 60;
    let store = harness.handle();
    let mut held = Holding::of(&store, "k");
    let stamped = |n: u64| {
        let value = n.to_string();
        [row("a", 1, &value), row("b", 2, &value)]
    };
    held.keep("0", &[whole("rows", &stamped(0))]);
    let reading = harness.handle();
    let (began, ended) = (Barrier::new(2), AtomicBool::new(false));
    thread::scope(|scope| {
        scope.spawn(|| {
            began.wait();
            while !ended.load(Ordering::Acquire) {
                let loaded = reading
                    .load("k")
                    .expect("a read")
                    .expect("a session that is held");
                let state = &loaded.stored.state;
                for table in &loaded.tables {
                    for each in &table.rows {
                        assert_eq!(
                            &each.value, state,
                            "a row of another version than the state's: {loaded:?}"
                        );
                    }
                }
            }
        });
        let _writes = Ended(&ended);
        began.wait();
        for n in 1..=WRITES {
            // The number of rows moves with the version too: a third row at every other write.
            let mut put = stamped(n).to_vec();
            let mut gone = Vec::new();
            if n & 1 == 0 {
                put.push(row("c", 3, &n.to_string()));
            } else {
                gone = keys(&["c"]);
            }
            let rows = put.len() as u64;
            held.keep(&n.to_string(), &[moved("rows", rows, &gone, &put)]);
        }
    });
}

/// Says that the writes a reader reads beside have ended, however they did, so that it ends too.
struct Ended<'a>(&'a AtomicBool);

impl Drop for Ended<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// The rows of a table are read by their keys, in the order asked and none for a key that has no
/// row, and every row of a session a page at a time, once each, table after table in the order of
/// their names.
pub fn rows_are_read_by_their_keys_and_a_page_at_a_time(harness: &impl TableHarness) {
    let store = harness.handle();
    let mut held = Holding::of(&store, "k");
    let accounts: Vec<TableRow> = (0..7)
        .map(|n| row(&format!("a{n}"), 10 - n, "account"))
        .collect();
    let names = [row("a0", 1, "Ada"), row("", 2, "the empty key")];
    held.keep(
        "one",
        &[whole("accounts", &accounts), whole("names", &names)],
    );
    let mut other = Holding::of(&store, "kk");
    other.keep("one", &[whole("accounts", &[row("x", 1, "another's")])]);

    let of = |table: &str, asked: &[&str]| {
        store
            .rows_of("k", table, &keys(asked))
            .expect("a read of rows by their keys")
    };
    assert_eq!(
        of("accounts", &["a3", "x", "a0"]),
        [Some(accounts[3].clone()), None, Some(accounts[0].clone())]
    );
    assert_eq!(of("names", &["a1", ""]), [None, Some(names[1].clone())]);
    let none: [Option<TableRow>; 1] = [None];
    assert_eq!(of("groups", &["a0"]), none, "a table that has no row");
    assert!(of("accounts", &[]).is_empty(), "no key asked for");

    for limit in [1, 3, 100] {
        let mut read_so_far: Vec<TableRows> = Vec::new();
        let mut after: Option<(String, Vec<u8>)> = None;
        loop {
            let from = after
                .as_ref()
                .map(|(table, key)| (table.as_str(), key.as_slice()));
            let page = store.rows_after("k", from, limit).expect("a page of rows");
            let count: usize = page.iter().map(|table| table.rows.len()).sum();
            assert!(count <= limit, "{count} rows in a page of {limit}");
            let Some(last) = page
                .last()
                .and_then(|table| Some((table.table.clone(), table.rows.last()?.key.clone())))
            else {
                assert_eq!(count, 0, "a page that ends in no row holds none");
                break;
            };
            after = Some(last);
            for table in page {
                match read_so_far.last_mut() {
                    Some(before) if before.table == table.table => before.rows.extend(table.rows),
                    _ => read_so_far.push(table),
                }
            }
        }
        // Within a table the order is the store's own.
        for table in &mut read_so_far {
            table.rows.sort_by_key(|row| row.place);
        }
        let mut in_place = accounts.clone();
        in_place.sort_by_key(|row| row.place);
        assert_eq!(
            read_so_far,
            [read("accounts", &in_place), read("names", &names)],
            "every row once, in pages of {limit}"
        );
    }
}
