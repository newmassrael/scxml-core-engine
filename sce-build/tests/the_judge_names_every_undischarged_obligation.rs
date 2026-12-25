// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! `sce-codegen formal judge` decides a candidate by its obligations
//! (docs/adr/0169, D7): an obligation with no passing discharge an executor
//! of the integrator attests is `formal/obligation-undischarged`, named; an
//! obligation the base's generator derives and the candidate's does not is
//! `formal/derivation-narrowed`, unless the commits that change the deriver
//! change nothing else and give their reason; a grandfathered obligation is
//! reported and does not block; and every refusal is a diagnostic of its own.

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

const EXECUTOR: &str = "integrator-1";

/// What a run of `sce-codegen` left: its status, its stdout and every
/// diagnostic record on its stderr.
struct Ran {
    status: Option<i32>,
    stdout: String,
    records: Vec<Value>,
}

fn codegen(dir: &Path, args: &[&str]) -> Ran {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .current_dir(dir)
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

fn shown(path: &Path) -> &str {
    path.to_str().expect("a scratch path is UTF-8")
}

/// A judgment's scratch: the lamp, its obligation manifest, the store and
/// the executors file that names the key the records are signed with.
struct Scratch {
    dir: tempfile::TempDir,
    lamp: PathBuf,
    manifest: Value,
    store: PathBuf,
    executors: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a scratch directory");
        let lamp = dir.path().join("lamp.scxml");
        std::fs::write(&lamp, LAMP).expect("the lamp is written");
        let ran = codegen(dir.path(), &["formal", "obligations", shown(&lamp)]);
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
        let store = dir.path().join("cache");
        Self {
            dir,
            lamp,
            manifest,
            store,
            executors,
        }
    }

    /// The name and the key of obligation `at`.
    fn obligation(&self, at: usize) -> (String, String) {
        let obligation = &self.manifest["obligations"][at];
        (
            obligation["name"].as_str().expect("a name").to_string(),
            obligation["key"].as_str().expect("a key").to_string(),
        )
    }

    fn count(&self) -> usize {
        self.manifest["obligations"].as_array().map_or(0, Vec::len)
    }

    /// An attested judgment that obligation `at` holds, kept in the store.
    fn discharge(&self, at: usize) {
        let (name, key) = self.obligation(at);
        let judgment = Judgment::of(Run {
            generator: sce_build::GENERATOR_SOURCE_DIGEST,
            obligation: &name,
            key: &key,
            discharger: "apalache",
            tool: Tool {
                name: "apalache".to_string(),
                version: "0.47.2".to_string(),
                sha256: "d".repeat(64),
            },
            outcome: Outcome::Holds,
            detail: None,
            counts: BTreeMap::from([("states".to_string(), 2)]),
            bounds: None,
            output: b"The outcome is: NoError\n",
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

    fn write(&self, name: &str, value: &Value) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, value.to_string()).expect("written");
        path
    }

    fn judge(&self, extra: &[&str]) -> Ran {
        self.judge_in(self.dir.path(), extra)
    }

    fn judge_in(&self, dir: &Path, extra: &[&str]) -> Ran {
        let mut args = vec![
            "formal",
            "judge",
            shown(&self.lamp),
            "--store",
            shown(&self.store),
            "--executors",
            shown(&self.executors),
        ];
        args.extend_from_slice(extra);
        codegen(dir, &args)
    }

    /// The manifest with one obligation more, as a base whose generator
    /// derived it would have written.
    fn base_with_one_more(&self) -> (PathBuf, String) {
        let gone = "inductive:lamp.scxml:/scxml:Gone:initial".to_string();
        let mut base = self.manifest.clone();
        base["obligations"]
            .as_array_mut()
            .expect("obligations")
            .push(serde_json::json!({"name": gone, "kind": "inductive", "key": "e".repeat(64)}));
        (self.write("base-obligations.json", &base), gone)
    }
}

fn pair() -> KeyPair {
    KeyPair::from_seed(&[13u8; 32])
}

fn codes(ran: &Ran) -> Vec<&str> {
    ran.records
        .iter()
        .filter_map(|record| record["code"].as_str())
        .collect()
}

/// Turns red if a candidate one of whose obligations has no attested
/// discharge lands, or the refusal does not name it.
#[test]
fn a_candidate_with_one_undischarged_obligation_is_refused_naming_it() {
    let scratch = Scratch::new();
    for at in 1..scratch.count() {
        scratch.discharge(at);
    }
    let (first, _) = scratch.obligation(0);
    let ran = scratch.judge(&[]);
    assert_eq!(ran.status, Some(1), "{:?}", ran.records);
    assert_eq!(codes(&ran), vec!["formal/obligation-undischarged"]);
    let message = ran.records[0]["message"].as_str().expect("a message");
    assert!(
        message.contains(&format!("{first}: no record under its key")),
        "{message}"
    );

    scratch.discharge(0);
    let ran = scratch.judge(&[]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    assert!(ran.stdout.contains("0 undischarged"), "{}", ran.stdout);
}

/// Turns red if a grandfathered obligation with no discharge blocks the
/// judgment, or one that passes now stays on the list.
#[test]
fn a_grandfathered_obligation_is_reported_and_does_not_block() {
    let scratch = Scratch::new();
    for at in 1..scratch.count() {
        scratch.discharge(at);
    }
    let (first, _) = scratch.obligation(0);
    let list = scratch.write(
        "grandfathered.json",
        &serde_json::json!({"v": 1, "grandfathered": [
            {"name": first, "kind": "inductive", "verdict": "refuted where its kind was introduced"}
        ]}),
    );
    let ran = scratch.judge(&["--list", shown(&list)]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    assert!(
        ran.stdout.contains(&format!("GRANDFATHERED {first}")),
        "{}",
        ran.stdout
    );

    scratch.discharge(0);
    let ran = scratch.judge(&["--list", shown(&list)]);
    assert_eq!(ran.status, Some(1), "{:?}", ran.records);
    assert_eq!(codes(&ran), vec!["formal/grandfather-stale"]);
}

/// Turns red if a candidate whose generator drops an obligation the base's
/// derives lands, or the refusal hides the other refusals of the judgment.
#[test]
fn a_candidate_whose_generator_drops_an_obligation_is_refused() {
    let scratch = Scratch::new();
    for at in 1..scratch.count() {
        scratch.discharge(at);
    }
    let (base, gone) = scratch.base_with_one_more();
    let ran = scratch.judge(&["--base-obligations", shown(&base)]);
    assert_eq!(ran.status, Some(1), "{:?}", ran.records);
    assert_eq!(
        codes(&ran),
        vec![
            "formal/derivation-narrowed",
            "formal/obligation-undischarged"
        ],
        "every refusal is a diagnostic of its own"
    );
    let message = ran.records[0]["message"].as_str().expect("a message");
    assert!(message.contains(&gone), "{message}");
}

/// Run git in `dir`, as a person would, away from any repository the
/// environment names.
fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args([
            "-c",
            "user.name=judge",
            "-c",
            "user.email=judge@example.invalid",
        ])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        done.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&done.stderr)
    );
}

/// Turns red if a narrowing whose commit changes the deriver alone and gives
/// its reason is refused, or one whose commit changes another file beside
/// the deriver is admitted.
#[test]
fn a_narrowing_is_admitted_only_from_a_commit_of_the_deriver_alone_with_its_reason() {
    let scratch = Scratch::new();
    for at in 0..scratch.count() {
        scratch.discharge(at);
    }
    let (base, gone) = scratch.base_with_one_more();
    let repository = scratch.dir.path().join("repository");
    let deriver = repository.join("deriver");
    std::fs::create_dir_all(&deriver).expect("a directory");
    git(&repository, &["init", "-q"]);
    std::fs::write(deriver.join("rules.toml"), "a\n").expect("written");
    git(&repository, &["add", "-A"]);
    git(&repository, &["commit", "-q", "-m", "chore: Base"]);

    std::fs::write(deriver.join("rules.toml"), "b\n").expect("written");
    git(&repository, &["add", "-A"]);
    git(
        &repository,
        &[
            "commit",
            "-q",
            "-m",
            "fix: Derive less\n\n- Spec: the rule derived it twice",
        ],
    );
    let range = [
        "--base-obligations",
        shown(&base),
        "--range",
        "HEAD~1..HEAD",
        "--deriver",
        "deriver",
    ];
    let ran = scratch.judge_in(&repository, &range);
    assert_eq!(ran.status, Some(0), "{:?}", ran.records);
    assert!(
        ran.stdout.contains(&format!("NARROWED {gone}")),
        "{}",
        ran.stdout
    );

    std::fs::write(deriver.join("rules.toml"), "c\n").expect("written");
    std::fs::write(repository.join("other.txt"), "x\n").expect("written");
    git(&repository, &["add", "-A"]);
    git(
        &repository,
        &[
            "commit",
            "-q",
            "-m",
            "fix: Derive less again\n\n- Spec: and once more",
        ],
    );
    let ran = scratch.judge_in(&repository, &range);
    assert_eq!(ran.status, Some(1), "{:?}", ran.records);
    assert_eq!(codes(&ran), vec!["formal/derivation-narrowed"]);
}
