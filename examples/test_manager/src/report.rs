// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a person is told: how the run of each test case ended (docs/adr/0247, D6).

use std::collections::BTreeMap;
use std::fmt;

use serde_json::Value;

use crate::reader::{Conclusion, Outcome};

/// How a campaign ended.
#[derive(Debug)]
pub struct Report {
    pub rows: Vec<Row>,
    /// Why no test case was run, where that is so: what was asked, and what came of
    /// it.
    pub not_run: Option<(String, Conclusion)>,
}

/// How the run of one test case ended.
#[derive(Debug)]
pub struct Row {
    pub test_case: String,
    pub conclusion: Conclusion,
}

impl Report {
    pub(crate) fn of(rows: Vec<Row>) -> Self {
        Report {
            rows,
            not_run: None,
        }
    }

    pub(crate) fn not_run(asked: &str, conclusion: Conclusion) -> Self {
        Report {
            rows: Vec::new(),
            not_run: Some((asked.to_string(), conclusion)),
        }
    }

    /// Whether test cases were run and every one of them passed.
    pub fn passed(&self) -> bool {
        !self.rows.is_empty() && self.rows.iter().all(|row| row.conclusion.passed())
    }
}

impl fmt::Display for Report {
    /// A line for each test case, its name, which of the three ends its run had and
    /// what is to be said of it; and a line that counts them. A verdict, a stop and
    /// a failure are counted apart, and what a failure came after is shown and not
    /// counted.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some((asked, conclusion)) = &self.not_run {
            writeln!(
                f,
                "nothing was run, for the `{asked}` ended: {}",
                said(conclusion).1
            )?;
            if let Outcome::Refused(refusals) = &conclusion.outcome {
                for refusal in refusals {
                    writeln!(f, "  {}", refused(refusal))?;
                }
            }
            return Ok(());
        }
        let width = |row: &Row| printable(&row.test_case).chars().count();
        let width = self.rows.iter().map(width).max().unwrap_or(0);
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for row in &self.rows {
            let (counted, words) = said(&row.conclusion);
            writeln!(f, "{:width$}  {words}", printable(&row.test_case))?;
            *counts.entry(counted).or_default() += 1;
        }
        let counts: Vec<String> = counts
            .iter()
            .map(|(counted, count)| format!("{count} {counted}"))
            .collect();
        let counts = match counts.as_slice() {
            [] => "none is selected".to_string(),
            counts => counts.join(", "),
        };
        writeln!(f, "{} test cases: {counts}", self.rows.len())
    }
}

/// What `conclusion` is counted as, and what is said of it.
fn said(conclusion: &Conclusion) -> (String, String) {
    let (counted, words) = match &conclusion.outcome {
        Outcome::Verdict { verdict, error } => {
            let why = error
                .as_ref()
                .map(|error| format!(" ({}: {})", text(&error["cause"]), text(&error["detail"])));
            (verdict.clone(), why.unwrap_or_default())
        }
        Outcome::Stopped { by } => ("stopped".to_string(), format!(" by {}", printable(by))),
        Outcome::Failed(failure) => {
            let port = failure.system_port.as_ref();
            let port = port.map(|port| format!(" on {}", printable(port)));
            let words = format!(
                " with {}{}: {}",
                failure.name,
                port.unwrap_or_default(),
                printable(&failure.detail)
            );
            ("failed".to_string(), words)
        }
        Outcome::Refused(refusals) => {
            let words = format!(" for {} reason(s)", refusals.len());
            ("refused".to_string(), words)
        }
        Outcome::Described(_) => ("described".to_string(), String::new()),
        Outcome::Accepted => ("accepted".to_string(), String::new()),
    };
    let unbelieved = conclusion.unbelieved.as_ref().map(|end| {
        let said = end.get("verdict").unwrap_or(&end["outcome"]);
        format!("; it had said `{}`", text(said))
    });
    let words = format!("{counted}{words}{}", unbelieved.unwrap_or_default());
    (counted, words)
}

/// `refusal` in a line.
fn refused(refusal: &Value) -> String {
    let [subject, name, reason, detail] =
        ["subject", "name", "reason", "detail"].map(|member| text(&refusal[member]));
    format!("{subject} {name}: {reason}: {detail}")
}

fn text(value: &Value) -> String {
    printable(value.as_str().unwrap_or_default())
}

/// `text`, which a program wrote, on one line of a terminal: a control character is
/// shown and not obeyed.
fn printable(text: &str) -> String {
    text.chars()
        .map(|one| match one.is_control() {
            true => one.escape_default().to_string(),
            false => one.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reader::Failure;
    use serde_json::json;

    fn of(outcome: Outcome) -> Conclusion {
        Conclusion {
            outcome,
            unbelieved: None,
        }
    }

    fn verdict(verdict: &str, error: Option<Value>) -> Conclusion {
        let verdict = verdict.to_string();
        of(Outcome::Verdict { verdict, error })
    }

    fn failure(name: &str, system_port: Option<&str>, detail: &str) -> Conclusion {
        of(Outcome::Failed(Failure {
            name: name.to_string(),
            system_port: system_port.map(str::to_string),
            detail: detail.to_string(),
        }))
    }

    /// Each of the three ends is said and counted as itself, so an `error` of a test
    /// case is no failure of the test system, and a verdict that is not believed is
    /// shown and not counted. What a program wrote moves nothing on the terminal.
    #[test]
    fn each_end_is_said_and_counted_as_itself() {
        let row = |test_case: &str, conclusion| Row {
            test_case: test_case.to_string(),
            conclusion,
        };
        let error = json!({ "cause": "no-verdict", "detail": "nothing\nset" });
        let stopped = of(Outcome::Stopped {
            by: "request".to_string(),
        });
        let mut disagrees = failure("exit-disagrees", None, "the process ended");
        disagrees.unbelieved = Some(json!({ "outcome": "verdict", "verdict": "pass" }));
        let report = Report::of(vec![
            row("a", verdict("pass", None)),
            row("bcd", verdict("error", Some(error))),
            row("c", stopped),
            row("d", failure("adapter-failed", Some("sut"), "\u{1b}[2J")),
            row("e", disagrees),
        ]);
        assert!(!report.passed());
        assert_eq!(
            report.to_string(),
            "a    pass\n\
             bcd  error (no-verdict: nothing\\nset)\n\
             c    stopped by request\n\
             d    failed with adapter-failed on sut: \\u{1b}[2J\n\
             e    failed with exit-disagrees: the process ended; it had said `pass`\n\
             5 test cases: 1 error, 2 failed, 1 pass, 1 stopped\n"
        );
    }

    /// Nothing that was not run has passed, and a person is told all of why it was
    /// not.
    #[test]
    fn a_campaign_that_ran_nothing_has_not_passed() {
        assert!(Report::of(vec![Row {
            test_case: "a".to_string(),
            conclusion: verdict("pass", None),
        }])
        .passed());
        assert!(!Report::of(Vec::new()).passed());
        let refusal = json!({
            "subject": "feature", "name": "x", "reason": "unknown", "detail": "none of them",
        });
        let report = Report::not_run("check", of(Outcome::Refused(vec![refusal])));
        assert!(!report.passed());
        assert_eq!(
            report.to_string(),
            "nothing was run, for the `check` ended: refused for 1 reason(s)\n  \
             feature x: unknown: none of them\n"
        );
    }
}
