// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The recorder of a run (docs/adr/0102, section 3; docs/SCE_TTCN3_LANE.md
//! §4): a system adapter that wraps another and records what crosses the
//! system adapter, the boundary TRI places, as a trace of the test case,
//! `inputs` and `outputs` (`schemas/sce-test-trace.v1.schema.json`), which
//! either executor replays.
//!
//! - An input is recorded at the instant the run takes it, `NOW` of
//!   docs/SCE_TEST_PROFILE.md §12.4 step 1, on the system port it arrives on:
//!   the octets of a codec type, and the value of an event schema in its
//!   canonical form. A value of a codec type is recorded as the octets the
//!   codec door encodes it to, which is how it crosses (docs/adr/0102, section
//!   2.2); a value the door refuses is recorded as its value, and the run ends
//!   on it with `error`. The octets of an input are recorded before anything
//!   reads them, so those no codec reads are recorded as any others, and the
//!   replay meets the same refusal at the same instant.
//! - An output is recorded at the instant it is sent, as it crossed: the
//!   octets the door encoded a message of a codec type to, the value of one of
//!   an event schema.
//!
//! An input the run never takes, one due after the test case ended, is not
//! recorded: it never crossed. One the adapter hands the run at the instant a
//! dynamic error ends it is recorded, since it crossed, though the end stops
//! its delivery (docs/adr/0102, section 2.3); its replay ends the same way.

use std::sync::{Arc, Mutex, PoisonError};

use super::crossing::{Codecs, Crossing};
use super::port::Instant;
use super::run::SystemAdapter;
use super::trace::{Trace, TraceMessage, TracePayload};

/// What a recorder saw cross the system adapter of one run, each list in the
/// order its messages crossed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recorded {
    /// The inputs the run took.
    pub inputs: Vec<TraceMessage>,
    /// The outputs the run sent.
    pub outputs: Vec<TraceMessage>,
}

impl Recorded {
    /// The record as the trace of the test case `test_case` of the suite
    /// `suite`, its outputs given, none where the run sent none.
    pub fn trace(&self, suite: &str, test_case: &str) -> Trace {
        Trace {
            suite: suite.to_string(),
            test_case: test_case.to_string(),
            inputs: self.inputs.clone(),
            outputs: Some(self.outputs.clone()),
        }
    }
}

/// The record of a run, shared with the caller while the run owns the
/// adapter.
pub type Record = Arc<Mutex<Recorded>>;

/// A system adapter that records what crosses another (the module's
/// documentation): the trace player, or a live adapter of a consumer.
pub struct RecordingAdapter {
    inner: Box<dyn SystemAdapter>,
    codecs: Codecs,
    record: Record,
}

impl RecordingAdapter {
    /// The recorder of `inner`, the codec types of whose run are encoded by
    /// `codecs`, the codec door of the test case's configuration.
    pub fn wrapping(inner: Box<dyn SystemAdapter>, codecs: Codecs) -> Self {
        RecordingAdapter {
            inner,
            codecs,
            record: Record::default(),
        }
    }

    /// What the recorder sees cross: a handle that outlives the run, which
    /// owns the adapter.
    pub fn record(&self) -> Record {
        Arc::clone(&self.record)
    }

    /// `crossing` on the system port `port` at `at`, as the trace holds it.
    fn message(&self, at: Instant, port: &str, crossing: &Crossing) -> TraceMessage {
        let (message_type, payload) = match crossing {
            Crossing::Octets { type_name, octets } => {
                (type_name.clone(), TracePayload::Octets(octets.clone()))
            }
            Crossing::Value(message) => {
                let payload = match (self.codecs.encode)(message) {
                    Some(Ok(octets)) => TracePayload::Octets(octets),
                    Some(Err(_)) | None => TracePayload::Value(message.canonical_value()),
                };
                (message.type_name().to_string(), payload)
            }
        };
        TraceMessage {
            at,
            port: port.to_string(),
            message_type,
            payload,
        }
    }
}

impl SystemAdapter for RecordingAdapter {
    fn send(&mut self, system_port: &str, crossing: &Crossing, now: Instant) {
        let sent = self.message(now, system_port, crossing);
        self.record
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .outputs
            .push(sent);
        self.inner.send(system_port, crossing, now);
    }

    fn next_input(&self) -> Option<Instant> {
        self.inner.next_input()
    }

    fn take_inputs_due(&mut self, now: Instant) -> Vec<(String, Crossing)> {
        let due = self.inner.take_inputs_due(now);
        let taken: Vec<TraceMessage> = due
            .iter()
            .map(|(port, crossing)| self.message(now, port, crossing))
            .collect();
        self.record
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .inputs
            .extend(taken);
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Value;
    use crate::test::{CodecRefusal, Message};

    /// The canonical form of a count, as a test log writes an integer.
    fn count(value: &u32) -> Value {
        Value::Text(value.to_string())
    }

    /// A message of the event schema `reading`.
    fn reading(value: u32) -> Message {
        Message::new("reading", value, "reading", count)
    }

    /// A message of the codec type `frame`, by the value of its view.
    fn frame(value: u32) -> Message {
        Message::new("frame", value, "frame", count)
    }

    /// The decode of the door below, which the recorder never asks.
    fn decode(_type_name: &str, _octets: &[u8]) -> Option<Result<Message, CodecRefusal>> {
        None
    }

    /// The door of a configuration whose one codec type is `frame`, a byte:
    /// a value past a byte is refused.
    fn encode(message: &Message) -> Option<Result<Vec<u8>, CodecRefusal>> {
        if message.type_name() != "frame" {
            return None;
        }
        let value = *message.value_as::<u32>()?;
        Some(
            u8::try_from(value)
                .map(|octet| vec![octet])
                .map_err(|_| format!("{value} is past a byte")),
        )
    }

    const DOOR: Codecs = Codecs { decode, encode };

    /// The adapter the recorder wraps: it hands the run `inputs` at their
    /// instants and keeps what it is sent.
    struct Played {
        inputs: Vec<(Instant, String, Crossing)>,
        sent: Arc<Mutex<Vec<String>>>,
    }

    impl SystemAdapter for Played {
        fn send(&mut self, system_port: &str, crossing: &Crossing, _now: Instant) {
            self.sent
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(format!("{system_port} {}", crossing.type_name()));
        }

        fn next_input(&self) -> Option<Instant> {
            self.inputs.first().map(|(at, _, _)| *at)
        }

        fn take_inputs_due(&mut self, now: Instant) -> Vec<(String, Crossing)> {
            let due = self
                .inputs
                .iter()
                .take_while(|(at, _, _)| *at <= now)
                .count();
            self.inputs
                .drain(..due)
                .map(|(_, port, crossing)| (port, crossing))
                .collect()
        }
    }

    fn message(at: Instant, port: &str, message_type: &str, payload: TracePayload) -> TraceMessage {
        TraceMessage {
            at,
            port: port.to_string(),
            message_type: message_type.to_string(),
            payload,
        }
    }

    /// docs/adr/0102, section 3: the recorder hands the run what the adapter
    /// it wraps gives, at the instant the run takes it, and records it as it
    /// crossed: the value of an event schema, the octets of a codec type, a
    /// value of a codec type as the octets its door encodes it to, and a
    /// value the door refuses as its value. What the run sends reaches the
    /// wrapped adapter and is recorded as it crossed.
    #[test]
    fn a_recorder_records_what_crosses_as_it_crossed() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let played = Played {
            inputs: vec![
                (5, "sut".to_string(), Crossing::Value(reading(3))),
                (
                    5,
                    "sut".to_string(),
                    Crossing::Octets {
                        type_name: "frame".to_string(),
                        octets: vec![0xAA, 0xBB],
                    },
                ),
                (9, "sut".to_string(), Crossing::Value(frame(7))),
                (9, "sut".to_string(), Crossing::Value(frame(300))),
            ],
            sent: Arc::clone(&sent),
        };
        let mut recorder = RecordingAdapter::wrapping(Box::new(played), DOOR);
        let record = recorder.record();
        assert_eq!(recorder.next_input(), Some(5));
        let first = recorder.take_inputs_due(6);
        assert_eq!(first.len(), 2, "both inputs due by 6 are handed on");
        assert_eq!(recorder.next_input(), Some(9));
        recorder.send(
            "sut",
            &Crossing::Octets {
                type_name: "frame".to_string(),
                octets: vec![0x01],
            },
            7,
        );
        recorder.send("other", &Crossing::Value(reading(4)), 8);
        assert_eq!(recorder.take_inputs_due(9).len(), 2);
        assert_eq!(recorder.next_input(), None);
        assert_eq!(
            *sent.lock().unwrap_or_else(PoisonError::into_inner),
            ["sut frame", "other reading"],
            "each send reaches the wrapped adapter"
        );
        let recorded = record
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        assert_eq!(
            recorded.inputs,
            [
                message(6, "sut", "reading", TracePayload::Value(count(&3))),
                message(6, "sut", "frame", TracePayload::Octets(vec![0xAA, 0xBB])),
                message(9, "sut", "frame", TracePayload::Octets(vec![7])),
                message(9, "sut", "frame", TracePayload::Value(count(&300))),
            ]
        );
        assert_eq!(
            recorded.outputs,
            [
                message(7, "sut", "frame", TracePayload::Octets(vec![0x01])),
                message(8, "other", "reading", TracePayload::Value(count(&4))),
            ]
        );
        let trace = recorded.trace("suite", "case");
        assert_eq!(trace.outputs.as_deref(), Some(recorded.outputs.as_slice()));
        assert_eq!(
            Trace::parse(&trace.canonical_text()),
            Ok(trace),
            "a record is a trace its reader reads back"
        );
    }

    /// A run that crosses nothing is recorded as a trace with no input and no
    /// output, which says no output was sent.
    #[test]
    fn a_run_that_crosses_nothing_records_empty_lists() {
        let trace = Recorded::default().trace("suite", "case");
        assert!(trace.inputs.is_empty());
        assert_eq!(trace.outputs, Some(Vec::new()));
        assert!(trace.canonical_text().contains("\"outputs\":[]"));
    }
}
