// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The recorded input trace of a test case and its replay
//! (docs/SCE_TTCN3_LANE.md §10; docs/SCE_TEST_PROFILE.md §3.2, §3.3, §12.4):
//! the inputs of one run from the system under test, each at its logical
//! instant, and the outputs a recorder saw the run send,
//! `schemas/sce-test-trace.v1.schema.json`, and the system adapter that plays
//! the inputs, [`TraceAdapter`].
//!
//! A trace is one text of the JSON Canonicalization Scheme, so that it has one
//! spelling and two traces are equal exactly when their bytes are:
//! `{"inputs":[{"at","port","type","value"|"octets"}, …],"outputs":[…],"schema","suite","test_case"}`.
//! `at` is `NOW` in microseconds as the text of its digits, `port` a system
//! port of the test case's configuration, and `type` the record type's name as
//! a message record of the test log writes it (§12.5). A message holds its
//! `value`, in the canonical form that record writes, or, of a codec type
//! only, its `octets` as they were on the wire, upper-case hex, two digits each
//! (docs/adr/0102, section 2.1). The inputs stand in order of `at`; the inputs
//! of one instant in the order they are appended to their ports' queues (§3.2
//! step 2). `outputs`, which a recorder writes, are the messages the run sent
//! to its system ports, in the order it sent them; a trace written by hand has
//! none, and a player does not deliver them.
//!
//! The message of an input is read by its type: the reader of the test case's
//! configuration ([`InputReader`], generated as `input` in the configuration's
//! unit) knows which records each system port takes and reads each value with
//! the reader of its record ([`super::from_canonical`]); the octets of a codec
//! type are decoded by the run, at the input's instant, through the
//! configuration's codec door ([`super::Codecs`]). A trace that does not fit is
//! refused whole before the run starts, which then has no verdict: the test
//! system failed ([`super::FailureClass::TraceUnfit`]).

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use super::clock::Clock;
use super::crossing::{Codecs, Crossing};
use super::failure::TestSystemFailure;
use super::from_canonical::decimal;
use super::port::Instant;
use super::system_adapter::SystemAdapter;
use crate::json::{self, Value};

/// The name of the trace's shape, its `schema`.
pub const TEST_TRACE_SCHEMA: &str = "sce-test-trace.v1";

/// The stability status of the trace's wire schema, pinned to the schema
/// file's own `x-sce-schema-status` by `schema_file_declares_status`.
/// `SCE_WIRE_CONTRACTS.md` requires one commit to move both.
pub const TEST_TRACE_SCHEMA_STATUS: &str = "pre-release";

/// The containers a message's value stands in below the trace's root: the
/// trace, its `inputs` or `outputs`, and the message.
pub(super) const MESSAGE_WITHIN: usize = 3;

/// Why a trace, or a value of one, is not read: the caller's input, refused by
/// name before anything of the run happens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceRefusal(String);

impl TraceRefusal {
    /// Refuse, saying why.
    pub fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }

    /// Why.
    pub fn reason(&self) -> &str {
        &self.0
    }

    /// An input of the record type `type_name` on `system_port`, which the
    /// configuration whose system ports are `system_ports` does not take: the
    /// port is none of them, or its type's `in` list does not name the type
    /// (docs/SCE_TTCN3_LANE.md §10.2).
    pub fn not_an_input(system_port: &str, type_name: &str, system_ports: &[&str]) -> Self {
        Self::not_carried("in", system_port, type_name, system_ports)
    }

    /// An output of the record type `type_name` on `system_port`, which the
    /// configuration whose system ports are `system_ports` does not send: the
    /// port is none of them, or its type's `out` list does not name the type
    /// (docs/adr/0102, section 2.6).
    pub fn not_an_output(system_port: &str, type_name: &str, system_ports: &[&str]) -> Self {
        Self::not_carried("out", system_port, type_name, system_ports)
    }

    /// A message of `type_name` on `system_port` that the list `list` of the
    /// port's type does not name, or on a port that is no system port.
    fn not_carried(list: &str, system_port: &str, type_name: &str, system_ports: &[&str]) -> Self {
        if system_ports.contains(&system_port) {
            Self(format!(
                "'{type_name}' is not on the `{list}` list of the type of the system port \
                 '{system_port}'"
            ))
        } else {
            Self(format!(
                "'{system_port}' is not a system port of the test case's configuration"
            ))
        }
    }

    /// A message of `type_name` given as octets, which is no codec type: only
    /// the message of a codec type crosses the system adapter as octets
    /// (docs/adr/0102, section 2.1).
    pub fn octets_of_no_codec(type_name: &str) -> Self {
        Self(format!(
            "'{type_name}' is no codec type, and only a message of a codec type is given as \
             its octets"
        ))
    }
}

impl fmt::Display for TraceRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TraceRefusal {}

/// What a message of a trace holds: its value in the canonical form, or the
/// octets it was on the wire (docs/adr/0102, section 2.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TracePayload {
    /// The value, in the canonical form of the test log.
    Value(Value),
    /// The octets, of a message of a codec type.
    Octets(Vec<u8>),
}

impl TracePayload {
    /// The value of a message of `type_name`, which is no codec type: refused
    /// where the message holds octets.
    pub fn value_of(&self, type_name: &str) -> Result<&Value, TraceRefusal> {
        match self {
            TracePayload::Value(value) => Ok(value),
            TracePayload::Octets(_) => Err(TraceRefusal::octets_of_no_codec(type_name)),
        }
    }
}

/// The reader of the inputs of a test case's configuration: what crosses the
/// system adapter for an input of the record type `type_name` on the system
/// port `system_port` that holds `payload`, a value read from the canonical
/// form or the octets of a codec type, or why it is not one.
///
/// Generated as `input` in the unit of a test configuration, which names the
/// records each of its system ports takes.
pub type InputReader = fn(&str, &str, &TracePayload) -> Result<Crossing, TraceRefusal>;

/// The reader of a configuration with no system port: it refuses every input,
/// naming its port.
pub fn no_inputs(
    system_port: &str,
    type_name: &str,
    _payload: &TracePayload,
) -> Result<Crossing, TraceRefusal> {
    Err(TraceRefusal::not_an_input(system_port, type_name, &[]))
}

/// One message of a trace: an input, or an output a recorder saw sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceMessage {
    /// `NOW` when it is due, or was sent.
    pub at: Instant,
    /// The system port it arrives on, or was sent to.
    pub port: String,
    /// The name of its record type, as the test log names it.
    pub message_type: String,
    /// Its value, or the octets of a codec type.
    pub payload: TracePayload,
}

impl TraceMessage {
    /// `crossing` on the system port `system_port` at `at`, as a trace holds it:
    /// the octets of a codec type; a value of one as the octets `codecs`, the
    /// codec door of the test case's configuration, encodes it to, which is how
    /// it crosses (docs/adr/0102, section 2.2); and any other value, one the
    /// door refuses among them, in its canonical form.
    pub(super) fn crossed(
        at: Instant,
        system_port: &str,
        crossing: &Crossing,
        codecs: &Codecs,
    ) -> Self {
        let (message_type, payload) = match crossing {
            Crossing::Octets { type_name, octets } => {
                (type_name.clone(), TracePayload::Octets(octets.clone()))
            }
            Crossing::Value(message) => {
                let payload = match (codecs.encode)(message) {
                    Some(Ok(octets)) => TracePayload::Octets(octets),
                    Some(Err(_)) | None => TracePayload::Value(message.canonical_value()),
                };
                (message.type_name().to_string(), payload)
            }
        };
        TraceMessage {
            at,
            port: system_port.to_string(),
            message_type,
            payload,
        }
    }

    /// The message as the trace writes it: `at`, `port`, `type`, and its `value`
    /// or its `octets`.
    pub(super) fn to_value(&self) -> Value {
        let held = match &self.payload {
            TracePayload::Value(value) => ("value".to_string(), value.clone()),
            TracePayload::Octets(octets) => ("octets".to_string(), Value::Text(hex_of(octets))),
        };
        Value::Object(vec![
            ("at".to_string(), Value::Text(self.at.to_string())),
            ("port".to_string(), Value::Text(self.port.clone())),
            ("type".to_string(), Value::Text(self.message_type.clone())),
            held,
        ])
    }
}

/// A recorded input trace of one test case of one suite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace {
    /// The suite's name.
    pub suite: String,
    /// The test case's name.
    pub test_case: String,
    /// The inputs, in order of `at`, those of one instant in the order they
    /// are appended to their ports.
    pub inputs: Vec<TraceMessage>,
    /// The outputs a recorder saw the run send, in the order it sent them;
    /// none for a trace no recorder wrote.
    pub outputs: Option<Vec<TraceMessage>>,
}

/// What a slot of [`members`] holds until its member is read.
static UNREAD: Value = Value::Null;

/// The members of `value`, an object whose members are `names` exactly, each
/// in the order of `names`; refused, naming `what`, otherwise. A name in
/// `optional` may be absent, and its slot is then `None`.
fn members<'v, const N: usize>(
    value: &'v Value,
    names: [&str; N],
    optional: &[&str],
    what: &str,
) -> Result<[Option<&'v Value>; N], TraceRefusal> {
    let Value::Object(members) = value else {
        return Err(TraceRefusal::new(format!("{what} is not an object")));
    };
    if let Some((stray, _)) = members
        .iter()
        .find(|(name, _)| !names.contains(&name.as_str()))
    {
        return Err(TraceRefusal::new(format!("{what} has no member '{stray}'")));
    }
    let mut found = [None; N];
    for (slot, name) in found.iter_mut().zip(names) {
        *slot = value.member(name);
        if slot.is_none() && !optional.contains(&name) {
            return Err(TraceRefusal::new(format!("{what} has no '{name}'")));
        }
    }
    Ok(found)
}

/// The member `member` read by [`members`] as required, which is there.
fn required(member: Option<&Value>) -> &Value {
    member.unwrap_or(&UNREAD)
}

/// The text `value`, which is not empty, at `what`.
fn name_of(value: &Value, what: &str) -> Result<String, TraceRefusal> {
    match value {
        Value::Text(text) if !text.is_empty() => Ok(text.clone()),
        _ => Err(TraceRefusal::new(format!("{what} is not a name"))),
    }
}

/// An instant: the text of the decimal digits of a count of microseconds from
/// the start of the test case, with no leading zero, within `NOW`'s range.
fn instant_of(value: &Value, what: &str) -> Result<Instant, TraceRefusal> {
    let refused = || {
        TraceRefusal::new(format!(
            "{what} is not an instant, the text of the digits of a count of microseconds"
        ))
    };
    let Value::Text(digits) = value else {
        return Err(refused());
    };
    let count = decimal(digits)
        .filter(|count| *count >= 0)
        .ok_or_else(refused)?;
    Instant::try_from(count).map_err(|_| {
        TraceRefusal::new(format!(
            "{what} ({digits}) is past the microseconds the clock counts to"
        ))
    })
}

/// The octets `value` spells: upper-case hex, two digits each, the empty text
/// for none (docs/SCE_TEST_PROFILE.md §12.5, the byte form).
fn octets_of(value: &Value, what: &str) -> Result<Vec<u8>, TraceRefusal> {
    let refused = || {
        TraceRefusal::new(format!(
            "{what} are not octets, upper-case hex of two digits each"
        ))
    };
    let Value::Text(hex) = value else {
        return Err(refused());
    };
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    };
    if hex.len() % 2 != 0 {
        return Err(refused());
    }
    hex.as_bytes()
        .chunks(2)
        .map(|pair| Some((digit(pair[0])? << 4) | digit(pair[1])?))
        .collect::<Option<Vec<u8>>>()
        .ok_or_else(refused)
}

/// `octets` as the trace spells them: upper-case hex, two digits each.
fn hex_of(octets: &[u8]) -> String {
    octets.iter().map(|octet| format!("{octet:02X}")).collect()
}

/// The messages of the array `items`, the trace's `list`, each named
/// `<what> <index>`, in order of their instants.
fn messages_of(items: &Value, list: &str, what: &str) -> Result<Vec<TraceMessage>, TraceRefusal> {
    let Value::Array(items) = items else {
        return Err(TraceRefusal::new(format!(
            "the trace's {list} are not an array"
        )));
    };
    let mut read: Vec<TraceMessage> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let named = format!("{what} {index}");
        let [at, port, message_type, value, octets] = members(
            item,
            ["at", "port", "type", "value", "octets"],
            &["value", "octets"],
            &named,
        )?;
        let at = instant_of(required(at), &format!("the instant of {named}"))?;
        if let Some(before) = read.last().filter(|before| before.at > at) {
            return Err(TraceRefusal::new(format!(
                "{what} {index}, at {at}, comes after an {what} at {}: the {list} stand in \
                 order of their instants",
                before.at
            )));
        }
        let payload = match (value, octets) {
            (Some(value), None) => TracePayload::Value(value.clone()),
            (None, Some(octets)) => {
                TracePayload::Octets(octets_of(octets, &format!("the octets of {named}"))?)
            }
            (Some(_), Some(_)) => {
                return Err(TraceRefusal::new(format!(
                    "{named} holds both a 'value' and 'octets', and a message holds one of them"
                )))
            }
            (None, None) => {
                return Err(TraceRefusal::new(format!(
                    "{named} holds neither a 'value' nor 'octets'"
                )))
            }
        };
        read.push(TraceMessage {
            at,
            port: name_of(required(port), &format!("the port of {named}"))?,
            message_type: name_of(required(message_type), &format!("the type of {named}"))?,
            payload,
        });
    }
    Ok(read)
}

impl Trace {
    /// The trace `text` holds: the JSON Canonicalization Scheme of one trace,
    /// which a file may follow with one line feed, as a text file ends.
    ///
    /// Refused, naming why, where the text is not JSON, the shape is not
    /// `sce-test-trace.v1`, a message holds both a value and octets or neither,
    /// the inputs or the outputs are out of the order of their instants, or the
    /// text is not the trace's one canonical spelling. Whether each input fits
    /// the suite is the configuration's to read ([`TraceAdapter::replaying`]).
    pub fn parse(text: &str) -> Result<Self, TraceRefusal> {
        let body = text.strip_suffix('\n').unwrap_or(text);
        let value = json::parse_around(body, MESSAGE_WITHIN)
            .map_err(|refused| TraceRefusal::new(format!("the trace is {refused}")))?;
        let trace = Trace::of_value(&value)?;
        // A value with no canonical text, a number past the range of a double
        // among them, is a trace not written in it either: it is refused here
        // as one, never handed to `canonical_text`, which holds that a trace
        // has that text.
        let canonical = json::write_canonical(&trace.canonical_value()).ok();
        if canonical.as_deref() != Some(body) {
            return Err(TraceRefusal::new(
                "the trace is not written in its one canonical text, the JSON Canonicalization \
                 Scheme",
            ));
        }
        Ok(trace)
    }

    /// The trace `value` is, however its text was spelled: what the request of a
    /// test manager holds (docs/adr/0247, D8). Refused as [`Trace::parse`]
    /// refuses one, but for the spelling.
    pub(super) fn of_value(value: &Value) -> Result<Self, TraceRefusal> {
        let [schema, suite, test_case, inputs, outputs] = members(
            value,
            ["schema", "suite", "test_case", "inputs", "outputs"],
            &["outputs"],
            "the trace",
        )?;
        if *required(schema) != Value::Text(TEST_TRACE_SCHEMA.to_string()) {
            return Err(TraceRefusal::new(format!(
                "the trace's schema is not {TEST_TRACE_SCHEMA}"
            )));
        }
        Ok(Trace {
            suite: name_of(required(suite), "the trace's suite")?,
            test_case: name_of(required(test_case), "the trace's test case")?,
            inputs: messages_of(required(inputs), "inputs", "input")?,
            outputs: outputs
                .map(|outputs| messages_of(outputs, "outputs", "output"))
                .transpose()?,
        })
    }

    /// The trace in its one canonical text, the JSON Canonicalization Scheme,
    /// with no line feed after it.
    ///
    /// # Panics
    ///
    /// When a value holds a number past the range of a double, or an object
    /// that names a member twice, which no canonical value holds and
    /// [`Trace::parse`] refuses.
    pub fn canonical_text(&self) -> String {
        json::write_canonical(&self.canonical_value()).unwrap_or_else(|refused| {
            panic!(
                "the trace of {} {} is not canonical: {refused}",
                self.suite, self.test_case
            )
        })
    }

    /// The trace as the one JSON value its canonical text writes.
    fn canonical_value(&self) -> Value {
        let text = |text: &str| Value::Text(text.to_string());
        let messages = |messages: &[TraceMessage]| {
            Value::Array(messages.iter().map(TraceMessage::to_value).collect())
        };
        let mut members = vec![
            ("schema".to_string(), text(TEST_TRACE_SCHEMA)),
            ("suite".to_string(), text(&self.suite)),
            ("test_case".to_string(), text(&self.test_case)),
            ("inputs".to_string(), messages(&self.inputs)),
        ];
        if let Some(outputs) = &self.outputs {
            members.push(("outputs".to_string(), messages(outputs)));
        }
        Value::Object(members)
    }
}

/// What a component sent to a system port, as a [`TraceAdapter`] records it:
/// the value of a message of an event schema, the octets of one of a codec
/// type.
#[derive(Clone, Debug)]
pub struct SystemOutput {
    /// `NOW` when it was sent.
    pub at: Instant,
    /// The system port it was sent to.
    pub system_port: String,
    /// The message, as it crossed the system adapter.
    pub crossing: Crossing,
}

/// The record of what the components of a run sent to the system ports,
/// shared with the caller while the run owns the adapter.
pub type SystemOutputs = Arc<Mutex<Vec<SystemOutput>>>;

/// A system adapter that plays a trace (docs/SCE_TTCN3_LANE.md §10.5): at each
/// instant it delivers the inputs due then, in the trace's order, to their
/// system ports (docs/SCE_TEST_PROFILE.md §3.2 step 2), and it records what
/// the components send to the system ports.
///
/// Its clock is [`Clock::Virtual`], so it waits nowhere: it announces the
/// instant of its next input ([`SystemAdapter::next_input`]), and when no branch
/// can fire the run's clock advances to the earlier of that instant and the
/// next timer expiry or the guard (§3.3, §12.4 step 4). So the run is the same
/// whenever it is played. It takes every message and fails in nothing.
#[derive(Debug)]
pub struct TraceAdapter {
    inputs: VecDeque<(Instant, String, Crossing)>,
    sent: SystemOutputs,
}

impl TraceAdapter {
    /// The player of `trace`, each input read by `read`, the reader of the
    /// test case's configuration. Refused whole, naming the input, where one
    /// does not fit the configuration: its port is no system port of it, its
    /// type is not on the `in` list of that port's type, its value does not
    /// belong to its type (docs/SCE_TTCN3_LANE.md §10.2), or it holds octets
    /// and its type is no codec type (docs/adr/0102, section 2.1). The
    /// trace's outputs are not played.
    pub fn replaying(trace: &Trace, read: InputReader) -> Result<Self, TraceRefusal> {
        let mut inputs = VecDeque::with_capacity(trace.inputs.len());
        for (index, input) in trace.inputs.iter().enumerate() {
            let crossing =
                read(&input.port, &input.message_type, &input.payload).map_err(|refused| {
                    TraceRefusal::new(format!(
                        "input {index}, at {}: {}",
                        input.at,
                        refused.reason()
                    ))
                })?;
            inputs.push_back((input.at, input.port.clone(), crossing));
        }
        Ok(TraceAdapter {
            inputs,
            sent: SystemOutputs::default(),
        })
    }

    /// What the components send to the system ports, in the order they send
    /// it: a handle that outlives the run, which owns the adapter.
    pub fn sent(&self) -> SystemOutputs {
        Arc::clone(&self.sent)
    }
}

impl SystemAdapter for TraceAdapter {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        Ok(Clock::Virtual)
    }

    fn send(
        &mut self,
        system_port: &str,
        crossing: &Crossing,
        now: Instant,
    ) -> Result<(), TestSystemFailure> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(SystemOutput {
                at: now,
                system_port: system_port.to_string(),
                crossing: crossing.clone(),
            });
        Ok(())
    }

    fn next_input(
        &mut self,
        _until: Option<Instant>,
    ) -> Result<Option<Instant>, TestSystemFailure> {
        Ok(self.inputs.front().map(|(at, _, _)| *at))
    }

    fn take_inputs_due(
        &mut self,
        now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
        let mut due = Vec::new();
        while self.inputs.front().is_some_and(|(at, _, _)| *at <= now) {
            if let Some((_, port, crossing)) = self.inputs.pop_front() {
                due.push((port, crossing));
            }
        }
        Ok(due)
    }

    fn close(self: Box<Self>) -> Result<(), TestSystemFailure> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test::canonical;

    const SCHEMA: &str = include_str!("../../../../../schemas/sce-test-trace.v1.schema.json");

    #[test]
    fn schema_file_declares_status() {
        let schema = json::parse(SCHEMA).expect("the trace's schema is JSON");
        assert_eq!(
            schema.member("x-sce-schema-status"),
            Some(&Value::Text(TEST_TRACE_SCHEMA_STATUS.to_string())),
            "schemas/sce-test-trace.v1.schema.json x-sce-schema-status disagrees with \
             TEST_TRACE_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
        assert_eq!(
            schema
                .member("properties")
                .and_then(|properties| properties.member("schema"))
                .and_then(|shape| shape.member("const")),
            Some(&Value::Text(TEST_TRACE_SCHEMA.to_string())),
            "the schema pins the name of the shape the runtime reads",
        );
    }

    const ONE_INPUT: &str = concat!(
        "{\"inputs\":[{\"at\":\"500\",\"port\":\"sut\",\"type\":\"job_reply\",",
        "\"value\":{\"code\":\"0\",\"job\":\"7\"}}],",
        "\"schema\":\"sce-test-trace.v1\",\"suite\":\"runtime_suite\",",
        "\"test_case\":\"answers_the_job\"}"
    );

    /// A trace is read from its canonical text, with or without the line feed
    /// a file ends in, and written back as the same bytes.
    #[test]
    fn a_trace_is_read_from_its_canonical_text_and_written_back() {
        let trace = Trace::parse(ONE_INPUT).expect("a canonical trace");
        assert_eq!(trace.suite, "runtime_suite");
        assert_eq!(trace.test_case, "answers_the_job");
        assert_eq!(
            trace.inputs,
            [TraceMessage {
                at: 500,
                port: "sut".to_string(),
                message_type: "job_reply".to_string(),
                // The members in the order the text writes them, which the
                // value read keeps.
                payload: TracePayload::Value(canonical::record([
                    ("code", Some(canonical::integer(0_u32))),
                    ("job", Some(canonical::integer(7_u32))),
                ])),
            }]
        );
        assert_eq!(trace.outputs, None);
        assert_eq!(trace.canonical_text(), ONE_INPUT);
        assert_eq!(Trace::parse(&format!("{ONE_INPUT}\n")), Ok(trace));
    }

    /// A message's value stands three containers inside the trace and nests there
    /// as deep as one a delivery carries; one container more is refused. Red if
    /// `Trace::parse` reads a trace no deeper than a delivery.
    #[test]
    fn a_trace_holds_a_value_as_deep_as_a_delivery_carries() {
        let holding = |depth: usize| {
            let value = "[".repeat(depth) + &"]".repeat(depth);
            let text = ONE_INPUT.replacen(r#"{"code":"0","job":"7"}"#, &value, 1);
            assert!(text.contains(&value), "{text}");
            text
        };
        let deepest = holding(json::MAX_DEPTH);
        let trace = Trace::parse(&deepest).expect("a value at the bound");
        assert_eq!(trace.canonical_text(), deepest);
        let refusal = Trace::parse(&holding(json::MAX_DEPTH + 1)).expect_err("one past it");
        assert!(
            refusal.reason().contains("nested deeper than"),
            "{}",
            refusal.reason()
        );
    }

    /// Each change of one member of a trace it first reads is refused, by
    /// name.
    #[test]
    fn a_trace_that_is_not_of_its_shape_is_refused_by_name() {
        let refused = |text: String| match Trace::parse(&text) {
            Ok(trace) => panic!("read {trace:?} from {text}"),
            Err(refusal) => refusal.reason().to_string(),
        };
        let changed = |from: &str, to: &str| {
            assert!(ONE_INPUT.contains(from), "{from}");
            ONE_INPUT.replacen(from, to, 1)
        };
        for (text, expected) in [
            (
                changed("sce-test-trace.v1", "sce-test-trace.v2"),
                "schema is not sce-test-trace.v1",
            ),
            (changed("\"500\"", "500"), "the instant of input 0"),
            (changed("\"500\"", "\"0500\""), "the instant of input 0"),
            (changed("\"500\"", "\"-5\""), "the instant of input 0"),
            (
                changed("\"500\"", "\"9223372036854775808\""),
                "past the microseconds",
            ),
            (
                changed("\"port\":\"sut\"", "\"port\":\"\""),
                "the port of input 0",
            ),
            (
                changed("\"type\"", "\"kind\""),
                "input 0 has no member 'kind'",
            ),
            (
                changed(",\"suite\":\"runtime_suite\"", ""),
                "the trace has no 'suite'",
            ),
            (changed("{\"inputs\"", "{ \"inputs\""), "one canonical text"),
            (changed("[{", "{"), "not JSON"),
            (
                changed(
                    "\"value\":{\"code\":\"0\",\"job\":\"7\"}",
                    "\"octets\":\"0A\",\"value\":{\"code\":\"0\",\"job\":\"7\"}",
                ),
                "input 0 holds both a 'value' and 'octets'",
            ),
            (
                changed(",\"value\":{\"code\":\"0\",\"job\":\"7\"}", ""),
                "input 0 holds neither a 'value' nor 'octets'",
            ),
            (
                changed(
                    "\"value\":{\"code\":\"0\",\"job\":\"7\"}",
                    "\"octets\":\"0a\"",
                ),
                "the octets of input 0 are not octets",
            ),
            (
                changed(
                    "\"value\":{\"code\":\"0\",\"job\":\"7\"}",
                    "\"octets\":\"0A1\"",
                ),
                "the octets of input 0 are not octets",
            ),
            (
                changed("\"schema\"", "\"outputs\":{},\"schema\""),
                "the trace's outputs are not an array",
            ),
        ] {
            let reason = refused(text);
            assert!(reason.contains(expected), "{expected}: {reason}");
        }
        let out_of_order = concat!(
            "{\"inputs\":[{\"at\":\"5\",\"port\":\"sut\",\"type\":\"t\",\"value\":{}},",
            "{\"at\":\"4\",\"port\":\"sut\",\"type\":\"t\",\"value\":{}}],",
            "\"schema\":\"sce-test-trace.v1\",\"suite\":\"s\",\"test_case\":\"c\"}"
        );
        assert!(
            refused(out_of_order.to_string()).contains("input 1, at 4, comes after an input at 5")
        );
        let outputs_out_of_order = concat!(
            "{\"inputs\":[],\"outputs\":[{\"at\":\"5\",\"port\":\"sut\",\"type\":\"t\",",
            "\"value\":{}},{\"at\":\"4\",\"port\":\"sut\",\"type\":\"t\",\"value\":{}}],",
            "\"schema\":\"sce-test-trace.v1\",\"suite\":\"s\",\"test_case\":\"c\"}"
        );
        assert!(refused(outputs_out_of_order.to_string())
            .contains("output 1, at 4, comes after an output at 5: the outputs stand"));
    }

    /// docs/adr/0102, section 2.1: a message of a codec type holds its octets,
    /// upper-case hex of two digits each and the empty text for none, and a
    /// recorder's outputs follow the inputs; both read back from the text
    /// they are written as.
    #[test]
    fn octets_and_outputs_are_read_from_their_canonical_text_and_written_back() {
        let text = concat!(
            "{\"inputs\":[{\"at\":\"0\",\"octets\":\"00FF0A\",\"port\":\"sut\",",
            "\"type\":\"frame\"},{\"at\":\"0\",\"octets\":\"\",\"port\":\"sut\",",
            "\"type\":\"frame\"}],\"outputs\":[{\"at\":\"250\",\"octets\":\"7F\",",
            "\"port\":\"sut\",\"type\":\"frame\"},{\"at\":\"250\",\"port\":\"sut\",",
            "\"type\":\"job_request\",\"value\":{\"job\":\"7\"}}],",
            "\"schema\":\"sce-test-trace.v1\",\"suite\":\"s\",\"test_case\":\"c\"}"
        );
        let trace = Trace::parse(text).expect("a canonical trace");
        let message = |at: i64, message_type: &str, payload: TracePayload| TraceMessage {
            at,
            port: "sut".to_string(),
            message_type: message_type.to_string(),
            payload,
        };
        assert_eq!(
            trace.inputs,
            [
                message(0, "frame", TracePayload::Octets(vec![0x00, 0xff, 0x0a])),
                message(0, "frame", TracePayload::Octets(Vec::new())),
            ]
        );
        assert_eq!(
            trace.outputs,
            Some(vec![
                message(250, "frame", TracePayload::Octets(vec![0x7f])),
                message(
                    250,
                    "job_request",
                    TracePayload::Value(canonical::record([(
                        "job",
                        Some(canonical::integer(7_u32))
                    )]))
                ),
            ])
        );
        assert_eq!(trace.canonical_text(), text);
    }

    /// The value of a message of an event schema is read; its octets are
    /// refused, naming the type, since only a codec type crosses as octets.
    #[test]
    fn the_octets_of_a_type_that_is_no_codec_are_refused_by_name() {
        let value = Value::Text("x".to_string());
        assert_eq!(
            TracePayload::Value(value.clone()).value_of("job_reply"),
            Ok(&value)
        );
        assert_eq!(
            TracePayload::Octets(vec![1]).value_of("job_reply"),
            Err(TraceRefusal::new(
                "'job_reply' is no codec type, and only a message of a codec type is given as \
                 its octets"
            ))
        );
        assert_eq!(
            TraceRefusal::not_an_output("sut", "job_reply", &["sut"]).reason(),
            "'job_reply' is not on the `out` list of the type of the system port 'sut'"
        );
        assert_eq!(
            TraceRefusal::not_an_output("oracle", "job_reply", &["sut"]).reason(),
            "'oracle' is not a system port of the test case's configuration"
        );
    }

    /// A number past the range of a double has no canonical text, so a trace
    /// whose value holds one is refused as not written in it, not a panic of
    /// the reader. The twin of the Kotlin case of the same name.
    #[test]
    fn a_trace_whose_value_holds_a_number_past_a_double_is_refused() {
        let from = "{\"code\":\"0\",\"job\":\"7\"}";
        assert!(ONE_INPUT.contains(from), "{from}");
        let text = ONE_INPUT.replacen(from, "1e400", 1);
        let refused = Trace::parse(&text).expect_err("a value with no canonical text");
        assert_eq!(
            refused.reason(),
            "the trace is not written in its one canonical text, the JSON Canonicalization Scheme"
        );
    }

    /// An input on a port the configuration does not have, or of a type its
    /// port does not take, is refused, naming which.
    #[test]
    fn an_input_the_configuration_does_not_take_is_refused_by_name() {
        assert_eq!(
            TraceRefusal::not_an_input("sut", "job_request", &["sut"]).reason(),
            "'job_request' is not on the `in` list of the type of the system port 'sut'"
        );
        assert_eq!(
            TraceRefusal::not_an_input("oracle", "job_reply", &["sut"]).reason(),
            "'oracle' is not a system port of the test case's configuration"
        );
        let trace = Trace::parse(ONE_INPUT).expect("a canonical trace");
        let refused = TraceAdapter::replaying(&trace, no_inputs).expect_err("no system port");
        assert_eq!(
            refused.reason(),
            "input 0, at 500: 'sut' is not a system port of the test case's configuration"
        );
    }
}
