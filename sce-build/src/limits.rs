// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The bounds a deployment chooses: `sce:limit`.
//!
//! A `sce-static` machine keeps every list and string in a fixed capacity, and
//! an imported algorithm keeps its result buffer in one: the number is part of
//! what the document means, since a write past it is refused the same way on
//! every backend. A document writes the number it is built with. When the same
//! document has to be built larger for a deployment that holds more (a team
//! calendar on a server rather than a room on a microcontroller), it cannot be
//! copied and edited: the machine and the algorithms it calls name their
//! bounds in several files, which have to move together or the build is
//! refused (a list variable may not be smaller than what an algorithm returns).
//!
//! `sce:limit="name"` writes that connection. An element that carries a
//! `capacity` (a list variable or buffer), a `returns-max-size` (an
//! algorithm's return) or a `sce:max-size` (the text a schema's field holds,
//! in a record and in the event that carries it) and `sce:limit` takes the
//! number the deployment gave the
//! name when it gave one, and the number the element wrote when it did not. So
//! one name moves every bound that has to move with it, wherever it is written,
//! and a document built without a deployment is the document as written.
//!
//! The deployment's numbers are given to the generator (`sce-codegen --limit
//! name=N`, repeatable, or [`scope`] for a build script), and they are part of
//! what the `source-hash` of the files it writes says (`forge::drift`), so a
//! tree built larger cannot pass for the tree built as written.
//!
//! A build writes its numbers once, in a limits file every command of the
//! build is given (`sce-codegen --limits FILE`, [`Limits::from_file_text`],
//! `schemas/sce-limits.v1.schema.json`; docs/adr/0050, the amendment of
//! 2026-12-08), so the command that generates a document and the command
//! that judges it read one list. A `--limit name=N` of one command line is
//! laid over the file's by its name ([`Limits::overlaid`]).
//!
//! The numbers a generator is given are kept for the thread that runs it, not
//! for the process: the parsers that read a bound are many and deep, and a
//! parameter to each would be a second way to say what one scope says; and a
//! test that builds a document larger runs beside tests that build it as
//! written.
//!
//! A limit is an input of the generation (docs/adr/0189, D1): [`resolve`] is
//! the one accessor that reads it, and records each read in the recordings
//! open on the thread ([`crate::query`]), so a fact computed from a bound is
//! given again only while the name resolves to the number it got.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// The stability of the limits file (`SCE_WIRE_CONTRACTS.md`), which the
/// header of `schemas/sce-limits.v1.schema.json` repeats.
pub const LIMITS_SCHEMA_STATUS: &str = "pre-release";

/// The version of the limits file [`Limits::from_file_text`] reads.
const FILE_VERSION: u64 = 1;

/// The numbers a deployment gave its named bounds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Limits {
    values: BTreeMap<String, u32>,
}

/// Why a `name=N` was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LimitError {
    /// There was no `=`: the text is not a `name=N`.
    NoEquals(String),
    /// A name is a lower-case word of letters, digits and underscores that starts
    /// with a letter, which is what an XML attribute can spell without quoting.
    BadName(String),
    /// The number is a positive whole number that fits 32 bits, as every bound is.
    BadNumber { name: String, value: String },
    /// The name was given twice, with two numbers.
    Twice(String),
}

impl std::fmt::Display for LimitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoEquals(text) => write!(f, "`{text}` is not a limit: write name=N"),
            Self::BadName(name) => write!(
                f,
                "`{name}` is not a limit name: a lower-case letter, then lower-case letters, \
                 digits and underscores"
            ),
            Self::BadNumber { name, value } => write!(
                f,
                "limit `{name}` is `{value}`, which is not a positive whole number that fits \
                 32 bits"
            ),
            Self::Twice(name) => write!(f, "limit `{name}` is given twice"),
        }
    }
}

impl std::error::Error for LimitError {}

/// Whether `text` is a limit's name: a lower-case letter, then lower-case
/// letters, digits and underscores.
pub(crate) fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

impl Limits {
    /// No limits: every document is built as written.
    pub fn none() -> Self {
        Self::default()
    }

    /// One `name=N` more.
    pub fn with(mut self, name: &str, value: u32) -> Result<Self, LimitError> {
        if !is_name(name) {
            return Err(LimitError::BadName(name.to_string()));
        }
        if value == 0 {
            return Err(LimitError::BadNumber {
                name: name.to_string(),
                value: value.to_string(),
            });
        }
        if self.values.insert(name.to_string(), value).is_some() {
            return Err(LimitError::Twice(name.to_string()));
        }
        Ok(self)
    }

    /// The limits written as `name=N` words, as the command line gives them.
    pub fn parse<I, S>(words: I) -> Result<Self, LimitError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut limits = Self::none();
        for word in words {
            let word = word.as_ref();
            let (name, value) = word
                .split_once('=')
                .ok_or_else(|| LimitError::NoEquals(word.to_string()))?;
            let number = value
                .parse::<u32>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or_else(|| LimitError::BadNumber {
                    name: name.to_string(),
                    value: value.to_string(),
                })?;
            limits = limits.with(name, number)?;
        }
        Ok(limits)
    }

    /// The limits a JSON object holds, a positive whole number that fits 32
    /// bits by each name, as a limits file and an implementation of a seams
    /// manifest write them; or every entry of it that is no limit.
    pub fn from_object(
        given: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<Self, Vec<LimitError>> {
        let mut limits = Self::none();
        let mut refused = Vec::new();
        for (name, value) in given {
            let taken = value
                .as_u64()
                .and_then(|number| u32::try_from(number).ok())
                .filter(|number| *number > 0)
                .ok_or_else(|| LimitError::BadNumber {
                    name: name.clone(),
                    value: value.to_string(),
                })
                .and_then(|number| std::mem::take(&mut limits).with(name, number));
            match taken {
                Ok(more) => limits = more,
                Err(error) => refused.push(error),
            }
        }
        if refused.is_empty() {
            Ok(limits)
        } else {
            Err(refused)
        }
    }

    /// The limits of a limits file, the one place a build writes them
    /// (`sce-codegen --limits FILE`, `schemas/sce-limits.v1.schema.json`;
    /// docs/adr/0050, the amendment of 2026-12-08): a JSON object of `v`, the
    /// version, and `limits`, the number of each bound by its name. Or every
    /// reason `text` is no such file.
    pub fn from_file_text(text: &str) -> Result<Self, Vec<String>> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|error| vec![format!("it is not JSON: {error}")])?;
        let Some(file) = value.as_object() else {
            return Err(vec![
                "it is not a JSON object of `v` and `limits`".to_string()
            ]);
        };
        let mut problems = Vec::new();
        match file.get("v") {
            Some(version) if version.as_u64() == Some(FILE_VERSION) => {}
            Some(version) => problems.push(format!(
                "v is {version}, and the version read is {FILE_VERSION}"
            )),
            None => problems.push("missing key v".to_string()),
        }
        for key in file.keys() {
            if !matches!(key.as_str(), "v" | "limits") {
                problems.push(format!("unknown key {key}"));
            }
        }
        let mut limits = Self::none();
        match file.get("limits").map(|given| (given, given.as_object())) {
            None => problems.push("missing key limits".to_string()),
            Some((given, None)) => problems.push(format!(
                "limits is {given}, and what it holds is the number of each bound it moves, \
                 by its name"
            )),
            Some((_, Some(given))) => match Self::from_object(given) {
                Ok(written) => limits = written,
                Err(refused) => problems.extend(refused.iter().map(LimitError::to_string)),
            },
        }
        if problems.is_empty() {
            Ok(limits)
        } else {
            Err(problems)
        }
    }

    /// These limits with `over` laid on them: each name `over` gives takes its
    /// number, and every other name keeps the one it has. How the limits of a
    /// command line are laid on the build's file (`--limit` on `--limits`).
    pub fn overlaid(mut self, over: Limits) -> Self {
        self.values.extend(over.values);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// The names given, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }

    /// The limits as one text, the same for the same limits whatever order they
    /// were given in: what the `source-hash` of a tree built with them folds in.
    pub fn canonical(&self) -> String {
        self.values
            .iter()
            .map(|(name, value)| format!("{name}={value}\n"))
            .collect()
    }

    /// The limits as the command line gives them, one `name=N` each, in the
    /// order of their names: what a report names a build's limits by.
    pub fn words(&self) -> Vec<String> {
        self.values
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect()
    }
}

/// What this thread's generator has been given and has read.
#[derive(Clone, Default)]
pub(crate) struct Active {
    limits: Limits,
    /// Names an element asked about, whether or not the deployment gave a number.
    declared: BTreeSet<String>,
    /// Names the deployment gave a number that an element took.
    applied: BTreeSet<String>,
}

thread_local! {
    static ACTIVE: RefCell<Active> = RefCell::new(Active::default());
}

/// The limits a thread's generator runs under, until the guard is dropped.
pub struct Scope {
    before: Option<Active>,
}

impl Drop for Scope {
    fn drop(&mut self) {
        if let Some(before) = self.before.take() {
            ACTIVE.with(|active| *active.borrow_mut() = before);
        }
    }
}

/// Run this thread's generator under `limits` until the returned guard is dropped.
pub fn scope(limits: &Limits) -> Scope {
    let before = ACTIVE.with(|active| {
        active.replace(Active {
            limits: limits.clone(),
            ..Active::default()
        })
    });
    Scope {
        before: Some(before),
    }
}

/// What this thread has been given and has read, for a thread that goes on with
/// its work, and for this one again once that has ended ([`crate::stack::run`]).
pub(crate) fn handed_over() -> Active {
    ACTIVE.with(|active| active.borrow().clone())
}

/// Go on from what another thread handed over ([`handed_over`]).
pub(crate) fn take_over(from: Active) {
    ACTIVE.with(|active| *active.borrow_mut() = from);
}

/// The number a deployment gave `name`, or `written` when it gave none.
///
/// Called by the readers of a bound, which have the number the element wrote and
/// the name it carries. Records that the name was asked about, that it was
/// taken when it was, and the read in the recordings open on the thread
/// ([`crate::query::Read::Limit`]).
pub fn resolve(name: &str, written: u32) -> u32 {
    let value = ACTIVE.with(|active| {
        let mut active = active.borrow_mut();
        active.declared.insert(name.to_string());
        match active.limits.values.get(name).copied() {
            Some(value) => {
                active.applied.insert(name.to_string());
                value
            }
            None => written,
        }
    });
    crate::query::record(crate::query::Read::Limit {
        name: name.to_string(),
        written,
        value,
    });
    value
}

/// The number `name` resolves to now, the element having written `written`,
/// read without recording anything: how a kept fact's read of it is verified
/// ([`crate::query::Reads::hold`]).
pub(crate) fn value_of(name: &str, written: u32) -> u32 {
    ACTIVE.with(|active| {
        active
            .borrow()
            .limits
            .values
            .get(name)
            .copied()
            .unwrap_or(written)
    })
}

/// What this thread's limits are now: for the `source-hash`, which folds them in.
pub fn current() -> Limits {
    ACTIVE.with(|active| active.borrow().limits.clone())
}

/// The names the deployment gave that no element read, in order: a name that is
/// spelled wrong, or that the documents built so far do not use. A build that
/// builds every document of a deployment reads them all, so a name still here
/// afterwards names nothing.
pub fn unused() -> Vec<String> {
    ACTIVE.with(|active| {
        let active = active.borrow();
        active
            .limits
            .names()
            .filter(|name| !active.applied.contains(*name))
            .map(str::to_string)
            .collect()
    })
}

/// The names the deployment gave a number that an element took, each with its
/// number, in order: the bounds of what the thread built that are the
/// deployment's and not the documents' own, which a report of what was built
/// names them by.
pub fn applied() -> Vec<(String, u32)> {
    ACTIVE.with(|active| {
        let active = active.borrow();
        active
            .applied
            .iter()
            .filter_map(|name| Some((name.clone(), *active.limits.values.get(name)?)))
            .collect()
    })
}

/// The names an element declared, whether or not the deployment gave them a number.
pub fn declared() -> Vec<String> {
    ACTIVE.with(|active| active.borrow().declared.iter().cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::reads_of;

    #[test]
    fn a_name_without_a_deployment_is_the_number_written() {
        let _scope = scope(&Limits::none());
        assert_eq!(resolve("room", 512), 512);
        assert_eq!(declared(), ["room"]);
    }

    #[test]
    fn a_deployment_replaces_the_number_for_its_name_only() {
        let limits = Limits::parse(["room=4096"]).unwrap();
        let _scope = scope(&limits);
        assert_eq!(resolve("room", 512), 4096);
        assert_eq!(resolve("other", 64), 64);
        assert!(unused().is_empty());
    }

    #[test]
    fn a_scope_ends_and_the_thread_is_as_written_again() {
        let _outer = scope(&Limits::none());
        {
            let limits = Limits::parse(["room=9"]).unwrap();
            let _scope = scope(&limits);
            assert_eq!(resolve("room", 1), 9);
        }
        assert_eq!(resolve("room", 1), 1);
        assert!(current().is_empty());
    }

    #[test]
    fn a_name_that_no_element_read_is_reported() {
        let limits = Limits::parse(["room=9", "roomm=9"]).unwrap();
        let _scope = scope(&limits);
        assert_eq!(resolve("room", 1), 9);
        assert_eq!(unused(), ["roomm"]);
    }

    /// The names an element took are reported with the number each was
    /// given, and a name given that none read, or read that none gave, is
    /// not among them.
    #[test]
    fn a_name_an_element_took_is_reported_with_its_number() {
        let limits = Limits::parse(["room=9", "hall=4"]).unwrap();
        let _scope = scope(&limits);
        assert!(applied().is_empty());
        assert_eq!(resolve("room", 1), 9);
        assert_eq!(resolve("attic", 2), 2);
        assert_eq!(applied(), [("room".to_string(), 9)]);
    }

    #[test]
    fn what_is_not_a_limit_is_refused_naming_why() {
        assert_eq!(
            Limits::parse(["room"]),
            Err(LimitError::NoEquals("room".into()))
        );
        assert_eq!(
            Limits::parse(["Room=1"]),
            Err(LimitError::BadName("Room".into()))
        );
        assert_eq!(
            Limits::parse(["room=0"]),
            Err(LimitError::BadNumber {
                name: "room".into(),
                value: "0".into()
            })
        );
        assert_eq!(
            Limits::parse(["room=4294967296"]),
            Err(LimitError::BadNumber {
                name: "room".into(),
                value: "4294967296".into()
            })
        );
        assert_eq!(
            Limits::parse(["room=1", "room=2"]),
            Err(LimitError::Twice("room".into()))
        );
    }

    /// A body's reads are the resolves it made, nested ones included, and they
    /// hold while every name resolves to the number it got.
    #[test]
    fn the_reads_of_a_body_hold_while_each_name_resolves_the_same() {
        let room = Limits::parse(["room=9"]).unwrap();
        let _scope = scope(&room);
        let (value, reads) = reads_of(|| {
            let (inner, _) = reads_of(|| resolve("room", 1));
            inner + resolve("hall", 2)
        });
        assert_eq!(value, 11);
        assert!(reads.hold());
        {
            let _same = scope(&Limits::parse(["room=9", "other=3"]).unwrap());
            assert!(reads.hold(), "a name it did not read does not matter");
        }
        {
            let _larger = scope(&Limits::parse(["room=10"]).unwrap());
            assert!(!reads.hold(), "room now resolves to another number");
        }
        {
            let _hall = scope(&Limits::parse(["room=9", "hall=4"]).unwrap());
            assert!(
                !reads.hold(),
                "hall now resolves to the deployment's number"
            );
        }
    }

    /// Replaying a body's reads leaves the thread reporting what computing it
    /// again would have: the names declared and the names taken.
    #[test]
    fn a_replay_reports_the_names_as_reading_them_again_would() {
        let limits = Limits::parse(["room=9"]).unwrap();
        let reads = {
            let _first = scope(&limits);
            reads_of(|| resolve("room", 1)).1
        };
        let _again = scope(&limits);
        assert_eq!(unused(), ["room"]);
        assert!(declared().is_empty());
        reads.replay();
        assert!(unused().is_empty());
        assert_eq!(declared(), ["room"]);
    }

    #[test]
    fn the_canonical_text_does_not_depend_on_the_order_given() {
        let one = Limits::parse(["b=2", "a=1"]).unwrap();
        let two = Limits::parse(["a=1", "b=2"]).unwrap();
        assert_eq!(one.canonical(), two.canonical());
        assert_eq!(one.canonical(), "a=1\nb=2\n");
        assert_eq!(one.words(), ["a=1", "b=2"]);
    }

    type Mutation = (&'static str, fn(&mut serde_json::Value));

    fn schema() -> serde_json::Value {
        serde_json::from_str(include_str!("../../schemas/sce-limits.v1.schema.json"))
            .expect("the limits schema is JSON")
    }

    fn validator(schema: &serde_json::Value) -> jsonschema::JSONSchema {
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(schema)
            .expect("the limits schema compiles")
    }

    /// A limits file the reader takes.
    fn example() -> serde_json::Value {
        serde_json::json!({"v": 1, "limits": {"frame_max": 2048, "room": 4}})
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(LIMITS_SCHEMA_STATUS),
            "schemas/sce-limits.v1.schema.json x-sce-schema-status disagrees with \
             LIMITS_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    /// Turns red if a file the reader takes leaves its schema: a key renamed
    /// on one side, the version moved on one side alone, or a file of no
    /// limit refused by either.
    #[test]
    fn a_limits_file_validates_against_the_wire_schema() {
        let schema = schema();
        let validator = validator(&schema);
        let file = example();
        assert_eq!(
            Limits::from_file_text(&file.to_string()),
            Ok(Limits::parse(["frame_max=2048", "room=4"]).unwrap()),
            "the control: the reader takes the file"
        );
        assert!(
            validator.validate(&file).is_ok(),
            "the schema admits the file"
        );
        assert_eq!(schema["properties"]["v"]["const"], serde_json::json!(1));
        let none = serde_json::json!({"v": 1, "limits": {}});
        assert_eq!(
            Limits::from_file_text(&none.to_string()),
            Ok(Limits::none())
        );
        assert!(
            validator.validate(&none).is_ok(),
            "the schema admits a file of no limit"
        );
    }

    /// Turns red if the schema admits a file the reader refuses, or the
    /// reader takes one the schema refuses: each case changes one thing of a
    /// file both take.
    #[test]
    fn the_limits_schema_rejects_what_the_reader_refuses() {
        let schema = schema();
        let validator = validator(&schema);
        let whole = example();
        assert!(
            validator.validate(&whole).is_ok()
                && Limits::from_file_text(&whole.to_string()).is_ok(),
            "the control file must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 12] = [
            ("another version", |v| v["v"] = serde_json::json!(2)),
            ("no version", |v| {
                v.as_object_mut().expect("an object").remove("v");
            }),
            ("no limits", |v| {
                v.as_object_mut().expect("an object").remove("limits");
            }),
            ("an unknown key", |v| v["deploy"] = serde_json::json!("x")),
            ("limits that are a list", |v| {
                v["limits"] = serde_json::json!(["frame_max=2048"])
            }),
            ("a number of zero", |v| {
                v["limits"]["room"] = serde_json::json!(0)
            }),
            ("a number past 32 bits", |v| {
                v["limits"]["room"] = serde_json::json!(4294967296u64)
            }),
            ("a number below zero", |v| {
                v["limits"]["room"] = serde_json::json!(-1)
            }),
            ("a number with a fraction", |v| {
                v["limits"]["room"] = serde_json::json!(2.5)
            }),
            ("a number written as a text", |v| {
                v["limits"]["room"] = serde_json::json!("4")
            }),
            ("a name that begins with a capital", |v| {
                v["limits"]["Room"] = serde_json::json!(4)
            }),
            ("a name that holds a hyphen", |v| {
                v["limits"]["frame-max"] = serde_json::json!(4)
            }),
        ];
        for (what, change) in cases {
            let mut changed = whole.clone();
            change(&mut changed);
            assert!(
                validator.validate(&changed).is_err(),
                "the schema admits {what}"
            );
            assert!(
                Limits::from_file_text(&changed.to_string()).is_err(),
                "the reader takes {what}"
            );
        }
        let list = serde_json::json!([]);
        assert!(validator.validate(&list).is_err());
        assert!(Limits::from_file_text(&list.to_string()).is_err());
    }

    /// Every reason a text is no limits file is given at once, each by what
    /// it is: the version, a key the reader does not know, each entry that is
    /// no limit. Turns red if the reader stops at the first, takes a file of
    /// another version, or reads the words of the command line as a file.
    #[test]
    fn a_text_that_is_no_limits_file_is_refused_with_every_reason() {
        assert_eq!(
            Limits::from_file_text(r#"{"v": 2, "limit": {}, "limits": {"Room": 1, "hall": 0}}"#),
            Err(vec![
                "v is 2, and the version read is 1".to_string(),
                "unknown key limit".to_string(),
                LimitError::BadName("Room".into()).to_string(),
                LimitError::BadNumber {
                    name: "hall".into(),
                    value: "0".into()
                }
                .to_string(),
            ])
        );
        assert_eq!(
            Limits::from_file_text(r#"{"limits": 3}"#),
            Err(vec![
                "missing key v".to_string(),
                "limits is 3, and what it holds is the number of each bound it moves, by its \
                 name"
                    .to_string(),
            ])
        );
        assert_eq!(
            Limits::from_file_text(r#"{"v": 1}"#),
            Err(vec!["missing key limits".to_string()])
        );
        assert_eq!(
            Limits::from_file_text("[]"),
            Err(vec![
                "it is not a JSON object of `v` and `limits`".to_string()
            ])
        );
        let words = Limits::from_file_text("frame_max=2048").expect_err("no JSON");
        assert!(words[0].starts_with("it is not JSON: "), "{words:?}");
    }

    /// The limits of a command line are laid over the file's by name: a name
    /// both give takes the command line's number, and each other name keeps
    /// its own. Turns red if the file wins, or a name of either is dropped.
    #[test]
    fn the_command_line_is_laid_over_the_file_by_name() {
        let file = Limits::parse(["frame_max=2048", "room=4"]).unwrap();
        let line = Limits::parse(["room=9", "hall=3"]).unwrap();
        assert_eq!(
            file.clone().overlaid(line).words(),
            ["frame_max=2048", "hall=3", "room=9"]
        );
        assert_eq!(file.clone().overlaid(Limits::none()), file);
    }
}
