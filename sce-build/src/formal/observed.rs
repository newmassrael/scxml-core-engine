// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The trace module of a run seen from outside (docs/adr/0190, D2 to D6), and
//! the values its observations are as the model holds them.
//!
//! The module extends the model and composes it with the observed run, as
//! trace validation does (Cirstea, Kuppe, Loillier and Merz, SEFM 2024): the
//! observations are a table and a cursor into it. A step of the interpreter is
//! hidden, but for the calls of its host it made (`told.called`), which
//! wait to be shown and are shown one at a time, each the observation at the
//! cursor, before any other step is taken: a step's calls are consecutive
//! observations, as one atomic step makes them, and a call that is not what
//! was seen is refused at its very observation. A model that tells its sends
//! out of the session among its calls (docs/adr/0214, D11) shows each the
//! same way, a send seen read by the event it carries. An event from outside
//! is the receive at the cursor; a delayed send that comes due is hidden but
//! for the output it tells. The run is accepted where a behaviour moves the
//! cursor past the last observation.
//!
//! Under a configuration that gives the model a clock (`DelayUnit`, D6), the
//! module counts the ticks a behaviour has passed, and an observation that
//! states a time is taken only at the tick its time falls in. A tick is hidden:
//! the clock's, where a send waits, or one that moves nothing of the model,
//! where none does; the count never passes the tick of the next observation
//! that states one.
//!
//! An observation is compared with the model's value, written from it by the
//! type the model gives its calls (`$call`) and its events (`$event`), the
//! aliases a document's flat module declares (D4).

use serde_json::Value;

use super::document_model::{self, tla_string};
use super::snowcat::{alias_text, parse_type, Snowcat};
use super::traces::{AlteredObservation, UNFINISHED};
use crate::observed_run::{self, Observed, ObservedRun};

/// The types a model gives its calls and its events: the aliases `call` and
/// `event` its flat module declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelTypes {
    pub call: Snowcat,
    pub event: Snowcat,
}

impl ModelTypes {
    /// The types `module` declares, read in `module_text`, the text of it
    /// and of the modules it extends.
    pub fn of(module: &str, module_text: &str) -> Result<Self, String> {
        let read = |name: &str| -> Result<Snowcat, String> {
            let text = alias_text(module_text, name).ok_or_else(|| {
                format!(
                    "{module} declares no type of its {name}s (`@typeAlias: {name}`), so no \
                     observation can be written as its value"
                )
            })?;
            parse_type(text)
                .map_err(|why| format!("the type of the {name}s of {module} cannot be read: {why}"))
        };
        Ok(Self {
            call: read("call")?,
            event: read("event")?,
        })
    }

    /// Whether the model tells the sends out of its session among its calls
    /// (docs/adr/0214, D1): its calls have the alternative `Send`, or
    /// `SendInstance`, a send to an instance of an open machine (the
    /// amendment of 2026-12-09, S17). A run trace says the host's calls
    /// alone, and an observed run sees the sends apart from the calls (D11).
    pub fn tells_sends(&self) -> bool {
        self.calls_have(document_model::SEND_TAG) || self.tells_instance_sends()
    }

    /// Whether the model tells sends to an instance of an open machine among
    /// its calls (docs/adr/0214, the amendment of 2026-12-09, S17): its calls
    /// have the alternative `SendInstance`.
    pub fn tells_instance_sends(&self) -> bool {
        self.calls_have(document_model::SEND_INSTANCE_TAG)
    }

    /// Whether the calls have the alternative `tag`.
    fn calls_have(&self, tag: &str) -> bool {
        matches!(
            &self.call,
            Snowcat::Variants(alternatives) if alternatives.iter().any(|(known, _)| known == tag)
        )
    }
}

/// Whether the variants are an optional value, `Absent(UNIT) | Present(t)`:
/// the type it holds where they are.
fn optional_of(alternatives: &[(String, Snowcat)]) -> Option<&Snowcat> {
    let absent = alternatives
        .iter()
        .any(|(tag, ty)| tag == "Absent" && *ty == Snowcat::Unit);
    let present = alternatives
        .iter()
        .find(|(tag, _)| tag == "Present")
        .map(|(_, ty)| ty);
    present.filter(|_| absent && alternatives.len() == 2)
}

/// The form a value is read in: as an observed run writes it (docs/adr/0190,
/// D4), or as the saved form writes it (`schemas/sce-saved-state.v4.schema.json`),
/// which a run trace's data are in (docs/adr/0156, D17). The saved form writes
/// a 64-bit integer as the text of its digits, and a value of a union as one
/// object, its tag beside its case's fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Observed,
    Saved,
}

/// What writing a value found besides the text: whether it holds an integer
/// TLC cannot hold, past a signed 32-bit integer's range (docs/adr/0156, D17).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Found {
    pub past_tlc: bool,
}

/// Whether an observation's value can be written as a value of `ty`; why
/// not, naming the part of it that cannot, otherwise.
pub fn writable(ty: &Snowcat) -> Result<(), String> {
    writable_in(ty, Form::Observed)
}

/// Whether a value of the saved form can be written as a value of `ty`; why
/// not, naming the part of it that cannot, otherwise. A union is, by its tag.
pub fn saved_writable(ty: &Snowcat) -> Result<(), String> {
    writable_in(ty, Form::Saved)
}

fn writable_in(ty: &Snowcat, form: Form) -> Result<(), String> {
    match ty {
        Snowcat::Int | Snowcat::Bool | Snowcat::Str | Snowcat::Unit => Ok(()),
        Snowcat::Seq(item) => writable_in(item, form),
        Snowcat::Record(fields) => fields.iter().try_for_each(|(_, ty)| writable_in(ty, form)),
        Snowcat::Variants(alternatives) => match (optional_of(alternatives), form) {
            (Some(inner), _) => writable_in(inner, form),
            (None, Form::Saved) => alternatives
                .iter()
                .try_for_each(|(_, carried)| writable_in(carried, form)),
            (None, Form::Observed) => Err(
                "a union of variants, whose case an observation's value does not name".to_string(),
            ),
        },
        Snowcat::Set(_)
        | Snowcat::Fun(..)
        | Snowcat::Tuple(_)
        | Snowcat::Alias(_)
        | Snowcat::Name(_) => Err(format!(
            "{}, which no observation is written as",
            unwritten(ty)
        )),
    }
}

/// A type no observation is written as, as a refusal names it.
fn unwritten(ty: &Snowcat) -> String {
    match ty {
        Snowcat::Set(_) => "a set".to_string(),
        Snowcat::Fun(..) => "a function".to_string(),
        Snowcat::Tuple(_) => "a tuple".to_string(),
        Snowcat::Alias(name) => format!("the alias `${name}`"),
        other => format!("the type `{other}`"),
    }
}

/// A TLA+ sequence of `items`.
fn sequence(items: Vec<String>) -> String {
    if items.is_empty() {
        "<<>>".to_string()
    } else {
        format!("<< {} >>", items.join(", "))
    }
}

/// `value` as TLA+ writes the value of `ty` it is (D4), or none where it is
/// no value of the type: an integer as an integer, a boolean as a boolean, a
/// text as a string of printable ASCII (the names of an enumeration's cases),
/// a text of `Seq(Int)` as the sequence of its code points, an array as a
/// sequence, an object of exactly a record's fields as the record, and
/// `null` or a value as an optional value. A type [`writable`] refuses is no
/// value's.
pub fn written(ty: &Snowcat, value: &Value) -> Option<String> {
    write(ty, value, Form::Observed, &mut Found::default())
}

/// `value`, in the saved form, as TLA+ writes the value of `ty` it is, and
/// what writing it found; or none where it is no value of the type. It reads
/// what [`written`] reads, an integer as the text of its digits too, and a
/// value of a union as the case whose tag one member names, the others being
/// that case's fields (docs/adr/0092, section 7). A type [`saved_writable`]
/// refuses is no value's.
pub fn saved_written(ty: &Snowcat, value: &Value) -> Option<(String, Found)> {
    let mut found = Found::default();
    write(ty, value, Form::Saved, &mut found).map(|text| (text, found))
}

/// An integer as a value of the form `form` writes it: a JSON number, and in
/// the saved form the text of its digits.
fn integer(value: &Value, form: Form) -> Option<i128> {
    match value {
        Value::Number(number) => number
            .as_i64()
            .map(i128::from)
            .or_else(|| number.as_u64().map(i128::from)),
        Value::String(text) if form == Form::Saved => {
            let digits = text.strip_prefix('-').unwrap_or(text);
            let canonical = !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit())
                && (digits == "0" || !digits.starts_with('0'))
                && text != "-0";
            if canonical {
                text.parse::<i128>().ok()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn write(ty: &Snowcat, value: &Value, form: Form, found: &mut Found) -> Option<String> {
    match ty {
        Snowcat::Int => {
            let n = integer(value, form)?;
            if n < i128::from(i32::MIN) || n > i128::from(i32::MAX) {
                found.past_tlc = true;
            }
            Some(n.to_string())
        }
        Snowcat::Bool => value
            .as_bool()
            .map(|b| if b { "TRUE" } else { "FALSE" }.to_string()),
        Snowcat::Str => value
            .as_str()
            .filter(|text| text.chars().all(|c| (' '..='~').contains(&c)))
            .map(tla_string),
        Snowcat::Unit => value.is_null().then(|| "UNIT".to_string()),
        Snowcat::Seq(item) => match value {
            Value::String(text) if **item == Snowcat::Int => Some(sequence(
                text.chars().map(|c| u32::from(c).to_string()).collect(),
            )),
            Value::Array(items) => items
                .iter()
                .map(|item_value| write(item, item_value, form, found))
                .collect::<Option<Vec<String>>>()
                .map(sequence),
            _ => None,
        },
        Snowcat::Record(fields) => {
            let given = value.as_object()?;
            record(fields, given, form, found)
        }
        Snowcat::Variants(alternatives) => match optional_of(alternatives) {
            Some(inner) => {
                if value.is_null() {
                    Some("Variant(\"Absent\", UNIT)".to_string())
                } else {
                    write(inner, value, form, found)
                        .map(|held| format!("Variant(\"Present\", {held})"))
                }
            }
            None if form == Form::Saved => union(alternatives, value.as_object()?, found),
            None => None,
        },
        Snowcat::Set(_)
        | Snowcat::Fun(..)
        | Snowcat::Tuple(_)
        | Snowcat::Alias(_)
        | Snowcat::Name(_) => None,
    }
}

/// The record of `fields` an object of exactly its fields is, each written by
/// its type; none for another object.
fn record(
    fields: &[(String, Snowcat)],
    given: &serde_json::Map<String, Value>,
    form: Form,
    found: &mut Found,
) -> Option<String> {
    if given.len() != fields.len() {
        return None;
    }
    let each = fields
        .iter()
        .map(|(name, ty)| {
            let field = write(ty, given.get(name)?, form, found)?;
            Some(format!("{name} |-> {field}"))
        })
        .collect::<Option<Vec<String>>>()?;
    Some(format!("[{}]", each.join(", ")))
}

/// A value of a union in the saved form, one object of its tag beside its
/// case's fields, as the variant of its case: the case whose tag a member
/// names (`document_model::case_tag`), every other member a field of the
/// record it carries and no field of it missing, or none for a case that
/// carries none. None where no case, or more than one, reads the object so.
fn union(
    alternatives: &[(String, Snowcat)],
    given: &serde_json::Map<String, Value>,
    found: &mut Found,
) -> Option<String> {
    let mut read: Vec<(String, Found)> = Vec::new();
    for (key, named) in given {
        let Some(variant) = named.as_str() else {
            continue;
        };
        let tag = document_model::case_tag(variant);
        let Some((_, carried)) = alternatives.iter().find(|(name, _)| *name == tag) else {
            continue;
        };
        let rest: serde_json::Map<String, Value> = given
            .iter()
            .filter(|(name, _)| *name != key)
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        let mut case_found = Found::default();
        let value = match carried {
            Snowcat::Unit => rest.is_empty().then(|| "UNIT".to_string()),
            Snowcat::Record(fields) => record(fields, &rest, Form::Saved, &mut case_found),
            _ => None,
        };
        if let Some(value) = value {
            read.push((
                format!("Variant({}, {value})", tla_string(&tag)),
                case_found,
            ));
        }
    }
    match read.as_slice() {
        [(text, case_found)] => {
            found.past_tlc |= case_found.past_tlc;
            Some(text.clone())
        }
        _ => None,
    }
}

/// The value of the variant `tag` of the type `ty` that carries `data`, one
/// value (`UNIT` where it carries none): the object of a record's fields, or
/// any other value of what the variant carries (docs/adr/0190, the amendment
/// of 2026-12-09); or none where the type has no such variant or the data
/// are no value of what it carries. A type with no variant, `Str`, is a
/// model's that makes no call. An error names a type no observation is
/// written as.
fn variant_value(ty: &Snowcat, tag: &str, data: Option<&Value>) -> Result<Option<String>, String> {
    variant_in(ty, tag, data, Form::Observed, &mut Found::default())
}

/// The value of the variant `tag` of the type `ty` that carries `data`, one
/// value in the saved form, as [`variant_value`] reads it, and what writing
/// it found: an event a step of a run trace took, with its data, or a call of
/// the host it made, with the object of its arguments (docs/adr/0156, D17 and
/// the amendment of 2026-12-09).
pub fn saved_variant(
    ty: &Snowcat,
    tag: &str,
    data: Option<&Value>,
) -> Result<Option<(String, Found)>, String> {
    let mut found = Found::default();
    variant_in(ty, tag, data, Form::Saved, &mut found).map(|value| value.map(|v| (v, found)))
}

fn variant_in(
    ty: &Snowcat,
    tag: &str,
    data: Option<&Value>,
    form: Form,
    found: &mut Found,
) -> Result<Option<String>, String> {
    let alternatives = match ty {
        Snowcat::Variants(alternatives) => alternatives,
        Snowcat::Str => return Ok(None),
        _ => return Err("a type that is no variant of names".to_string()),
    };
    let Some((_, carried)) = alternatives.iter().find(|(name, _)| name == tag) else {
        return Ok(None);
    };
    writable_in(carried, form)?;
    let value = match (carried, data) {
        (Snowcat::Unit, None) => Some("UNIT".to_string()),
        (Snowcat::Unit, Some(_)) | (_, None) => None,
        (_, Some(data)) => write(carried, data, form, found),
    };
    Ok(value.map(|value| format!("Variant({}, {value})", tla_string(tag))))
}

/// What each observation of `run` is as a value of the model: a call the
/// value of the model's calls it is, an event received the value of its
/// events, and an event sent out of the session the value of its events the
/// send carries, where the model tells its sends (docs/adr/0214, D11); none
/// where the model has no such value (a call or an event it does not have, or
/// arguments or data that are no value of what it carries) and for a send of
/// a model that tells none (D4). An error names an observation whose type is
/// one no observation is written as.
pub fn values(run: &ObservedRun, types: &ModelTypes) -> Result<Vec<Option<String>>, String> {
    run.observations
        .iter()
        .enumerate()
        .map(|(place, observation)| {
            let value = match &observation.observed {
                Observed::Call {
                    name, arguments, ..
                } => {
                    let arguments = arguments.clone().map(Value::Object);
                    variant_value(
                        &types.call,
                        &document_model::call_tag(name),
                        arguments.as_ref(),
                    )
                }
                Observed::Receive { event, data } => variant_value(
                    &types.event,
                    &document_model::event_tag(event),
                    data.as_ref(),
                ),
                Observed::Send { event, data } if types.tells_sends() => variant_value(
                    &types.event,
                    &document_model::event_tag(event),
                    data.as_ref(),
                ),
                Observed::Send { .. } => Ok(None),
            };
            value.map_err(|why| {
                format!(
                    "{}: the type the model gives it holds {why}",
                    named(run, place)
                )
            })
        })
        .collect()
}

/// What the observation at `place` of `run` is, for a line of the report.
pub fn named(run: &ObservedRun, place: usize) -> String {
    match run.observations.get(place) {
        Some(observation) => format!(
            "observations[{place}] ({} {})",
            observation.observed.kind(),
            observation.observed.named()
        ),
        None => format!("observations[{place}]"),
    }
}

/// The number of events `run` received from outside: the most a behaviour
/// of the run is given (D2).
pub fn receives(run: &ObservedRun) -> usize {
    run.observations
        .iter()
        .filter(|observation| matches!(observation.observed, Observed::Receive { .. }))
        .count()
}

/// A table of the observations, by their place from 1, as a `CASE` of the
/// place `i`; `other` for every place it does not list.
fn table(arms: Vec<(usize, String)>, other: &str) -> String {
    if arms.is_empty() {
        return other.to_string();
    }
    let written: Vec<String> = arms
        .iter()
        .map(|(place, value)| format!("i = {place} -> {value}"))
        .collect();
    format!(
        "CASE {}\n    [] OTHER -> {other}",
        written.join("\n    [] ")
    )
}

/// The tick each observation that states a time was made at, by its place
/// from 1: its milliseconds in ticks of `tick`, rounded down (D6).
fn ticks(run: &ObservedRun, tick: u64) -> Vec<Option<u64>> {
    run.observations
        .iter()
        .map(|observation| observation.at.map(|at| at / tick))
        .collect()
}

/// The trace module of `run`, seen from outside a run of `model`, whose
/// observations are the values `values` ([`values`]); with a clock of
/// `tick` milliseconds where the model is a timed module (D6); a send seen
/// is a send to an instance of an open machine too where the model tells
/// those (`instances`, docs/adr/0214, the amendment of 2026-12-09, S17).
pub fn observed_module(
    model: &str,
    run: &ObservedRun,
    values: &[Option<String>],
    tick: Option<u64>,
    instances: bool,
) -> String {
    // Each observation the model has a value of, by its place from 1, as
    // the condition `is` makes of its value.
    let arms = |is: &dyn Fn(&str, &str) -> Option<String>| -> Vec<(usize, String)> {
        run.observations
            .iter()
            .zip(values)
            .enumerate()
            .filter_map(|(place, (observation, value))| {
                let value = value.as_ref()?;
                is(observation.observed.kind(), value).map(|arm| (place + 1, arm))
            })
            .collect()
    };
    // docs/adr/0214, D11: a send seen is the next output of the step, as a
    // call is, read by the event it carries, since the run says no
    // destination.
    let send = tla_string(document_model::SEND_TAG);
    let instance = tla_string(document_model::SEND_INSTANCE_TAG);
    let call_is = table(
        arms(&|kind, value| match kind {
            "call" => Some(format!("c = {value}")),
            "send" if instances => Some(format!(
                "(VariantTag(c) = {send} /\\ VariantGetUnsafe({send}, c).event = {value}) \\/ \
                 (VariantTag(c) = {instance} /\\ VariantGetUnsafe({instance}, c).event = {value})"
            )),
            "send" => Some(format!(
                "VariantTag(c) = {send} /\\ VariantGetUnsafe({send}, c).event = {value}"
            )),
            _ => None,
        }),
        "FALSE",
    );
    let receive_is = table(
        arms(&|kind, value| (kind == "receive").then(|| format!("e = {value}"))),
        "FALSE",
    );
    let timed = tick.is_some();
    let (init, step, arrive, due, seams, complete, model_vars) = if timed {
        (
            "TimedInit",
            "TimedStep",
            "TimedArrive",
            "TimedDue",
            "TimedCall",
            "TimedComplete",
            "timedVars",
        )
    } else {
        ("Init", "Step", "Arrive", "Due", "Call", "Completes", "vars")
    };
    let counted = |held: &str| -> String {
        if timed {
            format!("<<{held}, traceTicks>>")
        } else if held.contains(',') {
            format!("<<{held}>>")
        } else {
            held.to_string()
        }
    };
    let on_time = if timed {
        "\n    /\\ TraceOnTime(traceCursor)"
    } else {
        ""
    };
    let (ticks_var, ticks_init, time, tick_next) = match tick {
        Some(tick) => {
            let at = ticks(run, tick);
            let stated: Vec<(usize, String)> = at
                .iter()
                .enumerate()
                .filter_map(|(place, at)| at.map(|at| (place + 1, at.to_string())))
                .collect();
            let next: Vec<(usize, String)> = (0..at.len())
                .filter_map(|from| {
                    at[from..]
                        .iter()
                        .find_map(|at| *at)
                        .map(|next| (from + 1, next.to_string()))
                })
                .collect();
            (
                ",\n    \\* the ticks the behaviour has passed, while an observation that\n    \
                 \\* states a time is ahead\n    \\* @type: Int;\n    traceTicks",
                "\n    /\\ traceTicks = 0",
                format!(
                    r#"
\* The tick each observation was made at, its milliseconds in ticks of
\* DelayUnit rounded down, or -1 where it states no time.
\* @type: Int => Int;
TraceAt(i) ==
    {at}

\* The tick of the first observation from the place i on that states a time,
\* or -1 where none does.
\* @type: Int => Int;
TraceNextAt(i) ==
    {next}

\* The observation at the place i is made at the tick the behaviour is at.
\* @type: Int => Bool;
TraceOnTime(i) == TraceAt(i) < 0 \/ TraceAt(i) = traceTicks
"#,
                    at = table(stated, "-1"),
                    next = table(next, "-1"),
                ),
                "\n    \\/ TraceTick",
            )
        }
        None => ("", "", String::new(), ""),
    };
    let tick_action = if timed {
        r#"
\* Time passes where no send waits: nothing of the model moves, on a running
\* machine, settled where the clock asks it, and with no send due where no
\* tick may pass one.
TraceIdle ==
    /\ phase = "loop"
    /\ ~\E n \in DOMAIN left : left[n] > 0
    /\ TickSettled => Settled
    /\ TickBounded => DOMAIN left = {}
    /\ UNCHANGED timedVars

\* A tick, which no one sees: counted while an observation that states a time
\* is ahead, up to its tick, and uncounted past the last.
TraceTick ==
    /\ tracePending = <<>>
    /\ \/ Tick
       \/ TraceIdle
    /\ IF TraceNextAt(traceCursor) < 0
       THEN UNCHANGED traceTicks
       ELSE /\ traceTicks < TraceNextAt(traceCursor)
            /\ traceTicks' = traceTicks + 1
    /\ UNCHANGED <<traceCursor, tracePending>>
"#
    } else {
        ""
    };
    format!(
        r#"---- MODULE {model}Observed ----
\* What was seen of a run of {model} at its boundary (docs/adr/0190), as a
\* behaviour {model} must have, written by sce-codegen formal traces and not
\* kept. The cursor moves only on what can be seen: the calls of a step of
\* the interpreter, and the sends out of the session it or a delayed send
\* coming due tells among them, shown one at a time before anything else
\* happens, and an event from outside; every other step is hidden and
\* leaves it where it is.
EXTENDS {model}

VARIABLES
    \* @type: Int;
    traceCursor,
    \* the calls the last step of the interpreter made that are not shown yet
    \* @type: Seq($call);
    tracePending{ticks_var}

\* The number of observations.
\* @type: Int;
TraceLength == {length}

\* Whether the call c is the observation at the place i.
\* @type: (Int, $call) => Bool;
TraceCallIs(i, c) ==
    {call_is}

\* Whether the event e from outside is the observation at the place i.
\* @type: (Int, $event) => Bool;
TraceReceiveIs(i, e) ==
    {receive_is}
{time}
TraceInit ==
    /\ {init}
    /\ traceCursor = 1
    /\ tracePending = <<>>{ticks_init}

\* A step of the interpreter, hidden but for its calls, which wait to be
\* shown.
TraceInterpreter ==
    /\ tracePending = <<>>
    /\ {step}
    /\ tracePending' = told'.called
    /\ UNCHANGED {interpreter_held}

\* The first call not shown yet is the observation at the cursor.
TraceCall ==
    /\ tracePending # <<>>
    /\ traceCursor <= TraceLength
    /\ TraceCallIs(traceCursor, Head(tracePending)){on_time}
    /\ tracePending' = Tail(tracePending)
    /\ traceCursor' = traceCursor + 1
    /\ UNCHANGED {call_held}

\* An event from outside is the observation at the cursor.
TraceReceive ==
    /\ tracePending = <<>>
    /\ traceCursor <= TraceLength{on_time}
    /\ \E e \in Outside : TraceReceiveIs(traceCursor, e) /\ {arrive}(e)
    /\ traceCursor' = traceCursor + 1
    /\ UNCHANGED {receive_held}

\* A delayed send comes due, which no one sees but for the output it tells
\* where it was made out of the session (docs/adr/0214, D11), which waits to
\* be shown as a step's calls do.
TraceDue ==
    /\ tracePending = <<>>
    /\ \E i \in 1..DelayedCapacity : {due}(i)
    /\ tracePending' = told'.called
    /\ UNCHANGED {interpreter_held}

\* The calls of seams a macrostep left to make are made, which no one sees: a
\* seam is the chart's environment, not its host (docs/adr/0170).
TraceSeams ==
    /\ tracePending = <<>>
    /\ {seams}
    /\ UNCHANGED {seams_held}

\* The completion of a call of a seam that waits comes, which no one sees
\* either: it is the seam's answer (docs/adr/0243, D1).
TraceCompletion ==
    /\ tracePending = <<>>
    /\ {complete}
    /\ UNCHANGED {seams_held}
{tick_action}
TraceNext ==
    \/ TraceInterpreter
    \/ TraceCall
    \/ TraceReceive
    \/ TraceDue
    \/ TraceSeams
    \/ TraceCompletion{tick_next}

\* Violated by a behaviour that makes every observation: the run accepted.
{UNFINISHED} == traceCursor <= TraceLength
====
"#,
        length = run.observations.len(),
        interpreter_held = counted("traceCursor"),
        call_held = counted(model_vars),
        receive_held = counted("tracePending"),
        seams_held = counted("traceCursor, tracePending"),
    )
}

/// `run_text` with `altered` applied, read back as an observed run; or why it
/// is no altered run: a place past the run, an observation of another kind, a
/// field the kind does not have, a value that changes nothing, or one that
/// leaves no observed run (D5).
pub fn altered_run(run_text: &str, altered: &AlteredObservation) -> Result<ObservedRun, String> {
    let mut document: Value =
        serde_json::from_str(run_text).map_err(|e| format!("not an observed run: {e}"))?;
    let at = altered.observation;
    let Some(observation) = document
        .get_mut("observations")
        .and_then(Value::as_array_mut)
        .and_then(|observations| observations.get_mut(at))
    else {
        return Err(format!("the run has no observations[{at}]"));
    };
    let kind = observation
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if kind != altered.kind {
        return Err(format!(
            "observations[{at}] is a {kind} observation, and the alteration is of a {} \
             observation",
            altered.kind
        ));
    }
    if !observed_run::fields_of(kind).is_some_and(|fields| fields.contains(&altered.field.as_str()))
    {
        return Err(format!(
            "a {kind} observation does not say `{}`",
            altered.field
        ));
    }
    let recorded = observation
        .get(&altered.field)
        .cloned()
        .unwrap_or(Value::Null);
    if recorded == altered.value {
        return Err(format!(
            "observations[{at}] `{}` is given what the run says: the alteration changes nothing",
            altered.field
        ));
    }
    observation[altered.field.as_str()] = altered.value.clone();
    ObservedRun::from_json(&document.to_string())
        .map_err(|e| format!("the altered run is no observed run: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SEEN: &str = r#"{"record": "sce-observed-run", "v": 1, "observer": "a test", "observations": [
        {"kind": "call", "name": "open", "at": 0},
        {"kind": "receive", "event": "go", "at": 250},
        {"kind": "call", "name": "show", "arguments": {"count": 2, "big": false}},
        {"kind": "call", "name": "close", "at": 250}
    ]}"#;

    const CALLS: &str =
        "Call_close(UNIT)\n        | Call_open(UNIT)\n        | Call_show({big: Bool, count: Int})";

    fn types() -> ModelTypes {
        ModelTypes {
            call: parse_type(CALLS).expect("a type"),
            event: parse_type("Ev_(UNIT) | Ev_go(UNIT)").expect("a type"),
        }
    }

    fn seen() -> ObservedRun {
        ObservedRun::from_json(SEEN).expect("an observed run")
    }

    /// Turns red if a variant, a record, an optional value or a text is read
    /// as another type, or a type no observation is written as passes as one.
    #[test]
    fn a_models_type_is_read_as_snowcat_writes_it() {
        assert_eq!(
            parse_type(CALLS),
            Ok(Snowcat::Variants(vec![
                ("Call_close".to_string(), Snowcat::Unit),
                ("Call_open".to_string(), Snowcat::Unit),
                (
                    "Call_show".to_string(),
                    Snowcat::Record(vec![
                        ("big".to_string(), Snowcat::Bool),
                        ("count".to_string(), Snowcat::Int),
                    ])
                ),
            ]))
        );
        assert_eq!(parse_type("Str"), Ok(Snowcat::Str));
        assert_eq!(
            parse_type("Absent(UNIT) | Present(Seq(Int))"),
            Ok(Snowcat::Variants(vec![
                ("Absent".to_string(), Snowcat::Unit),
                ("Present".to_string(), Snowcat::Seq(Box::new(Snowcat::Int))),
            ]))
        );
        for (unwritten, refused) in [
            ("Set(Int)", "a set, which no observation is written as"),
            (
                "Int -> Int",
                "a function, which no observation is written as",
            ),
            (
                "$pending",
                "the alias `$pending`, which no observation is written as",
            ),
        ] {
            let ty = parse_type(unwritten).expect("a type");
            assert_eq!(writable(&ty), Err(refused.to_string()), "{unwritten}");
        }
        assert!(parse_type("{a Int}").is_err());
        assert!(parse_type("Int | Call_x(UNIT)").is_err());
        assert!(parse_type("Int Int").is_err());
    }

    /// The aliases a flat module declares, read in its text. Turns red if
    /// the alias of the events is read as the calls' or the text past the
    /// alias's end is read into it.
    #[test]
    fn the_types_of_a_models_calls_and_events_are_its_aliases() {
        let text = format!(
            "(*\n  @typeAlias: data = {{n: Int}};\n  @typeAlias: event =\n          Ev_(UNIT)\n        \
             | Ev_go(UNIT);\n  @typeAlias: call =\n          {CALLS};\n*)\n"
        );
        assert_eq!(ModelTypes::of("M", &text), Ok(types()));
        let none = ModelTypes::of("M", "@typeAlias: event = Ev_(UNIT);").expect_err("no calls");
        assert!(none.contains("M declares no type of its calls"), "{none}");
    }

    /// The types of a model that tells its sends out of the session among
    /// its calls (docs/adr/0214, D1), whose event `done` carries a count.
    fn sending() -> ModelTypes {
        ModelTypes {
            call: parse_type(&format!(
                "{CALLS} | {}({{to: Str, via: Str, event: $event}})",
                document_model::SEND_TAG
            ))
            .expect("a type"),
            event: parse_type("Ev_(UNIT) | Ev_go(UNIT) | Ev_done({n: Int})").expect("a type"),
        }
    }

    /// docs/adr/0214, D11: a model that tells its sends out of the session
    /// among its calls is read as any model is, and says it tells them.
    /// Turns red if such a model is refused again, or a model whose calls
    /// are the host's alone is read as one that tells its sends.
    #[test]
    fn a_model_that_tells_its_sends_is_read_with_them() {
        let text = format!(
            "(*\n  @typeAlias: data = {{n: Int}};\n  @typeAlias: event =\n          Ev_(UNIT)\n        \
             | Ev_go(UNIT)\n        | Ev_done({{n: Int}});\n  @typeAlias: call =\n          \
             {CALLS}\n        | {}({{to: Str, via: Str, event: $event}});\n*)\n",
            document_model::SEND_TAG
        );
        let read = ModelTypes::of("M", &text).expect("a model that sends");
        assert_eq!(read, sending());
        assert!(read.tells_sends());
        assert!(!types().tells_sends());
        assert!(!ModelTypes {
            call: Snowcat::Str,
            ..types()
        }
        .tells_sends());
    }

    /// docs/adr/0214, D11: a send seen of a model that tells its sends is
    /// the event it carries, its data that event's, shown as the next
    /// output of the step that told it: a call of the model's that is a
    /// `Send` carrying that event. Turns red if a send is written as none
    /// where the model tells it, read with data its event does not carry,
    /// compared as a call of the host, or a delayed send that comes due
    /// hides the output it tells.
    #[test]
    fn a_send_seen_is_the_next_output_of_the_model_that_tells_it() {
        let run = ObservedRun::from_json(
            r#"{"record": "sce-observed-run", "v": 1, "observer": "a test", "observations": [
                {"kind": "call", "name": "open"},
                {"kind": "send", "event": "done", "data": {"n": 2}},
                {"kind": "send", "event": "done", "data": {"m": 2}},
                {"kind": "send", "event": "go"}
            ]}"#,
        )
        .expect("an observed run");
        let found = values(&run, &sending()).expect("values");
        assert_eq!(
            found,
            vec![
                Some("Variant(\"Call_open\", UNIT)".to_string()),
                Some("Variant(\"Ev_done\", [n |-> 2])".to_string()),
                None,
                Some("Variant(\"Ev_go\", UNIT)".to_string()),
            ]
        );
        assert_eq!(
            values(&run, &types()).expect("values")[1],
            None,
            "a model that tells no send makes none that was seen"
        );
        let module = observed_module("M", &run, &found, None, false);
        assert!(
            module.contains(
                "TraceCallIs(i, c) ==\n    CASE i = 1 -> c = Variant(\"Call_open\", UNIT)\n    \
                 [] i = 2 -> VariantTag(c) = \"Send\" /\\ VariantGetUnsafe(\"Send\", c).event = \
                 Variant(\"Ev_done\", [n |-> 2])\n    [] i = 4 -> VariantTag(c) = \"Send\" /\\ \
                 VariantGetUnsafe(\"Send\", c).event = Variant(\"Ev_go\", UNIT)\n    [] OTHER -> \
                 FALSE\n"
            ),
            "{module}"
        );
        assert!(
            module.contains(
                "TraceDue ==\n    /\\ tracePending = <<>>\n    /\\ \\E i \\in 1..DelayedCapacity : \
                 Due(i)\n    /\\ tracePending' = told'.called\n    /\\ UNCHANGED traceCursor\n"
            ),
            "{module}"
        );
    }

    /// docs/adr/0190, the amendment of 2026-12-09: an event whose data the
    /// model types as one value is the variant of that value, written by its
    /// type, sent or received alike. Turns red if a value that is no record
    /// is written as none, a value of another kind is written as one, or an
    /// event that carries a value is read with none, or one that carries
    /// none with a value, as a value any behaviour makes.
    #[test]
    fn an_events_data_of_one_value_is_written_by_its_type() {
        let types = ModelTypes {
            event: parse_type(
                "Ev_(UNIT) | Ev_count(Int) | Ev_go(UNIT) | Ev_mode(Str) | Ev_seat(Seq(Int))",
            )
            .expect("a type"),
            ..sending()
        };
        let run = ObservedRun::from_json(
            r#"{"record": "sce-observed-run", "v": 1, "observer": "a test", "observations": [
                {"kind": "send", "event": "count", "data": 3},
                {"kind": "send", "event": "seat", "data": "A1"},
                {"kind": "receive", "event": "mode", "data": "open"},
                {"kind": "send", "event": "count", "data": "3"},
                {"kind": "send", "event": "count"},
                {"kind": "send", "event": "go", "data": 1}
            ]}"#,
        )
        .expect("an observed run");
        assert_eq!(
            values(&run, &types).expect("values"),
            vec![
                Some("Variant(\"Ev_count\", 3)".to_string()),
                Some("Variant(\"Ev_seat\", << 65, 49 >>)".to_string()),
                Some("Variant(\"Ev_mode\", \"open\")".to_string()),
                None,
                None,
                None,
            ]
        );
    }

    /// D4. Turns red if a value is written as another type's, or a value
    /// that is no value of the type is written as one.
    #[test]
    fn a_value_is_written_by_its_type() {
        assert_eq!(written(&Snowcat::Int, &json!(-3)), Some("-3".to_string()));
        assert_eq!(written(&Snowcat::Int, &json!(true)), None);
        assert_eq!(
            written(&Snowcat::Bool, &json!(false)),
            Some("FALSE".to_string())
        );
        assert_eq!(
            written(&Snowcat::Str, &json!("low")),
            Some("\"low\"".to_string())
        );
        assert_eq!(written(&Snowcat::Str, &json!("l\u{f6}w")), None);
        let text = Snowcat::Seq(Box::new(Snowcat::Int));
        assert_eq!(
            written(&text, &json!("hi")),
            Some("<< 104, 105 >>".to_string())
        );
        assert_eq!(
            written(&text, &json!([1, 2])),
            Some("<< 1, 2 >>".to_string())
        );
        assert_eq!(written(&text, &json!([])), Some("<<>>".to_string()));
        assert_eq!(written(&text, &json!([1, "a"])), None);
        let record = Snowcat::Record(vec![
            ("big".to_string(), Snowcat::Bool),
            ("count".to_string(), Snowcat::Int),
        ]);
        assert_eq!(
            written(&record, &json!({"count": 2, "big": true})),
            Some("[big |-> TRUE, count |-> 2]".to_string())
        );
        assert_eq!(written(&record, &json!({"count": 2})), None);
        assert_eq!(
            written(&record, &json!({"count": 2, "big": true, "x": 1})),
            None
        );
        let optional = parse_type("Absent(UNIT) | Present(Int)").expect("a type");
        assert_eq!(
            written(&optional, &json!(null)),
            Some("Variant(\"Absent\", UNIT)".to_string())
        );
        assert_eq!(
            written(&optional, &json!(4)),
            Some("Variant(\"Present\", 4)".to_string())
        );
        assert!(writable(&optional).is_ok());
        let union = parse_type("Case_a(UNIT) | Case_b({n: Int})").expect("a type");
        assert!(writable(&union).is_err());
        assert!(writable(&Snowcat::Set(Box::new(Snowcat::Int))).is_err());
    }

    /// Turns red if an observation the model has is written as another value,
    /// or one it has not (an unknown call, data on an event that carries
    /// none, a send) is written as a value any behaviour makes.
    #[test]
    fn each_observation_is_the_models_value_or_none() {
        let found = values(&seen(), &types()).expect("values");
        assert_eq!(
            found,
            vec![
                Some("Variant(\"Call_open\", UNIT)".to_string()),
                Some("Variant(\"Ev_go\", UNIT)".to_string()),
                Some("Variant(\"Call_show\", [big |-> FALSE, count |-> 2])".to_string()),
                Some("Variant(\"Call_close\", UNIT)".to_string()),
            ]
        );
        let other = ObservedRun::from_json(
            r#"{"record": "sce-observed-run", "v": 1, "observer": "a test", "observations": [
                {"kind": "call", "name": "wave"},
                {"kind": "receive", "event": "go", "data": {"n": 1}},
                {"kind": "send", "event": "done"},
                {"kind": "call", "name": "open", "arguments": {"n": 1}}
            ]}"#,
        )
        .expect("an observed run");
        assert_eq!(values(&other, &types()), Ok(vec![None, None, None, None]));
        let no_calls = ModelTypes {
            call: Snowcat::Str,
            ..types()
        };
        assert_eq!(
            values(&seen(), &no_calls).expect("values")[0],
            None,
            "a model that makes no call makes none that was seen"
        );
        let union = ModelTypes {
            call: parse_type("Call_open(UNIT) | Call_show({kind: Case_a(UNIT) | Case_b(UNIT)})")
                .expect("a type"),
            ..types()
        };
        let refused = values(&seen(), &union).expect_err("a union is not written");
        assert!(
            refused.starts_with("observations[2] (call show)"),
            "{refused}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S17: a send seen is the
    /// output of a send out of the session or of a send to an instance of an
    /// open machine where the model tells those, read by the event either
    /// carries, and a model that tells them tells sends. Turns red if a send
    /// to an instance cannot be the send seen, or is one where the model
    /// tells none.
    #[test]
    fn a_send_seen_may_be_a_send_to_an_instance() {
        let run = ObservedRun::from_json(
            r#"{"record": "sce-observed-run", "v": 1, "observer": "a test", "observations": [
                {"kind": "send", "event": "done"}
            ]}"#,
        )
        .expect("an observed run");
        let found = [Some("Variant(\"Ev_done\", UNIT)".to_string())];
        let module = observed_module("M", &run, &found, None, true);
        assert!(
            module.contains(
                "(VariantTag(c) = \"Send\" /\\ VariantGetUnsafe(\"Send\", c).event = \
                 Variant(\"Ev_done\", UNIT)) \\/ (VariantTag(c) = \"SendInstance\" /\\ \
                 VariantGetUnsafe(\"SendInstance\", c).event = Variant(\"Ev_done\", UNIT))"
            ),
            "{module}"
        );
        let alone = observed_module("M", &run, &found, None, false);
        assert!(!alone.contains("SendInstance"), "{alone}");
        let instances = ModelTypes {
            call: parse_type(
                "Call_open(UNIT) | SendInstance({machine: Str, instance: Seq(Int), event: $event})",
            )
            .expect("a type"),
            ..types()
        };
        assert!(instances.tells_instance_sends() && instances.tells_sends());
        assert!(!types().tells_sends());
    }

    /// D2. Turns red if a step's calls are shown other than one at a time
    /// before anything else happens, or a receive, a due send, a call of a
    /// seam or a step is taken while a call waits, a chart's calls of seams
    /// are no hidden step, or an observation is compared at another place.
    #[test]
    fn an_observed_module_shows_a_steps_calls_one_at_a_time() {
        let run = seen();
        let found = values(&run, &types()).expect("values");
        let module = observed_module("M", &run, &found, None, false);
        assert!(module.starts_with("---- MODULE MObserved ----"), "{module}");
        assert!(module.contains("\nEXTENDS M\n"), "{module}");
        assert!(module.contains("TraceLength == 4\n"), "{module}");
        assert!(
            module.contains(
                "\\* @type: (Int, $call) => Bool;\nTraceCallIs(i, c) ==\n    CASE i = 1 -> c = \
                 Variant(\"Call_open\", UNIT)\n    [] i = 3 -> c = Variant(\"Call_show\", [big |-> \
                 FALSE, count |-> 2])\n    [] i = 4 -> c = Variant(\"Call_close\", UNIT)\n    [] \
                 OTHER -> FALSE\n"
            ),
            "{module}"
        );
        assert!(
            module.contains(
                "\\* @type: (Int, $event) => Bool;\nTraceReceiveIs(i, e) ==\n    CASE i = 2 -> e = \
                 Variant(\"Ev_go\", UNIT)\n    [] OTHER -> FALSE\n"
            ),
            "{module}"
        );
        assert!(
            module.contains(
                "TraceInterpreter ==\n    /\\ tracePending = <<>>\n    /\\ Step\n    /\\ \
                 tracePending' = told'.called\n    /\\ UNCHANGED traceCursor\n"
            ),
            "{module}"
        );
        assert!(
            module.contains(
                "TraceCall ==\n    /\\ tracePending # <<>>\n    /\\ traceCursor <= TraceLength\n    \
                 /\\ TraceCallIs(traceCursor, Head(tracePending))\n    /\\ tracePending' = \
                 Tail(tracePending)\n    /\\ traceCursor' = traceCursor + 1\n    /\\ UNCHANGED vars\n"
            ),
            "{module}"
        );
        assert!(
            module.contains(
                "TraceReceive ==\n    /\\ tracePending = <<>>\n    /\\ traceCursor <= TraceLength\n    \
                 /\\ \\E e \\in Outside : TraceReceiveIs(traceCursor, e) /\\ Arrive(e)\n"
            ),
            "{module}"
        );
        assert!(
            module.contains(
                "TraceDue ==\n    /\\ tracePending = <<>>\n    /\\ \\E i \\in 1..DelayedCapacity : \
                 Due(i)\n    /\\ tracePending' = told'.called\n    /\\ UNCHANGED traceCursor\n"
            ),
            "{module}"
        );
        assert!(
            module.contains(
                "TraceSeams ==\n    /\\ tracePending = <<>>\n    /\\ Call\n    \
                 /\\ UNCHANGED <<traceCursor, tracePending>>\n"
            ),
            "{module}"
        );
        assert!(
            module.contains("    \\/ TraceDue\n    \\/ TraceSeams\n"),
            "{module}"
        );
        assert!(module.contains("TraceInit ==\n    /\\ Init\n"), "{module}");
        assert!(
            module.contains("\nTraceUnfinished == traceCursor <= TraceLength\n===="),
            "{module}"
        );
        assert!(!module.contains("traceTicks"), "{module}");
        assert!(!module.contains("RECURSIVE"), "{module}");
    }

    /// D6. Turns red if a time is not taken at the tick it falls in, rounded
    /// down, or the ticks are not bounded by the next time stated, or the
    /// timed module's steps are not the ones read.
    #[test]
    fn a_timed_observed_module_takes_each_time_at_its_tick() {
        let run = seen();
        let found = values(&run, &types()).expect("values");
        let module = observed_module("MTimed", &run, &found, Some(100), false);
        assert!(
            module.contains(
                "TraceAt(i) ==\n    CASE i = 1 -> 0\n    [] i = 2 -> 2\n    [] i = 4 -> 2\n    [] \
                 OTHER -> -1\n"
            ),
            "{module}"
        );
        assert!(
            module.contains(
                "TraceNextAt(i) ==\n    CASE i = 1 -> 0\n    [] i = 2 -> 2\n    [] i = 3 -> 2\n    \
                 [] i = 4 -> 2\n    [] OTHER -> -1\n"
            ),
            "{module}"
        );
        assert!(
            module.contains("TraceOnTime(i) == TraceAt(i) < 0 \\/ TraceAt(i) = traceTicks\n"),
            "{module}"
        );
        for named in [
            "    /\\ TimedInit\n",
            "    /\\ TimedStep\n",
            "TimedArrive(e)",
            "TimedDue(i)",
            "    /\\ TimedCall\n",
            "    /\\ TimedComplete\n",
            "    \\/ TraceCompletion\n",
            "    /\\ UNCHANGED <<timedVars, traceTicks>>\n",
            "    /\\ traceTicks = 0",
            "       ELSE /\\ traceTicks < TraceNextAt(traceCursor)\n",
            "    \\/ TraceTick\n",
        ] {
            assert!(module.contains(named), "{named}\n{module}");
        }
        assert_eq!(
            module.matches("    /\\ TraceOnTime(traceCursor)\n").count(),
            2,
            "{module}"
        );
    }

    fn altered(at: usize, kind: &str, field: &str, value: Value) -> AlteredObservation {
        serde_json::from_value(
            json!({"observation": at, "kind": kind, "field": field, "value": value}),
        )
        .expect("an alteration")
    }

    /// D5. Turns red if an alteration changes more than its field, or one
    /// that names another kind, a field its kind has not, or changes nothing
    /// passes.
    #[test]
    fn an_altered_observed_run_has_one_field_changed() {
        let run = altered_run(SEEN, &altered(2, "call", "name", json!("close"))).expect("a run");
        assert_eq!(run.observations[2].observed.named(), "close");
        assert_eq!(run.observations[0], seen().observations[0]);
        assert_eq!(run.observations[3], seen().observations[3]);
        let refused = |alteration: AlteredObservation, phrase: &str| {
            let why = altered_run(SEEN, &alteration).expect_err("refused");
            assert!(why.contains(phrase), "{phrase:?}: {why}");
        };
        refused(
            altered(1, "call", "name", json!("x")),
            "observations[1] is a receive observation",
        );
        refused(
            altered(1, "receive", "arguments", json!({})),
            "a receive observation does not say `arguments`",
        );
        refused(
            altered(0, "call", "name", json!("open")),
            "the alteration changes nothing",
        );
        refused(altered(9, "call", "name", json!("x")), "no observations[9]");
        refused(
            altered(3, "call", "at", json!(100)),
            "the altered run is no observed run",
        );
    }

    #[test]
    fn an_observation_is_named_by_its_place_kind_and_name() {
        assert_eq!(named(&seen(), 1), "observations[1] (receive go)");
        assert_eq!(named(&seen(), 7), "observations[7]");
        assert_eq!(receives(&seen()), 1);
    }

    /// A value of the saved form is the model's value of its type
    /// (docs/adr/0156, D17): a 64-bit integer from the text of its digits,
    /// which TLC cannot hold past 32 bits, and a union's value as the case its
    /// tag names, its other members that case's fields. Turns red if a text
    /// that is no integer's digits is read as one, a value past TLC's integers
    /// is not found, or a union's value is read under a case its tag does not
    /// name.
    #[test]
    fn a_saved_value_is_the_models_value_of_its_type() {
        let int = Snowcat::Int;
        assert_eq!(
            saved_written(&int, &json!("9007199254740993")),
            Some(("9007199254740993".to_string(), Found { past_tlc: true }))
        );
        assert_eq!(
            saved_written(&int, &json!(5)),
            Some(("5".to_string(), Found::default()))
        );
        assert_eq!(
            saved_written(&int, &json!("-2147483648")),
            Some(("-2147483648".to_string(), Found::default()))
        );
        for no_digits in ["007", "-0", "", "+5", "5x", "-"] {
            assert_eq!(saved_written(&int, &json!(no_digits)), None, "{no_digits}");
        }
        assert_eq!(
            written(&int, &json!("5")),
            None,
            "an observation writes a number"
        );
        let shape = parse_type(&format!(
            "{}({{r: Int}}) | {}(UNIT)",
            document_model::case_tag("circle"),
            document_model::case_tag("none")
        ))
        .expect("a type");
        assert_eq!(saved_writable(&shape), Ok(()));
        assert!(writable(&shape).is_err());
        assert_eq!(
            saved_written(&shape, &json!({"kind": "circle", "r": 2})).map(|(text, _)| text),
            Some(r#"Variant("Case_circle", [r |-> 2])"#.to_string())
        );
        assert_eq!(
            saved_written(&shape, &json!({"kind": "none"})).map(|(text, _)| text),
            Some(r#"Variant("Case_none", UNIT)"#.to_string())
        );
        for confused in [
            json!({"kind": "none", "r": 2}),
            json!({"kind": "circle"}),
            json!({"kind": "square", "r": 2}),
            json!({"kind": "circle", "r": 2, "s": 3}),
        ] {
            assert_eq!(saved_written(&shape, &confused), None, "{confused}");
        }
    }

    /// An event or a call of a run trace is the variant its tag names, with
    /// the data or the arguments in the saved form; an event's data one
    /// value, a record's fields or the value itself. Turns red if data are
    /// read for a variant that carries none, none for one that carries a
    /// value, or a value of the saved form is written as another.
    #[test]
    fn a_saved_variant_carries_its_data_in_the_saved_form() {
        let ty =
            parse_type("Ev_count(Int) | Ev_go({amount: Int}) | Ev_stop(UNIT)").expect("a type");
        let amount = json!({"amount": "4294967296"});
        assert_eq!(
            saved_variant(&ty, "Ev_count", Some(&json!("4294967296"))),
            Ok(Some((
                r#"Variant("Ev_count", 4294967296)"#.to_string(),
                Found { past_tlc: true }
            )))
        );
        assert_eq!(
            saved_variant(&ty, "Ev_count", Some(&json!(3))),
            Ok(Some((
                r#"Variant("Ev_count", 3)"#.to_string(),
                Found::default()
            )))
        );
        assert_eq!(saved_variant(&ty, "Ev_count", None), Ok(None));
        assert_eq!(saved_variant(&ty, "Ev_count", Some(&json!(true))), Ok(None));
        assert_eq!(
            saved_variant(&ty, "Ev_go", Some(&amount)),
            Ok(Some((
                r#"Variant("Ev_go", [amount |-> 4294967296])"#.to_string(),
                Found { past_tlc: true }
            )))
        );
        assert_eq!(
            saved_variant(&ty, "Ev_stop", None),
            Ok(Some((
                r#"Variant("Ev_stop", UNIT)"#.to_string(),
                Found::default()
            )))
        );
        assert_eq!(saved_variant(&ty, "Ev_go", None), Ok(None));
        assert_eq!(saved_variant(&ty, "Ev_stop", Some(&amount)), Ok(None));
        assert_eq!(saved_variant(&ty, "Ev_other", None), Ok(None));
    }
}
