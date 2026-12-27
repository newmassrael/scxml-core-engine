// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The observed run: what was seen of a chart at its boundary, the one JSON
//! record in which a host, a log or a person states a run seen from outside
//! (docs/adr/0190, D1), so one judge, `sce-codegen formal traces`, can decide
//! whether some behaviour of the document's model makes exactly what was seen.
//!
//! A run is a sequence of observations, in the order they were seen, each of
//! one kind:
//!
//! | Kind | What it says |
//! |---|---|
//! | `receive` | `event`, the event the chart was given from outside; `data`, its data |
//! | `call` | `name`, the operation an `<sce:action>` called; `arguments`; `result`, what it answered |
//! | `send` | `event`, the event the chart sent out of its session; `data`, its data |
//!
//! Each may carry `at`, the milliseconds from the start of the session to
//! the moment it was seen; the times of one run never go back. `data` and
//! `arguments` are absent where there are none, and `result` is absent where the
//! call answered nothing. An event's `data` is one value (docs/adr/0190, the
//! amendment of 2026-12-09): the object of a record's fields, or any other
//! value the model's type of the event's data reads; a call's `arguments` are
//! the fields of a record.
//!
//! What a run does not say is what no one at the boundary sees: the
//! interpreter's steps, the delayed sends that come due and the internal
//! events. The judge chooses them (docs/adr/0190, D2). That is the difference
//! from the run trace ([`crate::run_trace`]), which a lane's trace port writes
//! from inside and which leaves nothing unsaid (D7).
//!
//! An observation says the fields its kind must say and none its kind does not
//! have, and the reader refuses a field it does not know, so a field a recorder
//! adds is never silently dropped. The form is described by
//! `schemas/sce-observed-run.v1.schema.json`; [`ObservedRun::to_json`] is the
//! writer of reference.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

pub use crate::history_common::HistoryError as ObservedError;

/// The surface's stability (docs/adr/0190, D7; `SCE_WIRE_CONTRACTS.md`), which the
/// header of `schemas/sce-observed-run.v1.schema.json` repeats.
pub const OBSERVED_RUN_SCHEMA_STATUS: &str = "pre-release";

/// What an observed run names itself.
pub const RECORD: &str = "sce-observed-run";

/// The version of the form this module reads and writes.
pub const VERSION: u64 = 1;

/// Every kind of observation the form has.
pub const KINDS: &[&str] = &["receive", "call", "send"];

/// The fields of one call's arguments, by name.
pub type Fields = Map<String, Value>;

/// What one observation saw.
#[derive(Debug, Clone, PartialEq)]
pub enum Observed {
    /// An event the chart was given from outside.
    Receive {
        /// Its name, as `_event.name` holds it once it is taken.
        event: String,
        /// Its data, one value, or none where it carries none.
        data: Option<Value>,
    },
    /// A call the chart made of its host.
    Call {
        /// The operation an `<sce:action>` names.
        name: String,
        /// Its arguments by their names, or none where it has none.
        arguments: Option<Fields>,
        /// What the call answered, where it answered.
        result: Option<Value>,
    },
    /// An event the chart sent out of its session.
    Send {
        /// Its name.
        event: String,
        /// Its data, one value, or none where it carries none.
        data: Option<Value>,
    },
}

impl Observed {
    /// The observation's kind, as the form names it.
    pub fn kind(&self) -> &'static str {
        match self {
            Observed::Receive { .. } => "receive",
            Observed::Call { .. } => "call",
            Observed::Send { .. } => "send",
        }
    }

    /// The name the observation is of: the event's, or the operation's.
    pub fn named(&self) -> &str {
        match self {
            Observed::Receive { event, .. } | Observed::Send { event, .. } => event,
            Observed::Call { name, .. } => name,
        }
    }
}

/// One observation and the moment it was made at, where it states one.
#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    pub observed: Observed,
    /// The milliseconds from the start of the session.
    pub at: Option<u64>,
}

/// One run of one chart as it was seen from outside.
#[derive(Debug, Clone, PartialEq)]
pub struct ObservedRun {
    /// Who observed it: a host, a lane, a log, or a person who wrote it.
    pub observer: String,
    /// What was seen, in the order it was seen.
    pub observations: Vec<Observation>,
}

/// The fields each kind of observation may say, in the order the form lists
/// them, `kind` aside.
pub fn fields_of(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "receive" | "send" => Some(&["event", "data", "at"]),
        "call" => Some(&["name", "arguments", "result", "at"]),
        _ => None,
    }
}

/// The field each kind of observation must say.
fn named_by(kind: &str) -> &'static str {
    match kind {
        "call" => "name",
        _ => "event",
    }
}

// ─────────────────────────────── The JSON form ───────────────────────────────

/// The record as it sits in a file. Unknown fields are refused.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RunDocument {
    record: String,
    v: u64,
    observer: String,
    observations: Vec<ObservationWire>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum KindWire {
    Receive,
    Call,
    Send,
}

/// One observation. Which fields it carries is its kind's; a field that is
/// present is never `null`, but for a call's `result`, which a call may
/// answer.
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct ObservationWire {
    kind: KindWire,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    event: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    name: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    data: Option<Value>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    arguments: Option<Fields>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    result: Option<Value>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    at: Option<u64>,
}

/// A field that is present: `Some` of what it holds, read as its type, so
/// a `null` is refused where the type has none and kept where it is a value.
fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

impl ObservationWire {
    fn kind_name(&self) -> &'static str {
        match self.kind {
            KindWire::Receive => "receive",
            KindWire::Call => "call",
            KindWire::Send => "send",
        }
    }

    /// The fields this observation carries, `kind` aside.
    fn carried(&self) -> Vec<&'static str> {
        [
            ("event", self.event.is_some()),
            ("name", self.name.is_some()),
            ("data", self.data.is_some()),
            ("arguments", self.arguments.is_some()),
            ("result", self.result.is_some()),
            ("at", self.at.is_some()),
        ]
        .into_iter()
        .filter_map(|(field, held)| held.then_some(field))
        .collect()
    }

    fn observed(self, place: usize) -> Result<Observation, ObservedError> {
        let kind = self.kind_name();
        let refuse =
            |reason: String| ObservedError(format!("observations[{place}] ({kind}): {reason}"));
        let may = fields_of(kind).expect("every kind of the wire is a kind of the form");
        let carried = self.carried();
        let must = named_by(kind);
        if !carried.contains(&must) {
            return Err(refuse(format!(
                "`{must}` is unsaid, and an observation that does not say what it is of \
                 says nothing"
            )));
        }
        if let Some(extra) = carried.iter().find(|field| !may.contains(*field)) {
            return Err(refuse(format!("`{extra}` is no field of this kind")));
        }
        let fields = |field: &str, held: Option<Fields>| -> Result<Option<Fields>, ObservedError> {
            if held
                .as_ref()
                .is_some_and(|held| held.keys().any(String::is_empty))
            {
                return Err(refuse(format!("`{field}` names a field by an empty name")));
            }
            Ok(held)
        };
        // An event's data is one value: `null` is none, which an event that
        // carries no data says by leaving `data` out, and the fields of an
        // object are named.
        let data = |held: Option<Value>| -> Result<Option<Value>, ObservedError> {
            match held {
                Some(Value::Null) => Err(refuse(
                    "`data` is null, and an event that carries no data leaves `data` out"
                        .to_string(),
                )),
                Some(Value::Object(record)) => Ok(fields("data", Some(record))?.map(Value::Object)),
                other => Ok(other),
            }
        };
        let event = |name: Option<String>| -> Result<String, ObservedError> {
            let name = name.unwrap_or_default();
            if name.is_empty() || name.split('.').any(str::is_empty) {
                return Err(refuse(format!(
                    "`event` {name:?} is no event name: its tokens are separated by `.`, none empty"
                )));
            }
            Ok(name)
        };
        let observed = match self.kind {
            KindWire::Receive => Observed::Receive {
                event: event(self.event)?,
                data: data(self.data)?,
            },
            KindWire::Send => Observed::Send {
                event: event(self.event)?,
                data: data(self.data)?,
            },
            KindWire::Call => {
                let name = self.name.unwrap_or_default();
                if name.is_empty() {
                    return Err(refuse("`name` names no operation".to_string()));
                }
                Observed::Call {
                    name,
                    arguments: fields("arguments", self.arguments)?,
                    result: self.result,
                }
            }
        };
        Ok(Observation {
            observed,
            at: self.at,
        })
    }

    fn of(observation: &Observation) -> Self {
        let mut wire = ObservationWire {
            kind: KindWire::Receive,
            event: None,
            name: None,
            data: None,
            arguments: None,
            result: None,
            at: observation.at,
        };
        match &observation.observed {
            Observed::Receive { event, data } => {
                wire.event = Some(event.clone());
                wire.data = data.clone();
            }
            Observed::Send { event, data } => {
                wire.kind = KindWire::Send;
                wire.event = Some(event.clone());
                wire.data = data.clone();
            }
            Observed::Call {
                name,
                arguments,
                result,
            } => {
                wire.kind = KindWire::Call;
                wire.name = Some(name.clone());
                wire.arguments = arguments.clone();
                wire.result = result.clone();
            }
        }
        wire
    }
}

impl ObservedRun {
    /// Read a run from its JSON form.
    ///
    /// Refuses a document that is not JSON, names itself otherwise or another
    /// version, has a field this form does not, or an observation that does not
    /// say what it is of or says a field its kind has not; an observer of no
    /// name, a run of no observation, which shows nothing, an event name with an
    /// empty token, an operation of no name, a field of data or arguments of no
    /// name, a `null` where a value is due, and a time before the one ahead of it.
    pub fn from_json(text: &str) -> Result<ObservedRun, ObservedError> {
        let document: RunDocument = serde_json::from_str(text)
            .map_err(|e| ObservedError(format!("not an observed run: {e}")))?;
        if document.record != RECORD {
            return Err(ObservedError(format!(
                "the record names itself {:?}, and an observed run names itself {RECORD:?}",
                document.record
            )));
        }
        if document.v != VERSION {
            return Err(ObservedError(format!(
                "version {} is not the version this reader reads ({VERSION})",
                document.v
            )));
        }
        if document.observer.is_empty() {
            return Err(ObservedError(
                "an observed run names who observed it".to_string(),
            ));
        }
        if document.observations.is_empty() {
            return Err(ObservedError(
                "an observed run of no observation shows nothing".to_string(),
            ));
        }
        let observations = document
            .observations
            .into_iter()
            .enumerate()
            .map(|(place, wire)| wire.observed(place))
            .collect::<Result<Vec<Observation>, ObservedError>>()?;
        let mut latest: Option<(usize, u64)> = None;
        for (place, observation) in observations.iter().enumerate() {
            let Some(at) = observation.at else {
                continue;
            };
            if let Some((before, then)) = latest.filter(|(_, then)| at < *then) {
                return Err(ObservedError(format!(
                    "observations[{place}] is at {at} ms, before observations[{before}] at {then} ms: \
                     the times of a run never go back"
                )));
            }
            latest = Some((place, at));
        }
        Ok(ObservedRun {
            observer: document.observer,
            observations,
        })
    }

    /// Write the run in its JSON form, as [`ObservedRun::from_json`] reads it.
    pub fn to_json(&self) -> String {
        let document = RunDocument {
            record: RECORD.to_string(),
            v: VERSION,
            observer: self.observer.clone(),
            observations: self.observations.iter().map(ObservationWire::of).collect(),
        };
        serde_json::to_string_pretty(&document).expect("an observed run serialises")
    }

    /// Whether any observation states the moment it was made at.
    pub fn timed(&self) -> bool {
        self.observations
            .iter()
            .any(|observation| observation.at.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SCHEMA: &str = include_str!("../../../../schemas/sce-observed-run.v1.schema.json");

    /// A run of every kind and every field.
    fn full() -> Value {
        json!({
            "record": "sce-observed-run",
            "v": 1,
            "observer": "host",
            "observations": [
                {"kind": "call", "name": "open", "at": 0},
                {"kind": "receive", "event": "order.placed", "data": {"count": 2, "note": "two"}, "at": 120},
                {"kind": "call", "name": "reserve", "arguments": {"count": 2}, "result": true, "at": 120},
                {"kind": "call", "name": "log", "result": null, "at": 130},
                {"kind": "send", "event": "order.accepted", "data": {"count": 2}, "at": 130},
                {"kind": "receive", "event": "close"}
            ]
        })
    }

    fn refused(document: &Value) -> String {
        ObservedRun::from_json(&document.to_string())
            .expect_err("the reader refuses this run")
            .to_string()
    }

    fn validator() -> jsonschema::JSONSchema {
        let schema: Value = serde_json::from_str(SCHEMA).expect("the schema is JSON");
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the observed run schema compiles")
    }

    /// Turns red if a field of a kind is dropped, or another kind's field
    /// taken, on the way through the form, or a result of `null` is lost.
    #[test]
    fn each_kind_reads_with_what_it_says() {
        let read = ObservedRun::from_json(&full().to_string()).expect("every kind reads");
        let kinds: Vec<&str> = read
            .observations
            .iter()
            .map(|observation| observation.observed.kind())
            .collect();
        assert_eq!(
            kinds,
            ["call", "receive", "call", "call", "send", "receive"]
        );
        assert_eq!(
            read.observations[2].observed,
            Observed::Call {
                name: "reserve".to_string(),
                arguments: json!({"count": 2}).as_object().cloned(),
                result: Some(Value::Bool(true)),
            }
        );
        assert_eq!(
            read.observations[3].observed,
            Observed::Call {
                name: "log".to_string(),
                arguments: None,
                result: Some(Value::Null),
            },
            "a call that answered null answered"
        );
        assert_eq!(read.observations[1].at, Some(120));
        assert_eq!(read.observations[5].at, None);
        assert!(read.timed());
        let again = ObservedRun::from_json(&read.to_json()).expect("what is written reads");
        assert_eq!(again, read, "a written run reads back the same");
    }

    /// Turns red if an observation that does not say what it is of, or says
    /// a field of another kind, is read.
    #[test]
    fn an_observation_says_what_it_is_of_and_no_field_of_another_kind() {
        let mut run = full();
        run["observations"][0] = json!({"kind": "call", "at": 0});
        assert!(refused(&run).contains("observations[0] (call): `name` is unsaid"));
        let mut run = full();
        run["observations"][1] = json!({"kind": "receive", "data": {}});
        assert!(refused(&run).contains("observations[1] (receive): `event` is unsaid"));
        let mut run = full();
        run["observations"][1]["name"] = json!("x");
        assert!(
            refused(&run).contains("observations[1] (receive): `name` is no field of this kind")
        );
        let mut run = full();
        run["observations"][4]["result"] = json!(1);
        assert!(refused(&run).contains("observations[4] (send): `result` is no field of this kind"));
        let mut run = full();
        run["observations"][2]["data"] = json!({"count": 2});
        assert!(refused(&run).contains("observations[2] (call): `data` is no field of this kind"));
    }

    /// Turns red if a time before the one ahead of it is read, or two
    /// observations at one moment are refused.
    #[test]
    fn the_times_of_a_run_never_go_back() {
        let mut run = full();
        run["observations"][3]["at"] = json!(100);
        assert!(refused(&run)
            .contains("observations[3] is at 100 ms, before observations[2] at 120 ms"));
        let mut run = full();
        run["observations"][3]["at"] = json!(120);
        assert!(ObservedRun::from_json(&run.to_string()).is_ok());
    }

    #[test]
    fn the_reader_refuses_what_is_not_the_form() {
        assert!(ObservedRun::from_json("not json")
            .expect_err("no JSON")
            .to_string()
            .contains("not an observed run"));
        for (change, refusal) in [
            (
                json!({"record": "sce-run-trace"}),
                "names itself \"sce-run-trace\"",
            ),
            (json!({"v": 2}), "is not the version this reader reads (1)"),
            (json!({"observer": ""}), "names who observed it"),
            (
                json!({"observations": []}),
                "of no observation shows nothing",
            ),
            (json!({"note": "x"}), "not an observed run"),
        ] {
            let mut run = full();
            for (key, value) in change.as_object().expect("a change is an object") {
                run[key.as_str()] = value.clone();
            }
            let found = refused(&run);
            assert!(found.contains(refusal), "{found}");
        }
        for (place, field, value, refusal) in [
            (1, "event", json!("a..b"), "is no event name"),
            (0, "name", json!(""), "names no operation"),
            (1, "data", json!(null), "`data` is null"),
            (1, "data", json!({"": 1}), "names a field by an empty name"),
            (0, "at", json!(-1), "not an observed run"),
            (0, "kind", json!("pause"), "not an observed run"),
        ] {
            let mut run = full();
            run["observations"][place][field] = value;
            let found = refused(&run);
            assert!(found.contains(refusal), "{field}: {found}");
        }
    }

    /// docs/adr/0190, the amendment of 2026-12-09: an event's data is one
    /// value, the object of a record's fields or any other value, read and
    /// written back as it is, sent or received alike, and an instance of the
    /// schema. Turns red if a value that is no object is refused or changed on
    /// the way through the form or by the schema, or a `null` is taken for one.
    #[test]
    fn an_events_data_is_one_value() {
        let validator = validator();
        for data in [
            json!(7),
            json!(true),
            json!("A1"),
            json!([1, 2]),
            json!({"count": 2}),
        ] {
            let mut sent = full();
            sent["observations"][4]["data"] = data.clone();
            let read = ObservedRun::from_json(&sent.to_string()).expect("one value reads");
            assert_eq!(
                read.observations[4].observed,
                Observed::Send {
                    event: "order.accepted".to_string(),
                    data: Some(data.clone()),
                }
            );
            let again = ObservedRun::from_json(&read.to_json()).expect("what is written reads");
            assert_eq!(again, read, "{data}");
            assert!(validator.validate(&sent).is_ok(), "{data}");
            let mut received = full();
            received["observations"][1]["data"] = data.clone();
            assert!(
                ObservedRun::from_json(&received.to_string()).is_ok(),
                "{data}"
            );
            assert!(validator.validate(&received).is_ok(), "{data}");
        }
        let mut run = full();
        run["observations"][4]["data"] = Value::Null;
        assert!(refused(&run).contains("observations[4] (send): `data` is null"));
        assert!(validator.validate(&run).is_err());
    }

    /// Every record the reader reads, and the writer writes, is an instance of
    /// the wire schema.
    #[test]
    fn every_observed_run_the_reader_reads_validates_against_the_wire_schema() {
        let validator = validator();
        let written: Value = serde_json::from_str(
            &ObservedRun::from_json(&full().to_string())
                .expect("the record reads")
                .to_json(),
        )
        .expect("what is written is JSON");
        for instance in [full(), written] {
            let problems: Vec<String> = match validator.validate(&instance) {
                Ok(()) => Vec::new(),
                Err(errors) => errors.map(|e| e.to_string()).collect(),
            };
            assert!(problems.is_empty(), "{problems:?}\n{instance}");
        }
    }

    /// Each change of one field of a valid record that the reader refuses, the
    /// schema refuses too.
    #[test]
    fn the_observed_run_schema_rejects_what_the_reader_refuses() {
        type Mutation = (&'static str, fn(&mut Value));
        let validator = validator();
        let valid = full();
        assert!(
            validator.validate(&valid).is_ok(),
            "the control record must be valid, or a refusal below shows nothing"
        );
        assert!(ObservedRun::from_json(&valid.to_string()).is_ok());
        let cases: [Mutation; 9] = [
            ("a record of another name", |run| {
                run["record"] = json!("sce-observation-trace");
            }),
            ("another version", |run| run["v"] = json!(2)),
            ("no observation", |run| run["observations"] = json!([])),
            ("a call of no name", |run| {
                run["observations"][0]
                    .as_object_mut()
                    .expect("an observation is an object")
                    .remove("name");
            }),
            ("a field of another kind", |run| {
                run["observations"][1]["arguments"] = json!({});
            }),
            ("an event name with an empty token", |run| {
                run["observations"][1]["event"] = json!("order..placed");
            }),
            ("data that is null", |run| {
                run["observations"][1]["data"] = Value::Null;
            }),
            ("a time before the start", |run| {
                run["observations"][0]["at"] = json!(-5)
            }),
            ("a member the record does not have", |run| {
                run["generator"] = json!("e".repeat(64));
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(
                validator.validate(&changed).is_err(),
                "{case} must be refused by the schema"
            );
            assert!(
                ObservedRun::from_json(&changed.to_string()).is_err(),
                "{case} must be refused by the reader"
            );
        }
    }

    #[test]
    fn the_status_of_the_surface_is_the_schemas() {
        let schema: Value = serde_json::from_str(SCHEMA).expect("the schema is JSON");
        assert_eq!(
            schema["x-sce-schema-status"],
            Value::from(OBSERVED_RUN_SCHEMA_STATUS)
        );
    }
}
