// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the SQLite store does with its connections, which the kits every store is held to do not
//! see: they ask what a call answers, and not what it waits for. The session contract and the
//! key-value one share the names `get` and `put`, so each call of either names its contract.

use std::path::PathBuf;
use std::time::Instant;

use rusqlite::{ErrorCode, TransactionBehavior};

use super::*;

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
