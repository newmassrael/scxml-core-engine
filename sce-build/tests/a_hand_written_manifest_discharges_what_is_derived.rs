// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! `sce-codegen formal discharges` holds the hand-written manifests to the
//! obligations the generator derives of a set of documents, in both
//! directions (docs/adr/0169, D5): an entry names, in `discharges`, only
//! obligations of a kind a person's proof or model discharges, and only where
//! it concludes; anything else is `formal/discharge-mismatch` (exit 1). A
//! `discharges` that is no list of names is `formal/declaration`.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

const LAMP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       initial="off" version="1.0" datamodel="ecmascript" name="lamp">
  <state id="off"><transition event="on" target="lit"/></state>
  <state id="lit"><transition event="off" target="off"/></state>
</scxml>
"#;

/// What a run of `sce-codegen` left: its status, its stdout and the one
/// diagnostic record on its stderr, where there is one.
struct Ran {
    status: Option<i32>,
    stdout: String,
    record: Option<Value>,
}

fn codegen(args: &[&str]) -> Ran {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--error-format=json")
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

fn shown(path: &Path) -> &str {
    path.to_str().expect("a scratch path is UTF-8")
}

/// The lamp and a models manifest whose holding run discharges `names`, in
/// `dir`; the paths of both.
fn written(dir: &Path, names: Option<Value>) -> (std::path::PathBuf, std::path::PathBuf) {
    let lamp = dir.join("lamp.scxml");
    std::fs::write(&lamp, LAMP).expect("the lamp is written");
    let models = dir.join("models.json");
    let mut run = serde_json::json!({"config": "Lamp.cfg", "expect": "holds", "states": 2});
    if let Some(names) = names {
        run["discharges"] = names;
    }
    let manifest = serde_json::json!({"v": 1, "models": [{"module": "Lamp", "runs": [run]}]});
    std::fs::write(&models, manifest.to_string()).expect("the manifest is written");
    (lamp, models)
}

/// The first obligation `formal obligations` derives of `lamp`.
fn first_obligation(lamp: &Path) -> String {
    let ran = codegen(&["formal", "obligations", shown(lamp)]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.record);
    let manifest: Value = serde_json::from_str(ran.stdout.trim()).expect("the manifest is JSON");
    manifest["obligations"][0]["name"]
        .as_str()
        .expect("the lamp has an obligation")
        .to_string()
}

fn judged(lamp: &Path, models: &Path) -> Ran {
    codegen(&[
        "formal",
        "discharges",
        shown(lamp),
        "--models",
        shown(models),
    ])
}

/// Turns red if a manifest that discharges none of a statechart's inductive
/// obligations, which the generator's own dischargers take, is refused: no
/// hand-written entry is owed for them.
#[test]
fn a_manifest_that_names_no_discharge_agrees_with_a_statechart() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let (lamp, models) = written(dir.path(), None);
    let ran = judged(&lamp, &models);
    assert_eq!(ran.status, Some(0), "{:?}", ran.record);
    assert!(
        ran.stdout
            .contains("the manifests discharge exactly the derived obligations"),
        "{}",
        ran.stdout
    );
}

/// Turns red if an entry may claim an obligation the generator's dischargers
/// take, or one the generator does not derive (the arms of
/// `discharges::mismatches` that refuse an entry's name).
#[test]
fn an_entry_that_claims_what_no_person_discharges_is_refused() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let (lamp, _) = written(dir.path(), None);
    let inductive = first_obligation(&lamp);
    for (names, why) in [
        (
            serde_json::json!([inductive]),
            "which the generator's dischargers take (apalache, tlc), not an entry a person writes",
        ),
        (
            serde_json::json!(["property:lamp.scxml:/scxml:Gone:Gone"]),
            "which the generator does not derive",
        ),
    ] {
        let (lamp, models) = written(dir.path(), Some(names.clone()));
        let ran = judged(&lamp, &models);
        assert_eq!(ran.status, Some(1), "{names}: {:?}", ran.record);
        let record = ran.record.expect("a diagnostic record");
        assert_eq!(record["code"], "formal/discharge-mismatch");
        assert_eq!(record["spec"], "ADR 0169 D5");
        let message = record["message"].as_str().expect("a message");
        assert!(message.contains(why), "{names}: {message}");
        assert!(
            message.contains("Lamp.cfg of Lamp discharges"),
            "the refusal names the entry: {message}"
        );
    }
}

/// Turns red if a `discharges` that is no list of names is read rather
/// than refused as a declaration.
#[test]
fn a_discharges_that_is_no_list_of_names_is_a_declaration_refused() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let (lamp, models) = written(dir.path(), Some(serde_json::json!([])));
    let ran = judged(&lamp, &models);
    assert_eq!(ran.status, Some(1), "{:?}", ran.record);
    let record = ran.record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|m| m.contains("Lamp.cfg of Lamp: discharges is a list")),
        "{record}"
    );
}
