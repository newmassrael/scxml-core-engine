// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The rule of a reader (docs/adr/0247, D7): what a manager concludes from what a
//! program wrote and from how its process ended.
//!
//! A manager concludes what the `end` frame says when, and only when, the stream
//! is whole and the process then ended by itself with status 0. Everything else is
//! a failure of the test system, and it has a name.

use std::fmt;
use std::process::ExitStatus;
use std::sync::LazyLock;

use jsonschema::{Draft, JSONSchema};
use serde_json::Value;

/// The protocol this manager speaks.
pub const PROTOCOL: &str = "sce-test-run.v1";

/// The schema of a frame, which leaves every object of one open: a member it does
/// not know is ignored, and a kind, an outcome or a class it does not know is not
/// (docs/adr/0247, D2).
static FRAME: LazyLock<JSONSchema> = LazyLock::new(|| {
    let parsed = |text: &str| -> Value { serde_json::from_str(text).expect("a schema is JSON") };
    let mut options = JSONSchema::options();
    options.with_draft(Draft::Draft7);
    // A record is one of the test log's and a crossing is a message of a trace.
    for referred in [
        include_str!("../../../schemas/sce-test-log.v1.schema.json"),
        include_str!("../../../schemas/sce-test-trace.v1.schema.json"),
    ] {
        let referred = parsed(referred);
        let id = referred["$id"].as_str().expect("a schema has its $id");
        options.with_document(id.to_string(), referred.clone());
    }
    let frame = include_str!("../../../schemas/sce-test-run-frame.v1.schema.json");
    options
        .compile(&parsed(frame))
        .expect("the schema of a frame compiles")
});

/// What a manager asks of a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Describe,
    Check,
    Run,
}

/// How a process ended, as its manager saw it.
#[derive(Clone, Copy, Debug)]
pub enum Left {
    /// It ended, by itself or by a signal, the manager's among them.
    Ended(ExitStatus),
    /// The manager killed it and did not see it end.
    Killed,
}

/// What a manager concludes of one process.
#[derive(Clone, Debug, PartialEq)]
pub struct Conclusion {
    pub outcome: Outcome,
    /// What the program's `end` frame says, where the manager does not conclude
    /// it: shown to a person, and counted by nobody.
    pub unbelieved: Option<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The `suite` frame that answers a `describe`.
    Described(Value),
    /// Nothing that a `check` named would be refused.
    Accepted,
    /// The request was refused, and why, all of it.
    Refused(Vec<Value>),
    /// The test case ended with this verdict, `error` with its cause.
    Verdict {
        verdict: String,
        error: Option<Value>,
    },
    /// The run was ended from outside, by a `stop` or by the end of the input.
    Stopped { by: String },
    /// The test system failed, so nothing is known of the test case.
    Failed(Failure),
}

/// A failure of the test system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// The class the program gave it, or the name of what only a reader can say
    /// ([`NOT_STARTED`] and the others).
    pub name: String,
    /// The system port it is of, where it is of one.
    pub system_port: Option<String>,
    /// Words for a person.
    pub detail: String,
}

/// The process could not be started.
pub const NOT_STARTED: &str = "not-started";
/// The first line is not a `hello`, or there is no line.
pub const NO_HELLO: &str = "no-hello";
/// `hello` names no protocol this manager speaks.
pub const OTHER_PROTOCOL: &str = "other-protocol";
/// The stream is not one of the protocol.
pub const STREAM_BROKEN: &str = "stream-broken";
/// The stream ends with no `end` frame.
pub const NO_END_FRAME: &str = "no-end-frame";
/// The stream is whole, and the process did not end as one that said so.
pub const EXIT_DISAGREES: &str = "exit-disagrees";

impl Conclusion {
    /// The failure `name` of the test system, which no program said.
    pub(crate) fn failed(name: &str, detail: impl fmt::Display) -> Self {
        Conclusion {
            outcome: Outcome::Failed(Failure {
                name: name.to_string(),
                system_port: None,
                detail: detail.to_string(),
            }),
            unbelieved: None,
        }
    }

    /// Whether the test case passed. Nothing but a `pass` the program said, and
    /// that is believed, is one.
    pub fn passed(&self) -> bool {
        matches!(&self.outcome, Outcome::Verdict { verdict, .. } if verdict == "pass")
    }
}

/// How many frames of each kind that is counted a stream holds.
#[derive(Debug, Default)]
struct Counts {
    records: u64,
    crossings: u64,
    unsent: u64,
}

/// Where a stream stands.
#[derive(Debug)]
enum Place {
    /// Nothing is read.
    Beginning,
    /// `hello` is read, and nothing of the answer.
    Greeted,
    /// The `suite` frame, held here, answers a `describe`.
    Described(Value),
    /// The test case of a `run` has started.
    Started,
    /// The `end` frame, held here, is read, and the frame of the suite before it.
    Over { end: Value, suite: Option<Value> },
    /// The stream is none this manager can conclude from, by this name and for
    /// this reason. Nothing after that changes it.
    Unsound { name: &'static str, why: String },
}

/// Reads the output of one process, a line at a time, holding no line but the
/// `suite` and the `end` of it.
#[derive(Debug)]
pub struct Reader {
    asked: Asked,
    lines: usize,
    counts: Counts,
    place: Place,
}

impl Reader {
    /// The reader of what answers `asked`.
    pub fn new(asked: Asked) -> Self {
        Reader {
            asked,
            lines: 0,
            counts: Counts::default(),
            place: Place::Beginning,
        }
    }

    /// Whether the program has said that it speaks this manager's protocol, so that
    /// it can be asked.
    pub fn is_greeted(&self) -> bool {
        !matches!(self.place, Place::Beginning | Place::Unsound { .. })
    }

    /// Whether nothing the program could still write is waited for: it said how the
    /// exchange ended, or what it says can no longer be believed.
    pub fn is_done(&self) -> bool {
        matches!(self.place, Place::Over { .. } | Place::Unsound { .. })
    }

    /// Reads `line`, which ended in a line feed and is given without it. The frame
    /// it is, where it is one and stands where it may.
    pub fn line(&mut self, line: &[u8]) -> Option<Value> {
        self.lines += 1;
        if let Place::Unsound { .. } = self.place {
            return None;
        }
        let frame = match frame(line) {
            Ok(frame) => frame,
            Err(why) => return self.unsound(why),
        };
        match self.placed(&frame) {
            Ok(place) => {
                self.place = place;
                Some(frame)
            }
            Err(Misplaced { name, why }) => {
                self.place = Place::Unsound { name, why };
                None
            }
        }
    }

    /// Reads `tail`, what the output ended in with no line feed after it. It is no
    /// line, whatever it says: a process that died in the middle of one wrote it.
    pub fn tail(&mut self, tail: &[u8]) {
        if tail.is_empty() {
            return;
        }
        self.lines += 1;
        if let Place::Over { .. } = self.place {
            self.unsound("something follows the `end` frame".to_string());
        }
    }

    /// The stream is broken at the line that is being read, or was none from the
    /// first.
    fn unsound(&mut self, why: String) -> Option<Value> {
        let name = match self.place {
            Place::Beginning => NO_HELLO,
            _ => STREAM_BROKEN,
        };
        let why = format!("line {} of its output: {why}", self.lines);
        self.place = Place::Unsound { name, why };
        None
    }

    /// Where the stream stands once it holds `frame`, which is a frame of the
    /// schema, or why it may not stand here.
    fn placed(&mut self, frame: &Value) -> Result<Place, Misplaced> {
        let kind = frame["kind"].as_str().unwrap_or_default();
        let broken = |why: String| {
            Err(Misplaced {
                name: STREAM_BROKEN,
                why: format!("line {} of its output: {why}", self.lines),
            })
        };
        match (&self.place, kind) {
            (Place::Beginning, "hello") => {
                let speaks = frame["protocols"].as_array();
                if speaks.is_some_and(|speaks| speaks.iter().any(|one| one == PROTOCOL)) {
                    return Ok(Place::Greeted);
                }
                Err(Misplaced {
                    name: OTHER_PROTOCOL,
                    why: format!(
                        "it speaks {} and this manager {PROTOCOL}",
                        frame["protocols"]
                    ),
                })
            }
            (Place::Beginning, _) => Err(Misplaced {
                name: NO_HELLO,
                why: format!("its first line is a frame `{kind}`"),
            }),
            (Place::Greeted, "suite") if self.asked == Asked::Describe => {
                Ok(Place::Described(frame.clone()))
            }
            (Place::Greeted, "started") if self.asked == Asked::Run => Ok(Place::Started),
            (Place::Started, "record") => {
                self.counts.records += 1;
                Ok(Place::Started)
            }
            (Place::Started, "crossing") => {
                self.counts.crossings += 1;
                Ok(Place::Started)
            }
            (Place::Started, "unsent") => {
                self.counts.unsent += 1;
                Ok(Place::Started)
            }
            (Place::Greeted | Place::Described(_) | Place::Started, "end") => {
                if let Err(why) = self.is_the_end(frame) {
                    return broken(why);
                }
                let suite = match &self.place {
                    Place::Described(suite) => Some(suite.clone()),
                    _ => None,
                };
                Ok(Place::Over {
                    end: frame.clone(),
                    suite,
                })
            }
            (Place::Over { .. }, _) => broken(format!("a frame `{kind}` follows the `end` frame")),
            (Place::Greeted | Place::Described(_) | Place::Started | Place::Unsound { .. }, _) => {
                broken(format!("a frame `{kind}` may not stand here"))
            }
        }
    }

    /// Whether `end` ends what was asked where the stream stands, and counts what
    /// the stream holds. A count it does not state is of a kind the stream has none
    /// of, so a run with a message that was not sent has no verdict.
    fn is_the_end(&self, end: &Value) -> Result<(), String> {
        let outcome = end["outcome"].as_str().unwrap_or_default();
        let started = matches!(self.place, Place::Started);
        let described = matches!(self.place, Place::Described(_));
        let answers = match (self.asked, outcome) {
            (Asked::Describe, "described") => described,
            (Asked::Check, "accepted") | (_, "refused") => !started && !described,
            (Asked::Describe | Asked::Check, "failed") => !described,
            (Asked::Run, "verdict") => started,
            (Asked::Run, "failed" | "stopped") => end.get("at").is_some() == started,
            _ => false,
        };
        if !answers {
            return Err(format!("an end `{outcome}` may not stand here"));
        }
        for (member, held) in [
            ("records", self.counts.records),
            ("crossings", self.counts.crossings),
            ("unsent", self.counts.unsent),
        ] {
            let said = end.get(member).and_then(Value::as_str).unwrap_or("0");
            if said != held.to_string() {
                return Err(format!(
                    "the `end` frame counts {said} {member} and the output holds {held}"
                ));
            }
        }
        Ok(())
    }

    /// What the manager concludes once the output has ended and the process has
    /// `left`, in the order of the table of D7.
    pub fn conclude(self, left: Left) -> Conclusion {
        let (end, suite) = match self.place {
            Place::Beginning => {
                return Conclusion::failed(NO_HELLO, format!("it wrote no line; {left}"))
            }
            Place::Unsound { name, why } => return Conclusion::failed(name, why),
            Place::Greeted | Place::Described(_) | Place::Started => {
                return Conclusion::failed(
                    NO_END_FRAME,
                    format!("its output ends and does not say how the exchange did; {left}"),
                )
            }
            Place::Over { end, suite } => (end, suite),
        };
        match left {
            Left::Ended(status) if status.success() => Conclusion {
                outcome: said(&end, suite),
                unbelieved: None,
            },
            Left::Ended(_) | Left::Killed => Conclusion {
                unbelieved: Some(end),
                ..Conclusion::failed(EXIT_DISAGREES, left)
            },
        }
    }
}

/// Why a frame may not stand where it does.
struct Misplaced {
    name: &'static str,
    why: String,
}

/// The frame `line` is, held to the wire schema, or why it is none.
fn frame(line: &[u8]) -> Result<Value, String> {
    let frame: Value =
        serde_json::from_slice(line).map_err(|error| format!("it is not JSON: {error}"))?;
    if FRAME.is_valid(&frame) {
        return Ok(frame);
    }
    // Its kind and no more: a line may be of any length and hold any value.
    Err(match frame.get("kind").and_then(Value::as_str) {
        Some(kind) => {
            let kind: String = kind.chars().take(32).collect();
            format!("its kind is `{kind}`, and {PROTOCOL} has no such frame")
        }
        None => format!("it has no kind, so it is no frame of {PROTOCOL}"),
    })
}

/// What `end` says, of a stream that is whole.
fn said(end: &Value, suite: Option<Value>) -> Outcome {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    match (end["outcome"].as_str().unwrap_or_default(), suite) {
        ("described", Some(suite)) => Outcome::Described(suite),
        ("accepted", _) => Outcome::Accepted,
        ("refused", _) => Outcome::Refused(end["refusals"].as_array().cloned().unwrap_or_default()),
        ("verdict", _) => Outcome::Verdict {
            verdict: text(&end["verdict"]),
            error: end.get("error").cloned(),
        },
        ("stopped", _) => Outcome::Stopped {
            by: text(&end["by"]),
        },
        ("failed", _) => Outcome::Failed(Failure {
            name: text(&end["failure"]["class"]),
            system_port: end["failure"].get("system_port").map(text),
            detail: text(&end["failure"]["detail"]),
        }),
        (other, _) => unreachable!("the schema has no outcome `{other}`, or one out of place"),
    }
}

impl fmt::Display for Left {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Left::Ended(status) => write!(f, "the process ended ({status})"),
            Left::Killed => write!(f, "the process was killed and is not seen to end"),
        }
    }
}
