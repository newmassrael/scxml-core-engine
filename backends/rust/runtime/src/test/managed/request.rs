// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The requests of the protocol (docs/adr/0247, D2 to D5): what a test manager
//! writes for the program of a suite,
//! `schemas/sce-test-run-request.v1.schema.json`, each a JSON object on a line of
//! its own, in any spelling JSON allows.
//!
//! A request is an instruction, so one that is not wholly understood is refused,
//! with everything that is wrong with its form at once: a member its kind does
//! not have is not passed over.

use std::collections::BTreeSet;

use super::TEST_RUN_PROTOCOL;
use crate::json::{self, Value};
use crate::test::trace::MESSAGE_WITHIN;
use crate::test::{Features, GivenValues, Misfit, Refusal, Refusals, RequestMisfit, Trace};

/// The most bytes of the frames of a run that may wait for the manager to read
/// them where its request does not say, 16 MiB (docs/adr/0247, D9).
pub(super) const DEFAULT_BUFFER_BYTES: usize = 16 * 1024 * 1024;

/// What a manager asks of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Request {
    /// What the suite asks a person for, and what `world` selects of it.
    Describe { world: Features },
    /// Whether a run of each of `test_cases` in `world` with `parameters` would
    /// be refused.
    Check {
        world: Features,
        test_cases: BTreeSet<String>,
        parameters: GivenValues,
    },
    /// The run of one test case.
    Run(Run),
}

/// A `run`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) world: Features,
    pub(super) test_case: String,
    pub(super) parameters: GivenValues,
    /// The trace to replay in place of the program's system adapter.
    pub(super) replay: Option<Trace>,
    /// The most bytes of frames that may wait for the manager.
    pub(super) buffer_bytes: usize,
}

/// Why the first line of the input is no request the program carries out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum NotRead {
    /// It names no protocol the program speaks, so there is none to answer in;
    /// with why, for a person.
    NoProtocol(String),
    /// It has not the form of its kind.
    Refused(Refusals),
}

/// What a member that is read holds, or what it takes, for a person.
type Read<T> = Result<T, String>;

/// The members of a request as they are read, one after another in the order its
/// kind has them, with what is wrong with each.
struct Form<'v> {
    /// The kind, as the request names it.
    kind: &'v str,
    request: &'v Value,
    /// The members that were asked for.
    known: BTreeSet<&'static str>,
    refusals: Vec<Refusal>,
}

impl<'v> Form<'v> {
    fn refuse(&mut self, name: &str, misfit: RequestMisfit, detail: String) {
        self.refusals.push(Refusal {
            name: name.to_string(),
            misfit: Misfit::Request(misfit),
            detail,
        });
    }

    /// What `read` makes of the member `name`; none where the request does not
    /// have it, or where it is refused.
    fn optional<T>(&mut self, name: &'static str, read: fn(&Value) -> Read<T>) -> Option<T> {
        self.known.insert(name);
        match read(self.request.member(name)?) {
            Ok(held) => Some(held),
            Err(detail) => {
                self.refuse(name, RequestMisfit::WrongForm, detail);
                None
            }
        }
    }

    /// [`Form::optional`], of a member the kind is not without.
    fn required<T>(&mut self, name: &'static str, read: fn(&Value) -> Read<T>) -> Option<T> {
        if self.request.member(name).is_none() {
            self.known.insert(name);
            let detail = format!("a {} has a member '{name}'", self.kind);
            self.refuse(name, RequestMisfit::Missing, detail);
        }
        self.optional(name, read)
    }

    /// The request `made` of what was read; refused where anything of its form is
    /// wrong, a member nobody asked for among it.
    fn made(mut self, made: Option<Request>) -> Result<Request, NotRead> {
        let unknown: BTreeSet<&str> = match self.request {
            Value::Object(members) => members
                .iter()
                .map(|(name, _)| name.as_str())
                .filter(|name| !self.known.contains(name))
                .collect(),
            _ => BTreeSet::new(),
        };
        for name in unknown {
            let detail = format!("a {} has no such member", self.kind);
            self.refuse(name, RequestMisfit::Unknown, detail);
        }
        match (Refusals::of(self.refusals), made) {
            (Err(refusals), _) => Err(NotRead::Refused(refusals)),
            (Ok(()), Some(request)) => Ok(request),
            (Ok(()), None) => unreachable!("a member that is not read is refused"),
        }
    }
}

/// The request `line` holds, the first line of the input up to its line feed, or
/// to the end of the input where that came first.
pub(super) fn read(line: &[u8]) -> Result<Request, NotRead> {
    let no_protocol = |why: String| NotRead::NoProtocol(why);
    let text = line
        .strip_suffix(b"\n")
        .ok_or_else(|| no_protocol("the input ended before a request".to_string()))?;
    let text = std::str::from_utf8(text)
        .map_err(|_| no_protocol("the first line is not UTF-8".to_string()))?;
    // The trace of a `run` stands in one container more than a trace alone.
    let request = json::parse_around(text, MESSAGE_WITHIN + 1)
        .map_err(|refused| no_protocol(format!("the first line is {refused}")))?;
    match request.member("protocol") {
        Some(Value::Text(protocol)) if protocol == TEST_RUN_PROTOCOL => {}
        Some(Value::Text(protocol)) => {
            return Err(no_protocol(format!(
                "the request is of the protocol '{protocol}', and this program speaks \
                 {TEST_RUN_PROTOCOL}"
            )))
        }
        Some(_) | None => {
            return Err(no_protocol(
                "the first line names no protocol, so it is no request".to_string(),
            ))
        }
    }
    let kind = request.member("request");
    let mut form = Form {
        kind: match kind {
            Some(Value::Text(kind)) => kind,
            Some(_) | None => "request",
        },
        request: &request,
        known: BTreeSet::from(["protocol", "request"]),
        refusals: Vec::new(),
    };
    let kind_named = form.kind;
    match kind_named {
        "describe" => {
            let world = form.required("world", names);
            form.made(world.map(|world| Request::Describe { world }))
        }
        "check" => {
            let world = form.required("world", names);
            let test_cases = form.required("test_cases", some_names);
            let parameters = form.required("parameters", parameters);
            let made = world.zip(test_cases).zip(parameters);
            form.made(
                made.map(|((world, test_cases), parameters)| Request::Check {
                    world,
                    test_cases,
                    parameters,
                }),
            )
        }
        "run" => {
            let world = form.required("world", names);
            let test_case = form.required("test_case", name);
            let parameters = form.required("parameters", parameters);
            let replay = form.optional("replay", trace);
            let buffer_bytes = form.optional("buffer_bytes", bytes);
            let made = world.zip(test_case).zip(parameters);
            form.made(made.map(|((world, test_case), parameters)| {
                Request::Run(Run {
                    world,
                    test_case,
                    parameters,
                    replay,
                    buffer_bytes: buffer_bytes.unwrap_or(DEFAULT_BUFFER_BYTES),
                })
            }))
        }
        // What the others of its members are is the kind's to say.
        _ => {
            let (misfit, detail) = match kind {
                None => (RequestMisfit::Missing, "a request says which it is"),
                Some(_) => (
                    RequestMisfit::WrongForm,
                    "a request is a describe, a check or a run",
                ),
            };
            form.refuse("request", misfit, detail.to_string());
            Err(NotRead::Refused(
                Refusals::of(form.refusals).expect_err("one was just found"),
            ))
        }
    }
}

/// Whether `line`, a line after the request with its line feed, is a `stop`: the
/// one request that may follow another, and it holds nothing else.
pub(super) fn is_stop(line: &[u8]) -> bool {
    let read = std::str::from_utf8(line)
        .ok()
        .and_then(|text| json::parse(text).ok());
    match read {
        Some(Value::Object(members)) => match members.as_slice() {
            [(name, Value::Text(kind))] => name == "request" && kind == "stop",
            _ => false,
        },
        Some(_) | None => false,
    }
}

fn name(value: &Value) -> Read<String> {
    match value {
        Value::Text(name) if !name.is_empty() => Ok(name.clone()),
        _ => Err("a name is a text, and not an empty one".to_string()),
    }
}

/// The names of the list `value`.
fn names(value: &Value) -> Read<BTreeSet<String>> {
    let refused = || "a list of names, each a text and each once".to_string();
    let Value::Array(items) = value else {
        return Err(refused());
    };
    let named = items
        .iter()
        .map(|item| name(item).ok())
        .collect::<Option<BTreeSet<String>>>()
        .ok_or_else(refused)?;
    if named.len() < items.len() {
        return Err(refused());
    }
    Ok(named)
}

fn some_names(value: &Value) -> Read<BTreeSet<String>> {
    let named = names(value)?;
    if named.is_empty() {
        return Err("at least one name".to_string());
    }
    Ok(named)
}

/// The values the object `value` gives, by the names of their module parameters.
/// Whether each is one of its type is the suite's to judge
/// ([`crate::test::Suite::judged_for`]).
fn parameters(value: &Value) -> Read<GivenValues> {
    let refused = || {
        "a value for each module parameter by its name, a text or a truth value, an integer \
         being the text of its digits"
            .to_string()
    };
    let Value::Object(members) = value else {
        return Err(refused());
    };
    let mut given = GivenValues::default();
    for (id, value) in members {
        match value {
            Value::Text(_) | Value::Bool(_) if !id.is_empty() => given.give(id, value.clone()),
            _ => return Err(refused()),
        }
    }
    Ok(given)
}

fn trace(value: &Value) -> Read<Trace> {
    Trace::of_value(value).map_err(|refused| refused.reason().to_string())
}

/// A count of bytes, at least 1. One past what the machine counts to is as good
/// as none.
fn bytes(value: &Value) -> Read<usize> {
    match value {
        Value::Text(digits)
            if !digits.starts_with('0')
                && !digits.is_empty()
                && digits.bytes().all(|digit| digit.is_ascii_digit()) =>
        {
            Ok(digits.parse().unwrap_or(usize::MAX))
        }
        _ => Err("a count of bytes is the text of its digits, at least 1".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names_of(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    /// The line of the request with `members` after its protocol.
    fn line(members: &str) -> Vec<u8> {
        format!("{{\"protocol\":\"sce-test-run.v1\"{members}}}\n").into_bytes()
    }

    /// What of the request with `members` is refused: each member's name and why.
    fn refused(members: &str) -> Vec<(String, RequestMisfit)> {
        match read(&line(members)) {
            Err(NotRead::Refused(refusals)) => refusals
                .all()
                .iter()
                .map(|refusal| match refusal.misfit {
                    Misfit::Request(misfit) => (refusal.name.clone(), misfit),
                    other => panic!("{other:?} is not of the form of a request"),
                })
                .collect(),
            other => panic!("{members} is refused: {other:?}"),
        }
    }

    const TRACE: &str = "{\"schema\": \"sce-test-trace.v1\", \"suite\": \"s\", \
                         \"test_case\": \"asks\", \"inputs\": []}";

    /// Each kind is read with all it holds, in any spelling JSON allows and in any
    /// order; what a `run` may leave out is then as the protocol says.
    #[test]
    fn a_request_of_each_kind_is_read() {
        assert_eq!(
            read(&line(",\"request\":\"describe\",\"world\":[]")),
            Ok(Request::Describe {
                world: Features::new()
            })
        );
        let mut parameters = GivenValues::default();
        parameters.give("job", Value::Text("7".to_string()));
        parameters.give("fast", Value::Bool(true));
        assert_eq!(
            read(&line(
                ", \"parameters\" : {\"job\":\"\\u0037\", \"fast\":true},\
                 \"test_cases\":[\"b\",\"a\"], \"world\":[\"ptcs\"], \"request\":\"check\" "
            )),
            Ok(Request::Check {
                world: names_of(&["ptcs"]),
                test_cases: names_of(&["a", "b"]),
                parameters: parameters.clone(),
            })
        );
        let mut run = Run {
            world: Features::new(),
            test_case: "asks".to_string(),
            parameters,
            replay: None,
            buffer_bytes: DEFAULT_BUFFER_BYTES,
        };
        let members = ",\"request\":\"run\",\"world\":[],\"test_case\":\"asks\",\
                       \"parameters\":{\"job\":\"7\",\"fast\":true}";
        assert_eq!(read(&line(members)), Ok(Request::Run(run.clone())));
        run.replay = Some(Trace {
            suite: "s".to_string(),
            test_case: "asks".to_string(),
            inputs: Vec::new(),
            outputs: None,
        });
        run.buffer_bytes = 64;
        assert_eq!(
            read(&line(&format!(
                "{members},\"replay\":{TRACE},\"buffer_bytes\":\"64\""
            ))),
            Ok(Request::Run(run))
        );
    }

    /// A bound past what the machine counts to is as good as none.
    #[test]
    fn a_bound_past_every_count_is_the_greatest() {
        let read = bytes(&Value::Text("9".repeat(40)));
        assert_eq!(read, Ok(usize::MAX));
    }

    /// Everything that is wrong with the form is refused at once: the members of
    /// the kind in its order, and then what is none of it, by name.
    #[test]
    fn everything_wrong_with_the_form_is_refused_at_once() {
        use RequestMisfit::{Missing, Unknown, WrongForm};
        let expected = |refusals: &[(&str, RequestMisfit)]| -> Vec<(String, RequestMisfit)> {
            refusals
                .iter()
                .map(|(name, misfit)| (name.to_string(), *misfit))
                .collect()
        };
        assert_eq!(
            refused(
                ",\"request\":\"run\",\"zeal\":1,\"buffer_bytes\":64,\"replay\":{},\
                 \"parameters\":{\"job\":7},\"a\":1,\"world\":[\"x\",\"x\"]"
            ),
            expected(&[
                ("world", WrongForm),
                ("test_case", Missing),
                ("parameters", WrongForm),
                ("replay", WrongForm),
                ("buffer_bytes", WrongForm),
                ("a", Unknown),
                ("zeal", Unknown),
            ])
        );
        assert_eq!(
            refused(",\"request\":\"check\",\"test_cases\":[],\"test_case\":\"asks\""),
            expected(&[
                ("world", Missing),
                ("test_cases", WrongForm),
                ("parameters", Missing),
                ("test_case", Unknown),
            ])
        );
        assert_eq!(
            refused(",\"request\":\"describe\",\"world\":[\"\"],\"parameters\":{}"),
            expected(&[("world", WrongForm), ("parameters", Unknown)])
        );
        // Of a kind there is none of, nothing else can be said.
        assert_eq!(
            refused(",\"request\":\"stop\",\"world\":7"),
            expected(&[("request", WrongForm)])
        );
        assert_eq!(refused(""), expected(&[("request", Missing)]));
        assert_eq!(
            refused(",\"request\":[]"),
            expected(&[("request", WrongForm)])
        );
    }

    /// Each value that is no form of the member it is given for.
    #[test]
    fn a_member_holds_what_its_form_says() {
        let text = |text: &str| Value::Text(text.to_string());
        for bound in ["", "0", "07", "+7", "7 ", "-7", "7.0"] {
            assert!(bytes(&text(bound)).is_err(), "{bound:?}");
        }
        assert!(bytes(&Value::Number("7".to_string())).is_err());
        assert!(names(&text("ptcs")).is_err());
        assert!(names(&Value::Array(vec![Value::Bool(true)])).is_err());
        assert!(name(&text("")).is_err());
        for value in [
            Value::Null,
            Value::Number("7".to_string()),
            Value::Array(Vec::new()),
            Value::Object(Vec::new()),
        ] {
            let given = Value::Object(vec![("job".to_string(), value.clone())]);
            assert!(parameters(&given).is_err(), "{value:?}");
        }
        let unnamed = Value::Object(vec![(String::new(), Value::Bool(true))]);
        assert!(parameters(&unnamed).is_err());
    }

    /// A first line that says no protocol the program speaks is answered in none.
    #[test]
    fn a_line_of_no_protocol_is_no_request() {
        for (line, why) in [
            (&b""[..], "the input ended before a request"),
            (
                &b"{\"protocol\":\"sce-test-run.v1\"}"[..],
                "the input ended",
            ),
            (&b"\xff\n"[..], "not UTF-8"),
            (&b"describe\n"[..], "the first line is"),
            (&b"{\"request\":\"describe\"}\n"[..], "names no protocol"),
            (&b"{\"protocol\":1}\n"[..], "names no protocol"),
            (&b"[]\n"[..], "names no protocol"),
            (
                &b"{\"protocol\":\"sce-test-run.v2\"}\n"[..],
                "of the protocol 'sce-test-run.v2'",
            ),
            (
                &b"{\"protocol\":\"sce-test-run.v1\",\"protocol\":\"sce-test-run.v1\"}\n"[..],
                "appears twice",
            ),
        ] {
            match read(line) {
                Err(NotRead::NoProtocol(said)) => assert!(said.contains(why), "{said}"),
                other => panic!("{why}: {other:?}"),
            }
        }
    }

    /// A `stop` is that one member and no more: a line that says something beside
    /// it asks for what a run cannot be asked.
    #[test]
    fn a_stop_is_its_one_member() {
        assert!(is_stop(b"{\"request\":\"stop\"}\n"));
        assert!(is_stop(b" { \"request\" : \"stop\" } \r\n"));
        for line in [
            &b"\n"[..],
            b"stop\n",
            b"{}\n",
            b"{\"request\":\"stop\",\"grace\":\"1\"}\n",
            b"{\"protocol\":\"sce-test-run.v1\",\"request\":\"stop\"}\n",
            b"{\"request\":\"describe\"}\n",
            b"{\"request\":true}\n",
            b"\"stop\"\n",
            b"\xff\n",
        ] {
            assert!(!is_stop(line), "{line:?}");
        }
    }
}
