// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The event run (docs/adr/0211, D8): a run of code that is no document's, as
//! the events its recorder kept, which `sce-codegen formal traces` judges a
//! behaviour of a model a person wrote, through the map module a traces
//! manifest's `events` entry names (`formal::traces::events`).
//!
//! A run is a file of JSON Lines. The first line is its header, `v`, the
//! version of the form, `lost`, how many events the recorder could not keep,
//! and perhaps `constants`, what the recorder knew before the run started, by
//! the names of constants of the model. Every other line is one event: an
//! object with `event`, its kind, and whatever fields the kind has. The places
//! of a run count its events from 0, the header left out.
//!
//! A value is a text, an integer TLC holds, a boolean, a list or an object of
//! values, and the judge writes each into the trace module by its structure
//! ([`EventValue::tla`]): an object as a record, a list as a sequence. So a key
//! is an identifier of TLA+ and no word TLA+ keeps, a text is of printable
//! ASCII, the characters a module of TLA+ is written in, and a number is
//! whole, of 32 bits signed and written with no fraction and no exponent. `null` is no
//! value: a field that has none is left out. An object of no field and a list
//! of no item are one value of TLA+, the function of no argument.
//!
//! The form is described a line at a time by
//! `schemas/sce-event-run.v1.schema.json`. SCE writes no event run: a
//! repository's recorder does, or a person.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::document_model::{is_tla_identifier, tla_string};

/// The surface's stability (docs/adr/0211, D13; `SCE_WIRE_CONTRACTS.md`), which
/// the header of `schemas/sce-event-run.v1.schema.json` repeats.
pub const EVENT_RUN_SCHEMA_STATUS: &str = "pre-release";

/// The version of the form this module reads.
pub const VERSION: u64 = 1;

/// The field of an event that says its kind.
pub const KIND: &str = "event";

/// What a header says.
const HEADER_KEYS: &[&str] = &["v", "lost", "constants"];

/// A value of an event run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventValue {
    Text(String),
    Integer(i32),
    Boolean(bool),
    List(Vec<EventValue>),
    Record(BTreeMap<String, EventValue>),
}

impl EventValue {
    /// `value` as a value of the form, `place` saying where it stands; or
    /// why it is none.
    pub fn read(value: &Value, place: &str) -> Result<Self, String> {
        match value {
            Value::Null => Err(format!(
                "{place} is null, which is no value: a field that has none is left out"
            )),
            Value::Bool(held) => Ok(Self::Boolean(*held)),
            Value::Number(number) => number
                .as_i64()
                .and_then(|whole| i32::try_from(whole).ok())
                .map(Self::Integer)
                .ok_or_else(|| {
                    format!(
                        "{place} is {number}, which is no integer TLC holds: a whole number of \
                         32 bits, signed, written with no fraction and no exponent"
                    )
                }),
            Value::String(text) => match text.chars().find(|c| !(' '..='~').contains(c)) {
                None => Ok(Self::Text(text.clone())),
                Some(c) => Err(format!(
                    "{place} holds {c:?}, which the judge writes in no string of TLA+: a text is \
                     of printable ASCII"
                )),
            },
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(at, item)| Self::read(item, &format!("{place}[{at}]")))
                .collect::<Result<Vec<Self>, String>>()
                .map(Self::List),
            Value::Object(fields) => {
                named_values(fields, place, "field of a record").map(Self::Record)
            }
        }
    }

    /// The value as TLA+ writes it: a record for an object, a sequence for a
    /// list, and the function of no argument for either with nothing in it.
    pub fn tla(&self) -> String {
        match self {
            Self::Text(text) => tla_string(text),
            Self::Integer(whole) if *whole < 0 => format!("({whole})"),
            Self::Integer(whole) => whole.to_string(),
            Self::Boolean(true) => "TRUE".to_string(),
            Self::Boolean(false) => "FALSE".to_string(),
            Self::List(items) if items.is_empty() => "<<>>".to_string(),
            Self::List(items) => {
                let items: Vec<String> = items.iter().map(Self::tla).collect();
                format!("<<{}>>", items.join(", "))
            }
            Self::Record(fields) => record_tla(fields),
        }
    }
}

/// The values of `fields` by their names, each name one TLA+ reads as a
/// `what` (a field of a record, a constant); or the first that is none.
fn named_values(
    fields: &Map<String, Value>,
    place: &str,
    what: &str,
) -> Result<BTreeMap<String, EventValue>, String> {
    fields
        .iter()
        .map(|(name, value)| {
            if !is_tla_identifier(name) {
                return Err(format!(
                    "{place} names {name:?}, which TLA+ reads as no {what}: an identifier, and \
                     no word TLA+ keeps"
                ));
            }
            Ok((
                name.clone(),
                EventValue::read(value, &format!("{place}.{name}"))?,
            ))
        })
        .collect()
}

/// `fields` as a record of TLA+, its fields in the order of their names.
fn record_tla(fields: &BTreeMap<String, EventValue>) -> String {
    if fields.is_empty() {
        return "<<>>".to_string();
    }
    let fields: Vec<String> = fields
        .iter()
        .map(|(name, value)| format!("{name} |-> {}", value.tla()))
        .collect();
    format!("[{}]", fields.join(", "))
}

/// One event of a run: its kind and the fields its kind has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// Every field the event says, its kind among them under [`KIND`].
    fields: BTreeMap<String, EventValue>,
}

impl Event {
    /// The kind of the event.
    pub fn kind(&self) -> &str {
        match self.fields.get(KIND) {
            Some(EventValue::Text(kind)) => kind.as_str(),
            _ => "",
        }
    }

    /// What the event says of `field`, its kind among its fields.
    pub fn get(&self, field: &str) -> Option<&EventValue> {
        self.fields.get(field)
    }

    /// The event as a record of TLA+, the row of a trace module.
    pub fn tla(&self) -> String {
        record_tla(&self.fields)
    }

    fn read(value: &Value, place: &str) -> Result<Self, String> {
        let Value::Object(object) = value else {
            return Err(format!(
                "{place} is no object: an event is one, with its kind in `{KIND}`"
            ));
        };
        let fields = named_values(object, place, "field of a record")?;
        match fields.get(KIND) {
            Some(EventValue::Text(kind)) if !kind.is_empty() => Ok(Self { fields }),
            _ => Err(format!(
                "{place} does not say its kind: `{KIND}`, a text that is not empty"
            )),
        }
    }
}

/// One run: what its header says and its events, in the order they were
/// recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventRun {
    /// How many events the recorder could not keep.
    pub lost: u64,
    /// What the recorder knew before the run started, by the names of
    /// constants.
    pub constants: BTreeMap<String, EventValue>,
    pub events: Vec<Event>,
}

impl EventRun {
    /// Read a run from its lines.
    ///
    /// Refuses a file with no header, a header that is no object, says a key
    /// the form has not, another version or no count of events lost, a line
    /// that is empty or no JSON, an event that is no object or does not say
    /// its kind, a value that is none of the form's ([`EventValue::read`]),
    /// a name TLA+ does not read as one, and a run of no event, which shows
    /// nothing.
    pub fn from_jsonl(text: &str) -> Result<Self, String> {
        let mut lines = text.lines().enumerate();
        let Some((_, head)) = lines.next() else {
            return Err("the file is empty: an event run opens with its header".to_string());
        };
        let (lost, constants) = header(head)?;
        let mut events = Vec::new();
        for (at, line) in lines {
            let numbered = at + 1;
            if line.trim().is_empty() {
                return Err(format!(
                    "line {numbered} is empty: every line after the header is one event"
                ));
            }
            let place = format!("events[{}]", events.len());
            let value: Value = serde_json::from_str(line)
                .map_err(|e| format!("{place}, line {numbered} of the file, is not JSON: {e}"))?;
            events.push(Event::read(&value, &place)?);
        }
        if events.is_empty() {
            return Err("an event run of no event shows nothing".to_string());
        }
        Ok(Self {
            lost,
            constants,
            events,
        })
    }

    /// The run with `field` of the event at `at`, an event of `kind`,
    /// given `value`; or why that is no altered run: a place past the
    /// run, an event of another kind, a field the event does not say, a value
    /// that is none of the form's or changes nothing as TLA+ reads it, or a
    /// kind that is no kind.
    pub fn altered(
        &self,
        at: usize,
        kind: &str,
        field: &str,
        value: &Value,
    ) -> Result<Self, String> {
        let Some(event) = self.events.get(at) else {
            return Err(format!(
                "the run has no events[{at}]: it has {}",
                self.events.len()
            ));
        };
        if event.kind() != kind {
            return Err(format!(
                "events[{at}] is a {} event, and the alteration is of a {kind} event",
                event.kind()
            ));
        }
        let Some(recorded) = event.get(field) else {
            return Err(format!("events[{at}] ({kind}) does not say `{field}`"));
        };
        let given = EventValue::read(value, &format!("the value given events[{at}].{field}"))?;
        if given.tla() == recorded.tla() {
            return Err(format!(
                "events[{at}] `{field}` is given what the run says: the alteration changes \
                 nothing"
            ));
        }
        if field == KIND && !matches!(&given, EventValue::Text(named) if !named.is_empty()) {
            return Err(format!(
                "events[{at}] is given a kind that is no text: the altered run is no run"
            ));
        }
        let mut altered = self.clone();
        altered.events[at].fields.insert(field.to_string(), given);
        Ok(altered)
    }
}

/// What the header `line` says: the events lost and the constants given.
fn header(line: &str) -> Result<(u64, BTreeMap<String, EventValue>), String> {
    let value: Value = serde_json::from_str(line)
        .map_err(|e| format!("the header, line 1 of the file, is not JSON: {e}"))?;
    let Value::Object(fields) = &value else {
        return Err("the header, line 1 of the file, is no object".to_string());
    };
    if fields.contains_key(KIND) {
        return Err(
            "line 1 of the file is an event, and an event run opens with its header: \
             {\"v\": 1, \"lost\": 0}"
                .to_string(),
        );
    }
    if let Some(unknown) = fields
        .keys()
        .find(|key| !HEADER_KEYS.contains(&key.as_str()))
    {
        return Err(format!(
            "the header says `{unknown}`, which the form has not: it says `v`, `lost` and \
             perhaps `constants`"
        ));
    }
    let said = |key: &str| fields.get(key).map_or("none".to_string(), Value::to_string);
    if fields.get("v").and_then(Value::as_u64) != Some(VERSION) {
        return Err(format!(
            "the header's `v` is {}, and this reader reads version {VERSION}",
            said("v")
        ));
    }
    let Some(lost) = fields.get("lost").and_then(Value::as_u64) else {
        return Err(format!(
            "the header's `lost` is {}, and it is how many events the recorder could not \
             keep: a whole number, 0 where it kept every one",
            said("lost")
        ));
    };
    let constants = match fields.get("constants") {
        None => BTreeMap::new(),
        Some(Value::Object(constants)) => named_values(constants, "constants", "constant")?,
        Some(_) => {
            return Err(
                "the header's `constants` is no object of values by the names of constants"
                    .to_string(),
            )
        }
    };
    Ok((lost, constants))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SCHEMA: &str = include_str!("../../../../../schemas/sce-event-run.v1.schema.json");

    /// A run of every kind of value: its header and its events, a line each.
    fn lines() -> Vec<Value> {
        vec![
            json!({"v": 1, "lost": 0, "constants": {"Quota": 2, "Names": ["p1", "p2"]}}),
            json!({"event": "open", "who": "p1", "at": 0}),
            json!({"event": "take", "who": "p1", "token": {"id": 7, "tags": ["a", "b"]}, "held": true}),
            json!({"event": "note", "delta": -3, "none": [], "empty": {}}),
            json!({"event": "close", "who": "p1"}),
        ]
    }

    fn text_of(lines: &[Value]) -> String {
        let written: Vec<String> = lines.iter().map(Value::to_string).collect();
        format!("{}\n", written.join("\n"))
    }

    fn refused(lines: &[Value]) -> String {
        EventRun::from_jsonl(&text_of(lines)).expect_err("the reader refuses this run")
    }

    fn validator() -> jsonschema::JSONSchema {
        let schema: Value = serde_json::from_str(SCHEMA).expect("the schema is JSON");
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the event run schema compiles")
    }

    /// Turns red if the header is counted an event, an event or one of its
    /// fields is lost, or a constant of the header is.
    #[test]
    fn a_run_reads_as_its_header_and_its_events_from_place_0() {
        let run = EventRun::from_jsonl(&text_of(&lines())).expect("the run reads");
        assert_eq!(run.lost, 0);
        assert_eq!(
            run.constants.get("Quota"),
            Some(&EventValue::Integer(2)),
            "{:?}",
            run.constants
        );
        let kinds: Vec<&str> = run.events.iter().map(Event::kind).collect();
        assert_eq!(kinds, ["open", "take", "note", "close"]);
        assert_eq!(
            run.events[0].get("who"),
            Some(&EventValue::Text("p1".to_string()))
        );
        assert_eq!(run.events[3].get("at"), None);
        // No line after the last is a line: a file that ends without one reads
        // the same.
        let unended = text_of(&lines());
        assert_eq!(
            EventRun::from_jsonl(unended.trim_end()).expect("the run reads"),
            run
        );
    }

    /// Turns red if a value is written as another value of TLA+ than its
    /// structure: a record's fields out of the order of their names, a
    /// negative number that reads as a subtraction, a text unquoted, or an
    /// object of no field as anything but the function of no argument.
    #[test]
    fn a_value_is_written_as_tla_reads_its_structure() {
        let run = EventRun::from_jsonl(&text_of(&lines())).expect("the run reads");
        assert_eq!(
            run.events[1].tla(),
            "[event |-> \"take\", held |-> TRUE, token |-> [id |-> 7, tags |-> <<\"a\", \"b\">>], \
             who |-> \"p1\"]"
        );
        assert_eq!(
            run.events[2].tla(),
            "[delta |-> (-3), empty |-> <<>>, event |-> \"note\", none |-> <<>>]"
        );
        assert_eq!(
            run.constants.get("Names").map(EventValue::tla).as_deref(),
            Some("<<\"p1\", \"p2\">>")
        );
        assert_eq!(
            EventValue::read(&json!("a \"b\" \\ c"), "x")
                .expect("a text")
                .tla(),
            "\"a \\\"b\\\" \\\\ c\""
        );
    }

    /// Turns red if the reader takes a line the form has not: each refusal
    /// names what is wrong and where.
    #[test]
    fn the_reader_refuses_what_is_not_the_form() {
        assert!(EventRun::from_jsonl("")
            .expect_err("no line")
            .contains("the file is empty"));
        assert!(EventRun::from_jsonl("{\"v\": 1, \"lost\": 0}\n")
            .expect_err("no event")
            .contains("of no event shows nothing"));
        assert!(
            EventRun::from_jsonl("{\"v\": 1, \"lost\": 0}\n\n{\"event\": \"a\"}\n")
                .expect_err("an empty line")
                .contains("line 2 is empty")
        );
        assert!(
            EventRun::from_jsonl("{\"v\": 1, \"lost\": 0}\n{\"event\": \"a\"}\nnot json\n")
                .expect_err("a line that is no JSON")
                .contains("events[1], line 3 of the file, is not JSON")
        );
        type Change = (usize, fn(&mut Value), &'static str);
        let cases: [Change; 14] = [
            (
                0,
                |line| *line = json!({"event": "open"}),
                "line 1 of the file is an event",
            ),
            (
                0,
                |line| *line = json!([1, 0]),
                "the header, line 1 of the file, is no object",
            ),
            (0, |line| line["v"] = json!(2), "the header's `v` is 2"),
            (
                0,
                |line| line["lost"] = json!(-1),
                "the header's `lost` is -1",
            ),
            (
                0,
                |line| line["recorder"] = json!("x"),
                "the header says `recorder`",
            ),
            (
                0,
                |line| line["constants"] = json!([2]),
                "is no object of values",
            ),
            (
                0,
                |line| line["constants"]["IF"] = json!(1),
                "constants names \"IF\", which TLA+ reads as no constant",
            ),
            (1, |line| *line = json!("open"), "events[0] is no object"),
            (
                1,
                |line| line["event"] = json!(""),
                "events[0] does not say its kind",
            ),
            (
                2,
                |line| line["event"] = json!(7),
                "events[1] does not say its kind",
            ),
            (
                2,
                |line| line["token"]["tags"][1] = json!(null),
                "events[1].token.tags[1] is null, which is no value",
            ),
            (
                2,
                |line| line["token"]["id"] = json!(2_147_483_648_u64),
                "events[1].token.id is 2147483648, which is no integer TLC holds",
            ),
            (
                3,
                |line| line["delta"] = json!(0.5),
                "events[2].delta is 0.5, which is no integer TLC holds",
            ),
            (
                3,
                |line| line["key-of"] = json!(1),
                "events[2] names \"key-of\", which TLA+ reads as no field of a record",
            ),
        ];
        for (at, change, refusal) in cases {
            let mut changed = lines();
            change(&mut changed[at]);
            let found = refused(&changed);
            assert!(found.contains(refusal), "{refusal}: {found}");
        }
        let mut changed = lines();
        changed[1]["who"] = json!("caf\u{e9}");
        let found = refused(&changed);
        assert!(
            found.contains("events[0].who holds '\u{e9}', which the judge writes in no string"),
            "{found}"
        );
    }

    /// Turns red if an altered run is the run, is of another event or field
    /// than it names, or an alteration TLA+ reads as no change is taken.
    #[test]
    fn an_alteration_gives_one_field_of_one_event_another_value() {
        let run = EventRun::from_jsonl(&text_of(&lines())).expect("the run reads");
        let altered = run
            .altered(1, "take", "who", &json!("p2"))
            .expect("an altered run");
        assert_eq!(
            altered.events[1].get("who"),
            Some(&EventValue::Text("p2".to_string()))
        );
        assert_eq!(altered.events[0], run.events[0]);
        assert_eq!(altered.events[1].get("token"), run.events[1].get("token"));
        let renamed = run
            .altered(0, "open", "event", &json!("close"))
            .expect("a kind is a field");
        assert_eq!(renamed.events[0].kind(), "close");
        for (at, kind, field, value, refusal) in [
            (
                9,
                "take",
                "who",
                json!("p2"),
                "the run has no events[9]: it has 4",
            ),
            (1, "open", "who", json!("p2"), "events[1] is a take event"),
            (
                1,
                "take",
                "at",
                json!(1),
                "events[1] (take) does not say `at`",
            ),
            (
                1,
                "take",
                "who",
                json!("p1"),
                "the alteration changes nothing",
            ),
            (1, "take", "who", json!(null), "is null, which is no value"),
            (
                2,
                "note",
                "none",
                json!({}),
                "the alteration changes nothing",
            ),
            (
                0,
                "open",
                "event",
                json!(3),
                "is given a kind that is no text",
            ),
        ] {
            let found = run
                .altered(at, kind, field, &value)
                .expect_err("no altered run");
            assert!(found.contains(refusal), "{refusal}: {found}");
        }
    }

    /// Every line of a run the reader reads is an instance of the wire schema.
    #[test]
    fn every_line_of_an_event_run_the_reader_reads_validates_against_the_wire_schema() {
        let validator = validator();
        assert!(EventRun::from_jsonl(&text_of(&lines())).is_ok());
        for line in lines() {
            let problems: Vec<String> = match validator.validate(&line) {
                Ok(()) => Vec::new(),
                Err(errors) => errors.map(|e| e.to_string()).collect(),
            };
            assert!(problems.is_empty(), "{problems:?}\n{line}");
        }
    }

    /// Each change of one line of a valid run that the reader refuses, the
    /// schema refuses of that line too.
    #[test]
    fn the_event_run_schema_rejects_what_the_reader_refuses() {
        type Mutation = (&'static str, usize, fn(&mut Value));
        let validator = validator();
        let valid = lines();
        for line in &valid {
            assert!(
                validator.validate(line).is_ok(),
                "the control run must be valid, or a refusal below shows nothing: {line}"
            );
        }
        assert!(EventRun::from_jsonl(&text_of(&valid)).is_ok());
        let cases: [Mutation; 11] = [
            ("another version", 0, |line| line["v"] = json!(2)),
            ("no count of events lost", 0, |line| {
                line.as_object_mut().expect("a header").remove("lost");
            }),
            ("a member the header does not have", 0, |line| {
                line["generator"] = json!("e".repeat(64));
            }),
            ("a constant by a word TLA+ keeps", 0, |line| {
                line["constants"]["WITH"] = json!(1);
            }),
            ("an event of no kind", 1, |line| {
                line.as_object_mut().expect("an event").remove("event");
            }),
            ("a kind that is no text", 1, |line| line["event"] = json!(3)),
            ("a null", 2, |line| line["held"] = json!(null)),
            ("a number with a fraction", 3, |line| {
                line["delta"] = json!(0.5)
            }),
            ("an integer past TLC's", 3, |line| {
                line["delta"] = json!(-2_147_483_649_i64);
            }),
            ("a key that is no identifier", 2, |line| {
                line["token"]["tag-of"] = json!("x");
            }),
            ("a text of other than printable ASCII", 4, |line| {
                line["who"] = json!("p\u{e9}");
            }),
        ];
        for (case, at, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed[at]);
            assert!(
                validator.validate(&changed[at]).is_err(),
                "{case} must be refused by the schema"
            );
            assert!(
                EventRun::from_jsonl(&text_of(&changed)).is_err(),
                "{case} must be refused by the reader"
            );
        }
    }

    /// The schema states the words TLA+ keeps, and they are the judge's: a
    /// word one list has and the other has not is a key one of them takes.
    #[test]
    fn the_schema_keeps_the_words_the_judge_keeps() {
        let schema: Value = serde_json::from_str(SCHEMA).expect("the schema is JSON");
        let kept: Vec<&str> = schema["definitions"]["name"]["allOf"][2]["not"]["enum"]
            .as_array()
            .expect("the words the schema keeps")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(kept, crate::forge::held_kinds::TLA_WORDS);
        for word in &kept {
            assert!(!is_tla_identifier(word), "{word}");
        }
    }

    #[test]
    fn the_status_of_the_surface_is_the_schemas() {
        let schema: Value = serde_json::from_str(SCHEMA).expect("the schema is JSON");
        assert_eq!(
            schema["x-sce-schema-status"],
            Value::from(EVENT_RUN_SCHEMA_STATUS)
        );
    }
}
