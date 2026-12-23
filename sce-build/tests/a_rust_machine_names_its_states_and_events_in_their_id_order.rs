// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust machine's name table lists its states and its events in the order
//! the machine numbers them (docs/adr/0244).
//!
//! `sce-codegen generate -l rust` writes `<machine>.names.json` beside
//! `<machine>_sm.rs`. A record of the runtime names a state by its `StateId`
//! and an event by its `EventId`, and a reader finds the name at that row of
//! the table, so the table is held here to the machine it is written with:
//! row `i` of `states` is the name `get_state_name` gives the `i`th variant
//! of `STATES`, and row `i` of `events` the name `get_event_name` gives the
//! `i`th of `EVENTS`, the null event last as `""`. Its `source_hash` is the
//! one the sourcemap of the same directory carries.
//!
//! Turns red if the table is written in another order than the template
//! numbers by (a sort of its own, the model's state order where the tables'
//! is another, the null event left out or put first), or if `generate` stops
//! writing it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build manifest dir has parent (workspace root)")
        .to_path_buf()
}

/// Generate `fixture` as a Rust machine into a directory of its own, with the
/// generator's own text (no formatter), and return the directory.
fn generate(fixture: &str, options: &[&str]) -> tempfile::TempDir {
    let out = tempfile::tempdir().expect("temp directory");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["generate", "-l", "rust", "--no-format"])
        .args(options)
        .arg("-o")
        .arg(out.path())
        .arg(repo_root().join(fixture))
        .output()
        .expect("spawn sce-codegen");
    assert!(
        output.status.success(),
        "sce-codegen generate -l rust {fixture} failed\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    out
}

fn json(path: &Path) -> serde_json::Value {
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{} is no JSON: {e}", path.display()))
}

/// The items of the slice constant that `opener` begins, as written.
fn listed<'a>(code: &'a str, opener: &str) -> Vec<&'a str> {
    let start = code
        .find(opener)
        .unwrap_or_else(|| panic!("the machine has no `{opener}`"))
        + opener.len();
    let rest = &code[start..];
    let end = rest.find("];").expect("the list ends");
    rest[..end]
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect()
}

/// The arms of the function `function` of the machine: each variant with the
/// name the arm gives it.
fn arms<'a>(code: &'a str, function: &str) -> BTreeMap<&'a str, String> {
    let start = code
        .find(function)
        .unwrap_or_else(|| panic!("the machine has no `{function}`"));
    let rest = &code[start + function.len()..];
    let end = rest.find("fn ").unwrap_or(rest.len());
    rest[..end]
        .lines()
        .filter_map(|line| {
            let (variant, name) = line.trim().split_once(" => ")?;
            let name = serde_json::from_str::<String>(name.trim_end_matches(',')).ok()?;
            Some((variant, name))
        })
        .collect()
}

/// The names `function` gives the variants `opener` lists, in its order.
fn named(code: &str, opener: &str, function: &str) -> Vec<String> {
    let names = arms(code, function);
    listed(code, opener)
        .into_iter()
        .map(|variant| {
            names
                .get(variant)
                .unwrap_or_else(|| panic!("`{function}` names no `{variant}`"))
                .clone()
        })
        .collect()
}

fn names(table: &serde_json::Value, member: &str) -> Vec<String> {
    table[member]
        .as_array()
        .unwrap_or_else(|| panic!("the table has no list `{member}`"))
        .iter()
        .map(|name| name.as_str().expect("a name is a text").to_owned())
        .collect()
}

/// Hold the one name table generated from `fixture` to its machine.
fn holds(fixture: &str, options: &[&str]) {
    let out = generate(fixture, options);
    let tables: Vec<PathBuf> = std::fs::read_dir(out.path())
        .expect("read the output directory")
        .map(|entry| entry.expect("an entry of the output directory").path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".names.json"))
        })
        .collect();
    assert_eq!(
        tables.len(),
        1,
        "{fixture}: one machine, one table: {tables:?}"
    );
    let table = json(&tables[0]);
    assert_eq!(table["format"], "sce-name-table");
    assert_eq!(table["v"], 1);
    let machine = table["machine"]
        .as_str()
        .expect("the table names its machine");
    assert_eq!(
        tables[0].file_name().and_then(|name| name.to_str()),
        Some(format!("{machine}.names.json").as_str())
    );
    let code_path = out.path().join(format!("{machine}_sm.rs"));
    let code = std::fs::read_to_string(&code_path)
        .unwrap_or_else(|e| panic!("read {}: {e}", code_path.display()));
    let sourcemap = json(&out.path().join("sce_sourcemap.json"));
    assert_eq!(
        table["source_hash"], sourcemap["source_hash"],
        "the table is headed by the digest of the files it is written with"
    );

    let states = named(
        &code,
        "const STATES: &'static [Self::State] = &[",
        "fn get_state_name",
    );
    assert!(!states.is_empty());
    assert_eq!(
        names(&table, "states"),
        states,
        "{fixture}: the states by StateId"
    );

    let events = named(
        &code,
        "const EVENTS: &'static [Self::Event] = &[",
        "fn get_event_name",
    );
    assert_eq!(
        events.last().map(String::as_str),
        Some(""),
        "the null event is last"
    );
    assert_eq!(
        names(&table, "events"),
        events,
        "{fixture}: the events by EventId"
    );
}

#[test]
fn a_flat_machine_names_its_states_and_events_in_their_id_order() {
    holds("examples/traffic_light/traffic_light.scxml", &[]);
}

#[test]
fn a_machine_of_regions_and_histories_names_them_in_their_id_order() {
    holds(
        "sce-build/tests/fixtures/no_std/parallel_history_probe.scxml",
        &["--no-std"],
    );
}
