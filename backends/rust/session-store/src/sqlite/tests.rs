// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the SQLite store does with its connections, which the kits every store is held to do not
//! see: they ask what a call answers, and not what it waits for. The session contract and the
//! key-value one share the names `get` and `put`, so each call of either names its contract.

use std::path::PathBuf;
use std::time::Instant;

use rusqlite::{ErrorCode, Transaction, TransactionBehavior};

use super::processes::WRITTEN_BACK_AT;
use super::*;
use crate::tables::TableWrite;

#[path = "../../tests/common/mod.rs"]
mod common;

use common::Scratch;

/// Longer than any test here takes, so that a call that waits for its bound is seen to wait.
const LONG: Duration = Duration::from_secs(30);

/// A store in a file of its own that holds the session `k`, with the version and the lease of it.
fn holding_one(scratch: &Scratch) -> (SqliteStore, u64, Lease) {
    let store = SqliteStore::open_with_busy_timeout(scratch.database(), LONG).expect("the store");
    let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
    let version = SessionStore::put(&store, "k", b"before", Some(100), 0, lease.fence)
        .expect("the first write");
    (store, version, lease)
}

/// The database's write lock, had by `connection`, which takes no turn: another program's.
fn holding(connection: &mut Connection) -> Transaction<'_> {
    connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .expect("the write lock")
}

/// The file the processes of the store in `scratch` take turns by.
fn file_of_turns(scratch: &Scratch) -> PathBuf {
    scratch.path().join("sessions.db-turns")
}

/// Whether a call of a store in `scratch` has the turn now.
fn the_turn_is_had(scratch: &Scratch) -> bool {
    let looks = Connection::open(file_of_turns(scratch)).expect("the file of turns");
    looks
        .busy_timeout(Duration::ZERO)
        .expect("a look that waits for nothing");
    let looked = Transaction::new_unchecked(&looks, TransactionBehavior::Immediate);
    match looked {
        Ok(_) => false,
        Err(error) if error.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => true,
        Err(error) => panic!("the turn could not be looked at: {error}"),
    }
}

/// How the commits of the connection `transaction` is on sync the log: 2 is FULL and 1 NORMAL.
fn synchronous(transaction: &Transaction<'_>) -> i64 {
    transaction
        .pragma_query_value(None, "synchronous", |row| row.get(0))
        .expect("the setting")
}

/// The commit of a piece does not sync the log, and that of any write after it does, whichever way the
/// piece ended (docs/adr/0249, D10): it was kept, it was refused, or its thread panicked. What a
/// write's commit syncs by is read inside its transaction, where SQLite lets nobody change it. Red if
/// the setting is put back where a piece succeeds and nowhere else.
#[test]
fn a_write_after_a_piece_syncs_the_log_however_the_piece_ended() {
    let scratch = Scratch::new("sync");
    let (store, _, lease) = holding_one(&scratch);
    let synced = |after: &str| {
        let mut writing = store.writing().expect("a turn");
        let transaction = begin(&mut writing).expect("a transaction");
        assert_eq!(synchronous(&transaction), 2, "a write {after}");
    };
    let piece = |fence, number| {
        let row = TableRow {
            key: b"a".to_vec(),
            place: 1,
            value: b"one".to_vec(),
        };
        store.stage(
            "k",
            &Stage {
                fence,
                table: "accounts",
                number,
                rows: &[row],
                bound: &[],
            },
        )
    };
    synced("before any piece");
    piece(lease.fence, None).expect("a piece");
    synced("after a piece that was kept");
    piece(lease.fence + 1, None).expect_err("a piece under no lease");
    synced("after a piece that was refused");
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut writing = store.writing().expect("a turn");
        let left = writing.turn.left();
        let mut unsynced = writing.file.unsynced().expect("the log");
        let transaction = unsynced.begin(left).expect("a transaction");
        assert_eq!(synchronous(&transaction), 1, "a piece");
        panic!("in the middle of a piece");
    }));
    let said = panicked.expect_err("a panic");
    assert_eq!(
        said.downcast_ref::<&str>(),
        Some(&"in the middle of a piece")
    );
    synced("after a piece whose thread panicked");
}

/// What a piece leaves unsynced rests on the log being one file, so in another journal mode a piece
/// syncs as every write does. Red if the journal mode is not asked for.
#[test]
fn a_piece_syncs_where_the_database_keeps_no_log() {
    let scratch = Scratch::new("no-log");
    let database = Connection::open(scratch.path().join("other.db")).expect("a database");
    let mut file =
        SharedFile::of(database, &scratch.path().join("other.db")).expect("its file of turns");
    file.database
        .pragma_update(None, "synchronous", "FULL")
        .expect("the setting");
    let mut unsynced = file.unsynced().expect("the journal mode");
    let transaction = unsynced.begin(LONG).expect("a transaction");
    assert_eq!(synchronous(&transaction), 2);
}

/// Rows no session names are deleted from the file, and the numbers they were under with them, at
/// most as many to a call as it is told; and with none left a call asks for no turn. Red if a table
/// taken from its session stays in the file.
#[test]
fn rows_no_session_names_leave_the_file_a_piece_at_a_time() {
    let scratch = Scratch::new("let-go");
    let (store, version, lease) = holding_one(&scratch);
    let rows: Vec<TableRow> = (0..5)
        .map(|place| TableRow {
            key: vec![place],
            place: place.into(),
            value: b"one".to_vec(),
        })
        .collect();
    let tables = [TableWrite {
        table: "accounts",
        rows: 5,
        change: TableChange::Whole { rows: &rows },
    }];
    let written = SessionStore::write(
        &store,
        "k",
        &Write {
            tables: &tables,
            ..Write::put(b"by rows", None, version, lease.fence)
        },
    )
    .expect("a write by rows");
    let held = || -> (i64, i64) {
        store
            .reading()
            .expect("a read")
            .query_row(
                "SELECT (SELECT count(*) FROM session_rows), \
                 (SELECT count(*) FROM session_tables)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("the counts")
    };
    assert!(!store.let_go(0, 2).expect("nothing to let go of"));
    assert_eq!(held(), (5, 1), "the rows of a session");
    SessionStore::write(&store, "k", &Write::delete(written.version, lease.fence))
        .expect("the removal");
    assert_eq!(held(), (5, 1), "they are left where they are");
    for expected in [(3, 1), (1, 1)] {
        assert!(store.let_go(0, 2).expect("a piece"));
        assert_eq!(held(), expected);
    }
    assert!(!store.let_go(0, 2).expect("the last piece"));
    assert_eq!(held(), (0, 0));
    let _turn = store.writing().expect("the turn");
    assert!(!store.let_go(0, 2).expect("an answer without a turn"));
}

/// `count` rows of a table, from `first` on, each of a kilobyte.
fn kilobytes(first: u64, count: u64) -> Vec<TableRow> {
    (first..first + count)
        .map(|place| TableRow {
            key: place.to_be_bytes().to_vec(),
            place,
            value: vec![7; 1_000],
        })
        .collect()
}

/// The pages the log of the store in `scratch` is given while `rows` are staged as the table
/// `accounts` of the session `k`, a hundred to a piece. The log is not written back meanwhile, so that
/// every page a commit wrote stands in it.
fn pages_logged(scratch: &Scratch, store: &SqliteStore, fence: u64, rows: &[TableRow]) -> u64 {
    store
        .writer
        .file
        .lock()
        .expect("the connection that writes")
        .log
        .due
        .set(u32::MAX);
    let log = scratch.path().join("sessions.db-wal");
    let length = || std::fs::metadata(&log).expect("the log").len();
    let before = length();
    let mut number = None;
    for rows in rows.chunks(100) {
        let staged = store.stage(
            "k",
            &Stage {
                fence,
                table: "accounts",
                number,
                rows,
                bound: &[],
            },
        );
        number = Some(staged.expect("a piece").number);
    }
    // A page of the log stands after 24 bytes of its own.
    (length() - before) / (4_096 + 24)
}

/// docs/adr/0249, D10: the rows of a table come in the order of the map, which is none of their keys,
/// and the index they are found by is of the keys. So a piece of a table that is staged as it comes
/// writes most pages of the index again, and one arranged beforehand the last alone. Red if the store
/// leaves the rows as they come, or arranges them by anything but what it finds them by.
///
/// Less than half, and no figure of one build of SQLite: a piece writes the pages its rows fill
/// either way, and only those of the index it opens again are saved. 466 pages for 1,551 were seen.
#[test]
fn a_table_is_staged_by_its_keys_with_less_than_half_the_pages() {
    // The keys in an order of no kind: 7919 has no divisor in common with 4096.
    let given: Vec<TableRow> = (0..4_096_u64)
        .map(|place| TableRow {
            key: format!("{:064}", (place * 7_919) % 4_096).into_bytes(),
            place,
            value: vec![7; 16],
        })
        .collect();
    let mut pages = Vec::new();
    for arranged in [false, true] {
        let scratch = Scratch::new(if arranged { "arranged" } else { "as-given" });
        let (store, _, lease) = holding_one(&scratch);
        let mut rows = given.clone();
        if arranged {
            store.arrange("k", "accounts", &mut rows);
        }
        pages.push(pages_logged(&scratch, &store, lease.fence, &rows));
    }
    assert!(
        pages[0] > 2 * pages[1],
        "{} pages as the rows are given, {} arranged",
        pages[0],
        pages[1]
    );
}

/// Write the session `k` once more: some hundred pages, of which few are the database's for the first
/// time.
fn write_a_hundred_pages(store: &SqliteStore, version: u64, fence: u64) -> Result<u64, WriteError> {
    SessionStore::put(store, "k", &[7; 400_000], None, version, fence)
}

/// How many pages the log of `store` had at its last commit, and how many it has when it is to be
/// written back.
fn log_of(store: &SqliteStore) -> (u32, u32) {
    let file = store
        .writer
        .file
        .lock()
        .expect("the connection that writes");
    (file.log.pages.get(), file.log.due.get())
}

/// The log is written back by a write that has the database's write lock and by nothing else
/// (docs/adr/0248, D8): not by a commit, which has let go of it, nor by a write that waits for it, nor
/// by a connection on its own account. SQLite before 3.51.3 loses a commit where a log is written back
/// beside the write of another process. Red if a connection is left the setting it is opened with.
#[test]
fn the_log_is_written_back_by_a_write_that_has_the_database_and_by_nothing_else() {
    const BOUND: Duration = Duration::from_millis(300);
    let scratch = Scratch::new("written-back");
    let store = SqliteStore::open_with_busy_timeout(scratch.database(), BOUND).expect("the store");
    let lease = store.acquire("k", "a", 1_000, 0).expect("a lease");
    {
        let file = store
            .writer
            .file
            .lock()
            .expect("the connection that writes");
        let reading = store.reading.lock().expect("the connection that reads");
        for connection in [&file.database, &file.writes_back, &reading] {
            let pages: u32 = connection
                .pragma_query_value(None, "wal_autocheckpoint", |row| row.get(0))
                .expect("the setting");
            assert_eq!(pages, 0, "a connection that writes the log back by itself");
        }
    }
    let database = || {
        let held = std::fs::metadata(scratch.database()).expect("the database");
        held.len()
    };
    let before = database();
    let mut version = 0;
    while log_of(&store).0 < WRITTEN_BACK_AT {
        version = write_a_hundred_pages(&store, version, lease.fence).expect("a write");
        assert_eq!(database(), before, "a commit wrote the log back");
    }
    let mut other = Connection::open(scratch.database()).expect("another process's connection");
    let held = holding(&mut other);
    write_a_hundred_pages(&store, version, lease.fence).expect_err("a write without the database");
    assert_eq!(database(), before, "a write that waited wrote the log back");
    held.rollback().expect("the database let go of");

    write_a_hundred_pages(&store, version, lease.fence).expect("the write that writes it back");
    assert!(database() > before, "the log was not written back");
    let (pages, due) = log_of(&store);
    assert!(
        pages < WRITTEN_BACK_AT / 2 && due == WRITTEN_BACK_AT,
        "the log did not start again: {pages} pages, due at {due}"
    );
    let kept = store.load("k").expect("a read").expect("the session");
    assert_eq!(kept.stored.state, [7; 400_000]);
}

/// A reader that stands keeps the log from starting again, so it grows; and the writes meanwhile try to
/// write it back once for as many pages as it grew by, and not each of them. Once the reader is gone
/// it starts again within as many (docs/adr/0248, D8). Red if a log that was not written back whole is
/// due at the next write.
#[test]
fn a_log_a_reader_stands_in_is_tried_again_once_it_grew_as_much() {
    let scratch = Scratch::new("a-reader-stands");
    let (store, mut version, lease) = holding_one(&scratch);
    let reader = Connection::open(scratch.database()).expect("a reader");
    reader
        .execute_batch("BEGIN; SELECT count(*) FROM leases;")
        .expect("a read that stands");
    let mut tried = vec![log_of(&store).1];
    while log_of(&store).0 < 3 * WRITTEN_BACK_AT {
        version = write_a_hundred_pages(&store, version, lease.fence).expect("a write");
        let due = log_of(&store).1;
        if tried.last() != Some(&due) {
            tried.push(due);
        }
    }
    assert!(tried.len() >= 3, "{tried:?}");
    assert!(
        tried
            .windows(2)
            .all(|two| two[1] >= two[0] + WRITTEN_BACK_AT),
        "due at {tried:?}"
    );

    reader.execute_batch("ROLLBACK").expect("the reader's end");
    let grown = log_of(&store).0 + 2 * WRITTEN_BACK_AT;
    while log_of(&store).0 >= WRITTEN_BACK_AT {
        version = write_a_hundred_pages(&store, version, lease.fence).expect("a write");
        assert!(log_of(&store).0 < grown, "the log did not start again");
    }
    assert_eq!(log_of(&store).1, WRITTEN_BACK_AT);
}

/// Leave the file of `store` room for `more` pages past those it has.
fn leave_pages(store: &SqliteStore, more: i64) {
    let file = store
        .writer
        .file
        .lock()
        .expect("the connection that writes");
    let has: i64 = file
        .database
        .pragma_query_value(None, "page_count", |row| row.get(0))
        .expect("the pages it has");
    let bound: i64 = file
        .database
        .pragma_update_and_check(None, "max_page_count", has + more, |row| row.get(0))
        .expect("a bound on the file");
    assert_eq!(bound, has + more);
}

/// Let go of whatever no session names, though the lease of the session is held all along; how many
/// rows the file is left with.
fn left_after_letting_go(store: &SqliteStore) -> i64 {
    while store.let_go(0, 64).expect("rows let go of in a full file") {}
    store
        .reading()
        .expect("a read")
        .query_row("SELECT count(*) FROM session_rows", [], |row| row.get(0))
        .expect("the count")
}

/// A medium that has no room for a piece leaves the session as it was, says so, and is given back
/// the room of the pieces before it at once, while the lease is still held (docs/adr/0249, D10):
/// the next staging needs it. Red if the staging stands until the table is staged again, which
/// gives it up in the transaction that finds no room.
#[test]
fn a_file_that_runs_full_at_a_piece_is_given_the_room_of_those_before_it() {
    let scratch = Scratch::new("full-at-a-piece");
    let (store, version, lease) = holding_one(&scratch);
    leave_pages(&store, 100);
    let mut number = None;
    let mut pieces = 0;
    let error = loop {
        let staged = store.stage(
            "k",
            &Stage {
                fence: lease.fence,
                table: "accounts",
                number,
                rows: &kilobytes(pieces * 32, 32),
                bound: &[],
            },
        );
        match staged {
            Ok(staged) => {
                number = Some(staged.number);
                pieces += 1;
            }
            Err(error) => break error,
        }
        assert!(pieces < 100, "a file of a bounded size took every piece");
    };
    assert!(pieces > 3, "it ran full at the piece {pieces}");
    let WriteError::Failed(failure) = error else {
        panic!("a full medium is no conflict: {error}");
    };
    assert_eq!(failure.kind(), FailureKind::Away);
    assert!(failure.to_string().contains("full"), "{failure}");

    let kept = store.load("k").expect("a read").expect("the session");
    assert_eq!(kept.stored.state, b"before");
    assert_eq!(kept.stored.version, version);
    assert!(kept.tables.is_empty());

    assert_eq!(left_after_letting_go(&store), 0);
    // Half as many find the room again: how full SQLite makes the pages it uses again is its own.
    let mut number = None;
    for piece in 0..pieces / 2 {
        let staged = store.stage(
            "k",
            &Stage {
                fence: lease.fence,
                table: "accounts",
                number,
                rows: &kilobytes(piece * 32, 32),
                bound: &[],
            },
        );
        number = Some(staged.expect("a piece there was room for").number);
    }
}

/// As at a piece, so at the write that names the rows, alone and with others in one commit: the
/// session stays as it was, and what was staged for the write is let go of. The write beside it in
/// the commit is told of the medium too, or is kept. Red if either way of writing leaves what it
/// had been given staged.
#[test]
fn a_file_that_runs_full_at_the_write_that_names_rows_is_given_their_room() {
    let scratch = Scratch::new("full-at-the-name");
    let (store, version, lease) = holding_one(&scratch);
    leave_pages(&store, 100);
    let more = kilobytes(0, 200);
    for together in [false, true] {
        let staged = store
            .stage(
                "k",
                &Stage {
                    fence: lease.fence,
                    table: "accounts",
                    number: None,
                    rows: &kilobytes(0, 200),
                    bound: &[],
                },
            )
            .expect("a piece there is room for");
        let tables = [
            TableWrite {
                table: "accounts",
                rows: 200,
                change: TableChange::Staged {
                    number: staged.number,
                    bound: &[],
                },
            },
            TableWrite {
                table: "groups",
                rows: 200,
                change: TableChange::Whole { rows: &more },
            },
        ];
        let write = Write {
            tables: &tables,
            ..Write::put(b"by rows", None, version, lease.fence)
        };
        let said = if together {
            match store.write_many(&[Batched::Write { key: "k", write }]) {
                Ok(decided) => {
                    let [Err(error)] = decided.as_slice() else {
                        panic!("a full medium took the write");
                    };
                    error.to_string()
                }
                Err(failure) => failure.to_string(),
            }
        } else {
            SessionStore::write(&store, "k", &write)
                .expect_err("a full medium took the write")
                .to_string()
        };
        assert!(said.contains("full"), "{said}");
        let kept = store.load("k").expect("a read").expect("the session");
        assert_eq!(kept.stored.state, b"before");
        assert_eq!(left_after_letting_go(&store), 0, "together: {together}");
    }
}

/// Whether rows are to be deleted is asked again and again by every host, so it is answered by the
/// numbers no session names and never by a look at every table. Red if a condition is not said in
/// the words of the index, which SQLite then leaves aside.
#[test]
fn the_rows_to_delete_are_found_by_an_index() {
    let scratch = Scratch::new("unnamed-plan");
    let (store, ..) = holding_one(&scratch);
    let connection = store.reading().expect("a read");
    let mut statement = connection
        .prepare(&format!("EXPLAIN QUERY PLAN {}", unnamed_query()))
        .expect("the statement");
    let steps: Vec<String> = statement
        .query_map((0_u64,), |row| row.get(3))
        .expect("the plan")
        .collect::<rusqlite::Result<_>>()
        .expect("its steps");
    let looks: Vec<&String> = steps
        .iter()
        .filter(|step| step.contains("session_tables"))
        .collect();
    assert_eq!(looks.len(), 2, "{steps:?}");
    for look in looks {
        assert!(look.contains("session_tables_unnamed"), "{steps:?}");
    }
}

/// Every read is answered while a write of this process waits for a write of another
/// (docs/adr/0248, D1). Red while reads and writes share a connection: the read then waits for the
/// write, and the write is over when it answers.
#[test]
fn a_read_waits_for_no_write() {
    let scratch = Scratch::new("reads-beside-a-write");
    let (store, version, lease) = holding_one(&scratch);
    let mut other = Connection::open(scratch.database()).expect("another process's connection");
    let held = holding(&mut other);

    std::thread::scope(|scope| {
        let writer =
            scope.spawn(|| SessionStore::put(&store, "k", b"after", None, version, lease.fence));
        // The write holds the connection it is made on from before it waits for the lock.
        while store.writer.file.try_lock().is_ok() {
            std::thread::yield_now();
        }
        let read = SessionStore::get(&store, "k")
            .expect("a read")
            .expect("the session");
        let due = store.due_before(100, 10).expect("a listing");
        assert!(!writer.is_finished(), "the read waited for the write");
        assert_eq!((read.version, due.len()), (version, 1));

        held.rollback().expect("letting the write lock go");
        let after = writer.join().expect("no panic").expect("the write");
        assert_eq!(
            SessionStore::get(&store, "k")
                .expect("a read")
                .map(|read| read.version),
            Some(after),
            "a read begun after a write answered sees it"
        );
    });
}

/// Three writes at once while another process holds the write lock: each says that it failed within
/// the one bound it was given. Red if what it waited for the writes before it is not counted: the
/// last would wait three bounds.
#[test]
fn a_write_waits_once_however_many_wait_before_it() {
    const BOUND: Duration = Duration::from_secs(1);
    let scratch = Scratch::new("one-bound");
    let store = SqliteStore::open_with_busy_timeout(scratch.database(), BOUND).expect("the store");
    let mut other = Connection::open(scratch.database()).expect("another process's connection");
    let _held = holding(&mut other);

    let waited = std::thread::scope(|scope| {
        let write = |key: &'static str| {
            let store = &store;
            scope.spawn(move || {
                let asked = std::time::Instant::now();
                let refused = store
                    .acquire(key, "a", 1_000, 0)
                    .expect_err("a locked store");
                assert!(matches!(refused, AcquireError::Failed(_)), "{refused:?}");
                asked.elapsed()
            })
        };
        // All three are asked for before the first is waited for.
        ["a", "b", "c"]
            .map(write)
            .map(|write| write.join().expect("no panic"))
    });
    assert!(
        waited.iter().all(|waited| *waited < BOUND * 2),
        "{waited:?} for a bound of {BOUND:?}"
    );
}

/// A transaction of renewals that fails renews none of its leases, the ones it had come to before the
/// failure included (docs/adr/0248, D3), so a holder that was told so is right about each: another
/// process may take every key when it could have. Red if the renewals made before the failure are
/// kept.
#[test]
fn a_transaction_of_renewals_that_fails_moves_none() {
    let scratch = Scratch::new("renewals-of-one-transaction");
    let store = SqliteStore::open_with_busy_timeout(scratch.database(), LONG).expect("the store");
    let held = ["a", "b"].map(|key| HeldLease {
        key,
        fence: store.acquire(key, "one", 100, 0).expect("a lease").fence,
    });
    // The renewal of the second lease needs more pages than the store's connection may add.
    Connection::open(scratch.database())
        .expect("another connection")
        .execute_batch(
            "CREATE TABLE filling (bytes BLOB); \
             CREATE TRIGGER fails BEFORE UPDATE ON leases WHEN NEW.session = 'b' \
             BEGIN INSERT INTO filling VALUES (zeroblob(1000000)); END",
        )
        .expect("a second lease that needs room");
    let pages: i64 = store
        .writer
        .file
        .lock()
        .expect("the connection that writes")
        .database
        .pragma_update_and_check(None, "max_page_count", 1, |row| row.get(0))
        .expect("no page past those the file has");
    assert!(pages > 1, "the bound is what the file holds");
    let failure = store
        .renew_many(&held, 100, 50)
        .expect_err("a transaction whose medium was full at its second lease");
    assert_eq!(failure.kind(), FailureKind::Away, "{failure}");
    for key in ["a", "b"] {
        store
            .acquire(key, "another", 100, 100)
            .expect("a lease that runs out when it would have");
    }
}

/// A renewal SQLite refuses is answered refused alone, as one that is lost is (docs/adr/0248, D4),
/// so that a lease whose row cannot be written costs no other session its key. Red if its failure
/// ends the transaction, as that of a medium does.
#[test]
fn a_renewal_that_is_refused_leaves_the_others_renewed() {
    let scratch = Scratch::new("one-renewal-refused");
    let store = SqliteStore::open_with_busy_timeout(scratch.database(), LONG).expect("the store");
    let held = ["a", "b", "c"].map(|key| HeldLease {
        key,
        fence: store.acquire(key, "one", 100, 0).expect("a lease").fence,
    });
    Connection::open(scratch.database())
        .expect("another connection")
        .execute_batch(
            "CREATE TRIGGER fails BEFORE UPDATE ON leases WHEN NEW.session = 'b' \
             BEGIN SELECT RAISE(ABORT, 'not this one'); END",
        )
        .expect("a lease the database does not take");
    let decided = store
        .renew_many(&held, 100, 50)
        .expect("a transaction that was made");
    let ends: Vec<Result<u64, FailureKind>> = decided
        .into_iter()
        .map(|decided| match decided {
            Ok(lease) => Ok(lease.expires_ms),
            Err(LeaseError::Failed(failure)) => Err(failure.kind()),
            Err(LeaseError::Lost(lost)) => panic!("a lease that is held was lost: {lost:?}"),
        })
        .collect();
    assert_eq!(ends, [Ok(150), Err(FailureKind::Refused), Ok(150)]);
    let held_still = store.acquire("a", "another", 100, 149);
    assert!(
        matches!(held_still, Err(AcquireError::Held(_))),
        "{held_still:?}"
    );
}

/// A release SQLite refuses is answered refused alone, and the others of its transaction are given up
/// (docs/adr/0248, D6), so that one lease whose row cannot be written keeps no other key from the
/// next process. Red if its failure ends the transaction.
#[test]
fn a_release_that_is_refused_leaves_the_others_given_up() {
    let scratch = Scratch::new("one-release-refused");
    let store = SqliteStore::open_with_busy_timeout(scratch.database(), LONG).expect("the store");
    let held = ["a", "b", "c"].map(|key| HeldLease {
        key,
        fence: store.acquire(key, "one", 100, 0).expect("a lease").fence,
    });
    Connection::open(scratch.database())
        .expect("another connection")
        .execute_batch(
            "CREATE TRIGGER fails BEFORE DELETE ON leases WHEN OLD.session = 'b' \
             BEGIN SELECT RAISE(ABORT, 'not this one'); END",
        )
        .expect("a lease the database does not let go of");
    let decided: Vec<Result<(), FailureKind>> = store
        .release_many(&held)
        .expect("a transaction that was made")
        .into_iter()
        .map(|decided| match decided {
            Ok(()) => Ok(()),
            Err(LeaseError::Failed(failure)) => Err(failure.kind()),
            Err(LeaseError::Lost(lost)) => panic!("a lease that is held was lost: {lost:?}"),
        })
        .collect();
    assert_eq!(decided, [Ok(()), Err(FailureKind::Refused), Ok(())]);
    for (key, free) in [("a", true), ("b", false), ("c", true)] {
        assert_eq!(
            store.acquire(key, "another", 100, 50).is_ok(),
            free,
            "{key}"
        );
    }
}

/// A failure says whether the store was away, so that whoever has more to ask for ends there, or
/// refused this call alone (docs/adr/0248, D4): a lock another process holds, a turn that did not
/// come and a file that may not be written are of the first kind, and a statement SQLite does not
/// take and a row that cannot be read of the second. Red if either is told as the other.
#[test]
fn a_failure_says_whether_the_store_was_away_or_refused_the_call() {
    const BOUND: Duration = Duration::from_millis(50);
    let scratch = Scratch::new("two-kinds");
    let store = SqliteStore::open_with_busy_timeout(scratch.database(), BOUND).expect("the store");
    let fence = store.acquire("k", "a", 1_000, 0).expect("a lease").fence;
    let version = SessionStore::put(&store, "k", b"before", None, 0, fence).expect("a write");
    let written = || match SessionStore::put(&store, "k", b"after", None, version, fence) {
        Err(WriteError::Failed(failure)) => failure.kind(),
        other => panic!("a write that fails gave {other:?}"),
    };
    let mut other = Connection::open(scratch.database()).expect("another connection");

    let lock = holding(&mut other);
    assert_eq!(written(), FailureKind::Away, "another holds the lock");
    lock.rollback().expect("letting the write lock go");

    let turn = store.writing().expect("a turn");
    assert_eq!(written(), FailureKind::Away, "another has the turn");
    turn.file
        .database
        .pragma_update(None, "query_only", "ON")
        .expect("a connection that writes nothing");
    drop(turn);
    assert_eq!(written(), FailureKind::Away, "the file may not be written");
    store
        .writing()
        .expect("a turn")
        .file
        .database
        .pragma_update(None, "query_only", "OFF")
        .expect("a connection that writes again");

    other
        .execute_batch(
            "CREATE TRIGGER fails BEFORE INSERT ON sessions \
             BEGIN SELECT RAISE(ABORT, 'not this one'); END",
        )
        .expect("a session the database does not take");
    assert_eq!(written(), FailureKind::Refused, "SQLite refuses the state");
    other
        .execute_batch("DROP TRIGGER fails; UPDATE sessions SET version = -1")
        .expect("a row no build of this store writes");
    let unread = SessionStore::get(&store, "k").expect_err("a version below zero");
    assert_eq!(unread.kind(), FailureKind::Refused, "{unread}");
}

/// A read is of one commit however many statements it makes: one made in between, by another
/// connection as well as by this process's, is not seen by its later statements. Red if a read is
/// no transaction.
#[test]
fn a_read_is_of_one_commit() {
    let scratch = Scratch::new("one-commit");
    let (store, version, lease) = holding_one(&scratch);
    let read = store.reading().expect("a read");
    assert_eq!(version_of(&read, "", "k").expect("a version"), version);
    let after = SessionStore::put(&store, "k", b"after", None, version, lease.fence)
        .expect("a write while a read is open");
    assert_ne!(after, version);
    assert_eq!(version_of(&read, "", "k").expect("a version"), version);
    drop(read);
    let next = store.reading().expect("the next read");
    assert_eq!(version_of(&next, "", "k").expect("a version"), after);
}

/// SQLite refuses a write on the connection the reads are made on, so a call that writes there is
/// found by its own test.
#[test]
fn nothing_is_written_on_the_connection_that_reads() {
    let scratch = Scratch::new("reads-alone");
    let (store, ..) = holding_one(&scratch);
    let read = store.reading().expect("a read");
    assert!(read.execute("DELETE FROM sessions", []).is_err());
    drop(read);
    assert!(SessionStore::get(&store, "k").expect("a read").is_some());
}

/// Two processes, each a store of its own on one file, and a third program that writes: while one
/// waits for it, the other cannot ask for the database, however soon it asks once it is free
/// (docs/adr/0248, D7). The numbers fences are drawn from say who committed first. Red if a call
/// asks for the database without the turn, and red if it lets the turn go before it has the
/// database: the second would find it free, and the first asleep.
#[test]
fn a_process_does_not_pass_the_one_that_waits() {
    let scratch = Scratch::new("turns-of-two");
    let open = || SqliteStore::open_with_busy_timeout(scratch.database(), LONG).expect("the store");
    let (one, other) = (open(), open());
    let mut program = Connection::open(scratch.database()).expect("another connection");
    let writes = holding(&mut program);

    let (waited, next) = std::thread::scope(|scope| {
        let waits = scope.spawn(|| other.acquire("waited", "other", 1_000, 0));
        let asked = Instant::now();
        while !the_turn_is_had(&scratch) {
            assert!(asked.elapsed() < LONG, "the call that waits took no turn");
            std::thread::yield_now();
        }
        writes.rollback().expect("letting the write lock go");
        let next = one.acquire("next", "one", 1_000, 0).expect("a lease");
        let waited = waits.join().expect("no panic").expect("a lease");
        (waited, next)
    });
    assert!(
        waited.fence < next.fence,
        "the process that waited was given the fence {}, after {} of the one that came later",
        waited.fence,
        next.fence
    );
}

/// A call lets the turn go once it has the database, and as it fails to get it. Red if it keeps the
/// turn until its write is made: nobody could take it meanwhile, and the next call of the same
/// process, which asks at once, would have it first.
#[test]
fn the_turn_is_let_go_with_the_database_and_without_it() {
    const BOUND: Duration = Duration::from_millis(50);
    let scratch = Scratch::new("turn-let-go");
    let store = SqliteStore::open_with_busy_timeout(scratch.database(), BOUND).expect("the store");

    let mut other = Connection::open(scratch.database()).expect("another connection");
    let held = holding(&mut other);
    let refused = store.acquire("k", "a", 1_000, 0);
    assert!(
        matches!(refused, Err(AcquireError::Failed(_))),
        "{refused:?}"
    );
    assert!(!the_turn_is_had(&scratch), "by a call that failed");
    held.rollback().expect("letting the write lock go");

    let mut writing = store.writing().expect("a turn in the process");
    let transaction = begin(&mut writing).expect("the database");
    assert!(!the_turn_is_had(&scratch), "by a write that is being made");
    transaction.commit().expect("a transaction of nothing");

    let written = std::fs::metadata(file_of_turns(&scratch)).expect("the file of turns");
    assert_eq!(written.len(), 0, "the file is a lock and holds nothing");
}

/// A process that was stopped while it had the turn fails no write of another and keeps none from
/// opening the store: each waits half its bound for the turn, and then asks for the database
/// without it. Red if the turn is asked for as the database is.
#[test]
fn a_turn_that_is_not_let_go_is_not_waited_for_beyond_half_the_bound() {
    const BOUND: Duration = Duration::from_millis(200);
    let scratch = Scratch::new("turn-kept");
    let open = || SqliteStore::open_with_busy_timeout(scratch.database(), BOUND);
    let store = open().expect("the store");
    let mut stopped = Connection::open(file_of_turns(&scratch)).expect("the file of turns");
    let _kept = holding(&mut stopped);

    let asked = Instant::now();
    store.acquire("k", "a", 1_000, 0).expect("a lease");
    let waited = asked.elapsed();
    assert!(waited >= BOUND / 2, "it waited {waited:?} for the turn");
    open().expect("a store opened meanwhile");
}

/// A store whose processes could not take turns is not opened, and says which file is the reason.
/// Red if it goes on without: its process would then pass the others and be told nothing.
#[test]
fn a_store_without_its_file_of_turns_is_refused_by_name() {
    let scratch = Scratch::new("no-file-of-turns");
    std::fs::create_dir(file_of_turns(&scratch)).expect("a directory in its place");
    let refused = match SqliteStore::open(scratch.database()) {
        Ok(_) => panic!("a store was opened whose processes take no turns"),
        Err(failure) => failure.to_string(),
    };
    assert!(refused.contains("sessions.db-turns"), "{refused}");
}

/// Whoever may write the database may lock the file beside it, and nobody else: it has the
/// database's permissions, as the files SQLite makes have, whatever the process gives a new file.
#[cfg(unix)]
#[test]
fn the_file_of_turns_is_for_whoever_may_write_the_database() {
    use std::os::unix::fs::PermissionsExt;

    for mode in [0o600, 0o660] {
        let scratch = Scratch::new("permissions-of-turns");
        std::fs::write(scratch.database(), b"").expect("an empty database");
        std::fs::set_permissions(scratch.database(), std::fs::Permissions::from_mode(mode))
            .expect("the permissions of the database");
        drop(SqliteStore::open(scratch.database()).expect("the store"));
        let made = std::fs::metadata(file_of_turns(&scratch)).expect("the file of turns");
        assert_eq!(made.permissions().mode() & 0o777, mode, "{mode:o}");
    }
}

/// The name of a database need not be text. Only Linux is held to keep such a name.
#[cfg(target_os = "linux")]
#[test]
fn a_database_whose_name_is_no_text_has_its_file_of_turns() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let scratch = Scratch::new("no-text");
    let database = scratch.path().join(OsStr::from_bytes(b"\xff.db"));
    let store = SqliteStore::open(&database).expect("the store");
    store.acquire("k", "a", 1_000, 0).expect("a lease");
    assert!(scratch
        .path()
        .join(OsStr::from_bytes(b"\xff.db-turns"))
        .is_file());
}

/// Every host asks again and again whether there is a blob's row to sweep, so that is found by an
/// index in each of the three tables and never by a look at every blob. Red if a condition is not
/// said in the words of its index.
#[test]
fn the_rows_of_blobs_to_sweep_are_found_by_an_index() {
    let scratch = Scratch::new("unheld-plan");
    let (store, ..) = holding_one(&scratch);
    let connection = store.reading().expect("a read");
    let mut statement = connection
        .prepare(&format!("EXPLAIN QUERY PLAN {}", super::blobs::UNHELD))
        .expect("the statement");
    let steps: Vec<String> = statement
        .query_map((0_u64,), |row| row.get(3))
        .expect("the plan")
        .collect::<rusqlite::Result<_>>()
        .expect("its steps");
    for index in [
        "blob_grants_by_end",
        "blob_uploads_by_end",
        "blobs_collecting",
    ] {
        assert!(
            steps.iter().any(|step| step.contains(index)),
            "{index} in {steps:?}"
        );
    }
    let looks = steps.iter().filter(|step| step.contains("blob"));
    assert_eq!(looks.count(), 3, "{steps:?}");
}

/// Every write of a session asks for the blobs it left with no grant, so those are found by their
/// index and never by a look at every blob. Red if the condition is not in the words of the index.
#[test]
fn the_blobs_a_write_left_with_no_grant_are_found_by_an_index() {
    let scratch = Scratch::new("settle-plan");
    let (store, ..) = holding_one(&scratch);
    let connection = store.reading().expect("a read");
    let mut statement = connection
        .prepare(&format!("EXPLAIN QUERY PLAN {}", super::blobs::SETTLE))
        .expect("the statement");
    let steps: Vec<String> = statement
        .query_map((), |row| row.get(3))
        .expect("the plan")
        .collect::<rusqlite::Result<_>>()
        .expect("its steps");
    assert!(
        steps.iter().all(|step| step.contains("blobs_unheld")),
        "{steps:?}"
    );
}
