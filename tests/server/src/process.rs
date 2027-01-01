// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The parent's handle on a server process: a program the generator wrote for a deployment of the
//! suite ([`crate::servers`]), started with a configuration of its own, sent envelopes by its
//! client, stalled, and ended by `SIGKILL` or in order by `SIGTERM`.
//!
//! The program is the one a deployment runs, and is watched as one is not: its environment sets
//! [`failpoints::VARIABLE`], so it reports each checkpoint on its standard output, stops at the
//! halt the parent chose, and stalls and goes on as its standard input says. A thread reads its
//! reports into the client's sequence, so that a report is timed when it is read and not when the
//! parent gets to it, and the two kinds of report keep the order they were read in.

use std::io::{self, BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use sce_rust_runtime::json;
use sce_rust_server::{failpoints, Declaration};

pub use crate::client::Reported;
use crate::client::{asked_on, Client};
use crate::clock::wall_ms;
use crate::protocol::{Halt, Report};
use crate::wire::Speaker;

/// How often a parent that waits for a server looks whether it ended.
const LOOK: Duration = Duration::from_millis(20);

/// How long a server that says no write is taken to have written all it was going to.
const QUIET: Duration = Duration::from_millis(300);

/// A server program of the suite: the executable, and what its deployment declares of it, which is
/// what the program itself was written from.
#[derive(Clone, Copy)]
pub struct Program {
    pub executable: &'static str,
    pub declared: &'static Declaration,
}

/// The [`Program`] of the server `$server` of tests/server/deployments: its binary is
/// `src/bin/serve_<server>.rs`, which Cargo names to the scenarios alone, so a scenario makes the
/// program with this macro.
#[macro_export]
macro_rules! program {
    ($server:ident) => {
        $crate::process::Program {
            executable: env!(concat!("CARGO_BIN_EXE_serve_", stringify!($server))),
            declared: &$crate::servers::$server::program::DECLARED,
        }
    };
}

/// A server process to start: which program, over which store, as whom, and where it stops.
#[derive(Clone)]
pub struct ServerOptions {
    pub program: Program,
    /// The store's file, in the directory the configuration is written to.
    pub store: PathBuf,
    /// The name the process holds its leases under.
    pub owner: String,
    /// Who its client is to it.
    pub speaker: Speaker,
    /// Where it stops and waits to be killed.
    pub halt: Option<Halt>,
    /// What the configuration states for each seam: its name, and a JSON value.
    pub seams: Vec<(&'static str, String)>,
    /// What the configuration states beside what this harness writes itself: each member's name, and
    /// a JSON value.
    pub members: Vec<(&'static str, String)>,
    /// What the configuration states of an address beside where it is taken: the `listen` of the
    /// declaration, and the members, as JSON writes them between the braces of an object.
    pub listeners: Vec<(&'static str, String)>,
}

impl ServerOptions {
    /// A process of `program` over the store `store` that stops nowhere, under a name every life
    /// of the program shares, so that a life started after a kill takes the leases of the one
    /// before over at once.
    pub fn new(program: Program, store: PathBuf) -> ServerOptions {
        ServerOptions {
            owner: program.declared.name.to_string(),
            program,
            store,
            speaker: Speaker::CLIENT,
            halt: None,
            seams: Vec::new(),
            members: Vec::new(),
            listeners: Vec::new(),
        }
    }

    /// The program's configuration: this process's name and store, each address any free one of the
    /// loopback interface, which it reports once it took it, and what the scenario states.
    pub fn configuration(&self) -> String {
        let mut members = vec![
            format!(r#""owner": {}"#, json::quote(&self.owner)),
            format!(r#""store": {}"#, json::quote(&self.store.to_string_lossy())),
        ];
        let listeners: Vec<String> = self
            .program
            .declared
            .listeners
            .iter()
            .map(|listener| {
                let stated: String = self
                    .listeners
                    .iter()
                    .filter(|(listen, _)| *listen == listener.listen)
                    .map(|(_, members)| format!(", {members}"))
                    .collect();
                format!(
                    r#"{}: {{"address": "127.0.0.1:0"{stated}}}"#,
                    json::quote(listener.listen)
                )
            })
            .collect();
        members.push(format!(r#""listeners": {{{}}}"#, listeners.join(", ")));
        if !self.seams.is_empty() {
            let seams: Vec<String> = self
                .seams
                .iter()
                .map(|(name, value)| format!("{}: {value}", json::quote(name)))
                .collect();
            members.push(format!(r#""seams": {{{}}}"#, seams.join(", ")));
        }
        for (name, value) in &self.members {
            members.push(format!("{}: {value}", json::quote(name)));
        }
        format!("{{{}}}\n", members.join(", "))
    }

    /// Write the configuration beside the store, in a file no other start of the parent uses.
    fn configured(&self) -> io::Result<PathBuf> {
        static WRITTEN: AtomicU64 = AtomicU64::new(0);
        let file = self
            .store
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!(
                "{}-{}.json",
                self.owner,
                WRITTEN.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::write(&file, self.configuration())?;
        Ok(file)
    }
}

/// What is left of a server that ended: its client, which may go on with another life of it, and
/// what was reported and not read yet.
pub struct Ended {
    pub client: Client,
    pub reports: Vec<Reported>,
}

impl Ended {
    /// Stop the client too, and answer everything reported and not read yet.
    pub fn reported(self) -> Vec<Reported> {
        let mut reports = self.reports;
        reports.extend(self.client.stop());
        reports
    }
}

/// A running server process and its client. Dropped without being ended, it is killed, so a
/// scenario that panics leaves no server behind.
pub struct ServerProcess {
    /// `None` once the server ended.
    running: Option<Running>,
}

struct Running {
    /// The address the client reaches, as the declaration names it, for a server that has one.
    listen: Option<&'static str>,
    /// Each address the server took, by the `listen` of its declaration, once it said it serves.
    taken: OnceLock<Vec<(String, SocketAddr)>>,
    child: Child,
    input: ChildStdin,
    client: Client,
    /// The first checkpoint the server said it wrote before it said that it serves.
    begun: OnceLock<u64>,
    reader: JoinHandle<()>,
    /// The lines the process wrote on its standard error.
    said: Arc<Mutex<String>>,
    /// The process closed its output and its standard error, both read to their end: it ended, or is
    /// about to.
    over: Arc<AtomicBool>,
}

impl ServerProcess {
    /// Start a server with `options` and a client of its own, which ends with it. What it says on
    /// its standard error is said on the test's, and by [`Self::await_ready`] when it ended.
    pub fn start(options: &ServerOptions) -> io::Result<ServerProcess> {
        Self::start_for(
            Client::new(options.program.declared, options.speaker, None),
            options,
        )
    }

    /// Start a server with `options` for `client`, a client of an earlier life of it.
    pub fn start_for(client: Client, options: &ServerOptions) -> io::Result<ServerProcess> {
        let watched = options
            .halt
            .map_or_else(|| failpoints::WATCH.to_string(), |halt| halt.to_string());
        let mut child = Command::new(options.program.executable)
            .arg(options.configured()?)
            .env(failpoints::VARIABLE, watched)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let (Some(input), Some(output), Some(errors)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("the server's streams were not piped"));
        };
        let over = Arc::new(AtomicBool::new(false));
        let said = Arc::new(Mutex::new(String::new()));
        let listener = {
            let said = Arc::clone(&said);
            thread::spawn(move || hear(BufReader::new(errors), &said))
        };
        let reader = {
            let (sink, over) = (client.sink(), Arc::clone(&over));
            thread::spawn(move || {
                read_reports(BufReader::new(output), &sink);
                let _ = listener.join();
                over.store(true, Ordering::SeqCst);
            })
        };
        Ok(ServerProcess {
            running: Some(Running {
                listen: asked_on(options.program.declared),
                taken: OnceLock::new(),
                child,
                input,
                client,
                begun: OnceLock::new(),
                reader,
                said,
                over,
            }),
        })
    }

    fn running(&self) -> &Running {
        self.running
            .as_ref()
            .expect("a server is ended by taking it, so one that is held runs")
    }

    /// The server's client.
    pub fn client(&self) -> &Client {
        &self.running().client
    }

    /// Have the client send the server `envelope`. Never blocks.
    pub fn send(&self, envelope: &[u8]) {
        self.client().send(envelope);
    }

    /// Give the server a client that holds nothing of what the one before it was still to carry,
    /// so that what is sent next is carried at once ([`Client::begin_anew`]).
    pub fn begin_anew(&mut self, options: &ServerOptions) {
        if let Some(running) = self.running.as_mut() {
            running
                .client
                .begin_anew(options.program.declared, options.speaker);
        }
    }

    /// Stall the server until [`Self::resume`]: it reaches its store for nothing and renews no
    /// lease, as a process stalled by its machine does. Each write that waits for it to go on is
    /// told as a [`Report::Waiting`].
    pub fn stall(&self) {
        self.command(failpoints::Command::Pause);
    }

    /// Have the stalled server go on, what waited to be written first.
    pub fn resume(&self) {
        self.command(failpoints::Command::Resume);
    }

    fn command(&self, command: failpoints::Command) {
        let mut input = &self.running().input;
        // A server that ended reads nothing; what it was told reaches no one.
        let _ = writeln!(input, "{}", command.line()).and_then(|()| input.flush());
    }

    /// The next report, waiting at most `wait` for it.
    pub fn report_within(&self, wait: Duration) -> Option<Reported> {
        self.client().report_within(wait)
    }

    /// The halt the server reported that it reached, of what it reported and was not read yet.
    pub fn halted(&self) -> Option<Halt> {
        std::iter::from_fn(|| self.report_within(Duration::ZERO)).find_map(
            |reported| match reported.report {
                Report::Halted(halt) => Some(halt),
                _ => None,
            },
        )
    }

    /// The versions of the checkpoints the server says it wrote and that were not read yet: waits
    /// at most `patience` for the first, and then for a quiet moment. A server says a write before
    /// it lets go what waited for it, so what it wrote for an answer its client has is said already.
    pub fn written(&self, patience: Duration) -> Vec<u64> {
        let mut versions = Vec::new();
        while let Some(reported) =
            self.report_within(if versions.is_empty() { patience } else { QUIET })
        {
            match reported.report {
                Report::Wrote { version, .. } => versions.push(version),
                Report::Error(text) => panic!("{text}"),
                _ => {}
            }
        }
        versions
    }

    /// Wait at most `patience` for the first checkpoint of a server over a store that held none: the
    /// one session of a machine that keeps one (`key_from: none`) starts with its server and not at
    /// its first request (docs/adr/0114, D4), and is written as it starts. A scenario that counts the
    /// writes of its requests waits for that one first, before it asks anything: a request that comes
    /// while the session starts is kept by the same write, and one that comes after it by a second.
    pub fn await_begun(&self, patience: Duration) -> u64 {
        if let Some(version) = self.running().begun.get() {
            return *version;
        }
        let deadline = Instant::now() + patience;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.report_within(left).map(|reported| reported.report) {
                Some(Report::Wrote { version, .. }) => return version,
                Some(Report::Error(text)) => panic!("{text}"),
                Some(_) => {}
                None => panic!("the server wrote no session within {patience:?}"),
            }
        }
    }

    /// Wait at most `patience` for the server to say it serves, and have the client reach it from
    /// then on; the reports made before, or why it never said so, with what it said on its standard
    /// error if it ended.
    pub fn await_ready(&self, patience: Duration) -> Result<Vec<Reported>, String> {
        let deadline = Instant::now() + patience;
        let mut before: Vec<Reported> = Vec::new();
        loop {
            // Read before the reports are, so that a server that ended has told all it had to.
            let over = self.running().over.load(Ordering::SeqCst);
            match self.report_within(LOOK) {
                Some(Reported {
                    report: Report::Ready { taken },
                    ..
                }) => {
                    if let Some(listen) = self.running().listen {
                        self.client().reach(taken_for(listen, &taken)?);
                    }
                    // A server says once that it serves.
                    let _ = self.running().taken.set(taken);
                    let begun = before.iter().find_map(|reported| match reported.report {
                        Report::Wrote { version, .. } => Some(version),
                        _ => None,
                    });
                    if let Some(version) = begun {
                        let _ = self.running().begun.set(version);
                    }
                    return Ok(before);
                }
                Some(other) => before.push(other),
                None if over => {
                    let said = self.running().said.lock();
                    let said = said.unwrap_or_else(PoisonError::into_inner);
                    return Err(format!(
                        "the server ended before it said it serves; it reported {before:?} and \
                         said on its standard error:\n{said}"
                    ));
                }
                None => {}
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "the server did not say it serves within {patience:?}; it said {before:?}"
                ));
            }
        }
    }

    /// Where the server took the address its declaration names `listen`, for a client that is not
    /// this handle's. It has to have said that it serves ([`Self::await_ready`]).
    pub fn address(&self, listen: &str) -> Result<SocketAddr, String> {
        let taken = self
            .running()
            .taken
            .get()
            .ok_or("the server has not said that it serves")?;
        taken_for(listen, taken)
    }

    /// Kill the server with `SIGKILL` (on Unix; the process is terminated at once elsewhere): its
    /// client begins no exchange with it from here on, and what it wrote before it died is told.
    pub fn kill(mut self) -> Ended {
        let mut running = self.take();
        running.client.part();
        let _ = running.child.kill();
        let _ = running.child.wait();
        running.end()
    }

    /// Have the server stop in order, as the program that supervises it does, with `SIGTERM`; kill
    /// it if it has not ended within `patience`. The client goes on while the server stops. A
    /// server that did not end well is told as a [`Report::Error`].
    pub fn stop(mut self, patience: Duration) -> Ended {
        let mut running = self.take();
        if let Err(why) = terminate(running.child.id()) {
            running.client.tell(Report::Error(why));
        }
        let deadline = Instant::now() + patience;
        let status = loop {
            match running.child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(LOOK),
                _ => break None,
            }
        };
        running.client.part();
        if status.is_none() {
            let _ = running.child.kill();
            let _ = running.child.wait();
        }
        if !status.as_ref().is_some_and(ExitStatus::success) {
            running.client.tell(Report::Error(format!(
                "the server did not stop in order within {patience:?}: {status:?}"
            )));
        }
        running.end()
    }

    fn take(&mut self) -> Running {
        self.running
            .take()
            .expect("a server is ended once, by taking it")
    }
}

impl Running {
    /// The process has ended: what it said is read to its end.
    fn end(self) -> Ended {
        let Running { client, reader, .. } = self;
        let _ = reader.join();
        Ended {
            reports: client.unread(),
            client,
        }
    }
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        if let Some(mut running) = self.running.take() {
            let _ = running.child.kill();
            let _ = running.child.wait();
        }
    }
}

/// Tell `sink` each line of `output` as the report it is, until the process closes it.
fn read_reports(output: impl BufRead, sink: &Sender<Reported>) {
    for line in output.lines() {
        let Ok(line) = line else {
            return;
        };
        let reported = Reported {
            at_ms: wall_ms(),
            report: Report::of_line(&line),
        };
        if sink.send(reported).is_err() {
            return;
        }
    }
}

/// Say each line of `errors` on the test's standard error and keep it in `said`, until the process
/// closes it: a process whose standard error nobody reads would wait for a reader once it is full.
fn hear(mut errors: impl BufRead, said: &Mutex<String>) {
    let mut line = Vec::new();
    while errors
        .read_until(b'\n', &mut line)
        .is_ok_and(|read| read > 0)
    {
        let text = String::from_utf8_lossy(&line);
        eprint!("{text}");
        said.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_str(&text);
        line.clear();
    }
}

/// Where the server took the address the declaration names `listen`.
fn taken_for(listen: &str, taken: &[(String, SocketAddr)]) -> Result<SocketAddr, String> {
    taken
        .iter()
        .find(|(named, _)| named == listen)
        .map(|(_, address)| *address)
        .ok_or_else(|| format!("the server took {taken:?}, and not {listen}"))
}

/// Send the process `id` `SIGTERM`. The standard library sends no signal but `SIGKILL`, so the
/// shell's `kill`, which every POSIX shell has built in, does.
fn terminate(id: u32) -> Result<(), String> {
    let asked = Command::new("sh")
        .args(["-c", &format!("kill -TERM {id}")])
        .status()
        .map_err(|error| format!("no shell to send SIGTERM with: {error}"))?;
    if asked.success() {
        Ok(())
    } else {
        Err(format!("SIGTERM to {id} was refused: {asked}"))
    }
}

#[cfg(test)]
mod tests {
    use sce_rust_server::configuration::Configuration;

    use super::*;

    /// What a server says on its standard error is kept to its end, whatever bytes it is made of. Red
    /// if a line that is no UTF-8, or a last one without its end, stops the reading.
    #[test]
    fn what_a_server_says_is_kept_to_its_end() {
        let said = Mutex::new(String::new());
        hear(&b"error: one\nerror: \xff\nerror: the last"[..], &said);
        assert_eq!(
            said.into_inner().expect("what was said"),
            "error: one\nerror: \u{fffd}\nerror: the last"
        );
    }

    /// What the harness writes is a configuration the program reads: the same declaration reads it
    /// back with this process's name, store and seams, and a free address in place of the declared
    /// one.
    #[test]
    fn the_configuration_is_one_the_program_reads() {
        let declared = &crate::servers::pulling::program::DECLARED;
        let options = ServerOptions {
            owner: "a \"quoted\" name".to_string(),
            seams: vec![("tracker", r#"{"compact_after": 2}"#.to_string())],
            ..ServerOptions::new(
                Program {
                    executable: "serve_pulling",
                    declared,
                },
                PathBuf::from("/run/suite/sessions.db"),
            )
        };
        let read = Configuration::read(&options.configuration(), Path::new("/run/suite"), declared)
            .expect("the program reads what the harness writes");
        assert_eq!(read.owner, options.owner);
        assert_eq!(read.store, options.store);
        assert_eq!(
            read.listeners[declared.listeners[0].listen].address,
            Some("127.0.0.1:0".to_string())
        );
        assert_eq!(
            read.seams["tracker"]
                .member("compact_after")
                .map(json::write),
            Some("2".to_string())
        );
    }

    #[test]
    fn the_client_is_led_to_the_address_the_server_took_for_it() {
        let at = |port: u16| SocketAddr::from(([127, 0, 0, 1], port));
        let taken = [("a".to_string(), at(40_123)), ("b".to_string(), at(40_124))];
        assert_eq!(taken_for("b", &taken), Ok(at(40_124)));
        assert!(taken_for("c", &taken).is_err());
        assert!(taken_for("a", &[]).is_err());
    }
}
