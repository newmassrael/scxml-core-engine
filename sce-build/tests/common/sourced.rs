// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What the `source` lines of a shell script name, for the suites that ask.
//!
//! A script names a library by a path from the root of the checkout or from
//! the directory the script lies in, and spells that directory in place or by
//! a variable it assigned above. Which of the two `$SCRIPT_DIR/lib/x.sh` is
//! only the assignment says, so the word is expanded as the shell would
//! expand it, from the lines above it. A reader that took each interpolation
//! for the root called a library beside its script absent from the checkout,
//! and passed over every word it could not cut at a space.
//!
//! What is expanded is what the scripts use: the quotes, a variable, and the
//! four commands a script finds a directory with (`dirname`, `cd .. && pwd`,
//! `pwd` and `git rev-parse --show-toplevel`, each script being run from the
//! root). Any other word is answered as undecided, for the caller to judge.

#![allow(dead_code)]

/// The variable a gate's library assigns the root of the checkout to, which
/// the gates and the libraries it sources read without assigning it.
const ROOT_THE_GATES_SHARE: &str = "SCE_REPO_ROOT";

/// What one `source` line names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sourced {
    /// A file of the checkout, by its path from the root.
    InCheckout(String),
    /// A file of the machine: one outside the checkout, or a bare name, which
    /// the shell looks for on `PATH`.
    OfTheMachine(String),
    /// A word the text of the script does not decide, as the line spells it.
    Undecided(String),
}

/// What each `source` line of `text`, the script at the path `script` of the
/// checkout, names, in the order of the lines.
pub fn sourced_by(script: &str, text: &str) -> Vec<Sourced> {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter_map(|(at, line)| {
            let line = line.trim_start();
            let argument = line
                .strip_prefix("source ")
                .or_else(|| line.strip_prefix(". "))?;
            let above = Above {
                script,
                lines: &lines[..at],
            };
            Some(match above.word(argument.trim_start()) {
                (_, Some(path)) => placed(&path),
                (spelled, None) => Sourced::Undecided(spelled.to_string()),
            })
        })
        .collect()
}

/// `path`, read from the root of the checkout, without its `.` and `..`.
fn placed(path: &str) -> Sourced {
    if path.starts_with('/') || !path.contains('/') {
        return Sourced::OfTheMachine(path.to_string());
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Sourced::OfTheMachine(path.to_string());
                }
            }
            name => parts.push(name),
        }
    }
    Sourced::InCheckout(parts.join("/"))
}

/// The script a word stands in and the lines above it, which give its
/// variables their values.
#[derive(Clone, Copy)]
struct Above<'t> {
    script: &'t str,
    lines: &'t [&'t str],
}

impl Above<'_> {
    /// The first word of `text` as it is spelled, and what the shell expands
    /// it to where the lines above decide that.
    fn word<'w>(&self, text: &'w str) -> (&'w str, Option<String>) {
        let mut expanded = Some(String::new());
        let mut quoted = false;
        let mut at = 0;
        while let Some(c) = text[at..].chars().next() {
            let (read, value) = match c {
                '"' => {
                    quoted = !quoted;
                    (1, Some(String::new()))
                }
                '$' => self.interpolation(&text[at..]),
                '\'' | '`' | '\\' => (1, None),
                c if !quoted && (c.is_whitespace() || ";&|<>)".contains(c)) => break,
                c => (c.len_utf8(), Some(c.to_string())),
            };
            expanded = expanded.zip(value).map(|(head, tail)| head + &tail);
            at += read;
        }
        (&text[..at], expanded)
    }

    /// How much of `text`, which begins at a `$`, one interpolation takes, and
    /// what it stands for.
    fn interpolation(&self, text: &str) -> (usize, Option<String>) {
        if text.starts_with("$(") {
            return match closing(text) {
                Some(close) => (close + 1, self.command(&text[2..close])),
                None => (text.len(), None),
            };
        }
        if let Some(braced) = text.strip_prefix("${") {
            return match braced.split_once('}') {
                Some((name, _)) => (name.len() + "${}".len(), self.value(name)),
                None => (text.len(), None),
            };
        }
        let name = &text[1..];
        let end = name
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(name.len());
        (end + 1, self.value(&name[..end]))
    }

    /// The directory a command substitution prints.
    fn command(&self, command: &str) -> Option<String> {
        let command = command.trim();
        if command == "pwd" || command == "git rev-parse --show-toplevel" {
            return Some(".".to_string());
        }
        if let Some(path) = command.strip_prefix("dirname ") {
            let path = self.word(path).1?;
            return Some(match path.rsplit_once('/') {
                Some((directory, _)) => directory.to_string(),
                None => ".".to_string(),
            });
        }
        let directory = command.strip_prefix("cd ")?.strip_suffix("&& pwd")?;
        self.word(directory).1
    }

    /// What `$name` holds: the script itself by the names the shell gives it,
    /// and otherwise the value the last line above assigns, itself read from
    /// the lines above that one.
    fn value(&self, name: &str) -> Option<String> {
        if matches!(name, "0" | "BASH_SOURCE[0]") {
            return Some(self.script.to_string());
        }
        let assigned = self.lines.iter().enumerate().rev().find_map(|(at, line)| {
            let line = line.trim_start();
            let assignment = ["local ", "export ", "readonly "]
                .iter()
                .find_map(|declared| line.strip_prefix(declared))
                .unwrap_or(line);
            let value = assignment.strip_prefix(name)?.strip_prefix('=')?;
            let above = Above {
                script: self.script,
                lines: &self.lines[..at],
            };
            Some(above.word(value).1)
        });
        match assigned {
            Some(value) => value,
            None => (name == ROOT_THE_GATES_SHARE).then(|| ".".to_string()),
        }
    }
}

/// Where the parenthesis `text` opens first closes.
fn closing(text: &str) -> Option<usize> {
    let mut open = 0usize;
    for (at, c) in text.char_indices() {
        match c {
            '(' => open += 1,
            ')' => {
                open -= 1;
                if open == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}
