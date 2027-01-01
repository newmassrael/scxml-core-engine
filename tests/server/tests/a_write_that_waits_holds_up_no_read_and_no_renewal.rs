// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A write that waits for another process's write to end holds up nothing else of its own process
//! (docs/adr/0248, D1 and D2).
//!
//! The database's write lock is held by another process, inside a write of its own, until the test
//! lets it go. A checkpoint of this process waits for it. Meanwhile the session's saved state is
//! read, the pool is asked for its health, as a readiness probe asks it, and a lease comes due for
//! renewal. In WAL mode a reader waits for no writer, so the read and the probe have nothing to
//! wait for; the renewal is a write and may fail, but in the time one call waits and no more.

use std::io::{self, BufRead, BufReader, Write as _};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use sce_rust_mesh::pool::{Pool, PoolConfig, PoolError, PoolStores};
use sce_rust_session_store::{
    AtPosition, Fact, FactData, Failure, Journal, SessionStore, SqliteStore, Write, LATEST_MOMENT,
};
use sce_server_suite::clock::{wall_ms, WallClock};
use sce_server_suite::ledger::{self, key_data, Ledgers, CLIENT, JOIN, PIPE};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::wire::{self, Ids, Recording};

/// How long a call of the store waits for another connection's write to end before it fails
/// (`SqliteStore::open_with_busy_timeout`): shorter than the five seconds of a deployment, so that
/// the test is.
const WAIT: Duration = Duration::from_secs(3);

/// The most a read may take, and the readiness probe, which is one: a second, which is all a probe
/// is given where its deployment says nothing (the default `timeoutSeconds` of a Kubernetes probe).
/// One that takes longer is counted as failed, and a server that is well is sent nothing.
const READ_WITHIN: Duration = Duration::from_secs(1);

/// The most a renewal may take to say that it failed: the wait the store states for a call, and a
/// second for the machine. A lease of 15 s renewed every 5 s has 10 s left when its renewal comes
/// due, and a call of a deployment's store waits 5 s: one that fails in its own wait leaves the time
/// of another, and one that first waits as long for a write of its own process leaves none.
const RENEWED_WITHIN: Duration = Duration::from_secs(4);

/// How long the write that waits is given to begin. Were it to take longer, the calls after it
/// would find the store free of it, and the test would pass for that; it never fails for it.
const BEGUN: Duration = Duration::from_millis(200);

/// The environment variable that names the store's file to the process that holds its lock.
const HELD: &str = "SCE_SERVER_SUITE_HELD_STORE";

/// The line that process says once it holds it.
const HOLDING: &str = "holding the write lock";

/// Data of a fact that is made only when the test lets the process go. The store makes it inside
/// the transaction that gives the fact its position, so the write lock is held for as long.
struct UntilLetGo;

impl AtPosition for UntilLetGo {
    fn bytes(&self, _: u64) -> Result<Vec<u8>, Failure> {
        let mut out = io::stdout();
        writeln!(out, "\n{HOLDING}").map_err(Failure::new)?;
        out.flush().map_err(Failure::new)?;
        // The stream ends when the test lets go, and when the test's own process does.
        io::stdin()
            .read_line(&mut String::new())
            .map_err(Failure::new)?;
        Ok(b"made".to_vec())
    }
}

/// The other process: one write of a session of its own to the store in `file`, open until the
/// test lets it go.
fn hold(file: &str) -> ! {
    let store = SqliteStore::open(file)
        .expect("the store")
        .of_machine("other");
    let lease = store
        .acquire("k", "other", LATEST_MOMENT, 0)
        .expect("a lease of its own");
    let facts = [Fact {
        schema: "entry.recorded",
        revision: 1,
        data: FactData::AtPosition(&UntilLetGo),
        valid_ms: None,
        actor: None,
        read: &[],
        blobs: &[],
    }];
    store
        .write(
            "k",
            &Write {
                journal: Some(Journal {
                    machine: "other",
                    facts: &facts,
                }),
                now_ms: wall_ms(),
                ..Write::put(b"s", None, 0, lease.fence)
            },
        )
        .expect("its write, once it is let go");
    std::process::exit(0)
}

/// The test's handle on the process that holds the lock.
struct Holder {
    child: Child,
    /// Kept open, so that what the process says finds a reader.
    _said: BufReader<ChildStdout>,
}

impl Holder {
    /// Start it on the store in `file`, and wait until it holds the lock.
    fn start(file: &Path) -> Self {
        let mut child = Command::new(std::env::current_exe().expect("this test's program"))
            .args([
                "--exact",
                "a_write_that_waits_holds_up_no_read_and_no_renewal",
            ])
            .env(HELD, file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the other process");
        let mut said = BufReader::new(child.stdout.take().expect("its standard output"));
        let mut line = String::new();
        while line.trim_end() != HOLDING {
            line.clear();
            let read = said.read_line(&mut line).expect("what it says");
            assert!(read > 0, "the other process ended without the lock");
        }
        Self { child, _said: said }
    }

    /// Let it end its write.
    fn let_go(mut self) {
        drop(self.child.stdin.take());
        let ended = self.child.wait().expect("the other process");
        assert!(ended.success(), "its write failed: {ended}");
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What `call` answered, and how long it took.
fn timed<T>(call: impl FnOnce() -> T) -> (T, Duration) {
    let asked = Instant::now();
    let answered = call();
    (answered, asked.elapsed())
}

/// The read answers what the last durable write kept, the probe that the store is reachable, both
/// within [`READ_WITHIN`]; the renewal is refused by nobody and says it failed within
/// [`RENEWED_WITHIN`], and the lease is kept; and once the other process is done, both writes are
/// made and the client is answered. Red while the calls of one process take turns at one connection
/// that a waiting write holds.
#[test]
fn a_write_that_waits_holds_up_no_read_and_no_renewal() {
    if let Ok(file) = std::env::var(HELD) {
        hold(&file);
    }
    let scratch = Scratch::new("held-up");
    let store = Arc::new(
        SqliteStore::open_with_busy_timeout(scratch.store(), WAIT).expect("the reference store"),
    );
    let recording = Recording::default();
    let pool = Pool::new(
        ledger::machine(PIPE, 60_000),
        PoolConfig {
            owner: "server".to_string(),
            lease_ttl_ms: 60_000,
            // Due whenever it is asked for.
            renew_every_ms: 1,
        },
        Ledgers::default(),
        PoolStores::of(Arc::clone(&store)),
        recording.clone(),
        WallClock::default(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
    pool.peer_ready(CLIENT);
    let mut ids = Ids::new(1);
    let mut asked = || {
        let request = wire::request(&mut ids, JOIN, &key_data("room"));
        pool.receive(CLIENT, request.bytes)
            .expect("the request names its session")
    };

    let key = asked();
    pool.run(&key);
    assert_eq!(recording.take().len(), 1, "the first request is answered");
    let kept = store
        .get(&key)
        .expect("a read of a store at rest")
        .expect("the session was saved");

    let other = Holder::start(&scratch.store());
    let key = asked();
    let ((read, read_in), (health, probed_in), (lost, renewed_in)) = thread::scope(|scope| {
        scope.spawn(|| pool.run(&key));
        thread::sleep(BEGUN);
        let read = scope.spawn(|| timed(|| store.get(&key)));
        let probe = scope.spawn(|| timed(|| pool.health()));
        let renewal = scope.spawn(|| timed(|| pool.renew_leases()));
        (
            read.join().expect("the read"),
            probe.join().expect("the probe"),
            renewal.join().expect("the renewal"),
        )
    });

    assert_eq!(read.expect("a read waits for no writer"), Some(kept));
    assert!(health.store_reachable, "{health:?}");
    assert!(lost.is_empty(), "no other process holds {lost:?}");
    // The save was of the session, the renewal of every lease that was due.
    let mut failed: Vec<Option<String>> = pool
        .take_errors()
        .into_iter()
        .map(|error| match error {
            PoolError::Store { key, .. } => key,
            other => panic!("an error that no waiting store explains: {other:?}"),
        })
        .collect();
    failed.sort();
    assert_eq!(failed, [None, Some(key.clone())]);
    let late: Vec<String> = [
        ("a read", read_in, READ_WITHIN),
        ("the readiness probe", probed_in, READ_WITHIN),
        ("a renewal", renewed_in, RENEWED_WITHIN),
    ]
    .into_iter()
    .filter(|(_, took, within)| took > within)
    .map(|(what, took, within)| format!("{what} took {took:?}, over {within:?}"))
    .collect();
    assert!(late.is_empty(), "{}", late.join("; "));

    other.let_go();
    pool.run(&key);
    assert!(pool.renew_leases().is_empty());
    let errors = pool.take_errors();
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(recording.take().len(), 1, "the second request is answered");
}
