// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The client of the servers that serve the saga ([`crate::saga`]), driven by a scenario a step at
//! a time rather than by a campaign that kills its server: it places orders with the server it
//! names, reads what every server reports, sends again a request that went unanswered or was
//! refused for now, and keeps every reply, every settlement and every write a server reported.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::process::{Reported, ServerOptions, ServerProcess};
use crate::protocol::Report;
use crate::saga::{self, Outcome, ORDER, SETTLED};
use crate::wire::{self, Ids, Request, Seen};

/// How long a server may take to open its store and say it serves.
const READY_PATIENCE: Duration = Duration::from_secs(30);

/// How long a stopped server may take to save its sessions and end: above the `stop_within_ms` of
/// the saga's deployments.
const STOP_PATIENCE: Duration = Duration::from_secs(30);

/// How long a request goes unanswered before the client sends it again.
const UNANSWERED: Duration = Duration::from_millis(1_200);

/// How long a request refused for now, or handed back unsent, waits before it is sent again.
const REFUSED_AGAIN: Duration = Duration::from_millis(200);

/// How long a step waits for the first report of each server.
const STEP: Duration = Duration::from_millis(2);

/// An order the client placed, and what came of its request.
pub struct Placed {
    pub key: String,
    pub items: Vec<String>,
    /// The server it was placed with, which every copy of its request goes to.
    pub server: usize,
    request: Request,
    /// The first reply that ended its request well.
    pub answer: Option<Seen>,
    /// Every later copy of its reply that is other bytes than the first.
    pub differing: Vec<Seen>,
    /// When to send it again if it is still unanswered.
    again_at: Instant,
}

/// The client of one or more servers of the saga, on one store: a binding to each, all of one name.
/// See the module documentation.
pub struct Desk {
    servers: Vec<Option<ServerProcess>>,
    ids: Ids,
    seed: u64,
    placed: Vec<Placed>,
    by_wire: BTreeMap<[u8; 16], usize>,
    notices: Vec<Seen>,
    writes: Vec<(usize, String)>,
    refused: Vec<(usize, String)>,
    errors: Vec<String>,
}

impl Desk {
    /// Start a server with each of `options`, one after the other, so that the first makes the
    /// store's file and the next open it, each waited for until it says it serves; the client's
    /// envelope ids are drawn from `seed`. What a server reported before it said it serves is kept
    /// as what it reports later is.
    pub fn start(options: &[ServerOptions], seed: u64) -> Result<Desk, String> {
        let mut servers = Vec::new();
        let mut early = Vec::new();
        for one in options {
            let server = ServerProcess::start(one).map_err(|error| {
                format!("the server {} could not be started: {error}", one.owner)
            })?;
            early.push(
                server
                    .await_ready(READY_PATIENCE)
                    .map_err(|why| format!("the server {}: {why}", one.owner))?,
            );
            servers.push(Some(server));
        }
        let mut desk = Desk {
            servers,
            ids: Ids::new(seed),
            seed,
            placed: Vec::new(),
            by_wire: BTreeMap::new(),
            notices: Vec::new(),
            writes: Vec::new(),
            refused: Vec::new(),
            errors: Vec::new(),
        };
        for (from, reports) in early.into_iter().enumerate() {
            for reported in reports {
                desk.record(from, reported);
            }
        }
        Ok(desk)
    }

    /// Place the order `key` of `items` with the server `server`.
    pub fn place(&mut self, server: usize, key: &str, items: &[String]) {
        let request = wire::request(&mut self.ids, ORDER, &saga::order_data(key, items));
        let index = self.placed.len();
        self.by_wire.insert(request.wire_id, index);
        self.placed.push(Placed {
            key: key.to_string(),
            items: items.to_vec(),
            server,
            request,
            answer: None,
            differing: Vec::new(),
            again_at: Instant::now(),
        });
        self.send(index);
    }

    /// Stall the server `server` until [`Self::resume`]: it reaches its store for nothing and
    /// renews no lease, as a process stalled by its machine does.
    pub fn stall(&self, server: usize) {
        if let Some(stalled) = &self.servers[server] {
            stalled.stall();
        }
    }

    /// Have the stalled server `server` go on.
    pub fn resume(&self, server: usize) {
        if let Some(stalled) = &self.servers[server] {
            stalled.resume();
        }
    }

    /// Read what the servers report for `period`, sending again what went unanswered.
    pub fn pump(&mut self, period: Duration) {
        let until = Instant::now() + period;
        loop {
            self.step();
            if Instant::now() >= until {
                return;
            }
        }
    }

    /// Pump until `done` holds of the client, for at most `patience`; refused, naming `what`,
    /// when it does not hold by then.
    pub fn await_that(
        &mut self,
        what: &str,
        patience: Duration,
        done: impl Fn(&Desk) -> bool,
    ) -> Result<(), String> {
        let deadline = Instant::now() + patience;
        while !done(self) {
            if Instant::now() >= deadline {
                return Err(format!(
                    "{what} did not hold within {patience:?}; {}",
                    self.summary()
                ));
            }
            self.step();
        }
        Ok(())
    }

    /// Stop every server, and read what they had left to report.
    pub fn stop(&mut self) {
        for server in 0..self.servers.len() {
            if let Some(stopped) = self.servers[server].take() {
                for reported in stopped.stop(STOP_PATIENCE).reported() {
                    self.record(server, reported);
                }
            }
        }
    }

    /// Every order placed, in the order placed.
    pub fn placed(&self) -> &[Placed] {
        &self.placed
    }

    /// Every order placed, as [`saga::audit`] reads them: its key and its items.
    pub fn orders(&self) -> Vec<(String, Vec<String>)> {
        self.placed
            .iter()
            .map(|placed| (placed.key.clone(), placed.items.clone()))
            .collect()
    }

    /// How the client was told each order ended ([`saga::settled`]).
    pub fn settled(&self) -> Result<BTreeMap<String, Outcome>, String> {
        saga::settled(&self.notices)
    }

    /// Whether every order placed was answered.
    pub fn all_answered(&self) -> bool {
        self.placed.iter().all(|placed| placed.answer.is_some())
    }

    /// Whether the client was told how every order placed ended.
    pub fn all_settled(&self) -> bool {
        self.settled().is_ok_and(|settled| {
            self.placed
                .iter()
                .all(|placed| settled.contains_key(&placed.key))
        })
    }

    /// Every checkpoint a server reported the store took: the server, and the key it was of.
    pub fn writes(&self) -> &[(usize, String)] {
        &self.writes
    }

    /// Every checkpoint a server reported the store refused: the server, and the key it was of.
    pub fn refused(&self) -> &[(usize, String)] {
        &self.refused
    }

    /// A line for a failed assertion: the seed that draws the run again, and what the servers did.
    pub fn summary(&self) -> String {
        let answered = self
            .placed
            .iter()
            .filter(|placed| placed.answer.is_some())
            .count();
        format!(
            "seed {} ({}={} draws it again), {} orders placed, {answered} answered, {} \
             settlements read, {} writes, {} refused, the first errors {:?}",
            self.seed,
            crate::draw::SEED_VARIABLE,
            self.seed,
            self.placed.len(),
            self.notices.len(),
            self.writes.len(),
            self.refused.len(),
            self.errors.iter().take(10).collect::<Vec<_>>()
        )
    }

    fn send(&mut self, index: usize) {
        let placed = &mut self.placed[index];
        placed.again_at = Instant::now() + UNANSWERED;
        if let Some(server) = &self.servers[placed.server] {
            server.send(&placed.request.bytes);
        }
    }

    /// Read everything each server reported, and send again what is owed.
    fn step(&mut self) {
        for server in 0..self.servers.len() {
            let mut wait = STEP;
            loop {
                let reported = self.servers[server]
                    .as_ref()
                    .and_then(|process| process.report_within(wait));
                let Some(reported) = reported else {
                    break;
                };
                self.record(server, reported);
                wait = Duration::ZERO;
            }
        }
        let now = Instant::now();
        let owed: Vec<usize> = (0..self.placed.len())
            .filter(|index| {
                let placed = &self.placed[*index];
                placed.answer.is_none() && placed.again_at <= now
            })
            .collect();
        for index in owed {
            self.send(index);
        }
    }

    fn record(&mut self, from: usize, reported: Reported) {
        match reported.report {
            Report::Sent(bytes) => {
                let Some(seen) = wire::read(bytes) else {
                    self.errors
                        .push(format!("server {from}: bytes that are no envelope"));
                    return;
                };
                if seen.event == SETTLED {
                    self.notices.push(seen);
                    return;
                }
                let Some(index) = seen
                    .wire_id
                    .and_then(|wire_id| self.by_wire.get(&wire_id).copied())
                else {
                    self.errors.push(format!(
                        "server {from}: {} answers nothing asked",
                        seen.event
                    ));
                    return;
                };
                let placed = &mut self.placed[index];
                if !seen.is_ok_reply() {
                    if placed.answer.is_none() {
                        placed.again_at = Instant::now() + REFUSED_AGAIN;
                    }
                    return;
                }
                match placed
                    .answer
                    .as_ref()
                    .map(|first| first.bytes != seen.bytes)
                {
                    None => placed.answer = Some(seen),
                    Some(true) => placed.differing.push(seen),
                    Some(false) => {}
                }
            }
            Report::Unsent(bytes) => {
                let index = wire::read(bytes)
                    .and_then(|sent| sent.wire_id)
                    .and_then(|wire_id| self.by_wire.get(&wire_id).copied());
                if let Some(index) = index {
                    self.placed[index].again_at = Instant::now() + REFUSED_AGAIN;
                }
            }
            Report::Wrote { key, .. } => self.writes.push((from, key)),
            Report::Refused { key, .. } => self.refused.push((from, key)),
            Report::Error(text) => self.errors.push(format!("server {from}: {text}")),
            // No server of a desk halts, or is stopped but by `stop`.
            Report::Ready { .. }
            | Report::Waiting { .. }
            | Report::Halted(_)
            | Report::Stopped { .. } => {}
        }
    }
}
