// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The replay scenario: the engine-neutral scenario every backend's driver replays
//! against a generated `datamodel="sce-static"` machine (docs/SCE_ACCEPTED_SUBSET.md
//! §2.15, "What holds the scenarios to one meaning").
//!
//! A replay scenario names its `machine` and lists `steps`, each an event sent in
//! (or time moved on) and what the machine must hold after it: its state, its
//! active configuration, its variables as its saved state writes them, what it
//! asked of its host, the child hosts its host was asked for, what it sent its Mesh
//! peers, and whether it ended. It is read by eight drivers in seven languages, and a
//! member one of them does not know is ignored by most and refused by the C one: a
//! key that is misspelt (`hostcalls`, `advance`) therefore passes in six engines,
//! which never look at it, and fails in the seventh, and a step that judged nothing
//! is a pass.
//!
//! A scenario of the standard host features (docs/SCE_HOST_FEATURES.md) is the
//! same format replayed against the reference host instead: its steps may give
//! the host directives and expect what the host was asked and holds, and nothing
//! a machine's own drivers read beyond its state and variables ([`Dialect`]).
//!
//! # Why the product owns this
//!
//! The format is SCE's, as the scenario set ([`crate::scenario_set`]) is: a project
//! that writes scenarios for its own machines checks them with `sce-codegen
//! scenarios`, without a runner, and every driver reads the members this module
//! names. This is the one place the vocabulary and the rules between its members
//! are held; `sce-build/tests/every_replay_scenario_keeps_to_its_vocabulary.rs`
//! holds every committed scenario to it.
//!
//! # Findings, not refusals
//!
//! Like a scenario set's, a replay scenario's problems are answered all at once
//! ([`problems`]), each with a JSON pointer to where it is and a code
//! ([`PROBLEM_CODES`]). With the machine's document in hand ([`MachineFacts`]),
//! the names a scenario uses are held to it too: the events it sends, the states
//! and variables it expects ([`machine_problems`]), and every `null` it states,
//! which is an absent value and stands only where the machine declares an
//! optional one ([`Holds`], docs/adr/0055, section 4).
//!
//! # One spelling a type
//!
//! A byte string is written `{"hex": "<digits>"}`, two hexadecimal digits a byte,
//! either case read and lower case written ([`hex_bytes`], [`bytes_value`]); a text
//! stays a JSON string. A value is read by how it is written, not by a type its
//! reader would have to know, so a driver turns every byte string the scenario states
//! outside its `deployment` into its machine's wire spelling, the text of its bytes
//! ([`bytes_as_wire`]), as it reads the scenario, with no type in hand, and holds the
//! machine to that. With the machine's document in hand,
//! a byte string written as a text, and `{"hex": ...}` where the machine declares no
//! byte string, are found at their place. A record whose one field is named `hex`
//! could not be told from a byte string, so a scenario states none, and no object of
//! that one member inside a JSON object of no schema either.
//!
//! # The deployment
//!
//! A machine built from the values its deployment supplies
//! (`<data sce:from="deployment">`, docs/adr/0109, D12) is given them in
//! `deployment`: the JSON object a configuration file holds, which every driver
//! hands as its text to the machine's own `<Machine>Deployment::read`, so a scenario
//! is refused where a configuration would be. With the document in hand, its members
//! are held to the values the document declares ([`MachineFacts::deployment`]). A
//! machine is built once, so scenarios that differ only in the deployment are one
//! file for each.
//!
//! # The open
//!
//! A machine that declares values it reads when it is opened
//! (`<data sce:from="open">`, docs/adr/0206, D1) is given them in `open`: the JSON
//! object of them, which a driver hands as its text to the machine's own
//! `<Machine>Open::read`, and opens the machine with them over the runs they say it
//! needs. With the document in hand, its members are held to the values the document
//! declares and each to its range ([`MachineFacts::open`]). A machine is opened once,
//! so scenarios that differ only in what it is opened with are one file for each.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

/// The members of a scenario. `router`, when `false`, says the driver registers no
/// Mesh router and no factory for the machine's children, so every send to a peer is
/// refused where it is made (`error.execution`): what a machine does on a device with
/// no link (docs/adr/0046, section 4). Absent or `true` is the router that records.
/// `inputs` is what the machine's host holds for each of its inputs as the machine
/// starts, by the input's name (docs/adr/0172, D4), which the start's turn reads.
/// `deployment` is the configuration the machine is built from, the values its
/// deployment supplies by their ids (docs/adr/0109, D12). `open` is what the
/// machine is opened with, the values it reads when it is opened by their ids
/// (docs/adr/0206, D3).
pub const TOP: &[&str] = &[
    "machine",
    "about",
    "router",
    "inputs",
    "deployment",
    "open",
    "steps",
];

/// The members of a step. `invoke` sends the step's `event` to the running
/// child session of that invoke, through the Mesh router the child was given,
/// as a peer's event: a path of invoke ids joined by `/` for a child's child.
/// `restore` saves the machine and restores it from the text before the step's
/// event or time (docs/adr/0045). `inputs` is what the machine's host holds for
/// each input it names from the step on, set before the step's event or time, so
/// every turn the step opens reads it (docs/adr/0172, D4). `advance_ms` and
/// `advance_us` move the machine's manual clock on, by whole milliseconds or by
/// whole microseconds, and run what came due: a step states its wait once, in the
/// unit it is written in, and a driver moves its clock by the microseconds of
/// either (docs/adr/0134).
pub const STEP: &[&str] = &[
    "note",
    "restore",
    "inputs",
    "event",
    "data",
    "dropped",
    "invoke",
    "advance_ms",
    "advance_us",
    "expect",
];

/// The members of a step's `expect`.
pub const EXPECT: &[&str] = &[
    "state",
    "configuration",
    "variables",
    "ended",
    "donedata",
    "host_calls",
    "child_hosts",
    "sent",
];

/// What a step that expects the machine ended may still state: a machine that
/// ended in a top-level `<final>` has no saved state, so no state, configuration
/// or variable can be read from it.
pub const AFTER_END: &[&str] = &["ended", "donedata", "host_calls", "child_hosts", "sent"];

/// The members of one entry of `host_calls`.
pub const HOST_CALL: &[&str] = &["action", "args"];

/// The members of one entry of `child_hosts`: the child host the machine's own
/// host was asked for, told by the invoke that started the child (`invoke`) and
/// how many children that invoke had started (`start`, from 1), the document it
/// started when the invoke names one of several (`candidate`), and what the child
/// asked of that host in the step (`host_calls`, as a machine's own are).
pub const CHILD_HOST: &[&str] = &["invoke", "start", "candidate", "host_calls"];

/// The members of one entry of `sent`. `invoke` and `start` say which child
/// session sent it, told as `child_hosts` tells a child: the path of invoke ids
/// that started it, and how many children that path had started, from 1. An
/// entry without them is the machine's own.
pub const SENT: &[&str] = &["target", "event", "data", "invoke", "start"];

/// The members of a scenario of the standard host features
/// ([`Dialect::HostFeatures`]): their drivers give the machine the reference host
/// and no Mesh router to choose, so a scenario of them has no `router`.
pub const HOST_FEATURE_TOP: &[&str] = &["machine", "about", "steps"];

/// The members of a step of a scenario of the standard host features
/// ([`Dialect::HostFeatures`]): `host` sets what the reference host is like before
/// the step, a step may then restore the machine, move time and send an event, in
/// that order. `restore` saves the machine and drives on the one restored from the
/// text, served by the same host, which the restore starts each running invocation
/// again for with `restarted` set (docs/adr/0150, D6). Its time is `advance_ms` or
/// `advance_us`, as a machine's step states it ([`STEP`]).
pub const HOST_FEATURE_STEP: &[&str] = &[
    "note",
    "host",
    "restore",
    "advance_ms",
    "advance_us",
    "event",
    "data",
    "expect",
];

/// The members of a step's `expect` in a scenario of the standard host features:
/// what the host was asked to start in the step (`host_invokes`) and what it holds
/// afterwards (`host_state`), beside the machine's state and variables.
pub const HOST_FEATURE_EXPECT: &[&str] = &["state", "variables", "host_invokes", "host_state"];

/// The directives a step's `host` may give the reference host
/// (docs/SCE_HOST_FEATURES.md): what its clock reads, what the platform and the
/// user say of a permission, the store's quota, the operations it fails, what
/// its transport answers, what its scripted model provider is like
/// (docs/adr/0087, section 9.1 item 7), the keys it signs, seals and tags with
/// (docs/SCE_HOST_FEATURES.md, sections 10 and 12), the bytes its random
/// source gives next (section 11), and the streams its audit log keeps
/// (section 15).
pub const HOST_DIRECTIVES: &[&str] = &[
    "clock",
    "permission",
    "user_decision",
    "quota",
    "fail",
    "http",
    "model",
    "cose_keys",
    "random",
    "audit",
];

/// Which drivers replay a scenario, and so which members it may carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    /// The seven drivers that replay a machine on its own, its host recording what
    /// it is asked (`sce-build/tests/fixtures/static_datamodel/scenarios`).
    Machine,
    /// The drivers that replay a machine against the reference host of the
    /// standard host features (docs/SCE_HOST_FEATURES.md,
    /// `tests/host_features/scenarios`).
    HostFeatures,
}

impl Dialect {
    /// The dialect `scenario` is written in: that of the standard host features
    /// when a step gives the host a directive or expects what the host was asked
    /// or holds — members no other driver reads — and the machine's otherwise.
    pub fn of(scenario: &Value) -> Self {
        let steps = scenario
            .get("steps")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let host = steps.iter().any(|step| {
            step.get("host").is_some()
                || step.get("expect").is_some_and(|expect| {
                    expect.get("host_invokes").is_some() || expect.get("host_state").is_some()
                })
        });
        if host {
            Self::HostFeatures
        } else {
            Self::Machine
        }
    }

    /// The name a report gives the dialect.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Machine => "machine",
            Self::HostFeatures => "host-features",
        }
    }

    fn top_members(self) -> &'static [&'static str] {
        match self {
            Self::Machine => TOP,
            Self::HostFeatures => HOST_FEATURE_TOP,
        }
    }

    fn step_members(self) -> &'static [&'static str] {
        match self {
            Self::Machine => STEP,
            Self::HostFeatures => HOST_FEATURE_STEP,
        }
    }

    fn expect_members(self) -> &'static [&'static str] {
        match self {
            Self::Machine => EXPECT,
            Self::HostFeatures => HOST_FEATURE_EXPECT,
        }
    }
}

/// Every code a [`Problem`] carries, in the order this module raises them.
pub const PROBLEM_CODES: &[&str] = &[
    "not-an-object",
    "unknown-member",
    "missing-member",
    "wrong-type",
    "no-steps",
    "time-in-two-units",
    "event-and-time",
    "needs-an-event",
    "dropped-child-event",
    "invoke-path",
    "read-after-end",
    "donedata-without-end",
    "send-target",
    "send-child",
    "start-from-one",
    "candidate-stem",
    "child-twice",
    "no-router",
    "bytes-hex",
    "machine-mismatch",
    "event-unmatched",
    "dropped-event-matches",
    "unknown-state",
    "unknown-variable",
    "unknown-input",
    "null-not-optional",
    "bytes-not-hex",
    "hex-not-bytes",
    "no-deployment",
    "deployment-not-read",
    "unknown-deployment-value",
    "missing-deployment-value",
    "deployment-value-type",
    "no-open",
    "open-not-read",
    "unknown-open-value",
    "missing-open-value",
    "open-value-range",
];

/// One thing wrong with a scenario: where it is (a JSON pointer into the
/// scenario), which rule it breaks ([`PROBLEM_CODES`]) and why, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub path: String,
    pub code: &'static str,
    pub detail: String,
}

/// Every problem gathered in one walk, each at the pointer it is under.
struct Found(Vec<Problem>);

impl Found {
    fn push(&mut self, path: &str, code: &'static str, detail: impl Into<String>) {
        debug_assert!(PROBLEM_CODES.contains(&code), "an unlisted code: {code}");
        self.0.push(Problem {
            path: path.to_string(),
            code,
            detail: detail.into(),
        });
    }

    /// `value` as an object, or the problem that it is none.
    fn object<'v>(
        &mut self,
        value: &'v Value,
        path: &str,
        what: &str,
    ) -> Option<&'v Map<String, Value>> {
        let object = value.as_object();
        if object.is_none() {
            self.push(path, "not-an-object", format!("{what} is a JSON object"));
        }
        object
    }

    /// Each member of `object` that is not one of `allowed`.
    fn unknown(&mut self, object: &Map<String, Value>, allowed: &[&str], path: &str, what: &str) {
        for key in object.keys().filter(|key| !allowed.contains(&key.as_str())) {
            self.push(
                &format!("{path}/{}", pointer_token(key)),
                "unknown-member",
                format!(
                    "{what} carries `{key}`, which no driver replays (the members are: {})",
                    allowed.join(", ")
                ),
            );
        }
    }

    /// Whether the member `key` of `object`, when present, is of the kind `holds`
    /// accepts; a problem names `kind` when it is not.
    fn typed(
        &mut self,
        object: &Map<String, Value>,
        key: &str,
        path: &str,
        kind: &str,
        holds: impl Fn(&Value) -> bool,
    ) {
        if let Some(value) = object.get(key) {
            if !holds(value) {
                self.push(
                    &format!("{path}/{}", pointer_token(key)),
                    "wrong-type",
                    format!("`{key}` is {kind}"),
                );
            }
        }
    }
}

/// `key` as one token of a JSON pointer (RFC 6901).
fn pointer_token(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// The member a byte string is written under: `{"hex": "<digits>"}`.
pub const HEX: &str = "hex";

/// Whether `value` is written as a byte string: an object whose one member is
/// [`HEX`]. What its digits hold is [`hex_bytes`]'s to read.
pub fn is_written_as_bytes(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|members| members.len() == 1 && members.contains_key(HEX))
}

/// The bytes of `value`, a byte string as a scenario writes one:
/// `{"hex": "<digits>"}`, two hexadecimal digits a byte, either case read.
/// `None` for any other value, and for digits that are not an even number of
/// hexadecimal digits.
pub fn hex_bytes(value: &Value) -> Option<Vec<u8>> {
    if !is_written_as_bytes(value) {
        return None;
    }
    let digits = value.get(HEX)?.as_str()?.as_bytes();
    let (pairs, rest) = digits.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    pairs
        .iter()
        .map(|&[high, low]| {
            let high = char::from(high).to_digit(16)?;
            let low = char::from(low).to_digit(16)?;
            u8::try_from(high * 16 + low).ok()
        })
        .collect()
}

/// `bytes` as a scenario writes a byte string: `{"hex": "<digits>"}`, two
/// lower-case hexadecimal digits a byte.
pub fn bytes_value(bytes: &[u8]) -> Value {
    use std::fmt::Write as _;
    let mut digits = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(digits, "{byte:02x}");
    }
    let mut members = Map::new();
    members.insert(HEX.to_string(), Value::String(digits));
    Value::Object(members)
}

/// `value` with every byte string it states ([`hex_bytes`]) written as a machine's
/// wire writes one: the text of its bytes, each byte the character of that code
/// point (docs/adr/0005, decision 2). What a driver hands a machine as an event's
/// data, and what it holds the values it reads back to. A value written as a byte
/// string whose digits do not read is left as it is, for the vocabulary to refuse.
pub fn bytes_as_wire(value: &Value) -> Value {
    if let Some(bytes) = hex_bytes(value) {
        return Value::String(bytes.iter().copied().map(char::from).collect());
    }
    match value {
        Value::Object(members) => Value::Object(
            members
                .iter()
                .map(|(key, member)| (key.clone(), bytes_as_wire(member)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(bytes_as_wire).collect()),
        other => other.clone(),
    }
}

/// Each value under `value`, at `path`, written as a byte string
/// ([`is_written_as_bytes`]) whose digits are not two hexadecimal digits a byte.
fn hex_spellings(found: &mut Found, value: &Value, path: &str) {
    if is_written_as_bytes(value) {
        if hex_bytes(value).is_none() {
            found.push(
                &format!("{path}/hex"),
                "bytes-hex",
                "a byte string is written `{\"hex\": \"<digits>\"}`: an even number of hexadecimal \
                 digits, two a byte",
            );
        }
        return;
    }
    match value {
        Value::Object(members) => {
            for (key, member) in members {
                hex_spellings(found, member, &format!("{path}/{}", pointer_token(key)));
            }
        }
        Value::Array(items) => {
            for (n, item) in items.iter().enumerate() {
                hex_spellings(found, item, &format!("{path}/{n}"));
            }
        }
        _ => {}
    }
}

/// Every reason `scenario` is not one every driver of its [`Dialect`] replays the
/// same way, in document order; empty when it is.
pub fn problems(scenario: &Value) -> Vec<Problem> {
    let dialect = Dialect::of(scenario);
    let mut found = Found(Vec::new());
    let Some(top) = found.object(scenario, "", "a scenario") else {
        return found.0;
    };
    found.unknown(top, dialect.top_members(), "", "the scenario");
    match top.get("machine") {
        None => found.push(
            "",
            "missing-member",
            "`machine` names the fixture, or the standard statechart, the scenario drives",
        ),
        Some(machine) if machine.as_str().is_none_or(str::is_empty) => found.push(
            "/machine",
            "wrong-type",
            "`machine` is the name of the fixture, or the standard statechart, the scenario \
             drives",
        ),
        Some(_) => {}
    }
    found.typed(top, "about", "", "text", Value::is_string);
    found.typed(
        top,
        "router",
        "",
        "`true` or `false`, whether the driver gives the machine one",
        Value::is_boolean,
    );
    input_values(&mut found, top, "");
    if let Some(inputs) = top.get("inputs") {
        hex_spellings(&mut found, inputs, "/inputs");
    }
    // A scenario of the standard host features carries no `deployment`, which is
    // found above as a member its drivers do not read.
    if dialect == Dialect::Machine {
        found.typed(
            top,
            "deployment",
            "",
            "an object of each value the machine's deployment supplies, by the value's id",
            Value::is_object,
        );
        found.typed(
            top,
            "open",
            "",
            "an object of each value the machine is opened with, by the value's id",
            Value::is_object,
        );
    }
    // A scenario of the standard host features carries no `router` (found above as
    // a member its drivers do not read), so only the machine's dialect runs without one.
    let routed =
        dialect != Dialect::Machine || top.get("router").and_then(Value::as_bool) != Some(false);
    match top.get("steps").map(Value::as_array) {
        None => found.push("", "missing-member", "`steps` is the list of steps"),
        Some(None) => found.push("/steps", "wrong-type", "`steps` is an array"),
        Some(Some(steps)) if steps.is_empty() => found.push(
            "/steps",
            "no-steps",
            "a scenario with no steps judges nothing",
        ),
        Some(Some(steps)) => {
            for (n, step) in steps.iter().enumerate() {
                let path = format!("/steps/{n}");
                step_problems(&mut found, step, &path, dialect);
                if !routed {
                    without_router(&mut found, step, &path);
                }
            }
        }
    }
    found.0
}

/// The first of [`problems`], in words, or `Ok` when there is none — for a caller
/// that holds a scenario to the vocabulary and stops at the first reason.
pub fn check(scenario: &Value) -> Result<(), String> {
    match problems(scenario).into_iter().next() {
        Some(problem) => Err(format!(
            "{}: {}",
            display_path(&problem.path),
            problem.detail
        )),
        None => Ok(()),
    }
}

/// A pointer as a reader of a message names the place: `the scenario` for the
/// whole, and `step 3` where the pointer is under a step.
fn display_path(path: &str) -> String {
    if path.is_empty() {
        return "the scenario".to_string();
    }
    match path.strip_prefix("/steps/") {
        Some(rest) => {
            let (n, below) = rest.split_once('/').unwrap_or((rest, ""));
            if below.is_empty() {
                format!("step {n}")
            } else {
                format!("step {n} (/{below})")
            }
        }
        None => path.to_string(),
    }
}

/// What a step of a scenario run with no router may not state: a send to a peer is
/// refused before anything records it, so a `sent` would judge nothing, and a child
/// is given no router for a step's `invoke` to reach it through.
fn without_router(found: &mut Found, step: &Value, path: &str) {
    if step.get("invoke").is_some() {
        found.push(
            &format!("{path}/invoke"),
            "no-router",
            "a scenario with no router gives no child one, so no step reaches a child by `invoke`",
        );
    }
    if step
        .get("expect")
        .and_then(|expect| expect.get("sent"))
        .is_some()
    {
        found.push(
            &format!("{path}/expect/sent"),
            "no-router",
            "a scenario with no router records no send, so no step states what was `sent`",
        );
    }
}

fn step_problems(found: &mut Found, step: &Value, path: &str, dialect: Dialect) {
    let Some(step) = found.object(step, path, "a step") else {
        return;
    };
    found.unknown(step, dialect.step_members(), path, "the step");
    if let Some(directives) = step.get("host") {
        let at = format!("{path}/host");
        if let Some(directives) = found.object(directives, &at, "`host`") {
            found.unknown(directives, HOST_DIRECTIVES, &at, "`host`");
        }
    }
    found.typed(step, "note", path, "text", Value::is_string);
    input_values(found, step, path);
    for key in ["data", "expect", "inputs"] {
        if let Some(value) = step.get(key) {
            hex_spellings(found, value, &format!("{path}/{key}"));
        }
    }
    // A step that does not restore leaves the member out: `false` would read as a
    // choice a driver has to make, and a driver that skipped the member would
    // make it by accident.
    found.typed(step, "restore", path, "`true`, or left out", |v| {
        v.as_bool() == Some(true)
    });
    found.typed(step, "event", path, "an event name", |v| {
        v.as_str().is_some_and(|name| !name.is_empty())
    });
    found.typed(step, "dropped", path, "true or false", Value::is_boolean);
    found.typed(
        step,
        "advance_ms",
        path,
        "a whole number of milliseconds",
        Value::is_u64,
    );
    found.typed(
        step,
        "advance_us",
        path,
        "a whole number of microseconds",
        Value::is_u64,
    );
    // One wait, written once: a driver moves its clock by the microseconds of
    // whichever member the step states, and two of them would be two waits or
    // one, by the driver.
    if step.contains_key("advance_ms") && step.contains_key("advance_us") {
        found.push(
            path,
            "time-in-two-units",
            "a step states its wait once, as `advance_ms` or as `advance_us`",
        );
    }
    let moves_time = step.contains_key("advance_ms") || step.contains_key("advance_us");
    // The host-features drivers move time and then send the event, all of them;
    // the machine's drivers do not agree on an order.
    if dialect == Dialect::Machine && step.contains_key("event") && moves_time {
        found.push(
            path,
            "event-and-time",
            "a step sends an event or moves time, not both: the drivers do not agree on which \
             comes first",
        );
    }
    for key in ["data", "dropped", "invoke"] {
        if step.contains_key(key) && !step.contains_key("event") {
            found.push(
                &format!("{path}/{key}"),
                "needs-an-event",
                format!("`{key}` belongs to a step that sends an event"),
            );
        }
    }
    if let Some(invoke) = step.get("invoke") {
        invoke_path(
            found,
            invoke,
            &format!("{path}/invoke"),
            "the step's `invoke`",
        );
        // Whether an event is dropped is a question of the machine's own events;
        // a child's are not the machine's to judge.
        if step.contains_key("dropped") {
            found.push(
                &format!("{path}/dropped"),
                "dropped-child-event",
                "`dropped` belongs to an event the machine itself is sent",
            );
        }
    }
    match step.get("expect") {
        None => found.push(
            path,
            "missing-member",
            "a step states what it expects in `expect`",
        ),
        Some(expect) => expect_problems(found, expect, &format!("{path}/expect"), dialect),
    }
}

/// The `inputs` of a scenario or a step, under `path`, when it states some: an
/// object of each input's value by the input's name (docs/adr/0172, D4). An input is
/// a fixed-width integer, a `bool` or an enum, so a value is a whole number, a truth
/// value or a variant's declared name, and never absent.
fn input_values(found: &mut Found, holder: &Map<String, Value>, path: &str) {
    found.typed(
        holder,
        "inputs",
        path,
        "an object of each input's value, a whole number, `true` or `false`, or a \
         variant's name, by the input's name",
        |inputs| {
            inputs.as_object().is_some_and(|values| {
                values.values().all(|value| {
                    value.is_u64() || value.is_i64() || value.is_boolean() || value.is_string()
                })
            })
        },
    );
}

fn expect_problems(found: &mut Found, expect: &Value, path: &str, dialect: Dialect) {
    let Some(expect) = found.object(expect, path, "`expect`") else {
        return;
    };
    found.unknown(expect, dialect.expect_members(), path, "`expect`");
    found.typed(
        expect,
        "host_invokes",
        path,
        "an array of the requests the host was asked to start",
        Value::is_array,
    );
    found.typed(
        expect,
        "host_state",
        path,
        "an object of what the host holds",
        Value::is_object,
    );
    found.typed(expect, "state", path, "a state id", Value::is_string);
    found.typed(
        expect,
        "configuration",
        path,
        "an array of state ids",
        |v| {
            v.as_array()
                .is_some_and(|ids| ids.iter().all(Value::is_string))
        },
    );
    found.typed(
        expect,
        "variables",
        path,
        "an object of variable values",
        Value::is_object,
    );
    found.typed(expect, "ended", path, "true or false", Value::is_boolean);
    if expect.get("ended").and_then(Value::as_bool) == Some(true) {
        for key in expect
            .keys()
            .filter(|key| !AFTER_END.contains(&key.as_str()))
            .filter(|key| EXPECT.contains(&key.as_str()))
        {
            found.push(
                &format!("{path}/{}", pointer_token(key)),
                "read-after-end",
                format!("a machine that ended has no `{key}` to read"),
            );
        }
    } else if expect.contains_key("donedata") {
        found.push(
            &format!("{path}/donedata"),
            "donedata-without-end",
            "`donedata` belongs to a step that expects `ended`",
        );
    }
    if let Some(calls) = expect.get("host_calls") {
        host_call_problems(found, calls, &format!("{path}/host_calls"));
    }
    if let Some(children) = expect.get("child_hosts") {
        child_host_problems(found, children, &format!("{path}/child_hosts"));
    }
    if let Some(sends) = expect.get("sent") {
        sent_problems(found, sends, &format!("{path}/sent"));
    }
}

fn sent_problems(found: &mut Found, sends: &Value, path: &str) {
    let Some(sends) = sends.as_array() else {
        found.push(path, "wrong-type", "`sent` is an array");
        return;
    };
    for (n, send) in sends.iter().enumerate() {
        let at = format!("{path}/{n}");
        let Some(send) = found.object(send, &at, "a send") else {
            continue;
        };
        found.unknown(send, SENT, &at, "a send");
        // A peer is named `#name`; `#_internal`, `#_parent` and a session's
        // `#_scxml_<id>` are the SCXML processor's own, and what goes to them is
        // no host's to see.
        match send.get("target").map(Value::as_str) {
            None => found.push(&at, "missing-member", "a send names its `target`"),
            Some(Some(target))
                if target.starts_with('#') && target.len() >= 2 && !target.starts_with("#_") => {}
            Some(target) => found.push(
                &format!("{at}/target"),
                "send-target",
                format!(
                    "a send's `target` is a peer as the document writes it (`#name`), not `{}`",
                    target.unwrap_or("a value that is no text")
                ),
            ),
        }
        match send.get("event") {
            None => found.push(&at, "missing-member", "a send names its `event`"),
            Some(event) if !event.is_string() => found.push(
                &format!("{at}/event"),
                "wrong-type",
                "`event` is an event name",
            ),
            Some(_) => {}
        }
        // A child's send is told by the path that started it and the start; one
        // without the other names no child.
        match (send.get("invoke"), send.get("start")) {
            (None, None) => {}
            (Some(invoke), Some(start)) => {
                invoke_path(found, invoke, &format!("{at}/invoke"), "a send's `invoke`");
                if start.as_u64().is_none_or(|start| start < 1) {
                    found.push(
                        &format!("{at}/start"),
                        "start-from-one",
                        "a send's `start` counts the starts of its invoke from 1",
                    );
                }
            }
            _ => found.push(
                &at,
                "send-child",
                "a child's send states both its `invoke` and its `start`",
            ),
        }
    }
}

/// A path of invoke ids, joined by `/` for a child's child: an XML id cannot
/// contain `/`, so the join is unambiguous, and no id in it is empty.
fn invoke_path(found: &mut Found, path: &Value, at: &str, what: &str) {
    match path.as_str() {
        None => found.push(at, "invoke-path", format!("{what} is a path of invoke ids")),
        Some(text) if text.split('/').any(str::is_empty) => found.push(
            at,
            "invoke-path",
            format!("{what} `{text}` is invoke ids joined by `/`, none of them empty"),
        ),
        Some(_) => {}
    }
}

/// The calls a host was asked for, as `host_calls` writes them: of the machine's
/// own host, and of each child host in `child_hosts`.
fn host_call_problems(found: &mut Found, calls: &Value, path: &str) {
    let Some(calls) = calls.as_array() else {
        found.push(path, "wrong-type", "`host_calls` is an array");
        return;
    };
    for (n, call) in calls.iter().enumerate() {
        let at = format!("{path}/{n}");
        let Some(call) = found.object(call, &at, "a host call") else {
            continue;
        };
        found.unknown(call, HOST_CALL, &at, "a host call");
        if call.get("action").and_then(Value::as_str).is_none() {
            found.push(&at, "missing-member", "a host call names its `action`");
        }
        if call.get("args").and_then(Value::as_array).is_none() {
            found.push(
                &at,
                "missing-member",
                "a host call carries its `args` as an array",
            );
        }
    }
}

/// The child hosts a step states. A child is told by the invoke and the start, so
/// two entries of one step that name the same child are one child stated twice,
/// and the driver, which writes each child once, could never match both.
fn child_host_problems(found: &mut Found, children: &Value, path: &str) {
    let Some(children) = children.as_array() else {
        found.push(path, "wrong-type", "`child_hosts` is an array");
        return;
    };
    let mut seen: Vec<(&str, u64)> = Vec::new();
    for (n, child) in children.iter().enumerate() {
        let at = format!("{path}/{n}");
        let Some(child) = found.object(child, &at, "a child host") else {
            continue;
        };
        found.unknown(child, CHILD_HOST, &at, "a child host");
        let invoke = child.get("invoke").and_then(Value::as_str);
        if invoke.is_none() {
            found.push(
                &at,
                "missing-member",
                "a child host names the `invoke` that started its child",
            );
        }
        let start = child
            .get("start")
            .and_then(Value::as_u64)
            .filter(|start| *start >= 1);
        if start.is_none() {
            found.push(
                &at,
                "start-from-one",
                "a child host counts the `start` of its invoke from 1",
            );
        }
        if let Some(candidate) = child.get("candidate") {
            if candidate.as_str().is_none_or(str::is_empty) {
                found.push(
                    &format!("{at}/candidate"),
                    "candidate-stem",
                    "a child host's `candidate` is the stem of the document it started",
                );
            }
        }
        match child.get("host_calls") {
            None => found.push(
                &at,
                "missing-member",
                "a child host states the `host_calls` of its child",
            ),
            Some(calls) => host_call_problems(found, calls, &format!("{at}/host_calls")),
        }
        if let (Some(invoke), Some(start)) = (invoke, start) {
            if seen.contains(&(invoke, start)) {
                found.push(
                    &at,
                    "child-twice",
                    format!("`child_hosts` states the child of `{invoke}` start {start} twice"),
                );
            }
            seen.push((invoke, start));
        }
    }
}

/// What a value a scenario states at a place may be, by what the machine declares
/// there: in particular whether it may be `null`, the absent value of an optional
/// value (docs/adr/0055, section 4). A variable, a record's field, a field of an
/// event's payload and a pair of a `<donedata>` each hold one of these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holds {
    /// A value that is never absent: a number, a bool, a text, a value of an
    /// enum, a list of those.
    Present,
    /// A byte string, never absent: written `{"hex": "<digits>"}`, never as a
    /// text ([`hex_bytes`]).
    Bytes,
    /// `optional<T>`: `null`, or a value of what `T` holds.
    Optional(Box<Holds>),
    /// A record: an object, each field held as its schema declares it.
    Record(BTreeMap<String, Holds>),
    /// A list: an array, each element held as its element type is.
    List(Box<Holds>),
    /// A union (docs/adr/0092, section 6.1 item 7): an object holding its tag
    /// under the key `tag`, never absent, beside the fields of the case the
    /// tag names. Each case is held by its variant's declared name as the
    /// record it holds is, an empty case as a record of no field.
    Union {
        tag: String,
        cases: BTreeMap<String, Holds>,
    },
    /// A JSON object of no schema (docs/adr/0163, "Amendment (2026-12-25)", A1),
    /// never absent: an object, each member of it [`Self::Json`].
    JsonObject,
    /// A value inside a [`Self::JsonObject`], at any depth of it: any JSON value,
    /// `null` among them, since no type says what stands there.
    Json,
}

/// What a union's tag holds: a value of its enum, never absent.
static TAG: Holds = Holds::Present;

/// What a member of a JSON object of no schema holds, and all below it.
static INSIDE: Holds = Holds::Json;

/// A type whose place [`Holds`] cannot read: an alias the scope the type is
/// read in does not hold. The parser reads every import of a document it reads
/// from its files, so an alias is missing only where what the judge was handed
/// is defective: a model read with no files beside it, or a record that holds
/// itself through its documents. It is reported: read as a record of no field,
/// it would refuse every `null` under it in the scenario's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadType {
    /// What the alias was to name: `record` or `union`.
    pub kind: &'static str,
    /// The alias, as the document that writes the type spells it.
    pub alias: String,
}

impl UnreadType {
    fn record(alias: &str) -> Self {
        Self {
            kind: "record",
            alias: alias.to_string(),
        }
    }
}

impl std::fmt::Display for UnreadType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "`{kind}:{alias}` names no {kind} of the scope it is read in",
            kind = self.kind,
            alias = self.alias
        )
    }
}

/// A machine whose facts cannot be read ([`MachineFacts::of`]): the place of
/// its document that holds a type [`Holds`] cannot read, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadFacts {
    /// The machine's name, as a scenario gives it.
    pub machine: String,
    /// The place in words: a variable, or the payload of an event.
    pub place: String,
    /// The alias that place's type names and its scope does not hold.
    pub unread: UnreadType,
}

impl std::fmt::Display for UnreadFacts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the replay judge cannot read what {} of `{}` holds: {}",
            self.place, self.machine, self.unread
        )
    }
}

impl std::error::Error for UnreadFacts {}

impl Holds {
    /// `optional<T>` over a scalar.
    pub fn optional() -> Self {
        Self::Optional(Box::new(Self::Present))
    }

    /// What a value of `ty` holds, read in `scope` at every depth: each record
    /// and union by the document its alias names there, its fields read in
    /// that document's own scope. An alias the scope does not hold is
    /// [`UnreadType`]: read as a record of no field, it would refuse every
    /// `null` under it in the scenario's name.
    pub fn of_type(
        ty: &crate::forge::value_type::ValueType,
        scope: &crate::forge::value_type::TypeScope,
    ) -> Result<Self, UnreadType> {
        use crate::forge::value_type::ValueType;
        Ok(match ty {
            ValueType::Scalar(_)
            | ValueType::Text { .. }
            | ValueType::Regexp { .. }
            | ValueType::Decimal(_) => Self::Present,
            ValueType::JsonObject(_) => Self::JsonObject,
            ValueType::Bytes { .. } => Self::Bytes,
            ValueType::Optional { elem } => Self::Optional(Box::new(Self::of_type(elem, scope)?)),
            ValueType::List { elem, .. } => Self::List(Box::new(Self::of_type(elem, scope)?)),
            ValueType::Record { alias } => {
                let record = scope
                    .records
                    .get(alias)
                    .ok_or_else(|| UnreadType::record(alias))?;
                Self::of_fields(&record.fields, &record.scope)?
            }
            // docs/adr/0092, section 4: the tag, then the record of the case
            // it names, each case's record read in the union's own scope.
            ValueType::Union { alias } => {
                let union = scope.unions.get(alias).ok_or_else(|| UnreadType {
                    kind: "union",
                    alias: alias.clone(),
                })?;
                let cases = union
                    .cases
                    .iter()
                    .map(|case| -> Result<(String, Self), UnreadType> {
                        // A case that holds no record is one of no field.
                        let holds = match case.record.as_deref() {
                            None => Self::Record(BTreeMap::new()),
                            Some(held) => {
                                let record = union
                                    .scope
                                    .records
                                    .get(held)
                                    .ok_or_else(|| UnreadType::record(held))?;
                                Self::of_fields(&record.fields, &record.scope)?
                            }
                        };
                        Ok((case.variant.name.clone(), holds))
                    })
                    .collect::<Result<BTreeMap<String, Self>, UnreadType>>()?;
                Self::Union {
                    tag: union.tag.clone(),
                    cases,
                }
            }
            // A map or a set is stated as the array of its entries (docs/adr/0108,
            // D8), each `[key, value]` of a map and the key itself of a set, and
            // no payload holds one (D7). A map's key and value are a number, a
            // bool, an enum, a text, a byte string or a record, and this reading
            // admits `null` nowhere in its entries, an optional field of a record
            // value among them, which no scenario of a map states yet.
            ValueType::Map { .. } | ValueType::Set { .. } => Self::Present,
            // No lane holds a value of a member of an inductive document yet
            // (docs/adr/0164, D13): a document that declares one is refused by
            // name before a scenario is replayed.
            ValueType::Inductive { .. } => Self::Present,
            ValueType::Param { .. } => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        })
    }

    /// The record whose fields are `fields`, each read in `scope`
    /// ([`Self::of_type`]).
    fn of_fields(
        fields: &[(String, crate::forge::value_type::ValueType)],
        scope: &crate::forge::value_type::TypeScope,
    ) -> Result<Self, UnreadType> {
        Ok(Self::Record(
            fields
                .iter()
                .map(|(id, ty)| -> Result<(String, Self), UnreadType> {
                    Ok((id.clone(), Self::of_type(ty, scope)?))
                })
                .collect::<Result<BTreeMap<String, Self>, UnreadType>>()?,
        ))
    }

    /// What a variable declared `ty` holds, a record by the schema `records`
    /// names under its alias, and a union by the document `scope`, the
    /// statechart's scope, names under its alias ([`Self::of_type`]). A
    /// variable with no declared type (one outside `sce-static`) holds a value
    /// that is never absent.
    pub fn of_variable(
        ty: Option<&crate::forge::model::AlgorithmValueType>,
        records: &BTreeMap<String, crate::forge::model::EntrySchema>,
        scope: &crate::forge::value_type::TypeScope,
    ) -> Result<Self, UnreadType> {
        use crate::forge::model::AlgorithmValueType;
        // A record of entries by its schema; one that holds a list or a record,
        // which an optional variable holds (docs/adr/0087, Landing order item
        // 8), by walking its type in the statechart's scope. An alias neither
        // holds is [`UnreadType`]: the parser refuses a document that names a
        // record it does not import before this.
        let record = |alias: &str| match records.get(alias) {
            Some(schema) => Ok(Self::of_schema(schema)),
            None => Self::of_type(
                &crate::forge::value_type::ValueType::Record {
                    alias: alias.to_string(),
                },
                scope,
            ),
        };
        let union = |alias: &str| {
            Self::of_type(
                &crate::forge::value_type::ValueType::Union {
                    alias: alias.to_string(),
                },
                scope,
            )
        };
        Ok(match ty {
            None
            | Some(
                AlgorithmValueType::Scalar(_)
                | AlgorithmValueType::Text { .. }
                | AlgorithmValueType::Regexp { .. }
                | AlgorithmValueType::Decimal(_),
            ) => Self::Present,
            Some(AlgorithmValueType::JsonObject(_)) => Self::JsonObject,
            Some(AlgorithmValueType::Bytes { .. }) => Self::Bytes,
            Some(AlgorithmValueType::List { elem, .. }) => match elem.record_alias() {
                Some(alias) => Self::List(Box::new(record(alias)?)),
                None if matches!(**elem, AlgorithmValueType::Bytes { .. }) => {
                    Self::List(Box::new(Self::Bytes))
                }
                None => Self::Present,
            },
            Some(AlgorithmValueType::Record { alias }) => record(alias)?,
            // docs/adr/0092, section 6.1 item 7: read by its type, the tag
            // first and then the record of the case it names.
            Some(AlgorithmValueType::Union { alias }) => union(alias)?,
            // No statechart holds a map yet (docs/adr/0108, D10): a document
            // that declares one is refused by name before a scenario is
            // replayed.
            Some(AlgorithmValueType::Map { .. } | AlgorithmValueType::Set { .. }) => Self::Present,
            // No statechart holds a value of a member of an inductive document
            // yet (docs/adr/0164, D13), refused by name the same way.
            Some(AlgorithmValueType::Inductive { .. }) => Self::Present,
            Some(AlgorithmValueType::Optional { elem }) => {
                Self::Optional(Box::new(match &**elem {
                    AlgorithmValueType::Union { alias } => union(alias)?,
                    AlgorithmValueType::Bytes { .. } => Self::Bytes,
                    AlgorithmValueType::JsonObject(_) => Self::JsonObject,
                    other @ (AlgorithmValueType::Scalar(_)
                    | AlgorithmValueType::Text { .. }
                    | AlgorithmValueType::Regexp { .. }
                    | AlgorithmValueType::Optional { .. }
                    | AlgorithmValueType::Record { .. }
                    | AlgorithmValueType::List { .. }
                    | AlgorithmValueType::Map { .. }
                    | AlgorithmValueType::Set { .. }
                    | AlgorithmValueType::Decimal(_)
                    | AlgorithmValueType::Param { .. }
                    | AlgorithmValueType::Inductive { .. }) => match other.record_alias() {
                        Some(alias) => record(alias)?,
                        None => Self::Present,
                    },
                }))
            }
            Some(AlgorithmValueType::Param { .. }) => {
                unreachable!("{}", crate::forge::value_type::GENERIC_GENERATES_NOTHING)
            }
        })
    }

    /// The record `schema` declares: a field of `optional<T>` holds `null`, a
    /// field of `bytes` a byte string, and every other field a value that is never
    /// absent.
    pub fn of_schema(schema: &crate::forge::model::EntrySchema) -> Self {
        use crate::forge::model::{EntryType, SceType};
        Self::Record(
            schema
                .fields
                .iter()
                .map(|field| {
                    let holds = match &field.sce_type {
                        EntryType::Scalar(SceType::Bytes) => Self::Bytes,
                        EntryType::Optional {
                            elem: SceType::Bytes,
                        } => Self::Optional(Box::new(Self::Bytes)),
                        EntryType::Optional { .. } => Self::optional(),
                        EntryType::Scalar(_) => Self::Present,
                    };
                    (field.id.clone(), holds)
                })
                .collect(),
        )
    }

    /// What an argument of a host operation holds, by its type as
    /// [`crate::forge::native_action::argument_types`] writes it: `optional<T>`
    /// holds `null`, `bytes` and `lent bytes` a byte string, and every other a
    /// value that is never absent.
    fn of_argument(ty: &str) -> Self {
        let (optional, present) = match ty
            .strip_prefix("optional<")
            .and_then(|inner| inner.strip_suffix('>'))
        {
            Some(inner) => (true, inner),
            None => (false, ty),
        };
        // A recording host keeps a copy of the bytes a lent argument views
        // (docs/adr/0111, D7), so the scenario holds them as a byte string.
        let held = if present == "bytes" || present == crate::forge::native_action::LENT_BYTES {
            Self::Bytes
        } else {
            Self::Present
        };
        if optional {
            Self::Optional(Box::new(held))
        } else {
            held
        }
    }

    /// What the value of an expression of type `ty` holds: `null` where it is
    /// optional, and a byte string and a JSON object of no schema as one. A place
    /// that holds a value of a declared type is read by that type
    /// ([`Self::of_type`]), which says more.
    fn of_expression(ty: crate::forge::types::InferredType) -> Self {
        use crate::forge::types::{InferredType, OptionalElem};
        match ty {
            InferredType::Bytes => Self::Bytes,
            InferredType::Optional(OptionalElem::Bytes) => Self::Optional(Box::new(Self::Bytes)),
            InferredType::JsonObject => Self::JsonObject,
            InferredType::Optional(OptionalElem::JsonObject) => {
                Self::Optional(Box::new(Self::JsonObject))
            }
            other if other.is_optional() => Self::optional(),
            _ => Self::Present,
        }
    }

    /// Whether `null` stands here.
    fn admits_null(&self) -> bool {
        matches!(self, Self::Optional(_) | Self::Json)
    }

    /// What a present value of this holds: what stands inside an optional
    /// value, and this itself for any other.
    fn present(&self) -> &Self {
        match self {
            Self::Optional(inner) => inner.as_ref(),
            other => other,
        }
    }

    /// What the field `name` of a value of this holds, when this is a record
    /// that declares it.
    fn field(&self, name: &str) -> Option<&Self> {
        match self.present() {
            Self::Record(fields) => fields.get(name),
            _ => None,
        }
    }

    /// The case of a union `object`, a value of this, is in, by the text under
    /// its tag; `None` where this is no union or the object names none of its
    /// cases.
    fn case_of(&self, object: &Map<String, Value>) -> Option<&Self> {
        match self.present() {
            Self::Union { tag, cases } => object
                .get(tag)
                .and_then(Value::as_str)
                .and_then(|variant| cases.get(variant)),
            _ => None,
        }
    }

    /// What the member `name` of `object`, a value of this, holds: a record's
    /// field ([`Self::field`]), a union's tag, a field of the case the union's
    /// tag names, or any member of a JSON object of no schema.
    fn member(&self, name: &str, object: &Map<String, Value>) -> Option<&Self> {
        match self.present() {
            Self::Union { tag, .. } if tag == name => Some(&TAG),
            Self::Union { .. } => self.case_of(object).and_then(|case| case.field(name)),
            Self::JsonObject | Self::Json => Some(&INSIDE),
            _ => self.field(name),
        }
    }

    /// Whether a reader of `object`, a value of this, never reads its member
    /// `name`: a union's reader asks for its tag and the fields of the case the
    /// tag names, so a key of another case is stepped over whatever it holds,
    /// `null` among it (the flat spelling, docs/adr/0092, section 4.1).
    fn steps_over(&self, name: &str, object: &Map<String, Value>) -> bool {
        let Self::Union { tag, cases } = self.present() else {
            return false;
        };
        if tag == name {
            return false;
        }
        self.case_of(object)
            .is_some_and(|case| case.field(name).is_none())
            && cases.values().any(|other| other.field(name).is_some())
    }

    /// What an element of a value of this holds, when this is a list, or an array
    /// inside a JSON object of no schema, which itself is no array.
    fn element(&self) -> Option<&Self> {
        match self.present() {
            Self::List(element) => Some(element.as_ref()),
            Self::Json => Some(&INSIDE),
            _ => None,
        }
    }
}

/// What a scenario's names are held to, read from the machine's document: the
/// name the scenario must give it, its states, its variables, the event
/// descriptors of its transitions, and what each place a scenario states a value
/// at holds ([`Holds`]).
#[derive(Debug, Clone, Default)]
pub struct MachineFacts {
    /// The name a scenario gives the machine, its last `/`-separated segment
    /// compared: the document's stem, which is what every driver reads the
    /// machine under.
    pub name: String,
    /// Every state id of the document, compound, parallel and final ones
    /// included.
    pub states: BTreeSet<String>,
    /// Every variable the document declares, top-level and per state, with what
    /// it holds: what a saved state writes and a step's `variables` reads.
    pub variables: BTreeMap<String, Holds>,
    /// Every input the document declares (`<data sce:direction="in">`,
    /// docs/adr/0172, D1): the names a scenario's and a step's `inputs` give the
    /// machine's host a value of.
    pub inputs: BTreeSet<String>,
    /// Every event name the document writes — what a generated machine's table of
    /// its events holds.
    pub names: BTreeSet<String>,
    /// The `event` attribute of every transition, as written: a descriptor a name
    /// the machine is sent is matched against, `*` included.
    pub events: Vec<String>,
    /// The payload of each event the document imports a schema for, by the
    /// event's name: what a step's `data` and a send's `data` carry.
    pub payloads: BTreeMap<String, Holds>,
    /// What the `<donedata>` of each top-level `<final>` that declares one
    /// carries: what a step's `donedata` states, from whichever final the
    /// machine ended in.
    pub donedata: Vec<Holds>,
    /// What each argument of each host operation the document declares holds, by
    /// the action's name and in the document's order: `optional<T>` for an
    /// argument that may be absent, which a call of the host records as `null`
    /// when it is (docs/adr/0055, step 10), a byte string for an argument of
    /// `bytes`, and a value that is never absent for every other.
    pub host_arguments: BTreeMap<String, Vec<Holds>>,
    /// The values the machine's deployment supplies (`<data sce:from="deployment">`,
    /// docs/adr/0109, D12), in declaration order, each by its id with its type as
    /// the build bounds it, or why no value of it can be checked: what a
    /// scenario's `deployment` gives ([`crate::mesh::deploy_config::declared_values`]).
    pub deployment: Vec<(String, Result<crate::forge::value_type::ValueType, String>)>,
    /// The scope the values of [`Self::deployment`] are read in: the statechart's.
    pub deployment_scope: crate::forge::value_type::TypeScope,
    /// The values the machine reads when it is opened (`<data sce:from="open">`,
    /// docs/adr/0206, D1), in declaration order, each by its id with the least and
    /// the most its range admits: what a scenario's `open` gives ([`open_facts`]).
    pub open: Vec<OpenFact>,
}

/// One value a machine reads when it is opened, as a scenario's `open` is held to
/// it ([`MachineFacts::open`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenFact {
    /// The `<data id>`.
    pub id: String,
    /// The least value its range admits.
    pub least: u64,
    /// The most value its range admits, its type's own where the range states none.
    pub most: u64,
}

/// Each value `model` declares it reads when it is opened (docs/adr/0206, D1), with
/// its range: the one `sce:range-min` and `sce:range-max` state, each end left out
/// at its type's own. A value whose type is none the judge admits is held to the
/// widest one, a `uint32`, and refused where the document is judged.
pub fn open_facts(model: &crate::model::SCXMLModel) -> Vec<OpenFact> {
    use crate::forge::model::{AlgorithmValueType, SceType};
    model
        .variables
        .iter()
        .filter(|variable| variable.from_open)
        .map(|variable| {
            let most_of_type = match variable
                .value_type
                .as_ref()
                .and_then(AlgorithmValueType::scalar)
            {
                Some(SceType::Uint8) => u64::from(u8::MAX),
                Some(SceType::Uint16) => u64::from(u16::MAX),
                _ => u64::from(u32::MAX),
            };
            let (least, most) = match variable.open_range {
                Some(range) => (
                    u64::try_from(range.min).unwrap_or(0),
                    u64::try_from(range.max).unwrap_or(most_of_type),
                ),
                None => (0, most_of_type),
            };
            OpenFact {
                id: variable.id.clone(),
                least,
                most,
            }
        })
        .collect()
}

impl MachineFacts {
    /// The facts of `model`, a statechart read from a document whose stem is
    /// `name`; [`UnreadFacts`] for a variable or a payload whose type names an
    /// alias its scope does not hold.
    pub fn of(model: &crate::model::SCXMLModel, name: &str) -> Result<Self, UnreadFacts> {
        let unread_at = |place: String, unread: UnreadType| UnreadFacts {
            machine: name.to_string(),
            place,
            unread,
        };
        // The records of entries a variable names; one that holds a composition
        // is read from the statechart's scope ([`Holds::of_variable`]).
        let records = model.entry_records();
        let scope = crate::forge::value_path::statechart_scope(model);
        let variables: BTreeMap<String, Holds> = model
            .variables
            .iter()
            .chain(model.states.values().flat_map(|s| s.datamodel.iter()))
            .map(|v| -> Result<(String, Holds), UnreadFacts> {
                let holds = Holds::of_variable(v.value_type.as_ref(), &records, &scope)
                    .map_err(|unread| unread_at(format!("the variable `{}`", v.id), unread))?;
                Ok((v.id.clone(), holds))
            })
            .collect::<Result<_, _>>()?;
        // The payload of each event whose schema is a record of entries, and of
        // each whose schema holds a composition (docs/adr/0086, docs/adr/0092),
        // read by its type at every depth, a union by its tag.
        let mut payloads: BTreeMap<String, Holds> = model
            .entry_event_schemas()
            .iter()
            .map(|(event, schema)| (event.clone(), Holds::of_schema(schema)))
            .collect();
        for (alias, schema) in &model.imported_records {
            if payloads.contains_key(&schema.event_name) {
                continue;
            }
            if let Some(record) = scope.records.get(alias) {
                let holds = Holds::of_fields(&record.fields, &record.scope).map_err(|unread| {
                    unread_at(format!("the payload of `{}`", schema.event_name), unread)
                })?;
                payloads.insert(schema.event_name.clone(), holds);
            }
        }
        let donedata = done_data(model, &variables);
        Ok(Self {
            name: name.to_string(),
            states: model.states.keys().cloned().collect(),
            variables,
            inputs: crate::forge::turn_sample::inputs(model)
                .map(|input| input.id.clone())
                .collect(),
            names: model
                .events
                .iter()
                .filter(|event| !event.is_empty())
                .cloned()
                .collect(),
            events: model
                .states
                .values()
                .flat_map(|s| s.transitions.iter())
                .map(|t| t.event.clone())
                .filter(|event| !event.trim().is_empty())
                .collect(),
            payloads,
            donedata,
            host_arguments: crate::forge::native_action::argument_types(model)
                .into_iter()
                .map(|(action, types)| {
                    let held = types
                        .iter()
                        .map(String::as_str)
                        .map(Holds::of_argument)
                        .collect();
                    (action, held)
                })
                .collect(),
            deployment: crate::mesh::deploy_config::declared_values(model),
            deployment_scope: scope,
            open: open_facts(model),
        })
    }

    /// Whether an event of this name is one the machine takes, as a generated
    /// engine delivers it: a name the document writes, or the longest token prefix
    /// of it that it writes, or one a transition's descriptor matches, its
    /// wildcard included. Anything else is dropped.
    fn matches(&self, event: &str) -> bool {
        let mut candidate = event;
        loop {
            if self.names.contains(candidate) {
                return true;
            }
            match candidate.rfind('.') {
                Some(at) => candidate = &candidate[..at],
                None => break,
            }
        }
        self.events
            .iter()
            .any(|attribute| crate::event_descriptor::attribute_matches(attribute, event))
    }
}

/// Every name `scenario` uses that `machine` does not have: a `machine` that names
/// another document, an event sent to the machine itself that no transition of it
/// matches (unless the step expects it `dropped`, or one it matches that the step
/// expects dropped), a state or a variable the document does not declare, a
/// `null` where the document declares no optional value, a value written in a
/// spelling its type does not have (`stated_values`), a `deployment` that is
/// not the values the machine's deployment supplies (`deployment_problems`), and
/// an `open` that is not the values the machine is opened with
/// (`open_problems`).
/// The shape of the scenario is [`problems`]'s, and a member of the wrong kind is
/// passed over here.
pub fn machine_problems(scenario: &Value, machine: &MachineFacts) -> Vec<Problem> {
    let mut found = Found(Vec::new());
    if let Some(name) = scenario.get("machine").and_then(Value::as_str) {
        let last = name.rsplit('/').next().unwrap_or(name);
        if last != machine.name {
            found.push(
                "/machine",
                "machine-mismatch",
                format!(
                    "the scenario drives `{name}`, and the machine it is checked against is \
                     `{}`",
                    machine.name
                ),
            );
        }
    }
    let steps = scenario
        .get("steps")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    deployment_problems(&mut found, scenario, machine);
    open_problems(&mut found, scenario, machine);
    unknown_inputs(&mut found, scenario, "", machine);
    for (n, step) in steps.iter().enumerate() {
        let path = format!("/steps/{n}");
        unknown_inputs(&mut found, step, &path, machine);
        if let Some(event) = step.get("event").and_then(Value::as_str) {
            // An event a step hands a child is the child's, not the machine's.
            if step.get("invoke").is_none() {
                let dropped = step.get("dropped").and_then(Value::as_bool) == Some(true);
                match (machine.matches(event), dropped) {
                    (false, false) => found.push(
                        &format!("{path}/event"),
                        "event-unmatched",
                        format!(
                            "no transition of `{}` matches `{event}`, so the machine drops it \
                             and the step judges nothing it did: name an event the machine \
                             takes, or say the step expects it dropped (`\"dropped\": true`)",
                            machine.name
                        ),
                    ),
                    (true, true) => found.push(
                        &format!("{path}/dropped"),
                        "dropped-event-matches",
                        format!(
                            "a transition of `{}` matches `{event}`, so it is not dropped",
                            machine.name
                        ),
                    ),
                    _ => {}
                }
            }
        }
        stated_values(&mut found, step, &path, machine);
        let Some(expect) = step.get("expect").and_then(Value::as_object) else {
            continue;
        };
        let mut state = |at: String, id: &str| {
            if !machine.states.contains(id) {
                found.push(
                    &at,
                    "unknown-state",
                    format!("`{}` declares no state `{id}`", machine.name),
                );
            }
        };
        if let Some(id) = expect.get("state").and_then(Value::as_str) {
            state(format!("{path}/expect/state"), id);
        }
        if let Some(ids) = expect.get("configuration").and_then(Value::as_array) {
            for (i, id) in ids.iter().enumerate() {
                if let Some(id) = id.as_str() {
                    state(format!("{path}/expect/configuration/{i}"), id);
                }
            }
        }
        if let Some(variables) = expect.get("variables").and_then(Value::as_object) {
            for name in variables.keys() {
                if !machine.variables.contains_key(name) {
                    found.push(
                        &format!("{path}/expect/variables/{}", pointer_token(name)),
                        "unknown-variable",
                        format!("`{}` declares no variable `{name}`", machine.name),
                    );
                }
            }
        }
    }
    found.0
}

/// Each input the `inputs` of `holder`, a scenario or a step at `path`, names that
/// `machine` does not declare (docs/adr/0172, D1): a value its host would hold for
/// nothing the machine reads.
fn unknown_inputs(found: &mut Found, holder: &Value, path: &str, machine: &MachineFacts) {
    let Some(inputs) = holder.get("inputs").and_then(Value::as_object) else {
        return;
    };
    for name in inputs.keys() {
        if !machine.inputs.contains(name) {
            found.push(
                &format!("{path}/inputs/{}", pointer_token(name)),
                "unknown-input",
                format!(
                    "`{}` declares no input `{name}` (<data sce:direction=\"in\">), so its host \
                     holds no value of one",
                    machine.name
                ),
            );
        }
    }
}

/// What `scenario`'s `deployment` gives `machine` held to the values its
/// document declares its deployment supplies (docs/adr/0109, D12): a scenario of a
/// machine that declares some gives each of them (`no-deployment`,
/// `missing-deployment-value`), as a value of its type by the type's payload
/// schema, as the build holds a deployment's `config:` to it
/// (`deployment-value-type`), and no other (`unknown-deployment-value`); a scenario
/// of one that declares none gives none (`deployment-not-read`). A `deployment`
/// that is no object is [`problems`]'s.
fn deployment_problems(found: &mut Found, scenario: &Value, machine: &MachineFacts) {
    let given = scenario.get("deployment");
    let declared: Vec<&str> = machine
        .deployment
        .iter()
        .map(|(id, _)| id.as_str())
        .collect();
    if declared.is_empty() {
        if given.is_some() {
            found.push(
                "/deployment",
                "deployment-not-read",
                format!(
                    "`{}` declares no value its deployment supplies \
                     (<data sce:from=\"deployment\">), so no driver builds it from a \
                     `deployment`",
                    machine.name
                ),
            );
        }
        return;
    }
    let Some(given) = given else {
        found.push(
            "",
            "no-deployment",
            format!(
                "`{}` is built from the values its deployment supplies ({}), and the \
                 scenario gives no `deployment` to build it from",
                machine.name,
                declared.join(", ")
            ),
        );
        return;
    };
    let Some(given) = given.as_object() else {
        return;
    };
    for key in given.keys().filter(|key| !declared.contains(&key.as_str())) {
        found.push(
            &format!("/deployment/{}", pointer_token(key)),
            "unknown-deployment-value",
            format!(
                "`{}` declares no value `{key}` its deployment supplies (the values are: {})",
                machine.name,
                declared.join(", ")
            ),
        );
    }
    for (id, ty) in &machine.deployment {
        let at = format!("/deployment/{}", pointer_token(id));
        let Some(value) = given.get(id) else {
            found.push(
                "/deployment",
                "missing-deployment-value",
                format!(
                    "`{}` is built from the value `{id}` its deployment supplies, and the \
                     `deployment` gives none",
                    machine.name
                ),
            );
            continue;
        };
        let checked = match ty {
            Ok(ty) => crate::mesh::deploy_config::check_json_value(
                value,
                ty,
                &machine.deployment_scope,
                &at,
            ),
            Err(reason) => Err(crate::mesh::deploy_config::Fault {
                pointer: at.clone(),
                reason: reason.clone(),
            }),
        };
        if let Err(fault) = checked {
            found.push(
                &fault.pointer,
                "deployment-value-type",
                format!(
                    "the value `{id}` the deployment supplies, at `{}`, {}",
                    fault.pointer, fault.reason
                ),
            );
        }
    }
}

/// What `scenario`'s `open` gives `machine` held to the values its document
/// declares it reads when it is opened (docs/adr/0206, D1 and D3): a scenario of a
/// machine that declares some gives each of them (`no-open`, `missing-open-value`),
/// as an integer within the range its declaration admits (`open-value-range`), as
/// the machine's open holds it, and no other (`unknown-open-value`); a scenario of
/// one that declares none gives none (`open-not-read`). An `open` that is no object
/// is [`problems`]'s.
fn open_problems(found: &mut Found, scenario: &Value, machine: &MachineFacts) {
    let given = scenario.get("open");
    let declared: Vec<&str> = machine.open.iter().map(|fact| fact.id.as_str()).collect();
    if declared.is_empty() {
        if given.is_some() {
            found.push(
                "/open",
                "open-not-read",
                format!(
                    "`{}` declares no value it reads when it is opened \
                     (<data sce:from=\"open\">), so no driver opens it with an `open`",
                    machine.name
                ),
            );
        }
        return;
    }
    let Some(given) = given else {
        found.push(
            "",
            "no-open",
            format!(
                "`{}` is opened with the values it declares ({}), and the scenario gives no \
                 `open` to open it with",
                machine.name,
                declared.join(", ")
            ),
        );
        return;
    };
    let Some(given) = given.as_object() else {
        return;
    };
    for key in given.keys().filter(|key| !declared.contains(&key.as_str())) {
        found.push(
            &format!("/open/{}", pointer_token(key)),
            "unknown-open-value",
            format!(
                "`{}` declares no value `{key}` it is opened with (the values are: {})",
                machine.name,
                declared.join(", ")
            ),
        );
    }
    for fact in &machine.open {
        let Some(value) = given.get(&fact.id) else {
            found.push(
                "/open",
                "missing-open-value",
                format!(
                    "`{}` is opened with the value `{}`, and the `open` gives none",
                    machine.name, fact.id
                ),
            );
            continue;
        };
        if !value
            .as_u64()
            .is_some_and(|given| (fact.least..=fact.most).contains(&given))
        {
            found.push(
                &format!("/open/{}", pointer_token(&fact.id)),
                "open-value-range",
                format!(
                    "the value `{}` the machine is opened with is an integer from {} to {}, \
                     and the `open` gives {value}",
                    fact.id, fact.least, fact.most
                ),
            );
        }
    }
}

/// Every value a step states that is not one of what `machine` declares at its
/// place: a `null` where the machine declares no optional value
/// (docs/adr/0055, section 4), which is an absent value, and a place holds one
/// only when its type is `optional<T>`; and a byte string written as a text, or
/// `{"hex": ...}` where the machine declares no byte string (one spelling a type,
/// [`hex_bytes`]). The places a scenario states a value of
/// the machine's at are each held to what the machine declares there — the
/// event's `data` to the schema the machine imports for the event, a variable to
/// its `sce:type` (a record's field and a list's record's field to the schema of
/// the record), the `donedata` to what a top-level `<final>` carries, and the
/// `data` of a send to the schema of the event sent, and an argument of a call of
/// the machine's own host to what its action declares at that place
/// ([`MachineFacts::host_arguments`]). Anywhere else a step states a value — what a
/// child asked of its host, the data of an event handed to a child, whose schema is
/// not this machine's to read — nothing is optional. A variable the machine does
/// not declare is `unknown-variable` already, and is not judged twice. A place
/// whose declaration is not this machine's to read is not judged on its spelling.
fn stated_values(found: &mut Found, step: &Value, path: &str, machine: &MachineFacts) {
    let unread = |event: &str| {
        format!(
            "the payload of `{event}` (an event `{}` imports no schema for)",
            machine.name
        )
    };
    if let (Some(data), Some(event)) = (step.get("data"), step.get("event").and_then(Value::as_str))
    {
        let at = format!("{path}/data");
        match (step.get("invoke"), machine.payloads.get(event)) {
            (Some(_), _) => hold_values(
                found,
                data,
                &[],
                &at,
                &format!(
                    "the payload of `{event}` for a child (whose schema `{}` does not read)",
                    machine.name
                ),
                machine,
            ),
            (None, Some(payload)) => hold_values(
                found,
                data,
                &[payload],
                &at,
                &format!("the payload of `{event}`"),
                machine,
            ),
            (None, None) => hold_values(found, data, &[], &at, &unread(event), machine),
        }
    }
    let Some(expect) = step.get("expect").and_then(Value::as_object) else {
        return;
    };
    if let Some(variables) = expect.get("variables").and_then(Value::as_object) {
        for (name, value) in variables {
            if let Some(holds) = machine.variables.get(name) {
                hold_values(
                    found,
                    value,
                    &[holds],
                    &format!("{path}/expect/variables/{}", pointer_token(name)),
                    &format!("the variable `{name}`"),
                    machine,
                );
            }
        }
    }
    if let Some(donedata) = expect.get("donedata") {
        let finals: Vec<&Holds> = machine.donedata.iter().collect();
        hold_values(
            found,
            donedata,
            &finals,
            &format!("{path}/expect/donedata"),
            "the data of the `<donedata>`",
            machine,
        );
    }
    if let Some(sends) = expect.get("sent").and_then(Value::as_array) {
        for (n, send) in sends.iter().enumerate() {
            let (Some(data), Some(event)) =
                (send.get("data"), send.get("event").and_then(Value::as_str))
            else {
                continue;
            };
            let at = format!("{path}/expect/sent/{n}/data");
            match machine.payloads.get(event) {
                Some(payload) => hold_values(
                    found,
                    data,
                    &[payload],
                    &at,
                    &format!("the data of the `{event}` it sent"),
                    machine,
                ),
                None => hold_values(found, data, &[], &at, &unread(event), machine),
            }
        }
    }
    if let Some(calls) = expect.get("host_calls") {
        host_call_nulls(found, calls, &format!("{path}/expect/host_calls"), machine);
    }
    if let Some(value) = expect.get("child_hosts") {
        hold_values(
            found,
            value,
            &[],
            &format!("{path}/expect/child_hosts"),
            "what a child asked of its host",
            machine,
        );
    }
}

/// A problem for each `null` among the arguments of the calls `calls` states, at
/// `at`, that the host operation does not declare an optional argument for
/// (docs/adr/0055, step 10): an argument that may be absent is written `null` when
/// it is, and every other argument is a value. A call whose action the machine does
/// not declare holds nothing, so a `null` in it is admitted by none; the shape of a
/// call is [`host_call_problems`]'s.
fn host_call_nulls(found: &mut Found, calls: &Value, at: &str, machine: &MachineFacts) {
    let Some(calls) = calls.as_array() else {
        return;
    };
    for (n, call) in calls.iter().enumerate() {
        let Some(args) = call.get("args").and_then(Value::as_array) else {
            continue;
        };
        let declared = call
            .get("action")
            .and_then(Value::as_str)
            .and_then(|action| machine.host_arguments.get(action));
        for (i, arg) in args.iter().enumerate() {
            let held: Vec<&Holds> = declared.and_then(|held| held.get(i)).into_iter().collect();
            hold_values(
                found,
                arg,
                &held,
                &format!("{at}/{n}/args/{i}"),
                "an argument of a call of its host",
                machine,
            );
        }
    }
}

/// A problem for each `null` under `value`, at `at`, that none of `holds` admits,
/// and for each value under it written in a spelling its type does not have
/// ([`misspelt_bytes`]): `place` names what `value` is in words, and the pointer
/// below it, when the value is nested, says where in it.
fn hold_values(
    found: &mut Found,
    value: &Value,
    holds: &[&Holds],
    at: &str,
    place: &str,
    machine: &MachineFacts,
) {
    let mut unheld = Vec::new();
    unheld_nulls(value, holds, String::new(), &mut unheld);
    for below in unheld {
        let within = if below.is_empty() {
            String::new()
        } else {
            format!(" at `{below}`")
        };
        found.push(
            &format!("{at}{below}"),
            "null-not-optional",
            format!(
                "`null` is an absent value, which stands only where a type is `optional<T>`, \
                 and `{}` declares no such type for {place}{within}",
                machine.name
            ),
        );
    }
    let mut misspelt = Vec::new();
    misspelt_bytes(value, holds, String::new(), &mut misspelt);
    for (below, code) in misspelt {
        let within = if below.is_empty() {
            String::new()
        } else {
            format!(" at `{below}`")
        };
        let detail = if code == "bytes-not-hex" {
            format!(
                "`{}` declares a byte string for {place}{within}, which is written \
                 `{{\"hex\": \"<digits>\"}}`, two hexadecimal digits a byte, and not as a text",
                machine.name
            )
        } else {
            format!(
                "`{{\"hex\": ...}}` is a byte string, and `{}` declares none for \
                 {place}{within}",
                machine.name
            )
        };
        found.push(&format!("{at}{below}"), code, detail);
    }
}

/// The pointer below `value` (from `below`) of each value in it written in a
/// spelling its type does not have, with the code that says which: a text where
/// every one of `holds` declares a byte string (`bytes-not-hex`), and a byte
/// string (`{"hex": ...}`) where `holds` declares a place and none of them a byte
/// string (`hex-not-bytes`), in document order. A place `holds` declares nothing
/// of is not judged: what stands there is no value of the machine's to spell.
fn misspelt_bytes(
    value: &Value,
    holds: &[&Holds],
    below: String,
    out: &mut Vec<(String, &'static str)>,
) {
    if holds.is_empty() {
        return;
    }
    let bytes = |held: &&Holds| matches!(held.present(), Holds::Bytes);
    if is_written_as_bytes(value) {
        if !holds.iter().any(bytes) {
            out.push((below, "hex-not-bytes"));
        }
        return;
    }
    match value {
        Value::String(_) => {
            if holds.iter().all(bytes) {
                out.push((below, "bytes-not-hex"));
            }
        }
        Value::Object(fields) => {
            for (name, field) in fields {
                if holds.iter().any(|h| h.steps_over(name, fields)) {
                    continue;
                }
                let inner: Vec<&Holds> = holds
                    .iter()
                    .filter_map(|h| h.member(name, fields))
                    .collect();
                misspelt_bytes(
                    field,
                    &inner,
                    format!("{below}/{}", pointer_token(name)),
                    out,
                );
            }
        }
        Value::Array(elements) => {
            let inner: Vec<&Holds> = holds.iter().filter_map(|h| h.element()).collect();
            for (n, element) in elements.iter().enumerate() {
                misspelt_bytes(element, &inner, format!("{below}/{n}"), out);
            }
        }
        _ => {}
    }
}

/// The pointer below `value` (from `below`) of each `null` in it that none of
/// `holds` admits, in document order. A field or an element `holds` does not
/// declare holds nothing, so a `null` there is admitted by none.
fn unheld_nulls(value: &Value, holds: &[&Holds], below: String, out: &mut Vec<String>) {
    match value {
        Value::Null => {
            if !holds.iter().any(|h| h.admits_null()) {
                out.push(below);
            }
        }
        Value::Object(fields) => {
            for (name, field) in fields {
                if holds.iter().any(|h| h.steps_over(name, fields)) {
                    continue;
                }
                let inner: Vec<&Holds> = holds
                    .iter()
                    .filter_map(|h| h.member(name, fields))
                    .collect();
                unheld_nulls(
                    field,
                    &inner,
                    format!("{below}/{}", pointer_token(name)),
                    out,
                );
            }
        }
        Value::Array(elements) => {
            let inner: Vec<&Holds> = holds.iter().filter_map(|h| h.element()).collect();
            for (n, element) in elements.iter().enumerate() {
                unheld_nulls(element, &inner, format!("{below}/{n}"), out);
            }
        }
        _ => {}
    }
}

/// What the `<donedata>` of each top-level `<final>` of `model` carries, a final to
/// an entry: the pairs of its `<param>`s, or the one value its `<content expr>`
/// names. A param or a content that names a variable carries what the variable
/// holds (`variables`); any other expression is typed as the statechart's judge
/// types it, and carries `null` when it is of an optional type
/// (`due`, `item.due`, `flag ? due : null`) and not when it is of another
/// (`due ?? 0`), and a byte string and a JSON object of no schema are each held as
/// one (`item.frame`, `item.extra`). A content written as text carries that text,
/// which no type declares optional.
fn done_data(model: &crate::model::SCXMLModel, variables: &BTreeMap<String, Holds>) -> Vec<Holds> {
    use crate::forge::type_ctx::{StaticEnum, StaticEnumSpelling, StaticScope};
    let scope = StaticScope::of(model);
    let enums = StaticEnum::from_imports(&model.imported_enums, |alias, _| {
        StaticEnumSpelling::unlowered(alias)
    });
    // A `<final>` is entered where no event's payload is in scope.
    let paths = scope
        .as_ref()
        .map(|scope| scope.paths(None))
        .unwrap_or_default();
    let ctx = scope.as_ref().map(|scope| scope.ctx(&paths, &enums));
    let carried = |written: &str| -> Holds {
        let written = written.trim();
        if let Some(holds) = variables.get(written) {
            return holds.clone();
        }
        ctx.as_ref()
            .and_then(|ctx| crate::forge::expr::infer_expr_type(written, ctx).ok())
            .map_or(Holds::Present, Holds::of_expression)
    };
    model
        .states
        .values()
        .filter(|state| state.is_final && state.parent.is_none())
        .filter_map(|state| state.donedata.as_ref())
        .map(|done| match &done.content {
            crate::model::DoneDataContent::Expression(expr) => carried(expr),
            _ => Holds::Record(
                done.params
                    .iter()
                    .map(|param| {
                        let pair = crate::forge::static_datamodel::WireParam::of_done_param(param);
                        (param.name.clone(), carried(pair.written))
                    })
                    .collect(),
            ),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The codes `scenario` is found to have, in order.
    fn codes(scenario: &Value) -> Vec<&'static str> {
        problems(scenario).into_iter().map(|p| p.code).collect()
    }

    /// The rules are held by what they refuse: each case is a scenario that
    /// breaks one, and a check that accepted everything would fail every one.
    #[test]
    fn each_rule_of_the_vocabulary_refuses_what_it_is_for() {
        let step = |extra: Value| {
            let mut base = json!({"expect": {"state": "idle"}});
            base.as_object_mut()
                .expect("an object")
                .extend(extra.as_object().expect("an object").clone());
            json!({"machine": "m", "steps": [base]})
        };
        let cases = [
            (
                json!({"machine": "m", "steps": [{"expect": {}}], "extra": 1}),
                "the scenario carries `extra`",
            ),
            (
                json!({"machine": "m", "steps": []}),
                "no steps judges nothing",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"hostcalls": []}}]}),
                "`expect` carries `hostcalls`",
            ),
            (step(json!({"advance": 5})), "the step carries `advance`"),
            (
                step(json!({"restore": false})),
                "`restore` is `true`, or left out",
            ),
            (step(json!({"event": "go", "advance_ms": 5})), "not both"),
            (step(json!({"event": "go", "advance_us": 5})), "not both"),
            (
                step(json!({"advance_ms": 1, "advance_us": 1000})),
                "states its wait once",
            ),
            (
                step(json!({"dropped": true})),
                "`dropped` belongs to a step that sends an event",
            ),
            (
                json!({"machine": "m", "steps": [{"event": "go"}]}),
                "states what it expects",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"ended": true, "state": "s"}}]}),
                "a machine that ended has no `state`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"donedata": {}}}]}),
                "`donedata` belongs to a step that expects `ended`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"host_calls": [{"action": "a"}]}}]}),
                "carries its `args`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"host_calls": [{"action": "a", "args": [], "x": 1}]}}]}),
                "a host call carries `x`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"child_hosts": {}}}]}),
                "`child_hosts` is an array",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"child_hosts": [{"start": 1, "host_calls": []}]}}]}),
                "names the `invoke`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"child_hosts": [{"invoke": "w", "host_calls": []}]}}]}),
                "counts the `start`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"child_hosts": [{"invoke": "w", "start": 0, "host_calls": []}]}}]}),
                "counts the `start`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"child_hosts": [{"invoke": "w", "start": 1}]}}]}),
                "states the `host_calls`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"child_hosts": [{"invoke": "w", "start": 1, "candidate": "", "host_calls": []}]}}]}),
                "the stem of the document",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"child_hosts": [{"invoke": "w", "start": 1, "host_calls": [{"action": "a"}]}]}}]}),
                "carries its `args`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"child_hosts": [{"invoke": "w", "start": 1, "host_calls": [], "hosts": []}]}}]}),
                "a child host carries `hosts`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"child_hosts": [
                    {"invoke": "w", "start": 1, "host_calls": []},
                    {"invoke": "w", "start": 1, "host_calls": []}
                ]}}]}),
                "twice",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"sent": {}}}]}),
                "`sent` is an array",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"sent": [{"event": "e"}]}}]}),
                "a send names its `target`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"sent": [{"target": "#peer"}]}}]}),
                "a send names its `event`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"sent": [{"target": "peer", "event": "e"}]}}]}),
                "a peer as the document writes it",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"sent": [{"target": "#_internal", "event": "e"}]}}]}),
                "a peer as the document writes it",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"sent": [{"target": "#peer", "event": "e", "delay": 5}]}}]}),
                "a send carries `delay`",
            ),
            (
                step(json!({"invoke": "list"})),
                "`invoke` belongs to a step that sends an event",
            ),
            (
                step(json!({"event": "e", "invoke": "peer//inner"})),
                "none of them empty",
            ),
            (
                step(json!({"event": "e", "invoke": "list", "dropped": true})),
                "`dropped` belongs to an event the machine itself is sent",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"sent": [{"target": "#peer", "event": "e", "invoke": "list"}]}}]}),
                "both its `invoke` and its `start`",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"sent": [{"target": "#peer", "event": "e", "invoke": "list", "start": 0}]}}]}),
                "counts the starts of its invoke from 1",
            ),
            (
                step(json!({"advance_ms": "5"})),
                "a whole number of milliseconds",
            ),
            (
                step(json!({"advance_us": 0.5})),
                "a whole number of microseconds",
            ),
            (
                json!({"machine": "m", "steps": [{"expect": {"configuration": "idle"}}]}),
                "an array of state ids",
            ),
            (
                json!({"steps": [{"expect": {}}]}),
                "`machine` names the fixture",
            ),
            (
                json!({"machine": "m", "router": "none", "steps": [{"expect": {}}]}),
                "`router` is `true` or `false`",
            ),
            (
                json!({"machine": "m", "router": false, "steps": [{"expect": {"sent": []}}]}),
                "records no send",
            ),
            (
                json!({"machine": "m", "router": false, "steps": [{"event": "e", "invoke": "list", "expect": {}}]}),
                "gives no child one",
            ),
            (
                json!({"machine": "m", "deployment": [], "steps": [{"expect": {}}]}),
                "`deployment` is an object",
            ),
            (
                json!({"machine": "static_host_kv", "deployment": {},
                       "steps": [{"host": {}, "expect": {"host_invokes": []}}]}),
                "the scenario carries `deployment`",
            ),
            (
                step(json!({"event": "go", "data": {"frame": {"hex": "abc"}}})),
                "two a byte",
            ),
        ];
        for (scenario, reason) in cases {
            match check(&scenario) {
                Ok(()) => {
                    panic!("accepted a scenario that should be refused for `{reason}`: {scenario}")
                }
                Err(why) => assert!(
                    why.contains(reason),
                    "refused for `{why}`, not for `{reason}`: {scenario}"
                ),
            }
        }
    }

    /// A scenario of the standard host features is held to the members its own
    /// drivers read: the host's directives and what the host was asked and holds,
    /// a step that restores the machine (docs/adr/0150, D6), and a step that moves
    /// time and sends an event, which those drivers order.
    #[test]
    fn a_host_features_scenario_keeps_to_its_own_members() {
        let fits = json!({
            "machine": "static_host_kv",
            "steps": [
                {"host": {"quota": 2}, "advance_ms": 5, "event": "put", "data": {"k": "a"},
                 "expect": {"state": "idle", "host_invokes": [], "host_state": {"store": {}}}},
                {"advance_us": 5000, "event": "put", "data": {"k": "b"},
                 "expect": {"state": "idle"}},
                {"host": {"quota": 3}, "restore": true,
                 "expect": {"state": "idle", "host_invokes": []}}
            ]
        });
        assert_eq!(Dialect::of(&fits), Dialect::HostFeatures);
        assert_eq!(problems(&fits), Vec::new());
        let restore_false = json!({
            "machine": "static_host_kv",
            "steps": [{"host": {}, "restore": false, "expect": {"host_invokes": []}}]
        });
        assert!(check(&restore_false)
            .unwrap_err()
            .contains("`true`, or left out"));
        let unknown_directive = json!({
            "machine": "static_host_kv",
            "steps": [{"host": {"weather": "rain"}, "expect": {"host_invokes": []}}]
        });
        assert!(check(&unknown_directive)
            .unwrap_err()
            .contains("`host` carries `weather`"));
        let machine_member = json!({
            "machine": "static_host_kv",
            "steps": [{"host": {}, "expect": {"sent": []}}]
        });
        assert!(check(&machine_member)
            .unwrap_err()
            .contains("`expect` carries `sent`"));
    }

    /// A step states its wait in milliseconds or in microseconds, and once
    /// (docs/adr/0134): either member alone moves time, and both together are two
    /// spellings of one wait, refused at the step whatever the two numbers are.
    #[test]
    fn a_step_states_its_wait_once_in_either_unit() {
        let fits = json!({"machine": "m", "steps": [
            {"advance_ms": 5, "expect": {}},
            {"advance_us": 5, "expect": {}}
        ]});
        assert_eq!(problems(&fits), Vec::new());
        let twice = json!({"machine": "m", "steps": [
            {"advance_ms": 5, "advance_us": 5000, "expect": {}}
        ]});
        assert_eq!(codes(&twice), vec!["time-in-two-units"]);
        assert_eq!(problems(&twice)[0].path, "/steps/0");
    }

    /// A scenario run with no router (docs/adr/0046) is refused only what it could
    /// not judge, at the place it states it; one that keeps the router may state
    /// both, and a step that restores (docs/adr/0045) says so with `true`.
    #[test]
    fn a_scenario_with_no_router_states_no_send_and_reaches_no_child() {
        let offline = json!({
            "machine": "m",
            "router": false,
            "steps": [
                {"expect": {"state": "idle"}},
                {"restore": true, "event": "go", "expect": {"state": "idle"}}
            ]
        });
        assert_eq!(problems(&offline), Vec::new());
        let routed = json!({
            "machine": "m",
            "router": true,
            "steps": [{"event": "e", "invoke": "list", "expect": {"sent": []}}]
        });
        assert_eq!(problems(&routed), Vec::new());
        let unrouted = json!({
            "machine": "m",
            "router": false,
            "steps": [{"event": "e", "invoke": "list", "expect": {"sent": []}}]
        });
        let found: Vec<(&str, String)> = problems(&unrouted)
            .into_iter()
            .map(|p| (p.code, p.path))
            .collect();
        assert_eq!(
            found,
            vec![
                ("no-router", "/steps/0/invoke".to_string()),
                ("no-router", "/steps/0/expect/sent".to_string()),
            ]
        );
        // The drivers of the standard host features choose no router.
        let host = json!({
            "machine": "static_host_kv",
            "router": false,
            "steps": [{"host": {}, "expect": {"host_invokes": []}}]
        });
        assert_eq!(Dialect::of(&host), Dialect::HostFeatures);
        assert!(check(&host)
            .unwrap_err()
            .contains("the scenario carries `router`"));
    }

    #[test]
    fn every_problem_is_reported_not_only_the_first() {
        let scenario = json!({
            "machine": "m",
            "steps": [
                {"event": "go", "advance_ms": 5, "expect": {"hostcalls": []}},
                {"expect": {"sent": [{"target": "peer"}]}}
            ]
        });
        assert_eq!(
            codes(&scenario),
            vec![
                "event-and-time",
                "unknown-member",
                "send-target",
                "missing-member"
            ]
        );
        let paths: Vec<String> = problems(&scenario).into_iter().map(|p| p.path).collect();
        assert_eq!(
            paths,
            vec![
                "/steps/0",
                "/steps/0/expect/hostcalls",
                "/steps/1/expect/sent/0/target",
                "/steps/1/expect/sent/0"
            ]
        );
    }

    #[test]
    fn every_problem_code_is_made_by_an_input() {
        // Each code is raised by at least one case above or below: a code no input
        // makes is a rule nobody could break, or one this list lost track of.
        let machine = MachineFacts {
            name: "m".to_string(),
            states: ["idle".to_string()].into(),
            variables: [
                ("count".to_string(), Holds::Present),
                ("frame".to_string(), Holds::Bytes),
            ]
            .into(),
            names: ["go".to_string()].into(),
            events: vec!["go".to_string()],
            ..MachineFacts::default()
        };
        let uint32 = crate::forge::value_type::WrittenType::read("uint32")
            .unwrap()
            .bounded()
            .unwrap();
        let deployed = MachineFacts {
            deployment: vec![("limit".to_string(), Ok(uint32))],
            ..machine.clone()
        };
        let opened = MachineFacts {
            open: vec![OpenFact {
                id: "room".to_string(),
                least: 4,
                most: 64,
            }],
            ..machine.clone()
        };
        let inputs = [
            json!(1),
            json!({"machine": "m", "steps": [{"expect": {}}], "x": 1}),
            json!({"steps": [{"expect": {}}]}),
            json!({"machine": 3, "steps": [{"expect": {}}]}),
            json!({"machine": "m", "steps": []}),
            json!({"machine": "m", "steps": [{"advance_ms": 1, "advance_us": 1, "expect": {}}]}),
            json!({"machine": "m", "steps": [{"event": "go", "advance_ms": 1, "expect": {}}]}),
            json!({"machine": "m", "steps": [{"data": {}, "expect": {}}]}),
            json!({"machine": "m", "steps": [{"event": "e", "invoke": "c", "dropped": true, "expect": {}}]}),
            json!({"machine": "m", "steps": [{"event": "e", "invoke": "", "expect": {}}]}),
            json!({"machine": "m", "steps": [{"expect": {"ended": true, "state": "idle"}}]}),
            json!({"machine": "m", "steps": [{"expect": {"donedata": 1}}]}),
            json!({"machine": "m", "steps": [{"expect": {"sent": [{"target": "x", "event": "e"}]}}]}),
            json!({"machine": "m", "steps": [{"expect": {"sent": [{"target": "#p", "event": "e", "start": 1}]}}]}),
            json!({"machine": "m", "steps": [{"expect": {"child_hosts": [{"invoke": "w", "start": 0, "host_calls": []}]}}]}),
            json!({"machine": "m", "steps": [{"expect": {"child_hosts": [{"invoke": "w", "start": 1, "candidate": "", "host_calls": []}]}}]}),
            json!({"machine": "m", "steps": [{"expect": {"child_hosts": [
                {"invoke": "w", "start": 1, "host_calls": []},
                {"invoke": "w", "start": 1, "host_calls": []}]}}]}),
            json!({"machine": "m", "router": false, "steps": [{"expect": {"sent": []}}]}),
            json!({"machine": "m", "steps": [{"event": "go", "data": {"hex": "0g"}, "expect": {}}]}),
        ];
        let against_machine = [
            json!({"machine": "other", "steps": [{"expect": {}}]}),
            json!({"machine": "m", "steps": [{"event": "stop", "expect": {}}]}),
            json!({"machine": "m", "steps": [{"event": "go", "dropped": true, "expect": {}}]}),
            json!({"machine": "m", "steps": [{"expect": {"state": "busy"}}]}),
            json!({"machine": "m", "steps": [{"expect": {"variables": {"total": 1}}}]}),
            json!({"machine": "m", "steps": [{"expect": {"variables": {"count": null}}}]}),
            json!({"machine": "m", "inputs": {"heard": 1}, "steps": [{"expect": {}}]}),
            json!({"machine": "m", "steps": [{"expect": {"variables": {"frame": "ab"}}}]}),
            json!({"machine": "m", "steps": [{"expect": {"variables": {"count": {"hex": "01"}}}}]}),
            json!({"machine": "m", "deployment": {}, "steps": [{"expect": {}}]}),
            json!({"machine": "m", "open": {}, "steps": [{"expect": {}}]}),
        ];
        let against_opened = [
            json!({"machine": "m", "steps": [{"expect": {}}]}),
            json!({"machine": "m", "open": {"room": 4, "cells": 2}, "steps": [{"expect": {}}]}),
            json!({"machine": "m", "open": {}, "steps": [{"expect": {}}]}),
            json!({"machine": "m", "open": {"room": 65}, "steps": [{"expect": {}}]}),
        ];
        let against_deployed = [
            json!({"machine": "m", "steps": [{"expect": {}}]}),
            json!({"machine": "m", "deployment": {"limit": 1, "port": 2}, "steps": [{"expect": {}}]}),
            json!({"machine": "m", "deployment": {}, "steps": [{"expect": {}}]}),
            json!({"machine": "m", "deployment": {"limit": "many"}, "steps": [{"expect": {}}]}),
        ];
        let made: BTreeSet<&str> = inputs
            .iter()
            .flat_map(problems)
            .chain(
                against_machine
                    .iter()
                    .flat_map(|s| machine_problems(s, &machine)),
            )
            .chain(
                against_deployed
                    .iter()
                    .flat_map(|s| machine_problems(s, &deployed)),
            )
            .chain(
                against_opened
                    .iter()
                    .flat_map(|s| machine_problems(s, &opened)),
            )
            .map(|p| p.code)
            .collect();
        for code in PROBLEM_CODES {
            assert!(made.contains(code), "no input makes `{code}`");
        }
    }

    /// docs/adr/0172, D4: what the host holds for each input is stated by the input's
    /// name, as the start finds it and as a step changes it, and a value is one an
    /// input's type holds; a name the machine declares no input of is refused at its
    /// place, in the scenario and in a step alike.
    #[test]
    fn the_inputs_a_scenario_gives_are_the_machines_and_of_an_inputs_type() {
        let machine = MachineFacts {
            name: "lease".to_string(),
            states: ["open".to_string()].into(),
            inputs: ["heard_ms".to_string()].into(),
            names: ["probe".to_string()].into(),
            events: vec!["probe".to_string()],
            ..MachineFacts::default()
        };
        let fits = json!({"machine": "lease", "inputs": {"heard_ms": 0}, "steps": [
            {"inputs": {"heard_ms": 40}, "advance_ms": 40, "expect": {"state": "open"}},
            {"inputs": {"heard_ms": 50}, "event": "probe", "expect": {}}
        ]});
        assert_eq!(problems(&fits), Vec::new());
        assert_eq!(machine_problems(&fits, &machine), Vec::new());

        let unknown = json!({"machine": "lease", "inputs": {"heard": 0}, "steps": [
            {"inputs": {"seen_ms": 1}, "expect": {}}
        ]});
        let found: Vec<(String, &str)> = machine_problems(&unknown, &machine)
            .into_iter()
            .map(|p| (p.path, p.code))
            .collect();
        assert_eq!(
            found,
            vec![
                ("/inputs/heard".to_string(), "unknown-input"),
                ("/steps/0/inputs/seen_ms".to_string(), "unknown-input"),
            ]
        );

        for wrong in [
            json!([1]),
            json!({"heard_ms": null}),
            json!({"heard_ms": [1]}),
        ] {
            let scenario = json!({"machine": "lease", "steps": [{"inputs": wrong, "expect": {}}]});
            let codes: Vec<&str> = problems(&scenario).into_iter().map(|p| p.code).collect();
            assert_eq!(codes, vec!["wrong-type"], "{scenario}");
        }
    }

    #[test]
    fn the_names_a_scenario_uses_are_held_to_its_machine() {
        // `report` is a name the machine writes only where it sends it; `tick` and
        // `error.*` are its transitions' descriptors.
        let machine = MachineFacts {
            name: "static_counter".to_string(),
            states: ["counting".to_string(), "done".to_string()].into(),
            variables: [("count".to_string(), Holds::Present)].into(),
            names: ["tick".to_string(), "report".to_string()].into(),
            events: vec!["tick error.*".to_string()],
            ..MachineFacts::default()
        };
        let fits = json!({
            "machine": "static_counter",
            "steps": [
                {"expect": {"state": "counting", "variables": {"count": 0}}},
                {"event": "tick", "expect": {"configuration": ["counting"]}},
                {"event": "error.execution", "expect": {}},
                {"event": "report.now", "expect": {}},
                {"event": "unknown", "dropped": true, "expect": {}}
            ]
        });
        assert_eq!(machine_problems(&fits, &machine), Vec::new());
        // A standard statechart is named by its library name, and read under its
        // last segment.
        let standard = MachineFacts {
            name: "record_list".to_string(),
            ..MachineFacts::default()
        };
        assert_eq!(
            machine_problems(
                &json!({"machine": "sce:std/shared/record_list", "steps": []}),
                &standard
            ),
            Vec::new()
        );
    }

    /// `null` is an absent value (docs/adr/0055, section 4): it stands where the
    /// machine declares `optional<T>` — a variable, a record's field, the field of
    /// a list's record, a field of an event's payload, a pair of a `<donedata>` —
    /// and is refused everywhere else, at its own place.
    #[test]
    fn null_stands_only_where_the_machine_declares_an_optional_value() {
        let record = Holds::Record(
            [
                ("id".to_string(), Holds::Present),
                ("due".to_string(), Holds::optional()),
            ]
            .into(),
        );
        let machine = MachineFacts {
            name: "m".to_string(),
            variables: [
                ("count".to_string(), Holds::Present),
                ("due".to_string(), Holds::optional()),
                ("item".to_string(), record.clone()),
                ("items".to_string(), Holds::List(Box::new(record.clone()))),
            ]
            .into(),
            names: ["set".to_string(), "tick".to_string()].into(),
            events: vec!["set".to_string(), "tick".to_string()],
            payloads: [("set".to_string(), record)].into(),
            donedata: vec![Holds::Record(
                [
                    ("due".to_string(), Holds::optional()),
                    ("total".to_string(), Holds::Present),
                ]
                .into(),
            )],
            ..MachineFacts::default()
        };
        let fits = json!({"machine": "m", "steps": [
            {"event": "set", "data": {"id": 1, "due": null},
             "expect": {"variables": {
                 "due": null,
                 "item": {"id": 1, "due": null},
                 "items": [{"id": 1, "due": 5}, {"id": 2, "due": null}]}}},
            {"event": "tick", "expect": {"ended": true, "donedata": {"due": null, "total": 3}}}
        ]});
        assert_eq!(machine_problems(&fits, &machine), Vec::new());
        let refused = json!({"machine": "m", "steps": [
            {"event": "set", "data": {"id": null, "due": 5},
             "expect": {"variables": {
                 "count": null,
                 "item": {"id": null, "due": 5},
                 "items": [{"id": null, "due": null}]}}},
            {"event": "tick", "data": {"due": null},
             "expect": {"ended": true, "donedata": {"total": null},
                        "host_calls": [{"action": "a", "args": [null]}]}}
        ]});
        let found = machine_problems(&refused, &machine);
        assert!(
            found.iter().all(|p| p.code == "null-not-optional"),
            "{found:?}"
        );
        let mut paths: Vec<&str> = found.iter().map(|p| p.path.as_str()).collect();
        paths.sort_unstable();
        assert_eq!(
            paths,
            vec![
                "/steps/0/data/id",
                "/steps/0/expect/variables/count",
                "/steps/0/expect/variables/item/id",
                "/steps/0/expect/variables/items/0/id",
                "/steps/1/data/due",
                "/steps/1/expect/donedata/total",
                "/steps/1/expect/host_calls/0/args/0",
            ]
        );
        // Each names the place in words: the variable, and where in it.
        let count = found
            .iter()
            .find(|p| p.path == "/steps/0/expect/variables/count")
            .expect("the variable is refused");
        assert!(
            count.detail.contains("the variable `count`") && count.detail.contains("optional<T>"),
            "{}",
            count.detail
        );
        let nested = found
            .iter()
            .find(|p| p.path == "/steps/0/expect/variables/items/0/id")
            .expect("the field is refused");
        assert!(
            nested.detail.contains("the variable `items` at `/0/id`"),
            "{}",
            nested.detail
        );
        // An event the machine imports no schema for has no optional field.
        let unread = found
            .iter()
            .find(|p| p.path == "/steps/1/data/due")
            .expect("the payload is refused");
        assert!(
            unread.detail.contains("imports no schema for"),
            "{}",
            unread.detail
        );
    }

    /// A variable of a record that holds a list of records (docs/adr/0087,
    /// Landing order item 8), which no record of entries describes, is read by
    /// walking its type in the statechart's scope: `null` stands where the
    /// variable is absent and under an item's optional field, and nowhere else.
    #[test]
    fn a_variable_of_a_record_that_holds_a_list_is_read_by_its_type() {
        use crate::forge::model::AlgorithmValueType;
        use crate::forge::value_type::{ScopedRecord, TypeScope, ValueType, WrittenType};
        let ty = |text: &str| -> ValueType { WrittenType::read(text).unwrap().bounded().unwrap() };
        // A record names the records it holds in the scope of its own document.
        let record = |fields: &[(&str, &str)], scope: TypeScope| ScopedRecord {
            identity: String::new(),
            name: String::new(),
            fields: fields
                .iter()
                .map(|(id, written)| (id.to_string(), ty(written)))
                .collect(),
            scope,
            added: Default::default(),
            lineage: Default::default(),
            blobs: Default::default(),
        };
        let mut within_plan = TypeScope::default();
        within_plan.records.insert(
            "Item".into(),
            record(
                &[("title", "string[8]"), ("note", "optional<string[4]>")],
                TypeScope::default(),
            ),
        );
        let mut scope = TypeScope::default();
        scope.records.insert(
            "Plan".into(),
            record(
                &[("title", "string[8]"), ("items", "list<record:Item>[3]")],
                within_plan,
            ),
        );
        let declared: AlgorithmValueType = WrittenType::read("optional<record:Plan>").unwrap();
        let plan = Holds::of_variable(Some(&declared), &BTreeMap::new(), &scope)
            .expect("every alias the plan names is in its scope");
        assert!(plan.admits_null(), "the variable starts absent");
        let item = plan
            .field("items")
            .and_then(Holds::element)
            .expect("the plan's items are a list of records");
        assert!(item.field("note").is_some_and(Holds::admits_null));
        assert!(item
            .field("title")
            .is_some_and(|title| !title.admits_null()));
        assert!(plan
            .field("title")
            .is_some_and(|title| !title.admits_null()));
    }

    /// A union is read by its type (docs/adr/0092, section 6.1 item 7): its
    /// tag first, never absent, then the record of the case the tag names, so
    /// `null` stands under an optional field of that case and under a key of
    /// another case, which a reader steps over, and nowhere else; a payload
    /// whose schema holds a union is read so too.
    #[test]
    fn a_union_is_read_by_its_tag_and_then_the_record_of_its_case() {
        use crate::forge::value_type::{
            ScopedCase, ScopedRecord, ScopedUnion, ScopedVariant, TypeScope, ValueType, WrittenType,
        };
        let ty = |text: &str| -> ValueType { WrittenType::read(text).unwrap().bounded().unwrap() };
        let record = |fields: &[(&str, &str)]| ScopedRecord {
            identity: String::new(),
            name: String::new(),
            fields: fields
                .iter()
                .map(|(id, written)| (id.to_string(), ty(written)))
                .collect(),
            scope: TypeScope::default(),
            added: Default::default(),
            lineage: Default::default(),
            blobs: Default::default(),
        };
        let case = |variant: &str, value: i128, held: Option<&str>| ScopedCase {
            variant: ScopedVariant {
                name: variant.to_string(),
                value,
            },
            record: held.map(str::to_string),
        };
        let mut inner = TypeScope::default();
        inner
            .records
            .insert("Radius".into(), record(&[("radius", "uint16")]));
        inner.records.insert(
            "Label".into(),
            record(&[("text", "string[8]"), ("note", "optional<string[4]>")]),
        );
        let mut scope = TypeScope::default();
        scope.unions.insert(
            "Shape".into(),
            ScopedUnion {
                identity: "/here/shape.scxml".into(),
                name: "shape".into(),
                tag: "kind".into(),
                tag_enum: "Kind".into(),
                cases: vec![
                    case("dot", 0, None),
                    case("circle", 1, Some("Radius")),
                    case("label", 2, Some("Label")),
                ],
                scope: inner,
            },
        );
        let shape = Holds::of_type(&ty("union:Shape"), &scope).expect("the shape is in scope");
        let machine = MachineFacts {
            name: "m".to_string(),
            variables: [
                ("built".to_string(), shape.clone()),
                ("kept".to_string(), Holds::Optional(Box::new(shape.clone()))),
            ]
            .into(),
            names: ["sent".to_string()].into(),
            events: vec!["sent".to_string()],
            payloads: [(
                "sent".to_string(),
                Holds::Record(
                    [(
                        "many".to_string(),
                        Holds::of_type(&ty("list<union:Shape>[3]"), &scope)
                            .expect("the shape is in scope"),
                    )]
                    .into(),
                ),
            )]
            .into(),
            ..MachineFacts::default()
        };
        let fits = json!({"machine": "m", "steps": [
            {"event": "sent", "data": {"many": [{"kind": "label", "text": "a", "note": null},
                                                {"kind": "dot", "radius": null},
                                                {"radius": 2, "kind": "circle", "note": null}]},
             "expect": {"variables": {
                 "built": {"kind": "label", "text": "hi", "note": null},
                 "kept": null}}}
        ]});
        assert_eq!(machine_problems(&fits, &machine), Vec::new());
        let refused = json!({"machine": "m", "steps": [
            {"event": "sent", "data": {"many": [{"kind": null}, {"kind": "circle", "radius": null},
                                                {"kind": "oval", "note": null}]},
             "expect": {"variables": {
                 "built": {"kind": "label", "text": null, "extra": null},
                 "kept": {"kind": "dot", "extra": null}}}}
        ]});
        let found = machine_problems(&refused, &machine);
        assert!(
            found.iter().all(|p| p.code == "null-not-optional"),
            "{found:?}"
        );
        let mut paths: Vec<&str> = found.iter().map(|p| p.path.as_str()).collect();
        paths.sort_unstable();
        assert_eq!(
            paths,
            vec![
                "/steps/0/data/many/0/kind",
                "/steps/0/data/many/1/radius",
                "/steps/0/data/many/2/note",
                "/steps/0/expect/variables/built/extra",
                "/steps/0/expect/variables/built/text",
                "/steps/0/expect/variables/kept/extra",
            ]
        );
    }

    /// An alias the scope a type is read in does not hold is reported by
    /// name, a record's and a union's alike, and a union's case whose record
    /// its own scope does not hold too; read as a record of no field, it would
    /// refuse every `null` under it in the scenario's name.
    #[test]
    fn an_alias_the_scope_does_not_hold_is_reported_not_read_as_no_field() {
        use crate::forge::model::AlgorithmValueType;
        use crate::forge::value_type::{
            ScopedCase, ScopedUnion, ScopedVariant, TypeScope, ValueType, WrittenType,
        };
        let ty = |text: &str| -> ValueType { WrittenType::read(text).unwrap().bounded().unwrap() };
        let empty = TypeScope::default();
        assert_eq!(
            Holds::of_type(&ty("list<record:Item>[3]"), &empty),
            Err(UnreadType {
                kind: "record",
                alias: "Item".to_string()
            })
        );
        assert_eq!(
            Holds::of_type(&ty("list<union:Shape>[3]"), &empty),
            Err(UnreadType {
                kind: "union",
                alias: "Shape".to_string()
            })
        );
        let declared: AlgorithmValueType = WrittenType::read("optional<record:Plan>").unwrap();
        assert_eq!(
            Holds::of_variable(Some(&declared), &BTreeMap::new(), &empty),
            Err(UnreadType {
                kind: "record",
                alias: "Plan".to_string()
            })
        );
        let case = |variant: &str, value: i128, held: Option<&str>| ScopedCase {
            variant: ScopedVariant {
                name: variant.to_string(),
                value,
            },
            record: held.map(str::to_string),
        };
        let mut scope = TypeScope::default();
        scope.unions.insert(
            "Shape".into(),
            ScopedUnion {
                identity: "/here/shape.scxml".into(),
                name: "shape".into(),
                tag: "kind".into(),
                tag_enum: "Kind".into(),
                cases: vec![case("dot", 0, None), case("circle", 1, Some("Radius"))],
                scope: TypeScope::default(),
            },
        );
        let unread = Holds::of_type(&ty("union:Shape"), &scope).unwrap_err();
        assert_eq!(
            unread,
            UnreadType {
                kind: "record",
                alias: "Radius".to_string()
            }
        );
        assert_eq!(
            unread.to_string(),
            "`record:Radius` names no record of the scope it is read in"
        );
    }

    /// A payload whose list holds records of another document (docs/adr/0086,
    /// section 6.2): `static_composed_payload` takes `batch.sent`, whose
    /// `items` are records of `event_batch_item.scxml` as `event_batch.scxml`
    /// imports it, so an item's `due` is read in that document's scope and
    /// admits `null`. A value given where the list is declared is no list of
    /// records, so a `null` inside it stands at no declared place.
    #[test]
    fn a_list_of_records_of_another_document_holds_each_optional_field() {
        let document = std::path::Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/static_datamodel/static_composed_payload.scxml");
        let model = crate::parser::SCXMLParser::new()
            .parse_file(document.to_str().expect("a UTF-8 path"))
            .unwrap_or_else(|e| panic!("the fixture parses: {e}"));
        let machine = MachineFacts::of(&model, "static_composed_payload")
            .unwrap_or_else(|e| panic!("every type of the fixture is read: {e}"));
        let item = machine
            .payloads
            .get("batch.sent")
            .and_then(|batch| batch.field("items"))
            .and_then(Holds::element)
            .expect("`items` is a list of records");
        assert!(item.field("due").is_some_and(Holds::admits_null));
        assert!(item
            .field("amount")
            .is_some_and(|amount| !amount.admits_null()));
        let an_item = |due: Value| {
            json!({"id": 1, "amount": "1", "label": "a", "level": "high", "due": due,
                   "blob": {"hex": ""}, "tags": []})
        };
        let batch = |items: Value| {
            json!({"items": items, "grid": [], "levels": [], "maybe": [null],
                   "spare": null, "note": "", "late": []})
        };
        let scenario = json!({"machine": "static_composed_payload", "steps": [
            {"event": "batch.sent",
             "data": batch(json!([an_item(Value::Null), an_item(json!("2"))])),
             "expect": {"variables": {"refusals": 0}}},
            {"event": "batch.sent", "data": batch(an_item(Value::Null)),
             "expect": {"variables": {"refusals": 1}}}
        ]});
        let found: Vec<(&str, String)> = machine_problems(&scenario, &machine)
            .into_iter()
            .map(|p| (p.code, p.path))
            .collect();
        assert_eq!(
            found,
            vec![("null-not-optional", "/steps/1/data/items/due".to_string())]
        );
    }

    /// Inside a JSON object of no schema (docs/adr/0163, "Amendment (2026-12-25)",
    /// A1) every JSON value stands, `null` among them, at any depth and in arrays;
    /// the object itself is `null` only where it is optional, and an array in its
    /// place is none. `{"hex": ...}` is refused inside one too: a driver has no type
    /// in hand and would hand it as a byte string. Red if a `null` a member holds is
    /// read as an absent value.
    #[test]
    fn a_null_inside_an_object_of_no_schema_is_a_value_of_it() {
        use crate::forge::model::AlgorithmValueType;
        use crate::forge::types::{InferredType, OptionalElem};
        use crate::forge::value_type::{TypeScope, ValueType, WrittenType};
        const OBJECT: &str = "json_object[64, depth 4, members 8]";
        let optional = format!("optional<{OBJECT}>");
        let of_field = |text: &str| {
            let ty: ValueType = WrittenType::read(text).unwrap().bounded().unwrap();
            Holds::of_type(&ty, &TypeScope::default()).expect("the type names no alias")
        };
        let of_variable = |text: &str| {
            let ty: AlgorithmValueType = WrittenType::read(text).unwrap();
            Holds::of_variable(Some(&ty), &BTreeMap::new(), &TypeScope::default())
                .expect("the type names no alias")
        };
        let absent_or_one = Holds::Optional(Box::new(Holds::JsonObject));
        assert_eq!(of_field(OBJECT), Holds::JsonObject);
        assert_eq!(of_field(&optional), absent_or_one);
        assert_eq!(of_variable(OBJECT), Holds::JsonObject);
        assert_eq!(of_variable(&optional), absent_or_one);
        assert_eq!(
            Holds::of_expression(InferredType::JsonObject),
            Holds::JsonObject
        );
        assert_eq!(
            Holds::of_expression(InferredType::Optional(OptionalElem::JsonObject)),
            absent_or_one
        );
        assert_eq!(
            Holds::of_expression(InferredType::Optional(OptionalElem::Str)),
            Holds::optional()
        );
        assert_eq!(Holds::of_expression(InferredType::Str), Holds::Present);

        let machine = MachineFacts {
            name: "m".to_string(),
            variables: [
                ("held".to_string(), of_variable(&optional)),
                (
                    "item".to_string(),
                    Holds::Record([("extra".to_string(), of_field(OBJECT))].into()),
                ),
            ]
            .into(),
            names: ["sent".to_string()].into(),
            events: vec!["sent".to_string()],
            payloads: [(
                "sent".to_string(),
                Holds::Record([("extra".to_string(), of_field(OBJECT))].into()),
            )]
            .into(),
            ..MachineFacts::default()
        };
        let fits = json!({"machine": "m", "steps": [
            {"event": "sent", "data": {"extra": {"x": null, "y": [null, {"z": null}], "w": "t"}},
             "expect": {"variables": {"held": null, "item": {"extra": {"x": null}}}}},
            {"event": "sent", "data": {"extra": {}},
             "expect": {"variables": {"held": {"y": [[null]]}, "item": {"extra": {}}}}}
        ]});
        assert_eq!(machine_problems(&fits, &machine), Vec::new());
        let refused = json!({"machine": "m", "steps": [
            {"event": "sent", "data": {"extra": null},
             "expect": {"variables": {"held": {"x": {"hex": "00"}}, "item": {"extra": null}}}},
            {"event": "sent", "data": {"extra": [null]},
             "expect": {"variables": {"held": {"hex": "00"}}}}
        ]});
        let found = machine_problems(&refused, &machine);
        let mut at: Vec<(&str, &str)> = found.iter().map(|p| (p.path.as_str(), p.code)).collect();
        at.sort_unstable();
        assert_eq!(
            at,
            vec![
                ("/steps/0/data/extra", "null-not-optional"),
                ("/steps/0/expect/variables/held/x", "hex-not-bytes"),
                ("/steps/0/expect/variables/item/extra", "null-not-optional"),
                ("/steps/1/data/extra/0", "null-not-optional"),
                ("/steps/1/expect/variables/held", "hex-not-bytes"),
            ]
        );
    }

    /// A byte string is written `{"hex": "<digits>"}`, read in either case and
    /// written in lower case, and a driver hands it to a machine as the text of its
    /// bytes; a value written so whose digits do not read is refused at its place.
    #[test]
    fn a_byte_string_is_written_in_hex_and_handed_to_a_machine_as_its_bytes() {
        assert_eq!(
            hex_bytes(&json!({"hex": "023E80aaFF"})),
            Some(vec![0x02, 0x3e, 0x80, 0xaa, 0xff])
        );
        assert_eq!(
            bytes_value(&[0x02, 0x3e, 0x80, 0xaa, 0xff]),
            json!({"hex": "023e80aaff"})
        );
        let every: Vec<u8> = (0..=255).collect();
        for bytes in [Vec::new(), vec![0], every] {
            assert_eq!(hex_bytes(&bytes_value(&bytes)), Some(bytes));
        }
        for unread in [
            json!({"hex": "abc"}),
            json!({"hex": "0g"}),
            json!({"hex": "éé"}),
            json!({"hex": 12}),
            json!({"hex": "00", "more": 1}),
            json!("00"),
        ] {
            assert_eq!(hex_bytes(&unread), None, "{unread}");
        }
        let data = json!({"frame": {"hex": "00ff41"}, "label": "hex",
                          "items": [{"blob": {"hex": ""}}], "odd": {"hex": "0"}});
        assert_eq!(
            bytes_as_wire(&data),
            json!({"frame": "\u{0}\u{ff}A", "label": "hex",
                   "items": [{"blob": ""}], "odd": {"hex": "0"}})
        );
        let scenario = json!({"machine": "m", "steps": [
            {"event": "go", "data": {"frame": {"hex": "0g"}, "fine": {"hex": "AB"}},
             "expect": {"variables": {"tail": {"hex": "abc"}}}}
        ]});
        let found: Vec<(&str, String)> = problems(&scenario)
            .into_iter()
            .map(|p| (p.code, p.path))
            .collect();
        assert_eq!(
            found,
            vec![
                ("bytes-hex", "/steps/0/data/frame/hex".to_string()),
                (
                    "bytes-hex",
                    "/steps/0/expect/variables/tail/hex".to_string()
                ),
            ]
        );
    }

    /// With the machine's document in hand, a byte string is `{"hex": ...}` where
    /// the machine declares one, a variable, an element of a list, a field of a
    /// payload and an argument of a host operation alike, and a text written for one
    /// is refused at its place, as `{"hex": ...}` is where the machine declares a
    /// value of another type.
    #[test]
    fn a_byte_string_is_hex_where_the_machine_declares_one_and_nowhere_else() {
        let machine = MachineFacts {
            name: "m".to_string(),
            variables: [
                ("frame".to_string(), Holds::Bytes),
                ("held".to_string(), Holds::Optional(Box::new(Holds::Bytes))),
                ("frames".to_string(), Holds::List(Box::new(Holds::Bytes))),
                ("label".to_string(), Holds::Present),
            ]
            .into(),
            names: ["sent".to_string()].into(),
            events: vec!["sent".to_string()],
            payloads: [(
                "sent".to_string(),
                Holds::Record(
                    [
                        ("frame".to_string(), Holds::Bytes),
                        ("note".to_string(), Holds::Present),
                    ]
                    .into(),
                ),
            )]
            .into(),
            host_arguments: [("write".to_string(), vec![Holds::Bytes, Holds::Present])].into(),
            ..MachineFacts::default()
        };
        let fits = json!({"machine": "m", "steps": [
            {"event": "sent", "data": {"frame": {"hex": "00ff"}, "note": "text"},
             "expect": {"variables": {"frame": {"hex": "00FF"}, "held": null,
                                      "frames": [{"hex": ""}, {"hex": "41"}], "label": "hex"},
                        "host_calls": [{"action": "write", "args": [{"hex": "00"}, "text"]}]}}
        ]});
        assert_eq!(machine_problems(&fits, &machine), Vec::new());
        let refused = json!({"machine": "m", "steps": [
            {"event": "sent", "data": {"frame": "A", "note": {"hex": "00"}},
             "expect": {"variables": {"frame": "AB", "held": "", "frames": [{"hex": "00"}, "A"],
                                      "label": {"hex": "41"}},
                        "host_calls": [{"action": "write", "args": ["A", {"hex": "00"}]}]}}
        ]});
        let found = machine_problems(&refused, &machine);
        let mut at: Vec<(&str, &str)> = found.iter().map(|p| (p.path.as_str(), p.code)).collect();
        at.sort_unstable();
        assert_eq!(
            at,
            vec![
                ("/steps/0/data/frame", "bytes-not-hex"),
                ("/steps/0/data/note", "hex-not-bytes"),
                ("/steps/0/expect/host_calls/0/args/0", "bytes-not-hex"),
                ("/steps/0/expect/host_calls/0/args/1", "hex-not-bytes"),
                ("/steps/0/expect/variables/frame", "bytes-not-hex"),
                ("/steps/0/expect/variables/frames/1", "bytes-not-hex"),
                ("/steps/0/expect/variables/held", "bytes-not-hex"),
                ("/steps/0/expect/variables/label", "hex-not-bytes"),
            ]
        );
        let nested = found
            .iter()
            .find(|p| p.path == "/steps/0/expect/variables/frames/1")
            .expect("the element is refused");
        assert!(
            nested.detail.contains("the variable `frames` at `/1`")
                && nested.detail.contains("{\"hex\""),
            "{}",
            nested.detail
        );
    }

    /// A pair of a `<donedata>` written as an expression holds what the expression's
    /// type does, as one that names a variable holds what the variable does: a byte
    /// string, present or optional, is written `{"hex": ...}` there, and a text
    /// written for one is refused. Red if a computed byte string is read as a value of
    /// another type.
    #[test]
    fn a_donedata_pair_holds_what_the_type_of_its_expression_does() {
        let model = crate::parser::SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="m">
  <datamodel>
    <data id="held" sce:type="bytes[8]" expr="'ab'"/>
    <data id="echo" sce:type="bytes[8]" expr="''"/>
    <data id="flag" sce:type="bool" expr="false"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="finish" target="done"/>
  </state>
  <final id="done">
    <donedata>
      <param name="named" expr="held"/>
      <param name="either" expr="flag ? held : echo"/>
      <param name="maybe" expr="flag ? held : null"/>
      <param name="many" expr="count + 1"/>
    </donedata>
  </final>
</scxml>"#,
                "m",
            )
            .unwrap_or_else(|e| panic!("the machine parses: {e}"));
        let machine = MachineFacts::of(&model, "m")
            .unwrap_or_else(|e| panic!("every type of the machine is read: {e}"));
        assert_eq!(
            machine.donedata,
            vec![Holds::Record(
                [
                    ("named".to_string(), Holds::Bytes),
                    ("either".to_string(), Holds::Bytes),
                    ("maybe".to_string(), Holds::Optional(Box::new(Holds::Bytes))),
                    ("many".to_string(), Holds::Present),
                ]
                .into(),
            )]
        );
        let found = |donedata: Value| -> Vec<(&'static str, String)> {
            let scenario = json!({"machine": "m", "steps": [
                {"event": "finish", "expect": {"ended": true, "donedata": donedata}}
            ]});
            let mut found: Vec<(&'static str, String)> = machine_problems(&scenario, &machine)
                .into_iter()
                .map(|p| (p.code, p.path))
                .collect();
            found.sort_by(|a, b| a.1.cmp(&b.1));
            found
        };
        let hex = |digits: &str| json!({"hex": digits});
        assert_eq!(
            found(json!({"named": hex("6162"), "either": hex(""), "maybe": null, "many": 1})),
            Vec::new()
        );
        assert_eq!(
            found(json!({"named": hex("6162"), "either": "ab", "maybe": "ab", "many": hex("01")})),
            vec![
                (
                    "bytes-not-hex",
                    "/steps/0/expect/donedata/either".to_string()
                ),
                ("hex-not-bytes", "/steps/0/expect/donedata/many".to_string()),
                (
                    "bytes-not-hex",
                    "/steps/0/expect/donedata/maybe".to_string()
                ),
            ]
        );
    }

    /// A machine built from the values its deployment supplies is given them in
    /// `deployment`, held to the values its document declares: each by its id, of
    /// its type, and no other; a scenario that gives none is refused, as a
    /// `deployment` given a machine that declares no value is.
    #[test]
    fn a_deployment_gives_each_value_the_machine_declares_and_no_other() {
        let document = std::path::Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/static_datamodel/static_deployment.scxml");
        let model = crate::parser::SCXMLParser::new()
            .parse_file(document.to_str().expect("a UTF-8 path"))
            .unwrap_or_else(|e| panic!("the fixture parses: {e}"));
        let machine = MachineFacts::of(&model, "static_deployment")
            .unwrap_or_else(|e| panic!("every type of the fixture is read: {e}"));
        let ids: Vec<&str> = machine
            .deployment
            .iter()
            .map(|(id, _)| id.as_str())
            .collect();
        assert_eq!(ids, vec!["limits", "hosts"]);
        let scenario = |deployment: Option<Value>| {
            let mut scenario = json!({"machine": "static_deployment", "steps": [
                {"expect": {"state": "serving", "variables": {"remaining": 2, "host_count": 2}}}
            ]});
            if let Some(deployment) = deployment {
                scenario["deployment"] = deployment;
            }
            scenario
        };
        let found = |deployment: Option<Value>| -> Vec<(&'static str, String)> {
            machine_problems(&scenario(deployment), &machine)
                .into_iter()
                .map(|p| (p.code, p.path))
                .collect()
        };
        let given = json!({"limits": {"max_rows": 2, "label": "main"},
                           "hosts": ["a.example", "b.example"]});
        assert_eq!(problems(&scenario(Some(given.clone()))), Vec::new());
        assert_eq!(found(Some(given)), Vec::new());
        assert_eq!(found(None), vec![("no-deployment", String::new())]);
        assert_eq!(
            found(Some(
                json!({"limits": {"max_rows": 2, "label": "main"}, "port": 2})
            )),
            vec![
                ("unknown-deployment-value", "/deployment/port".to_string()),
                ("missing-deployment-value", "/deployment".to_string()),
            ]
        );
        assert_eq!(
            found(Some(json!({"limits": {"max_rows": "two", "label": "main"},
                              "hosts": ["a", "b", "c", "d", "e"]}))),
            vec![
                (
                    "deployment-value-type",
                    "/deployment/limits/max_rows".to_string()
                ),
                ("deployment-value-type", "/deployment/hosts".to_string()),
            ]
        );
        assert_eq!(
            problems(&scenario(Some(json!(["a.example"]))))
                .into_iter()
                .map(|p| (p.code, p.path))
                .collect::<Vec<_>>(),
            vec![("wrong-type", "/deployment".to_string())]
        );
        let unread = MachineFacts {
            deployment: Vec::new(),
            ..machine.clone()
        };
        let refused: Vec<(&str, String)> = machine_problems(&scenario(Some(json!({}))), &unread)
            .into_iter()
            .map(|p| (p.code, p.path))
            .collect();
        assert_eq!(
            refused,
            vec![("deployment-not-read", "/deployment".to_string())]
        );
    }
}
