// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A campaign: what the suite holds, the values its test cases need, one judgement
//! of all of it, and then the test cases, each in a process of its own
//! (docs/adr/0247, D1, D3 and D4).

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Map, Value};

use crate::documents::Documents;
use crate::process::{exchange, Patience};
use crate::reader::{Asked, Conclusion, Outcome, PROTOCOL};
use crate::report::{Report, Row};

/// What a person asks a manager to run.
pub struct Campaign<'c> {
    /// Makes the command of the suite's program, without `--managed`.
    pub program: &'c dyn Fn() -> Command,
    /// The features that hold of the system under test.
    pub world: Vec<String>,
    /// The test cases to run, or none, for those the world selects.
    pub test_cases: Vec<String>,
    /// The values given in place of the defaults, in the form of a request.
    pub values: Map<String, Value>,
    /// The directory of the recorded traces the test cases are run against,
    /// `<test case>.json` each, or none, for a run against the adapter the program
    /// is linked with.
    pub traces: Option<PathBuf>,
    /// The directory everything is written to.
    pub directory: PathBuf,
    pub patience: Patience,
}

/// A module parameter that has to be given a value.
#[derive(Clone, Debug)]
pub struct Needed<'s> {
    pub name: &'s str,
    /// Its type, for a person: `uint32`, `string of at most 64 bytes`.
    pub form: String,
    pub description: Option<&'s str>,
    /// Whether it is neither shown as it is typed nor kept in the clear.
    pub is_secret: bool,
}

impl Campaign<'_> {
    /// Runs the campaign. `ask` is asked for each value a test case reads that has
    /// no default and is not given, and answers it as a person writes it.
    ///
    /// An error is of this manager: a file it cannot write, a trace that is not
    /// there, a value nobody gives. What becomes of the program is in the report.
    pub fn run(self, ask: &mut dyn FnMut(&Needed) -> io::Result<String>) -> io::Result<Report> {
        fs::create_dir_all(&self.directory)?;
        let describe = json!({
            "protocol": PROTOCOL, "request": "describe", "world": self.world,
        });
        let suite = match self.asks("describe", Asked::Describe, &describe)? {
            Conclusion {
                outcome: Outcome::Described(suite),
                ..
            } => suite,
            other => return Ok(Report::not_run("describe", other)),
        };
        let test_cases = self.chosen(&suite);
        if test_cases.is_empty() {
            return Ok(Report::of(Vec::new()));
        }
        let mut parameters = self.values.clone();
        for needed in needed(&suite, &test_cases, &self.values) {
            let given = ask(&needed)?;
            let value = value_of(&suite, needed.name, given);
            parameters.insert(needed.name.to_string(), value);
        }
        // Everything is judged before the first test case runs, so nobody finds out
        // in the middle of a campaign that the last one cannot.
        let check = json!({
            "protocol": PROTOCOL, "request": "check", "world": self.world,
            "test_cases": test_cases, "parameters": parameters,
        });
        match self.asks("check", Asked::Check, &check)? {
            Conclusion {
                outcome: Outcome::Accepted,
                ..
            } => {}
            other => return Ok(Report::not_run("check", other)),
        }
        let mut requests = Vec::new();
        for test_case in test_cases {
            let mut run = json!({
                "protocol": PROTOCOL, "request": "run", "world": self.world,
                "test_case": test_case, "parameters": parameters,
            });
            if let Some(traces) = &self.traces {
                run["replay"] = trace(&traces.join(format!("{test_case}.json")))?;
            }
            requests.push((test_case, run));
        }
        let mut rows = Vec::new();
        for (test_case, run) in requests {
            let conclusion = self.runs(&test_case, &run)?;
            rows.push(Row {
                test_case,
                conclusion,
            });
        }
        Ok(Report::of(rows))
    }

    /// The test cases to run: those that are named, as they are, since the program
    /// judges them; or those the world selects, in the order of the suite.
    fn chosen(&self, suite: &Value) -> Vec<String> {
        if !self.test_cases.is_empty() {
            return self.test_cases.clone();
        }
        list(&suite["test_cases"])
            .filter(|test_case| test_case["selected"] == true)
            .filter_map(|test_case| test_case["name"].as_str())
            .map(str::to_string)
            .collect()
    }

    /// Asks `request`, which runs nothing, of a process of its own.
    fn asks(&self, name: &str, asked: Asked, request: &Value) -> io::Result<Conclusion> {
        let errors = self.directory.join(format!("{name}.stderr.txt"));
        let command = self.command(&errors)?;
        Ok(exchange(
            command,
            asked,
            request,
            self.patience,
            &mut |_| {},
        ))
    }

    /// Runs `test_case`, as `request` asks, and keeps what came of it.
    fn runs(&self, test_case: &str, request: &Value) -> io::Result<Conclusion> {
        let directory = self.directory.join("test_cases").join(as_a_file(test_case));
        let mut documents = Documents::in_directory(&directory)?;
        let command = self.command(&directory.join("stderr.txt"))?;
        let conclusion = exchange(command, Asked::Run, request, self.patience, &mut |frame| {
            documents.take(frame)
        });
        documents.end(&conclusion)?;
        Ok(conclusion)
    }

    /// The command of the program, whose standard error is the file `errors`: a file
    /// does not fill as a pipe does that nobody reads.
    fn command(&self, errors: &Path) -> io::Result<Command> {
        let mut command = (self.program)();
        command.stderr(File::create(errors)?);
        Ok(command)
    }
}

/// The items of `value`, a list.
fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

/// The module parameters that have to be given a value, in the order of the suite:
/// those a test case of `test_cases` reads, itself or by its test bed, that have no
/// default and are not in `given`.
fn needed<'s>(
    suite: &'s Value,
    test_cases: &[String],
    given: &Map<String, Value>,
) -> Vec<Needed<'s>> {
    let read: BTreeSet<&str> = list(&suite["test_cases"])
        .filter(|one| test_cases.iter().any(|name| one["name"] == name.as_str()))
        .flat_map(|one| list(&one["module_parameters"]).chain(list(&one["test_bed_values"])))
        .filter_map(Value::as_str)
        .collect();
    list(&suite["module_parameters"])
        .filter(|parameter| parameter.get("default").is_none())
        .filter_map(|parameter| {
            let name = parameter["name"].as_str()?;
            (read.contains(name) && !given.contains_key(name)).then(|| Needed {
                name,
                form: form(&parameter["type"]),
                description: parameter.get("description").and_then(Value::as_str),
                is_secret: parameter["secret"] == true,
            })
        })
        .collect()
}

/// The type `of` a parameter in words.
fn form(of: &Value) -> String {
    let text = |member: &str| of[member].as_str().unwrap_or_default();
    match text("base") {
        "string" => format!("text of at most {} bytes", text("bound")),
        "bytes" => format!("at most {} octets, in upper-case hex", text("bound")),
        "enum" => {
            let variants: Vec<&str> = list(&of["variants"]).filter_map(Value::as_str).collect();
            format!("one of {}", variants.join(", "))
        }
        "bool" => "true or false".to_string(),
        integer => integer.to_string(),
    }
}

/// The value of the module parameter `name` that a person wrote as `text`. A truth
/// value is one of JSON and every other value is a text. Whether it fits its type
/// the program judges, here as in every other place.
fn value_of(suite: &Value, name: &str, text: String) -> Value {
    let is_bool = list(&suite["module_parameters"])
        .any(|parameter| parameter["name"] == name && parameter["type"]["base"] == "bool");
    match (is_bool, text.as_str()) {
        (true, "true") => json!(true),
        (true, "false") => json!(false),
        _ => json!(text),
    }
}

/// The trace in the file `path`. A trace that is not there ends the campaign before
/// it begins: without it the test case would be run against the adapter the program
/// is linked with, and so against a real system nobody asked for.
fn trace(path: &Path) -> io::Result<Value> {
    let said = |error: io::Error| {
        io::Error::new(
            error.kind(),
            format!("the trace {}: {error}", path.display()),
        )
    };
    let text = fs::read_to_string(path).map_err(said)?;
    serde_json::from_str(&text).map_err(|error| said(error.into()))
}

/// The name `test_case` as a directory of its own: a program names its test cases,
/// and a name is no way out of the directory it is given.
fn as_a_file(test_case: &str) -> String {
    test_case
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' => char::from(byte).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No name leads out of the directory, and two names have two directories.
    #[test]
    fn a_test_case_has_a_directory_of_its_own() {
        assert_eq!(as_a_file("answers_the_job"), "answers_the_job");
        assert_eq!(as_a_file("../a/b"), "%2E%2E%2Fa%2Fb");
        assert_eq!(as_a_file("a%2Fb"), "a%252Fb");
    }

    /// A value is asked for where a chosen test case reads it, itself or by its test
    /// bed, and only where nothing stands for it. What a person writes for a truth
    /// value is one where it is; else it is left for the program to refuse.
    #[test]
    fn a_person_is_asked_for_what_nothing_stands_for() {
        let parameter = |name: &str, base: &str| json!({ "name": name, "type": { "base": base }, "secret": false });
        let mut limit = parameter("limit", "uint32");
        limit["default"] = json!("500");
        let suite = json!({
            "module_parameters": [
                parameter("bed", "uint8"), limit, parameter("flag", "bool"),
                parameter("given", "uint8"), parameter("other", "uint8"),
            ],
            "test_cases": [
                { "name": "runs", "module_parameters": ["flag", "limit", "given"],
                  "test_bed_values": ["bed"] },
                { "name": "does_not", "module_parameters": ["other"], "test_bed_values": [] },
            ],
        });
        let given = Map::from_iter([("given".to_string(), json!("1"))]);
        let needed = needed(&suite, &["runs".to_string()], &given);
        let names: Vec<&str> = needed.iter().map(|needed| needed.name).collect();
        assert_eq!(names, ["bed", "flag"]);

        let value = |name: &str, text: &str| value_of(&suite, name, text.to_string());
        assert_eq!(value("flag", "true"), json!(true));
        assert_eq!(value("flag", "yes"), json!("yes"));
        assert_eq!(value("bed", "true"), json!("true"));
    }
}
