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

    /// An attested judgment of obligation `at`, kept in the store: that it
    /// holds, or that it is refuted.
    fn judged(&self, at: usize, outcome: Outcome) {
        let (name, key) = self.obligation(at);
        let detail = (outcome == Outcome::Refuted)
            .then(|| "a step of on ends in a state that violates it".to_string());
        let judgment = Judgment::of(Run {
            obligation: &name,
            key: &key,
            discharger: "apalache",
            tool: Tool {
                name: "apalache".to_string(),
                version: "0.47.2".to_string(),
                sha256: "d".repeat(64),
            },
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

/// The lamp's obligations discharged by the pinned Apalache: every judgment
/// written is the schema's and is kept signed under its obligation's key,
/// the judge reads each, and the list written from them makes the judge
/// accept the candidate. Turns red if `formal discharge` writes a judgment
/// the schema refuses, keeps a record the judge does not admit, or names
/// another obligation than the one it ran.
#[test]
#[ignore = "needs the pinned Java and Apalache: sce-codegen formal install"]
fn the_lamps_obligations_are_discharged_and_judged_by_their_records() {
    let scratch = Scratch::new();
    let ran = codegen(
        scratch.dir.path(),
        &[],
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
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    let schema = validator(include_str!(
        "../../schemas/sce-discharge-judgment.v1.schema.json"
    ));
    let judgments: Vec<Value> = ran
        .stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a judgment is JSON"))
        .collect();
    assert_eq!(judgments.len(), scratch.count(), "{}", ran.stdout);
    for (at, judgment) in judgments.iter().enumerate() {
        assert_valid(&schema, judgment);
        let (name, key) = scratch.obligation(at);
        assert_eq!(judgment["obligation"], name.as_str());
        assert_eq!(judgment["key"], key.as_str());
        assert_eq!(judgment["sequence"], at as u64);
        assert_eq!(judgment["executor"], EXECUTOR);
    }
    let base = scratch.base_with_none();
    let list = scratch.path("grandfathered.json");
    let ran = scratch.grandfather(&list, &["--write", "--base-obligations", shown(&base)]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    let ran = scratch.judge(&list);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
}
