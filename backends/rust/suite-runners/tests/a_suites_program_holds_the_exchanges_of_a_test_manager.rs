// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The programs of the generated suites, started as a test manager starts them
//! (docs/adr/0247), and held to the exchanges written by hand under
//! `sce-build/tests/fixtures/test_run_exchanges/`, which
//! `sce-repository-tests/tests/a_test_run_exchange_is_held_to_its_wire_schemas.rs`
//! describes and holds to the schemas and to one another. A program with no
//! system adapter is the suite's own runner; one with an adapter is
//! `src/bin/scripted_adapter_runner.rs`, which does what an exchange says of its
//! adapter, or what a live link does.
//!
//! What a program writes is what the exchange holds, line for line, but for what
//! is of the program and of the day: `hello`'s `backend`, `generator` and
//! `suite.source_hash`, the `utc_us` of `started`, and each `detail`, which is
//! prose.
//!
//! On a system that is no POSIX one the programs refuse a test manager
//! (docs/adr/0247, D11), so there is no exchange to hold them to.

#![cfg(unix)]

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use sce_rust_runtime::json;
use sce_rust_runtime::test::{TEST_RUN_PROTOCOL, TEST_RUN_RUNTIME_DIGEST};
use serde_json::{json, Value};

/// How long a program has for its next line, and to end, before the test says
/// that it hangs.
const AT_MOST: Duration = Duration::from_secs(60);

/// The program of the suite `suite`, which has no system adapter.
fn program_of(suite: &str) -> Command {
    Command::new(match suite {
        "bench_suite" => env!("CARGO_BIN_EXE_bench_suite_runner"),
        "boundary_suite" => env!("CARGO_BIN_EXE_boundary_suite_runner"),
        "job_suite" => env!("CARGO_BIN_EXE_job_suite_runner"),
        "keepalive_suite" => env!("CARGO_BIN_EXE_keepalive_suite_runner"),
        "runtime_suite" => env!("CARGO_BIN_EXE_runtime_suite_runner"),
        "unreadable_octets_suite" => env!("CARGO_BIN_EXE_unreadable_octets_suite_runner"),
        other => panic!("no program of the suite {other} is known here"),
    })
}

/// The program whose system adapter does what the script `script` says.
fn scripted(script: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scripted_adapter_runner"));
    command.env("SCE_SCRIPTED_ADAPTER", script);
    command
}

/// A program a manager has started.
struct Started {
    process: Child,
    /// Its input, until the manager closes it.
    input: Option<ChildStdin>,
    /// The lines of its output, each with its line feed, as they come.
    output: Receiver<String>,
    /// All it writes to its standard error.
    errors: Receiver<String>,
}

impl Started {
    /// The program of `command`, started for one exchange.
    fn managed(mut command: Command) -> Self {
        command.arg("--managed");
        Started::by(command)
    }

    fn by(mut command: Command) -> Self {
        let mut process = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("{command:?} starts: {e}"));
        let mut output = BufReader::new(process.stdout.take().expect("a piped output"));
        let (says, lines) = mpsc::channel();
        std::thread::spawn(move || loop {
            let mut line = String::new();
            let read = output.read_line(&mut line).expect("the output is text");
            // Nobody may be there to read it, where the test has failed.
            if read == 0 || says.send(line).is_err() {
                return;
            }
        });
        let mut errors = process.stderr.take().expect("a piped error output");
        let (says, complaints) = mpsc::channel();
        std::thread::spawn(move || {
            let mut all = String::new();
            errors.read_to_string(&mut all).expect("it is text");
            let _ = says.send(all);
        });
        Started {
            input: process.stdin.take(),
            process,
            output: lines,
            errors: complaints,
        }
    }

    /// The next line of the output, or none at its end.
    fn line(&self) -> Option<String> {
        match self.output.recv_timeout(AT_MOST) {
            Ok(line) => Some(line),
            Err(RecvTimeoutError::Disconnected) => None,
            Err(RecvTimeoutError::Timeout) => panic!("the program writes nothing more"),
        }
    }

    fn write(&mut self, line: &str) {
        let input = self.input.as_mut().expect("the manager has its input open");
        input
            .write_all(format!("{line}\n").as_bytes())
            .expect("the program reads its input");
    }

    /// How it ended, once it has closed its output, and what it wrote to its
    /// standard error. The two outputs have no writer left, so the process is at
    /// its end.
    fn ended(mut self) -> (ExitStatus, String) {
        let complaints = self.errors.recv_timeout(AT_MOST);
        let complaints = complaints.expect("the program ends its error output");
        let status = self.process.wait().expect("the program is a child of this");
        (status, complaints)
    }
}

/// An exchange, as its three files hold it.
struct Exchange {
    name: String,
    index: Value,
    stdin: Vec<String>,
    stdout: Vec<String>,
}

fn exchanges() -> Vec<Exchange> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../sce-build/tests/fixtures/test_run_exchanges");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.expect("an entry").path())
        .collect();
    dirs.sort();
    dirs.iter()
        .map(|dir| {
            let read = |file: &str| {
                std::fs::read_to_string(dir.join(file))
                    .unwrap_or_else(|e| panic!("{}/{file}: {e}", dir.display()))
            };
            let lines = |file: &str| read(file).lines().map(str::to_string).collect();
            Exchange {
                name: dir
                    .file_name()
                    .expect("a directory has a name")
                    .to_string_lossy()
                    .into_owned(),
                index: serde_json::from_str(&read("exchange.json")).expect("an index is JSON"),
                stdin: lines("stdin.jsonl"),
                stdout: lines("stdout.jsonl"),
            }
        })
        .collect()
}

impl Exchange {
    fn text(&self, member: &str) -> &str {
        self.index[member]
            .as_str()
            .unwrap_or_else(|| panic!("{}: `{member}` is a text", self.name))
    }

    /// The manager's part of it: what it writes, when it closes its end, and the
    /// lines it reads.
    fn held_with(&self, program: &mut Started) -> Vec<String> {
        let count = |value: &Value| {
            let count = value.as_u64().and_then(|count| usize::try_from(count).ok());
            count.unwrap_or_else(|| panic!("{}: {value} is a count of lines", self.name))
        };
        let after = self.index["stdin_after"].as_array().expect("a list");
        assert_eq!(after.len(), self.stdin.len(), "{}", self.name);
        let writes: Vec<(usize, &String)> = after.iter().map(count).zip(&self.stdin).collect();
        let closes = match &self.index["input_ends_after"] {
            Value::Null => None,
            counted => Some(count(counted)),
        };
        let mut read = Vec::new();
        loop {
            for (_, line) in writes.iter().filter(|(after, _)| *after == read.len()) {
                program.write(line);
            }
            if closes == Some(read.len()) {
                program.input = None;
            }
            match program.line() {
                Some(line) => read.push(line),
                None => return read,
            }
        }
    }
}

/// `line`, a frame, without what is of the program and of the day.
fn frame(exchange: &str, line: &str) -> Value {
    let mut frame: Value =
        serde_json::from_str(line).unwrap_or_else(|e| panic!("{exchange}: {e}: {line}"));
    for path in [
        "/backend",
        "/generator",
        "/suite/source_hash",
        "/utc_us",
        "/detail",
        "/error/detail",
        "/failure/detail",
    ] {
        if let Some(said) = frame.pointer_mut(path) {
            *said = json!("");
        }
    }
    if let Some(refusals) = frame.get_mut("refusals").and_then(Value::as_array_mut) {
        for refusal in refusals {
            refusal["detail"] = json!("");
        }
    }
    frame
}

/// Every exchange a suite's program writes, said by the program itself: what a
/// suite takes, what it refuses, and each end a run has, that a recorded trace
/// leads to or a system adapter.
#[test]
fn a_suites_program_says_what_its_exchanges_say() {
    let mut held = BTreeSet::new();
    for exchange in exchanges() {
        let name = &exchange.name;
        match exchange.text("writer") {
            "suite" => {}
            "stand-in" => continue,
            other => panic!("{name}: '{other}' is no writer of an exchange"),
        }
        let mut program = Started::managed(match exchange.text("adapter") {
            "none" => program_of(exchange.text("suite")),
            _ => scripted(name),
        });
        let lines = exchange.held_with(&mut program);
        let (status, complaints) = program.ended();
        for line in &lines {
            let text = line.strip_suffix('\n');
            let text = text.unwrap_or_else(|| panic!("{name}: a frame is a line: {line:?}"));
            let read = json::parse(text).unwrap_or_else(|e| panic!("{name}: {e}: {text}"));
            assert_eq!(
                json::write_canonical(&read).as_deref(),
                Ok(text),
                "{name}: a frame is written in its one text"
            );
        }
        let frames = |lines: &[String]| -> Vec<Value> {
            lines.iter().map(|line| frame(name, line)).collect()
        };
        assert_eq!(
            frames(&lines),
            frames(&exchange.stdout),
            "{name}: {complaints}"
        );
        assert_eq!(
            status.code().map(i64::from),
            exchange.index["exit"]["status"].as_i64(),
            "{name}: {complaints}"
        );
        held.insert(exchange.name);
    }
    // One of each kind of request, and one with an adapter, so a run of this test
    // that found none of them is no pass.
    for name in [
        "describes_the_suite",
        "accepts_a_campaign",
        "passes",
        "is_stopped_by_a_request",
    ] {
        assert!(held.contains(name), "{name} is held: {held:?}");
    }
}

fn is_a_digest(value: &Value) -> bool {
    let digits = |text: &str| {
        text.bytes()
            .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'))
    };
    value
        .as_str()
        .is_some_and(|text| text.len() == 64 && digits(text))
}

/// The first frame, which says who the program is: the runtime it links, by the
/// digest of its sources, and the documents of its suite, by the digest the
/// generator bound its unit with.
#[test]
fn a_program_says_which_runtime_and_which_documents_it_is_of() {
    let mut of_suite = BTreeSet::new();
    for suite in ["bench_suite", "job_suite"] {
        let mut program = Started::managed(program_of(suite));
        let line = program.line().expect("a program speaks first");
        let hello: Value = serde_json::from_str(&line).expect("a frame is JSON");
        assert_eq!(hello["kind"], "hello");
        assert_eq!(hello["backend"], "rust");
        assert_eq!(hello["protocols"], json!([TEST_RUN_PROTOCOL]));
        assert_eq!(hello["generator"], TEST_RUN_RUNTIME_DIGEST);
        assert!(is_a_digest(&hello["generator"]), "{hello}");
        assert_eq!(hello["suite"]["name"], suite);
        assert!(is_a_digest(&hello["suite"]["source_hash"]), "{hello}");
        of_suite.insert(hello["suite"]["source_hash"].to_string());
        // A manager that asks nothing closes its end.
        program.input = None;
        assert_eq!(program.line(), None);
        let (status, complaints) = program.ended();
        assert_eq!(status.code(), Some(2), "{complaints}");
        assert!(!complaints.is_empty(), "a person is told why");
    }
    assert_eq!(of_suite.len(), 2, "two suites are two sets of documents");
}

/// The request to run `answers_the_job` with no value given.
const RUN: &str = "{\"parameters\":{},\"protocol\":\"sce-test-run.v1\",\"request\":\"run\",\
                   \"test_case\":\"answers_the_job\",\"world\":[]}";

/// The frames after `hello` of a run of `answers_the_job` whose adapter does
/// what `script` says, all of them read, and what the program wrote to its
/// standard error. Its input stays open until it has ended.
fn ran(script: &str) -> (Vec<Value>, String) {
    let mut program = Started::managed(scripted(script));
    program.write(RUN);
    let lines: Vec<String> = std::iter::from_fn(|| program.line()).collect();
    let (status, complaints) = program.ended();
    assert_eq!(status.code(), Some(0), "{script}: {complaints}");
    let mut frames = lines.iter().map(|line| {
        serde_json::from_str::<Value>(line).unwrap_or_else(|e| panic!("{script}: {e}: {line}"))
    });
    assert_eq!(frames.next().expect("a first frame")["kind"], "hello");
    (frames.collect(), complaints)
}

/// The instant of each message that crossed, by the way it went.
fn crossings<'f>(frames: &'f [Value], direction: &str) -> Vec<&'f str> {
    frames
        .iter()
        .filter(|frame| frame["direction"] == direction)
        .map(|frame| frame["crossing"]["at"].as_str().expect("an instant"))
        .collect()
}

/// docs/adr/0247, D11: what an adapter prints, or a process it starts, reaches the
/// standard error and leaves the stream of the frames whole; and whichever of them
/// reads the standard input finds its end, and does not wait for a stop that is
/// not for it.
#[test]
fn what_an_adapter_or_its_child_prints_is_no_part_of_the_stream() {
    let (frames, complaints) = ran("prints_and_starts_a_child");
    let end = frames.last().expect("a last frame");
    assert_eq!(end["verdict"], "pass", "{end}");
    let count = |kind: &str| frames.iter().filter(|frame| frame["kind"] == kind).count();
    assert_eq!(end["records"], count("record").to_string());
    assert_eq!(end["crossings"], count("crossing").to_string());
    for printed in [
        "the adapter prints",
        "the adapter read 0 bytes",
        "a child prints",
        "a child read to the end",
    ] {
        assert!(complaints.contains(printed), "{printed}: {complaints}");
    }
}

/// docs/adr/0247, D10: an input that arrives on the machine's clock while a timer
/// runs is taken at the instant it arrived at, and not when the timer expires.
#[test]
fn an_input_is_taken_at_the_instant_it_arrived_at() {
    let (frames, complaints) = ran("hears_an_answer_on_a_thread");
    assert_eq!(frames.last().expect("a last frame")["verdict"], "pass");
    let taken = crossings(&frames, "input");
    let [at] = taken.as_slice() else {
        panic!("one answer is taken: {taken:?}");
    };
    assert!(
        complaints.contains(&format!("arrived at {at}\n")),
        "taken at {at}: {complaints}"
    );
    // The answer took 30 ms, and the timer that ran is of a second.
    let at: u64 = at.parse().expect("a count of microseconds");
    assert!((30_000..1_000_000).contains(&at), "{at}");
}

/// docs/adr/0247, D6: what the system under test does to a link is its behaviour.
/// A message to a peer that refuses the link in the middle of a run, or that has
/// closed it, has crossed, and the test case has the verdict it comes to with no
/// answer.
#[test]
fn a_message_the_peer_does_not_take_leaves_the_test_case_its_verdict() {
    for script in [
        "is_refused_in_the_middle_of_a_run",
        "sends_to_a_link_its_peer_has_closed",
    ] {
        let (frames, complaints) = ran(script);
        let end = frames.last().expect("a last frame");
        assert_eq!(end["verdict"], "fail", "{script}: {end}: {complaints}");
        assert_eq!(crossings(&frames, "output"), ["0"], "{script}");
        assert_eq!(crossings(&frames, "input").len(), 0, "{script}");
        assert!(
            complaints.contains("the peer took nothing"),
            "{script}: {complaints}"
        );
    }
}

/// docs/adr/0247, D6: a link that is refused before the test case has started is
/// the test bed's: there is no test case yet that could judge it.
#[test]
fn a_link_refused_before_the_test_case_is_a_failure_of_the_test_system() {
    let (frames, _) = ran("is_refused_before_the_test_case");
    assert_eq!(frames.len(), 1, "nothing of the test case is said");
    assert_eq!(frames[0]["outcome"], "failed");
    assert_eq!(frames[0]["failure"]["class"], "test-link-unavailable");
    assert_eq!(frames[0]["failure"]["system_port"], "sut");
}

/// docs/adr/0247, D5: a manager that is killed has asked for nothing, and the run
/// it started ends all the same. The adapter of this one leaves its wait by the
/// stop of its run alone.
#[test]
fn a_run_whose_manager_is_killed_ends() {
    let program = env!("CARGO_BIN_EXE_scripted_adapter_runner");
    let mut manager = Command::new(env!("CARGO_BIN_EXE_manager_that_is_killed"));
    manager.args([program, RUN]);
    manager.env("SCE_SCRIPTED_ADAPTER", "outlives_its_manager");
    let mut manager = Started::by(manager);
    // The last record before the run waits.
    loop {
        let line = manager.line().expect("the run waits and does not end");
        if frame("outlives_its_manager", &line)["record"]["kind"] == "timer-started" {
            break;
        }
    }
    manager
        .process
        .kill()
        .expect("the manager is a child of this");
    // The program has the manager's standard error for its own, so this is the
    // end of both.
    let (status, complaints) = manager.ended();
    assert!(!status.success(), "the manager was killed: {complaints}");
}
