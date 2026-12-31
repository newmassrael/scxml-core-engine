// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What the judge reads is written by the generator, never by hand
//! (docs/adr/0169, D6 and D9): `sce-codegen formal discharge` runs an
//! obligation's discharger and writes its judgment, signed by the executor
//! that ran it, and `sce-codegen formal grandfather --write` writes the
//! grandfather list from the attested discharges, the failing obligations of
//! a kind introduced and none of any other.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::formal::attestation::{
    self, Executor, Executors, Judgment, KeyPair, Outcome, Run, VERSION,
};
use sce_build::formal::discharge::{Store, Tool};
use serde_json::Value;

const LAMP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       initial="off" version="1.0" datamodel="ecmascript" name="lamp">
  <state id="off"><transition event="on" target="lit"/></state>
  <state id="lit"><transition event="off" target="off"/></state>
</scxml>
"#;

const EXECUTOR: &str = "integrator-2";

/// The seed of the executor's signing key, as its file holds it.
const SEED: [u8; 32] = [29u8; 32];

/// What a run of `sce-codegen` left: its status, its stdout and every
/// diagnostic record on its stderr.
struct Ran {
    status: Option<i32>,
    stdout: String,
    records: Vec<Value>,
}

fn codegen(dir: &Path, env: &[(&str, &Path)], args: &[&str]) -> Ran {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .current_dir(dir)
        .envs(env.iter().copied())
        .arg("--error-format=json")
        .args(args)
        .output()
        .expect("sce-codegen runs");
    Ran {
        status: ran.status.code(),
        stdout: String::from_utf8_lossy(&ran.stdout).into_owned(),
        records: String::from_utf8_lossy(&ran.stderr)
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|value| value.get("code").is_some())
            .collect(),
    }
}

fn codes(ran: &Ran) -> Vec<&str> {
    ran.records
        .iter()
        .filter_map(|record| record["code"].as_str())
        .collect()
}

fn shown(path: &Path) -> &str {
    path.to_str().expect("a scratch path is UTF-8")
}

fn pair() -> KeyPair {
    KeyPair::from_seed(&SEED)
}

/// The digest of the tool the scratch's records are made by: not the
/// Apalache this build pins.
const ANOTHER_TOOL: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";

/// A tool other than the one this build pins.
fn made_by_another() -> Tool {
    Tool {
        name: "apalache".to_string(),
        version: "0.47.2".to_string(),
        sha256: ANOTHER_TOOL.to_string(),
    }
}

fn validator(schema: &str) -> jsonschema::JSONSchema {
    let schema: Value = serde_json::from_str(schema).expect("a schema is JSON");
    jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema)
        .expect("the schema compiles")
}

fn assert_valid(validator: &jsonschema::JSONSchema, value: &Value) {
    if let Err(errors) = validator.validate(value) {
        let shown: Vec<String> = errors.map(|e| e.to_string()).collect();
        panic!("{value} is not the schema's: {shown:?}");
    }
}

/// A scratch: the lamp, its obligation manifest, the executors file that
/// names the executor's key, the file of that key, and the store.
struct Scratch {
    dir: tempfile::TempDir,
    lamp: PathBuf,
    manifest: Value,
    executors: PathBuf,
    key: PathBuf,
    store: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a scratch directory");
        let lamp = dir.path().join("lamp.scxml");
        std::fs::write(&lamp, LAMP).expect("the lamp is written");
        let ran = codegen(dir.path(), &[], &["formal", "obligations", shown(&lamp)]);
        assert_eq!(ran.status, Some(0), "{:?}", ran.records);
        let manifest: Value =
            serde_json::from_str(ran.stdout.trim()).expect("the manifest is JSON");
        assert!(
            manifest["obligations"]
                .as_array()
                .is_some_and(|o| o.len() >= 2),
            "the lamp has two obligations at least"
        );
        let executors = dir.path().join("executors.json");
        let trust = Executors {
            v: VERSION,
            executors: vec![Executor {
                keyid: EXECUTOR.to_string(),
                public_key: attestation::public_key_hex(&pair()),
                revoked_since: None,
                reason: None,
            }],
            revoked_tools: Vec::new(),
        };
        std::fs::write(&executors, serde_json::to_string(&trust).expect("JSON")).expect("written");
        let key = dir.path().join("executor.key");
        let seed: String = SEED.iter().map(|byte| format!("{byte:02x}")).collect();
        std::fs::write(&key, format!("{seed}\n")).expect("written");
        let store = dir.path().join("cache");
        Self {
            dir,
            lamp,
            manifest,
            executors,
            key,
            store,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn count(&self) -> usize {
        self.manifest["obligations"].as_array().map_or(0, Vec::len)
    }

    /// The name and the key of obligation `at`.
    fn obligation(&self, at: usize) -> (String, String) {
        let obligation = &self.manifest["obligations"][at];
        (
            obligation["name"].as_str().expect("a name").to_string(),
            obligation["key"].as_str().expect("a key").to_string(),
        )
    }

    /// How many obligations are of the manifest's first candidate, which
    /// stand first in it: one in the initial states and one in each action
    /// of the model, so every form of run the discharger makes is among
    /// them. The tests that run the pinned Apalache discharge these. Every
    /// candidate in every action is some 250 runs of it, one after another,
    /// which is over an hour and says no more of how a judgment is written.
    fn of_the_first_candidate(&self) -> usize {
        let model = &self.manifest["documents"][0]["model"];
        let candidate = model["invariant"][0].as_str().expect("a candidate");
        let cases = 1 + model["actions"].as_array().map_or(0, Vec::len);
        for at in 0..self.count() {
            let (name, _) = self.obligation(at);
            assert_eq!(
                name.contains(&format!(":/scxml:{candidate}:")),
                at < cases,
                "{name} is obligation {at}, and {candidate} has {cases}"
            );
        }
        cases
    }

    /// `formal discharge` of the lamp's first `count` obligations, each by
    /// its name, its judgments signed and kept in the store.
    fn discharge(&self, env: &[(&str, &Path)], count: usize) -> Ran {
        let names: Vec<String> = (0..count).map(|at| self.obligation(at).0).collect();
        let mut args = vec![
            "formal",
            "discharge",
            shown(&self.lamp),
            "--executor",
            EXECUTOR,
            "--store",
            shown(&self.store),
            "--signing-key",
            shown(&self.key),
        ];
        for name in &names {
            args.extend(["--obligation", name.as_str()]);
        }
        codegen(self.dir.path(), env, &args)
    }

    /// An attested judgment of obligation `at`, kept in the store: that it
    /// holds, or that it is refuted.
    fn judged(&self, at: usize, outcome: Outcome) {
        self.judged_by(at, outcome, made_by_another());
    }

    /// [`Self::judged`], the judgment made by `tool`.
    fn judged_by(&self, at: usize, outcome: Outcome, tool: Tool) {
        let (name, key) = self.obligation(at);
        let detail = (outcome == Outcome::Refuted)
            .then(|| "a step of on ends in a state that violates it".to_string());
        let judgment = Judgment::of(Run {
            generator: sce_build::PROGRAM_SOURCE_DIGEST,
            obligation: &name,
            key: &key,
            discharger: "apalache",
            tool,
            outcome,
            detail,
            counts: BTreeMap::new(),
            bounds: None,
            output: b"Apalache printed this\n",
            executor: EXECUTOR,
            sequence: at as u64,
        })
        .expect("a verdict is a record");
        attestation::put(
            &Store::at(&self.store),
            &key,
            &attestation::attest(&judgment, &pair()),
        )
        .expect("the record is kept");
    }

    /// The lamp's manifest with no obligation, as the base of the commit
    /// that introduces the derivation of their kind.
    fn base_with_none(&self) -> PathBuf {
        let mut base = self.manifest.clone();
        base["obligations"] = serde_json::json!([]);
        let path = self.path("base-obligations.json");
        std::fs::write(&path, base.to_string()).expect("written");
        path
    }

    fn grandfather(&self, list: &Path, extra: &[&str]) -> Ran {
        let mut args = vec![
            "formal",
            "grandfather",
            shown(&self.lamp),
            "--list",
            shown(list),
            "--store",
            shown(&self.store),
            "--executors",
            shown(&self.executors),
        ];
        args.extend_from_slice(extra);
        codegen(self.dir.path(), &[], &args)
    }

    /// `formal recompute` of the lamp's records, the judgment drawn from
    /// `seed`.
    fn recompute(&self, seed: &str, extra: &[&str]) -> Ran {
        let home = self.path("no-tools");
        std::fs::create_dir_all(&home).expect("a home");
        let mut args = vec![
            "formal",
            "recompute",
            shown(&self.lamp),
            "--seed",
            seed,
            "--store",
            shown(&self.store),
            "--executors",
            shown(&self.executors),
        ];
        args.extend_from_slice(extra);
        codegen(self.dir.path(), &[("HOME", &home)], &args)
    }

    fn judge(&self, list: &Path) -> Ran {
        codegen(
            self.dir.path(),
            &[],
            &[
                "formal",
                "judge",
                shown(&self.lamp),
                "--store",
                shown(&self.store),
                "--executors",
                shown(&self.executors),
                "--list",
                shown(list),
            ],
        )
    }
}

/// Turns red if the list written grandfathers an obligation that passes or
/// omits one of the kind introduced that fails, if it is written in another
/// form than its schema's or differently twice from the same discharges, or
/// if the judge does not accept the candidate the list was written for.
#[test]
fn the_list_is_written_from_the_attested_discharges_of_a_kind_introduced() {
    let scratch = Scratch::new();
    scratch.judged(0, Outcome::Refuted);
    for at in 1..scratch.count() {
        scratch.judged(at, Outcome::Holds);
    }
    let base = scratch.base_with_none();
    let list = scratch.path("grandfathered.json");
    let ran = scratch.grandfather(&list, &["--write", "--base-obligations", shown(&base)]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    let text = std::fs::read_to_string(&list).expect("the list is written");
    let written: Value = serde_json::from_str(&text).expect("the list is JSON");
    assert_valid(
        &validator(include_str!(
            "../../schemas/sce-formal-grandfathered.v1.schema.json"
        )),
        &written,
    );
    let (refuted, _) = scratch.obligation(0);
    assert_eq!(
        written["grandfathered"],
        serde_json::json!([{
            "name": refuted,
            "kind": "inductive",
            "verdict": "refuted: a step of on ends in a state that violates it",
        }])
    );
    let ran = scratch.grandfather(&list, &["--write", "--base-obligations", shown(&base)]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    assert_eq!(
        std::fs::read_to_string(&list).expect("the list is written again"),
        text,
        "the same discharges write the same list"
    );
    let ran = scratch.grandfather(&list, &[]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    let ran = scratch.judge(&list);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
}

/// Turns red if a kind is introduced over an obligation no discharge
/// judged, or a list is written where one is refused.
#[test]
fn a_kind_introduced_with_an_obligation_not_judged_writes_no_list() {
    let scratch = Scratch::new();
    scratch.judged(0, Outcome::Refuted);
    let base = scratch.base_with_none();
    let list = scratch.path("grandfathered.json");
    let ran = scratch.grandfather(&list, &["--write", "--base-obligations", shown(&base)]);
    assert_eq!(ran.status, Some(1), "{:?}", ran.records);
    assert_eq!(codes(&ran), ["formal/obligation-undischarged"]);
    let (unjudged, _) = scratch.obligation(1);
    let message = ran.records[0]["message"].as_str().expect("a message");
    assert!(
        message.contains(&format!("{unjudged}: no record under its key")),
        "{message}"
    );
    assert!(!list.exists(), "a refused list is not written");
}

/// Turns red if, with no kind introduced, the list written gains an entry,
/// keeps one whose obligation passes now, or rewrites the verdict an entry
/// was grandfathered with; or if the check reads no passing discharge from
/// the store it is given.
#[test]
fn with_no_kind_introduced_the_list_written_only_shrinks() {
    let scratch = Scratch::new();
    let (first, _) = scratch.obligation(0);
    let (second, _) = scratch.obligation(1);
    scratch.judged(0, Outcome::Refuted);
    scratch.judged(1, Outcome::Holds);
    let entry = |name: &str| {
        serde_json::json!({
            "name": name,
            "kind": "inductive",
            "verdict": "refuted: when it was grandfathered",
        })
    };
    let mut names = [first.clone(), second.clone()];
    names.sort();
    let entries: Vec<Value> = names.iter().map(|name| entry(name.as_str())).collect();
    let list = scratch.path("grandfathered.json");
    std::fs::write(
        &list,
        serde_json::json!({"v": 1, "grandfathered": entries}).to_string(),
    )
    .expect("written");
    let ran = scratch.grandfather(&list, &[]);
    assert_eq!(ran.status, Some(1), "{:?}", ran.records);
    assert_eq!(codes(&ran), ["formal/grandfather-stale"]);
    let message = ran.records[0]["message"].as_str().expect("a message");
    assert!(
        message.contains(&format!("{second}: grandfathered, and it passes now")),
        "{message}"
    );
    let ran = scratch.grandfather(&list, &["--write"]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(&list).expect("written")).expect("JSON");
    assert_eq!(written["grandfathered"], serde_json::json!([entry(&first)]));
}

/// Turns red if a name that is no obligation of the documents is run rather
/// than refused before any tool is looked for.
#[test]
fn a_discharge_of_no_obligation_derived_is_refused() {
    let scratch = Scratch::new();
    let home = scratch.path("no-tools");
    std::fs::create_dir_all(&home).expect("a home");
    let ran = codegen(
        scratch.dir.path(),
        &[("HOME", &home)],
        &[
            "formal",
            "discharge",
            shown(&scratch.lamp),
            "--executor",
            EXECUTOR,
            "--obligation",
            "inductive:lamp.scxml:/scxml:NoSuchCandidate:initial",
        ],
    );
    assert_eq!(ran.status, Some(1), "{:?}", ran.records);
    assert_eq!(codes(&ran), ["formal/declaration"]);
    let message = ran.records[0]["message"].as_str().expect("a message");
    assert!(message.contains("NoSuchCandidate"), "{message}");
}

/// Turns red if the manifest no longer lists the obligations of one candidate
/// together, its initial states first, or if `formal discharge` refuses one of
/// their names: with no tool to run, a discharge of names it knows ends in
/// "could not run".
#[test]
fn the_first_candidates_obligations_are_one_in_each_case_and_are_run_by_name() {
    let scratch = Scratch::new();
    let of_one = scratch.of_the_first_candidate();
    assert!(of_one > 1 && of_one < scratch.count(), "{of_one}");
    assert!(scratch.obligation(0).0.ends_with(":initial"));
    let home = scratch.path("no-tools");
    std::fs::create_dir_all(&home).expect("a home");
    let ran = scratch.discharge(&[("HOME", &home)], of_one);
    assert_eq!(ran.status, Some(15), "{:?}", ran.records);
    assert_eq!(codes(&ran), ["formal/tool-unavailable"]);
}

/// Turns red if a signing key file that holds no seed is read as one, or a
/// discharge whose tool is not there is read as anything but "could not
/// run".
#[test]
fn a_discharge_with_no_key_or_no_tool_writes_nothing() {
    let scratch = Scratch::new();
    let home = scratch.path("no-tools");
    std::fs::create_dir_all(&home).expect("a home");
    let bad_key = scratch.path("bad.key");
    std::fs::write(&bad_key, "not a seed\n").expect("written");
    let ran = codegen(
        scratch.dir.path(),
        &[("HOME", &home)],
        &[
            "formal",
            "discharge",
            shown(&scratch.lamp),
            "--executor",
            EXECUTOR,
            "--store",
            shown(&scratch.store),
            "--signing-key",
            shown(&bad_key),
        ],
    );
    assert_eq!(ran.status, Some(1), "{:?}", ran.records);
    assert_eq!(codes(&ran), ["formal/declaration"]);
    let ran = codegen(
        scratch.dir.path(),
        &[("HOME", &home)],
        &[
            "formal",
            "discharge",
            shown(&scratch.lamp),
            "--executor",
            EXECUTOR,
            "--store",
            shown(&scratch.store),
            "--signing-key",
            shown(&scratch.key),
        ],
    );
    assert_eq!(ran.status, Some(15), "{:?}", ran.records);
    assert_eq!(codes(&ran), ["formal/tool-unavailable"]);
    assert!(!scratch.store.exists(), "no record is kept");
}

/// The obligations of the lamp's first candidate discharged by the pinned
/// Apalache: every judgment written is the schema's and is kept signed under
/// its obligation's key, the judge reads each beside the records of the other
/// candidates, and the list written from them makes the judge accept the
/// candidate list. Turns red if `formal discharge` writes a judgment the
/// schema refuses, keeps a record the judge does not admit, or names another
/// obligation than the one it ran.
#[test]
#[ignore = "needs the pinned Java and Apalache: sce-codegen formal install"]
fn the_lamps_obligations_are_discharged_and_judged_by_their_records() {
    let scratch = Scratch::new();
    let of_one = scratch.of_the_first_candidate();
    let ran = scratch.discharge(&[], of_one);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    let schema = validator(include_str!(
        "../../schemas/sce-discharge-judgment.v1.schema.json"
    ));
    let judgments: Vec<Value> = ran
        .stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a judgment is JSON"))
        .collect();
    assert_eq!(judgments.len(), of_one, "{}", ran.stdout);
    for (at, judgment) in judgments.iter().enumerate() {
        assert_valid(&schema, judgment);
        let (name, key) = scratch.obligation(at);
        assert_eq!(judgment["obligation"], name.as_str());
        assert_eq!(judgment["key"], key.as_str());
        assert_eq!(judgment["sequence"], at as u64);
        assert_eq!(judgment["executor"], EXECUTOR);
    }
    for at in of_one..scratch.count() {
        scratch.judged(at, Outcome::Holds);
    }
    let base = scratch.base_with_none();
    let list = scratch.path("grandfathered.json");
    let ran = scratch.grandfather(&list, &["--write", "--base-obligations", shown(&base)]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    let ran = scratch.judge(&list);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
}

/// Turns red if a sample of no record runs a discharger or looks for a tool,
/// or if a record outside the sample is reported.
#[test]
fn a_recomputation_that_draws_no_record_runs_nothing() {
    let scratch = Scratch::new();
    scratch.judged(0, Outcome::Holds);
    scratch.judged(1, Outcome::Refuted);
    let drawn =
        (0..2).any(|at| attestation::sampled(b"judgment-3", &scratch.obligation(at).1, u32::MAX));
    assert!(!drawn, "the seed draws neither record at one in u32::MAX");
    let ran = scratch.recompute(
        "judgment-3",
        &["--rate", "4294967295", "--judged-tool", ANOTHER_TOOL],
    );
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    assert!(ran.records.is_empty(), "{:?}", ran.records);
    assert_eq!(ran.stdout, "", "no record is recomputed");
}

/// Turns red if a record of a tool no judgment judged before is left out of
/// the sample, if the records come back in another order than the
/// manifest's or differently for one seed twice, if a record this build's
/// tool did not make is read as recomputed, or if a recomputation with no
/// verdict ends in anything but "could not run".
#[test]
fn every_record_of_a_tool_not_judged_is_recomputed_in_the_manifest_order() {
    let scratch = Scratch::new();
    scratch.judged(0, Outcome::Holds);
    scratch.judged(1, Outcome::Refuted);
    let ran = scratch.recompute("judgment-4", &["--rate", "4294967295"]);
    assert_eq!(ran.status, Some(15), "{:?}", ran.records);
    assert_eq!(codes(&ran), ["formal/tool-unavailable"]);
    let lines: Vec<Value> = ran
        .stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a recomputation is JSON"))
        .collect();
    assert_eq!(lines.len(), 2, "{}", ran.stdout);
    for (at, (line, recorded)) in lines.iter().zip(["holds", "refuted"]).enumerate() {
        let (name, key) = scratch.obligation(at);
        assert_eq!(line["obligation"], name.as_str());
        assert_eq!(line["key"], key.as_str());
        assert_eq!(line["executor"], EXECUTOR);
        assert_eq!(line["sequence"], at as u64);
        assert_eq!(line["recorded"], recorded);
        assert_eq!(line["recomputed"], Value::Null);
        assert_eq!(line["agrees"], false);
        let why = line["why"].as_str().expect("why no verdict");
        assert!(why.contains(ANOTHER_TOOL), "{why}");
    }
    let again = scratch.recompute("judgment-4", &["--rate", "4294967295"]);
    assert_eq!(again.stdout, ran.stdout, "one seed recomputes alike");
}

/// The obligations of the lamp's first candidate discharged by the pinned
/// Apalache, one record then replaced by a signed judgment of the other
/// verdict: a recomputation of every record agrees with each the discharger
/// wrote and voids the one replaced, by name. Turns red if a disagreement is
/// not voided, or an agreement is.
#[test]
#[ignore = "needs the pinned Java and Apalache: sce-codegen formal install"]
fn a_recomputation_voids_the_record_whose_verdict_it_does_not_reach() {
    let scratch = Scratch::new();
    let of_one = scratch.of_the_first_candidate();
    let ran = scratch.discharge(&[], of_one);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    let judgments: Vec<Judgment> = ran
        .stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a judgment"))
        .collect();
    assert_eq!(judgments.len(), of_one, "{}", ran.stdout);
    let flipped = match judgments[0].verdict {
        attestation::Verdict::Holds => Outcome::Refuted,
        attestation::Verdict::Refuted => Outcome::Holds,
    };
    let tool = judgments[0].tool.clone();
    let pinned = tool.sha256.clone();
    scratch.judged_by(0, flipped, tool);
    let ran = codegen(
        scratch.dir.path(),
        &[],
        &[
            "formal",
            "recompute",
            shown(&scratch.lamp),
            "--seed",
            "judgment-5",
            "--rate",
            "1",
            "--judged-tool",
            &pinned,
            "--store",
            shown(&scratch.store),
            "--executors",
            shown(&scratch.executors),
        ],
    );
    assert_eq!(ran.status, Some(1), "{:?}", ran.records);
    assert_eq!(codes(&ran), ["formal/discharge-unattested"]);
    let (voided, _) = scratch.obligation(0);
    let message = ran.records[0]["message"].as_str().expect("a message");
    assert!(message.contains(&voided), "{message}");
    let lines: Vec<Value> = ran
        .stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a recomputation is JSON"))
        .collect();
    assert_eq!(lines.len(), of_one, "{}", ran.stdout);
    for (at, line) in lines.iter().enumerate() {
        assert_eq!(line["agrees"], at != 0, "{line}");
    }
}
