// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The integrator's namespace of the discharge cache (docs/adr/0169, D6): a
//! judgment is found by the key of what it read, and moves with it; a record
//! of a revoked tool or of a revoked executor is void; a record no executor
//! of the integrator signed is `formal/discharge-unattested`; a timeout is
//! never a record; and a bounded discharge names its bounds (D15).

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::formal::attestation::{
    self, Executor, Executors, Found, Judgment, KeyPair, Outcome, Run, VERSION,
};
use sce_build::formal::discharge::{Store, Tool};
use sce_build::formal::FormalError;
use serde_json::Value;

const LAMP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       initial="off" version="1.0" datamodel="ecmascript" name="lamp">
  <state id="off"><transition event="on" target="lit"/></state>
  <state id="lit"><transition event="off" target="off"/></state>
</scxml>
"#;

const EXECUTOR: &str = "integrator-1";

fn pair() -> KeyPair {
    KeyPair::from_seed(&[11u8; 32])
}

fn trust() -> Executors {
    Executors {
        v: VERSION,
        executors: vec![Executor {
            keyid: EXECUTOR.to_string(),
            public_key: attestation::public_key_hex(&pair()),
            revoked_since: None,
            reason: None,
        }],
        revoked_tools: Vec::new(),
    }
}

fn tool() -> Tool {
    Tool {
        name: "apalache".to_string(),
        version: "0.47.2".to_string(),
        sha256: "c".repeat(64),
    }
}

/// The judgment of `name` under `key` by `discharger`, ended as `outcome`.
fn run<'a>(
    name: &'a str,
    key: &'a str,
    discharger: &'a str,
    outcome: Outcome,
    bounds: Option<BTreeMap<String, u64>>,
) -> Run<'a> {
    Run {
        generator: sce_build::GENERATOR_SOURCE_DIGEST,
        obligation: name,
        key,
        discharger,
        tool: tool(),
        outcome,
        detail: (outcome == Outcome::Refuted).then(|| "a step of On ends outside Safe".to_string()),
        counts: BTreeMap::from([("states".to_string(), 2)]),
        bounds,
        output: b"The outcome is: NoError\n",
        executor: EXECUTOR,
        sequence: 4,
    }
}

/// The first obligation `formal obligations` derives of `document` with
/// `args`: its name and its key.
fn first_obligation(document: &Path, args: &[&str]) -> (String, String) {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["--error-format=json", "formal", "obligations"])
        .arg(document)
        .args(args)
        .output()
        .expect("sce-codegen runs");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let manifest: Value = serde_json::from_slice(&ran.stdout).expect("the manifest is JSON");
    let first = &manifest["obligations"][0];
    (
        first["name"].as_str().expect("a name").to_string(),
        first["key"].as_str().expect("a key").to_string(),
    )
}

/// Turns red if a record is not found under the key it was kept under, or
/// is found once the document or a limit the obligation read has moved.
/// That each input class moves an obligation's key, and only those, is
/// `every_document_derives_its_generic_obligations`'s; this holds the store
/// to the key.
#[test]
fn a_discharge_is_found_by_the_hash_of_what_it_read() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let lamp = dir.path().join("lamp.scxml");
    std::fs::write(&lamp, LAMP).expect("written");
    let (name, key) = first_obligation(&lamp, &[]);
    let (_, slots_moved) = first_obligation(&lamp, &["--queue-slots=1"]);
    std::fs::write(&lamp, LAMP.replace("event=\"off\"", "event=\"dim\"")).expect("written");
    let (_, document_moved) = first_obligation(&lamp, &[]);
    assert_ne!(key, slots_moved, "a limit moves the key");
    assert_ne!(key, document_moved, "the document moves the key");

    let store = Store::at(dir.path().join("cache"));
    let judged = Judgment::of(run(&name, &key, "apalache", Outcome::Holds, None))
        .expect("a verdict is a record");
    let envelope = attestation::attest(&judged, &pair());
    attestation::put(&store, &key, &envelope).expect("the record is kept");
    assert_eq!(
        attestation::find(&store, &key, &trust()).expect("read"),
        Some(Found::Admitted(Box::new(judged)))
    );
    for moved in [slots_moved, document_moved] {
        assert_eq!(
            attestation::find(&store, &moved, &trust()).expect("read"),
            None
        );
    }
}

/// Turns red if a record made by a revoked tool, or signed by an executor
/// at or after the record its key is revoked from, is read as current.
#[test]
fn a_record_of_a_revoked_tool_digest_is_void() {
    let key = "5".repeat(64);
    let name = "inductive:lamp.scxml:/scxml:Safe:On";
    let judged = Judgment::of(run(name, &key, "apalache", Outcome::Holds, None)).expect("a record");
    let text = serde_json::to_string(&attestation::attest(&judged, &pair())).expect("JSON");

    let mut revoked = trust();
    revoked.revoked_tools.push(attestation::RevokedTool {
        sha256: tool().sha256,
        reason: "admits a state outside its invariant".to_string(),
    });
    match attestation::admit("r.json", &text, &key, &revoked).expect("read") {
        Found::Void(why) => assert!(why.contains("which is revoked"), "{why}"),
        found => panic!("a record of a revoked tool is void: {found:?}"),
    }

    for (since, void) in [(4, true), (3, true), (5, false)] {
        let mut trust = trust();
        trust.executors[0].revoked_since = Some(since);
        trust.executors[0].reason = Some("a recomputation disagreed".to_string());
        let found = attestation::admit("r.json", &text, &key, &trust).expect("read");
        assert_eq!(
            matches!(found, Found::Void(_)),
            void,
            "record 4, revoked from {since}: {found:?}"
        );
    }
}

/// Turns red if a record signed by a key the executors file does not name,
/// a developer's machine's, is admitted as evidence.
#[test]
fn a_record_of_an_unknown_signer_is_refused_as_unattested() {
    let key = "6".repeat(64);
    let name = "inductive:lamp.scxml:/scxml:Safe:On";
    let mut judged =
        Judgment::of(run(name, &key, "apalache", Outcome::Holds, None)).expect("a record");
    judged.executor = "laptop".to_string();
    let laptop = KeyPair::from_seed(&[12u8; 32]);
    let text = serde_json::to_string(&attestation::attest(&judged, &laptop)).expect("JSON");
    let err = attestation::admit("r.json", &text, &key, &trust()).expect_err("refused");
    assert!(
        matches!(&err, FormalError::DischargeUnattested { problems, .. }
            if problems[0].contains("which is no executor of the integrator")),
        "{err}"
    );
    let record = err.to_diagnostics().remove(0);
    assert!(matches!(
        record.code,
        DiagnosticCode::FormalDischargeUnattested
    ));
    assert_eq!(err.exit_code(), 1);

    let mut posing =
        Judgment::of(run(name, &key, "apalache", Outcome::Holds, None)).expect("a record");
    posing.executor = EXECUTOR.to_string();
    let text = serde_json::to_string(&attestation::attest(&posing, &laptop)).expect("JSON");
    assert!(
        matches!(
            attestation::admit("r.json", &text, &key, &trust()),
            Err(FormalError::DischargeUnattested { .. })
        ),
        "a record that names an executor and is signed by another key is refused"
    );
}

/// Turns red if a run that reached no verdict becomes a record.
#[test]
fn a_timeout_is_never_a_record() {
    let key = "7".repeat(64);
    for outcome in [Outcome::Timeout, Outcome::OutOfMemory, Outcome::CouldNotRun] {
        assert_eq!(
            Judgment::of(run(
                "inductive:a:/scxml:S:On",
                &key,
                "apalache",
                outcome,
                None
            )),
            None,
            "{outcome:?}"
        );
    }
    let refuted = Judgment::of(run(
        "inductive:a:/scxml:S:On",
        &key,
        "apalache",
        Outcome::Refuted,
        None,
    ))
    .expect("a refutation is a verdict");
    assert!(refuted.problems().is_empty(), "{:?}", refuted.problems());
    assert_eq!(
        refuted.concluded(),
        "refuted: a step of On ends outside Safe"
    );
}

/// Turns red if a bounded discharger's verdict may leave its bounds out, an
/// unbounded one's may name some, or the verdict reported stops saying what
/// it holds within (docs/adr/0169, D15).
#[test]
fn a_bounded_discharge_names_its_bounds() {
    let key = "8".repeat(64);
    let name = "property:deploy.yaml:/lamp:Lamp:Bright";
    let bounds = BTreeMap::from([("depth".to_string(), 12), ("states".to_string(), 4096)]);

    let within = Judgment::of(run(name, &key, "tlc", Outcome::Holds, Some(bounds.clone())))
        .expect("a record");
    assert!(within.problems().is_empty(), "{:?}", within.problems());
    assert_eq!(within.concluded(), "holds within depth=12, states=4096");

    let unbounded = Judgment::of(run(name, &key, "tlc", Outcome::Holds, None)).expect("a record");
    assert!(
        unbounded
            .problems()
            .iter()
            .any(|p| p.contains("the judgment names none")),
        "{:?}",
        unbounded.problems()
    );
    let text = serde_json::to_string(&attestation::attest(&unbounded, &pair())).expect("JSON");
    assert!(matches!(
        attestation::admit("r.json", &text, &key, &trust()),
        Err(FormalError::Declaration { .. })
    ));

    let named =
        Judgment::of(run(name, &key, "apalache", Outcome::Holds, Some(bounds))).expect("a record");
    assert!(
        named
            .problems()
            .iter()
            .any(|p| p.contains("apalache explores no bounds")),
        "{:?}",
        named.problems()
    );
}
