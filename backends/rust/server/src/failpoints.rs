// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The points a test stops a server at, so that the suite which holds a server's durability
//! (tests/server; docs/adr/0107, decision D10) runs against the program a deployment is written
//! as, and not against one of its own.
//!
//! Compiled in by the feature `failpoints` alone, and asleep in a program whose environment does
//! not set [`VARIABLE`]: to [`WATCH`], or to the [`Halt`] the process stops at. A watched program
//! writes a [`Report`] on its standard output for each checkpoint its store took or refused, and
//! one when it serves, halts and stops; and reads a [`Command`] from each line of its standard
//! input.
//!
//! - **A halt** stops the whole process where one thread of it came to the point: from then on
//!   nothing is read from the store or written to it, and nothing is sent, until the test kills
//!   the process. So what the store and the clients hold is what they held at that point.
//! - **A pause** is a process its machine stalls: every call on the store waits until the test
//!   resumes it, and then the writes that waited go first, before any lease is renewed, as a
//!   process that does not know it stalled writes under the lease it believes it holds. Each write
//!   that comes to wait is reported, so the test resumes the process once it holds the write the
//!   test is about, and by no clock.

use std::fmt;
use std::io::{BufRead, Write as _};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use sce_rust_session_store::blob::{
    Chunk, ChunkDigest, ChunkPlace, Finishing, GrantChange, GrantPlace, GrantRow, Holder,
};
use sce_rust_session_store::{
    AcquireError, AddressSecret, Admission, Append, Appended, AsOf, AsOfCursor, AsOfError, Batched,
    BlobForm, BlobRow, BlobStore, BlobUsage, Change, Changelog, Committed, Conflict, Cursor,
    Decided, Due, Ended, Exchange, Expiry, Fact, Failure, HeldBlob, HeldLease, Join, Joined,
    JournalPage, JournalStore, Judging, Lease, LeaseError, Loaded, Membership, MembershipStore,
    Named, Note, Observation, Outbox, Owing, PersonKey, Published, Queue, QueueName, QueuePage,
    QueueStore, Renewal, Revocation, RevokedMember, RowPlace, SealedRow, SessionStore, Settlement,
    Settling, Stage as StagedPiece, Staged, Stored, Stream, Subscribing, Subscription,
    SubscriptionStore, TableRow, TableRows, Terms, ValueStore, Write, WriteError, Written,
};

use crate::exit::{self, Refusal};

/// The environment variable that has a program watched.
pub const VARIABLE: &str = "SCE_SERVER_FAILPOINTS";
/// The value of [`VARIABLE`] that watches a program and halts it nowhere.
pub const WATCH: &str = "watch";

/// Where a server may stop and wait to be killed: the moment of its work the test chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// A session's checkpoint is read from the store: a session is being loaded, its lease taken.
    Load,
    /// A checkpoint is about to be written: the input that made it ran, nothing of it is durable.
    CheckpointBefore,
    /// A checkpoint was written and is durable, and the pool has not yet released what it holds.
    CheckpointAfter,
    /// An envelope is about to be put in a client's mailbox.
    SendBefore,
    /// An envelope was put in a client's mailbox.
    SendAfter,
    /// An acknowledgement is about to delete what it covers of a durable client's outbox
    /// (docs/adr/0109, D10).
    AckBefore,
    /// An acknowledgement deleted what it covered, durably, and the server has not answered yet.
    AckAfter,
    /// An expiry of a durable client's outbox is about to run.
    ExpireBefore,
    /// An expiry ran, durably, and the pool has not told a session of it yet.
    ExpireAfter,
    /// A reader's mark of a queue between two machines bound over the store is about to be kept
    /// (docs/adr/0182, D3): the sessions took its envelopes in, durably, and the store still
    /// holds them.
    MarkBefore,
    /// The mark was kept, durably, and what it passed deleted.
    MarkAfter,
}

impl Stage {
    /// Every stage there is, in the order of a session's work.
    pub const EVERY: [Stage; 11] = [
        Stage::Load,
        Stage::CheckpointBefore,
        Stage::CheckpointAfter,
        Stage::SendBefore,
        Stage::SendAfter,
        Stage::AckBefore,
        Stage::AckAfter,
        Stage::ExpireBefore,
        Stage::ExpireAfter,
        Stage::MarkBefore,
        Stage::MarkAfter,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Stage::Load => "load",
            Stage::CheckpointBefore => "checkpoint-before",
            Stage::CheckpointAfter => "checkpoint-after",
            Stage::SendBefore => "send-before",
            Stage::SendAfter => "send-after",
            Stage::AckBefore => "ack-before",
            Stage::AckAfter => "ack-after",
            Stage::ExpireBefore => "expire-before",
            Stage::ExpireAfter => "expire-after",
            Stage::MarkBefore => "mark-before",
            Stage::MarkAfter => "mark-after",
        }
    }

    pub fn from_name(name: &str) -> Option<Stage> {
        Stage::EVERY.into_iter().find(|stage| stage.name() == name)
    }
}

/// The `at`th time a server reaches `stage` in its life, counted from 1, where it stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Halt {
    pub stage: Stage,
    pub at: u64,
}

impl Halt {
    /// The halt `text` writes as [`fmt::Display`] writes one: `<stage>:<count>`.
    pub fn parse(text: &str) -> Option<Halt> {
        let (stage, at) = text.split_once(':')?;
        Some(Halt {
            stage: Stage::from_name(stage)?,
            at: at.parse().ok().filter(|at| *at > 0)?,
        })
    }
}

impl fmt::Display for Halt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.stage.name(), self.at)
    }
}

/// Why the store refused a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The write's fence is not the current lease's: another process took the key over.
    Fence,
    /// The session's version moved since the writer read it.
    Version,
    /// The write was made under an incarnation of an open machine's member that the store no
    /// longer holds (docs/adr/0113, D5).
    Incarnation,
    /// The write names a blob the store keeps none of (docs/adr/0153, D4).
    Collected,
}

impl Refused {
    fn name(self) -> &'static str {
        match self {
            Refused::Fence => "fence",
            Refused::Version => "version",
            Refused::Incarnation => "incarnation",
            Refused::Collected => "collected",
        }
    }
}

/// A line of a watched server's standard output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// The server serves: each address it took, by the `listen` its bindings declare.
    Ready { taken: Vec<(String, SocketAddr)> },
    /// The store took a checkpoint of `key` under the lease of fence `fence`, at `version`.
    Wrote {
        key: String,
        version: u64,
        fence: u64,
    },
    /// The store refused a checkpoint of `key` made under the fence `fence`.
    Refused {
        key: String,
        fence: u64,
        refusal: Refused,
    },
    /// A write of the session `key` waits for the pause to end.
    Waiting { key: String },
    /// The server reached its halt and waits to be killed.
    Halted(Halt),
    /// Something a pool told its host, as the program's log has it.
    Error(String),
    /// The server stopped in order (docs/adr/0109, D10): how many sessions it saved as clean
    /// checkpoints, and how many it could not.
    Stopped { saved: u64, not_saved: u64 },
}

/// `text` on one line, as a report holds it: its line breaks are spaces.
fn on_one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

impl Report {
    /// The line, without its end.
    pub fn line(&self) -> String {
        match self {
            Report::Ready { taken } => {
                let mut line = "ready".to_string();
                for (listen, address) in taken {
                    line.push_str(&format!(" {listen}={address}"));
                }
                line
            }
            Report::Wrote {
                key,
                version,
                fence,
            } => format!("wrote {} {version} {fence}", on_one_line(key)),
            Report::Refused {
                key,
                fence,
                refusal,
            } => format!("refused {} {fence} {}", on_one_line(key), refusal.name()),
            Report::Waiting { key } => format!("waiting {}", on_one_line(key)),
            Report::Halted(halt) => format!("halt {halt}"),
            Report::Error(text) => format!("error {}", on_one_line(text)),
            Report::Stopped { saved, not_saved } => format!("stopped {saved} {not_saved}"),
        }
    }

    /// The report `line` is, or `None` for a line that is none. A session's key is any text, the
    /// empty one of a pool of one session among them, so it is what the fields after it leave.
    pub fn parse(line: &str) -> Option<Report> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let mut fields = rest.split(' ').filter(|field| !field.is_empty());
        match word {
            "ready" => fields
                .map(|field| {
                    let (listen, address) = field.rsplit_once('=')?;
                    Some((listen.to_string(), address.parse().ok()?))
                })
                .collect::<Option<Vec<_>>>()
                .map(|taken| Report::Ready { taken }),
            "wrote" => {
                let (rest, fence) = rest.rsplit_once(' ')?;
                let (key, version) = rest.rsplit_once(' ')?;
                Some(Report::Wrote {
                    key: key.to_string(),
                    version: version.parse().ok()?,
                    fence: fence.parse().ok()?,
                })
            }
            "refused" => {
                let (rest, refusal) = rest.rsplit_once(' ')?;
                let (key, fence) = rest.rsplit_once(' ')?;
                Some(Report::Refused {
                    key: key.to_string(),
                    fence: fence.parse().ok()?,
                    refusal: match refusal {
                        "fence" => Refused::Fence,
                        "version" => Refused::Version,
                        "incarnation" => Refused::Incarnation,
                        "collected" => Refused::Collected,
                        _ => return None,
                    },
                })
            }
            "waiting" => Some(Report::Waiting {
                key: rest.to_string(),
            }),
            "halt" => Halt::parse(rest).map(Report::Halted),
            "error" => Some(Report::Error(rest.to_string())),
            "stopped" => Some(Report::Stopped {
                saved: fields.next()?.parse().ok()?,
                not_saved: fields.next()?.parse().ok()?,
            }),
            _ => None,
        }
    }
}

/// What a test tells a watched server, on a line of its standard input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Stall: nothing reaches the store until the test says [`Command::Resume`].
    Pause,
    /// Go on.
    Resume,
}

impl Command {
    const EVERY: [Command; 2] = [Command::Pause, Command::Resume];

    /// The line, without its end.
    pub fn line(self) -> &'static str {
        match self {
            Command::Pause => "pause",
            Command::Resume => "resume",
        }
    }

    /// The command `line` is, or `None` for a line that is none.
    fn parse(line: &str) -> Option<Command> {
        Command::EVERY
            .into_iter()
            .find(|command| command.line() == line)
    }
}

/// What kind of call waits for the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    /// It keeps a checkpoint.
    Write,
    /// It renews leases: after a pause, once no write waits.
    Renewal,
    Other,
}

/// Whether the store may be reached.
#[derive(Default)]
struct Passage {
    /// A halt was reached.
    halted: bool,
    paused: bool,
    /// The writes that wait for the pause to end, or have yet to go on since it did.
    writes: usize,
}

impl Passage {
    /// Whether `call` is to wait.
    fn holds(&self, call: Call) -> bool {
        self.halted
            || match call {
                Call::Write | Call::Other => self.paused,
                Call::Renewal => self.paused || self.writes > 0,
            }
    }
}

/// What a server counts of its work toward its halt, whichever machine's sessions did it.
#[derive(Default)]
struct Counts {
    loads: AtomicU64,
    checkpoints: AtomicU64,
    sends: AtomicU64,
    acknowledgements: AtomicU64,
    expiries: AtomicU64,
    marks: AtomicU64,
}

/// A server watched. See the module documentation.
pub(crate) struct Failpoints {
    halt: Option<Halt>,
    counts: Counts,
    passage: Mutex<Passage>,
    changed: Condvar,
    /// Where the reports go: standard output, or a test's own list.
    out: Box<dyn Fn(&Report) + Send + Sync>,
}

fn say(report: &Report) {
    let mut out = std::io::stdout().lock();
    // A test that stopped reading has ended; there is no one left to tell. The line and its end
    // are one write, so what was read before a kill is whole.
    let _ = out
        .write_all(format!("{}\n", report.line()).as_bytes())
        .and_then(|()| out.flush());
}

impl Failpoints {
    /// The watch the process's environment asks for, its commands read from standard input from
    /// here on; `None` when it asks for none.
    pub(crate) fn from_environment() -> Result<Option<Arc<Self>>, Refusal> {
        let Ok(asked) = std::env::var(VARIABLE) else {
            return Ok(None);
        };
        let halt = match asked.as_str() {
            WATCH => None,
            text => Some(Halt::parse(text).ok_or_else(|| {
                Refusal::new(
                    exit::CONFIG,
                    format!("{VARIABLE} is neither \"{WATCH}\" nor a halt: \"{text}\""),
                )
            })?),
        };
        let watched = Arc::new(Self::new(halt, Box::new(say)));
        let paused = Arc::clone(&watched);
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                match line.as_deref().map(Command::parse) {
                    Ok(Some(command)) => paused.obey(command),
                    // Nothing else is a command, and a test's own mistake is seen as such.
                    Ok(None) => eprintln!("a line that is no command: {line:?}"),
                    Err(_) => return,
                }
            }
        });
        Ok(Some(watched))
    }

    fn new(halt: Option<Halt>, out: Box<dyn Fn(&Report) + Send + Sync>) -> Self {
        Self {
            halt,
            counts: Counts::default(),
            passage: Mutex::default(),
            changed: Condvar::new(),
            out,
        }
    }

    fn passage(&self) -> MutexGuard<'_, Passage> {
        self.passage.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, passage: MutexGuard<'a, Passage>) -> MutexGuard<'a, Passage> {
        self.changed
            .wait(passage)
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn obey(&self, command: Command) {
        self.passage().paused = match command {
            Command::Pause => true,
            Command::Resume => false,
        };
        self.changed.notify_all();
    }

    /// Wait until `call` may reach the store: past a pause, and never past a halt.
    fn pass(&self, call: Call) -> MutexGuard<'_, Passage> {
        let mut passage = self.passage();
        while passage.holds(call) {
            passage = self.wait(passage);
        }
        passage
    }

    /// Wait until a write of the sessions `keys` may reach the store, telling the test of each when
    /// a pause makes it wait.
    fn pass_write<'a>(&self, keys: impl Iterator<Item = &'a str>) {
        let paused = {
            let mut passage = self.passage();
            passage.writes += 1;
            passage.paused
        };
        // Counted before it is told, so a test that resumes the server on this word finds the
        // write ahead of every renewal.
        if paused {
            for key in keys {
                (self.out)(&Report::Waiting {
                    key: key.to_string(),
                });
            }
        }
        self.pass(Call::Write).writes -= 1;
        self.changed.notify_all();
    }

    /// Stop here if this is the halt: nothing passes any more, the test is told, and this thread
    /// waits to be killed.
    fn halt_at(&self, stage: Stage, at: u64) {
        let here = Halt { stage, at };
        if self.halt != Some(here) {
            return;
        }
        self.passage().halted = true;
        (self.out)(&Report::Halted(here));
        let mut passage = self.passage();
        loop {
            passage = self.wait(passage);
        }
    }

    fn reached(&self, counted: &AtomicU64, before: Stage) -> u64 {
        let n = counted.fetch_add(1, Ordering::SeqCst) + 1;
        self.halt_at(before, n);
        n
    }

    /// An envelope is about to be put in a mailbox: its number.
    pub(crate) fn before_send(&self) -> u64 {
        drop(self.pass(Call::Other));
        self.reached(&self.counts.sends, Stage::SendBefore)
    }

    pub(crate) fn after_send(&self, n: u64) {
        self.halt_at(Stage::SendAfter, n);
    }

    /// The server serves on `taken`.
    pub(crate) fn serving(&self, taken: &[(&'static str, SocketAddr)]) {
        (self.out)(&Report::Ready {
            taken: taken
                .iter()
                .map(|(listen, address)| (listen.to_string(), *address))
                .collect(),
        });
    }

    /// A pool told its host `text`.
    pub(crate) fn told(&self, text: &str) {
        (self.out)(&Report::Error(text.to_string()));
    }

    pub(crate) fn stopped(&self, saved: u64, not_saved: u64) {
        (self.out)(&Report::Stopped { saved, not_saved });
    }

    /// The number of the checkpoint `write` is, once the server did not halt before it; `None`
    /// for a removal, which is neither counted nor reported.
    fn checkpoint_before(&self, write: &Write<'_>) -> Option<u64> {
        if matches!(write.change, Change::Remove) {
            return None;
        }
        Some(self.reached(&self.counts.checkpoints, Stage::CheckpointBefore))
    }

    /// Report checkpoint `n` of `key`, written under `fence`, as the store decided it: its
    /// version, or why it was refused; and halt after one that is durable.
    fn checkpoint_after(&self, key: &str, fence: u64, n: u64, decided: Result<u64, &WriteError>) {
        match decided {
            Ok(version) => {
                (self.out)(&Report::Wrote {
                    key: key.to_string(),
                    version,
                    fence,
                });
                self.halt_at(Stage::CheckpointAfter, n);
            }
            Err(WriteError::Conflict(conflict)) => (self.out)(&Report::Refused {
                key: key.to_string(),
                fence,
                refusal: match conflict {
                    Conflict::Fence { .. } => Refused::Fence,
                    Conflict::Version { .. } => Refused::Version,
                    Conflict::Incarnation { .. } => Refused::Incarnation,
                    Conflict::Collected => Refused::Collected,
                },
            }),
            Err(WriteError::Failed(_)) => {}
        }
    }

    /// Halt after `n` reached `after`, once what it did is kept.
    fn after(&self, after: Stage, n: u64, kept: bool) {
        if kept {
            self.halt_at(after, n);
        }
    }
}

/// A pool's store, watched: every contract it keeps, it keeps watched.
pub(crate) struct Watched<S> {
    store: S,
    points: Arc<Failpoints>,
}

impl<S> Watched<S> {
    pub(crate) fn over(store: S, points: &Arc<Failpoints>) -> Self {
        Self {
            store,
            points: Arc::clone(points),
        }
    }

    /// The store, once a call that writes no session may reach it.
    fn reach(&self) -> &S {
        drop(self.points.pass(Call::Other));
        &self.store
    }

    /// The store, once a write of the sessions `keys` may reach it.
    fn reach_to_write<'a>(&self, keys: impl Iterator<Item = &'a str>) -> &S {
        self.points.pass_write(keys);
        &self.store
    }
}

impl<S: SessionStore> SessionStore for Watched<S> {
    fn machine(&self) -> &str {
        self.store.machine()
    }

    fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
        let store = self.reach();
        self.points.reached(&self.points.counts.loads, Stage::Load);
        store.get(key)
    }

    /// A load of the session with its rows is a load as [`Self::get`] is.
    fn load(&self, key: &str) -> Result<Option<Loaded>, Failure> {
        let store = self.reach();
        self.points.reached(&self.points.counts.loads, Stage::Load);
        store.load(key)
    }

    fn rows_of(
        &self,
        key: &str,
        table: &str,
        keys: &[Vec<u8>],
    ) -> Result<Vec<Option<TableRow>>, Failure> {
        self.reach().rows_of(key, table, keys)
    }

    fn rows_after(
        &self,
        key: &str,
        after: Option<(&str, &[u8])>,
        limit: usize,
    ) -> Result<Vec<TableRows>, Failure> {
        self.reach().rows_after(key, after, limit)
    }

    /// A piece of a table no write names yet: no checkpoint, and nothing a session is told of.
    fn stage(&self, key: &str, stage: &StagedPiece<'_>) -> Result<Staged, WriteError> {
        self.reach().stage(key, stage)
    }

    /// Asks nothing of the medium, so it is no call that could find it away.
    fn arrange(&self, key: &str, table: &str, rows: &mut [TableRow]) {
        self.store.arrange(key, table, rows);
    }

    fn let_go(&self, now_ms: u64, limit: usize) -> Result<bool, Failure> {
        self.reach().let_go(now_ms, limit)
    }

    /// A checkpoint (a write that keeps the session) is reported and may halt; a removal is
    /// passed on as it is.
    fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
        let store = self.reach_to_write(std::iter::once(key));
        let Some(n) = self.points.checkpoint_before(write) else {
            return store.write(key, write);
        };
        let written = store.write(key, write);
        self.points.checkpoint_after(
            key,
            write.fence,
            n,
            written.as_ref().map(|done| done.version),
        );
        written
    }

    /// A batch (docs/adr/0109, D15) halts and reports as its items would one by one: each
    /// checkpoint and acknowledgement of it may halt before the batch's transaction, and, once
    /// the transaction is durable and before any session is told, after it, in the batch's order.
    /// The committer adds no point of its own between them: a commit is durable or not, and its
    /// answers are told only after it.
    fn write_many(&self, batch: &[Batched<'_>]) -> Result<Vec<Decided>, Failure> {
        let store = self.reach_to_write(batch.iter().filter_map(|item| match item {
            Batched::Write { key, .. } => Some(*key),
            Batched::Acknowledge { .. } => None,
        }));
        let numbered: Vec<Option<u64>> = batch
            .iter()
            .map(|item| match item {
                Batched::Write { write, .. } => self.points.checkpoint_before(write),
                Batched::Acknowledge { .. } => Some(
                    self.points
                        .reached(&self.points.counts.acknowledgements, Stage::AckBefore),
                ),
            })
            .collect();
        let decided = store.write_many(batch)?;
        for ((item, n), done) in batch.iter().zip(&numbered).zip(&decided) {
            let Some(n) = *n else {
                continue;
            };
            match item {
                Batched::Write { key, write } => {
                    let version = match done {
                        Ok(Committed::Written(written)) => Ok(written.version),
                        Ok(Committed::Acknowledged(_)) => continue,
                        Err(refused) => Err(refused),
                    };
                    self.points.checkpoint_after(key, write.fence, n, version);
                }
                Batched::Acknowledge { .. } => self.points.after(Stage::AckAfter, n, done.is_ok()),
            }
        }
        Ok(decided)
    }

    fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
        self.reach().due_before(ms, limit)
    }

    fn indexed(&self, key: &str) -> String {
        self.store.indexed(key)
    }

    /// Not a load: the pool names what came due before it takes the key's lease and loads it.
    fn key_of(&self, indexed: &str) -> Result<Option<String>, Failure> {
        self.reach().key_of(indexed)
    }

    fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        self.reach().indexed_after(after, limit)
    }

    fn acquire(
        &self,
        key: &str,
        owner: &str,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Lease, AcquireError> {
        self.reach().acquire(key, owner, ttl_ms, now_ms)
    }

    fn renew(&self, key: &str, fence: u64, ttl_ms: u64, now_ms: u64) -> Result<Lease, LeaseError> {
        drop(self.points.pass(Call::Renewal));
        self.store.renew(key, fence, ttl_ms, now_ms)
    }

    fn renew_many(
        &self,
        held: &[HeldLease<'_>],
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Vec<Result<Lease, LeaseError>>, Failure> {
        drop(self.points.pass(Call::Renewal));
        self.store.renew_many(held, ttl_ms, now_ms)
    }

    fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
        self.reach().release(key, fence)
    }

    fn release_many(&self, held: &[HeldLease<'_>]) -> Result<Vec<Result<(), LeaseError>>, Failure> {
        self.reach().release_many(held)
    }

    fn append(
        &self,
        appends: &[Append<'_>],
        now_ms: u64,
    ) -> Result<Vec<Option<Appended>>, Failure> {
        self.reach().append(appends, now_ms)
    }

    fn outbox(&self, client: &str) -> Result<Option<Outbox>, Failure> {
        self.reach().outbox(client)
    }

    fn open_outbox(&self, client: &str, incarnation: &str, now_ms: u64) -> Result<Outbox, Failure> {
        self.reach().open_outbox(client, incarnation, now_ms)
    }

    /// An acknowledgement of a durable client may halt before or after it deletes, durably, what
    /// it covers.
    fn acknowledge(
        &self,
        client: &str,
        incarnation: &str,
        through: u64,
        now_ms: u64,
    ) -> Result<u64, Failure> {
        let store = self.reach();
        let n = self
            .points
            .reached(&self.points.counts.acknowledgements, Stage::AckBefore);
        let deleted = store.acknowledge(client, incarnation, through, now_ms);
        self.points.after(Stage::AckAfter, n, deleted.is_ok());
        deleted
    }

    /// An expiry may halt before or after it ran, durably.
    fn expire(&self, client: &str, before_ms: u64, limit: usize) -> Result<Expiry, Failure> {
        let store = self.reach();
        let n = self
            .points
            .reached(&self.points.counts.expiries, Stage::ExpireBefore);
        let expiry = store.expire(client, before_ms, limit);
        self.points.after(Stage::ExpireAfter, n, expiry.is_ok());
        expiry
    }

    fn notes(&self, key: &str) -> Result<Vec<Note>, Failure> {
        self.reach().notes(key)
    }

    fn outbox_clients_after(
        &self,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<String>, Failure> {
        self.reach().outbox_clients_after(after, limit)
    }

    fn reseal_entry(
        &self,
        client: &str,
        number: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        self.reach().reseal_entry(client, number, held, envelope)
    }

    fn reseal_note(
        &self,
        key: &str,
        id: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        self.reach().reseal_note(key, id, held, envelope)
    }
}

/// The queues of the machines a server serves bound to each other over its store
/// (docs/adr/0182): a reader's mark may halt before or after it is kept, durably.
impl<S: QueueStore> QueueStore for Watched<S> {
    fn identity(&self) -> Result<String, Failure> {
        self.reach().identity()
    }

    fn queued(&self, queue: Queue<'_>, after: u64, limit: usize) -> Result<QueuePage, Failure> {
        self.reach().queued(queue, after, limit)
    }

    fn queue_depth(&self, queue: Queue<'_>) -> Result<u64, Failure> {
        self.reach().queue_depth(queue)
    }

    fn queue_read_through(&self, queue: Queue<'_>) -> Result<u64, Failure> {
        self.reach().queue_read_through(queue)
    }

    fn keep_queue_read(&self, queue: Queue<'_>, position: u64) -> Result<u64, Failure> {
        let store = self.reach();
        let n = self
            .points
            .reached(&self.points.counts.marks, Stage::MarkBefore);
        let kept = store.keep_queue_read(queue, position);
        self.points.after(Stage::MarkAfter, n, kept.is_ok());
        kept
    }

    fn queues_after(
        &self,
        after: Option<Queue<'_>>,
        limit: usize,
    ) -> Result<Vec<QueueName>, Failure> {
        self.reach().queues_after(after, limit)
    }

    fn reseal_queued(
        &self,
        queue: Queue<'_>,
        position: u64,
        held: &[u8],
        envelope: &[u8],
    ) -> Result<bool, Failure> {
        self.reach().reseal_queued(queue, position, held, envelope)
    }
}

impl<S: JournalStore> JournalStore for Watched<S> {
    fn store_identity(&self) -> Result<String, Failure> {
        self.reach().store_identity()
    }

    fn after(&self, position: u64, limit: usize) -> Result<JournalPage, Failure> {
        self.reach().after(position, limit)
    }

    fn stream(&self, stream: Stream<'_>, after: u64, limit: usize) -> Result<JournalPage, Failure> {
        self.reach().stream(stream, after, limit)
    }

    fn position_at(&self, ms: u64) -> Result<u64, Failure> {
        self.reach().position_at(ms)
    }

    fn as_of(
        &self,
        stream: Stream<'_>,
        as_of: &AsOf,
        after: AsOfCursor,
        limit: usize,
    ) -> Result<JournalPage, AsOfError> {
        self.reach().as_of(stream, as_of, after, limit)
    }

    fn observe(
        &self,
        name: &str,
        origin: &str,
        version: &[u8],
        fact: &Fact<'_>,
        now_ms: u64,
    ) -> Result<Observation, Failure> {
        self.reach().observe(name, origin, version, fact, now_ms)
    }

    fn reseal_journaled(&self, position: u64, held: &[u8], data: &[u8]) -> Result<bool, Failure> {
        self.reach().reseal_journaled(position, held, data)
    }

    fn read_through(&self, reader: &str) -> Result<u64, Failure> {
        self.reach().read_through(reader)
    }

    fn keep_read(&self, reader: &str, position: u64) -> Result<u64, Failure> {
        self.reach().keep_read(reader, position)
    }
}

impl<S: MembershipStore> MembershipStore for Watched<S> {
    fn offer_as(
        &self,
        member: &str,
        join: &Join<'_>,
        ttl_ms: u64,
        now_ms: u64,
    ) -> Result<Joined, Failure> {
        self.reach().offer_as(member, join, ttl_ms, now_ms)
    }

    fn admit_as(
        &self,
        member: &str,
        exchange: &Exchange<'_>,
        terms: Terms,
        now_ms: u64,
    ) -> Result<Admission, Failure> {
        self.reach().admit_as(member, exchange, terms, now_ms)
    }

    fn judge_offer(
        &self,
        member: &str,
        incarnation: u64,
        most: u32,
        now_ms: u64,
    ) -> Result<Judging, Failure> {
        self.reach().judge_offer(member, incarnation, most, now_ms)
    }

    fn membership(&self, member: &str) -> Result<Membership, Failure> {
        self.reach().membership(member)
    }

    fn end_expired(&self, before_ms: u64, limit: usize) -> Result<Vec<Ended>, Failure> {
        self.reach().end_expired(before_ms, limit)
    }

    fn end_revoked(&self, revocation: Revocation<'_>) -> Result<Vec<RevokedMember>, Failure> {
        self.reach().end_revoked(revocation)
    }

    fn renew_delegation(
        &self,
        member: &str,
        incarnation: u64,
        person: PersonKey<'_>,
        until_ms: u64,
        now_ms: u64,
    ) -> Result<Renewal, Failure> {
        self.reach()
            .renew_delegation(member, incarnation, person, until_ms, now_ms)
    }

    fn delegated_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
        self.reach().delegated_after(after, limit)
    }

    fn reseal_delegation(
        &self,
        member: &str,
        incarnation: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        self.reach()
            .reseal_delegation(member, incarnation, held, sealed)
    }

    fn member_entry(&self, member: &str) -> String {
        self.store.member_entry(member)
    }

    fn credential_entry(&self, credential: &str) -> String {
        self.store.credential_entry(credential)
    }

    fn settle(&self, settling: &[Settling<'_>]) -> Result<Settlement, Failure> {
        self.reach().settle(settling)
    }

    fn keep_address_secret(&self, drawn: &[u8]) -> Result<AddressSecret, Failure> {
        self.reach().keep_address_secret(drawn)
    }

    fn address_secret(&self) -> Result<Option<Vec<u8>>, Failure> {
        self.reach().address_secret()
    }

    fn reseal_address_secret(&self, held: &[u8], sealed: &[u8]) -> Result<bool, Failure> {
        self.reach().reseal_address_secret(held, sealed)
    }
}

/// The subscriptions and the values of a pool that publishes: a value is written by the checkpoint
/// that made it, so its points are the checkpoint's.
impl<S: SubscriptionStore> SubscriptionStore for Watched<S> {
    fn subscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        named: Named<'_>,
        max_subscriptions: u64,
        now_ms: u64,
    ) -> Result<Subscribing, Failure> {
        self.reach().subscribe(
            member,
            incarnation,
            number,
            named,
            max_subscriptions,
            now_ms,
        )
    }

    fn unsubscribe(
        &self,
        member: &str,
        incarnation: u64,
        number: u64,
        now_ms: u64,
    ) -> Result<bool, Failure> {
        self.reach()
            .unsubscribe(member, incarnation, number, now_ms)
    }

    fn subscriptions(
        &self,
        member: &str,
        incarnation: u64,
        now_ms: u64,
    ) -> Result<Vec<Subscription>, Failure> {
        self.reach().subscriptions(member, incarnation, now_ms)
    }

    fn subscribed_after(
        &self,
        after: Option<(u64, u64)>,
        limit: usize,
    ) -> Result<Vec<(u64, Subscription)>, Failure> {
        self.reach().subscribed_after(after, limit)
    }

    fn reseal_subscription(
        &self,
        incarnation: u64,
        number: u64,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        self.reach()
            .reseal_subscription(incarnation, number, held, sealed)
    }
}

impl<S: ValueStore> ValueStore for Watched<S> {
    fn changelog(&self, key: &str, of: Published<'_>) -> Result<Option<Changelog>, Failure> {
        self.reach().changelog(key, of)
    }

    fn owed_together(
        &self,
        key: &str,
        asked: &[(Published<'_>, Cursor<'_>)],
        limit: usize,
    ) -> Result<Vec<Option<Owing>>, Failure> {
        self.reach().owed_together(key, asked, limit)
    }

    fn value_rows_after(
        &self,
        after: Option<&RowPlace>,
        limit: usize,
    ) -> Result<Vec<RowPlace>, Failure> {
        self.reach().value_rows_after(after, limit)
    }

    fn sealed_value_row(&self, place: &RowPlace) -> Result<Option<SealedRow>, Failure> {
        self.reach().sealed_value_row(place)
    }

    fn reseal_value_row(
        &self,
        place: &RowPlace,
        held: &SealedRow,
        sealed: &SealedRow,
    ) -> Result<bool, Failure> {
        self.reach().reseal_value_row(place, held, sealed)
    }
}

impl<S: BlobStore> BlobStore for Watched<S> {
    fn stage_blob(&self, holder: Holder<'_>, bound: u64, until_ms: u64) -> Result<u64, Failure> {
        self.reach().stage_blob(holder, bound, until_ms)
    }

    fn keep_chunk(
        &self,
        place: ChunkPlace,
        chunk: &Chunk,
        now_ms: u64,
        until_ms: u64,
    ) -> Result<bool, Failure> {
        self.reach().keep_chunk(place, chunk, now_ms, until_ms)
    }

    fn finish_blob(&self, finishing: &Finishing<'_>) -> Result<bool, Failure> {
        self.reach().finish_blob(finishing)
    }

    fn change_grants(&self, changes: &[GrantChange<'_>]) -> Result<bool, Failure> {
        self.reach().change_grants(changes)
    }

    fn held_blob(
        &self,
        holder: Holder<'_>,
        handle: &str,
        now_ms: u64,
    ) -> Result<Option<HeldBlob>, Failure> {
        self.reach().held_blob(holder, handle, now_ms)
    }

    fn blob_usage(&self, holder: Holder<'_>, now_ms: u64) -> Result<BlobUsage, Failure> {
        self.reach().blob_usage(holder, now_ms)
    }

    fn chunk_digests(&self, chunks: u64) -> Result<Vec<ChunkDigest>, Failure> {
        self.reach().chunk_digests(chunks)
    }

    fn chunk(&self, place: ChunkPlace) -> Result<Option<Chunk>, Failure> {
        self.reach().chunk(place)
    }

    fn mark_corrupt(&self, chunks: u64) -> Result<bool, Failure> {
        self.reach().mark_corrupt(chunks)
    }

    fn sweep_blobs(&self, now_ms: u64, limit: usize) -> Result<bool, Failure> {
        self.reach().sweep_blobs(now_ms, limit)
    }

    fn blobs_after(&self, after: Option<u64>, limit: usize) -> Result<Vec<BlobRow>, Failure> {
        self.reach().blobs_after(after, limit)
    }

    fn reseal_blob(&self, blob: u64, held: &BlobForm, sealed: &BlobForm) -> Result<bool, Failure> {
        self.reach().reseal_blob(blob, held, sealed)
    }

    fn chunks_after(
        &self,
        after: Option<ChunkPlace>,
        limit: usize,
    ) -> Result<Vec<ChunkPlace>, Failure> {
        self.reach().chunks_after(after, limit)
    }

    fn reseal_chunk(
        &self,
        place: ChunkPlace,
        held: &Chunk,
        sealed: &Chunk,
    ) -> Result<bool, Failure> {
        self.reach().reseal_chunk(place, held, sealed)
    }

    fn blob_grants_after(
        &self,
        after: Option<&GrantPlace>,
        limit: usize,
    ) -> Result<Vec<GrantRow>, Failure> {
        self.reach().blob_grants_after(after, limit)
    }

    fn blob_grants_of(&self, holder: Holder<'_>) -> Result<Vec<GrantRow>, Failure> {
        self.reach().blob_grants_of(holder)
    }

    fn blob_grant(&self, place: &GrantPlace) -> Result<Option<GrantRow>, Failure> {
        self.reach().blob_grant(place)
    }

    fn reseal_blob_grant(
        &self,
        place: &GrantPlace,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        self.reach().reseal_blob_grant(place, held, sealed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sce_rust_session_store::MemoryStore;
    use std::sync::mpsc;
    use std::time::Duration;

    const NOW: u64 = 1_700_000_000_000;

    /// How long these tests wait for what is to come.
    const PATIENCE: Duration = Duration::from_secs(30);

    /// A store watched, and what the watch said.
    fn watched(
        halt: Option<Halt>,
    ) -> (
        Arc<Watched<MemoryStore>>,
        Arc<Failpoints>,
        mpsc::Receiver<Report>,
    ) {
        let (said, reports) = mpsc::channel();
        let said = Mutex::new(said);
        let points = Arc::new(Failpoints::new(
            halt,
            Box::new(move |report| {
                let _ = said
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .send(report.clone());
            }),
        ));
        let store = Arc::new(Watched::over(MemoryStore::new(), &points));
        (store, points, reports)
    }

    fn put(
        store: &dyn SessionStore,
        key: &str,
        version: u64,
        fence: u64,
    ) -> Result<u64, WriteError> {
        store
            .write(key, &Write::put(b"state", None, version, fence))
            .map(|written| written.version)
    }

    #[test]
    fn every_report_is_read_back_as_the_report_it_writes() {
        for report in [
            Report::Ready { taken: Vec::new() },
            Report::Ready {
                taken: vec![
                    ("127.0.0.1:0".to_string(), "127.0.0.1:41".parse().unwrap()),
                    ("[::1]:8443".to_string(), "[::1]:42".parse().unwrap()),
                ],
            },
            Report::Wrote {
                key: "s12".to_string(),
                version: 40,
                fence: 7,
            },
            Report::Refused {
                key: "v0".to_string(),
                fence: 3,
                refusal: Refused::Fence,
            },
            Report::Refused {
                key: "v0".to_string(),
                fence: 3,
                refusal: Refused::Version,
            },
            Report::Refused {
                key: "v0".to_string(),
                fence: 3,
                refusal: Refused::Incarnation,
            },
            Report::Refused {
                key: "v0".to_string(),
                fence: 3,
                refusal: Refused::Collected,
            },
            Report::Waiting {
                key: "v0".to_string(),
            },
            // The one session of a pool that tells none apart has the empty key, and a key read
            // out of a request is the text the request holds.
            Report::Wrote {
                key: String::new(),
                version: 2,
                fence: 1,
            },
            Report::Wrote {
                key: "room 7 1 ".to_string(),
                version: 2,
                fence: 1,
            },
            Report::Refused {
                key: String::new(),
                fence: 3,
                refusal: Refused::Fence,
            },
            Report::Waiting { key: String::new() },
            Report::Error("the lease of a session was lost".to_string()),
            Report::Stopped {
                saved: 12,
                not_saved: 0,
            },
        ]
        .into_iter()
        .chain(Stage::EVERY.map(|stage| Report::Halted(Halt { stage, at: 12 })))
        {
            assert_eq!(
                Report::parse(&report.line()),
                Some(report.clone()),
                "{report:?}"
            );
        }
        assert_eq!(
            Report::Error("two\nlines".to_string()).line(),
            "error two lines",
            "a report is one line, whatever its text holds"
        );
        assert_eq!(
            Report::Waiting {
                key: "two\nlines".to_string()
            }
            .line(),
            "waiting two lines",
            "a report is one line, whatever its key holds"
        );
        assert_eq!(Report::parse("sent 00"), None);
        assert_eq!(Report::parse("halt load:0"), None, "a halt counts from 1");
        for command in Command::EVERY {
            assert_eq!(Command::parse(command.line()), Some(command));
        }
        assert_eq!(Command::parse("pause 2500"), None);
    }

    /// Red if a halt stops its own thread alone: another session would go on writing, and the
    /// store would hold what the server did after the point the test chose.
    #[test]
    fn nothing_reaches_the_store_after_a_halt() {
        let halt = Halt {
            stage: Stage::CheckpointAfter,
            at: 1,
        };
        let (store, _points, reports) = watched(Some(halt));
        let mut leases = Vec::new();
        for key in ["a", "b"] {
            leases.push(store.acquire(key, "p", 60_000, NOW).expect("a lease"));
        }
        let (fence_a, fence_b) = (leases[0].fence, leases[1].fence);
        let halted = Arc::clone(&store);
        std::thread::spawn(move || put(&*halted, "a", 0, fence_a));
        assert!(matches!(
            reports.recv_timeout(Duration::from_secs(30)),
            Ok(Report::Wrote { .. })
        ));
        assert_eq!(
            reports.recv_timeout(Duration::from_secs(30)),
            Ok(Report::Halted(halt))
        );
        let (done, wrote) = mpsc::channel();
        let other = Arc::clone(&store);
        std::thread::spawn(move || done.send(put(&*other, "b", 0, fence_b).is_ok()));
        assert!(
            wrote.recv_timeout(Duration::from_millis(200)).is_err(),
            "a write passed the halt"
        );
    }

    /// Red if a pause lets a checkpoint by, or tells no one that it waits: the test that resumes the
    /// server on that word would never hear it.
    #[test]
    fn a_checkpoint_that_waits_for_a_pause_is_told_and_written_once_it_ends() {
        let (store, points, reports) = watched(None);
        let held = store.acquire("a", "p", 100, NOW).expect("a lease");
        points.obey(Command::Pause);
        let writing = Arc::clone(&store);
        let written = std::thread::spawn(move || put(&*writing, "a", 0, held.fence));
        assert_eq!(
            reports.recv_timeout(PATIENCE),
            Ok(Report::Waiting {
                key: "a".to_string()
            })
        );
        assert!(
            reports.recv_timeout(Duration::from_millis(100)).is_err(),
            "a write passed the pause"
        );
        points.obey(Command::Resume);
        assert!(written.join().expect("the write").is_ok());
        assert!(matches!(
            reports.recv_timeout(PATIENCE),
            Ok(Report::Wrote { .. })
        ));
    }

    /// Red if a pause's renewals do not wait for the writes that waited in it: a process that
    /// stalled would learn that it lost its lease, and never make the write whose refusal the fence
    /// is for.
    #[test]
    fn a_lease_is_renewed_only_once_no_write_waits() {
        let (store, points, _reports) = watched(None);
        let held = store.acquire("a", "p", 100, NOW).expect("a lease");
        points.obey(Command::Pause);
        points.passage().writes = 1;
        let (renewed, renewals) = mpsc::channel();
        std::thread::spawn(move || {
            let lease = HeldLease {
                key: "a",
                fence: held.fence,
            };
            let decided = store.renew_many(&[lease], 100, NOW + 50);
            renewed.send(decided.is_ok_and(|decided| matches!(decided.as_slice(), [Ok(_)])))
        });
        points.obey(Command::Resume);
        assert!(
            renewals.recv_timeout(Duration::from_millis(100)).is_err(),
            "a write waits"
        );
        points.passage().writes = 0;
        points.changed.notify_all();
        assert_eq!(renewals.recv_timeout(PATIENCE), Ok(true));
    }

    /// The report of a checkpoint a later lease fenced out, by which the suite tells that a stale
    /// process wrote nothing.
    #[test]
    fn a_checkpoint_under_an_old_fence_is_reported_refused() {
        let (store, _points, reports) = watched(None);
        let old = store.acquire("a", "p", 100, NOW).expect("a lease");
        store
            .acquire("a", "q", 100, NOW + 200)
            .expect("a lease that ran out is another's to take");
        assert!(put(&*store, "a", 0, old.fence).is_err());
        assert_eq!(
            reports.try_recv(),
            Ok(Report::Refused {
                key: "a".to_string(),
                fence: old.fence,
                refusal: Refused::Fence,
            })
        );
    }
}
