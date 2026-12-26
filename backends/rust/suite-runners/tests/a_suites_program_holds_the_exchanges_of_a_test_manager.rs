// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The programs of the generated suites, started as a test manager starts them
//! (docs/adr/0247), and held to the exchanges written by hand under
//! `sce-build/tests/fixtures/test_run_exchanges/`, which
//! `sce-repository-tests/tests/a_test_run_exchange_is_held_to_its_wire_schemas.rs`
//! describes and holds to the schemas and to one another.
//!
//! What a program writes is what the exchange holds, line for line, but for what
//! is of the program and of the day: `hello`'s `backend`, `generator` and
//! `suite.source_hash`, the `utc_us` of `started`, and each `detail`, which is
//! prose.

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
fn program(suite: &str) -> &'static str {
    match suite {
        "bench_suite" => env!("CARGO_BIN_EXE_bench_suite_runner"),
        "boundary_suite" => env!("CARGO_BIN_EXE_boundary_suite_runner"),
        "job_suite" => env!("CARGO_BIN_EXE_job_suite_runner"),
        "keepalive_suite" => env!("CARGO_BIN_EXE_keepalive_suite_runner"),
        "runtime_suite" => env!("CARGO_BIN_EXE_runtime_suite_runner"),
        "unreadable_octets_suite" => env!("CARGO_BIN_EXE_unreadable_octets_suite_runner"),
        other => panic!("no program of the suite {other} is known here"),
    }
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
    fn of(suite: &str) -> Self {
        let mut process = Command::new(program(suite))
            .arg("--managed")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("the program of {suite} starts: {e}"));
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

/// Every exchange a suite's program writes with no system adapter, said by the
/// program itself: what a suite takes, what it refuses, and each end a run has
/// that a recorded trace leads to.
#[test]
fn a_program_with_no_adapter_says_what_its_exchanges_say() {
    let mut held = BTreeSet::new();
    for exchange in exchanges() {
        if exchange.text("writer") != "suite" || exchange.text("adapter") != "none" {
            continue;
        }
        let name = &exchange.name;
        let mut program = Started::of(exchange.text("suite"));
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
        assert_eq!(frames(&lines), frames(&exchange.stdout), "{name}");
        assert_eq!(
            status.code().map(i64::from),
            exchange.index["exit"]["status"].as_i64(),
            "{name}: {complaints}"
        );
        held.insert(exchange.name);
    }
    // One of each kind of request, so a run of this test that found none of them
    // is no pass.
    for name in ["describes_the_suite", "accepts_a_campaign", "passes"] {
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
        let mut program = Started::of(suite);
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
