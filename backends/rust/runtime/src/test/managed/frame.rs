// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The frames of the protocol (docs/adr/0247, D3): what the program of a suite
//! writes for a test manager, `schemas/sce-test-run-frame.v1.schema.json`, each
//! a JSON object on a line of its own, in the JSON Canonicalization Scheme, with
//! an integer as the text of its digits.

use super::outlet::Counts;
use super::{TEST_RUN_BACKEND, TEST_RUN_PROTOCOL, TEST_RUN_RUNTIME_DIGEST};
use crate::json::{self, Value};
use crate::test::{
    Clock, Execute, Feature, Features, Instant, MessageContent, ModuleParameter,
    ModuleParameterType, Refusal, Refusals, RunFailure, Suite, TestCaseResult, TestLogEvent,
    TestLogRecord, TraceMessage,
};

/// A member of an object, with its name.
type Member = (String, Value);

fn text(value: &str) -> Value {
    Value::Text(value.to_string())
}

fn member(name: &str, value: Value) -> Member {
    (name.to_string(), value)
}

/// A count, an instant or a bound: the text of its digits.
fn count(value: impl ToString) -> Value {
    Value::Text(value.to_string())
}

fn names<'n>(names: impl IntoIterator<Item = &'n str>) -> Value {
    Value::Array(names.into_iter().map(text).collect())
}

/// The frame of the kind `kind` with `members`.
fn frame(kind: &str, mut members: Vec<Member>) -> Value {
    members.push(member("kind", text(kind)));
    Value::Object(members)
}

/// The line `frame` is written as, its line feed with it.
///
/// # Panics
///
/// When a value of a message in it has no canonical text, which no canonical
/// value is without ([`crate::test::canonical`]).
pub(super) fn line(frame: &Value) -> Vec<u8> {
    let mut line = json::write_canonical(frame)
        .unwrap_or_else(|refused| panic!("a frame has no canonical text: {refused}"))
        .into_bytes();
    line.push(b'\n');
    line
}

/// `hello`: who the program is and what it speaks. `source_hash` is the digest
/// of the documents the unit of `suite` was generated from.
pub(super) fn hello(suite: &Suite, source_hash: &str) -> Value {
    let mut said = vec![
        member("name", text(&suite.name)),
        member("source_hash", text(source_hash)),
    ];
    if let Some(version) = &suite.version {
        said.push(member("version", text(version)));
    }
    frame(
        "hello",
        vec![
            member("protocols", names([TEST_RUN_PROTOCOL])),
            member("suite", Value::Object(said)),
            member("backend", text(TEST_RUN_BACKEND)),
            member("generator", text(TEST_RUN_RUNTIME_DIGEST)),
        ],
    )
}

/// `suite`: what the suite asks a person for, and what `world` selects of it.
pub(super) fn suite(suite: &Suite, world: &Features) -> Value {
    let features = suite.features.iter().map(feature).collect();
    let parameters = suite.module_parameters.iter().map(module_parameter);
    let test_cases = suite.test_cases(world).into_iter();
    frame(
        "suite",
        vec![
            member("features", Value::Array(features)),
            member("module_parameters", Value::Array(parameters.collect())),
            member(
                "test_cases",
                Value::Array(test_cases.map(|one| test_case(one, world)).collect()),
            ),
        ],
    )
}

fn feature(feature: &Feature) -> Value {
    Value::Object(vec![
        member("name", text(&feature.name)),
        member(
            "requires",
            names(feature.requires.iter().map(String::as_str)),
        ),
    ])
}

fn module_parameter(parameter: &ModuleParameter) -> Value {
    let mut members = vec![
        member("name", text(&parameter.id)),
        member("type", parameter_type(&parameter.parameter_type)),
        member("secret", Value::Bool(parameter.secret)),
    ];
    if let Some(default) = &parameter.default {
        members.push(member("default", default.clone()));
    }
    if let Some(description) = &parameter.description {
        members.push(member("description", text(description)));
    }
    Value::Object(members)
}

fn parameter_type(parameter_type: &ModuleParameterType) -> Value {
    let bounded =
        |base: &str, bound: &usize| vec![member("base", text(base)), member("bound", count(bound))];
    Value::Object(match parameter_type {
        ModuleParameterType::Bool => vec![member("base", text("bool"))],
        ModuleParameterType::Integer(integer) => vec![member("base", text(integer.name()))],
        ModuleParameterType::Text { bound } => bounded("string", bound),
        ModuleParameterType::Bytes { bound } => bounded("bytes", bound),
        ModuleParameterType::Enum { name, variants } => vec![
            member("base", text("enum")),
            member("name", text(name)),
            member("variants", names(variants.iter().map(String::as_str))),
        ],
    })
}

fn test_case(execute: &Execute, world: &Features) -> Value {
    let test_case = &execute.test_case;
    let mut members = vec![
        member("name", text(&test_case.name)),
        member("selected", Value::Bool(execute.is_selected(world))),
        member("module_parameters", names(test_case.component_values())),
        member("test_bed_values", names(test_case.test_bed_values())),
    ];
    if let Some(description) = &test_case.description {
        members.push(member("description", text(description)));
    }
    if let Some(guard) = execute.guard {
        members.push(member("guard_us", count(guard)));
    }
    Value::Object(members)
}

/// `started`: the clock `clock` of the run of `test_case` stands at 0.
pub(super) fn started(test_case: &str, clock: Clock) -> Value {
    let mut members = vec![member("test_case", text(test_case))];
    match clock {
        Clock::Virtual => members.push(member("clock", text("virtual"))),
        Clock::Real { utc_us } => {
            members.push(member("clock", text("real")));
            members.push(member("utc_us", count(utc_us)));
        }
    }
    frame("started", members)
}

/// `record`: a record of the test log. Beside the one of octets that came in and
/// no codec read stands why, which a test log does not hold (docs/adr/0247, D8).
pub(super) fn record(record: &TestLogRecord) -> Value {
    let mut members = vec![member("record", record.to_value())];
    if let TestLogEvent::MessageDetected {
        content: MessageContent::Unreadable { why, .. },
        ..
    } = &record.event
    {
        members.push(member("detail", text(why)));
    }
    frame("record", members)
}

/// Which way a message crossed the system adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Direction {
    /// The run took it.
    Input,
    /// The adapter took it.
    Output,
}

/// `crossing`: a message that crossed the system adapter.
pub(super) fn crossing(direction: Direction, message: &TraceMessage) -> Value {
    let direction = match direction {
        Direction::Input => "input",
        Direction::Output => "output",
    };
    frame(
        "crossing",
        vec![
            member("direction", text(direction)),
            member("crossing", message.to_value()),
        ],
    )
}

/// `unsent`: a message the system adapter did not take, in the place of its
/// `crossing`.
pub(super) fn unsent(message: &TraceMessage) -> Value {
    frame("unsent", vec![member("unsent", message.to_value())])
}

/// The `end` with the outcome `outcome` and `members`.
fn end(outcome: &str, mut members: Vec<Member>) -> Value {
    members.push(member("outcome", text(outcome)));
    frame("end", members)
}

/// The `end` of a `describe` that was answered.
pub(super) fn described() -> Value {
    end("described", Vec::new())
}

/// The `end` of a `check` that found nothing to refuse.
pub(super) fn accepted() -> Value {
    end("accepted", Vec::new())
}

/// The `end` of a request that is refused, with each of `refusals`.
pub(super) fn refused(refusals: &Refusals) -> Value {
    let refusal = |refusal: &Refusal| {
        Value::Object(vec![
            member("subject", text(refusal.misfit.subject())),
            member("name", text(&refusal.name)),
            member("reason", text(refusal.misfit.reason())),
            member("detail", text(&refusal.detail)),
        ])
    };
    let refusals = refusals.all().iter().map(refusal).collect();
    end("refused", vec![member("refusals", Value::Array(refusals))])
}

/// The counts every `end` of a run states.
fn told(counts: &Counts) -> Vec<Member> {
    vec![
        member("records", count(counts.records)),
        member("crossings", count(counts.crossings)),
    ]
}

/// The `end` of a run whose test case ended, as `result` says.
pub(super) fn verdict(result: &TestCaseResult, counts: &Counts) -> Value {
    let mut members = told(counts);
    members.push(member("verdict", text(result.verdict.name())));
    if let Some(error) = &result.error {
        members.push(member(
            "error",
            Value::Object(vec![
                member("cause", text(error.cause.name())),
                member("detail", text(&error.to_string())),
            ]),
        ));
    }
    end("verdict", members)
}

/// The `end` of a run the test system failed in, at `at` where its test case had
/// started.
pub(super) fn failed(failure: &RunFailure, at: Option<Instant>, counts: &Counts) -> Value {
    let class = failure.class.name();
    // The words are the adapter's, which is asked for some and may give none;
    // a frame without any is none of the protocol.
    let detail = if failure.detail.is_empty() {
        class
    } else {
        &failure.detail
    };
    let mut stated = vec![member("class", text(class)), member("detail", text(detail))];
    if let Some(system_port) = failure
        .system_port
        .as_deref()
        .filter(|port| !port.is_empty())
    {
        stated.push(member("system_port", text(system_port)));
    }
    let mut members = told(counts);
    members.push(member("failure", Value::Object(stated)));
    members.push(member("unsent", count(counts.unsent)));
    members.push(member("lost", count(counts.lost)));
    members.extend(at.map(|at| member("at", count(at))));
    end("failed", members)
}

/// The `end` of a run that was stopped, as `by` says, at `at` where its test case
/// had started.
pub(super) fn stopped(by: &str, at: Option<Instant>, counts: &Counts) -> Value {
    let mut members = told(counts);
    members.push(member("by", text(by)));
    members.push(member("lost", count(counts.lost)));
    members.extend(at.map(|at| member("at", count(at))));
    end("stopped", members)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test::{AdapterFailure, FailureClass, IntegerType};

    fn written(value: &Value) -> String {
        json::write_canonical(value).expect("a frame has one text")
    }

    /// Each type a module parameter may have is said with what a person fills it
    /// in by: the bound in bytes, or the values an enum has.
    #[test]
    fn a_type_is_said_with_what_holds_a_value_of_it() {
        let choice = ModuleParameterType::Enum {
            name: "mode".to_string(),
            variants: vec!["idle".to_string(), "active".to_string()],
        };
        for (said, expected) in [
            (ModuleParameterType::Bool, "{\"base\":\"bool\"}"),
            (
                ModuleParameterType::Integer(IntegerType::Uint64),
                "{\"base\":\"uint64\"}",
            ),
            (
                ModuleParameterType::Text { bound: 64 },
                "{\"base\":\"string\",\"bound\":\"64\"}",
            ),
            (
                ModuleParameterType::Bytes { bound: 16 },
                "{\"base\":\"bytes\",\"bound\":\"16\"}",
            ),
            (
                choice,
                "{\"base\":\"enum\",\"name\":\"mode\",\"variants\":[\"idle\",\"active\"]}",
            ),
        ] {
            assert_eq!(written(&parameter_type(&said)), expected);
        }
    }

    /// A run on a real clock says the instant of the day it started at; one on a
    /// virtual clock has none.
    #[test]
    fn a_real_clock_says_when_it_started() {
        let utc_us = 1_700_000_000_000_000;
        assert_eq!(
            written(&started("asks", Clock::Real { utc_us })),
            "{\"clock\":\"real\",\"kind\":\"started\",\"test_case\":\"asks\",\
             \"utc_us\":\"1700000000000000\"}"
        );
        assert_eq!(
            written(&started("asks", Clock::Virtual)),
            "{\"clock\":\"virtual\",\"kind\":\"started\",\"test_case\":\"asks\"}"
        );
    }

    /// What an adapter left empty is no member of the frame, whose texts say
    /// something: the class stands for the words of it, and a port of no name is
    /// none.
    #[test]
    fn a_failure_with_no_words_says_its_class() {
        let wordless = RunFailure {
            class: FailureClass::Adapter(AdapterFailure::AdapterFailed),
            system_port: Some(String::new()),
            detail: String::new(),
        };
        let lost_one = Counts {
            lost: 1,
            ..Counts::default()
        };
        assert_eq!(
            written(&failed(&wordless, None, &lost_one)),
            "{\"crossings\":\"0\",\
             \"failure\":{\"class\":\"adapter-failed\",\"detail\":\"adapter-failed\"},\
             \"kind\":\"end\",\"lost\":\"1\",\"outcome\":\"failed\",\"records\":\"0\",\
             \"unsent\":\"0\"}"
        );
    }
}
