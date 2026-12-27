// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a name stands for in a shell script, for the suites that read its
//! commands.
//!
//! A gate names its feature list by a variable (`--features "$features"`), one
//! it assigns or one a library it sources does, and a suite that asks what a
//! command enables has to read the variable as the shell does. The text alone
//! decides that only where the name has one value wherever it is given one, so a
//! name is read there and left as it is spelled everywhere else, for the caller
//! to refuse.
//!
//! `cli_feature_gating` and `hook_ci_parity` each had a reader of their own, and
//! each was wrong where the other was right. The first took the value given last,
//! so a list assigned in one branch and emptied in the other read as whichever
//! branch stands lower. The second took a library's assignments at any
//! indentation, so what a function of the library assigns read as given, though
//! no one had called it. And both passed over an assignment they could not read,
//! so a list given plainly and then extended (`features="$features,ffi"`) read as
//! the first of the two.

use std::collections::BTreeMap;

/// `script` as its commands read when it runs them: each name it or a library
/// it sources gives one plain value ([`given_by`]) written as that value.
/// `library` answers the text of a file by its path from the root.
pub fn with_names_read(script: &str, library: impl Fn(&str) -> Option<String>) -> String {
    expanded(script, &given_by(script, library))
}

/// The names `script` gives one plain value, and that value.
///
/// An assignment is a line of its own, `name=value`. Its value is plain when it
/// is bare or in one pair of quotes, with no space, no expansion and no quote of
/// its own in it. A name that is anywhere given another value, or one that is not
/// plain, is left out: which of them a command reads depends on where it stands.
///
/// The assignments of a library count beside the script's own, those that start
/// their line: an indented one is of a function or a branch of the library, and
/// is given when that runs and not when the file is read.
pub fn given_by(
    script: &str,
    library: impl Fn(&str) -> Option<String>,
) -> BTreeMap<String, String> {
    let mut given: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut give = |line: &str| {
        let Some((name, value)) = assignment(line) else {
            return;
        };
        given
            .entry(name.to_string())
            .and_modify(|held| {
                if held.as_deref() != value {
                    *held = None;
                }
            })
            .or_insert_with(|| value.map(str::to_string));
    };
    for line in script.lines() {
        let line = line.trim();
        match sourced(line).and_then(&library) {
            Some(text) => text.lines().for_each(&mut give),
            None => give(line),
        }
    }
    given
        .into_iter()
        .filter_map(|(name, value)| value.map(|value| (name, value)))
        .collect()
}

/// The name a line assigns, and its value where that is plain.
fn assignment(line: &str) -> Option<(&str, Option<&str>)> {
    let (name, value) = line.split_once('=')?;
    let (name, extends) = match name.strip_suffix('+') {
        Some(name) => (name, true),
        None => (name, false),
    };
    let named = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !named {
        return None;
    }
    let value = ['"', '\'']
        .iter()
        .find_map(|quote| value.strip_prefix(*quote)?.strip_suffix(*quote))
        .unwrap_or(value);
    let plain = !extends
        && !value
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '$' | '`' | '"' | '\'' | '(' | ')' | ';'));
    Some((name, plain.then_some(value)))
}

/// The file a line sources, by its path from the root, when the line is one
/// `source "$SCE_REPO_ROOT/<path>"`, which is how a gate names a library of
/// `scripts/lib`. A file named any other way is not read here, and a name only
/// it gives a value is left as it is spelled.
fn sourced(line: &str) -> Option<&str> {
    line.strip_prefix("source \"$SCE_REPO_ROOT/")?
        .strip_suffix('"')
}

/// `text` with each `$name` and `${name}` that `given` has a value for written
/// as that value. Any other expansion is left as it stands.
pub fn expanded(text: &str, given: &BTreeMap<String, String>) -> String {
    let expansion =
        regex::Regex::new(r"\$(?:\{([A-Za-z_][A-Za-z0-9_]*)\}|([A-Za-z_][A-Za-z0-9_]*))")
            .expect("pattern");
    expansion
        .replace_all(text, |found: &regex::Captures<'_>| {
            let name = found
                .get(1)
                .or_else(|| found.get(2))
                .expect("one of the two names")
                .as_str();
            given
                .get(name)
                .cloned()
                .unwrap_or_else(|| found[0].to_string())
        })
        .into_owned()
}
