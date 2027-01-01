// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The run of the server's subscriptions that `docs/formal/runs/traces.json` judges a behaviour of
//! `docs/formal/Subscriptions.tla` (docs/adr/0152, D10; docs/adr/0211, D8): an event run of the
//! code that judges what a request names (`Subscriptions::judge`), keeps the due set
//! (`Subscriptions::wait`, `Due::due`), reads what is owed (`Subscriptions::owe`) and writes it
//! (`carry`), over a store that keeps a session's changelog, and of the client's holding
//! (`Holding`) that takes it in and is kept across a stop (`Holding::saved`).
//!
//! Each event is a step of the model as the map `docs/formal/runs/SubscriptionsTrace.tla` reads
//! it, and says it in the model's terms: the value `board` is the model's value 1, its keys `k1`
//! and `k2` its keys 1 and 2, a row present 1 and absent 0, and a version or a generation the
//! place of the write or the start that made it, counted from 1 (the store's counter only rises,
//! and also numbers fences and incarnations, which the model does not see). A page holds one row
//! (a budget of one byte) and a response carries one part (a room of one byte), as the model's
//! page is one key and its answer one page or one unit. The keys are present while a reset is
//! read, so a page covers its one key.
//!
//! `UPDATE_GOLDEN=1` writes the run; otherwise the test fails where the file holds another.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use std::path::PathBuf;

use sce_rust_session_store::{
    Edit, Markers, MemoryStore, Published, Row as StoreRow, SessionStore, ValueWrite, Write,
    LATEST_MOMENT,
};

use super::tests::{joined, served};
use super::{carry, Subscriptions, Waiting};
use crate::frame::LinkVersion;
use crate::https::split_sequence;
use crate::peers::KeyFrom;
use crate::values::holding::Holding;
use crate::values::wire::{read_envelope, Cursor, Value};

/// The instance whose subscription the run follows: the model's client 1.
const CLIENT: &str = "phone/a1";

/// The value's keys, in the model's order.
const KEYS: [&[u8]; 2] = [b"k1", b"k2"];

/// The bytes of every row: a row is present or not, as the model's is.
const ROW: &[u8] = b"1";

/// The board's one value, as the store names it.
const BOARD: Published<'static> = Published {
    value: "board",
    viewer: "",
};

/// A value of the event run, written as the form reads it, its fields in the order given.
enum Form {
    Int(i64),
    Text(String),
    List(Vec<Form>),
    Record(Vec<(&'static str, Form)>),
    /// A value written before, as its text.
    Raw(String),
}

impl Form {
    fn text(&self) -> String {
        match self {
            Form::Int(whole) => whole.to_string(),
            Form::Raw(text) => text.clone(),
            Form::Text(text) => format!("\"{text}\""),
            Form::List(items) => {
                let items: Vec<String> = items.iter().map(Form::text).collect();
                format!("[{}]", items.join(","))
            }
            Form::Record(fields) => {
                let fields: Vec<String> = fields
                    .iter()
                    .map(|(name, value)| format!("\"{name}\":{}", value.text()))
                    .collect();
                format!("{{{}}}", fields.join(","))
            }
        }
    }
}

fn text_of(text: &str) -> Form {
    Form::Text(text.to_string())
}

/// A state of the value as the model writes one: of its one value, each key's row 1 or 0.
fn state(rows: [i64; 2]) -> Form {
    Form::List(alloc::vec![Form::List(
        rows.iter().map(|row| Form::Int(*row)).collect()
    )])
}

/// An exchange the client sent: what it named, and the model's record of the cursors.
struct Sent {
    named: Vec<(u64, Cursor)>,
    subscribes: Vec<crate::values::wire::Subscribe>,
    cursors: String,
}

/// The run: the store, the server's subscriptions, the client, and the events written so far.
struct Run {
    store: MemoryStore,
    served: Subscriptions,
    incarnation: u64,
    fence: u64,
    /// The session's version the last write made, as the store numbers it.
    version: u64,
    /// The store's versions of the writes, in order: the model's version of each is its place.
    versions: Vec<u64>,
    generations: Vec<[u8; 16]>,
    /// The client's last exchange, as one that waits.
    waiting: Option<Waiting>,
    /// What the last write made due.
    due: Vec<String>,
    holding: Holding,
    lines: Vec<String>,
}

impl Run {
    fn new() -> Self {
        let store = MemoryStore::new();
        let incarnation = joined(&store, CLIENT);
        let served = served(&store, KeyFrom::One);
        let fence = SessionStore::acquire(&store, "", "pool", LATEST_MOMENT, 0)
            .expect("a lease on the session")
            .fence;
        let mut holding = Holding::new();
        assert!(holding.subscribe("board", None));
        Run {
            store,
            served,
            incarnation,
            fence,
            version: 0,
            versions: Vec::new(),
            generations: Vec::new(),
            waiting: None,
            due: Vec::new(),
            holding,
            lines: Vec::new(),
        }
    }

    fn event(&mut self, fields: Vec<(&'static str, Form)>) {
        self.lines.push(Form::Record(fields).text());
    }

    /// The model's version of the store's `version`: the place of the write that made it.
    fn version_of(&self, version: u64) -> i64 {
        let at = self
            .versions
            .iter()
            .position(|written| *written == version)
            .unwrap_or_else(|| panic!("{version} is the version of no write of the run"));
        i64::try_from(at + 1).expect("a version the model holds")
    }

    /// The model's generation of `generation`: the place of the start that drew it.
    fn generation_of(&self, generation: &[u8; 16]) -> i64 {
        let at = self
            .generations
            .iter()
            .position(|started| started == generation)
            .expect("the generation of a start of the run");
        i64::try_from(at + 1).expect("a generation the model holds")
    }

    /// The model's key of `key`: its place in the value's order.
    fn key_of(key: &[u8]) -> i64 {
        let at = KEYS
            .iter()
            .position(|named| *named == key)
            .expect("one of the value's keys");
        i64::try_from(at + 1).expect("a key the model holds")
    }

    /// The model's record of `cursor`.
    fn cursor_of(&self, cursor: &Cursor) -> Form {
        let (mode, generation, version, key) = match cursor {
            Cursor::Nothing => ("none", 0, 0, 0),
            Cursor::Whole {
                generation,
                version,
            } => (
                "whole",
                self.generation_of(generation),
                self.version_of(*version),
                0,
            ),
            Cursor::Reading {
                generation,
                first,
                after,
            } => (
                "reset",
                self.generation_of(generation),
                self.version_of(*first),
                Self::key_of(after),
            ),
        };
        Form::Record(alloc::vec![
            ("mode", text_of(mode)),
            ("g", Form::Int(generation)),
            ("v", Form::Int(version)),
            ("k", Form::Int(key)),
        ])
    }

    /// The model's record of the cursors the client holds now.
    fn cursors(&self) -> Form {
        let named = self.holding.named();
        assert_eq!(named.len(), 1, "the client holds one subscription");
        Form::List(alloc::vec![self.cursor_of(&named[0].1)])
    }

    /// The rows the client holds of its one value, each key 1 or 0.
    fn vals(&self) -> Form {
        let held = self.holding.to_value();
        let rows = held
            .member("held")
            .and_then(|held| match held {
                sce_rust_runtime::json::Value::Array(items) => items.first(),
                _ => None,
            })
            .and_then(|subscription| subscription.member("rows"))
            .expect("the rows of the one subscription");
        let present: Vec<String> = match rows {
            sce_rust_runtime::json::Value::Array(rows) => rows
                .iter()
                .filter_map(|row| match row.member("key") {
                    Some(sce_rust_runtime::json::Value::Text(hex)) => Some(hex.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let of = |key: &[u8]| i64::from(present.contains(&hex(key)));
        state([of(KEYS[0]), of(KEYS[1])])
    }

    /// Keep `edit` of the board with the session's next state, and the model's version of it.
    fn keep(&mut self, edit: Edit<'_>) {
        self.version = self
            .store
            .write(
                "",
                &Write {
                    values: &[ValueWrite { of: BOARD, edit }],
                    now_ms: 1_000,
                    ..Write::put(b"state", None, self.version, self.fence)
                },
            )
            .expect("a write the store keeps")
            .version;
        self.versions.push(self.version);
        self.due = self
            .served
            .due()
            .due("", "board", self.version)
            .into_iter()
            .collect();
    }

    /// The session's changelog starts again with the keys `present`: the model's `Restart`.
    fn start(&mut self, present: [i64; 2]) {
        let generation = [7u8; 16];
        self.generations.push(generation);
        let rows: Vec<StoreRow<'_>> = KEYS
            .iter()
            .zip(present)
            .filter(|(_, row)| *row == 1)
            .map(|(key, _)| StoreRow::new(key, ROW, &[]))
            .collect();
        self.keep(Edit::Start {
            generation: &generation,
            rows: &rows,
        });
        self.event(alloc::vec![
            ("event", text_of("start")),
            ("state", state(present))
        ]);
    }

    /// The session keeps the keys `present` from `before`: the model's `Ask` and `Write`, one
    /// removal marker kept.
    fn write(&mut self, before: [i64; 2], present: [i64; 2]) {
        let rows: Vec<StoreRow<'_>> = KEYS
            .iter()
            .zip(before.iter().zip(present))
            .filter(|(_, (was, now))| **was == 0 && *now == 1)
            .map(|(key, _)| StoreRow::new(key, ROW, &[]))
            .collect();
        let removed: Vec<&[u8]> = KEYS
            .iter()
            .zip(before.iter().zip(present))
            .filter(|(_, (was, now))| **was == 1 && *now == 0)
            .map(|(key, _)| *key)
            .collect();
        self.keep(Edit::Change {
            rows: &rows,
            removed: &removed,
            markers: Markers {
                tombstones: 1,
                retention_ms: 600_000,
            },
        });
        self.event(alloc::vec![
            ("event", text_of("write")),
            ("state", state(present))
        ]);
    }

    /// The client makes a request naming every cursor it holds: the model's `Send`.
    fn send(&mut self) -> Sent {
        let sent = Sent {
            named: self.holding.named(),
            subscribes: self.holding.subscribes(),
            cursors: self.cursors().text(),
        };
        self.event(alloc::vec![
            ("event", text_of("send")),
            ("client", Form::Int(1)),
            ("cursors", self.cursors()),
        ]);
        sent
    }

    /// What the server owes `sent` now, judged and read as an exchange is: the value envelopes of
    /// its response; none when nothing is owed.
    fn owed(&mut self, sent: &Sent) -> Vec<Value> {
        let judged = self
            .served
            .judge(CLIENT, self.incarnation, &sent.subscribes, 0)
            .expect("the subscribes are judged");
        assert!(judged.ends.is_empty(), "{:?}", judged.ends);
        self.waiting = Some(self.served.wait(CLIENT, &judged.live));
        let owes = self
            .served
            .owe(CLIENT, &judged.live, 1, 0)
            .expect("the store reads");
        if owes.is_empty() {
            return Vec::new();
        }
        let body = carry("rooms", &judged.ends, owes, 1, LinkVersion::Bare);
        split_sequence(&body)
            .iter()
            .filter_map(|message| read_envelope(message.as_slice()))
            .map(|(_, value)| value.expect("a value that decodes"))
            .collect()
    }

    /// The model's record of the answer `values`.
    fn response(&self, values: &[Value]) -> Form {
        let no_part = || {
            Form::Record(alloc::vec![
                ("kind", text_of("none")),
                ("from", Form::Int(0)),
                (
                    "rows",
                    Form::List(alloc::vec![Form::Int(-1), Form::Int(-1)])
                ),
            ])
        };
        if let [Value::Reset(page)] = values {
            assert!(!page.last, "a last page goes with its unit");
            let through = page.through.as_deref().expect("a page of one row");
            return Form::Record(alloc::vec![
                ("kind", text_of("page")),
                ("a", Form::Int(1)),
                ("g", Form::Int(self.generation_of(&page.generation))),
                ("to", Form::Int(self.version_of(page.version))),
                ("f", Form::Int(self.version_of(page.first))),
                ("k", Form::Int(Self::key_of(through))),
                (
                    "row",
                    Form::Int(i64::from(page.rows.iter().any(|row| row.key == through)))
                ),
                ("parts", Form::List(alloc::vec![no_part()])),
            ]);
        }
        let Some(Value::Change(unit)) = values.last() else {
            panic!("an answer is a page or a unit: {values:?}");
        };
        let last = values.iter().find_map(|value| match value {
            Value::Reset(page) if page.last && page.number == 1 => Some(page),
            _ => None,
        });
        let part = match unit.moves.iter().find(|moved| moved.number == 1) {
            None => no_part(),
            Some(moved) => {
                let row = |key: &[u8], at: usize| -> i64 {
                    let in_page =
                        last.is_some_and(|page| page.rows.iter().any(|row| row.key == key));
                    if moved.removed.iter().any(|removed| removed == key) {
                        0
                    } else if moved.rows.iter().any(|row| row.key == key) || in_page {
                        1
                    } else if last.is_some() && at == KEYS.len() - 1 {
                        0
                    } else {
                        -1
                    }
                };
                Form::Record(alloc::vec![
                    (
                        "kind",
                        text_of(if last.is_some() { "last" } else { "change" })
                    ),
                    ("from", Form::Int(self.version_of(moved.from))),
                    (
                        "rows",
                        Form::List(
                            KEYS.iter()
                                .enumerate()
                                .map(|(at, key)| Form::Int(row(key, at)))
                                .collect()
                        ),
                    ),
                ])
            }
        };
        let generation = *self.generations.last().expect("a start before any answer");
        Form::Record(alloc::vec![
            ("kind", text_of("unit")),
            ("a", Form::Int(0)),
            ("g", Form::Int(self.generation_of(&generation))),
            ("to", Form::Int(self.version_of(unit.version))),
            ("f", Form::Int(0)),
            ("k", Form::Int(0)),
            ("row", Form::Int(0)),
            ("parts", Form::List(alloc::vec![part])),
        ])
    }

    /// The server answers `sent` with what it owes: the model's `Answer`. The answer's values
    /// and the model's record of it.
    fn answer(&mut self, sent: &Sent) -> (Vec<Value>, String) {
        let values = self.owed(sent);
        assert!(!values.is_empty(), "an answer owes something");
        let response = self.response(&values);
        let text = response.text();
        self.event(alloc::vec![
            ("event", text_of("answer")),
            ("client", Form::Int(1)),
            ("sent", Form::Raw(sent.cursors.clone())),
            ("resp", response),
        ]);
        (values, text)
    }

    /// The client takes in `answer` of `sent`: the model's `TakeIn`, and what it holds after.
    fn take(&mut self, sent: &Sent, answer: &(Vec<Value>, String)) {
        self.holding.take(&sent.named, answer.0.clone());
        self.event(alloc::vec![
            ("event", text_of("take")),
            ("client", Form::Int(1)),
            ("resp", Form::Raw(answer.1.clone())),
            ("cursors", self.cursors()),
            ("vals", self.vals()),
        ]);
    }

    /// The server takes `sent` and holds it, owed nothing: it names the client's cursors in the
    /// due set, and records nothing the model takes a step for.
    fn hold(&mut self, sent: &Sent) {
        assert!(
            self.owed(sent).is_empty(),
            "a held exchange is owed nothing"
        );
    }

    /// The hold of `sent` ends, owed nothing: the model's `Drop` of an idle exchange.
    fn drop_held(&mut self, sent: &Sent) {
        self.hold(sent);
        self.event(alloc::vec![
            ("event", text_of("drop")),
            ("client", Form::Int(1)),
            ("sent", Form::Raw(sent.cursors.clone())),
        ]);
    }

    /// The last write made the client that holds `sent` due: its exchange is owed something.
    fn woken(&mut self, sent: &Sent) {
        assert_eq!(
            self.due,
            alloc::vec![CLIENT.to_string()],
            "the write woke the client"
        );
        self.event(alloc::vec![
            ("event", text_of("woken")),
            ("client", Form::Int(1)),
            ("sent", Form::Raw(sent.cursors.clone())),
        ]);
    }

    /// The client stops and starts again from what its host kept: the model's `Stop`.
    fn stop(&mut self) {
        self.holding = Holding::restored(&self.holding.saved()).expect("what was kept");
        self.event(alloc::vec![
            ("event", text_of("stop")),
            ("client", Form::Int(1)),
            ("cursors", self.cursors()),
            ("vals", self.vals()),
        ]);
    }

    fn text(&self) -> String {
        let versions = i64::try_from(self.versions.len()).expect("a count");
        let mut text =
            format!("{{\"v\":1,\"lost\":0,\"constants\":{{\"MaxVersion\":{versions}}}}}\n");
        for line in &self.lines {
            text.push_str(line);
            text.push('\n');
        }
        text
    }
}

/// The lowercase hexadecimal of `bytes`, as a holding writes a key.
fn hex(bytes: &[u8]) -> String {
    use core::fmt::Write as _;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// The run's file.
fn run_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../docs/formal/runs/subscriptions/served.jsonl")
}

/// docs/adr/0152, D10: the server's subscriptions and the client's holding, driven through a
/// reset read in two pages, a removal, a repeated answer, a stop that keeps what the client
/// holds, two removals that move the floor past its cursor, a reset given for it, a held
/// exchange owed nothing, and a write that makes it due, are the run the file holds, which
/// `sce-codegen formal traces --manifest docs/formal/runs/traces.json` judges a behaviour of
/// `Subscriptions.tla`. Red when a step of the code changes and the file is not written again
/// with `UPDATE_GOLDEN=1`, or when the code answers what the run did not record.
#[test]
fn the_run_of_the_subscriptions_is_the_one_the_model_judges() {
    let mut run = Run::new();
    run.start([1, 1]);
    let sent = run.send();
    let answer = run.answer(&sent);
    run.take(&sent, &answer);
    let sent = run.send();
    let answer = run.answer(&sent);
    run.take(&sent, &answer);

    run.write([1, 1], [0, 1]);
    let sent = run.send();
    let answer = run.answer(&sent);
    run.take(&sent, &answer);
    // The same answer again, as the network may deliver it: the client takes nothing of it.
    run.take(&sent, &answer);

    run.stop();
    run.write([0, 1], [1, 1]);
    run.write([1, 1], [0, 0]);
    run.write([0, 0], [1, 1]);
    let sent = run.send();
    let answer = run.answer(&sent);
    run.take(&sent, &answer);
    let sent = run.send();
    let answer = run.answer(&sent);
    run.take(&sent, &answer);

    let sent = run.send();
    run.drop_held(&sent);
    let sent = run.send();
    run.hold(&sent);
    run.write([1, 1], [1, 0]);
    run.woken(&sent);
    let answer = run.answer(&sent);
    run.take(&sent, &answer);

    let path = run_path();
    let text = run.text();
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &text)
            .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
        return;
    }
    let on_disk = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    assert_eq!(
        on_disk,
        text,
        "{} does not hold the run: run this test with UPDATE_GOLDEN=1 and read the diff",
        path.display()
    );
}
