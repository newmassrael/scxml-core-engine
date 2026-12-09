// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! `sce-codegen formal grandfather` holds a grandfather list (docs/adr/0169,
//! D9) to its base and to the obligations the generator derives: the list
//! only shrinks. An entry the base's list does not have is
//! `formal/grandfather-grew` (exit 1), but in the commit that introduces the
//! derivation of its kind; an entry whose obligation is derived no more is
//! `formal/grandfather-stale` (exit 1); a list not as the generator writes it
//! is `formal/declaration`.

use std::path::{Path, PathBuf};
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

/// The lamp, and the obligation manifest the generator writes of it, in
/// `dir`: the lamp's path, the manifest and the first obligation's name.
fn lamp(dir: &Path) -> (PathBuf, Value, String) {
    let lamp = dir.join("lamp.scxml");
    std::fs::write(&lamp, LAMP).expect("the lamp is written");
    let ran = codegen(&["formal", "obligations", shown(&lamp)]);
    assert_eq!(ran.status, Some(0), "{:?}", ran.record);
    let manifest: Value = serde_json::from_str(ran.stdout.trim()).expect("the manifest is JSON");
    let first = manifest["obligations"][0]["name"]
        .as_str()
        .expect("the lamp has an obligation")
        .to_string();
    (lamp, manifest, first)
}

/// A list of `names`, each of the inductive kind, written at `path`.
fn list(path: &Path, names: &[&str]) -> PathBuf {
    let entries: Vec<Value> = names
        .iter()
        .map(|name| {
            serde_json::json!({
                "name": name,
                "kind": "inductive",
                "verdict": "refuted by apalache: a step ends outside the invariant"
            })
        })
        .collect();
    let text = serde_json::json!({"v": 1, "grandfathered": entries}).to_string();
    std::fs::write(path, text).expect("the list is written");
    path.to_path_buf()
}

fn judged(lamp: &Path, candidate: &Path, base: Option<(&Path, &Path)>) -> Ran {
    let mut args = vec![
        "formal",
        "grandfather",
        shown(lamp),
        "--list",
        shown(candidate),
    ];
    if let Some((base_list, base_obligations)) = base {
        args.extend([
            "--base",
            shown(base_list),
            "--base-obligations",
            shown(base_obligations),
        ]);
    }
    codegen(&args)
}

/// Turns red if a list that holds no more than its base's is refused, or
/// one with an entry added is accepted (the arm of `grandfather::grew`).
#[test]
fn a_list_with_an_entry_added_is_refused() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let (lamp, manifest, first) = lamp(dir.path());
    let obligations = dir.path().join("base-obligations.json");
    std::fs::write(&obligations, manifest.to_string()).expect("written");
    let empty = list(&dir.path().join("base.json"), &[]);
    let kept = list(&dir.path().join("kept.json"), &[&first]);

    let ran = judged(&lamp, &empty, Some((&empty, &obligations)));
    assert_eq!(ran.status, Some(0), "{:?}", ran.record);
    assert!(
        ran.stdout.contains("the list did not grow"),
        "{}",
        ran.stdout
    );

    let ran = judged(&lamp, &kept, Some((&kept, &obligations)));
    assert_eq!(
        ran.status,
        Some(0),
        "a list its base holds: {:?}",
        ran.record
    );

    let ran = judged(&lamp, &kept, Some((&empty, &obligations)));
    assert_eq!(ran.status, Some(1), "{:?}", ran.record);
    let record = ran.record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/grandfather-grew");
    assert_eq!(record["spec"], "ADR 0169 D9");
    let message = record["message"].as_str().expect("a message");
    assert!(
        message.contains(&format!("{first}: grandfathered here and not at the base")),
        "{message}"
    );
}

/// Turns red if the commit that introduces the derivation of a kind may not
/// grandfather obligations of it (the `introduced` exception of D9).
#[test]
fn the_commit_that_introduces_a_kind_may_grandfather_it() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let (lamp, mut manifest, first) = lamp(dir.path());
    manifest["obligations"] = serde_json::json!([]);
    let obligations = dir.path().join("base-obligations.json");
    std::fs::write(&obligations, manifest.to_string()).expect("written");
    let empty = list(&dir.path().join("base.json"), &[]);
    let introduced = list(&dir.path().join("introduced.json"), &[&first]);
    let ran = judged(&lamp, &introduced, Some((&empty, &obligations)));
    assert_eq!(ran.status, Some(0), "{:?}", ran.record);
}

/// Turns red if an entry whose obligation the generator derives no more
/// stays on the list (the arm of `grandfather::stale`).
#[test]
fn an_entry_derived_no_more_is_stale() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let (lamp, _, _) = lamp(dir.path());
    let gone = "inductive:gone.scxml:/scxml:Safe:On";
    let stale = list(&dir.path().join("stale.json"), &[gone]);
    let ran = judged(&lamp, &stale, None);
    assert_eq!(ran.status, Some(1), "{:?}", ran.record);
    let record = ran.record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/grandfather-stale");
    let message = record["message"].as_str().expect("a message");
    assert!(
        message.contains(&format!(
            "{gone}: grandfathered, and the generator derives it no more"
        )),
        "{message}"
    );
}

/// Turns red if a list whose entries are out of the order of their names is
/// read rather than refused as a declaration.
#[test]
fn a_list_out_of_order_is_a_declaration_refused() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let (lamp, _, _) = lamp(dir.path());
    let unordered = list(
        &dir.path().join("unordered.json"),
        &["inductive:b:/scxml:Safe:On", "inductive:a:/scxml:Safe:On"],
    );
    let ran = judged(&lamp, &unordered, None);
    assert_eq!(ran.status, Some(1), "{:?}", ran.record);
    let record = ran.record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration");
}
