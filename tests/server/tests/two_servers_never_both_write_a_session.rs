// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Two server processes serve one store, and never both write a session (docs/adr/0107, decision
//! D10, its fourth bullet; D6's fencing).
//!
//! A client asks both at random, and asks the other when one says the session is served elsewhere
//! or does not answer. Three times, one server stalls (it reaches its store for nothing, and renews
//! no lease) right after it served a session of its own; the other takes the session over once the
//! stalled server's lease ran out, and the stalled server is handed a request for that session,
//! which it runs on the state it still holds. Only once it says the save of that run waits does it
//! go on, and the save is the first thing it does: the store refuses it by its fence. That is the
//! case fencing exists for (Kleppmann's analysis of distributed locks, which the session store
//! follows): the clock decides when a key may be taken over, the fence decides whose writes land.
//!
//! The client is bound to each server on its own, and a binding carries one exchange after another,
//! so an exchange in flight when the stall begins would hold back the request the stalled server is
//! to be handed. So would one carried again for what the server did not take in (docs/adr/0248,
//! D5: a session the other server holds), which the binding goes on with after it has answered what
//! came later. The server to be stalled is therefore given a client that holds nothing, once every
//! request was answered, and what that client asks before the stall is answered first.
//!
//! The client asks for as long as the run takes, and a session holds the tags of so many requests
//! and answers no more ([`REQUESTS_OF_ONE`]). So it goes on with a new session before one is full.
//!
//! What the servers report of every write the store took is then held to the fencing rule: for
//! each session, in the order the store took them, the fences never go back, and each fence is
//! one server's. The store, read when both stopped, holds every answered request once, where its
//! reply said it stands, and every copy of a reply is the first one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::SqliteStore;
use sce_server_suite::draw::{seed_for, Draw};
use sce_server_suite::ledger::{kept_by_key, take_data, DEDUP_WINDOW, TAKE};
use sce_server_suite::process::{Program, Reported, ServerOptions, ServerProcess};
use sce_server_suite::protocol::{Refused, Report};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::wire::{self, Ids, Request, Seen};

/// The program of both servers (tests/server/deployments/ledger_pair): a session stays in memory,
/// and its lease is renewed, until its server stalls.
const SERVER: Program = sce_server_suite::program!(ledger_pair);

/// How long a lease lasts unless it is renewed.
const LEASE_TTL_MS: u64 = SERVER.declared.lease_ttl_ms;

/// How long a request goes unanswered before the client asks again.
const UNANSWERED_MS: u64 = 1_200;

/// How long a request refused for now waits before the client asks again.
const REFUSED_MS: u64 = 200;

/// How long the client waits for any one thing it expects.
const PATIENCE: Duration = Duration::from_secs(30);

/// The sessions the background traffic asks of, and what the sessions that follow each of them are
/// named after ([`Pair::background_key`]).
const KEYS: [&str; 6] = ["k0", "k1", "k2", "k3", "k4", "k5"];

/// The most requests this scenario sends one session: fewer than it remembers the envelopes of, as
/// [`DEDUP_WINDOW`] asks of every scenario, and so fewer than the tags it holds
/// (tests/server/documents/ledger.scxml). One more than those is an error of the machine, which
/// answers nothing.
const REQUESTS_OF_ONE: usize = DEDUP_WINDOW as usize - 1;

/// The two servers' lease owners.
const OWNERS: [&str; 2] = ["a", "b"];

/// A request and what came of it.
struct Asked {
    key: String,
    tag: String,
    request: Request,
    /// The server it must go to, every time, if any.
    pinned: Option<usize>,
    /// When to ask again if it is still unanswered.
    again_at: Instant,
    /// The first `Ok` reply, and the server that sent it.
    answer: Option<(usize, Seen)>,
}

/// A checkpoint a server reported the store took.
#[derive(Debug, Clone)]
struct Write {
    server: usize,
    key: String,
    version: u64,
    fence: u64,
}

/// Both servers and the client that asks them.
struct Pair {
    servers: [Option<ServerProcess>; 2],
    /// The store both keep.
    store: PathBuf,
    asked: Vec<Asked>,
    /// How many requests each session was sent.
    asked_of: BTreeMap<String, usize>,
    by_wire: BTreeMap<[u8; 16], usize>,
    writes: Vec<Write>,
    refused: Vec<(usize, String, Refused)>,
    /// The sessions a stalled server said it waits to write.
    waiting: Vec<(usize, String)>,
    /// Copies of a reply that differ from the first, by request.
    differing: Vec<String>,
    errors: Vec<String>,
    ids: Ids,
    draw: Draw,
    seed: u64,
    /// The server that is stalled.
    stalled: Option<usize>,
    background: u64,
}

impl Pair {
    /// What the server `which` of the store `store` is started with.
    fn options_of(which: usize, store: PathBuf) -> ServerOptions {
        ServerOptions {
            owner: OWNERS[which].to_string(),
            ..ServerOptions::new(SERVER, store)
        }
    }

    fn options(&self, which: usize) -> ServerOptions {
        Pair::options_of(which, self.store.clone())
    }

    fn start(scratch: &Scratch, seed: u64) -> Pair {
        let start = |which: usize| {
            let owner = OWNERS[which];
            let options = Pair::options_of(which, scratch.store());
            let server = ServerProcess::start(&options)
                .unwrap_or_else(|error| panic!("the server {owner} could not be started: {error}"));
            if let Err(why) = server.await_ready(PATIENCE) {
                panic!("the server {owner}: {why}");
            }
            server
        };
        // One after the other: the first makes the store's file, the second opens it.
        let first = start(0);
        let second = start(1);
        Pair {
            servers: [Some(first), Some(second)],
            store: scratch.store(),
            asked: Vec::new(),
            asked_of: BTreeMap::new(),
            by_wire: BTreeMap::new(),
            writes: Vec::new(),
            refused: Vec::new(),
            waiting: Vec::new(),
            differing: Vec::new(),
            errors: Vec::new(),
            ids: Ids::new(seed),
            draw: Draw::new(seed),
            seed,
            stalled: None,
            background: 0,
        }
    }

    fn summary(&self) -> String {
        format!(
            "seed {} (SCE_SERVER_SUITE_SEED={} draws it again), asked of each session \
             {:?}, {} writes, {} refused, the first errors {:?}",
            self.seed,
            self.seed,
            self.asked_of,
            self.writes.len(),
            self.refused.len(),
            self.errors.iter().take(10).collect::<Vec<_>>()
        )
    }

    /// What the store holds of the session a request that went unanswered was for, which tells one
    /// no server took in from one whose session took it in, or could not, and said nothing.
    fn held_of(&self, asked: &Asked) -> String {
        let kept = SqliteStore::open(&self.store)
            .map_err(|failure| failure.to_string())
            .and_then(|store| kept_by_key(&store, [asked.key.clone()]));
        match kept {
            Ok(kept) => {
                let tags = &kept[&asked.key];
                let times = tags.iter().filter(|tag| **tag == asked.tag).count();
                format!(
                    "the store holds {} tags of {}, this one {times} times",
                    tags.len(),
                    asked.key
                )
            }
            Err(why) => format!("what the store holds of {} is not known: {why}", asked.key),
        }
    }

    /// A server that is not stalled: `preferred` unless it is, the other otherwise.
    fn serving(&self, preferred: usize) -> usize {
        if self.stalled == Some(preferred) {
            1 - preferred
        } else {
            preferred
        }
    }

    /// Ask the session `key` to take `tag`: of `to` if given (and every time after, if `pinned`),
    /// of a server drawn at random otherwise.
    fn ask(&mut self, key: &str, tag: &str, to: Option<usize>, pinned: bool) -> usize {
        let of_key = self.asked_of.entry(key.to_string()).or_default();
        *of_key += 1;
        assert!(
            *of_key <= REQUESTS_OF_ONE,
            "the scenario sends {key} more requests than a session answers"
        );
        let request = wire::request(&mut self.ids, TAKE, &take_data(key, tag, &[]));
        let index = self.asked.len();
        self.by_wire.insert(request.wire_id, index);
        self.asked.push(Asked {
            key: key.to_string(),
            tag: tag.to_string(),
            request,
            pinned: to.filter(|_| pinned),
            again_at: Instant::now(),
            answer: None,
        });
        let first = match to {
            Some(to) => to,
            None => {
                let drawn = usize::from(self.draw.chance(50));
                self.serving(drawn)
            }
        };
        self.send(first, index);
        index
    }

    /// The session a request of the background is for: the last of those named after `slot`, or
    /// the one after it when that was sent all it is to be.
    fn background_key(&self, slot: &str) -> String {
        core::iter::once(slot.to_string())
            .chain((1..).map(|next| format!("{slot}-{next}")))
            .find(|key| self.asked_of.get(key).copied().unwrap_or_default() < REQUESTS_OF_ONE)
            .expect("the names do not end")
    }

    fn send(&mut self, to: usize, index: usize) {
        let asked = &mut self.asked[index];
        asked.again_at = Instant::now() + Duration::from_millis(UNANSWERED_MS);
        if let Some(server) = &self.servers[to] {
            server.send(&asked.request.bytes);
        }
    }

    /// Give the server `which` a client that holds nothing left to carry.
    fn begin_anew(&mut self, which: usize) {
        let options = self.options(which);
        if let Some(server) = &mut self.servers[which] {
            server.begin_anew(&options);
        }
    }

    /// Stall the server `which`, until [`Self::resume`].
    fn stall(&mut self, which: usize) {
        if let Some(server) = &self.servers[which] {
            server.stall();
        }
        self.stalled = Some(which);
    }

    /// Have the stalled server go on.
    fn resume(&mut self) {
        if let Some(server) = self
            .stalled
            .take()
            .and_then(|which| self.servers[which].as_ref())
        {
            server.resume();
        }
    }

    /// Read what both servers report, ask again what went unanswered, and, with `background`,
    /// ask a session named after one of [`KEYS`] something every 25 milliseconds, for `period`.
    fn pump(&mut self, period: Duration, background: bool) {
        let until = Instant::now() + period;
        let mut next_background = Instant::now();
        while Instant::now() < until {
            self.step(background, &mut next_background);
        }
    }

    fn step(&mut self, background: bool, next_background: &mut Instant) {
        for which in 0..2 {
            let reported = self.servers[which]
                .as_ref()
                .and_then(|server| server.report_within(Duration::from_millis(5)));
            if let Some(reported) = reported {
                self.record(which, reported);
            }
        }
        let now = Instant::now();
        let owed: Vec<usize> = self
            .asked
            .iter()
            .enumerate()
            .filter(|(_, asked)| asked.answer.is_none() && asked.again_at <= now)
            .map(|(index, _)| index)
            .collect();
        for index in owed {
            let to = match self.asked[index].pinned {
                Some(pinned) => pinned,
                None => {
                    let drawn = usize::from(self.draw.chance(50));
                    self.serving(drawn)
                }
            };
            self.send(to, index);
        }
        if background && now >= *next_background {
            *next_background = now + Duration::from_millis(25);
            self.background += 1;
            let slot = *self.draw.pick(&KEYS);
            let key = self.background_key(slot);
            let tag = format!("{key}.b{}", self.background);
            self.ask(&key, &tag, None, false);
        }
    }

    fn record(&mut self, from: usize, reported: Reported) {
        match reported.report {
            Report::Sent(bytes) => {
                let Some(seen) = wire::read(bytes) else {
                    self.errors
                        .push(format!("{}: bytes that are no envelope", OWNERS[from]));
                    return;
                };
                let Some(index) = seen
                    .wire_id
                    .and_then(|wire_id| self.by_wire.get(&wire_id).copied())
                else {
                    self.errors
                        .push(format!("{}: a reply to nothing asked", OWNERS[from]));
                    return;
                };
                let asked = &mut self.asked[index];
                if !seen.is_ok_reply() {
                    if asked.answer.is_none() {
                        asked.again_at = Instant::now() + Duration::from_millis(REFUSED_MS);
                    }
                    return;
                }
                let differs = match &asked.answer {
                    None => None,
                    Some((_, first)) => (first.bytes != seen.bytes).then(|| {
                        format!(
                            "{} was answered {:?} and later {:?} by {}",
                            asked.tag, first.data, seen.data, OWNERS[from]
                        )
                    }),
                };
                if asked.answer.is_none() {
                    asked.answer = Some((from, seen));
                }
                if let Some(line) = differs {
                    self.differing.push(line);
                }
            }
            Report::Wrote {
                key,
                version,
                fence,
            } => self.writes.push(Write {
                server: from,
                key,
                version,
                fence,
            }),
            Report::Refused {
                key,
                fence: _,
                refusal,
            } => self.refused.push((from, key, refusal)),
            Report::Waiting { key } => self.waiting.push((from, key)),
            Report::Error(text) => self.errors.push(format!("{}: {text}", OWNERS[from])),
            // The exchange that carried it failed: ask again, of whichever server the draw says.
            Report::Unsent(bytes) => {
                let index = wire::read(bytes)
                    .and_then(|sent| sent.wire_id)
                    .and_then(|wire_id| self.by_wire.get(&wire_id).copied());
                if let Some(index) = index {
                    self.asked[index].again_at = Instant::now() + Duration::from_millis(REFUSED_MS);
                }
            }
            // Neither server halts, or is stopped but by `stop`.
            Report::Ready { .. } | Report::Halted(_) | Report::Stopped { .. } => {}
        }
    }

    /// Pump until the request `index` is answered; the server that answered.
    fn await_answer(&mut self, index: usize, background: bool) -> usize {
        let deadline = Instant::now() + PATIENCE;
        let mut next_background = Instant::now();
        loop {
            if let Some((by, _)) = &self.asked[index].answer {
                return *by;
            }
            assert!(
                Instant::now() < deadline,
                "{} was never answered: {}; {}",
                self.asked[index].tag,
                self.held_of(&self.asked[index]),
                self.summary()
            );
            self.step(background, &mut next_background);
        }
    }

    /// Pump, asking nothing new, until every request was answered.
    fn await_all(&mut self) {
        let unanswered: Vec<usize> = (0..self.asked.len())
            .filter(|index| self.asked[*index].answer.is_none())
            .collect();
        for index in unanswered {
            self.await_answer(index, false);
        }
    }

    /// Pump, asking nothing new, until `done` holds: `what` the server `which` is to do.
    fn await_that(&mut self, which: usize, what: &str, done: impl Fn(&Pair) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        let mut next_background = Instant::now();
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "the server {} never {what}; {}",
                OWNERS[which],
                self.summary()
            );
            self.step(false, &mut next_background);
        }
    }

    /// Stop both servers, and read what they had left to report.
    fn stop(&mut self) {
        for which in 0..2 {
            if let Some(server) = self.servers[which].take() {
                for reported in server.stop(PATIENCE).reported() {
                    self.record(which, reported);
                }
            }
        }
    }
}

/// The position a `take` reply says its request stands at.
fn position(data: &str) -> Option<usize> {
    match json::parse(data).ok()?.member("position") {
        Some(Value::Number(digits)) => digits.parse().ok(),
        _ => None,
    }
}

#[test]
fn two_servers_on_one_store_never_both_write_a_session() {
    let seed = seed_for("two_servers_on_one_store_never_both_write_a_session");
    let scratch = Scratch::new("two-servers");
    let mut pair = Pair::start(&scratch, seed);
    pair.pump(Duration::from_secs(2), true);

    let stalls = [0, 1, 0];
    for (round, stalled) in stalls.into_iter().enumerate() {
        let other = 1 - stalled;
        let key = format!("v{round}");
        // A session of the server about to stall: new, so no one else holds its lease.
        pair.await_all();
        pair.begin_anew(stalled);
        let first = pair.ask(&key, &format!("{key}.0"), Some(stalled), true);
        let by = pair.await_answer(first, false);
        assert_eq!(by, stalled, "{}", pair.summary());

        pair.stall(stalled);
        pair.pump(Duration::from_millis(LEASE_TTL_MS), true);
        // The other server takes the session over once the stalled server's lease ran out; until
        // then it says the session is served elsewhere, and the client asks it again.
        let taken_over = pair.ask(&key, &format!("{key}.1"), Some(other), true);
        let by = pair.await_answer(taken_over, true);
        assert_eq!(by, other, "{}", pair.summary());

        // Handed to the stalled server, which runs it on the state it still holds, under the lease
        // it still believes it has, and goes on once the save of that run is what it waits for.
        let stale = pair.ask(&key, &format!("{key}.2"), Some(stalled), false);
        let written = |waiting: &(usize, String)| waiting.0 == stalled && waiting.1 == key;
        pair.await_that(stalled, &format!("waited to save {key}"), |pair| {
            pair.waiting.iter().any(written)
        });
        pair.resume();
        let fenced = |(by, of, refusal): &(usize, String, Refused)| {
            *by == stalled && *of == key && *refusal == Refused::Fence
        };
        pair.await_that(
            stalled,
            &format!("had a save of {key} refused by its fence"),
            |pair| pair.refused.iter().any(fenced),
        );
        pair.await_answer(stale, true);
        pair.pump(Duration::from_millis(500), true);
    }
    pair.await_all();
    pair.stop();
    let summary = pair.summary();
    eprintln!("two servers: {summary}");

    // The fencing rule, over every write the store took.
    let mut by_key: BTreeMap<&str, Vec<&Write>> = BTreeMap::new();
    for write in &pair.writes {
        by_key.entry(write.key.as_str()).or_default().push(write);
    }
    let mut owner_of_fence: BTreeMap<u64, usize> = BTreeMap::new();
    for (key, writes) in &mut by_key {
        writes.sort_by_key(|write| write.version);
        for pair_of in writes.windows(2) {
            let (earlier, later) = (pair_of[0], pair_of[1]);
            assert!(
                later.version > earlier.version,
                "two writes of {key} took one version: {earlier:?} and {later:?}; {summary}"
            );
            assert!(
                later.fence >= earlier.fence,
                "{key} was written under fence {} after it was written under fence {}: both \
                 {} and {} wrote it; {summary}",
                later.fence,
                earlier.fence,
                OWNERS[earlier.server],
                OWNERS[later.server]
            );
        }
        for write in writes.iter() {
            let owner = *owner_of_fence.entry(write.fence).or_insert(write.server);
            assert_eq!(
                owner, write.server,
                "the fence {} wrote for both servers; {summary}",
                write.fence
            );
        }
    }
    let servers_writing: BTreeSet<usize> = pair.writes.iter().map(|write| write.server).collect();
    assert_eq!(
        servers_writing.len(),
        2,
        "only one server ever wrote, so nothing was taken over; {summary}"
    );

    assert!(
        pair.differing.is_empty(),
        "a reply was answered again with another: {:?}; {summary}",
        pair.differing
    );
    let store = SqliteStore::open(scratch.store()).expect("the store both servers kept");
    let keys: BTreeSet<String> = pair.asked.iter().map(|asked| asked.key.clone()).collect();
    let taken = kept_by_key(&store, keys).unwrap_or_else(|error| panic!("{error}; {summary}"));
    for asked in &pair.asked {
        let Some((_, answer)) = &asked.answer else {
            panic!("{} was never answered; {summary}", asked.tag);
        };
        let at: Vec<usize> = taken[&asked.key]
            .iter()
            .enumerate()
            .filter(|(_, tag)| **tag == asked.tag)
            .map(|(at, _)| at + 1)
            .collect();
        assert_eq!(
            at.len(),
            1,
            "{} is held {} times in the store; {summary}",
            asked.tag,
            at.len()
        );
        assert_eq!(
            position(&answer.data),
            Some(at[0]),
            "the reply to {} named another position than the store holds it at; {summary}",
            asked.tag
        );
    }
    for (key, count) in &pair.asked_of {
        assert_eq!(
            taken[key].len(),
            *count,
            "the store holds {:?} for {key}, not the {count} requests answered; {summary}",
            taken[key]
        );
    }
}
