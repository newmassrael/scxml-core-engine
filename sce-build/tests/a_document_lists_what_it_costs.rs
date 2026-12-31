// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! `sce-codegen formal costs` lists what a call of each algorithm and a
//! macrostep of each statechart costs at most (docs/adr/0169, D2 item 5): the
//! term over the bounds its document states, its value at the build's limits,
//! and each budget it is held to, the document's or its kind's default and,
//! under `--deploy`, the deployment's budget of a reaction. With
//! `--error-format=json` the listing is one line on stdout, held to
//! `schemas/sce-costs.v1.schema.json`; a cost past its budget is listed and
//! refused by nothing here, and a document its parser refuses leaves through
//! its own diagnostic with nothing on stdout.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// What `pairs.scxml` costs a call over the 4096 bytes `known` states.
const PAIRS_TERM: &str = "7*|known|^2 + 3*|known| + 6";
const PAIRS_CALL: u128 = 7 * 4096 * 4096 + 3 * 4096 + 6;

/// The reason `pairs_exempt.scxml`, the body of `pairs.scxml`, waives its
/// budget for.
const PAIRS_EXEMPT_REASON: &str =
    "a test of the exemption ledger: the walk of every pair is the point";

/// The default budget of a call, 2^24, and of a macrostep, 2^26.
const DEFAULT_CALL_BUDGET: u64 = 1 << 24;
const DEFAULT_MACROSTEP_BUDGET: u64 = 1 << 26;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cost_budget")
        .join(format!("{name}.scxml"))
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

/// Run `sce-codegen formal costs` with `args`, the error format first where
/// `json`.
fn costs(json: bool, args: &[&str]) -> Ran {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    if json {
        command.arg("--error-format=json");
    }
    let ran = command
        .args(["formal", "costs"])
        .args(args)
        .output()
        .expect("sce-codegen runs");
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

/// The listing `formal costs` writes of `args` in the form of records.
fn listing(args: &[&str]) -> Value {
    let ran = costs(true, args);
    assert_eq!(ran.status, Some(0), "{:?}", ran.record);
    assert_eq!(
        ran.stdout.lines().count(),
        1,
        "the listing is one line: {}",
        ran.stdout
    );
    serde_json::from_str(ran.stdout.trim()).expect("the listing is JSON")
}

/// The decimal value `value` holds.
fn decimal(value: &Value) -> u128 {
    value
        .as_str()
        .expect("a value is written as a decimal text")
        .parse()
        .expect("a value is a decimal number")
}

/// Turns red if the command lists a call or a macrostep with another term,
/// value or budget than the generator holds it to, refuses a cost past its
/// budget instead of listing it, or the listing leaves its schema.
#[test]
fn a_call_and_a_macrostep_are_listed_with_their_terms_and_budgets() {
    let listing = listing(&[shown(&fixture("pairs")), shown(&fixture("macrostep_pairs"))]);
    assert_eq!(listing["listing"], "sce-costs");
    assert!(listing["features"].is_null());
    let call = &listing["documents"][0]["call"];
    assert_eq!(listing["documents"][0]["kind"], "algorithm");
    assert_eq!(call["term"], PAIRS_TERM);
    assert_eq!(decimal(&call["value"]), PAIRS_CALL);
    assert_eq!(call["bounds"][0]["name"], "|known|");
    assert_eq!(call["bounds"][0]["value"], 4096);
    assert_eq!(call["budgets"][0]["from"], "default");
    assert_eq!(call["budgets"][0]["ticks"], DEFAULT_CALL_BUDGET);
    assert_eq!(call["budgets"][0]["within"], false);

    let machine = &listing["documents"][1]["macrostep"];
    assert_eq!(listing["documents"][1]["kind"], "statechart");
    assert_eq!(machine["microsteps"], "1");
    let transitions = machine["transitions"].as_array().expect("the transitions");
    assert_eq!(transitions.len(), 1, "{transitions:?}");
    assert_eq!(transitions[0]["state"], "idle");
    assert_eq!(transitions[0]["event"], "check");
    assert!(decimal(&transitions[0]["value"]) > PAIRS_CALL);
    let cost = &machine["cost"];
    assert!(decimal(&cost["value"]) >= decimal(&transitions[0]["value"]));
    assert_eq!(cost["budgets"].as_array().map(Vec::len), Some(1));
    assert_eq!(cost["budgets"][0]["from"], "default");
    assert_eq!(cost["budgets"][0]["ticks"], DEFAULT_MACROSTEP_BUDGET);
    assert_eq!(cost["budgets"][0]["within"], false);
    assert!(cost["budgets"][0].get("exempt").is_none());
    held_to_the_schema(&listing);
}

/// Panics unless `listing` is held to `schemas/sce-costs.v1.schema.json`.
fn held_to_the_schema(listing: &Value) {
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../schemas/sce-costs.v1.schema.json"),
        )
        .expect("the costs schema"),
    )
    .expect("the schema is JSON");
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema)
        .expect("the schema compiles");
    let found: Vec<String> = match validator.validate(listing) {
        Ok(()) => Vec::new(),
        Err(errors) => errors.map(|e| e.to_string()).collect(),
    };
    assert!(found.is_empty(), "{found:?}");
}

/// Turns red if a budget an exemption waives is listed without its reason, or
/// counted as a cost past a budget (`exempt` of `BudgetHeld` and the verdict of
/// `costs::listing`, docs/adr/0169, D4).
#[test]
fn a_waived_budget_is_listed_with_its_reason_and_not_counted() {
    let path = fixture("pairs_exempt");
    let listing = listing(&[shown(&path)]);
    let budget = &listing["documents"][0]["call"]["budgets"][0];
    assert_eq!(budget["from"], "default");
    assert_eq!(budget["within"], false);
    assert_eq!(budget["exempt"], PAIRS_EXEMPT_REASON);
    held_to_the_schema(&listing);

    let ran = costs(false, &[shown(&path)]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.record);
    let lines: Vec<&str> = ran.stdout.lines().collect();
    let expected = format!(
        "  a call costs at most {PAIRS_TERM} ticks: {PAIRS_CALL}; past, and exempt from, the \
         default budget, {DEFAULT_CALL_BUDGET} (exempt: {PAIRS_EXEMPT_REASON})"
    );
    assert!(lines.contains(&expected.as_str()), "{lines:#?}");
    assert_eq!(
        lines.last().copied(),
        Some("1 document(s), 0 cost(s) past a budget")
    );
}

/// Turns red if a macrostep read under a deployment is not held to the
/// deployment's budget of a reaction beside the default of a macrostep (the
/// model read through `--deploy` and `Budget::Reaction` in the listing).
#[test]
fn a_deployment_adds_its_budget_of_a_reaction() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in ["macrostep_xor", "xor_all"] {
        std::fs::copy(fixture(name), dir.path().join(format!("{name}.scxml")))
            .expect("copy the fixture");
    }
    let deploy = dir.path().join("deploy.yaml");
    std::fs::write(
        &deploy,
        "version: \"1.0\"\nreaction_budget_ticks: 10\ntopology:\n  device:\n    \
         machines:\n      macrostep_xor:\n        source: macrostep_xor.scxml\n        \
         platform:\n          class: ap\n          os: linux\n",
    )
    .expect("write the deployment");
    let machine = dir.path().join("macrostep_xor.scxml");
    let listing = listing(&[shown(&machine), "--deploy", shown(&deploy)]);
    let budgets = listing["documents"][0]["macrostep"]["cost"]["budgets"]
        .as_array()
        .expect("the budgets of a macrostep");
    assert_eq!(budgets.len(), 2, "{budgets:?}");
    assert_eq!(budgets[0]["from"], "default");
    assert_eq!(budgets[0]["within"], true);
    assert_eq!(budgets[1]["from"], "deployment");
    assert_eq!(budgets[1]["ticks"], 10);
    assert_eq!(budgets[1]["within"], false);
}

/// Turns red if the lines a person reads leave out a verdict against a budget
/// or the count of what is past one (`costs::listing`).
#[test]
fn the_lines_say_what_is_past_a_budget() {
    let ran = costs(false, &[shown(&fixture("pairs"))]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.record);
    let lines: Vec<&str> = ran.stdout.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some(format!("{} (sce:kind=\"algorithm\")", shown(&fixture("pairs"))).as_str())
    );
    let expected = format!(
        "  a call costs at most {PAIRS_TERM} ticks: {PAIRS_CALL}; past the default budget, \
         {DEFAULT_CALL_BUDGET}"
    );
    assert!(lines.contains(&expected.as_str()), "{lines:#?}");
    assert_eq!(
        lines.last().copied(),
        Some("1 document(s), 1 cost(s) past a budget")
    );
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
    let ran = costs(true, &[shown(&bad)]);
    assert_ne!(ran.status, Some(0));
    assert_eq!(ran.stdout, "");
    let record = ran.record.expect("a diagnostic record");
    assert_eq!(record["code"], "xml/parse", "{record}");
}

/// A machine that raises an event for each row its list holds at most: at the
/// 70000 it is written with, more than a queue counts, and at 100 not.
const FANNED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="fanned">
  <sce:budget ticks="rows=70000 * 100 + 1000"/>
  <datamodel>
    <data id="rows" sce:type="list&lt;uint32&gt;[rows=70000]"/>
    <data id="seen" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="a">
    <transition event="go">
      <foreach array="rows" item="row">
        <raise event="row.told"/>
      </foreach>
    </transition>
    <transition event="row.told" type="internal">
      <assign location="seen" expr="1"/>
    </transition>
  </state>
</scxml>
"#;

/// Turns red if a macrostep whose length the limits of the build alone leave
/// with no bound is listed as judged, or without why it is not and that a build
/// of lower limits is held to its budget (`unjudged` of `costs::Macrostep`).
#[test]
fn a_budget_no_build_of_these_limits_judges_is_listed_as_unjudged() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("fanned.scxml");
    std::fs::write(&path, FANNED).expect("write the machine");

    let written = listing(&[shown(&path)]);
    held_to_the_schema(&written);
    let machine = &written["documents"][0]["macrostep"];
    assert!(machine["cost"].is_null(), "{machine}");
    let unjudged = &machine["unjudged"];
    assert_eq!(unjudged["at_lower_limits"], true, "{unjudged}");
    assert_eq!(unjudged["why"], machine["unbounded"]);
    assert_eq!(unjudged["budgets"].as_array().map(Vec::len), Some(1));
    assert_eq!(unjudged["budgets"][0]["from"], "declared");
    assert_eq!(unjudged["budgets"][0]["ticks"], 7_001_000);
    assert!(unjudged["budgets"][0]["within"].is_null());

    let ran = costs(false, &[shown(&path)]);
    assert!(
        ran.stdout.lines().any(|line| line
            == "  not judged at this build against the declared budget, 7001000: its limits \
                let the internal queue hold more than a queue counts, and a build of lower \
                limits is held to the declared one"),
        "{}",
        ran.stdout
    );

    let lower = listing(&[shown(&path), "--limit", "rows=100"]);
    held_to_the_schema(&lower);
    let machine = &lower["documents"][0]["macrostep"];
    assert!(machine["unjudged"].is_null(), "{machine}");
    assert_eq!(machine["cost"]["budgets"][0]["within"], true);
}
