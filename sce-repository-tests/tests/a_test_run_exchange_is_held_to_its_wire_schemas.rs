// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The protocol a test manager runs a suite's executable by (`docs/adr/0247`),
//! held as the exchanges written by hand under
//! `sce-build/tests/fixtures/test_run_exchanges/`: the contract every backend's
//! executable writes and every manager reads, so a member the schemas say
//! another way, a kind no exchange reaches and a conclusion its stream does not
//! bear are refused here and not on the first backend that lands.
//!
//! An exchange is a directory of three files:
//!
//! - `stdin.jsonl`: what the manager writes, byte for byte, held to
//!   `schemas/sce-test-run-request.v1.schema.json` a line at a time;
//! - `stdout.jsonl`: what the executable writes, byte for byte, held to
//!   `schemas/sce-test-run-frame.v1.schema.json` a line at a time. A backend
//!   writes the same bytes but for `hello`'s `backend`, `generator` and
//!   `suite.source_hash`, for the `utc_us` of `started` and for each `detail`,
//!   which is prose;
//! - `exchange.json`: `says`, what the exchange shows; `suite`; `writer`, a
//!   `suite`'s program or a `stand-in` that writes these bytes and ends as
//!   `exit` says, for what no suite's program does; `adapter`, what the system
//!   adapter of the run does, `none` where the program is given none;
//!   `stdin_after`, for each line of `stdin.jsonl` how many lines of the output
//!   the manager has read when it writes it; `input_ends_after`, how many it has
//!   read when it closes its end, null where it does so once the process has
//!   ended; `exit`, the status the process ends with or the signal that ends it;
//!   `refused_lines`, the lines, counted from 1, the schemas refuse; and
//!   `concludes`, what the manager concludes.
//!
//! The exchanges a suite's program writes are played against the programs of
//! each backend by `tools/test-run/hold_exchanges.py`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use sce_repository_tests::repository::root;
use serde_json::{json, Value};

const FRAME: &str = include_str!("../../schemas/sce-test-run-frame.v1.schema.json");
const REQUEST: &str = include_str!("../../schemas/sce-test-run-request.v1.schema.json");
/// The surfaces the two refer to: a record frame holds a record of the first,
/// a crossing frame a message of the second and a request a whole trace.
const LOG: &str = include_str!("../../schemas/sce-test-log.v1.schema.json");
const TRACE: &str = include_str!("../../schemas/sce-test-trace.v1.schema.json");

/// What a manager concludes with no `failed` frame to say it (docs/adr/0247,
/// D7), but for a process that could not be started, which has no exchange.
const ONLY_A_READER_SAYS: &[&str] = &[
    "no-hello",
    "other-protocol",
    "stream-broken",
    "no-end-frame",
    "exit-disagrees",
];

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("not JSON: {e}: {text}"))
}

/// The validator of `schema`, which finds what the schema refers to in this
/// repository's own files and nowhere else.
fn validator(schema: &Value) -> jsonschema::JSONSchema {
    let mut options = jsonschema::JSONSchema::options();
    options.with_draft(jsonschema::Draft::Draft7);
    for referred in [LOG, TRACE] {
        let referred = parsed(referred);
        let id = referred["$id"].as_str().expect("a schema has its $id");
        options.with_document(id.to_string(), referred.clone());
    }
    options.compile(schema).expect("the schema compiles")
}

/// `schema` with every object it describes closed. The schema of a frame is its
/// reader's and is open, since a reader ignores a member it does not know
/// (docs/adr/0247, D2); closed, it is what an executable of this version
/// writes, so the one file says both. What stands under a `not` describes no
/// object and is left as it is.
fn closed(schema: &Value) -> Value {
    match schema {
        Value::Object(members) => {
            let mut object: serde_json::Map<String, Value> = members
                .iter()
                .map(|(name, member)| {
                    let member = match name.as_str() {
                        "not" => member.clone(),
                        _ => closed(member),
                    };
                    (name.clone(), member)
                })
                .collect();
            if members.get("type") == Some(&json!("object")) {
                object.entry("additionalProperties").or_insert(json!(false));
            }
            Value::Object(object)
        }
        Value::Array(items) => Value::Array(items.iter().map(closed).collect()),
        other => other.clone(),
    }
}

fn violations(validator: &jsonschema::JSONSchema, instance: &Value) -> Vec<String> {
    let outcome = validator.validate(instance);
    match outcome {
        Ok(()) => Vec::new(),
        Err(errors) => errors.map(|e| e.to_string()).collect(),
    }
}

fn exchanges_dir() -> PathBuf {
    root().join("sce-build/tests/fixtures/test_run_exchanges")
}

/// One exchange, as its three files hold it.
struct Exchange {
    name: String,
    index: Value,
    stdin: Vec<String>,
    /// The output's lines that end in a line feed, without it.
    stdout: Vec<String>,
    /// What follows the last line feed of the output: empty but where the
    /// stream is cut inside a line.
    tail: String,
}

/// The lines of `text` and what follows its last line feed.
fn lines_and_tail(text: &str) -> (Vec<String>, String) {
    let (whole, tail) = match text.rfind('\n') {
        Some(last) => text.split_at(last + 1),
        None => ("", text),
    };
    let lines = whole.split_terminator('\n').map(str::to_string).collect();
    (lines, tail.to_string())
}

fn exchanges() -> Vec<Exchange> {
    let mut exchanges: Vec<Exchange> = std::fs::read_dir(exchanges_dir())
        .expect("the exchanges are a directory")
        .map(|entry| {
            let dir = entry.expect("an entry").path();
            let read = |file: &str| {
                std::fs::read_to_string(dir.join(file))
                    .unwrap_or_else(|e| panic!("{}/{file}: {e}", dir.display()))
            };
            let (stdin, cut) = lines_and_tail(&read("stdin.jsonl"));
            assert_eq!(cut, "", "{}: a manager writes whole lines", dir.display());
            let (stdout, tail) = lines_and_tail(&read("stdout.jsonl"));
            Exchange {
                name: dir
                    .file_name()
                    .expect("a directory has a name")
                    .to_string_lossy()
                    .into_owned(),
                index: parsed(&read("exchange.json")),
                stdin,
                stdout,
                tail,
            }
        })
        .collect();
    exchanges.sort_by(|left, right| left.name.cmp(&right.name));
    assert!(!exchanges.is_empty(), "no exchange is written");
    exchanges
}

impl Exchange {
    /// Each line of `lines` as JSON where the schema admits it. The lines it
    /// refuses are the ones the exchange says it does, so a line refused by
    /// mistake and a broken line the schema would take are both seen.
    fn admitted(
        &self,
        which: &str,
        lines: &[String],
        validator: &jsonschema::JSONSchema,
    ) -> Vec<Option<Value>> {
        let mut refused = Vec::new();
        let read: Vec<Option<Value>> = lines
            .iter()
            .enumerate()
            .map(|(place, line)| {
                let why = match serde_json::from_str::<Value>(line) {
                    Ok(value) => match violations(validator, &value) {
                        none if none.is_empty() => return Some(value),
                        why => why,
                    },
                    Err(error) => vec![error.to_string()],
                };
                refused.push((place + 1, why));
                None
            })
            .collect();
        let places: Vec<usize> = refused.iter().map(|(place, _)| *place).collect();
        assert_eq!(
            json!(places),
            self.index["refused_lines"][which],
            "{}: {which}: {refused:?}",
            self.name
        );
        read
    }

    fn frames(&self, validator: &jsonschema::JSONSchema) -> Vec<Option<Value>> {
        self.admitted("stdout", &self.stdout, validator)
    }

    fn requests(&self, validator: &jsonschema::JSONSchema) -> Vec<Option<Value>> {
        self.admitted("stdin", &self.stdin, validator)
    }
}

/// The strings the member `member` of a frame's shape `shape` may be: its
/// `enum` or its `const`.
fn listed(shape: &Value, member: &str) -> Vec<String> {
    let place = &shape["properties"][member];
    match (place["enum"].as_array(), place["const"].as_str()) {
        (Some(values), _) => values.iter().map(text_of).collect(),
        (None, Some(value)) => vec![value.to_string()],
        (None, None) => panic!("the schema lists nothing for {member} in {shape}"),
    }
}

/// The shapes `definition` stands for: itself, or those of each of its
/// alternatives, a reference followed to the definition it names.
fn shapes<'schema>(schema: &'schema Value, definition: &'schema Value) -> Vec<&'schema Value> {
    if let Some(reference) = definition["$ref"].as_str() {
        let name = reference
            .strip_prefix("#/definitions/")
            .expect("a shape is a definition of its own schema");
        return shapes(schema, &schema["definitions"][name]);
    }
    match definition["oneOf"].as_array() {
        Some(alternatives) => alternatives
            .iter()
            .flat_map(|one| shapes(schema, one))
            .collect(),
        None => vec![definition],
    }
}

fn text_of(value: &Value) -> String {
    value
        .as_str()
        .unwrap_or_else(|| panic!("{value} is a text"))
        .to_string()
}

/// What the frame schema tells apart by a name of a closed list, each as the
/// list and the name: the kinds of a frame, the outcomes, the verdicts, the
/// classes of a failure, the causes of an error, the ways to be stopped, and
/// the reasons of a refusal with the subject each is of.
fn names_of_the_schema(schema: &Value) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut name = |list: &str, each: Vec<String>| {
        names.extend(each.into_iter().map(|one| format!("{list}: {one}")));
    };
    for shape in shapes(schema, schema) {
        name("kind", listed(shape, "kind"));
        let members = &shape["properties"];
        for list in ["outcome", "verdict", "by"] {
            if members.get(list).is_some() {
                name(list, listed(shape, list));
            }
        }
        if let Some(failure) = members.get("failure") {
            name("failure", listed(failure, "class"));
        }
        if let Some(error) = members.get("error") {
            name("error", listed(error, "cause"));
        }
    }
    for refusal in shapes(schema, &schema["definitions"]["refusal"]) {
        let subject = text_of(&refusal["properties"]["subject"]["const"]);
        name(&subject, listed(refusal, "reason"));
    }
    names
}

/// The same names, of one frame.
fn names_of_a_frame(frame: &Value) -> Vec<String> {
    let mut names = vec![format!("kind: {}", text_of(&frame["kind"]))];
    if frame["kind"] != "end" {
        return names;
    }
    for list in ["outcome", "verdict", "by"] {
        if let Some(one) = frame.get(list) {
            names.push(format!("{list}: {}", text_of(one)));
        }
    }
    if let Some(failure) = frame.get("failure") {
        names.push(format!("failure: {}", text_of(&failure["class"])));
    }
    if let Some(error) = frame.get("error") {
        names.push(format!("error: {}", text_of(&error["cause"])));
    }
    for refusal in frame["refusals"].as_array().into_iter().flatten() {
        let (subject, reason) = (text_of(&refusal["subject"]), text_of(&refusal["reason"]));
        names.push(format!("{subject}: {reason}"));
    }
    names
}

/// Every frame an exchange holds is one the schema states, in its one spelling
/// (RFC 8785), and the exchanges reach every name of a closed list the schema
/// has (`names_of_the_schema`), so the contract cannot narrow unseen.
///
/// The schema closes no object, so a reader that holds a stream to it takes a
/// member it does not know. A suite's program writes no such member: its frames
/// are held to the schema closed. The one exchange that has some is written by
/// a stand-in, for a reader to read. A suite with a version says it in `hello`,
/// and one without says none.
#[test]
fn every_frame_of_the_exchanges_validates_against_the_wire_schema() {
    let schema = parsed(FRAME);
    assert!(
        !FRAME.contains("additionalProperties"),
        "the schema of a frame is its reader's and closes no object"
    );
    let written = validator(&closed(&schema));
    let validator = validator(&schema);
    let mut reached = BTreeSet::new();
    let mut says_more = BTreeSet::new();
    let mut says_a_version = BTreeSet::new();
    for exchange in exchanges() {
        for (line, frame) in exchange.stdout.iter().zip(exchange.frames(&validator)) {
            let Some(frame) = frame else { continue };
            let canonical = sce_rust_runtime::json::parse(line)
                .map(|value| sce_rust_runtime::json::write_canonical(&value));
            assert_eq!(
                canonical,
                Ok(Ok(line.clone())),
                "{}: a frame is written in its canonical text",
                exchange.name
            );
            let more = violations(&written, &frame);
            if !more.is_empty() {
                assert_eq!(
                    exchange.index["writer"], "stand-in",
                    "{}: {more:?}",
                    exchange.name
                );
                says_more.insert(exchange.name.clone());
            }
            if frame["kind"] == "hello" {
                says_a_version.insert(frame["suite"].get("version").is_some());
            }
            reached.extend(names_of_a_frame(&frame));
        }
    }
    assert_eq!(
        reached,
        names_of_the_schema(&schema),
        "the exchanges reach every name the schema has"
    );
    assert_eq!(
        says_more,
        BTreeSet::from(["says_more_than_this_version_knows".to_string()])
    );
    assert_eq!(says_a_version, BTreeSet::from([false, true]));
}

/// Every request an exchange holds is one the schema states, but for the lines
/// the exchange says it refuses, and the exchanges reach every request. The
/// schema closes every object: a request with a member its reader does not know
/// is refused, and not obeyed in part.
#[test]
fn every_request_of_the_exchanges_validates_against_the_wire_schema() {
    let schema = parsed(REQUEST);
    assert_eq!(schema, closed(&schema), "a request has no open object");
    let validator = validator(&schema);
    let mut reached = BTreeSet::new();
    for exchange in exchanges() {
        let requests = exchange.requests(&validator);
        assert_eq!(
            exchange.index["stdin_after"].as_array().map(Vec::len),
            Some(requests.len()),
            "{}: each line has its place",
            exchange.name
        );
        reached.extend(
            requests
                .iter()
                .flatten()
                .map(|one| text_of(&one["request"])),
        );
    }
    let named: BTreeSet<String> = schema["oneOf"]
        .as_array()
        .expect("a request is one of its kinds")
        .iter()
        .map(|one| {
            let name = one["$ref"]
                .as_str()
                .and_then(|reference| reference.strip_prefix("#/definitions/"))
                .expect("each kind is a definition");
            text_of(&schema["definitions"][name]["properties"]["request"]["const"])
        })
        .collect();
    assert_eq!(reached, named, "the exchanges reach every request");
}

/// How many of `frames` are of `kind`, as a frame counts them.
fn count(frames: &[&Value], kind: &str) -> Value {
    let of_the_kind = frames.iter().filter(|frame| frame["kind"] == kind).count();
    json!(of_the_kind.to_string())
}

/// Whether `between`, the frames between `hello` and `end`, and the counts of
/// `end` are ones an answer to `request` has. A count `end` does not state is
/// of a kind its stream has none of, so a run with an `unsent` ends `failed`.
fn is_an_answer(request: &str, between: &[&Value], end: &Value) -> bool {
    let kinds: Vec<&str> = between
        .iter()
        .filter_map(|frame| frame["kind"].as_str())
        .collect();
    let ran = match kinds.split_first() {
        Some((&"started", rest)) => rest
            .iter()
            .all(|kind| matches!(*kind, "record" | "crossing" | "unsent")),
        _ => false,
    };
    let never_started = kinds.is_empty();
    let has_its_shape = match (request, end["outcome"].as_str()) {
        ("describe", Some("described")) => kinds == ["suite"],
        ("check", Some("accepted")) => never_started,
        ("describe" | "check" | "run", Some("refused")) => never_started,
        ("describe" | "check", Some("failed")) => never_started,
        ("run", Some("verdict")) => ran,
        ("run", Some("failed" | "stopped")) => {
            (ran || never_started) && end.get("at").is_some() == ran
        }
        _ => false,
    };
    let counted = [
        ("records", "record"),
        ("crossings", "crossing"),
        ("unsent", "unsent"),
    ]
    .iter()
    .all(|(member, kind)| {
        let counted = count(between, kind);
        end.get(*member)
            .map_or(counted == json!("0"), |said| *said == counted)
    });
    has_its_shape && counted
}

/// The rule of a reader (docs/adr/0247, D7) over what an exchange holds.
fn concluded(exchange: &Exchange, frames: &[Option<Value>]) -> Value {
    let failed = |failure: &str| json!({ "outcome": "failed", "failure": failure });
    let Some(Some(hello)) = frames
        .first()
        .filter(|first| first.as_ref().is_some_and(|first| first["kind"] == "hello"))
    else {
        return failed("no-hello");
    };
    let spoken = hello["protocols"]
        .as_array()
        .expect("hello names its protocols");
    if !spoken.contains(&json!("sce-test-run.v1")) {
        return failed("other-protocol");
    }
    let Some(rest) = frames[1..]
        .iter()
        .map(Option::as_ref)
        .collect::<Option<Vec<&Value>>>()
    else {
        return failed("stream-broken");
    };
    let Some(ends) = rest.iter().position(|frame| frame["kind"] == "end") else {
        return failed("no-end-frame");
    };
    let end = rest[ends];
    let request = parsed(&exchange.stdin[0]);
    let request = request["request"].as_str().expect("a request names itself");
    let is_last = ends + 1 == rest.len() && exchange.tail.is_empty();
    if !is_last || !is_an_answer(request, &rest[..ends], end) {
        return failed("stream-broken");
    }
    if exchange.index["exit"] != json!({ "status": 0 }) {
        return failed("exit-disagrees");
    }
    match end["outcome"].as_str() {
        Some("failed") => failed(&text_of(&end["failure"]["class"])),
        Some("verdict") => json!({ "outcome": "verdict", "verdict": end["verdict"] }),
        _ => json!({ "outcome": end["outcome"] }),
    }
}

/// What each exchange says a manager concludes is what the rule of a reader
/// gives of its stream and of how its process ended, and what an `end` frame
/// does not say, a manager never concludes as a verdict: the record of a test
/// case that ended is none, where the test system failed after it. The
/// exchanges reach every conclusion only a reader can come to.
#[test]
fn no_exchange_concludes_more_than_its_stream_says() {
    let validator = validator(&parsed(FRAME));
    let mut by_the_reader_alone = BTreeSet::new();
    let mut after_the_end = BTreeSet::new();
    for exchange in exchanges() {
        let frames = exchange.frames(&validator);
        let concludes = concluded(&exchange, &frames);
        assert_eq!(exchange.index["concludes"], concludes, "{}", exchange.name);
        let ended = frames
            .iter()
            .flatten()
            .any(|frame| frame["record"]["kind"] == "test-case-ended");
        if let Some(failure) = concludes["failure"].as_str() {
            if ended {
                after_the_end.insert(failure.to_string());
            }
            if ONLY_A_READER_SAYS.contains(&failure) {
                by_the_reader_alone.insert(failure.to_string());
            }
        }
    }
    let every: BTreeSet<String> = ONLY_A_READER_SAYS.iter().map(ToString::to_string).collect();
    assert_eq!(by_the_reader_alone, every);
    assert!(
        after_the_end.contains("recorder-failed"),
        "no exchange fails as its adapter closes: {after_the_end:?}"
    );
}

/// What a test case sent to a system port is said to have crossed or not to
/// have been taken, directly after the record of its sending, and nothing
/// crosses after a message that was not taken (docs/adr/0247, D8): so a trace
/// put together from a run whose send failed holds what crossed and no more.
/// It is what a suite's program writes; a stand-in may leave a line out. One
/// exchange has both, the failure in the middle of its run.
#[test]
fn a_sent_message_is_followed_by_what_became_of_it() {
    let validator = validator(&parsed(FRAME));
    let mut in_the_middle = BTreeSet::new();
    for exchange in exchanges() {
        if exchange.index["writer"] != "suite" {
            continue;
        }
        let frames = exchange.frames(&validator);
        let (mut crossed, mut untaken) = (false, false);
        for pair in frames.windows(2) {
            let [Some(before), Some(frame)] = pair else {
                continue;
            };
            let is_unsent = frame["kind"] == "unsent";
            crossed |= frame["kind"] == "crossing";
            if !is_unsent && frame["direction"] != "output" {
                continue;
            }
            let member = if is_unsent { "unsent" } else { "crossing" };
            let (record, message) = (&before["record"], &frame[member]);
            assert_eq!(
                record["kind"], "message-sent",
                "{}: {message}",
                exchange.name
            );
            assert_eq!(record["at"], message["at"], "{}", exchange.name);
            assert_eq!(record["type"], message["type"], "{}", exchange.name);
            if let Some(value) = message.get("value") {
                assert_eq!(&record["value"], value, "{}", exchange.name);
            }
            assert!(
                is_unsent || !untaken,
                "{}: {message} crossed after a message that was not taken",
                exchange.name
            );
            untaken |= is_unsent;
            if untaken && crossed {
                in_the_middle.insert(exchange.name.clone());
            }
        }
    }
    assert_eq!(
        in_the_middle,
        BTreeSet::from(["cannot_send_in_the_middle_of_a_run".to_string()])
    );
}

/// The records of a run that ended with a verdict are its test log and the
/// crossings its trace: put together as docs/adr/0247, D8 says, they are the
/// log and the record the corpus holds of the same test case, which every
/// backend's runner writes.
#[test]
fn a_verdicts_frames_are_the_test_log_and_the_trace_of_the_corpus() {
    let validator = validator(&parsed(FRAME));
    let corpus = root().join("sce-build/tests/fixtures/test_profile");
    let mut held = 0;
    for exchange in exchanges() {
        if exchange.index["concludes"]["outcome"] != "verdict" {
            continue;
        }
        let frames: Vec<Value> = exchange.frames(&validator).into_iter().flatten().collect();
        let suite = text_of(&frames[0]["suite"]["name"]);
        let test_case = text_of(&frames[1]["test_case"]);
        let of_kind = |kind: &str, member: &str| -> Vec<Value> {
            frames
                .iter()
                .filter(|frame| frame["kind"] == kind)
                .map(|frame| frame[member].clone())
                .collect()
        };
        let crossed = |direction: &str| -> Vec<Value> {
            frames
                .iter()
                .filter(|frame| frame["direction"] == direction)
                .map(|frame| frame["crossing"].clone())
                .collect()
        };
        let log = json!({
            "schema": "sce-test-log.v1",
            "suite": suite,
            "test_case": test_case,
            "verdict": exchange.index["concludes"]["verdict"],
            "records": of_kind("record", "record"),
        });
        let trace = json!({
            "schema": "sce-test-trace.v1",
            "suite": suite,
            "test_case": test_case,
            "inputs": crossed("input"),
            "outputs": crossed("output"),
        });
        let runs = match suite.as_str() {
            "runtime_suite" => corpus.join("runtime"),
            other => corpus.join("runs").join(other),
        };
        for (kept, assembled) in [("expected_logs", log), ("expected_records", trace)] {
            let path = runs.join(kept).join(format!("{test_case}.json"));
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{}: {}: {e}", exchange.name, path.display()));
            assert_eq!(parsed(&text), assembled, "{}: {kept}", exchange.name);
        }
        held += 1;
    }
    assert!(held > 0, "no exchange ends with a verdict");
}

/// The line `place`, counted from 0, of the exchange `name`, of its input or of
/// its output, first shown valid.
fn valid_line(name: &str, place: usize, input: bool, validator: &jsonschema::JSONSchema) -> Value {
    let exchange = exchanges()
        .into_iter()
        .find(|exchange| exchange.name == name)
        .unwrap_or_else(|| panic!("no exchange {name}"));
    let lines = if input {
        &exchange.stdin
    } else {
        &exchange.stdout
    };
    let line = parsed(&lines[place]);
    assert_eq!(violations(validator, &line), Vec::<String>::new(), "{line}");
    line
}

/// `value` with the member at `pointer` set to `to`, or taken away.
fn changed(value: &Value, pointer: &str, to: Option<Value>) -> Value {
    let mut changed = value.clone();
    let (parent, member) = pointer.rsplit_once('/').expect("a pointer names a member");
    let members = changed
        .pointer_mut(parent)
        .and_then(Value::as_object_mut)
        .unwrap_or_else(|| panic!("{pointer} is in no object of {value}"));
    match to {
        Some(to) => {
            members.insert(member.to_string(), to);
        }
        None => {
            assert!(members.remove(member).is_some(), "no {pointer} in {value}");
        }
    }
    changed
}

/// The frame schema refuses what no executable writes: each change of one
/// member of a frame of an exchange, which it first shows valid.
#[test]
fn the_frame_schema_rejects_what_no_executable_writes() {
    let validator = validator(&parsed(FRAME));
    let frame = |name: &str, place: usize| valid_line(name, place, false, &validator);
    let hello = frame("describes_what_a_person_fills_in", 0);
    let suite = frame("describes_what_a_person_fills_in", 1);
    let started = frame("passes", 1);
    let live = frame("fails_in_its_adapter", 1);
    let unsent = frame("fails_in_its_adapter", 5);
    let record = frame("passes", 2);
    let detected = frame("passes", 8);
    let unread = frame("steps_over_octets_no_codec_reads", 6);
    let taken = frame("steps_over_octets_no_codec_reads", 7);
    let crossing = frame("passes", 5);
    let passed = frame("passes", 14);
    let erred = frame("errs_by_the_guard", 9);
    let refused = frame("refuses_two_values", 1);
    let failed = frame("cannot_open_the_test_link", 1);
    let stopped = frame("is_stopped_by_a_request", 7);
    let cases: Vec<(&str, &Value, &str, Option<Value>)> = vec![
        (
            "a kind of another version",
            &started,
            "/kind",
            Some(json!("progress")),
        ),
        ("no protocol", &hello, "/protocols", Some(json!([]))),
        (
            "a protocol by its number",
            &hello,
            "/protocols",
            Some(json!(["1"])),
        ),
        (
            "a runtime that names no sources",
            &hello,
            "/generator",
            None,
        ),
        (
            "a runtime by a release",
            &hello,
            "/generator",
            Some(json!("0.1.0")),
        ),
        (
            "a suite known by its version alone",
            &hello,
            "/suite/source_hash",
            None,
        ),
        (
            "a version that is an empty text",
            &hello,
            "/suite/version",
            Some(json!("")),
        ),
        (
            "a test case with an empty purpose",
            &suite,
            "/test_cases/0/description",
            Some(json!("")),
        ),
        (
            "a secret with a default",
            &suite,
            "/module_parameters/1/default",
            Some(json!("00")),
        ),
        (
            "a value of no type",
            &suite,
            "/module_parameters/0/type",
            None,
        ),
        (
            "a text of no bound",
            &suite,
            "/module_parameters/0/type/bound",
            None,
        ),
        (
            "an enum of no variant",
            &suite,
            "/module_parameters/2/type/variants",
            Some(json!([])),
        ),
        (
            "a default as a number",
            &suite,
            "/module_parameters/3/default",
            Some(json!(500)),
        ),
        (
            "a test case neither selected nor not",
            &suite,
            "/test_cases/0/selected",
            None,
        ),
        (
            "a start on a clock that is neither",
            &started,
            "/clock",
            Some(json!("fast")),
        ),
        ("a start that names no clock", &started, "/clock", None),
        ("a real clock of no known zero", &live, "/utc_us", None),
        (
            "a zero as a date",
            &live,
            "/utc_us",
            Some(json!("2026-12-25T00:00:00Z")),
        ),
        (
            "a wall time of a virtual clock",
            &started,
            "/utc_us",
            Some(json!("1798156800000000")),
        ),
        (
            "a record the test log does not have",
            &record,
            "/record/kind",
            Some(json!("paused")),
        ),
        (
            "a record at an instant as a number",
            &record,
            "/record/at",
            Some(json!(0)),
        ),
        (
            "octets no codec read that do not say why",
            &unread,
            "/detail",
            None,
        ),
        ("a why with no words", &unread, "/detail", Some(json!(""))),
        (
            "octets no codec read of no octets",
            &unread,
            "/record/octets",
            None,
        ),
        (
            "octets no codec read with a value",
            &unread,
            "/record/value",
            Some(json!({})),
        ),
        (
            "a why inside the record of the test log",
            &unread,
            "/record/detail",
            Some(json!("the octets end before the entry does")),
        ),
        (
            "a why of a message that reads",
            &detected,
            "/detail",
            Some(json!("it reads")),
        ),
        (
            "a why said again where the message is taken",
            &taken,
            "/detail",
            Some(json!("the octets end before the entry does")),
        ),
        ("a crossing of no direction", &crossing, "/direction", None),
        (
            "a crossing with its value and its octets",
            &crossing,
            "/crossing/octets",
            Some(json!("00")),
        ),
        ("a message not sent that is none", &unsent, "/unsent", None),
        ("an end with no outcome", &passed, "/outcome", None),
        (
            "a verdict in the document's spelling",
            &passed,
            "/verdict",
            Some(json!("inconclusive")),
        ),
        ("a verdict that counts nothing", &passed, "/records", None),
        ("a count as a number", &passed, "/crossings", Some(json!(2))),
        ("an error that says no cause", &erred, "/error", None),
        (
            "a cause that is the test bed's",
            &erred,
            "/error/cause",
            Some(json!("test-link-unavailable")),
        ),
        (
            "a pass with a cause of an error",
            &erred,
            "/verdict",
            Some(json!("pass")),
        ),
        (
            "a refusal of nothing",
            &refused,
            "/refusals",
            Some(json!([])),
        ),
        (
            "a refusal of no reason",
            &refused,
            "/refusals/0/reason",
            None,
        ),
        (
            "a reason of another subject",
            &refused,
            "/refusals/0/subject",
            Some(json!("feature")),
        ),
        ("a failure of no class", &failed, "/failure/class", None),
        (
            "a failure of a class of its own",
            &failed,
            "/failure/class",
            Some(json!("test-link-slow")),
        ),
        (
            "a failure with no words",
            &failed,
            "/failure/detail",
            Some(json!("")),
        ),
        ("a failure that hides what it lost", &failed, "/lost", None),
        (
            "a failure that hides what it did not send",
            &failed,
            "/unsent",
            None,
        ),
        (
            "a failure with a verdict",
            &failed,
            "/verdict",
            Some(json!("fail")),
        ),
        (
            "a stop with a verdict",
            &stopped,
            "/verdict",
            Some(json!("pass")),
        ),
        ("a stop nobody asked for", &stopped, "/by", None),
    ];
    for (what, valid, pointer, to) in cases {
        let changed = changed(valid, pointer, to);
        assert!(
            !violations(&validator, &changed).is_empty(),
            "the schema admits {what}: {changed}"
        );
    }
}

/// The request schema refuses what no executable takes: each change of one
/// member of a request of an exchange, which it first shows valid.
#[test]
fn the_request_schema_rejects_what_no_executable_takes() {
    let validator = validator(&parsed(REQUEST));
    let request = |name: &str, place: usize| valid_line(name, place, true, &validator);
    let describe = request("describes_the_suite", 0);
    let check = request("accepts_a_campaign", 0);
    let run = request("passes", 0);
    let bounded = request("is_not_read_fast_enough", 0);
    let stop = request("is_stopped_by_a_request", 1);
    let cases: Vec<(&str, &Value, &str, Option<Value>)> = vec![
        ("a request of no protocol", &describe, "/protocol", None),
        (
            "another protocol",
            &describe,
            "/protocol",
            Some(json!("sce-test-run.v2")),
        ),
        (
            "a request of no version",
            &describe,
            "/request",
            Some(json!("list")),
        ),
        ("no world said", &describe, "/world", None),
        (
            "a feature twice",
            &describe,
            "/world",
            Some(json!(["job-retry", "job-retry"])),
        ),
        (
            "a check of no test case",
            &check,
            "/test_cases",
            Some(json!([])),
        ),
        (
            "a check that would run",
            &check,
            "/buffer_bytes",
            Some(json!("4096")),
        ),
        (
            "a value as a number",
            &check,
            "/parameters/device_address",
            Some(json!(3)),
        ),
        (
            "a value that is none",
            &check,
            "/parameters/device_address",
            Some(Value::Null),
        ),
        ("a run of no test case", &run, "/test_case", None),
        (
            "a run of two test cases",
            &run,
            "/test_case",
            Some(json!(["passes", "fails"])),
        ),
        ("a run that says no values", &run, "/parameters", None),
        (
            "a trace of another shape",
            &run,
            "/replay/schema",
            Some(json!("sce-test-log.v1")),
        ),
        (
            "a trace by its file's name",
            &run,
            "/replay",
            Some(json!("trace.json")),
        ),
        ("a member of no run", &run, "/seed", Some(json!("7"))),
        (
            "a bound of nothing",
            &bounded,
            "/buffer_bytes",
            Some(json!("0")),
        ),
        (
            "a bound as a number",
            &bounded,
            "/buffer_bytes",
            Some(json!(4096)),
        ),
        (
            "a stop with more to say",
            &stop,
            "/after",
            Some(json!("100")),
        ),
    ];
    for (what, valid, pointer, to) in cases {
        let changed = changed(valid, pointer, to);
        assert!(
            !violations(&validator, &changed).is_empty(),
            "the schema admits {what}: {changed}"
        );
    }
}
