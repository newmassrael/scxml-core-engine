// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! `sce-codegen formal obligations` lists the obligations the generator derives
//! of a statechart (docs/adr/0169, D5, and its amendment of 2026-12-07): every
//! candidate invariant of the document's flat module in the initial states and
//! in each action of its `Next`, each by a stable name, a statement, its
//! dischargers, its inputs and a key. With `--error-format=json` the manifest
//! is one line on stdout, held to `schemas/sce-obligations.v1.schema.json`; a
//! document with no model, and one its parser refuses, leave through their
//! own diagnostics with nothing on stdout.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/formal_properties")
        .join(name)
}

fn shown(path: &Path) -> &str {
    path.to_str().expect("a fixture's path is UTF-8")
}

/// What a run of `sce-codegen` left: its status, its stdout and the one
/// diagnostic record on its stderr, where there is one.
struct Ran {
    status: Option<i32>,
    stdout: String,
    record: Option<Value>,
}

/// Run `sce-codegen` with `args`, the error format first where `json`.
fn codegen(json: bool, args: &[&str]) -> Ran {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    if json {
        command.arg("--error-format=json");
    }
    let ran = command.args(args).output().expect("sce-codegen runs");
    let stderr = String::from_utf8_lossy(&ran.stderr);
    Ran {
        status: ran.status.code(),
        stdout: String::from_utf8_lossy(&ran.stdout).into_owned(),
        record: stderr
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|value| value.get("code").is_some()),
    }
}

/// The manifest `formal obligations` writes of `args` in the form of records.
fn manifest(args: &[&str]) -> Value {
    let mut all = vec!["formal", "obligations"];
    all.extend_from_slice(args);
    let ran = codegen(true, &all);
    assert_eq!(ran.status, Some(0), "{:?}", ran.record);
    assert_eq!(
        ran.stdout.lines().count(),
        1,
        "the manifest is one line: {}",
        ran.stdout
    );
    serde_json::from_str(ran.stdout.trim()).expect("the manifest is JSON")
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("an array")
        .iter()
        .map(|item| item.as_str().expect("a text").to_string())
        .collect()
}

fn field_of_each(manifest: &Value, field: &str) -> Vec<String> {
    manifest["obligations"]
        .as_array()
        .expect("the obligations")
        .iter()
        .map(|obligation| obligation[field].as_str().expect("a text").to_string())
        .collect()
}

/// Turns red if an obligation of the door's flat module is left out or listed
/// twice (the loop over the candidates and the actions in
/// `obligations::derive`), if a step of a parameterised action is stated
/// without its range, or if the manifest leaves its schema.
#[test]
fn every_candidate_is_an_obligation_in_the_initial_states_and_in_each_action() {
    let door = fixture("door.scxml");
    let manifest = manifest(&[shown(&door), "--features=alarm"]);
    let houdini = codegen(
        true,
        &["model", shown(&door), "--features=alarm", "--houdini"],
    );
    assert_eq!(houdini.status, Some(0), "{:?}", houdini.record);
    let entry: Value = serde_json::from_str(houdini.stdout.trim()).expect("the Houdini entry");
    let candidates = strings(&entry["candidates"]);
    let actions: Vec<String> = entry["actions"]
        .as_array()
        .expect("the actions")
        .iter()
        .map(|action| action["name"].as_str().expect("a name").to_string())
        .collect();
    assert!(!candidates.is_empty() && !actions.is_empty());

    let names = field_of_each(&manifest, "name");
    assert_eq!(names.len(), candidates.len() * (1 + actions.len()));
    let distinct: std::collections::BTreeSet<&String> = names.iter().collect();
    assert_eq!(distinct.len(), names.len(), "two obligations share a name");
    let prefix = format!("inductive:{}:/scxml:", shown(&door));
    for candidate in &candidates {
        assert!(names.contains(&format!("{prefix}{candidate}:initial")));
        for action in &actions {
            assert!(
                names.contains(&format!("{prefix}{candidate}:{action}")),
                "no obligation of {candidate} in {action}"
            );
        }
    }
    let model = &manifest["documents"][0]["model"];
    assert_eq!(strings(&model["invariant"]), candidates);
    // A step starts from any state within the bound, which the candidates
    // that type the variables narrow: the model names no operator of types.
    assert!(model["types"].is_null(), "{model}");
    assert!(
        model["gen"].as_u64().is_some_and(|bound| bound >= 1),
        "{model}"
    );
    let statements = field_of_each(&manifest, "statement");
    assert!(
        statements
            .iter()
            .any(|s| s.starts_with("\\A i \\in 1..DelayedCapacity : Inv /\\ Due(i) => ")),
        "no step of Due is quantified over its range: {statements:?}"
    );
    assert!(statements.contains(&format!("Init => {}", candidates[0])));

    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../schemas/sce-obligations.v1.schema.json"),
        )
        .expect("the obligations schema"),
    )
    .expect("the schema is JSON");
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema)
        .expect("the schema compiles");
    let found: Vec<String> = match validator.validate(&manifest) {
        Ok(()) => Vec::new(),
        Err(errors) => errors.map(|e| e.to_string()).collect(),
    };
    assert!(found.is_empty(), "{found:?}");
}

/// Turns red if a name moves between two runs on one document, or a key stays
/// when the slots a queue is held in move (the limits fed to every key in
/// `obligations::derive`).
#[test]
fn a_name_stays_and_a_key_moves_with_the_slots() {
    let door = fixture("door.scxml");
    let first = manifest(&[shown(&door), "--features=alarm"]);
    let again = manifest(&[shown(&door), "--features=alarm"]);
    let fewer = manifest(&[shown(&door), "--features=alarm", "--queue-slots=1"]);
    assert_eq!(field_of_each(&first, "name"), field_of_each(&again, "name"));
    assert_eq!(field_of_each(&first, "key"), field_of_each(&again, "key"));
    assert_eq!(field_of_each(&first, "name"), field_of_each(&fewer, "name"));
    for (before, after) in field_of_each(&first, "key")
        .iter()
        .zip(field_of_each(&fewer, "key"))
    {
        assert_ne!(before, &after, "a key is of the limits it was derived at");
    }
    assert_eq!(fewer["limits"]["queue_slots"], 1);
}

/// Turns red if the listing a person reads drops an obligation's statement,
/// the kinds not derived, or the count (`obligations::listing`).
#[test]
fn the_listing_names_each_obligation_with_its_statement() {
    let door = fixture("door.scxml");
    let records = manifest(&[shown(&door), "--features=alarm"]);
    let count = records["obligations"]
        .as_array()
        .expect("obligations")
        .len();
    let ran = codegen(
        false,
        &["formal", "obligations", shown(&door), "--features=alarm"],
    );
    assert_eq!(ran.status, Some(0));
    let lines: Vec<&str> = ran.stdout.lines().collect();
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with("  inductive:"))
            .count(),
        count
    );
    assert!(lines
        .iter()
        .any(|line| line.starts_with("  inductive:") && line.contains(": Init => ")));
    assert!(lines
        .iter()
        .any(|line| line.starts_with("not derived: well-formed")));
    assert_eq!(
        lines.last().copied(),
        Some(format!("{count} obligation(s) of 1 document(s)").as_str())
    );
}

/// Turns red if a document with no model is listed with no obligation rather
/// than refused (the `document_model::write` error mapped through
/// `Unread::Formal`), or if the refusal writes anything on stdout.
#[test]
fn a_document_with_no_model_is_refused_with_no_translation() {
    let door = fixture("door.scxml");
    let ran = codegen(true, &["formal", "obligations", shown(&door)]);
    assert_eq!(ran.status, Some(7), "{:?}", ran.record);
    assert_eq!(ran.stdout, "");
    let record = ran.record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/no-translation");
    assert_eq!(record["stage"], "formal");
}

/// Turns red if a document the parser refuses is listed, or refused under
/// another code than its parser's (the `Unread::Document` arm of the command).
#[test]
fn a_document_the_parser_refuses_leaves_with_its_own_diagnostic() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let bad = dir.path().join("bad.scxml");
    std::fs::write(
        &bad,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" \
         name=\"bad\" initial=\"s0\">\n\
         \x20 <state id=\"s0\"><transition event=\"go\" target=\"s1\"\n\
         </scxml>\n",
    )
    .expect("the document is written");
    let ran = codegen(true, &["formal", "obligations", shown(&bad)]);
    assert_ne!(ran.status, Some(0));
    assert_eq!(ran.stdout, "");
    let record = ran.record.expect("a diagnostic record");
    assert_eq!(record["code"], "xml/parse", "{record}");
}
