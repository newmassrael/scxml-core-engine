// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What it gives to renew many leases in one transaction, and what a checkpoint beside it pays
//! (docs/adr/0248, D3).
//!
//! A measurement: its numbers depend on the machine and its disk, and docs/SCE_SERVER_DEPLOY.md,
//! section 3.1, has the procedure to run it. It is a program and no test, so no run of the suite
//! pays for it; `the_measure_of_lease_renewals_runs` runs it small, for what holds on any machine.
//!
//! It prints two tables, each on a file system in memory and on the disk:
//!
//! * what a pass of `Pool::renew_leases` takes over the sessions a pool holds, all of them due: with
//!   a transaction for each lease, as a pool renewed them, and with the leases together;
//! * for the leases a transaction renews: how long it takes with nothing beside it, and then, while
//!   sessions are saved in the same process and in others on the same file, the leases renewed in a
//!   second and what each save waits. Its first row renews none, and is what the others are read
//!   against. Its second renews none either, and this process saves without a pause: what a process
//!   under load leaves the others of its file.

use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write as _};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use sce_rust_mesh::pool::{Pool, PoolConfig, PoolStores};
use sce_rust_session_store::{
    AcquireError, Due, Failure, HeldLease, Lease, LeaseError, SessionStore, SqliteStore, Stored,
    Write, WriteError, Written,
};
use sce_server_suite::clock::{wall_ms, WallClock};
use sce_server_suite::ledger::{self, key_data, Ledgers, CLIENT, JOIN, PIPE};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::wire::{self, Ids, Recording};

const USAGE: &str = "usage: measure_lease_renewals [--held COUNTS] [--together COUNTS] \
                     [--leases COUNT] [--others COUNT] [--row-ms MILLISECONDS] \
                     [--places memory,disk]
  --held      the sessions a pool holds in the first table (1,100,1000)
  --together  the leases a transaction renews in the second (1,100,300,1000,3000,10000)
  --leases    the leases the store of the second table holds (100000)
  --others    the other processes that save sessions into that store (2)
  --row-ms    how long a row is measured for, and each half of one in the second table (10000)
  --places    where the stores are kept (memory,disk)";

/// The argument by which this program starts itself as another process that saves sessions.
const SAVE_BESIDE: &str = "save-beside";

/// The line such a process says once it saves.
const SAVING: &str = "saving";

/// How long a lease of the measure lasts: longer than any run, so that none is lost.
const TERM_MS: u64 = 24 * 60 * 60 * 1_000;

/// The state a save beside the renewals keeps, in bytes.
const STATE_BYTES: usize = 4_096;

/// How long a saver rests between two saves, but for the one that saves without a pause.
const BETWEEN_SAVES: Duration = Duration::from_millis(5);

/// The passes a row of the first table is made of at the least, however long each takes, and at the
/// most.
const PASSES: (usize, usize) = (3, 200);

/// What a lease of 15 s renewed every 5 s leaves for a pass over the leases of a process, as
/// docs/adr/0248 counts it.
const PASS_WITHIN: Duration = Duration::from_millis(7_500);

/// Where a store is kept.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Memory,
    Disk,
}

impl Place {
    fn scratch(self, name: &str) -> Scratch {
        match self {
            Self::Memory => Scratch::new(name),
            Self::Disk => Scratch::on_disk(name),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Disk => "disk",
        }
    }
}

/// What the program is asked to measure.
struct Asked {
    held: Vec<u64>,
    together: Vec<usize>,
    leases: usize,
    others: u64,
    row: Duration,
    places: Vec<Place>,
}

impl Asked {
    /// What `arguments` ask, each a name and its value; or what is wrong with them.
    fn read(arguments: &[String]) -> Result<Self, String> {
        let mut asked = Self {
            held: vec![1, 100, 1_000],
            together: vec![1, 100, 300, 1_000, 3_000, 10_000],
            leases: 100_000,
            others: 2,
            row: Duration::from_secs(10),
            places: vec![Place::Memory, Place::Disk],
        };
        for named in arguments.chunks(2) {
            let [name, value] = named else {
                return Err(format!("{} is given no value", named[0]));
            };
            match name.as_str() {
                "--held" => asked.held = counts(value)?,
                "--together" => {
                    asked.together = counts(value)?
                        .into_iter()
                        .map(|count| usize::try_from(count).map_err(|error| error.to_string()))
                        .collect::<Result<_, _>>()?;
                }
                "--leases" => {
                    asked.leases = usize::try_from(count(value)?).map_err(|e| e.to_string())?;
                }
                "--others" => asked.others = count(value)?,
                "--row-ms" => asked.row = Duration::from_millis(count(value)?),
                "--places" => {
                    asked.places = value
                        .split(',')
                        .map(|place| match place {
                            "memory" => Ok(Place::Memory),
                            "disk" => Ok(Place::Disk),
                            other => Err(format!("{other} is no place a store is kept in")),
                        })
                        .collect::<Result<_, _>>()?;
                }
                other => return Err(format!("{other} is no argument of this program")),
            }
        }
        match asked.together.iter().find(|&&n| n > asked.leases) {
            Some(more) => Err(format!(
                "a transaction of {more} leases, and the store holds {}",
                asked.leases
            )),
            None => Ok(asked),
        }
    }
}

/// The count `text` names, which is one or more.
fn count(text: &str) -> Result<u64, String> {
    match text.trim().parse() {
        Ok(0) | Err(_) => Err(format!("{text} is no count")),
        Ok(count) => Ok(count),
    }
}

/// The counts `text` names, separated by commas.
fn counts(text: &str) -> Result<Vec<u64>, String> {
    text.split(',').map(count).collect()
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [role, file, name] = arguments.as_slice() {
        if role == SAVE_BESIDE {
            save_beside(Path::new(file), name);
            return ExitCode::SUCCESS;
        }
    }
    let asked = match Asked::read(&arguments) {
        Ok(asked) => asked,
        Err(why) => {
            eprintln!("{why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    sessions_of_a_pool(&asked);
    leases_of_a_transaction(&asked);
    ExitCode::SUCCESS
}

/// The reference store, counting the leases renewed; each in a transaction of its own unless they
/// are renewed `together`.
struct Renewing {
    inner: SqliteStore,
    together: bool,
    renewed: AtomicU64,
}

impl SessionStore for Renewing {
    fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
        self.inner.get(key)
    }

    fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        self.inner.write(key, write)
    }

    fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
        self.inner.due_before(ms, limit)
    }

    fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        self.inner.indexed_after(after, limit)
    }

    fn acquire(
        &self,
        key: &str,
        owner: &str,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Lease, AcquireError> {
        self.inner.acquire(key, owner, ttl_ms, now_ms)
    }

    fn renew(&self, key: &str, fence: u64, ttl_ms: u64, now_ms: u64) -> Result<Lease, LeaseError> {
        self.inner.renew(key, fence, ttl_ms, now_ms)
    }

    fn renew_many(
        &self,
        held: &[HeldLease<'_>],
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Vec<Result<Lease, LeaseError>>, Failure> {
        let answers = if self.together {
            self.inner.renew_many(held, ttl_ms, now_ms)?
        } else {
            held.iter()
                .map(|lease| self.inner.renew(lease.key, lease.fence, ttl_ms, now_ms))
                .collect()
        };
        let renewed = answers.iter().filter(|answer| answer.is_ok()).count();
        self.renewed.fetch_add(renewed as u64, Ordering::SeqCst);
        Ok(answers)
    }

    fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
        self.inner.release(key, fence)
    }
}

/// The first table: a pass over the leases of the sessions a pool holds.
fn sessions_of_a_pool(asked: &Asked) {
    println!("a pass over the leases of the sessions a pool holds, in ms");
    println!("place   sessions  renewed     passes     median    longest");
    for &place in &asked.places {
        for &sessions in &asked.held {
            for together in [false, true] {
                let mut took = passes(place, sessions, together, asked.row);
                let spread = Spread::of(&mut took);
                println!(
                    "{:<6}  {:>8}  {:<9}  {:>7}  {:>9.3}  {:>9.3}",
                    place.name(),
                    sessions,
                    if together { "together" } else { "each" },
                    took.len(),
                    spread.median,
                    spread.longest,
                );
            }
        }
    }
}

/// How long each of the passes made in `within` took, over a pool that holds `sessions`.
fn passes(place: Place, sessions: u64, together: bool, within: Duration) -> Vec<Duration> {
    let scratch = place.scratch(&format!("renewed-{sessions}"));
    let store = Arc::new(Renewing {
        inner: SqliteStore::open(scratch.store()).expect("the reference store"),
        together,
        renewed: AtomicU64::new(0),
    });
    let pool = Pool::new(
        ledger::machine(PIPE, 24 * 60 * 60 * 1_000),
        PoolConfig {
            owner: "server".to_string(),
            lease_ttl_ms: TERM_MS,
            // Every lease is due at each pass, which begins two of these after the last.
            renew_every_ms: 1,
        },
        Ledgers::default(),
        PoolStores::of(Arc::clone(&store)),
        Recording::default(),
        WallClock::default(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
    pool.peer_ready(CLIENT);
    let mut ids = Ids::new(1);
    for n in 0..sessions {
        let request = wire::request(&mut ids, JOIN, &key_data(&format!("k{n}")));
        let key = pool
            .receive(CLIENT, request.bytes)
            .expect("the request names its session");
        pool.run(&key);
    }

    let (least, most) = PASSES;
    let mut took = Vec::new();
    let started = Instant::now();
    while took.len() < least || (took.len() < most && started.elapsed() < within) {
        thread::sleep(Duration::from_millis(2));
        store.renewed.store(0, Ordering::SeqCst);
        let pass = Instant::now();
        let lost = pool.renew_leases();
        took.push(pass.elapsed());
        assert!(lost.is_empty(), "{} leases were lost", lost.len());
        assert_eq!(
            store.renewed.load(Ordering::SeqCst),
            sessions,
            "a pass renews the lease of every session"
        );
    }
    let errors = pool.take_errors();
    assert!(errors.is_empty(), "the pool met {errors:?}");
    took
}

/// What this process does in a row of the second table, beside a session it saves with a rest after
/// each save.
#[derive(Clone, Copy)]
enum Does {
    Nothing,
    /// It saves that session without a rest.
    Saves,
    /// It renews this many leases a transaction, one after another.
    Renews(usize),
}

/// The second table: the leases a transaction renews, beside the saves of this process and others.
fn leases_of_a_transaction(asked: &Asked) {
    // Each lease is granted in a transaction of its own, so the store is filled in memory, and a
    // place is given the file it left.
    let filled = Scratch::new("filled");
    let keys: Vec<String> = (0..asked.leases).map(|n| format!("s{n}")).collect();
    let held: Vec<HeldLease<'_>> = {
        let store = SqliteStore::open(filled.store()).expect("the reference store");
        keys.iter()
            .map(|key| HeldLease {
                key,
                fence: store
                    .acquire(key, "measured", TERM_MS, wall_ms())
                    .expect("a key nobody holds")
                    .fence,
            })
            .collect()
    };
    println!();
    println!(
        "{} leases renewed, in ms: a transaction with nothing beside it, its median and its",
        held.len()
    );
    println!(
        "longest; then the leases renewed in a second while sessions are saved, and a save here,"
    );
    println!(
        "in the renewals' process, and there, in {}: its median, the 99th of a hundred",
        if asked.others == 1 {
            "another one".to_string()
        } else {
            format!("{} others", asked.others)
        }
    );
    println!("and the longest; and the saves the store failed");
    println!(
        "(none: nothing is renewed; saves: nothing is, and this process saves without a pause)"
    );
    println!(
        "{:<6}  {:>8}  {:>9}  {:>9}  {:>10}  {:>8}  {:>8}  {:>8}  {:>8}  {:>8}  {:>8}  {:>6}",
        "place",
        "together",
        "alone",
        "longest",
        "leases/s",
        "here",
        "99th",
        "longest",
        "there",
        "99th",
        "longest",
        "failed"
    );
    for &place in &asked.places {
        let scratch = place.scratch("together");
        for entry in fs::read_dir(filled.path()).expect("the filled store") {
            let entry = entry.expect("a file of the filled store");
            fs::copy(entry.path(), scratch.path().join(entry.file_name()))
                .expect("a copy of the filled store");
        }
        let store = SqliteStore::open(scratch.store()).expect("the reference store");
        for (does, named) in [(Does::Nothing, "none"), (Does::Saves, "saves")] {
            let row = beside(&store, &scratch.store(), &held, does, asked);
            println!(
                "{:<6}  {:>8}  {:>9}  {:>9}  {:>10}  {}",
                place.name(),
                named,
                "",
                "",
                "",
                row.saves()
            );
        }
        let mut measured = Vec::new();
        for &together in &asked.together {
            let (mut alone, _) = renewals(&store, &held, together, asked.row);
            let alone = Spread::of(&mut alone);
            let does = Does::Renews(together);
            let row = beside(&store, &scratch.store(), &held, does, asked);
            let in_a_second = row.leases_in_a_second;
            println!(
                "{:<6}  {:>8}  {:>9.3}  {:>9.3}  {:>10.0}  {}",
                place.name(),
                together,
                alone.median,
                alone.longest,
                in_a_second,
                row.saves()
            );
            measured.push((together, alone.median, in_a_second));
        }
        if place == Place::Disk {
            println!("{}", chosen(&measured, held.len()));
        }
    }
}

/// What docs/adr/0248 chooses of `measured`, each the leases of a transaction, its median and the
/// leases renewed in a second: the most whose transaction lasts no more than twice as long as one of
/// a single lease, and how long a pass over `leases` takes with it.
fn chosen(measured: &[(usize, f64, f64)], leases: usize) -> String {
    let Some(&(_, single, _)) = measured.iter().find(|(together, ..)| *together == 1) else {
        return "no transaction of a single lease was measured, so none is chosen".to_string();
    };
    let most = measured
        .iter()
        .filter(|(_, median, _)| *median <= 2.0 * single)
        .max_by_key(|(together, ..)| *together);
    let Some(&(together, median, in_a_second)) = most else {
        return "no transaction was measured".to_string();
    };
    let pass = leases as f64 / in_a_second;
    format!(
        "at most twice a transaction of one lease ({single:.3} ms): {together} leases \
         ({median:.3} ms); {leases} leases in {pass:.2} s, {} the {:.1} s a pass has",
        if pass <= PASS_WITHIN.as_secs_f64() {
            "within"
        } else {
            "past"
        },
        PASS_WITHIN.as_secs_f64()
    )
}

/// How long each transaction of `together` leases took, one after another over `held` for `within`,
/// and the leases renewed in a second.
fn renewals(
    store: &SqliteStore,
    held: &[HeldLease<'_>],
    together: usize,
    within: Duration,
) -> (Vec<Duration>, f64) {
    let mut took = Vec::new();
    let started = Instant::now();
    for leases in held.chunks_exact(together).cycle() {
        let transaction = Instant::now();
        let answers = store
            .renew_many(leases, TERM_MS, wall_ms())
            .expect("a transaction of renewals");
        took.push(transaction.elapsed());
        assert!(
            answers.iter().all(Result::is_ok),
            "every lease is held by its fence"
        );
        if started.elapsed() >= within {
            break;
        }
    }
    let in_a_second = (took.len() * together) as f64 / started.elapsed().as_secs_f64();
    (took, in_a_second)
}

/// What a row of the second table measured beside the renewals.
struct Row {
    leases_in_a_second: f64,
    here: Saved,
    there: Saved,
}

impl Row {
    /// Its columns of the two savers.
    fn saves(mut self) -> String {
        let here = Spread::of(&mut self.here.took);
        let there = Spread::of(&mut self.there.took);
        format!(
            "{:>8.3}  {:>8.3}  {:>8.3}  {:>8.3}  {:>8.3}  {:>8.3}  {:>6}",
            here.median,
            here.ninety_ninth,
            here.longest,
            there.median,
            there.ninety_ninth,
            there.longest,
            self.here.failed + self.there.failed
        )
    }
}

/// Do what `does` says for a row's time, a renewal being of `held`, while this process and the others
/// `asked` for save sessions into the store in `file`, which `store` is a handle of.
fn beside(
    store: &SqliteStore,
    file: &Path,
    held: &[HeldLease<'_>],
    does: Does,
    asked: &Asked,
) -> Row {
    let rest = match does {
        Does::Nothing | Does::Renews(_) => BETWEEN_SAVES,
        Does::Saves => Duration::ZERO,
    };
    let others: Vec<Other> = (1..=asked.others)
        .map(|number| Other::start(file, number))
        .collect();
    let saver = Saver::of(store, "here");
    let ended = AtomicBool::new(false);
    thread::scope(|threads| {
        // Set however this scope is left, so that a measurement that fails is not waited for.
        let measuring = Measuring(&ended);
        let here = threads.spawn(|| saver.save_until(rest, &ended));
        let leases_in_a_second = match does {
            Does::Renews(together) => renewals(store, held, together, asked.row).1,
            Does::Nothing | Does::Saves => {
                thread::sleep(asked.row);
                0.0
            }
        };
        drop(measuring);
        let mut there = Saved::default();
        for other in others {
            there.add(other.end());
        }
        Row {
            leases_in_a_second,
            here: here.join().expect("the saves of this process"),
            there,
        }
    })
}

/// While it is held, the savers save.
struct Measuring<'a>(&'a AtomicBool);

impl Drop for Measuring<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// What a saver did: how long each save took to be answered, and how many the store failed.
#[derive(Default)]
struct Saved {
    took: Vec<Duration>,
    failed: usize,
}

impl Saved {
    /// Count what `another` saver did as well.
    fn add(&mut self, another: Self) {
        self.took.extend(another.took);
        self.failed += another.failed;
    }
}

/// A saver of one session, with the lease of it.
struct Saver<'a> {
    store: &'a SqliteStore,
    key: String,
    fence: u64,
    version: u64,
}

impl<'a> Saver<'a> {
    /// The saver of the session `name`. What it asks of the store is no part of the measurement, and
    /// is to be answered before anything is measured: a store that a process keeps to itself may
    /// fail it.
    fn of(store: &'a SqliteStore, name: &str) -> Self {
        let key = format!("saved {name}");
        let fence = store
            .acquire(&key, name, TERM_MS, wall_ms())
            .expect("a key this saver alone takes")
            .fence;
        let version = store
            .get(&key)
            .expect("a read of the session")
            .map_or(0, |stored| stored.version);
        Self {
            store,
            key,
            fence,
            version,
        }
    }

    /// Save the session again and again until `ended`, with a `rest` after each: a pool that has
    /// other work rests a little, and one under load not at all.
    fn save_until(mut self, rest: Duration, ended: &AtomicBool) -> Saved {
        let state = [b'x'; STATE_BYTES];
        let mut saved = Saved::default();
        while !ended.load(Ordering::SeqCst) {
            let asked = Instant::now();
            let answer = self
                .store
                .put(&self.key, &state, None, self.version, self.fence);
            saved.took.push(asked.elapsed());
            match answer {
                Ok(written) => self.version = written,
                // The wait for the store ran out.
                Err(WriteError::Failed(_)) => saved.failed += 1,
                Err(WriteError::Conflict(conflict)) => panic!("{conflict:?} of a key of its own"),
            }
            thread::sleep(rest);
        }
        saved
    }
}

/// Another process: save the session `name` into the store in `file` until the standard input ends,
/// then say each save in microseconds, a line each, and last how many failed.
fn save_beside(file: &Path, name: &str) {
    let store = SqliteStore::open(file).expect("the reference store");
    let saver = Saver::of(&store, name);
    let ended = AtomicBool::new(false);
    let saved = thread::scope(|threads| {
        threads.spawn(|| {
            let _measuring = Measuring(&ended);
            let _ = io::stdin().read_to_end(&mut Vec::new());
        });
        println!("{SAVING}");
        saver.save_until(BETWEEN_SAVES, &ended)
    });
    let mut said = String::new();
    for took in &saved.took {
        said.push_str(&format!("{}\n", took.as_micros()));
    }
    said.push_str(&format!("{}\n", saved.failed));
    io::stdout()
        .write_all(said.as_bytes())
        .expect("the parent reads what is said");
}

/// This process's handle on another one.
struct Other {
    child: Child,
    said: BufReader<ChildStdout>,
}

impl Other {
    /// Start it on the store in `file`, as the other of `number`, and wait until it saves.
    fn start(file: &Path, number: u64) -> Self {
        let mut child = Command::new(std::env::current_exe().expect("this program"))
            .arg(SAVE_BESIDE)
            .arg(file)
            .arg(format!("there {number}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the other process");
        let mut said = BufReader::new(child.stdout.take().expect("its standard output"));
        let mut line = String::new();
        said.read_line(&mut line).expect("what it says first");
        assert_eq!(line.trim_end(), SAVING, "the other process saves");
        Self { child, said }
    }

    /// End its saves, and take what it measured.
    fn end(mut self) -> Saved {
        drop(self.child.stdin.take());
        let mut said = String::new();
        self.said
            .read_to_string(&mut said)
            .expect("what it measured");
        let mut numbers: Vec<u64> = said
            .lines()
            .map(|line| line.parse().expect("a number a line"))
            .collect();
        let failed = numbers.pop().expect("how many of its saves failed");
        Saved {
            took: numbers.into_iter().map(Duration::from_micros).collect(),
            failed: usize::try_from(failed).expect("a count of saves"),
        }
    }
}

impl Drop for Other {
    fn drop(&mut self) {
        // It ends as its standard input does, which `end` closed; a measurement that failed did
        // not, and closes it here.
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

/// How a row's times spread, in milliseconds.
struct Spread {
    median: f64,
    ninety_ninth: f64,
    longest: f64,
}

impl Spread {
    /// Of `took`, which it sorts.
    fn of(took: &mut [Duration]) -> Self {
        took.sort_unstable();
        let at = |hundredths: usize| {
            took.get(took.len().saturating_sub(1) * hundredths / 100)
                .map_or(0.0, |took| took.as_secs_f64() * 1_000.0)
        };
        Self {
            median: at(50),
            ninety_ninth: at(99),
            longest: at(100),
        }
    }
}
