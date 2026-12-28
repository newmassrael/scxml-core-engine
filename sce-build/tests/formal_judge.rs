// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `sce-codegen formal` as a consumer runs it (docs/adr/0146, D6 and D7): on a
// manifest outside this repository's docs/formal, leaving through the exit
// statuses of SCE_ERROR_CONTRACT.md §6 with a `formal/*` record. These need
// no Java and no TLC: the declaration is judged before any tool is admitted,
// and a judge whose pinned tool is not there says so, with no verdict. The
// consumer fixture's runs are judged with TLC by the formal-models gate, and
// the event runs' fixture's by the formal-traces gate.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent dir")
        .to_path_buf()
}

fn consumer_manifest() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/formal_consumer/formal/models.json")
}

/// Run `sce-codegen --error-format=json formal ...` with `TLA2TOOLS` naming
/// `tlc`, and answer its status and its one diagnostic record.
fn formal(args: &[&str], tlc: &Path) -> (Option<i32>, String, Option<serde_json::Value>) {
    formal_with(args, &[("TLA2TOOLS", tlc)])
}

/// Run `sce-codegen --error-format=json formal ...` with each variable of
/// `env` naming its path, and answer its status and its one diagnostic record.
fn formal_with(
    args: &[&str],
    env: &[(&str, &Path)],
) -> (Option<i32>, String, Option<serde_json::Value>) {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--error-format=json")
        .arg("formal")
        .args(args)
        .envs(env.iter().copied())
        .output()
        .expect("sce-codegen runs");
    let stdout = String::from_utf8_lossy(&ran.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&ran.stderr);
    let record = stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|value| value.get("code").is_some());
    (ran.status.code(), stdout, record)
}

#[test]
fn the_consumer_fixture_is_declared_whole() {
    let manifest = consumer_manifest();
    let text = std::fs::read_to_string(&manifest).expect("the fixture's manifest");
    let parsed = sce_build::formal::models::parse(&text).expect("a manifest");
    let problems = sce_build::formal::models::declared(
        &parsed,
        manifest.parent().expect("its directory"),
        &sce_build::formal::imports::Imported::default(),
        sce_build::formal::models::Records::Read,
    );
    assert_eq!(problems, Vec::<String>::new());
}

fn houdini_manifest() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/formal_houdini/formal/models.json")
}

/// The Houdini fixture is declared whole: its entry names candidates the
/// module defines, the actions of its Next, a subset in the candidates'
/// order, and a run without Same that records a strict part of the rest; and
/// the theorem that rests on its subset. Turns red if the judge of the
/// declaration refuses an entry it can run, or a theorem on a recorded subset.
#[test]
fn the_houdini_fixture_is_declared_whole() {
    let manifest = houdini_manifest();
    let text = std::fs::read_to_string(&manifest).expect("the fixture's manifest");
    let parsed = sce_build::formal::models::parse(&text).expect("a manifest");
    let problems = sce_build::formal::models::declared(
        &parsed,
        manifest.parent().expect("its directory"),
        &sce_build::formal::imports::Imported::default(),
        sce_build::formal::models::Records::Read,
    );
    assert_eq!(problems, Vec::<String>::new());
}

/// The run of `formal models` on a copy of the Houdini fixture: its status
/// and what it printed on both streams.
fn models_run(manifest: &Path, record: bool) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command
        .args(["--error-format=json", "formal", "models", "--manifest"])
        .arg(manifest);
    if record {
        command.arg("--record");
    }
    let ran = command.output().expect("sce-codegen runs");
    (
        ran.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        ),
    )
}

/// The consumer fixture's run without the bound checks two properties, of
/// which the counter's wrap breaks one, `Rises`, and names it
/// (docs/adr/0211, D4): the run is as declared. Named for the other,
/// `StepsByOne`, which the wrap keeps, the same run is refused with
/// `formal/verdict`: TLC still answers that a property is violated, and
/// `StepsByOne` checked alone holds. Turns red if a violating run that
/// names one property of several is judged by the configuration's answer
/// alone, or the property it names is not checked alone.
#[test]
#[ignore = "needs the pinned Java, TLC and Apalache: sce-codegen formal install"]
fn a_violation_among_several_properties_is_of_the_one_the_run_names() {
    let fixture = consumer_manifest();
    let fixture = fixture.parent().expect("its directory");
    let named = fixture_copy(fixture, "consumer-rises", &[]);
    let (status, printed) = models_run(&named, false);
    assert_eq!(status, Some(0), "{printed}");
    assert!(
        printed.contains("ok   Counter_without_bound_rises.cfg: violates"),
        "{printed}"
    );

    let other = fixture_copy(
        fixture,
        "consumer-steps-by-one",
        &[
            (
                "models.json",
                "\"property\": \"Rises\"",
                "\"property\": \"StepsByOne\"",
            ),
            (
                "Counter.cfg",
                "PROPERTIES\n    Rises\n",
                "PROPERTIES\n    StepsByOne\n",
            ),
        ],
    );
    let (status, printed) = models_run(&other, false);
    assert_eq!(status, Some(1), "{printed}");
    assert!(printed.contains("formal/verdict"), "{printed}");
    assert!(
        printed.contains(
            "Counter_without_bound_rises.cfg: expected a violation of StepsByOne, and checked \
             alone TLC answered 0: the violation is of another property the configuration checks"
        ),
        "{printed}"
    );
}

/// The fixture's recorded subset is the fixed point Houdini reaches with the
/// pinned Apalache, its property holds for every length, and the run without
/// Same takes YAtMostThree with it; a subset that records a refuted candidate
/// is refused with `formal/verdict`, and `--record` writes the fixed point
/// back. Turns red if a candidate a step breaks is kept, one the others keep
/// inductive is dropped, the record is not held to the fixed point, or
/// recording writes another subset.
#[test]
#[ignore = "needs the pinned Java, TLC and Apalache: sce-codegen formal install"]
fn the_houdini_fixture_records_its_fixed_point_and_needs_its_candidate() {
    let fixture = houdini_manifest();
    let fixture = fixture.parent().expect("its directory");
    let manifest = fixture_copy(fixture, "houdini-judged", &[]);
    let (status, printed) = models_run(&manifest, false);
    assert_eq!(status, Some(0), "{printed}");
    assert!(
        printed.contains(
            "5 of 8 candidate(s) inductive at Counter.cfg, the fixed point in 3 round(s); \
             without Same, 3 of the rest"
        ),
        "{printed}"
    );
    assert!(
        printed.contains("YAtMostThree holds for every length at Counter.cfg"),
        "{printed}"
    );

    let stale = fixture_copy(
        fixture,
        "houdini-stale",
        &[(
            "models.json",
            "\"YAtMostThree\"\n          ],\n          \"needed\"",
            "\"YAtMostThree\",\n            \"NotTwo\"\n          ],\n          \"needed\"",
        )],
    );
    let (status, printed) = models_run(&stale, false);
    assert_eq!(status, Some(1), "{printed}");
    assert!(printed.contains("formal/verdict"), "{printed}");
    assert!(
        printed.contains(
            "the subset recorded is no longer the fixed point: ['NotTwo'] recorded and refuted"
        ),
        "{printed}"
    );
    let (status, printed) = models_run(&stale, true);
    assert_eq!(status, Some(0), "{printed}");
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&stale).expect("the manifest"))
            .expect("json");
    let original: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(houdini_manifest()).expect("the fixture's manifest"),
    )
    .expect("json");
    assert_eq!(written, original, "{printed}");
    let (status, printed) = models_run(&stale, false);
    assert_eq!(status, Some(0), "{printed}");
}

fn imports_fixture() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/formal_imports")
}

/// A copy of the imports fixture, both of its manifests with their modules,
/// in a directory of its own named by `name`, as the fixture lays them out:
/// each edit `(file, from, to)` made once in the file it names, and each file
/// of `added` written, a file named as `service/Service.tla` is in
/// `service/formal`. Answers the copy's root.
fn imports_copy(name: &str, edits: &[(&str, &str, &str)], added: &[(&str, &str)]) -> PathBuf {
    let root =
        std::env::temp_dir().join(format!("sce-formal-imports-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let placed = |named: &str| {
        let (side, file) = named.split_once('/').expect("a side and a file");
        root.join(side).join("formal").join(file)
    };
    let mut made = 0;
    for side in ["service", "consumer"] {
        let from = imports_fixture().join(side).join("formal");
        std::fs::create_dir_all(root.join(side).join("formal")).expect("a directory");
        for entry in std::fs::read_dir(&from).expect("the fixture") {
            let path = entry.expect("an entry").path();
            let named = format!(
                "{side}/{}",
                path.file_name().expect("a file name").to_string_lossy()
            );
            let mut text = std::fs::read_to_string(&path).expect("the fixture's file");
            for (in_file, from, to) in edits {
                if *in_file == named {
                    assert!(text.contains(from), "{named} holds {from:?}");
                    text = text.replacen(from, to, 1);
                    made += 1;
                }
            }
            std::fs::write(placed(&named), text).expect("written");
        }
    }
    assert_eq!(made, edits.len(), "every edit names a file of the fixture");
    for (named, text) in added {
        std::fs::write(placed(named), text).expect("written");
    }
    root
}

/// The digest the consumer of the imports fixture records of what it takes
/// from the service.
const SERVICE_DIGEST: &str = "8112528bcb1d06848c4d476178205fd8cc1f3fbd6282bb3cd8ea9c38db176051";

/// Both manifests of the imports fixture are declared whole: the service as
/// any manifest, and the consumer with the module it imports resolved, as
/// its manifest declares it and at the digest it records (docs/adr/0220).
/// Turns red if the judge of the declaration refuses an import of a module
/// a model instantiates and refines, does not resolve it from the manifest
/// that declares it, or says otherwise what the judgement assumes.
#[test]
fn the_imports_fixture_is_declared_whole() {
    use sce_build::formal::{imports, models};
    let service = imports_fixture().join("service/formal/models.json");
    let text = std::fs::read_to_string(&service).expect("the service's manifest");
    let parsed = models::parse(&text).expect("a manifest");
    let problems = models::declared(
        &parsed,
        service.parent().expect("its directory"),
        &imports::Imported::default(),
        models::Records::Read,
    );
    assert_eq!(problems, Vec::<String>::new());

    let consumer = imports_fixture().join("consumer/formal/models.json");
    let text = std::fs::read_to_string(&consumer).expect("the consumer's manifest");
    let parsed = models::parse(&text).expect("a manifest");
    let mut lines: Vec<String> = Vec::new();
    let mut out = |line: &str| lines.push(line.to_string());
    let mut detail = |_: &str| {};
    let mut report = models::Report {
        out: &mut out,
        detail: &mut detail,
    };
    let imported = imports::resolve(&consumer, &parsed, &mut report).expect("resolved");
    imported
        .unchanged(shown(&consumer), &mut report)
        .expect("the digest recorded is the one the service gives");
    let problems = models::declared(
        &parsed,
        consumer.parent().expect("its directory"),
        &imported,
        models::Records::Read,
    );
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(
        imported.assumptions(),
        [format!(
            "assume Service of ../../service/formal/models.json, sha256 {SERVICE_DIGEST}: \
             judged by that manifest, not here"
        )]
    );
    let brought: Vec<String> = imported.files().into_iter().map(|(file, _)| file).collect();
    assert_eq!(brought, ["Service.tla"]);
    assert_eq!(lines, Vec::<String>::new());
}

/// Each way an import is refused, by its code (docs/adr/0220, D4), before any
/// tool is asked for: no TLC is there, and the judgement still ends 1, with
/// nothing on stdout. Turns red if an import of no manifest, of a module the
/// manifest does not declare, of a module held beside the importer too, one
/// that leads back to the importer, or one whose module changed since its
/// digest was recorded, passes, is refused by another code, or is judged
/// after the tool is looked for.
#[test]
fn an_import_refused_is_refused_by_name_before_any_tool_runs() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let cycle = "\"v\": 1,\n  \"imports\": [{\"manifest\": \"../../consumer/formal/models.json\", \
                 \"modules\": [\"Client\"], \"sha256\": \"0000000000000000000000000000000000000000000000000000000000000000\"}],";
    let changed = format!(
        "../../service/formal/models.json: sha256 {} recorded",
        &SERVICE_DIGEST[..12]
    );
    // An edit of a fixture file: the file, the text it holds, the text put
    // in its place; a file placed beside the importer, with its text; and a
    // case: its name, its edits, its placed files, the code it is refused by
    // and what the refusal says.
    type Edit<'a> = (&'a str, &'a str, &'a str);
    type Placed<'a> = (&'a str, &'a str);
    type Case<'a> = (&'a str, Vec<Edit<'a>>, Vec<Placed<'a>>, &'a str, &'a str);
    let cases: [Case; 5] = [
        (
            "unresolved",
            vec![(
                "consumer/models.json",
                "../../service/formal/models.json",
                "../../absent/formal/models.json",
            )],
            vec![],
            "formal/import-unresolved",
            "imports ../../absent/formal/models.json: not read",
        ),
        (
            "undeclared",
            vec![(
                "consumer/models.json",
                "\"modules\": [\"Service\"]",
                "\"modules\": [\"Service\", \"Channel\"]",
            )],
            vec![],
            "formal/import-undeclared",
            "takes Channel, which it does not declare",
        ),
        (
            "clash",
            vec![],
            vec![("consumer/Service.tla", "---- MODULE Service ----\n====\n")],
            "formal/import-clash",
            "Service.tla: brought by ../../service/formal/models.json, and beside",
        ),
        (
            "cycle",
            vec![("service/models.json", "\"v\": 1,", cycle)],
            vec![],
            "formal/import-cycle",
            "imports ../../service/formal/models.json, which imports \
             ../../consumer/formal/models.json",
        ),
        (
            "changed",
            vec![(
                "service/Service.tla",
                "WithinLimit == n <= Limit",
                "WithinLimit == n <= Limit + 0",
            )],
            vec![],
            "formal/import-changed",
            changed.as_str(),
        ),
    ];
    for (name, edits, added, code, said) in cases {
        let root = imports_copy(name, &edits, &added);
        let manifest = root.join("consumer/formal/models.json");
        let (status, stdout, record) =
            formal(&["models", "--manifest", shown(&manifest)], &missing);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(status, Some(1), "{name}");
        assert_eq!(stdout, "", "a failure writes nothing on stdout");
        let record = record.expect("a diagnostic record");
        assert_eq!(record["code"], code, "{record}");
        assert_eq!(record["stage"], "formal", "{record}");
        assert_eq!(record["spec"], "ADR 0220 D4", "{record}");
        let message = record["message"].as_str().expect("a message");
        assert!(message.contains(said), "{name}: {record}");
    }
}

/// The judge of theorems reads the imports as the judge of models does, and
/// refuses a module changed since its digest was recorded whatever it is
/// asked, since only `formal models --record` records it. Turns red if a
/// proof is keyed over an import that is not the one recorded.
#[test]
fn the_judge_of_theorems_refuses_an_import_changed_since_it_was_recorded() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let root = imports_copy(
        "theorems-changed",
        &[(
            "service/Service.tla",
            "WithinLimit == n <= Limit",
            "WithinLimit == n <= Limit + 0",
        )],
        &[],
    );
    let manifest = root.join("consumer/formal/models.json");
    let (status, stdout, record) = formal(&["theorems", "--manifest", shown(&manifest)], &missing);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(status, Some(1));
    assert_eq!(stdout, "", "a failure writes nothing on stdout");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/import-changed", "{record}");
}

/// A caller that confines the judge to a folder (`SCE_FILE_ROOT`) confines
/// its imports with it (docs/adr/0220, D5): the service's manifest, outside
/// the consumer's folder, is answered as not there. Turns red if an import
/// is read past the folder.
#[test]
fn an_import_outside_the_confined_folder_is_not_read() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let manifest = imports_fixture().join("consumer/formal/models.json");
    let folder = manifest.parent().expect("its directory");
    let (status, stdout, record) = formal_with(
        &["models", "--manifest", shown(&manifest)],
        &[("TLA2TOOLS", missing.as_path()), ("SCE_FILE_ROOT", folder)],
    );
    assert_eq!(status, Some(1));
    assert_eq!(stdout, "", "a failure writes nothing on stdout");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/import-unresolved", "{record}");
    let message = record["message"].as_str().expect("a message");
    assert!(
        message.contains("imports ../../service/formal/models.json: not read"),
        "{record}"
    );
}

/// The imports fixture under TLC: the service as its manifest declares it,
/// and the consumer's client refining the service it imports, which the
/// judgement assumes as the service's manifest judges it, and the client
/// without its guard breaking that promise. A consumer that records no
/// digest is refused, and `--record` writes the one it measured its counts
/// over, the manifest otherwise as it was. Turns red if the imported module
/// is not given the client's runs, the refinement is not judged over it, the
/// assumption is not said, or recording writes another digest or moves
/// anything else.
#[test]
#[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
fn the_imports_fixture_refines_the_service_it_imports() {
    let root = imports_copy("judged", &[], &[]);
    let (status, printed) = models_run(&root.join("service/formal/models.json"), false);
    assert_eq!(status, Some(0), "{printed}");
    let consumer = root.join("consumer/formal/models.json");
    let (status, printed) = models_run(&consumer, false);
    assert_eq!(status, Some(0), "{printed}");
    for line in [
        format!(
            "assume Service of ../../service/formal/models.json, sha256 {SERVICE_DIGEST}: \
             judged by that manifest, not here"
        ),
        "ok   Client.cfg: holds".to_string(),
        "ok   Client_without_guard.cfg: violates".to_string(),
        "every model is as declared".to_string(),
    ] {
        assert!(printed.contains(&line), "{line}: {printed}");
    }
    let _ = std::fs::remove_dir_all(&root);

    let unrecorded = imports_copy(
        "unrecorded",
        &[(
            "consumer/models.json",
            &format!(",\n      \"sha256\": \"{SERVICE_DIGEST}\""),
            "",
        )],
        &[],
    );
    let consumer = unrecorded.join("consumer/formal/models.json");
    let (status, printed) = models_run(&consumer, false);
    assert_eq!(status, Some(1), "{printed}");
    assert!(printed.contains("formal/declaration"), "{printed}");
    assert!(
        printed.contains("records no digest of what it takes"),
        "{printed}"
    );
    let (status, printed) = models_run(&consumer, true);
    assert_eq!(status, Some(0), "{printed}");
    let written = std::fs::read_to_string(&consumer).expect("the manifest");
    let original = std::fs::read_to_string(imports_fixture().join("consumer/formal/models.json"))
        .expect("the fixture's manifest");
    assert_eq!(written, original, "{printed}");
    let (status, printed) = models_run(&consumer, false);
    assert_eq!(status, Some(0), "{printed}");
    let _ = std::fs::remove_dir_all(&unrecorded);
}

/// The Houdini fixture's theorem is written from the record: the base defines
/// the type invariant and the invariant from the recorded subset, and the
/// module of the constants assumes those of the record's configuration.
/// Turns red if the skeleton copies no record, states the invariant of
/// another subset, or leaves the constants out of what a proof cites.
#[test]
fn the_houdini_fixtures_theorem_is_written_from_the_record() {
    let fixture = houdini_manifest();
    let manifest = fixture_copy(
        fixture.parent().expect("its directory"),
        "houdini-emit",
        &[],
    );
    let home = empty_home("houdini-emit");
    let into = home.join("skeleton");
    let ran = theorems(
        &[
            "--manifest",
            shown(&manifest),
            "--emit-skeleton",
            shown(&into),
        ],
        &home,
    );
    assert_eq!(ran.status, Some(0), "{} {:?}", ran.stderr, ran.record);
    assert!(
        ran.stdout.contains("wrote CounterProof: 5 module(s)"),
        "{}",
        ran.stdout
    );
    let base = std::fs::read_to_string(into.join("CounterProofBase.tla")).expect("the base");
    assert!(
        base.contains(
            "EXTENDS Counter, CounterProofConstants, CounterAssumptions, TLAPS\n\n\
             \\* The subset Houdini records at Counter.cfg: the parts of the type\n\
             \\* invariant, then the invariant's.\n\
             TypeOK == /\\ Typed\n\
             Inv == /\\ TypeOK\n       /\\ Same\n       /\\ XAtLeastZero\n       \
             /\\ XAtMostThree\n       /\\ YAtMostThree\n"
        ),
        "{base}"
    );
    let constants = std::fs::read_to_string(into.join("CounterProofConstants.tla"))
        .expect("the module of the constants");
    assert!(
        constants.contains("ASSUME CounterProofConfigured == /\\ Bounded = TRUE\n====\n"),
        "{constants}"
    );
    let step = std::fs::read_to_string(into.join("CounterProofStepUp.tla")).expect("a step");
    assert!(
        step.contains("<1> USE CounterProofConfigured, Assumptions DEF TypeOK, Typed, Inv\n"),
        "{step}"
    );
    let without = std::fs::read_to_string(
        into.join("CounterProofWithoutSame")
            .join("CounterProofBase.tla"),
    )
    .expect("the base of the run without Same");
    assert!(
        without.contains("InvWithoutSame == /\\ TypeOK\n                  /\\ XAtLeastZero\n"),
        "{without}"
    );
}

/// The Houdini fixture with no subset recorded. Turns red if a theorem may
/// rest on a subset the manifest does not record, so that what tlapm proves
/// is no record the judge of models holds to the fixed point.
#[test]
fn a_theorem_on_an_unrecorded_subset_is_refused_with_exit_1() {
    let fixture = houdini_manifest();
    let manifest = fixture_copy(
        fixture.parent().expect("its directory"),
        "houdini-unrecorded",
        &[(
            "models.json",
            "          \"subset\": [\n            \"Typed\",\n            \"Same\",\n            \
             \"XAtLeastZero\",\n            \"XAtMostThree\",\n            \"YAtMostThree\"\n          \
             ],\n",
            "",
        )],
    );
    let home = empty_home("houdini-unrecorded");
    let into = home.join("skeleton");
    theorems(
        &[
            "--manifest",
            shown(&manifest),
            "--emit-skeleton",
            shown(&into),
        ],
        &home,
    )
    .refused(
        1,
        "formal/declaration",
        "CounterProof: rests on the subset Houdini finds at Counter.cfg, which the manifest \
         records none of: run formal models --record and read the diff",
    );
    assert!(!into.exists(), "no skeleton is written of no record");
}

/// The Houdini fixture's theorem is proved by the pinned TLAPS at the
/// constants of Counter.cfg, its count recorded, and Same is needed: the run
/// without it leaves the cell of YAtMostThree under Up unproved, as Houdini's
/// run without Same loses YAtMostThree. Turns red if the skeleton of a record
/// does not prove its invariant, or proves it without the part the record
/// needs.
#[test]
#[ignore = "needs the pinned TLAPS and Apalache's modules: sce-codegen formal install"]
fn the_houdini_fixtures_theorem_is_proved_and_needs_same() {
    let _ = pinned_tlaps();
    let fixture = houdini_manifest();
    let manifest = fixture_copy(
        fixture.parent().expect("its directory"),
        "houdini-proved",
        &[],
    );
    let home = empty_home("houdini-proved-cache");
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args([
            "formal",
            "theorems",
            "--manifest",
            shown(&manifest),
            "--record",
        ])
        .env("SCE_DISCHARGE_CACHE", &home)
        .output()
        .expect("sce-codegen runs");
    let printed = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(ran.status.code(), Some(0), "{printed}");
    assert!(printed.contains("unproved, as they must be"), "{printed}");
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest).expect("the manifest"))
            .expect("json");
    let count = written["models"][0]["theorems"][0]["obligations"]
        .as_u64()
        .expect("a count");
    assert!(count > 0, "{printed}");
}

#[test]
fn a_judge_whose_tool_is_not_there_says_so_with_exit_15() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let manifest = consumer_manifest();
    let (status, _, record) = formal(
        &["models", "--manifest", manifest.to_str().expect("a path")],
        &missing,
    );
    assert_eq!(
        status,
        Some(15),
        "no TLC is \"could not run\", not a verdict"
    );
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/tool-unavailable", "{record}");
    assert_eq!(record["stage"], "formal", "{record}");
}

/// `formal models --list` judges nothing and asks for no tool: with no TLC
/// there it prints one JSON line per unit, the declaration first, each with
/// the word of its key's definition (docs/adr/0226). `--unit` with the
/// declaration alone judges the declaration and asks for no tool either; a
/// unit of a run named asks for TLC, which is not there; a name of no unit is
/// a problem of the declaration. Turns red if listing admits a tool or
/// prints anything but the lines, a unit goes unlisted, the declaration
/// named alone runs a unit, a run named is not judged, or a name of no unit
/// is let through.
#[test]
fn a_list_judges_nothing_and_a_unit_named_is_judged_alone() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let manifest = consumer_manifest();
    let at = manifest.to_str().expect("a path");
    let (status, stdout, record) = formal(&["models", "--manifest", at, "--list"], &missing);
    assert_eq!(status, Some(0), "{record:?}");
    let lines: Vec<serde_json::Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line of the list is JSON"))
        .collect();
    let units: Vec<&str> = lines
        .iter()
        .map(|line| line["unit"].as_str().expect("a unit"))
        .collect();
    assert_eq!(
        units,
        [
            "models.json/declaration",
            "Counter/Counter.cfg",
            "Counter/Counter_without_bound.cfg",
            "Counter/Counter_without_bound_rises.cfg",
            "Counter/Counter.cfg [Inductive]",
            "Counter/Counter_without_bound.cfg [Inductive]",
        ]
    );
    for line in &lines {
        assert_eq!(line["scheme"], "sce-formal-unit-key.1", "{line}");
        assert_eq!(line["key"].as_str().map(str::len), Some(64), "{line}");
    }

    let (status, stdout, record) = formal(
        &[
            "models",
            "--manifest",
            at,
            "--unit",
            "models.json/declaration",
        ],
        &missing,
    );
    assert_eq!(status, Some(0), "{record:?}");
    assert_eq!(stdout.trim_end(), "every model is as declared");

    let (status, _, record) = formal(
        &["models", "--manifest", at, "--unit", "Counter/Counter.cfg"],
        &missing,
    );
    assert_eq!(status, Some(15), "a run named asks for TLC: {record:?}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/tool-unavailable", "{record}");

    let (status, _, record) = formal(
        &["models", "--manifest", at, "--unit", "Counter/Gone.cfg"],
        &missing,
    );
    assert_eq!(status, Some(1), "{record:?}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|message| message.contains("Counter/Gone.cfg")),
        "{record}"
    );
}

/// What `--list` and `--unit` take no part of is refused as `cli/usage`
/// before anything is read (docs/adr/0226), and so is the global `--plan`,
/// which answers what files a generation writes and is no list of a
/// judgement's units. Turns red if a list is asked with a shard, a module, a
/// unit or a record, units named with a shard or a module, either with
/// `--units parse`, or `--plan` given to `formal models`, and the command is
/// taken.
#[test]
fn a_list_and_a_unit_named_refuse_what_they_take_no_part_of() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let manifest = consumer_manifest();
    let at = manifest.to_str().expect("a path");
    for asked in [
        vec!["--list", "--shard", "1/2"],
        vec!["--list", "--only", "Counter"],
        vec!["--list", "--unit", "Counter/Counter.cfg"],
        vec!["--list", "--record"],
        vec!["--unit", "Counter/Counter.cfg", "--shard", "1/2"],
        vec!["--unit", "Counter/Counter.cfg", "--only", "Counter"],
        vec!["--units", "parse", "--list"],
        vec!["--plan"],
        vec!["--units", "parse", "--unit", "Counter/Counter.cfg"],
    ] {
        let mut args = vec!["models", "--manifest", at];
        args.extend(&asked);
        let (status, stdout, record) = formal(&args, &missing);
        assert_eq!(status, Some(20), "{asked:?}: {record:?}");
        assert_eq!(stdout, "", "{asked:?}");
        let record = record.expect("a diagnostic record");
        assert_eq!(record["code"], "cli/usage", "{asked:?}: {record}");
    }
}

/// `--unit` judges the units it names and no other, with the pinned TLC
/// and Apalache (docs/adr/0226): the consumer fixture's holding run alone,
/// then its inductive run alone. Turns red if a unit not named is judged, or
/// a unit named is not.
#[test]
#[ignore = "needs the pinned Java, TLC and Apalache: sce-codegen formal install"]
fn a_unit_named_is_the_only_unit_judged() {
    let manifest = consumer_manifest();
    let at = manifest.to_str().expect("a path");
    let judged = |unit: &str| -> Vec<String> {
        let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .args(["formal", "models", "--manifest", at, "--unit", unit])
            .output()
            .expect("sce-codegen runs");
        assert_eq!(
            ran.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&ran.stderr)
        );
        String::from_utf8_lossy(&ran.stdout)
            .lines()
            .filter(|line| line.starts_with("ok   ") || line.starts_with("FAIL "))
            .map(str::to_string)
            .collect()
    };
    assert_eq!(judged("Counter/Counter.cfg"), ["ok   Counter.cfg: holds"]);
    assert_eq!(
        judged("Counter/Counter.cfg [Inductive]"),
        ["ok   Counter.cfg [Inductive]: holds"]
    );
}

#[test]
fn a_manifest_not_as_the_tree_is_is_refused_with_exit_1() {
    let dir = std::env::temp_dir().join(format!("sce-formal-judge-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let fixture = consumer_manifest();
    let from = fixture.parent().expect("its directory");
    for name in [
        "Counter.tla",
        "Counter.cfg",
        "Counter_without_bound.cfg",
        "Counter_without_bound_rises.cfg",
    ] {
        std::fs::copy(from.join(name), dir.join(name)).expect("copied");
    }
    let mut manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&fixture).expect("read")).expect("JSON");
    manifest["tlc"] = serde_json::json!({"version": "1.7.4"});
    std::fs::write(dir.join("models.json"), manifest.to_string()).expect("written");
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let (status, stdout, record) = formal(
        &[
            "models",
            "--manifest",
            dir.join("models.json").to_str().expect("a path"),
        ],
        &missing,
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        status,
        Some(1),
        "the declaration is judged before any tool is admitted"
    );
    assert_eq!(stdout, "", "a failure writes nothing on stdout");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|m| m.contains("the manifest names \"tlc\"")),
        "{record}"
    );
}

/// A module `sce-codegen model` wrote against other modules of the semantics
/// than the judge carries, or one that says `sce-codegen model` wrote it and
/// names none, is refused by name where the manifest is declared, before any
/// tool is admitted (docs/adr/0211, D6). Turns red if a consumer's stale
/// generated model reaches TLC, where SANY or a run would answer for it with
/// no cause named, or the refusal does not say to regenerate it.
#[test]
fn a_model_generated_at_another_revision_is_refused_by_name_with_exit_1() {
    let fixture = consumer_manifest();
    let fixture = fixture.parent().expect("its directory");
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let notice = "\\* written by `sce-codegen model`: regenerate it, never edit it.\n";
    for (name, head, said) in [
        (
            "stale-model",
            format!("{notice}\\* sce-semantics-sha256: {}\n", "0".repeat(64)),
            "Counter.tla was written by sce-codegen model against other semantics modules than \
             this judge carries (it names 000000000000",
        ),
        (
            "unmarked-model",
            notice.to_string(),
            "Counter.tla was written by sce-codegen model and does not name the semantics \
             modules it was written against",
        ),
    ] {
        let manifest = fixture_copy(
            fixture,
            name,
            &[(
                "Counter.tla",
                "---- MODULE Counter ----\n",
                &format!("---- MODULE Counter ----\n{head}"),
            )],
        );
        let (status, stdout, record) =
            formal(&["models", "--manifest", shown(&manifest)], &missing);
        let _ = std::fs::remove_dir_all(manifest.parent().expect("its directory"));
        assert_eq!(status, Some(1), "{name}");
        assert_eq!(stdout, "", "a failure writes nothing on stdout");
        let record = record.expect("a diagnostic record");
        assert_eq!(record["code"], "formal/declaration", "{record}");
        let message = record["message"].as_str().expect("a message");
        assert!(message.contains(said), "{record}");
        assert!(
            message.contains("regenerate it at this revision"),
            "{record}"
        );
    }
}

#[test]
fn the_toolchain_printed_is_the_one_compiled_in() {
    let (status, stdout, _) = formal(&["toolchain"], Path::new(""));
    assert_eq!(status, Some(0));
    let printed: serde_json::Value = serde_json::from_str(&stdout).expect("JSON");
    let pinned: serde_json::Value =
        serde_json::from_str(sce_build::formal::toolchain::TOOLCHAIN_JSON).expect("JSON");
    assert_eq!(printed, pinned);
}

/// This repository's traces manifest (docs/adr/0115, D4 and D8): every recorded
/// run read, every model and configuration there, an altered run for every kind
/// of step a run holds, and every recorded run declared. Its runs are judged
/// with TLC by `sce-codegen formal traces`.
#[test]
fn this_repositorys_traces_manifest_is_declared_whole() {
    let manifest = repo_root().join("docs/formal/traces.json");
    let text = std::fs::read_to_string(&manifest).expect("the traces manifest");
    let parsed = sce_build::formal::traces::parse(&text).expect("a manifest");
    let problems =
        sce_build::formal::traces::declared(&parsed, manifest.parent().expect("its directory"));
    assert_eq!(problems, Vec::<String>::new());
}

/// The parts of the lane `formal-traces.yml`, whose matrix names as many.
const TRACES_LANE_PARTS: usize = 8;

/// The parts the gate `formal-traces` judges this repository's traces
/// manifest in (ADR 0120, D3; `SCE_FORMAL_TRACES_SHARD`): every run of one
/// model under one configuration, each lane's run of a document among them,
/// in one part, and every such unit in one part and no other. Turns red if a
/// plan loses a unit or places one twice, or if the manifest gains a document's
/// model or configuration the lane's parts cannot give a part of its own: an
/// Apalache validation of a document takes up to 1300 s (docs/adr/0156, item
/// 16), and the matrix of `formal-traces.yml` is to grow with it. A door's
/// runs, which TLC alone judges, ride in a part beside a document's.
#[test]
fn the_parts_of_this_repositorys_traces_manifest_hold_every_run_once() {
    let manifest = repo_root().join("docs/formal/traces.json");
    let text = std::fs::read_to_string(&manifest).expect("the traces manifest");
    let parsed = sce_build::formal::traces::parse(&text).expect("a manifest");
    let documents: std::collections::BTreeSet<(String, String)> = parsed
        .traces
        .iter()
        .map(|decl| (decl.module.clone(), decl.config.clone()))
        .chain(
            parsed
                .observed
                .iter()
                .map(|decl| (decl.module.clone(), decl.config.clone())),
        )
        .collect();
    let every: std::collections::BTreeSet<(String, String)> = documents
        .iter()
        .cloned()
        .chain(
            parsed
                .doors
                .iter()
                .map(|decl| (decl.module.clone(), decl.config.clone())),
        )
        .chain(
            parsed
                .links
                .iter()
                .map(|decl| (decl.module.clone(), decl.config.clone())),
        )
        .collect();
    for count in [1, 2, 3, TRACES_LANE_PARTS, every.len() + 1] {
        let parts = sce_build::formal::traces::shard_runs(&parsed, count).expect("a plan");
        assert_eq!(parts.len(), count);
        let held: Vec<(String, String)> = parts.iter().flatten().cloned().collect();
        let once: std::collections::BTreeSet<(String, String)> = held.iter().cloned().collect();
        assert_eq!(held.len(), once.len(), "{count}: a unit in two parts");
        assert_eq!(once, every, "{count}");
    }
    let lane = sce_build::formal::traces::shard_runs(&parsed, TRACES_LANE_PARTS).expect("a plan");
    assert!(
        lane.iter()
            .all(|part| part.iter().filter(|unit| documents.contains(*unit)).count() <= 1),
        "a part of formal-traces.yml holds two documents' runs: {lane:?}"
    );
}

#[test]
fn the_traces_judge_whose_tool_is_not_there_says_so_with_exit_15() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let manifest = repo_root().join("docs/formal/traces.json");
    let (status, _, record) = formal(
        &["traces", "--manifest", manifest.to_str().expect("a path")],
        &missing,
    );
    assert_eq!(
        status,
        Some(15),
        "no TLC is \"could not run\", not a verdict"
    );
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/tool-unavailable", "{record}");
}

/// The fixture of event runs (docs/adr/0211, D9): a model a person wrote,
/// Desk, composed of two services, in one directory, and in a directory
/// below it the traces manifest, the map modules and the runs.
fn events_fixture() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/formal_events/formal")
}

/// Where the fixture's traces manifest is below the fixture's root.
const EVENTS_MANIFEST: &str = "trace/traces.json";

/// A copy of the fixture tree `fixture`, its directories with it, in a
/// directory of its own named by `name` outside this repository, each edit
/// `(file, from, to)` made once in the file its path below the fixture names;
/// the copy's root.
fn tree_copy(fixture: &Path, name: &str, edits: &[(&str, &str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sce-formal-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut made = 0;
    let mut pending = vec![PathBuf::new()];
    while let Some(below) = pending.pop() {
        std::fs::create_dir_all(root.join(&below)).expect("a directory");
        for entry in std::fs::read_dir(fixture.join(&below)).expect("the fixture") {
            let entry = entry.expect("an entry");
            let file = below.join(entry.file_name());
            if entry.path().is_dir() {
                pending.push(file);
                continue;
            }
            let shown = file
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let mut text = std::fs::read_to_string(entry.path()).expect("the fixture's file");
            for (in_file, from, to) in edits {
                if *in_file == shown {
                    assert!(text.contains(from), "{shown} holds {from:?}");
                    text = text.replacen(from, to, 1);
                    made += 1;
                }
            }
            std::fs::write(root.join(&file), text).expect("written");
        }
    }
    assert_eq!(made, edits.len(), "every edit names a file of the fixture");
    root
}

/// The run of `formal traces` on `manifest`: its status and what it printed
/// on both streams.
fn traces_run(manifest: &Path) -> (Option<i32>, String) {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["--error-format=json", "formal", "traces", "--manifest"])
        .arg(manifest)
        .output()
        .expect("sce-codegen runs");
    (
        ran.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        ),
    )
}

/// The fixture of event runs is declared whole (docs/adr/0211, D9 and D12):
/// every operator its maps name defined by a module the map extends, every
/// constant a run gives declared and given once, the model read from the
/// directory above the manifest's, every kind of event an accepted run holds
/// with an altered run or a reason for none, and every run of its
/// directories declared. Turns red if the judge of the declaration refuses
/// an entry it can run.
#[test]
fn the_events_fixture_is_declared_whole() {
    let manifest = events_fixture().join(EVENTS_MANIFEST);
    let text = std::fs::read_to_string(&manifest).expect("the fixture's manifest");
    let parsed = sce_build::formal::traces::parse(&text).expect("a manifest");
    assert_eq!(parsed.events.len(), 5);
    let problems =
        sce_build::formal::traces::declared(&parsed, manifest.parent().expect("its directory"));
    assert_eq!(problems, Vec::<String>::new());
}

/// A consumer's traces manifest of event runs, in a directory outside this
/// repository, is refused as a declaration before any tool is admitted
/// (docs/adr/0211, D8, D9 and D12): a run whose recorder lost an event, a map
/// that names an operator no module defines, a model that is not in the
/// library the entry names, and a kind of event left with no altered run.
/// Turns red if one of them reaches a checker, or is refused without its
/// name.
#[test]
fn an_event_run_not_as_its_manifest_declares_is_refused_by_name_with_exit_1() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let run = "trace/runs/accept_two_parties.jsonl";
    for (name, edit, said) in [
        (
            "events-lost",
            (run, "\"lost\":0", "\"lost\":3"),
            "runs/accept_two_parties.jsonl: its recorder lost 3 event(s)",
        ),
        (
            "events-no-step",
            (
                EVENTS_MANIFEST,
                "\"step\": \"Recorded\"",
                "\"step\": \"Recrded\"",
            ),
            "map.step names Recrded, which neither DeskTrace nor a module it extends defines",
        ),
        (
            "events-no-library",
            (EVENTS_MANIFEST, "\"..\"", "\"models\""),
            "library \"models\" is no directory",
        ),
        (
            "events-no-altered",
            (
                EVENTS_MANIFEST,
                "\"note\": \"a note is no step of the desk, and the map reads nothing of it\"",
                "\"stock\": \"x\"",
            ),
            "no altered run of a note event and no line of `unaltered` for it",
        ),
    ] {
        let root = tree_copy(&events_fixture(), name, &[edit]);
        let manifest = root.join(EVENTS_MANIFEST);
        let (status, stdout, record) =
            formal(&["traces", "--manifest", shown(&manifest)], &missing);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(status, Some(1), "{name}");
        assert_eq!(stdout, "", "a failure writes nothing on stdout");
        let record = record.expect("a diagnostic record");
        assert_eq!(record["code"], "formal/declaration", "{record}");
        let message = record["message"].as_str().expect("a message");
        assert!(message.contains(said), "{name}: {record}");
    }
}

/// The fixture of event runs judged by TLC from a directory outside this
/// repository (docs/adr/0211, D9 to D12): each run a behaviour of the model
/// through its map or refused where it is declared to be, each altered run
/// refused at its event or at the later one it names, and the run of several
/// parties read once for each. A map that takes a token past the model's
/// guard changes no verdict: every step is held to the model's next-state
/// relation (D10). The model without its quota accepts the run declared
/// refused for it, and a refusal declared one event early is not the
/// judge's, each a `formal/verdict`. Turns red if a run is not judged as
/// declared, a map's step that is none of the model's is taken, or a control
/// would pass with the model's guard gone.
#[test]
#[ignore = "needs the pinned Java, TLC and Apalache: sce-codegen formal install"]
fn the_events_fixture_is_judged_as_declared_and_within_its_model() {
    let fixture = events_fixture();
    let root = tree_copy(&fixture, "events-whole", &[]);
    let (status, printed) = traces_run(&root.join(EVENTS_MANIFEST));
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(status, Some(0), "{printed}");
    for said in [
        "ok   runs/accept_two_parties.jsonl under DeskTrace.cfg: a behaviour of DeskTrace (13 \
         events), to TLC",
        "ok   runs/accept_two_parties.jsonl under DeskTrace.cfg with events[1] `token` altered: \
         refused at events[8] (take), where `token` is read",
        "ok   runs/accept_two_parties.jsonl under DeskTrace.cfg with events[10] `who` altered: \
         refused there",
        "ok   runs/refuse_leave_while_holding.jsonl under DeskTrace.cfg: refused at events[4] \
         (leave), as declared",
        "ok   runs/refuse_take_past_quota.jsonl under DeskTrace.cfg: refused at events[6] \
         (take), as declared",
        "ok   sessions/accept_two_parties.jsonl under SessionTrace.cfg: a behaviour of \
         SessionTrace (7 events, read once for each of the 2 value(s) of `who`), to TLC",
        "ok   sessions/accept_two_parties.jsonl under SessionTrace.cfg with events[6] `who` \
         altered: refused there",
        "ok   sessions/refuse_leave_unopened.jsonl under SessionTrace.cfg: refused at events[1] \
         (leave), as declared",
        "every event run is one or refused where it is declared to be",
    ] {
        assert!(printed.contains(said), "{said:?} in\n{printed}");
    }

    // A map whose take is no step of the model's: it gives the party the
    // token whatever the model's guards say. Every verdict stays.
    let cheating = tree_copy(
        &fixture,
        "events-cheating-map",
        &[(
            "trace/DeskTrace.tla",
            "       /\\ TakeToken(e.who, wanted[e.who])\n",
            "       /\\ held' = [held EXCEPT ![e.who] = @ \\cup {wanted[e.who]}]\n       \
             /\\ UNCHANGED session\n",
        )],
    );
    let (status, printed) = traces_run(&cheating.join(EVENTS_MANIFEST));
    let _ = std::fs::remove_dir_all(&cheating);
    assert_eq!(status, Some(0), "{printed}");
    assert!(
        printed.contains(
            "ok   runs/refuse_take_past_quota.jsonl under DeskTrace.cfg: refused at events[6] \
             (take), as declared"
        ),
        "{printed}"
    );

    // The model without its quota has the run declared refused for it.
    let unbounded = tree_copy(
        &fixture,
        "events-no-quota",
        &[("Holder.tla", "    /\\ Cardinality(held[p]) < Quota\n", "")],
    );
    let (status, printed) = traces_run(&unbounded.join(EVENTS_MANIFEST));
    let _ = std::fs::remove_dir_all(&unbounded);
    assert_eq!(status, Some(1), "{printed}");
    assert!(printed.contains("formal/verdict"), "{printed}");
    assert!(
        printed.contains(
            "runs/refuse_take_past_quota.jsonl under DeskTrace.cfg: accepted, and it is declared \
             to be refused at events[6] (take)"
        ),
        "{printed}"
    );

    // A refusal declared one event before the one the judge refuses at.
    let early = tree_copy(
        &fixture,
        "events-early",
        &[(EVENTS_MANIFEST, "\"refused_at\": 4", "\"refused_at\": 3")],
    );
    let (status, printed) = traces_run(&early.join(EVENTS_MANIFEST));
    let _ = std::fs::remove_dir_all(&early);
    assert_eq!(status, Some(1), "{printed}");
    assert!(
        printed.contains(
            "runs/refuse_leave_while_holding.jsonl under DeskTrace.cfg: refused at events[4] \
             (leave) and not at events[3] (take), where it is declared to be"
        ),
        "{printed}"
    );
}

fn properties_fixture(name: &str) -> PathBuf {
    repo_root()
        .join("sce-build/tests/fixtures/formal_properties")
        .join(name)
}

fn shown(path: &Path) -> &str {
    path.to_str().expect("a path")
}

/// The properties judge reads its documents and writes the model of what they
/// say before it admits a tool (docs/adr/0115, D15): with no TLC it says so,
/// and judges nothing.
#[test]
fn the_properties_judge_whose_tool_is_not_there_says_so_with_exit_15() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let properties = properties_fixture("turnstile_properties.scxml");
    let exploration = properties_fixture("turnstile_exploration.scxml");
    let (status, _, record) = formal(
        &[
            "properties",
            "--properties",
            shown(&properties),
            "--exploration",
            shown(&exploration),
        ],
        &missing,
    );
    assert_eq!(
        status,
        Some(15),
        "no TLC is \"could not run\", not a verdict"
    );
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/tool-unavailable", "{record}");
}

/// `formal properties --parse` reads the modules the judge writes of the
/// documents with SANY alone (docs/adr/0115, D15): it writes them as the
/// judge does, so a document the judge refuses before any tool is refused
/// alike, and it admits the pinned tools before it reads a module, so with
/// no TLC it says so and reads none. It makes no run, so the options of a
/// judgement's runs are refused beside it. Turns red if `--parse` reads the
/// documents otherwise than the judge, reaches SANY without the pinned
/// tools, or stops refusing `--record`, `--recorded`, `--scenarios` or
/// `--coverage`.
#[test]
fn the_properties_judge_reads_its_modules_alone_with_parse() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let exploration = properties_fixture("turnstile_exploration.scxml");
    let parse_of = |properties: &str, asked: &[&str]| {
        let properties = properties_fixture(properties);
        let mut args = vec![
            "properties",
            "--parse",
            "--properties",
            shown(&properties),
            "--exploration",
            shown(&exploration),
        ];
        args.extend_from_slice(asked);
        formal(&args, &missing)
    };

    let (status, _, record) = parse_of("turnstile_refines_properties.scxml", &[]);
    assert_eq!(
        status,
        Some(15),
        "no TLC is \"could not run\", not a verdict: {record:?}"
    );
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/tool-unavailable", "{record}");

    let (status, _, record) = parse_of("turnstile_assumes_itself_properties.scxml", &[]);
    assert_eq!(status, Some(1), "{record:?}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/property-refused", "{record}");

    let nowhere = repo_root().join("target/no-such-parse-output");
    let at = shown(&nowhere);
    for asked in [
        vec!["--record", at],
        vec!["--recorded", at],
        vec!["--scenarios", at],
        vec!["--coverage"],
    ] {
        let (status, _, record) = parse_of("turnstile_properties.scxml", &asked);
        assert_eq!(status, Some(20), "{asked:?}: {record:?}");
        let record = record.expect("a diagnostic record");
        assert_eq!(record["code"], "cli/usage", "{asked:?}: {record}");
    }
}

/// The units of the turnstile fixture's judgement, as `formal properties
/// --list` prints them, each line read as JSON.
fn properties_list(properties: &Path, exploration: &Path) -> Vec<serde_json::Value> {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let (status, stdout, record) = formal(
        &[
            "properties",
            "--properties",
            shown(properties),
            "--exploration",
            shown(exploration),
            "--list",
        ],
        &missing,
    );
    assert_eq!(status, Some(0), "a list admits no tool: {record:?}");
    stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line of the list is JSON"))
        .collect()
}

/// `formal properties --list` judges nothing and admits no tool: it names
/// the declaration of the documents, the machine's own unit and each
/// guarantee, each with its key (docs/adr/0230, D6). `--unit` of the
/// declaration alone writes the module and judges nothing; of a guarantee,
/// it asks for TLC; of no unit, it is refused by name. Turns red if a list
/// admits a tool or names a unit otherwise than `--unit` takes it, the
/// declaration alone asks for a tool, or an unknown unit is judged.
#[test]
fn a_list_of_properties_judges_nothing_and_a_unit_named_is_judged_alone() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let properties = properties_fixture("turnstile_properties.scxml");
    let exploration = properties_fixture("turnstile_exploration.scxml");
    let lines = properties_list(&properties, &exploration);
    let units: Vec<&str> = lines
        .iter()
        .map(|line| line["unit"].as_str().expect("a unit"))
        .collect();
    let module = units
        .get(1)
        .and_then(|unit| unit.strip_suffix("/machine"))
        .expect("the machine's unit second");
    let mut expected = vec![
        "turnstile_properties.scxml/declaration".to_string(),
        format!("{module}/machine"),
    ];
    expected.extend((1..=5).map(|n| format!("{module}/TURN-{n}")));
    assert_eq!(units, expected);
    for line in &lines {
        assert_eq!(line["scheme"], "sce-formal-unit-key.1", "{line}");
        assert_eq!(line["key"].as_str().map(str::len), Some(64), "{line}");
    }
    let unit = |name: &str| {
        formal(
            &[
                "properties",
                "--properties",
                shown(&properties),
                "--exploration",
                shown(&exploration),
                "--unit",
                name,
            ],
            &missing,
        )
    };
    let (status, stdout, record) = unit("turnstile_properties.scxml/declaration");
    assert_eq!(status, Some(0), "{record:?}");
    assert_eq!(stdout.trim_end(), "every property is written as declared");

    let (status, _, record) = unit(&format!("{module}/TURN-4"));
    assert_eq!(
        status,
        Some(15),
        "a guarantee named asks for TLC: {record:?}"
    );
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/tool-unavailable", "{record}");

    let gone = format!("{module}/TURN-9");
    let (status, _, record) = unit(&gone);
    assert_eq!(status, Some(1), "{record:?}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|message| message.contains(&gone)),
        "{record}"
    );
}

/// What `--list`, `--unit` and `--stored` of `formal properties` take no part
/// of is refused as `cli/usage` before anything is read (docs/adr/0230), and
/// a list or a unit of a deployment of machines is refused by name as
/// `formal/declaration`, as its record is. Turns red if any of these is
/// taken.
#[test]
fn a_list_and_a_unit_of_properties_refuse_what_they_take_no_part_of() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let properties = properties_fixture("turnstile_properties.scxml");
    let exploration = properties_fixture("turnstile_exploration.scxml");
    let nowhere = repo_root().join("target/no-such-properties-output");
    let at = shown(&nowhere);
    for asked in [
        vec!["--list", "--unit", "Props/TURN-1"],
        vec!["--list", "--coverage"],
        vec!["--list", "--stored"],
        vec!["--list", "--parse"],
        vec!["--list", "--record", at],
        vec!["--list", "--recorded", at],
        vec!["--list", "--scenarios", at],
        vec!["--unit", "Props/TURN-1", "--record", at],
        vec!["--unit", "Props/TURN-1", "--recorded", at],
        vec!["--unit", "Props/TURN-1", "--parse"],
        vec!["--stored", "--parse"],
        vec!["--stored", "--recorded", at],
    ] {
        let mut args = vec![
            "properties",
            "--properties",
            shown(&properties),
            "--exploration",
            shown(&exploration),
        ];
        args.extend(&asked);
        let (status, stdout, record) = formal(&args, &missing);
        assert_eq!(status, Some(20), "{asked:?}: {record:?}");
        assert_eq!(stdout, "", "{asked:?}");
        let record = record.expect("a diagnostic record");
        assert_eq!(record["code"], "cli/usage", "{asked:?}: {record}");
    }
    let deployment = properties_fixture("guard_properties.scxml");
    let composed = properties_fixture("guard_composed_exploration.scxml");
    for asked in [
        vec!["--list"],
        vec!["--unit", "guard_properties.scxml/declaration"],
    ] {
        let mut args = vec![
            "properties",
            "--properties",
            shown(&deployment),
            "--exploration",
            shown(&composed),
        ];
        args.extend(&asked);
        let (status, _, record) = formal(&args, &missing);
        assert_eq!(status, Some(1), "{asked:?}: {record:?}");
        let record = record.expect("a diagnostic record");
        assert_eq!(record["code"], "formal/declaration", "{asked:?}: {record}");
        assert!(
            record["message"]
                .as_str()
                .is_some_and(|message| message.contains(asked[0])),
            "{record}"
        );
    }
}

/// A copy of each file of the properties fixtures whose name starts with one
/// of `prefixes`, in a directory of its own named by `name`.
fn properties_copy(name: &str, prefixes: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sce-formal-properties-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let fixtures = repo_root().join("sce-build/tests/fixtures/formal_properties");
    for entry in std::fs::read_dir(&fixtures).expect("the fixtures") {
        let path = entry.expect("an entry").path();
        let file = path
            .file_name()
            .expect("a file name")
            .to_string_lossy()
            .into_owned();
        if prefixes.iter().any(|prefix| file.starts_with(prefix)) {
            std::fs::copy(&path, dir.join(&file)).expect("copied");
        }
    }
    dir
}

/// Write `file` in `dir` with `from` replaced once by `to`.
fn rewrite(dir: &Path, file: &str, from: &str, to: &str) {
    let path = dir.join(file);
    let text = std::fs::read_to_string(&path).expect("the file");
    assert!(text.contains(from), "{file} holds {from:?}");
    std::fs::write(&path, text.replacen(from, to, 1)).expect("written");
}

/// What a judgement with the store of runs under `store` said of each run:
/// each line that names a run of TLC and ends `: judged` or says where it
/// was read from, as (the line, whether it was read from the store).
struct Runs(Vec<(String, bool)>);

impl Runs {
    fn judged(&self) -> Vec<&str> {
        self.0
            .iter()
            .filter(|(_, read)| !read)
            .map(|(line, _)| line.as_str())
            .collect()
    }

    fn read(&self) -> Vec<&str> {
        self.0
            .iter()
            .filter(|(_, read)| *read)
            .map(|(line, _)| line.as_str())
            .collect()
    }
}

/// Judge the properties `properties` in `dir` under `exploration` with one
/// worker and the store of runs under `store` (`--stored`), and answer what
/// was said of each run and every other line of the answer.
fn stored_judgement(
    dir: &Path,
    (properties, exploration): (&str, &str),
    store: &Path,
) -> (Runs, Vec<String>) {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args([
            "formal",
            "properties",
            "--properties",
            shown(&dir.join(properties)),
            "--exploration",
            shown(&dir.join(exploration)),
            "--workers",
            "1",
            "--stored",
        ])
        .env("SCE_DISCHARGE_CACHE", store)
        .output()
        .expect("sce-codegen runs");
    let stdout = String::from_utf8_lossy(&ran.stdout).into_owned();
    assert_eq!(
        ran.status.code(),
        Some(0),
        "{stdout}\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let mut runs = Vec::new();
    let mut said = Vec::new();
    for line in stdout.lines() {
        if !line.starts_with("TLC run ") {
            said.push(line.to_string());
        } else if line.ends_with(": judged") {
            runs.push((line.to_string(), false));
        } else {
            let key = line
                .rsplit_once(": read from the store under ")
                .map(|(_, key)| key)
                .unwrap_or_else(|| panic!("a run judged or read: {line}"));
            assert_eq!(key.len(), 64, "{line}");
            runs.push((line.to_string(), true));
        }
    }
    assert!(!runs.is_empty(), "every run is said: {stdout}");
    (Runs(runs), said)
}

/// docs/adr/0230: the turnstile's properties judged twice with `--stored`
/// and nothing changed: the second judgement reads every run from the store
/// and says so of each, and says what the first said of every guarantee.
/// Then TURN-4 written otherwise but alike: only the runs that read it are
/// judged again; then the bound of the search moved, which every run reads:
/// every run is judged again. Turns red if a run whose inputs did not move is
/// judged again, one whose inputs moved is read from the store, or a verdict
/// read from the store is said otherwise than the run said it.
#[test]
#[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
fn a_judgement_asked_again_reads_each_run_whose_key_did_not_move() {
    let dir = properties_copy(
        "stored-turnstile",
        &[
            "turnstile.scxml",
            "turnstile_properties.scxml",
            "turnstile_exploration.scxml",
            "since_coin.scxml",
        ],
    );
    let store = dir.join("store");
    let documents = ("turnstile_properties.scxml", "turnstile_exploration.scxml");
    let (first, said) = stored_judgement(&dir, documents, &store);
    assert!(first.read().is_empty(), "an empty store holds no run");
    let (second, said_again) = stored_judgement(&dir, documents, &store);
    assert!(second.judged().is_empty(), "{:?}", second.judged());
    assert_eq!(second.0.len(), first.0.len());
    assert_eq!(said_again, said, "a run read says what the run made said");

    rewrite(
        &dir,
        "turnstile_properties.scxml",
        r#"req="TURN-4" cond="In('locked')""#,
        r#"req="TURN-4" cond="!In('unlocked')""#,
    );
    let (third, _) = stored_judgement(&dir, documents, &store);
    let judged = third.judged();
    assert!(!judged.is_empty(), "the runs that read TURN-4 are judged");
    for line in &judged {
        assert!(
            line.contains("TURN-4") || line.contains("Guarantee4"),
            "a run that does not read TURN-4 is judged: {line}"
        );
    }
    assert!(!third.read().is_empty(), "every other run is read");

    rewrite(
        &dir,
        "turnstile_exploration.scxml",
        r#"most="4""#,
        r#"most="3""#,
    );
    let (fourth, _) = stored_judgement(&dir, documents, &store);
    assert!(fourth.read().is_empty(), "{:?}", fourth.read());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The guarantee of the gate of the guard fixtures as its document writes it.
const GATE_KEPT: &str = r#"cond="!sent('#post', 'post.revoke')""#;

/// The same guarantee written with parentheses the condition's tree does not
/// keep: the module is written alike.
const GATE_KEPT_PARENTHESISED: &str = r#"cond="!(sent('#post', 'post.revoke'))""#;

/// The same guarantee written as a conjunction of itself: alike in what it
/// says, and another tree, so another statement in the module.
const GATE_KEPT_TWICE: &str =
    r#"cond="!sent('#post', 'post.revoke') &amp;&amp; !sent('#post', 'post.revoke')""#;

/// The key of each unit of the judgement of the gate of the guard fixtures
/// in `dir`, judged as a machine of its own, by its name.
fn gate_keys(dir: &Path) -> std::collections::BTreeMap<String, String> {
    properties_list(
        &dir.join("guard_gate_properties.scxml"),
        &dir.join("guard_gate_exploration.scxml"),
    )
    .into_iter()
    .map(|line| {
        (
            line["unit"].as_str().expect("a unit").to_string(),
            line["key"].as_str().expect("a key").to_string(),
        )
    })
    .collect()
}

/// docs/adr/0230, D3: a key is of the module a condition is written as, not
/// of the condition's spelling. Parentheses the condition's tree does not
/// keep move the key of the declaration alone, whose inputs are the
/// documents; the guarantee written as another tree that says the same moves
/// its own unit's key too, and no other's. Turns red if a unit's key holds the
/// document's text in place of the module its runs read, or the module stops
/// writing a guarantee by its tree.
#[test]
fn a_condition_keyed_by_its_tree_and_not_its_spelling() {
    let dir = properties_copy("keyed-guard", &["guard_"]);
    let before = gate_keys(&dir);
    let declaration = "guard_gate_properties.scxml/declaration".to_string();
    let moved =
        |after: &std::collections::BTreeMap<String, String>| -> std::collections::BTreeSet<String> {
            assert_eq!(
                before.keys().collect::<Vec<_>>(),
                after.keys().collect::<Vec<_>>()
            );
            before
                .iter()
                .filter(|(unit, key)| after[*unit] != **key)
                .map(|(unit, _)| unit.clone())
                .collect()
        };
    let kept = before
        .keys()
        .find(|unit| unit.ends_with("/GATE-1"))
        .expect("the gate's guarantee is a unit")
        .clone();
    rewrite(
        &dir,
        "guard_gate_properties.scxml",
        GATE_KEPT,
        GATE_KEPT_PARENTHESISED,
    );
    assert_eq!(
        moved(&gate_keys(&dir)),
        std::collections::BTreeSet::from([declaration.clone()])
    );
    rewrite(
        &dir,
        "guard_gate_properties.scxml",
        GATE_KEPT_PARENTHESISED,
        GATE_KEPT_TWICE,
    );
    assert_eq!(
        moved(&gate_keys(&dir)),
        std::collections::BTreeSet::from([kept, declaration])
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// docs/adr/0230, D3 and D8: a deployment judged by composition with
/// `--stored`, then again with the gate's contract written as another tree
/// that says the same (`a_condition_keyed_by_its_tree_and_not_its_spelling`):
/// the post's runs are read from the store, each named by its member; of the
/// gate's, the runs that read its guarantee are judged again and those that
/// read no guarantee are read, since a run is keyed by the definitions it
/// names. Turns red if a member whose documents did not move is judged again,
/// a run that reads the moved guarantee is read, or a run that reads none is
/// judged again.
#[test]
#[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
fn a_deployment_judges_again_the_member_that_moved_alone() {
    let dir = properties_copy("stored-guard", &["guard_"]);
    let store = dir.join("store");
    let documents = ("guard_properties.scxml", "guard_composed_exploration.scxml");
    let (first, _) = stored_judgement(&dir, documents, &store);
    assert!(first.read().is_empty(), "an empty store holds no run");
    rewrite(
        &dir,
        "guard_gate_properties.scxml",
        GATE_KEPT,
        GATE_KEPT_TWICE,
    );
    let (second, _) = stored_judgement(&dir, documents, &store);
    let of = |runs: &[&str], member: &str| -> usize {
        let named = format!(", {member}");
        runs.iter()
            .filter(|line| line.contains("member ") && line.contains(&named))
            .count()
    };
    assert_eq!(of(&second.judged(), "post"), 0, "{:?}", second.judged());
    assert!(of(&second.read(), "post") > 0, "{:?}", second.read());
    let guarantee = |runs: &[&str], reads: bool| -> usize {
        runs.iter()
            .filter(|line| line.contains(", gate, ") && line.contains("Guarantee") == reads)
            .count()
    };
    assert!(
        guarantee(&second.judged(), true) > 0,
        "{:?}",
        second.judged()
    );
    assert_eq!(
        guarantee(&second.judged(), false),
        0,
        "{:?}",
        second.judged()
    );
    assert_eq!(guarantee(&second.read(), true), 0, "{:?}", second.read());
    assert!(guarantee(&second.read(), false) > 0, "{:?}", second.read());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A module the judge writes that SANY refuses is found by `--parse`, though
/// SANY ends 0 on it (docs/adr/0115, D15): the properties module of the
/// refinement's fixture, as the judge writes it, is read; the same module as
/// a generation would write it that defines `Refines` twice, a semantic
/// error, is refused by name and is `formal/verdict`. Two modules are read:
/// the properties module, and the module that carries the checks of its
/// states the one graph decides (the most events from outside among them),
/// which extends it (docs/adr/0115, D15, "One search for many checks").
/// Turns red if a module is judged by SANY's status alone, or a module the
/// runs name is not among the modules read. The gate formal-parse runs it by
/// name with
/// `--ignored`, where the pinned tools are (`ignored_tests` in its registry
/// entry).
#[test]
#[ignore = "needs the pinned Java, TLC and Apalache: sce-codegen formal install"]
fn a_generation_that_defines_refines_twice_is_refused_by_sany() {
    use sce_build::formal::{models, properties, tlc, verdicts, FormalError};

    let documents = properties::read(
        &properties_fixture("turnstile_refines_properties.scxml"),
        &properties_fixture("turnstile_exploration.scxml"),
        sce_build::formal::document_model::Reading::default(),
    )
    .expect("the fixture reads");
    let mut written = properties::write(&documents).expect("a module");
    let resources = tlc::Resources {
        workers: std::num::NonZeroUsize::new(2).expect("two"),
        memory: tlc::Memory::of_total(2048),
    };
    let parse = |written: &properties::PropertiesModule| {
        let mut lines: Vec<String> = Vec::new();
        let mut out = |line: &str| lines.push(line.to_string());
        let mut detail = |_: &str| {};
        let parsed = verdicts::parse_written(
            written,
            resources,
            &mut models::Report {
                out: &mut out,
                detail: &mut detail,
            },
        )
        .expect("the pinned tools read the modules");
        (parsed, lines)
    };

    let (parsed, lines) = parse(&written);
    assert_eq!(parsed.read, 2, "{lines:?}");
    assert_eq!(parsed.refused, Vec::<String>::new(), "{lines:?}");
    assert!(parsed.failure("refines").is_none());

    let refines = "Refines == P!Spec\n";
    assert_eq!(written.text.matches(refines).count(), 1, "{}", written.text);
    written.text = written
        .text
        .replacen(refines, &format!("{refines}{refines}"), 1);
    let (parsed, lines) = parse(&written);
    assert_eq!(parsed.read, 2, "{lines:?}");
    let refused = parsed
        .refused
        .iter()
        .find(|refused| {
            refused.starts_with(&format!(
                "{}.tla: SANY refused it, ending 0: ",
                written.module
            ))
        })
        .unwrap_or_else(|| panic!("the properties module is refused: {lines:?}"));
    assert!(refused.contains("Refines"), "{refused}");
    assert!(
        matches!(
            parsed.failure("refines"),
            Some(FormalError::Verdict { runs: 2, failures, .. }) if failures == parsed.refused
        ),
        "{lines:?}"
    );
}

/// docs/adr/0115, D15, "Labelled by the alias": the pinned Apalache's type
/// checker types Values.tla, whose strict folds give their step an operator
/// of its own with its type, and refuses the same step written as a
/// `LAMBDA`, which it cannot type: nothing in the step says whether what
/// `EXCEPT` replaces a field of is a record or a function (`Annotation
/// required`, a status of 120). Values.tla is staged as every run stages
/// the semantics, and Snowcat types every definition of a module it reads,
/// used or not. Turns red if Values.tla holds a definition the pinned
/// Apalache cannot type, which every symbolic run over the semantics would
/// end with status 120 for, or if a refusal of the type checker is read as a
/// module typed. The gate formal-parse runs it by name with `--ignored`,
/// where the pinned tools are (`ignored_tests` in its registry entry).
#[test]
#[ignore = "needs the pinned Java and Apalache: sce-codegen formal install"]
fn apalache_types_the_values_and_refuses_a_fold_step_it_cannot_type() {
    use sce_build::formal::{apalache, tlc, toolchain};

    let pins = toolchain::pinned();
    let tool = toolchain::admitted_apalache(&pins.apalache).expect("the pinned Apalache");
    let java_home = toolchain::admitted_java(&pins.java).expect("the pinned Java runtime");
    let tools = apalache::Tools {
        tool: &tool,
        java_home: &java_home,
    };
    let sources = tempfile::tempdir().expect("a directory");
    let typed = |module: &str, text: &str| {
        apalache::typecheck(
            tools,
            tlc::Memory::of_total(2048),
            sources.path(),
            &[(format!("{module}.tla"), text.to_string())],
            module,
        )
        .expect("the pinned Apalache runs")
    };

    let values = typed(
        "TypedValues",
        "---- MODULE TypedValues ----\nEXTENDS Values\n====\n",
    );
    assert_eq!(
        apalache::typecheck_judged(&values),
        None,
        "{}",
        values.output
    );

    let untyped = typed(
        "UntypedFoldStep",
        "---- MODULE UntypedFoldStep ----\n\
         EXTENDS Integers, Iteration\n\
         \n\
         \\* @type: ((a, Int) => a, Int, a) => a;\n\
         UntypedRepeat(Step(_, _), n, start) ==\n    \
         FoldUpTo(LAMBDA held, pass: [held EXCEPT !.value = Step(@, pass)],\n             \
         n, [value |-> start]).value\n\
         ====\n",
    );
    assert_eq!(untyped.status, apalache::TYPE_ERROR, "{}", untyped.output);
    let why = apalache::typecheck_judged(&untyped).expect("refused");
    assert!(why.contains("[UntypedFoldStep.tla:"), "{why}");
}

/// An assumption about the machine itself would excuse the machine of anything:
/// it is refused by its name before any search (docs/adr/0115, D15).
#[test]
fn an_assumption_about_the_machine_itself_is_refused_by_name_with_exit_1() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let properties = properties_fixture("turnstile_assumes_itself_properties.scxml");
    let exploration = properties_fixture("turnstile_exploration.scxml");
    let (status, _, record) = formal(
        &[
            "properties",
            "--properties",
            shown(&properties),
            "--exploration",
            shown(&exploration),
        ],
        &missing,
    );
    assert_eq!(status, Some(1));
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/property-refused", "{record}");
    let message = record["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("`SELF-1` (<sce:always>): an assumption about the machine itself"),
        "{record}"
    );
}

/// A machine is judged as the deployment `--deploy` names places it, and a
/// record names the documents a judgement is of and no deployment: beside
/// `--deploy` each of `--record` and `--recorded` is refused by name before
/// any tool is admitted, where a record made of the placed machine would else
/// be read back as the judgement of the machine as written. With no record
/// asked the judge reads the machine as each deployment of the fixture places
/// it and goes on to its tool, which is not there. Turns red if the refusal
/// in the arm of `formal properties` is taken away, if the command stops
/// taking the flag (clap's refusal is `cli/usage`), or if a deployment of the
/// fixture stops placing the machine (`document_model::placed` refuses it).
#[test]
fn a_record_of_a_machine_judged_as_deployed_is_refused_by_name_with_exit_1() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let properties = properties_fixture("volley_properties.scxml");
    let exploration = properties_fixture("volley_exploration.scxml");
    let record = repo_root().join("target/no-such-record.json");
    let judged_under = |deployment: &str, asked: &[&str]| {
        let deployment = properties_fixture(deployment);
        let mut args = vec![
            "properties",
            "--properties",
            shown(&properties),
            "--exploration",
            shown(&exploration),
            "--deploy",
            shown(&deployment),
        ];
        args.extend_from_slice(asked);
        formal(&args, &missing)
    };
    for option in ["--record", "--recorded"] {
        let (status, _, refused) = judged_under("volley_deploy.yaml", &[option, shown(&record)]);
        assert_eq!(status, Some(1), "{option}");
        let refused = refused.expect("a diagnostic record");
        assert_eq!(refused["code"], "formal/declaration", "{refused}");
        let message = refused["message"].as_str().unwrap_or_default();
        assert!(
            message.contains("places it (`--deploy`)")
                && message.contains(&format!("and {option} is of a record")),
            "{refused}"
        );
    }
    for deployment in ["volley_deploy.yaml", "volley_tight_deploy.yaml"] {
        let (status, _, unavailable) = judged_under(deployment, &[]);
        assert_eq!(status, Some(15), "{deployment}: {unavailable:?}");
        let unavailable = unavailable.expect("a diagnostic record");
        assert_eq!(
            unavailable["code"], "formal/tool-unavailable",
            "{unavailable}"
        );
    }
}

/// A recorded judgement is reported for the documents and the judge it was
/// made of, and is none for any other: a verdict of another digest is not read
/// (docs/adr/0115, D15). Neither needs TLC.
#[test]
fn a_recorded_judgement_is_read_only_of_what_it_judged() {
    use sce_build::formal::verdicts::{
        Digests, Judgement, PropertyVerdict, Verdict, RECORD, VERSION,
    };

    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let properties = properties_fixture("turnstile_properties.scxml");
    let exploration = properties_fixture("turnstile_exploration.scxml");
    let documents = sce_build::formal::properties::read(
        &properties,
        &exploration,
        sce_build::formal::document_model::Reading::default(),
    )
    .expect("the fixture reads");
    let within = Verdict::HoldsWithin {
        bounds: vec!["the most events from outside (4)".to_string()],
    };
    let judgement = |digests: Digests| Judgement {
        record: RECORD.to_string(),
        v: VERSION,
        generator: sce_build::PROGRAM_SOURCE_DIGEST.to_string(),
        digests,
        macrosteps: within.clone(),
        settles: None,
        capacities: None,
        not_discharged: vec!["ENV-1".to_string()],
        verdicts: [
            ("TURN-1", "always"),
            ("TURN-2", "step"),
            ("TURN-3", "leads-to"),
            ("TURN-4", "recurs"),
            ("TURN-5", "possible"),
        ]
        .into_iter()
        .map(|(req, form)| PropertyVerdict {
            req: req.to_string(),
            form: form.to_string(),
            verdict: within.clone(),
            witness: None,
        })
        .collect(),
        invariants: Vec::new(),
        coverage: None,
        unexplored_members: Vec::new(),
    };
    let dir =
        std::env::temp_dir().join(format!("sce-formal-properties-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let current = Digests::of(sce_build::PROGRAM_SOURCE_DIGEST, &documents);
    let recorded = dir.join("current.json");
    std::fs::write(&recorded, judgement(current.clone()).to_text()).expect("written");
    let other = dir.join("other.json");
    let moved = Digests {
        machine: "0".repeat(64),
        ..current
    };
    std::fs::write(&other, judgement(moved).to_text()).expect("written");
    let run = |record: &Path| {
        formal(
            &[
                "properties",
                "--properties",
                shown(&properties),
                "--exploration",
                shown(&exploration),
                "--recorded",
                shown(record),
            ],
            &missing,
        )
    };
    let (status, stdout, _) = run(&recorded);
    let (other_status, _, other_record) = run(&other);
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(status, Some(0), "{stdout}");
    for line in [
        "TURN-1 (<sce:always>): holds within: the most events from outside (4) reached",
        "assumed and not discharged: ENV-1",
        "every property holds as judged",
    ] {
        assert!(
            stdout.lines().any(|l| l == line),
            "missing {line:?} in\n{stdout}"
        );
    }
    assert_eq!(other_status, Some(1));
    let other_record = other_record.expect("a diagnostic record");
    assert_eq!(other_record["code"], "formal/declaration", "{other_record}");
    assert!(
        other_record["message"]
            .as_str()
            .is_some_and(|m| m.contains("a verdict of another digest is none")),
        "{other_record}"
    );
}

/// Run `sce-codegen --error-format=json model ...`, and answer its status, the
/// module it wrote and its one diagnostic record.
fn model(args: &[&str]) -> (Option<i32>, String, Option<serde_json::Value>) {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--error-format=json")
        .arg("model")
        .args(args)
        .output()
        .expect("sce-codegen runs");
    let stdout = String::from_utf8_lossy(&ran.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&ran.stderr);
    let record = stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|value| value.get("code").is_some());
    (ran.status.code(), stdout, record)
}

/// `sce-codegen model --features` writes the model of the variant the
/// features select, as `generate --features` generates it (ADR 0057 §6), and
/// a document with feature conditions has no model without them, refused
/// naming the features they name. The tables are the flat module's, which
/// `--flat` writes; the module written without it extends that one. Turns
/// red if the selection is not given the projection (the transition only
/// `alarm` keeps would be in both models or in neither), if the module
/// stops extending its flat module, or if the refusal loses what there is to
/// choose.
#[test]
fn the_model_of_a_variant_is_written_with_the_features_that_select_it() {
    let door = properties_fixture("door.scxml");
    let tamper = r#"{<<"tamper">>}"#;
    let (status, alarmed, record) = model(&[shown(&door), "--features=alarm", "--flat"]);
    assert_eq!(status, Some(0), "{record:?}");
    assert!(alarmed.contains(tamper), "{alarmed}");
    let (status, module, record) = model(&[shown(&door), "--features=alarm"]);
    assert_eq!(status, Some(0), "{record:?}");
    assert!(
        module
            .lines()
            .any(|line| line.starts_with("EXTENDS ") && line.ends_with("Flat")),
        "{module}"
    );
    let (status, plain, record) = model(&[shown(&door), "--features=", "--flat"]);
    assert_eq!(status, Some(0), "{record:?}");
    assert!(plain.contains("---- MODULE"), "{plain}");
    assert!(!plain.contains(tamper), "{plain}");
    let (status, written, record) = model(&[shown(&door)]);
    assert_eq!(status, Some(7), "{written}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/no-translation", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|m| m.contains("`door_features` (ADR 0057), naming `alarm`:")),
        "{record}"
    );
    let (status, _, record) = model(&[shown(&door), "--features=siren"]);
    assert_eq!(status, Some(3), "{record:?}");
    let record = record.expect("a diagnostic record");
    assert_eq!(
        record["code"], "validation/feature-selection-undeclared",
        "{record}"
    );
}

/// `sce-codegen model --timed` writes the document's timed module, which
/// extends the module written without a flag and puts the digital clock
/// beside its flat module's steps (docs/adr/0115, D15). It is one text of the
/// model, so it is refused beside `--flat`. Turns red if `--timed` writes
/// another module, or is taken beside `--flat`.
#[test]
fn the_timed_module_of_a_document_is_written_with_timed() {
    let door = properties_fixture("door.scxml");
    let (status, timed, record) = model(&[shown(&door), "--features=alarm", "--timed"]);
    assert_eq!(status, Some(0), "{record:?}");
    assert!(
        timed
            .lines()
            .next()
            .is_some_and(|head| head.starts_with("---- MODULE ") && head.ends_with("Timed ----")),
        "{timed}"
    );
    assert!(
        timed
            .lines()
            .any(|line| line.starts_with("EXTENDS ") && !line.ends_with("Flat")),
        "{timed}"
    );
    assert!(timed.contains("\nDocClock == INSTANCE Clock\n"), "{timed}");
    let (status, both, _) = model(&[shown(&door), "--features=alarm", "--timed", "--flat"]);
    assert_ne!(status, Some(0), "{both}");
    assert!(both.is_empty(), "{both}");
}

/// `sce-codegen model --houdini` writes the Houdini entry of the document's
/// flat module as JSON (docs/adr/0156, D9): candidates the flat module
/// defines, the actions of its Next, and the bound within which every
/// variable starts a step from any value of its type; the verdict among the
/// candidates only with `--w3c-verdict`, of
/// a document of the W3C corpus, which has the finals it judges. It
/// is one text of the model, so it is refused beside `--flat`. Turns red if
/// the entry names another module or configuration than the flat module's, a
/// candidate the flat module does not define, or the verdict unasked.
#[test]
fn the_houdini_entry_of_a_flat_module_is_written_with_houdini() {
    let door = properties_fixture("door.scxml");
    let (status, written, record) = model(&[shown(&door), "--features=alarm", "--houdini"]);
    assert_eq!(status, Some(0), "{record:?}");
    let entry: sce_build::formal::houdini::Houdini =
        serde_json::from_str(&written).expect("an entry");
    let module = entry.module.clone().expect("the flat module");
    assert!(module.ends_with("Flat"), "{written}");
    assert_eq!(entry.config, format!("{module}.cfg"));
    assert!(entry.types.is_none(), "{written}");
    assert!(entry.gen.is_some_and(|bound| bound >= 1), "{written}");
    let actions: Vec<&str> = entry.actions.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        actions,
        [
            "Start",
            "Macrostep",
            "External",
            "Stop",
            "Call",
            "Due",
            "Arrive",
            "Complete"
        ]
    );
    assert!(
        !entry.candidates.iter().any(|c| c == "NeverFails"),
        "{written}"
    );
    assert!(
        entry.subset.is_none() && entry.needed.is_empty(),
        "{written}"
    );
    let (status, flat, record) = model(&[shown(&door), "--features=alarm", "--flat"]);
    assert_eq!(status, Some(0), "{record:?}");
    assert!(
        flat.contains(&format!("---- MODULE {module} ----")),
        "{flat}"
    );
    for candidate in &entry.candidates {
        assert!(flat.contains(&format!("\n{candidate} ==")), "{candidate}");
    }
    // The verdict is of a document of the W3C corpus, whose top-level finals
    // are `pass` and `fail`: the one docs/formal models as W3CTest388.
    let w3c = repo_root().join("resources/388/test388.scxml");
    let (status, verdict, record) = model(&[
        shown(&w3c),
        "--module",
        "W3CTest388",
        "--houdini",
        "--w3c-verdict",
    ]);
    assert_eq!(status, Some(0), "{record:?}");
    let judged: sce_build::formal::houdini::Houdini =
        serde_json::from_str(&verdict).expect("an entry");
    assert_eq!(
        judged.module.as_deref(),
        Some("W3CTest388Flat"),
        "{verdict}"
    );
    assert_eq!(judged.config, "W3CTest388Flat.cfg", "{verdict}");
    assert_eq!(
        judged.candidates.last().map(String::as_str),
        Some("NeverFails"),
        "{verdict}"
    );
    let (status, both, _) = model(&[shown(&door), "--features=alarm", "--houdini", "--flat"]);
    assert_ne!(status, Some(0), "{both}");
    assert!(both.is_empty(), "{both}");
}

/// The properties judge refuses an exploration that names no variant of a
/// machine written against a feature model before it admits any tool
/// (docs/adr/0115, D15), naming the features the machine's conditions name.
#[test]
fn an_exploration_that_names_no_variant_is_refused_with_exit_1() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let properties = properties_fixture("door_properties.scxml");
    let exploration = properties_fixture("door_unselected_exploration.scxml");
    let (status, _, record) = formal(
        &[
            "properties",
            "--properties",
            shown(&properties),
            "--exploration",
            shown(&exploration),
        ],
        &missing,
    );
    assert_eq!(status, Some(1), "the declaration is judged before any tool");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|m| m.contains("whose conditions name `alarm`")),
        "{record}"
    );
}

/// A refinement whose declaration does not match its promise is refused by the
/// name at fault before any tool is admitted (docs/adr/0156, D6): a variable of
/// the promise no map gives, a map of a name the promise does not declare, and
/// a prophecy a map reads that no element declares.
#[test]
fn a_refinement_declared_otherwise_than_its_promise_is_refused_by_name_with_exit_1() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let exploration = properties_fixture("turnstile_exploration.scxml");
    for (fixture, named) in [
        (
            "turnstile_unmapped_refines_properties.scxml",
            "the variable `paid` of the promise TurnstileService",
        ),
        (
            "turnstile_unknown_refines_properties.scxml",
            "<sce:map name=\"shut\"> names no constant or variable",
        ),
        (
            "turnstile_unprophesied_refines_properties.scxml",
            "reads the prophecy `opening`, which no <sce:prophecy> declares",
        ),
    ] {
        let properties = properties_fixture(fixture);
        let (status, _, record) = formal(
            &[
                "properties",
                "--properties",
                shown(&properties),
                "--exploration",
                shown(&exploration),
            ],
            &missing,
        );
        assert_eq!(status, Some(1), "{fixture}: judged before any tool");
        let record = record.expect("a diagnostic record");
        assert_eq!(record["code"], "formal/declaration", "{fixture}: {record}");
        assert!(
            record["message"]
                .as_str()
                .is_some_and(|m| m.contains(named)),
            "{fixture}: {record}"
        );
    }
}

fn theorems_fixture() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/formal_theorems/formal")
}

/// A copy of the theorems fixture in a directory of its own named by
/// `name`, each edit `(file, from, to)` made once in the file it names;
/// the copy's manifest.
fn theorems_copy(name: &str, edits: &[(&str, &str, &str)]) -> PathBuf {
    fixture_copy(&theorems_fixture(), &format!("theorems-{name}"), edits)
}

/// A copy of the fixture directory `fixture` in a directory of its own named
/// by `name`, each edit `(file, from, to)` made once in the file it names;
/// the copy's manifest.
fn fixture_copy(fixture: &Path, name: &str, edits: &[(&str, &str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sce-formal-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let mut made = 0;
    for entry in std::fs::read_dir(fixture).expect("the fixture") {
        let path = entry.expect("an entry").path();
        let file = path
            .file_name()
            .expect("a file name")
            .to_string_lossy()
            .into_owned();
        let mut text = std::fs::read_to_string(&path).expect("the fixture's file");
        for (in_file, from, to) in edits {
            if *in_file == file {
                assert!(text.contains(from), "{file} holds {from:?}");
                text = text.replacen(from, to, 1);
                made += 1;
            }
        }
        std::fs::write(dir.join(&file), text).expect("written");
    }
    assert_eq!(made, edits.len(), "every edit names a file of the fixture");
    dir.join("models.json")
}

/// An empty directory that stands for a home with no tool installed.
fn empty_home(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!(
        "sce-formal-theorems-home-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("a directory");
    home
}

/// A run of the judge of theorems: its status, what it printed on each
/// stream, and its one diagnostic record.
struct Judged {
    status: Option<i32>,
    stdout: String,
    stderr: String,
    record: Option<serde_json::Value>,
}

impl Judged {
    /// Hold a run to having failed with `status` and `code`, run with
    /// `--error-format=json`: nothing on its standard output and its records
    /// alone on its standard error (`SCE_ERROR_CONTRACT.md` §10.2), the record
    /// saying `said`.
    fn refused(&self, status: i32, code: &str, said: &str) {
        assert_eq!(self.status, Some(status), "{}{}", self.stdout, self.stderr);
        assert_eq!(self.stdout, "", "a failure writes nothing on stdout");
        for line in self.stderr.lines() {
            assert!(
                serde_json::from_str::<serde_json::Value>(line).is_ok(),
                "stderr carries records alone: {line:?}"
            );
        }
        let record = self.record.as_ref().expect("a diagnostic record");
        assert_eq!(record["code"], code, "{record}");
        assert!(
            record["message"].as_str().is_some_and(|m| m.contains(said)),
            "{record}"
        );
    }
}

/// Run `sce-codegen --error-format=json formal theorems ...` with `HOME`
/// naming `home` and the discharge cache under it.
fn theorems(args: &[&str], home: &Path) -> Judged {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--error-format=json")
        .arg("formal")
        .arg("theorems")
        .args(args)
        .env("HOME", home)
        .env("SCE_DISCHARGE_CACHE", home.join("discharge"))
        .output()
        .expect("sce-codegen runs");
    let stdout = String::from_utf8_lossy(&ran.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&ran.stderr).into_owned();
    let record = stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|value| value.get("code").is_some());
    Judged {
        status: ran.status.code(),
        stdout,
        stderr,
        record,
    }
}

/// Turns red if the fixture's theorem, or a module its skeleton reads, is
/// not as the tree is, or takes anything on trust.
#[test]
fn the_theorems_fixture_is_declared_whole_and_takes_nothing_on_trust() {
    use sce_build::formal::{models, theorems as declared, tlaps_skeleton};
    let manifest = theorems_fixture().join("models.json");
    let text = std::fs::read_to_string(&manifest).expect("the fixture's manifest");
    let parsed = models::parse(&text).expect("a manifest");
    let formal = theorems_fixture();
    assert_eq!(
        models::declared(
            &parsed,
            &formal,
            &sce_build::formal::imports::Imported::default(),
            models::Records::Read,
        ),
        Vec::<String>::new()
    );
    let library = declared::Library::of(&formal);
    let variables: Vec<Vec<String>> = parsed
        .models
        .iter()
        .map(|model| library.variables_of(&model.module))
        .collect();
    assert_eq!(
        variables,
        [
            vec!["pc".to_string(), "lock".to_string()],
            vec!["state".to_string(), "sent".to_string(), "busy".to_string()]
        ]
    );
    for (model, variables) in parsed.models.iter().zip(&variables) {
        assert_eq!(model.theorems.len(), 1, "{}", model.module);
        let definitions = tlaps_skeleton::Definitions::of(&library, &model.module);
        for theorem in &model.theorems {
            for skeleton in [
                tlaps_skeleton::print(&model.module, theorem, variables, &definitions),
                tlaps_skeleton::print_without(&model.module, theorem, variables, &definitions),
            ] {
                let mut with = library.clone();
                for (name, text) in &skeleton.modules {
                    with.add(name, text);
                }
                assert_eq!(
                    declared::taken_on_trust(theorem, &with),
                    Vec::<String>::new()
                );
            }
        }
    }
}

/// docs/adr/0156, D16: a machine with no written transition has no row a path
/// could take, so its selection comes back empty, and a suite of none is
/// refused by name before any tool is admitted, with nothing written. Turns
/// red if the empty selection is written as a suite, waits on TLC, or leaves
/// through another code.
#[test]
fn the_paths_of_a_machine_with_no_row_are_refused_by_name_with_exit_1() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let properties = properties_fixture("still_properties.scxml");
    let exploration = properties_fixture("still_exploration.scxml");
    let suite = std::env::temp_dir().join(format!("sce-formal-paths-still-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&suite);
    let (status, _, record) = formal(
        &[
            "paths",
            "--properties",
            shown(&properties),
            "--exploration",
            shown(&exploration),
            "--suite",
            shown(&suite),
        ],
        &missing,
    );
    let written = suite.exists();
    let _ = std::fs::remove_dir_all(&suite);
    assert_eq!(status, Some(1), "{record:?}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/no-paths", "{record}");
    assert_eq!(record["spec"], "ADR 0156 D16", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|m| m.contains(sce_build::formal::paths::NO_ROW)),
        "{record}"
    );
    assert!(!written, "a suite of no path is written");
}

/// docs/adr/0156, D16: the paths are chosen by TLC, so with none the chooser
/// says so, chooses nothing and writes no suite. Turns red if a machine with
/// rows is refused as one with none, or a suite is written without a search.
#[test]
fn the_paths_chooser_whose_tool_is_not_there_says_so_with_exit_15() {
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let properties = properties_fixture("turnstile_properties.scxml");
    let exploration = properties_fixture("turnstile_exploration.scxml");
    let suite =
        std::env::temp_dir().join(format!("sce-formal-paths-turnstile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&suite);
    let (status, _, record) = formal(
        &[
            "paths",
            "--properties",
            shown(&properties),
            "--exploration",
            shown(&exploration),
            "--suite",
            shown(&suite),
        ],
        &missing,
    );
    let written = suite.exists();
    let _ = std::fs::remove_dir_all(&suite);
    assert_eq!(
        status,
        Some(15),
        "no TLC is \"could not run\", not a verdict"
    );
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/tool-unavailable", "{record}");
    assert!(!written, "a suite is written with no search");
}

/// docs/adr/0156, D17: the model of a machine's documents reads the
/// semantics, whose values extend Apalache's standard modules, so the
/// properties judge and the paths chooser admit those modules before TLC runs.
/// Under a home that holds no tool, each names Apalache's modules, runs
/// nothing and writes no suite. Turns red if either reaches TLC without them:
/// the paths chooser gave TLC no library, and TLC refused at its first run
/// ("Cannot find source file for module Apalache").
#[test]
fn the_judges_of_a_machines_documents_admit_apalaches_modules_before_tlc() {
    let home = empty_home("admits-apalache");
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let properties = properties_fixture("turnstile_properties.scxml");
    let exploration = properties_fixture("turnstile_exploration.scxml");
    let suite = home.join("suite");
    let documents = [
        "--properties",
        shown(&properties),
        "--exploration",
        shown(&exploration),
    ];
    let judged: Vec<_> = [
        ["properties"].as_slice(),
        ["paths", "--suite", shown(&suite)].as_slice(),
    ]
    .iter()
    .map(|command| {
        let args: Vec<&str> = command.iter().chain(&documents).copied().collect();
        let env = [("HOME", home.as_path()), ("TLA2TOOLS", missing.as_path())];
        (command[0], formal_with(&args, &env))
    })
    .collect();
    let written = suite.exists();
    let _ = std::fs::remove_dir_all(&home);
    for (command, (status, stdout, record)) in judged {
        assert_eq!(status, Some(15), "{command}: {record:?}");
        assert_eq!(stdout, "", "{command}: a failure writes nothing on stdout");
        let record = record.expect("a diagnostic record");
        assert_eq!(
            record["code"], "formal/tool-unavailable",
            "{command}: {record}"
        );
        assert!(
            record["message"]
                .as_str()
                .is_some_and(|m| m.contains("Apalache's standard modules")),
            "{command}: {record}"
        );
    }
    assert!(!written, "a suite is written with no search");
}

/// Turns red if the judge of theorems admits TLAPS before it has judged the
/// declaration, or reads no TLAPS where the pin places it as could not run.
#[test]
fn the_theorems_judge_whose_tlaps_is_not_there_says_so_with_exit_15() {
    let manifest = theorems_copy("unavailable", &[]);
    let home = empty_home("unavailable");
    let ran = theorems(&["--manifest", shown(&manifest), "--record"], &home);
    ran.refused(15, "formal/tool-unavailable", "TLAPS");
}

/// The fixture records no count of obligations (`0`, the place a count is
/// written by `--record`). Turns red if a theorem with no recorded count is
/// judged as if one were recorded, or if the refusal is written on stdout.
#[test]
fn a_theorem_that_records_no_count_is_refused_with_exit_1() {
    let manifest = theorems_copy("no-count", &[]);
    let home = empty_home("no-count");
    theorems(&["--manifest", shown(&manifest)], &home).refused(
        1,
        "formal/declaration",
        "MutexProof: records no count of obligations",
    );
}

/// The edits of the fixture's manifest that declare both its theorems owed
/// (docs/adr/0179, "Amended 2026-12-14: a theorem written and never proved is
/// owed").
const BOTH_OWED: [(&str, &str, &str); 2] = [
    (
        "models.json",
        "\"without\": \"Owner\",",
        "\"without\": \"Owner\", \"owed\": \"its steps\",",
    ),
    (
        "models.json",
        "\"without\": \"Quiet\",",
        "\"without\": \"Quiet\", \"owed\": \"its steps\",",
    ),
];

/// An owed theorem records no count of obligations, and is read with the
/// pinned tools: under a home that holds none, the judge passes the
/// declaration and says it could not run. Turns red if an owed theorem is
/// refused for the count it does not record.
#[test]
fn an_owed_theorem_records_no_count_and_is_read_with_the_pinned_tools() {
    let manifest = theorems_copy("owed", &BOTH_OWED);
    let home = empty_home("owed");
    theorems(&["--manifest", shown(&manifest)], &home).refused(
        15,
        "formal/tool-unavailable",
        "TLAPS",
    );
}

/// Turns red if an owed theorem that records a count of obligations is let
/// past its declaration: a count is recorded only of a theorem a run proved
/// whole, which is owed no more.
#[test]
fn an_owed_theorem_that_records_a_count_is_refused_with_exit_1() {
    let mut edits = BOTH_OWED.to_vec();
    edits.push(("models.json", "\"obligations\": 0", "\"obligations\": 7"));
    let manifest = theorems_copy("owed-count", &edits);
    let home = empty_home("owed-count");
    theorems(&["--manifest", shown(&manifest)], &home).refused(
        1,
        "formal/declaration",
        "MutexProof: is owed and records 7 obligation(s)",
    );
}

/// Turns red if a module a theorem reads takes a formula on trust and the
/// judge does not refuse it, by its file and line, before it admits TLAPS:
/// an `OMITTED` proof, an `AXIOM`, or an `ASSUME` outside the
/// assumptions module; or if the refusal is written on stdout.
#[test]
fn a_proof_taken_on_trust_is_refused_as_unsound_before_tlaps_runs() {
    let end =
        "\nExclusion == \\A p, q \\in Procs : (pc[p] = \"crit\" /\\ pc[q] = \"crit\") => p = q\n";
    for (name, added, finding) in [
        (
            "omitted",
            "THEOREM Free \\notin Procs OMITTED\n",
            ": OMITTED",
        ),
        ("axiom", "AXIOM Free \\notin Procs\n", ": AXIOM"),
        (
            "assume",
            "ASSUME Free \\notin Procs\n",
            ": ASSUME outside the assumptions module MutexAssumptions",
        ),
    ] {
        let edited = format!("{end}{added}");
        let manifest = theorems_copy(name, &[("Mutex.tla", end, edited.as_str())]);
        let home = empty_home(name);
        let ran = theorems(&["--manifest", shown(&manifest), "--record"], &home);
        ran.refused(1, "formal/proof-unsound", "Mutex.tla:");
        ran.refused(1, "formal/proof-unsound", finding);
    }
}

/// Turns red if a theorem that names an action no module defines is judged
/// at all, rather than refused as a declaration before TLAPS is admitted, or
/// if the refusal is written on stdout.
#[test]
fn a_theorem_naming_an_undefined_action_is_refused_with_exit_1() {
    let manifest = theorems_copy(
        "undefined",
        &[(
            "models.json",
            "{\"name\": \"Release\", \"params\"",
            "{\"name\": \"Grab\", \"params\"",
        )],
    );
    let home = empty_home("undefined");
    theorems(&["--manifest", shown(&manifest), "--record"], &home).refused(
        1,
        "formal/declaration",
        "the action Grab is defined by no module the theorem reads",
    );
}

/// Turns red if a theorem whose invariant is defined otherwise than its
/// declaration reads it, the type invariant and then its parts, is judged at
/// all rather than refused as a declaration before TLAPS is admitted
/// (docs/adr/0221, D1), or if a part over a set out of its place is.
#[test]
fn an_invariant_defined_otherwise_than_declared_is_refused_with_exit_1() {
    for (name, edit, said) in [
        (
            "shape",
            (
                "Links.tla",
                "Inv == TypeOK /\\ Busy /\\ \\A k \\in Peers : Quiet(k) /\\ Member(k)",
                "Inv == TypeOK /\\ \\A k \\in Peers : Quiet(k) /\\ Member(k) /\\ Busy",
            ),
            "LinksProof: the invariant Inv is defined otherwise than its declaration reads it, \
             TypeOK /\\ Busy /\\ \\A j \\in Peers : Quiet(j) /\\ Member(j)",
        ),
        (
            "types",
            (
                "Links.tla",
                "TypeOK == TState /\\ TSent /\\ TBusy",
                "TypeOK == TState /\\ TSent",
            ),
            "LinksProof: the type invariant TypeOK is defined otherwise than as the conjunction \
             of its parts, TState /\\ TSent /\\ TBusy",
        ),
        (
            "order",
            (
                "models.json",
                "\"Busy\",\n            {\"name\": \"Quiet\", \"over\": {\"name\": \"j\", \"set\": \"Peers\"}},",
                "{\"name\": \"Quiet\", \"over\": {\"name\": \"j\", \"set\": \"Peers\"}},\n            \"Busy\",",
            ),
            "LinksProof: the part Busy takes no argument and follows a part over Peers",
        ),
    ] {
        let manifest = theorems_copy(&format!("shape-{name}"), &[edit]);
        let home = empty_home(&format!("shape-{name}"));
        theorems(&["--manifest", shown(&manifest), "--record"], &home).refused(
            1,
            "formal/declaration",
            said,
        );
    }
}

/// Turns red if `--emit-skeleton` admits TLAPS, proves anything, does not
/// write every module of the skeleton and of the run without its part, or
/// leaves either directory without a module tlapm reads there: the model's
/// and the semantics as tlapm reads it.
#[test]
fn the_skeleton_is_written_and_nothing_is_proved() {
    use sce_build::formal::iteration;
    let manifest = theorems_copy("emit", &[]);
    let home = empty_home("emit");
    let into = home.join("skeleton");
    let ran = theorems(
        &[
            "--manifest",
            shown(&manifest),
            "--emit-skeleton",
            shown(&into),
        ],
        &home,
    );
    assert_eq!(ran.status, Some(0), "{} {:?}", ran.stderr, ran.record);
    assert!(
        ran.stdout.contains("wrote MutexProof: 4 module(s)"),
        "a pass reports on stdout: {}",
        ran.stdout
    );
    for module in [
        "MutexProofBase",
        "MutexProofStepAcquire",
        "MutexProofStepRelease",
        "MutexProof",
    ] {
        let text = std::fs::read_to_string(into.join(format!("{module}.tla")))
            .unwrap_or_else(|e| panic!("{module}: {e}"));
        assert!(
            text.contains(&format!("---- MODULE {module} ----")),
            "{text}"
        );
        let without = std::fs::read_to_string(
            into.join("MutexProofWithoutOwner")
                .join(format!("{module}.tla")),
        )
        .unwrap_or_else(|e| panic!("{module} without Owner: {e}"));
        assert!(without.contains("InvWithoutOwner"), "{without}");
    }
    for dir in [into.clone(), into.join("MutexProofWithoutOwner")] {
        let staged = |module: &str| {
            std::fs::read_to_string(dir.join(format!("{module}.tla")))
                .unwrap_or_else(|e| panic!("{module} in {}: {e}", dir.display()))
        };
        assert!(staged("Mutex").contains("---- MODULE Mutex ----"));
        assert!(staged("MutexAssumptions").contains("---- MODULE MutexAssumptions ----"));
        assert_eq!(staged(iteration::MODULE), iteration::PROVED);
        assert_eq!(staged(iteration::DEFINED_MODULE), iteration::DEFINED);
    }
    assert!(!home.join("discharge").exists(), "nothing was proved");
}

/// The release of tlapm the pin names, its admitted program, and the
/// directory of its library, which holds `TLAPS.tla`.
fn pinned_tlaps() -> (PathBuf, PathBuf) {
    use sce_build::formal::toolchain;
    let pins = toolchain::pinned();
    let tool = toolchain::admitted_tlaps(&pins.tlaps)
        .expect("the pinned TLAPS: sce-codegen formal install");
    let library = toolchain::tlaps_library(&toolchain::tlaps_place(&pins.tlaps).expect("a home"));
    (tool, library)
}

/// The pinned Java's program and the pinned TLC's jar.
fn pinned_tlc() -> (PathBuf, PathBuf) {
    use sce_build::formal::toolchain;
    let pins = toolchain::pinned();
    let java = toolchain::java_program(
        &toolchain::admitted_java(&pins.java).expect("the pinned Java: sce-codegen formal install"),
    );
    let jar =
        toolchain::admitted_tlc(&pins.tlc).expect("the pinned TLC: sce-codegen formal install");
    (java, jar)
}

/// The fixture's theorem is proved by the pinned TLAPS, its count recorded,
/// and its part needed: the run without it leaves an obligation unproved; a
/// second run reads every module of the whole theorem from the discharge
/// cache. Turns red if the skeleton does not prove the invariant, the run
/// without the part proves it too, or the cache keeps nothing.
#[test]
#[ignore = "needs the pinned TLAPS: sce-codegen formal install"]
fn the_theorems_fixture_is_proved_and_needs_its_part() {
    let _ = pinned_tlaps();
    let manifest = theorems_copy("proved", &[]);
    let cache = empty_home("proved-cache");
    let home = PathBuf::from(std::env::var_os("HOME").expect("a home"));
    let run = |args: &[&str]| {
        let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .arg("formal")
            .arg("theorems")
            .args(args)
            .env("HOME", &home)
            .env("SCE_DISCHARGE_CACHE", &cache)
            .output()
            .expect("sce-codegen runs");
        (
            ran.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&ran.stdout),
                String::from_utf8_lossy(&ran.stderr)
            ),
        )
    };
    let (status, printed) = run(&[
        "--manifest",
        shown(&manifest),
        "--only",
        "Mutex",
        "--record",
    ]);
    assert_eq!(status, Some(0), "{printed}");
    assert!(printed.contains("unproved, as they must be"), "{printed}");
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest).expect("the manifest"))
            .expect("json");
    let count = written["models"][0]["theorems"][0]["obligations"]
        .as_u64()
        .expect("a count");
    assert!(count > 0, "{printed}");

    let (status, printed) = run(&["--manifest", shown(&manifest), "--only", "Mutex"]);
    assert_eq!(status, Some(0), "{printed}");
    assert!(
        printed.contains(&format!("every obligation proved, {count} as recorded")),
        "{printed}"
    );
    assert!(printed.contains("(cached)"), "{printed}");
}

/// The fixture's theorems declared owed are read by SANY with the pinned
/// tools and proved by no run (docs/adr/0179, "Amended 2026-12-14: a theorem
/// written and never proved is owed"): every module of each skeleton, and of
/// its run without its part, is read, no tlapm runs, the judgement passes and
/// says that it proved none. Turns red if an owed theorem is proved, its
/// skeletons are not read, or the judgement reads as having proved anything.
#[test]
#[ignore = "needs the pinned Java, TLC and TLAPS: sce-codegen formal install"]
fn an_owed_theorem_is_read_by_sany_and_proved_by_no_run() {
    let _ = pinned_tlaps();
    let _ = pinned_tlc();
    let manifest = theorems_copy("owed-read", &BOTH_OWED);
    let cache = empty_home("owed-read-cache");
    let home = PathBuf::from(std::env::var_os("HOME").expect("a home"));
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["formal", "theorems", "--manifest"])
        .arg(&manifest)
        .env("HOME", &home)
        .env("SCE_DISCHARGE_CACHE", &cache)
        .output()
        .expect("sce-codegen runs");
    let stdout = String::from_utf8_lossy(&ran.stdout).into_owned();
    let printed = format!("{stdout}{}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(ran.status.code(), Some(0), "{printed}");
    for line in [
        "owed MutexProof: its steps; not proved, its skeletons read by SANY",
        "owed LinksProof: its steps; not proved, its skeletons read by SANY",
        "ok   MutexProofBase.tla: SANY reads it",
        "ok   MutexProof.tla: SANY reads it",
        "ok   MutexProofStepRelease.tla (without Owner): SANY reads it",
        "ok   LinksProofStepClose.tla (without Quiet): SANY reads it",
        "no theorem is proved: 2 owed, each read by SANY and proved by no run",
    ] {
        assert!(
            stdout.lines().any(|said| said == line),
            "{line:?} in {printed}"
        );
    }
    assert!(!printed.contains("start "), "a tlapm ran: {printed}");
    assert!(!printed.contains("obligation(s) proved"), "{printed}");
}

/// A theorem the manifest owes, named by `--only`, is proved, and once a run
/// proves it whole `--record` writes its count and takes its `owed` out; each
/// run of tlapm is told as it starts and ends. Turns red if an owed theorem
/// named is not proved, its count is not written, it stays owed, or a run of
/// tlapm is not told.
#[test]
#[ignore = "needs the pinned TLAPS: sce-codegen formal install"]
fn an_owed_theorem_proved_whole_by_name_is_recorded_and_owed_no_more() {
    let _ = pinned_tlaps();
    let manifest = theorems_copy("owed-proved", &BOTH_OWED);
    let cache = empty_home("owed-proved-cache");
    let home = PathBuf::from(std::env::var_os("HOME").expect("a home"));
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["formal", "theorems", "--manifest"])
        .arg(&manifest)
        .args(["--only", "MutexProof", "--record"])
        .env("HOME", &home)
        .env("SCE_DISCHARGE_CACHE", &cache)
        .output()
        .expect("sce-codegen runs");
    let printed = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(ran.status.code(), Some(0), "{printed}");
    assert!(printed.contains("and it is owed no more"), "{printed}");
    assert!(
        printed.contains("start MutexProofStepAcquire (")
            && printed.contains("ended MutexProofStepAcquire: tlapm, the run that proves"),
        "{printed}"
    );
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest).expect("the manifest"))
            .expect("json");
    let mutex = &written["models"][0]["theorems"][0];
    assert!(
        mutex["obligations"].as_u64().is_some_and(|count| count > 0),
        "{mutex}"
    );
    assert!(mutex.get("owed").is_none(), "{mutex}");
    let links = &written["models"][1]["theorems"][0];
    assert_eq!(links["owed"], "its steps", "{links}");
    assert_eq!(links["obligations"], 0, "{links}");
}

/// The pinned tlapm's z3 is bounded by its count of work and no clock
/// (docs/adr/0217): an obligation whose proof declares no `SMTT("rN")` is
/// given the judge's bound, each module's line reports the most work z3 spent
/// on an obligation against that bound, and two runs with nothing cached
/// between them report the same work. Turns red if the judge's bound is not
/// the one z3 is given, z3's work is not read back, or it moves from one run
/// to the next.
#[test]
#[ignore = "needs the pinned TLAPS: sce-codegen formal install"]
fn the_work_z3_spends_is_reported_and_is_the_same_on_every_run() {
    let _ = pinned_tlaps();
    let home = PathBuf::from(std::env::var_os("HOME").expect("a home"));
    let proved = |name: &str| {
        let manifest = theorems_copy(name, &[]);
        let cache = empty_home(&format!("{name}-cache"));
        let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .args(["formal", "theorems", "--manifest"])
            .arg(&manifest)
            .args(["--only", "Mutex", "--record", "--guard", "3600"])
            .env("HOME", &home)
            .env("SCE_DISCHARGE_CACHE", &cache)
            .output()
            .expect("sce-codegen runs");
        let printed = format!(
            "{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        );
        assert_eq!(ran.status.code(), Some(0), "{printed}");
        let work: Vec<String> = printed
            .lines()
            .filter(|line| line.starts_with("ok   ") && line.contains("z3's most work"))
            .map(str::to_string)
            .collect();
        assert!(!work.is_empty(), "z3's work was not read back: {printed}");
        let bound = format!(" of {} (", 10 * 3_000_000);
        assert!(
            work.iter().all(|line| line.contains(&bound)),
            "an obligation that declares no bound is not given the judge's: {printed}"
        );
        work
    };
    assert_eq!(proved("rlimit-first"), proved("rlimit-second"));
}

/// The fixture's theorem of parts over a set, of a type invariant by its
/// parts and of a declared budget (docs/adr/0221) is proved by the pinned
/// TLAPS, its count recorded, and its part over a set needed: the run without
/// it leaves an obligation unproved; z3 is given the declared budget on every
/// obligation, and no other. Turns red if a cell at a new element of the set
/// or the assembly of its quantifier is not proved, the run without the part
/// proves it too, or the budget is not the bound z3 is given.
#[test]
#[ignore = "needs the pinned TLAPS: sce-codegen formal install"]
fn the_theorem_by_parts_over_a_set_is_proved_within_its_budget() {
    let _ = pinned_tlaps();
    let manifest = theorems_copy("parts", &[]);
    let cache = empty_home("parts-cache");
    let home = PathBuf::from(std::env::var_os("HOME").expect("a home"));
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["formal", "theorems", "--manifest"])
        .arg(&manifest)
        .args(["--only", "Links", "--record", "--guard", "3600"])
        .env("HOME", &home)
        .env("SCE_DISCHARGE_CACHE", &cache)
        .output()
        .expect("sce-codegen runs");
    let printed = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(ran.status.code(), Some(0), "{printed}");
    assert!(printed.contains("unproved, as they must be"), "{printed}");
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&manifest).expect("the manifest"))
            .expect("json");
    assert_eq!(written["models"][1]["module"], "Links", "{written}");
    let count = written["models"][1]["theorems"][0]["obligations"]
        .as_u64()
        .expect("a count");
    assert!(count > 0, "{printed}");
    let work: Vec<&str> = printed
        .lines()
        .filter(|line| line.starts_with("ok   ") && line.contains("z3's most work"))
        .collect();
    assert!(!work.is_empty(), "z3's work was not read back: {printed}");
    let bound = format!(" of {} (", 5 * 3_000_000);
    assert!(
        work.iter().all(|line| line.contains(&bound)),
        "z3 is not given the declared budget: {printed}"
    );
}

/// Every module of the fixture's skeletons, and of the run without its part,
/// is parsed by SANY with `TLAPS.tla` beside it. Turns red if the printer
/// writes a form SANY does not read, or reads otherwise than it is laid out.
#[test]
#[ignore = "needs the pinned Java, TLC and TLAPS: sce-codegen formal install"]
fn every_printed_skeleton_is_parsed_by_sany() {
    let (_, library) = pinned_tlaps();
    let (java, jar) = pinned_tlc();
    let manifest = theorems_copy("sany", &[]);
    let home = empty_home("sany");
    let into = home.join("skeleton");
    let ran = theorems(
        &[
            "--manifest",
            shown(&manifest),
            "--emit-skeleton",
            shown(&into),
        ],
        &home,
    );
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    let formal = theorems_fixture();
    let skeletons: [(&str, &str, &[&str]); 2] = [
        (
            "MutexProofWithoutOwner",
            "Mutex",
            &[
                "MutexProofBase",
                "MutexProofStepAcquire",
                "MutexProofStepRelease",
                "MutexProof",
            ],
        ),
        (
            "LinksProofWithoutQuiet",
            "Links",
            &[
                "LinksProofBase",
                "LinksProofStepOpen",
                "LinksProofStepSend",
                "LinksProofStepClose",
                "LinksProof",
            ],
        ),
    ];
    // The pinned library is installed read-only and a copy keeps its mode, so
    // each directory is given it once: the shared directory here, and each
    // skeleton's own directory below.
    std::fs::copy(library.join("TLAPS.tla"), into.join("TLAPS.tla")).expect("TLAPS.tla");
    for (without, model, modules) in skeletons {
        std::fs::copy(
            library.join("TLAPS.tla"),
            into.join(without).join("TLAPS.tla"),
        )
        .expect("TLAPS.tla");
        for dir in [into.clone(), into.join(without)] {
            for name in [format!("{model}.tla"), format!("{model}Assumptions.tla")] {
                std::fs::copy(formal.join(&name), dir.join(&name)).expect("copied");
            }
            for module in modules {
                let ran = Command::new(&java)
                    .arg("-cp")
                    .arg(&jar)
                    .arg("tla2sany.SANY")
                    .arg(format!("{module}.tla"))
                    .current_dir(&dir)
                    .output()
                    .expect("SANY runs");
                let printed = format!(
                    "{}{}",
                    String::from_utf8_lossy(&ran.stdout),
                    String::from_utf8_lossy(&ran.stderr)
                );
                assert!(ran.status.success(), "{}: {printed}", dir.display());
                assert!(
                    !printed.contains("*** Errors") && !printed.contains("Fatal errors"),
                    "{module} in {}: {printed}",
                    dir.display()
                );
            }
        }
    }
}

/// Each printed form of `tla_print` is the formula it means, by TLC over
/// every value of its parts: bullet lists of each junction, with an item of
/// several lines, an `IF` chain with a condition of several lines, and
/// `UNCHANGED` of a flat tuple. Turns red if a form is laid out so that TLA+
/// reads it as another formula.
#[test]
#[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
fn every_printed_form_is_the_formula_it_means() {
    use sce_build::formal::tla_print::{bullets, if_chain, unchanged, Junction};
    let (java, jar) = pinned_tlc();
    let items = |items: &[&str]| items.iter().map(|i| i.to_string()).collect::<Vec<_>>();
    let conj = bullets(Junction::And, &items(&["a", "\\/ b\n\\/ c"]), 8);
    let disj = bullets(Junction::Or, &items(&["/\\ a\n/\\ b", "c"]), 8);
    let none = bullets(Junction::And, &[], 8);
    let choice = if_chain(
        &[
            ("a".to_string(), "1".to_string()),
            ("/\\ b\n/\\ c".to_string(), "2".to_string()),
        ],
        "3",
        10,
    );
    let same = unchanged(&items(&["a", "b"]));
    let module = format!(
        "---- MODULE PrintedForms ----\n\
         EXTENDS Naturals\n\
         VARIABLES a, b, c\n\
         vars == <<a, b, c>>\n\
         Init == a \\in BOOLEAN /\\ b \\in BOOLEAN /\\ c \\in BOOLEAN\n\
         Next == a' \\in BOOLEAN /\\ b' \\in BOOLEAN /\\ c' \\in BOOLEAN\n\
         Conj == {conj}\n\
         Disj == {disj}\n\
         None == {none}\n\
         Choice == {choice}\n\
         Same == {same}\n\
         Agrees == /\\ Conj = (a /\\ (b \\/ c))\n\
         \x20         /\\ Disj = ((a /\\ b) \\/ c)\n\
         \x20         /\\ None = TRUE\n\
         \x20         /\\ Choice = (IF a THEN 1 ELSE IF b /\\ c THEN 2 ELSE 3)\n\
         Unchanging == [][Same <=> (a' = a /\\ b' = b)]_vars\n\
         ====\n"
    );
    let dir = empty_home("printed-forms");
    std::fs::write(dir.join("PrintedForms.tla"), &module).expect("written");
    std::fs::write(
        dir.join("PrintedForms.cfg"),
        "INIT Init\nNEXT Next\nINVARIANT Agrees\nPROPERTY Unchanging\n",
    )
    .expect("written");
    let ran = Command::new(&java)
        .arg("-cp")
        .arg(&jar)
        .arg("tlc2.TLC")
        .args(["-workers", "1", "-metadir"])
        .arg(dir.join("states"))
        .args(["-config", "PrintedForms.cfg", "PrintedForms.tla"])
        .current_dir(&dir)
        .output()
        .expect("TLC runs");
    let printed = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success(), "{module}\n{printed}");
    assert!(
        printed.contains("No error has been found"),
        "{module}\n{printed}"
    );
}

/// The hosts' conformance kit (docs/adr/0178, D8), whose schedules every
/// lane's host must write byte for byte.
fn sim_host_kit() -> PathBuf {
    repo_root().join("tests/forge/conformance/sim_host/kit.json")
}

fn sim_host_fixture(name: &str) -> PathBuf {
    repo_root()
        .join("tests/forge/conformance/sim_host/fixtures")
        .join(name)
}

/// Every schedule and every script the kit names: a script a host replays is
/// a schedule too.
fn sim_host_schedules() -> Vec<PathBuf> {
    let kit = sim_host_kit();
    let text = std::fs::read_to_string(&kit).expect("the kit");
    let parsed: serde_json::Value = serde_json::from_str(&text).expect("the kit is JSON");
    let dir = kit.parent().expect("its directory");
    let mut named = Vec::new();
    for run in parsed["runs"].as_array().expect("the kit lists its runs") {
        for key in ["schedule", "script"] {
            if let Some(file) = run.get(key).and_then(serde_json::Value::as_str) {
                named.push(dir.join(file));
            }
        }
    }
    named
}

/// The script of the kit that decides a post as refused as full where its
/// session's inbox is empty and no other post to it is under way, which the
/// promise does not allow; the hosts refuse it at that entry.
const NOT_A_BEHAVIOUR: &str = "a_refusal_as_full_the_door_did_not_offer.script.json";

/// Every schedule the hosts' kit holds is a behaviour of the promise its door
/// is held to (docs/adr/0178, D7), and so is every script it replays but the
/// one whose refusal the promise does not allow. The judge runs no tool.
#[test]
fn every_schedule_the_sim_host_kit_holds_is_a_behaviour_of_its_promise() {
    let schedules: Vec<PathBuf> = sim_host_schedules()
        .into_iter()
        .filter(|path| !path.ends_with(NOT_A_BEHAVIOUR))
        .collect();
    // Sixteen runs, seven of them from a script, less the one refused below.
    assert!(
        schedules.len() >= 22,
        "the kit named only {} schedules",
        schedules.len()
    );
    let kit = sim_host_kit();
    let mut args = vec!["schedules", "--deployments", shown(&kit)];
    args.extend(schedules.iter().map(PathBuf::as_path).map(shown));
    let (status, stdout, record) = formal(&args, Path::new(""));
    assert_eq!(status, Some(0), "{stdout}\n{record:?}");
    assert_eq!(
        stdout
            .lines()
            .filter(|line| line.starts_with("ok   "))
            .count(),
        schedules.len(),
        "{stdout}"
    );
}

/// A schedule whose door is not a behaviour of the promise is refused, with
/// the schedule that made it and the entry the promise has no place for
/// (docs/adr/0178, D7); a schedule beside it is still judged, which the
/// human form reports on stderr since a refusal keeps stdout empty
/// (SCE_ERROR_CONTRACT.md §10).
#[test]
fn a_schedule_that_is_not_a_behaviour_is_refused_by_name_with_exit_1() {
    let kit = sim_host_kit();
    let good = sim_host_fixture("uniform_seed_0.schedule.json");
    let script = sim_host_fixture(NOT_A_BEHAVIOUR);
    let (status, stdout, record) = formal(
        &[
            "schedules",
            "--deployments",
            shown(&kit),
            shown(&good),
            shown(&script),
        ],
        Path::new(""),
    );
    assert_eq!(status, Some(1), "{stdout}");
    assert_eq!(stdout, "", "a refusal prints nothing on stdout");
    let human = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("formal")
        .args([
            "schedules",
            "--deployments",
            shown(&kit),
            shown(&good),
            shown(&script),
        ])
        .output()
        .expect("sce-codegen runs");
    let judged = String::from_utf8_lossy(&human.stderr);
    assert_eq!(human.status.code(), Some(1), "{judged}");
    assert!(
        judged.contains("ok   ") && judged.contains("uniform_seed_0.schedule.json"),
        "the schedule beside the refused one is still judged: {judged}"
    );
    let record = record.expect("a diagnostic record");
    assert_eq!(
        record["code"], "formal/schedule-not-a-behaviour",
        "{record}"
    );
    assert_eq!(record["spec"], "ADR 0178 D7", "{record}");
    let message = record["message"].as_str().unwrap_or_default();
    assert!(
        message.contains(NOT_A_BEHAVIOUR)
            && message.contains("the post of actor 2 decided at entry 1"),
        "{record}"
    );
}

/// A schedule of a deployment the deployments file does not list is not read
/// at all: the declaration is not as the files are (docs/adr/0146, D1).
#[test]
fn a_schedule_of_a_deployment_not_listed_is_refused_as_a_declaration_with_exit_1() {
    let dir =
        std::env::temp_dir().join(format!("sce-formal-schedules-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let text = std::fs::read_to_string(sim_host_fixture("uniform_seed_0.schedule.json"))
        .expect("the schedule")
        .replace("\"two_machines_two_posters\"", "\"no_such_deployment\"");
    let schedule = dir.join("elsewhere.schedule.json");
    std::fs::write(&schedule, text).expect("written");
    let kit = sim_host_kit();
    let (status, stdout, record) = formal(
        &["schedules", "--deployments", shown(&kit), shown(&schedule)],
        Path::new(""),
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(status, Some(1), "{stdout}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|m| m.contains("no_such_deployment")),
        "{record}"
    );
}

/// A seam whose byte string's bound is named, `frame_max`, and written 64.
const FRAMED_SEAM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="framed">
  <sce:import kind="enum" src="sce:std/link/tx_result.scxml" as="tx_result"/>
  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[frame_max=64]"/>
  </sce:operation>
</scxml>
"#;

/// The seams manifest of one body of [`FRAMED_SEAM`], naming `limits` where
/// it is given.
fn framed_manifest(limits: Option<serde_json::Value>) -> serde_json::Value {
    let mut implementation = serde_json::json!({
        "seam": "seams/framed.scxml",
        "lane": "rust",
        "crate": "bodies",
        "type": "Framed",
        "file": "bodies/src/framed_bodies.rs",
        "interface": "crate::generated::framed",
        "mutants": [{
            "breaks": "the body is another type",
            "from": "pub struct Framed;",
            "to": "pub struct Unframed;"
        }]
    });
    if let Some(limits) = limits {
        implementation["limits"] = limits;
    }
    serde_json::json!({"v": 1, "implementations": [implementation]})
}

/// The interface a body compiles against is its seam generated at the limits
/// its implementation names (docs/adr/0170, the amendment for the first seam
/// written above another, item 4): `generate --limit frame_max=2048` writes
/// it, a manifest that names those limits is declared whole, and one that
/// names none is `formal/declaration`, exit 1, before any tool is admitted.
/// Turns red if the digest the judge holds an interface to is not the one
/// `generate` heads the unit with at the same limits, or if the judge reads an
/// implementation without its limits.
#[test]
fn a_manifest_whose_limits_are_not_its_interface_s_is_refused_with_exit_1() {
    let dir = tempfile::tempdir().expect("a directory");
    let root = dir.path();
    let put = |name: &str, text: &str| {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().expect("a directory")).expect("made");
        std::fs::write(path, text).expect("written");
    };
    put("seams/framed.scxml", FRAMED_SEAM);
    put("bodies/Cargo.toml", "[package]\nname = \"bodies\"\n");
    put("bodies/src/framed_bodies.rs", "pub struct Framed;\n");
    let generated = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", "rust", "--limit", "frame_max=2048", "-o"])
        .arg(root.join("bodies/src/generated"))
        .arg(root.join("seams/framed.scxml"))
        .output()
        .expect("sce-codegen runs");
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    assert!(
        root.join("bodies/src/generated/framed.rs").is_file(),
        "the seam's Rust unit is named for its document"
    );

    let declared = |manifest: &serde_json::Value| {
        let parsed = sce_build::formal::seams::parse(&manifest.to_string()).expect("a manifest");
        sce_build::formal::seams::declared(&parsed, root)
    };
    assert_eq!(
        declared(&framed_manifest(Some(
            serde_json::json!({"frame_max": 2048})
        ))),
        Vec::<String>::new(),
        "the interface generated at frame_max=2048 is the one a manifest of those limits declares"
    );
    let not_as_the_tree = "seams/framed.scxml generated with no limit";
    let refused = declared(&framed_manifest(None));
    assert!(
        refused.len() == 1 && refused[0].contains(not_as_the_tree),
        "{refused:?}"
    );

    let manifest = root.join("seams.json");
    std::fs::write(&manifest, framed_manifest(None).to_string()).expect("written");
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let (status, stdout, record) = formal(
        &[
            "seams",
            "--manifest",
            shown(&manifest),
            "--root",
            shown(root),
        ],
        &missing,
    );
    assert_eq!(
        status,
        Some(1),
        "the declaration is judged before any tool is admitted: {stdout}"
    );
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|m| m.contains(not_as_the_tree)),
        "{record}"
    );
}

/// The header a C11 body compiles against is its seam generated at the limits
/// its implementation names, as a Rust unit is (docs/adr/0170, the amendment
/// of order step 4): `generate -l c11 --limit frame_max=2048` writes it, a
/// manifest of a C11 body that names those limits is declared whole, and one
/// that names none is refused for the header. Turns red if the C11 header is
/// headed with another digest than the one the judge holds it to, or the
/// judge reads a C11 implementation by a Rust body's keys.
#[test]
fn a_c11_manifest_whose_limits_are_not_its_header_s_is_refused() {
    let dir = tempfile::tempdir().expect("a directory");
    let root = dir.path();
    let put = |name: &str, text: &str| {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().expect("a directory")).expect("made");
        std::fs::write(path, text).expect("written");
    };
    put("seams/framed.scxml", FRAMED_SEAM);
    put("cbody/framed.c", "static int framed_sent;\n");
    let generated = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", "c11", "--limit", "frame_max=2048", "-o"])
        .arg(root.join("cbody/generated"))
        .arg(root.join("seams/framed.scxml"))
        .output()
        .expect("sce-codegen runs");
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let headers: Vec<String> = std::fs::read_dir(root.join("cbody/generated"))
        .expect("the generated directory")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("framed") && name.ends_with(".h"))
        .collect();
    assert_eq!(headers.len(), 1, "one header of the seam: {headers:?}");
    let manifest = |limits: Option<serde_json::Value>| {
        let mut implementation = serde_json::json!({
            "seam": "seams/framed.scxml",
            "lane": "c11",
            "prefix": "framed",
            "file": "cbody/framed.c",
            "interface": format!("cbody/generated/{}", headers[0]),
            "include": ["cbody/generated"],
            "mutants": [{
                "breaks": "the body is another",
                "from": "framed_sent",
                "to": "framed_unsent"
            }]
        });
        if let Some(limits) = limits {
            implementation["limits"] = limits;
        }
        let parsed = sce_build::formal::seams::parse(
            &serde_json::json!({"v": 1, "implementations": [implementation]}).to_string(),
        )
        .expect("a manifest");
        sce_build::formal::seams::declared(&parsed, root)
    };
    assert_eq!(
        manifest(Some(serde_json::json!({"frame_max": 2048}))),
        Vec::<String>::new(),
        "the header generated at frame_max=2048 is the one a manifest of those limits declares"
    );
    let refused = manifest(None);
    assert!(
        refused.len() == 1 && refused[0].contains("seams/framed.scxml generated with no limit"),
        "{refused:?}"
    );
}

/// A statechart of one state whose host acts and runs an invocation, and
/// imports no seam: two premises no seam judges.
const HOST_ACTING: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="waiting" name="acting">
  <state id="waiting">
    <onentry>
      <sce:action name="notify" effect="notice"/>
    </onentry>
    <invoke type="x-app-host" id="ask"/>
  </state>
</scxml>
"#;

/// The act of [`HOST_ACTING`] as the judge says it.
const ACT_PREMISE: &str =
    "charts/acting.scxml: <sce:action name=\"notify\"> in the state waiting: \
                           a host operation no seam covers";

/// The invocation of [`HOST_ACTING`] as the judge says it.
const INVOCATION_PREMISE: &str =
    "charts/acting.scxml: <invoke type=\"x-app-host\" id=\"ask\"> in the \
                                  state waiting: a host-run invocation no seam covers";

/// The build of a deployment runs the judge of seams with `--refuse-premises`
/// (docs/adr/0238, D3): a premise no seam judges and no entry of `assumed`
/// names is `formal/premise-unjudged`, exit 1, before any tool is admitted;
/// one an entry names is listed with its reason; and an entry that names no
/// premise the judge finds is `formal/declaration`. Without the option each
/// premise is listed and the judge answers as before. The manifest declares
/// no implementation, so no prover is admitted and none need be installed.
/// Turns red if the option refuses nothing (the check of `refuse_premises`
/// in `seams::check`), if an assumption does not waive the premise it names
/// (`premises::held`), or if a stale assumption is let through.
#[test]
fn a_premise_no_assumption_names_refuses_the_judgement_of_a_deployment() {
    let dir = tempfile::tempdir().expect("a directory");
    let root = dir.path();
    let chart = root.join("charts/acting.scxml");
    std::fs::create_dir_all(chart.parent().expect("a directory")).expect("made");
    std::fs::write(&chart, HOST_ACTING).expect("written");
    let manifest = root.join("seams.json");
    let missing = repo_root().join("target/no-such-tla2tools.jar");
    let judged = |assumed: serde_json::Value, refuse: bool| {
        let mut declared = serde_json::json!({
            "v": 1,
            "implementations": [],
            "statecharts": ["charts/acting.scxml"]
        });
        if !assumed.is_null() {
            declared["assumed"] = assumed;
        }
        std::fs::write(&manifest, declared.to_string()).expect("written");
        let mut args = vec![
            "seams",
            "--manifest",
            shown(&manifest),
            "--root",
            shown(root),
        ];
        if refuse {
            args.push("--refuse-premises");
        }
        formal(&args, &missing)
    };

    let (status, stdout, _) = judged(serde_json::Value::Null, false);
    assert_eq!(
        status,
        Some(0),
        "without the option a premise judges nothing: {stdout}"
    );
    for premise in [ACT_PREMISE, INVOCATION_PREMISE] {
        assert!(
            stdout.contains(&format!("--   an unjudged premise: {premise}")),
            "{stdout}"
        );
    }

    let (status, stdout, record) = judged(serde_json::Value::Null, true);
    assert_eq!(status, Some(1), "{stdout}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/premise-unjudged", "{record}");
    let message = record["message"].as_str().expect("a message");
    assert!(
        message.contains("2 premise(s) no seam judges and no assumption names")
            && message.contains(ACT_PREMISE)
            && message.contains(INVOCATION_PREMISE),
        "{record}"
    );
    // SCE_ERROR_CONTRACT.md §10.2: a judgement that failed answers nothing on
    // the standard output, and its record carries what it found.
    assert_eq!(stdout, "", "{record}");

    let (status, stdout, record) = judged(
        serde_json::json!([
            {"statechart": "charts/acting.scxml", "act": "notify", "reason": "the host logs it"}
        ]),
        true,
    );
    assert_eq!(status, Some(1), "{stdout}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/premise-unjudged", "{record}");
    let message = record["message"].as_str().expect("a message");
    assert!(
        !message.contains(ACT_PREMISE) && message.contains(INVOCATION_PREMISE),
        "the premise an assumption names is waived, and the other is not: {record}"
    );
    assert_eq!(stdout, "", "{record}");

    let (status, stdout, _) = judged(
        serde_json::json!([
            {"statechart": "charts/acting.scxml", "act": "notify", "reason": "the host logs it"},
            {"statechart": "charts/acting.scxml", "invocation": "x-app-host", "reason": "the host asks"}
        ]),
        true,
    );
    assert_eq!(
        status,
        Some(0),
        "every premise is named, so nothing refuses the judgement: {stdout}"
    );
    assert!(
        stdout.contains("every implementation is as declared"),
        "{stdout}"
    );
    assert!(!stdout.contains("an unjudged premise"), "{stdout}");
    assert!(
        stdout.contains(&format!(
            "--   an assumed premise: {ACT_PREMISE}; assumed: the host logs it"
        )),
        "{stdout}"
    );

    let (status, stdout, record) = judged(
        serde_json::json!([
            {"statechart": "charts/acting.scxml", "act": "notify", "reason": "the host logs it"},
            {"statechart": "charts/acting.scxml", "invocation": "x-app-host", "reason": "the host asks"},
            {"statechart": "charts/acting.scxml", "act": "erase", "reason": "gone"}
        ]),
        false,
    );
    assert_eq!(status, Some(1), "{stdout}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration", "{record}");
    assert!(
        record["message"].as_str().is_some_and(|m| m.contains(
            "charts/acting.scxml: the act erase: assumed, and the judge finds no such premise"
        )),
        "an assumption that waives nothing is refused, with the option or without: {record}"
    );
}

/// Run `sce-codegen --error-format=json formal seams` on docs/formal/seams.json
/// of the tree at `root` as a lane does, in that directory and naming no other
/// root, with `more` arguments; `home` is where the pinned tools are looked for.
fn seams_in(root: &Path, home: &Path, more: &[&str]) -> (Option<i32>, String, String) {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["--error-format=json", "formal", "seams"])
        .args(["--manifest", "docs/formal/seams.json"])
        .args(more)
        .current_dir(root)
        .env("HOME", home)
        .output()
        .expect("sce-codegen runs");
    (
        ran.status.code(),
        String::from_utf8_lossy(&ran.stdout).into_owned(),
        String::from_utf8_lossy(&ran.stderr).into_owned(),
    )
}

/// docs/adr/0238, D3: the judge of docs/formal/seams.json reads the files its
/// units name and no other of this tree. A directory that holds those files
/// alone, with no repository, gives the same list, and the judgement goes the
/// same way in it as in the tree up to the first tool it needs: every premise
/// is found, and the judge then says the tool is not there, whose directory
/// here is empty. What the tools say of a body is the gate's to compare. The
/// control takes one file away, and the judge refuses the declaration. Turns
/// red if the judge asks Git, or reads a file of this repository its list
/// leaves out.
#[test]
fn a_copy_of_the_files_the_units_of_the_seams_name_is_judged_as_this_tree_is() {
    let root = repo_root();
    let dir = tempfile::tempdir().expect("a directory");
    let (copy, home) = (dir.path().join("tree"), dir.path().join("home"));
    std::fs::create_dir_all(&home).expect("made");
    let (status, listed, said) = seams_in(&root, &home, &["--list-units"]);
    assert_eq!(status, Some(0), "{said}");
    let units: Vec<serde_json::Value> = listed
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line of the list is JSON"))
        .collect();
    let declared: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("docs/formal/seams.json")).expect("the manifest"),
    )
    .expect("JSON");
    let implementations = declared["implementations"].as_array().expect("an array");
    assert_eq!(units[0]["unit"], "seams.json/declaration");
    assert_eq!(units.len(), 1 + implementations.len());
    for (unit, implementation) in units[1..].iter().zip(implementations) {
        let name = unit["unit"].as_str().expect("a unit's name");
        let file = implementation["file"].as_str().expect("a body's file");
        assert_eq!(unit["kind"], "implementation", "{name}");
        assert!(name.contains(file), "{name} is the unit of {file}");
    }
    for unit in &units {
        for input in unit["inputs"].as_array().expect("the files of a unit") {
            let path = input["path"].as_str().expect("a path");
            let to = copy.join(path);
            std::fs::create_dir_all(to.parent().expect("a directory")).expect("made");
            std::fs::copy(root.join(path), to).expect("copied");
        }
    }
    assert!(!copy.join(".git").exists() && !copy.join("CLAUDE.md").exists());

    let (status, of_the_copy, said) = seams_in(&copy, &home, &["--list-units"]);
    assert_eq!(status, Some(0), "{said}");
    assert_eq!(of_the_copy, listed);

    let of_the_tree = seams_in(&root, &home, &[]);
    assert_eq!(of_the_tree.0, Some(15), "no tool is there: {of_the_tree:?}");
    assert!(
        of_the_tree.2.contains("formal/tool-unavailable"),
        "{of_the_tree:?}"
    );
    assert_eq!(seams_in(&copy, &home, &[]), of_the_tree);

    let seam = implementations[0]["seam"].as_str().expect("a seam");
    std::fs::remove_file(copy.join(seam)).expect("removed");
    let (status, _, said) = seams_in(&copy, &home, &[]);
    assert_eq!(status, Some(1), "{said}");
    assert!(said.contains("formal/declaration"), "{said}");
}

/// The package of a registry [`a_tree_of_declared_inputs`] takes, with its
/// version, made here: no registry serves it.
#[cfg(target_os = "linux")]
const DECLARED_PACKAGE: &str = "declared_dep-1.0.0";

/// The variables a run of a declared tool is given: those of its surroundings
/// (`formal::tools::Surroundings`), the ones the judge names the build by, and the
/// ones a shell sets of itself.
#[cfg(target_os = "linux")]
const OF_A_DECLARED_RUN: &[&str] = &[
    "CARGO_HOME",
    "CARGO_TARGET_DIR",
    "HOME",
    "LC_ALL",
    "OLDPWD",
    "PATH",
    "PWD",
    "RUSTC",
    "SHLVL",
    "TMPDIR",
    "_",
];

/// Write `text` as the file `name` of the directory `root`.
#[cfg(target_os = "linux")]
fn put(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().expect("a directory")).expect("made");
    std::fs::write(path, text).expect("written");
}

/// Write `text` as the program `name` of the directory `root`.
#[cfg(target_os = "linux")]
fn put_program(root: &Path, name: &str, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    put(root, name, text);
    std::fs::set_permissions(root.join(name), std::fs::Permissions::from_mode(0o755))
        .expect("made executable");
}

/// Under `dir`, everything a judgement of one body reads and none of it the
/// machine's: `tree`, which holds the pure seam `measure` of this repository, its
/// interface and its body in a crate that takes a package of a registry, with the
/// lock that holds the package and a manifest of one mutant, `seams.json`; and
/// `crates`, which holds the package's archive as a registry serves one.
#[cfg(target_os = "linux")]
fn a_tree_of_declared_inputs(dir: &Path) {
    let of_the_repository = repo_root().join("backends/rust/seam-conformance");
    let tree = dir.join("tree");
    let held = |name: &str| {
        std::fs::read_to_string(of_the_repository.join(name))
            .unwrap_or_else(|e| panic!("read {name}: {e}"))
    };
    put(
        &tree,
        "documents/measure.scxml",
        &held("documents/measure.scxml"),
    );
    let generated = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", "rust", "-o"])
        .arg(tree.join("bodies/src/generated"))
        .arg(tree.join("documents/measure.scxml"))
        .output()
        .expect("sce-codegen runs");
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    put(&tree, "bodies/src/generated/mod.rs", "pub mod measure;\n");
    put(
        &tree,
        "bodies/src/measure_bodies.rs",
        &held("src/measure_bodies.rs"),
    );
    put(
        &tree,
        "bodies/src/lib.rs",
        "#![no_std]\n\npub mod generated;\npub mod measure_bodies;\npub use declared_dep::HELD;\n",
    );
    put(
        &tree,
        "bodies/Cargo.toml",
        "[package]\nname = \"bodies\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
         [workspace]\n\n[dependencies]\ndeclared_dep = \"1\"\n",
    );

    put(
        &dir.join("packed"),
        &format!("{DECLARED_PACKAGE}/Cargo.toml"),
        "[package]\nname = \"declared_dep\"\nversion = \"1.0.0\"\nedition = \"2021\"\n",
    );
    put(
        &dir.join("packed"),
        &format!("{DECLARED_PACKAGE}/src/lib.rs"),
        "#![no_std]\n\npub const HELD: u8 = 1;\n",
    );
    std::fs::create_dir_all(dir.join("crates")).expect("made");
    let archive = dir.join("crates").join(format!("{DECLARED_PACKAGE}.crate"));
    let packed = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(dir.join("packed"))
        .arg(DECLARED_PACKAGE)
        .status()
        .expect("tar runs");
    assert!(packed.success(), "the archive is made");
    let sha256 = sce_build::formal::toolchain::sha256_of(&archive).expect("read");
    put(
        &tree,
        "bodies/Cargo.lock",
        &format!(
            "version = 3\n\n\
             [[package]]\nname = \"bodies\"\nversion = \"0.1.0\"\ndependencies = [\n \"declared_dep\",\n]\n\n\
             [[package]]\nname = \"declared_dep\"\nversion = \"1.0.0\"\n\
             source = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
             checksum = \"{sha256}\"\n"
        ),
    );
    declare(&tree, &[]);
}

/// The manifest of [`a_tree_of_declared_inputs`]'s `tree`: its Rust body, and each
/// of `more`.
#[cfg(target_os = "linux")]
fn declare(tree: &Path, more: &[serde_json::Value]) {
    let mut implementations = vec![serde_json::json!({
        "seam": "documents/measure.scxml",
        "lane": "rust",
        "crate": "bodies",
        "type": "Ruler",
        "file": "bodies/src/measure_bodies.rs",
        "interface": "crate::generated::measure",
        "mutants": [{
            "breaks": "a span is measured from the higher mark down, below zero",
            "from": "        high - low\n",
            "to": "        low - high\n"
        }]
    })];
    implementations.extend(more.iter().cloned());
    put(
        tree,
        "seams.json",
        &serde_json::json!({"v": 1, "implementations": implementations}).to_string(),
    );
}

/// Judge the `tree` under `dir` by the tools at `tools`, with `more` arguments, as a
/// caller whose every tool is a decoy that says it was run: its home, its search
/// path, its cargo home and the wrapper its environment gives rustc. Answer the
/// status, what was written on each stream, and what the decoys said.
#[cfg(target_os = "linux")]
fn judged_with_declared_inputs(
    dir: &Path,
    tools: &Path,
    more: &[&str],
) -> (Option<i32>, String, String, String) {
    let pins = sce_build::formal::toolchain::pinned();
    let caller = dir.join("caller");
    let reached = dir.join("reached");
    let _ = std::fs::remove_file(&reached);
    let decoy = format!(
        "#!/bin/sh\necho \"$0 $*\" >>'{}'\nexit 1\n",
        reached.display()
    );
    let account = [
        format!("home/.local/kani/{}/bin/kani", pins.kani.version),
        format!("home/.local/kani/{}/bin/cargo-kani", pins.kani.version),
        format!("home/.local/verus/{}/bin/verus", pins.verus.version),
        format!("home/.local/cbmc/{}/bin/cbmc", pins.cbmc.version),
        format!("home/.local/rust/{}/bin/cargo", pins.kani.toolchain),
        format!("home/.local/rust/{}/bin/cargo", pins.verus.toolchain),
        "bin/rustc-wrapper".to_string(),
    ];
    let on_the_path = [
        "cargo",
        "rustc",
        "cc",
        "gcc",
        "ld",
        "env",
        "kani",
        "cargo-kani",
        "verus",
        "cbmc",
        "goto-cc",
        "goto-instrument",
        "tar",
        "git",
    ];
    for program in account
        .into_iter()
        .chain(on_the_path.map(|name| format!("bin/{name}")))
    {
        put_program(&caller, &program, &decoy);
    }
    for release in [&pins.kani.toolchain, &pins.verus.toolchain] {
        std::fs::create_dir_all(caller.join("home/.local/rust").join(release).join("lib"))
            .expect("made");
    }
    put(
        &caller,
        "cargo/config.toml",
        &format!(
            "[build]\nrustc-wrapper = {:?}\n",
            caller.join("bin/rustc-wrapper")
        ),
    );
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["--error-format=json", "formal", "seams", "--manifest"])
        .arg(dir.join("tree/seams.json"))
        .arg("--root")
        .arg(dir.join("tree"))
        .arg("--tools")
        .arg(tools)
        .args(more)
        .current_dir(dir)
        .env("HOME", caller.join("home"))
        .env("PATH", caller.join("bin"))
        .env("CARGO_HOME", caller.join("cargo"))
        .env("RUSTC_WRAPPER", caller.join("bin/rustc-wrapper"))
        .env("RUSTFLAGS", "--cfg of_the_caller")
        .env("SCE_OF_THE_CALLER", "read")
        .env("SCE_DISCHARGE_CACHE", dir.join("discharges"))
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .output()
        .expect("sce-codegen runs");
    (
        ran.status.code(),
        String::from_utf8_lossy(&ran.stdout).into_owned(),
        String::from_utf8_lossy(&ran.stderr).into_owned(),
        std::fs::read_to_string(&reached).unwrap_or_default(),
    )
}

/// Stand-ins for the tools of the pins, laid out in `tools` as the installer lays
/// the tools out, each of which writes the environment it was run in into `seen`: a
/// cargo and a rustc that are the ones which built this test, so the crate is
/// resolved, built and expanded; a `cargo kani` and a Verus that refuse the mutant
/// of [`declare`] and nothing else, in the words the judge reads the tools by.
#[cfg(target_os = "linux")]
fn stand_ins(tools: &Path, seen: &Path) {
    let pins = sce_build::formal::toolchain::pinned();
    let kept = |name: &str| format!("#!/bin/sh\nenv >'{}'/{name}.$$\n", seen.display());
    std::fs::create_dir_all(seen).expect("made");
    let cargo = Path::new(env!("CARGO"));
    let rustc = cargo.with_file_name("rustc");
    for release in [&pins.kani.toolchain, &pins.verus.toolchain] {
        std::fs::create_dir_all(tools.join("rust").join(release).join("lib")).expect("made");
    }
    let release = format!("rust/{}/bin", pins.kani.toolchain);
    // The release Kani runs on is a nightly, which expands a crate; the one that
    // built this test may not be, and does so where it is told to.
    put_program(
        tools,
        &format!("{release}/cargo"),
        &format!(
            "{}exec env RUSTC_BOOTSTRAP=1 '{}' \"$@\"\n",
            kept("cargo"),
            cargo.display()
        ),
    );
    put_program(
        tools,
        &format!("{release}/rustc"),
        &format!("#!/bin/sh\nexec '{}' \"$@\"\n", rustc.display()),
    );
    let kani = format!("kani/{}", pins.kani.version);
    put_program(tools, &format!("{kani}/bin/kani"), "#!/bin/sh\nexit 1\n");
    put_program(
        tools,
        &format!("{kani}/bin/cargo-kani"),
        &format!(
            "{}verdict=SUCCESSFUL\n\
             if grep -q 'low - high' src/measure_bodies.rs; then verdict=FAILED; fi\n\
             for operation in span total; do\n\
             echo \"Checking harness bodies::measure_bodies::sce_seam_proof::operation_$operation...\"\n\
             echo ' ** 1 of 1 cover properties satisfied'\n\
             echo \"VERIFICATION:- $verdict\"\n\
             done\n",
            kept("cargo-kani")
        ),
    );
    std::os::unix::fs::symlink(
        format!("../../rust/{}", pins.kani.toolchain),
        tools.join(&kani).join("toolchain"),
    )
    .expect("linked");
    put_program(
        tools,
        &format!("verus/{}/bin/verus", pins.verus.version),
        &format!(
            "{}for file in \"$@\"; do :; done\n\
             if grep -q 'low - high' \"$file\"; then\n\
             echo 'verification results:: 1 verified, 1 errors'\n\
             exit 1\n\
             fi\n\
             echo 'verification results:: 2 verified, 0 errors'\n",
            kept("verus")
        ),
    );
}

/// docs/adr/0238, order step 3: a verdict is reached with no tool, no variable and
/// no package but the ones the run declares. The tools are stand-ins, and the
/// cargo among them builds the body's crate for the judge to read, so the package
/// it takes of a registry is found where the run declares it or not at all; every
/// tool of the caller is a decoy. Turns red if the judge looks for a tool in the
/// caller's home or on its search path (`Tools::declared`), if a run of one is given
/// a variable or a directory of the caller's (`Surroundings::give`), if cargo is
/// left to find a package elsewhere (`Archives::lay_out`), or if a discharge is
/// kept on the machine.
#[test]
#[cfg(target_os = "linux")]
fn a_verdict_is_reached_with_nothing_the_run_does_not_declare() {
    let dir = tempfile::tempdir().expect("a directory");
    let dir = dir.path();
    a_tree_of_declared_inputs(dir);
    let (tools, seen) = (dir.join("tools"), dir.join("seen"));
    stand_ins(&tools, &seen);
    let (status, stdout, stderr, reached) =
        judged_with_declared_inputs(dir, &tools, &["--crates", "crates"]);
    assert_eq!(reached, "", "no tool of the caller's is run: {stderr}");
    assert_eq!(status, Some(0), "{stdout}{stderr}");
    for verdict in [
        "ok   Ruler of documents/measure.scxml: complete",
        "ok   Ruler of documents/measure.scxml: step span",
        "ok   Ruler of documents/measure.scxml: covered",
        "ok   Ruler of documents/measure.scxml: specified",
        "ok   Ruler of documents/measure.scxml: refused: a span is measured from the higher",
        "every implementation is as declared",
    ] {
        assert!(stdout.contains(verdict), "{verdict}: {stdout}");
    }
    let mut run = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(&seen).expect("a directory") {
        let path = entry.expect("an entry").path();
        let tool = path
            .file_stem()
            .expect("a name")
            .to_string_lossy()
            .into_owned();
        let environment = std::fs::read_to_string(&path).expect("read");
        for (name, value) in environment.lines().filter_map(|line| line.split_once('=')) {
            assert!(
                OF_A_DECLARED_RUN.contains(&name),
                "{tool} is given {name}, which no run declares"
            );
            assert!(
                !value.contains(&*dir.join("caller").to_string_lossy()),
                "{tool} is given {value} of the caller's as {name}"
            );
        }
        run.insert(tool);
    }
    assert_eq!(
        run.into_iter().collect::<Vec<_>>(),
        ["cargo", "cargo-kani", "verus"],
        "each tool the verdict needs is the declared one"
    );
    assert!(
        !dir.join("discharges").exists(),
        "the build that runs the judge keeps its verdict"
    );
}

/// docs/adr/0238, order step 3: what a run declares its inputs without is named, and
/// nothing is judged (exit 15): a package of a registry whose archive it does not
/// name, or names another of, and a tool its directory does not hold, though the
/// caller's home has one. Turns red if cargo or the account is asked instead.
#[test]
#[cfg(target_os = "linux")]
fn an_input_a_run_does_not_declare_is_named_and_nothing_is_judged() {
    let dir = tempfile::tempdir().expect("a directory");
    let dir = dir.path();
    a_tree_of_declared_inputs(dir);
    let (tools, empty) = (dir.join("tools"), dir.join("empty"));
    stand_ins(&tools, &dir.join("seen"));
    std::fs::create_dir_all(&empty).expect("made");
    let another = dir.join("another");
    put(
        &another,
        &format!("{DECLARED_PACKAGE}.crate"),
        "another archive",
    );
    let kani = sce_build::formal::toolchain::pinned().kani.version;
    let cases: [(&Path, &[&str], String); 4] = [
        (
            &tools,
            &[],
            format!("{DECLARED_PACKAGE}.crate is declared by no --crates"),
        ),
        (
            &tools,
            &["--crates", "empty"],
            format!("empty/{DECLARED_PACKAGE}.crate: "),
        ),
        (
            &tools,
            &["--crates", "another"],
            format!("another/{DECLARED_PACKAGE}.crate is not the archive the lock holds"),
        ),
        (
            &empty,
            &["--crates", "crates"],
            format!("no Kani at {}/kani/{kani}/bin/kani", empty.display()),
        ),
    ];
    for (tools, more, expected) in cases {
        let (status, stdout, stderr, reached) = judged_with_declared_inputs(dir, tools, more);
        assert_eq!(status, Some(15), "{expected}: {stdout}{stderr}");
        assert_eq!(stdout, "", "{expected}");
        assert_eq!(reached, "", "{expected}: no tool of the caller's is run");
        let record: serde_json::Value = stderr
            .lines()
            .find_map(|line| serde_json::from_str(line).ok())
            .expect("a diagnostic record");
        assert_eq!(record["code"], "formal/tool-unavailable", "{record}");
        assert!(
            record["message"]
                .as_str()
                .is_some_and(|message| message.contains(&expected)),
            "{expected}: {record}"
        );
    }
}

/// docs/adr/0238, order step 4: a build judges each body in a run of its own, given
/// the manifest `--alone` writes, and what is left of the manifest in one more
/// (`--apart`). Over a tree of two bodies, the one judged alone is proved with
/// nothing of the other's there, and the run of the rest needs no tool and no file of
/// the crate but those the declaration names. Turns red if the run of one body reads
/// the other's, reaches no verdict, or judges both.
#[test]
#[cfg(target_os = "linux")]
fn a_body_is_judged_alone_and_the_declaration_apart_from_it() {
    let dir = tempfile::tempdir().expect("a directory");
    let dir = dir.path();
    a_tree_of_declared_inputs(dir);
    let tools = dir.join("tools");
    stand_ins(&tools, &dir.join("seen"));
    let tree = dir.join("tree");
    let other = std::fs::read_to_string(tree.join("bodies/src/measure_bodies.rs")).expect("read");
    put(&tree, "bodies/src/other_bodies.rs", &other);
    declare(
        &tree,
        &[serde_json::json!({
            "seam": "documents/measure.scxml",
            "lane": "rust",
            "crate": "bodies",
            "type": "Ruler",
            "file": "bodies/src/other_bodies.rs",
            "interface": "crate::generated::measure",
            "mutants": [{
                "breaks": "a span is measured from the higher mark down, below zero",
                "from": "        high - low\n",
                "to": "        low - high\n"
            }]
        })],
    );
    let missing = dir.join("no-tools");
    let units = [
        "rust/bodies/src/measure_bodies.rs [Ruler]",
        "rust/bodies/src/other_bodies.rs [Ruler]",
    ];
    let of_the_rest = |more: &[&str]| {
        let mut args = vec!["seams", "--manifest"];
        let manifest = tree.join("seams.json");
        args.extend([shown(&manifest), "--root", shown(&tree)]);
        args.extend(more);
        formal(&args, &missing)
    };

    let (status, alone, record) = of_the_rest(&["--alone", units[0]]);
    assert_eq!(status, Some(0), "{record:?}");
    let (status, stdout, record) = of_the_rest(&["--apart", units[0], "--apart", units[1]]);
    assert_eq!(status, Some(0), "{record:?}");
    assert_eq!(
        stdout.trim_end(),
        "the declaration holds; 2 implementation(s) are judged apart"
    );
    let (status, _, record) = of_the_rest(&["--apart", units[0]]);
    assert_eq!(status, Some(1), "{record:?}");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|message| message.contains(&format!("{}: no run judges it", units[1]))),
        "{record}"
    );
    let (status, _, record) = of_the_rest(&["--alone", units[0], "--apart", units[1]]);
    assert_eq!(status, Some(20), "{record:?}");

    put(&tree, "seams.json", &alone);
    std::fs::remove_file(tree.join("bodies/src/other_bodies.rs")).expect("removed");
    let (status, stdout, stderr, reached) =
        judged_with_declared_inputs(dir, &tools, &["--crates", "crates"]);
    assert_eq!(reached, "", "no tool of the caller's is run: {stderr}");
    assert_eq!(status, Some(0), "{stdout}{stderr}");
    assert_eq!(
        stdout
            .matches("ok   Ruler of documents/measure.scxml: complete")
            .count(),
        1,
        "{stdout}"
    );
    assert!(
        stdout.contains("every implementation is as declared"),
        "{stdout}"
    );
}

/// docs/adr/0146, D3: `sce-codegen formal install`, by the installer, the procedures
/// and the pins it carries, under a home that holds no tool. A build machine's tool
/// store runs the procedures alone, so no machine of a landing walks this road. No
/// network is asked: a `curl` before the machine's serves a stand-in for the JDK at the
/// URL its pin names and at no other. Turns red if the stand-in, which is not the
/// archive pinned, is admitted; if it is not put where the judge looks once a
/// `sha256sum` before the machine's answers the digest pinned; if the procedure is not
/// the one that unpacks it; or if a tool that is there is fetched again.
#[test]
#[cfg(target_os = "linux")]
fn the_command_installs_a_tool_by_what_it_carries_and_only_the_one_pinned() {
    let pin = sce_build::formal::toolchain::pinned().java;
    let dir = tempfile::tempdir().expect("a directory");
    let dir = dir.path();
    let (home, asked) = (dir.join("home"), dir.join("asked"));
    std::fs::create_dir_all(&home).expect("made");

    let root = format!("jdk-{}", pin.version);
    put_program(dir, &format!("released/{root}/bin/java"), "#!/bin/sh\n");
    let archive = dir.join("released.tar.gz");
    let packed = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(dir.join("released"))
        .arg(&root)
        .status()
        .expect("tar runs");
    assert!(packed.success(), "the archive is made");
    put_program(
        dir,
        "serves/curl",
        &format!(
            "#!/bin/sh\n\
             while [ \"$#\" -gt 1 ]; do\n\
             \x20   if [ \"$1\" = --output ]; then into=\"$2\"; fi\n\
             \x20   shift\n\
             done\n\
             echo \"$1\" >>'{}'\n\
             if [ \"$1\" != '{}' ]; then exit 22; fi\n\
             cp '{}' \"$into\"\n",
            asked.display(),
            pin.url,
            archive.display()
        ),
    );
    put_program(
        dir,
        "admits/sha256sum",
        &format!("#!/bin/sh\necho \"{}  $1\"\n", pin.sha256),
    );

    let of_the_machine = std::env::var_os("PATH").expect("a PATH");
    let install = |before: &[&str]| {
        let path = std::env::join_paths(
            before
                .iter()
                .map(|name| dir.join(name))
                .chain(std::env::split_paths(&of_the_machine)),
        )
        .expect("a PATH");
        formal_with(
            &["install", "--tool", "java"],
            &[("HOME", home.as_path()), ("PATH", Path::new(&path))],
        )
    };
    let fetches = || {
        std::fs::read_to_string(&asked)
            .expect("something was asked for")
            .lines()
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let place = home.join(".local").join("jdk").join(&pin.version);

    let (status, stdout, record) = install(&["serves"]);
    assert_eq!(status, Some(15), "{record:?}");
    assert_eq!(stdout, "", "a failure writes nothing on stdout");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/tool-unavailable", "{record}");
    assert!(
        record["message"].as_str().is_some_and(|message| message
            .contains(&format!("{} is not the java this judge pins", pin.url))
            && message.contains(&format!("pinned {}", pin.sha256))),
        "{record}"
    );
    assert!(!place.exists(), "nothing is put where the judge looks");
    assert_eq!(fetches(), [pin.url.as_str()]);

    let (status, stdout, record) = install(&["admits", "serves"]);
    assert_eq!(status, Some(0), "{record:?}");
    assert_eq!(
        stdout,
        format!(
            "Java {} fetched, admitted, at {}\n",
            pin.version,
            place.display()
        )
    );
    assert_eq!(
        std::fs::read_to_string(place.join("bin/java")).expect("unpacked"),
        "#!/bin/sh\n"
    );
    assert_eq!(fetches(), [pin.url.as_str(), pin.url.as_str()]);

    let (status, stdout, record) = install(&["serves"]);
    assert_eq!(status, Some(0), "{record:?}");
    assert_eq!(
        stdout,
        format!("Java {} is at {}\n", pin.version, place.display())
    );
    assert_eq!(fetches().len(), 2, "a tool that is there is not fetched");
}

/// The end of each output the judge kept under `dir` of a tool it ran: a refusal names
/// the file, which goes with the directory of the test.
#[cfg(target_os = "linux")]
fn said_by_the_tools(dir: &Path) -> String {
    let mut said = String::new();
    let mut within = vec![dir.join("target/formal")];
    while let Some(directory) = within.pop() {
        for entry in std::fs::read_dir(&directory).into_iter().flatten() {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                within.push(path);
            } else {
                let output = std::fs::read(&path).expect("read");
                let output = String::from_utf8_lossy(&output);
                let lines: Vec<&str> = output.lines().collect();
                let end = &lines[lines.len().saturating_sub(60)..];
                said.push_str(&format!("\n== {}\n{}\n", path.display(), end.join("\n")));
            }
        }
    }
    said
}

/// docs/adr/0238, order step 3, by the tools themselves: Kani, Verus and CBMC,
/// declared by the directory they are in, the one `SCE_SEAM_TOOLS` names (the gate
/// gives the one Bazel's repository rule makes) or the account's, and found nowhere
/// else, reach the verdicts of a Rust body whose crate takes a
/// package of a registry and of a C11 body of this repository, with every tool of
/// the caller a decoy. Turns red if a tool needs of the machine what
/// `Surroundings` does not give it.
#[test]
#[cfg(target_os = "linux")]
#[ignore = "needs the pinned Kani, Verus and CBMC and the Rust releases they run on: sce-codegen formal install"]
fn the_pinned_tools_reach_a_verdict_with_nothing_the_run_does_not_declare() {
    let dir = tempfile::tempdir().expect("a directory");
    let dir = dir.path();
    a_tree_of_declared_inputs(dir);
    let tree = dir.join("tree");
    let root = repo_root();
    let home = PathBuf::from(std::env::var_os("HOME").expect("a home"));
    let tools =
        std::env::var_os("SCE_SEAM_TOOLS").map_or_else(|| home.join(".local"), PathBuf::from);
    // The files the unit of the C11 body names, at their paths, and its entry with
    // the first of its mutants.
    let (status, listed, said) = seams_in(&root, &home, &["--list-units"]);
    assert_eq!(status, Some(0), "{said}");
    let badge = "backends/rust/seam-conformance/c11/badge.c";
    let unit: serde_json::Value = listed
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|unit| {
            unit["unit"]
                .as_str()
                .is_some_and(|name| name.starts_with(&format!("c11/{badge} ")))
        })
        .expect("the unit of the C11 body");
    for input in unit["inputs"].as_array().expect("the files of a unit") {
        let path = input["path"].as_str().expect("a path");
        let to = tree.join(path);
        std::fs::create_dir_all(to.parent().expect("a directory")).expect("made");
        std::fs::copy(root.join(path), to).expect("copied");
    }
    let declared: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("docs/formal/seams.json")).expect("the manifest"),
    )
    .expect("JSON");
    let mut entry = declared["implementations"]
        .as_array()
        .expect("an array")
        .iter()
        .find(|entry| entry["file"] == badge)
        .expect("the C11 body is declared")
        .clone();
    entry["mutants"]
        .as_array_mut()
        .expect("its mutants")
        .truncate(1);
    declare(&tree, &[entry]);

    let (status, stdout, stderr, reached) =
        judged_with_declared_inputs(dir, &tools, &["--crates", "crates"]);
    assert_eq!(reached, "", "no tool of the caller's is run: {stderr}");
    assert_eq!(
        status,
        Some(0),
        "{stdout}{stderr}{}",
        said_by_the_tools(dir)
    );
    assert!(
        stdout.contains("ok   Ruler of documents/measure.scxml: specified")
            && stdout.contains(&format!("ok   {badge} of "))
            && stdout.contains("every implementation is as declared"),
        "{stdout}"
    );
}

/// A document of the fixture the properties judge is run on, as the text
/// a command line takes.
fn properties_arg(name: &str) -> String {
    properties_fixture(name).display().to_string()
}

/// docs/adr/0172, D6: `sce-codegen model --exploration` writes the model of
/// a machine that reads the turn's instant, given the moments its
/// exploration names: the timed module with the instant on its clock, a part
/// a run may take out, and the module it extends with the same moments. With
/// no exploration the same document is refused by name. The instant's field
/// and the moments it is chosen from are the flat module's, which holds the
/// document's tables and which the module extends (docs/adr/0156, D17).
/// Turns red if the command drops the exploration it is given (the instant
/// is then refused), gives the flat module none of the moments the
/// exploration names, writes the module apart from its flat module, or
/// writes the timed module without the one clock.
#[test]
fn a_timed_module_that_reads_the_instant_is_written_with_its_exploration() {
    let watch = properties_arg("watch.scxml");
    let explored = properties_arg("watch_exploration.scxml");
    let (status, timed, record) = model(&[
        "--timed",
        "--module",
        "Watch",
        "--exploration",
        &explored,
        &watch,
    ]);
    assert_eq!(status, Some(0), "{record:?}");
    for expected in [
        "---- MODULE WatchTimed ----",
        "\nEXTENDS Watch\n",
        "\n    ClockOpensTurns\n",
        "\nLastMoment == 300\n",
        "(ClockOpensTurns => TurnOnClock)",
    ] {
        assert!(timed.contains(expected), "missing {expected:?} in\n{timed}");
    }
    let (status, module, record) =
        model(&["--module", "Watch", "--exploration", &explored, &watch]);
    assert_eq!(status, Some(0), "{record:?}");
    assert!(module.contains("\nEXTENDS WatchFlat\n"), "{module}");
    let (status, flat, record) = model(&[
        "--flat",
        "--module",
        "Watch",
        "--exploration",
        &explored,
        &watch,
    ]);
    assert_eq!(status, Some(0), "{record:?}");
    for expected in [
        "---- MODULE WatchFlat ----",
        "DocSample(start, d) ==\n    {[d EXCEPT !._x_now_ms = ",
        " \\in {0, 100, 200, 300} : ",
        " >= d._x_now_ms}",
        "_x_now_ms |-> 0",
    ] {
        assert!(flat.contains(expected), "missing {expected:?} in\n{flat}");
    }

    // The same machine, its variant named on the command line and no
    // exploration given: no moment is named, so its reads of the instant
    // are refused and no module is written.
    let (status, stdout, record) = model(&["--timed", &watch, "--features"]);
    assert_eq!(status, Some(7), "{record:?}");
    assert_eq!(stdout, "");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/no-translation", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|message| message.contains("_x.now_ms")),
        "{record}"
    );
}

/// docs/adr/0172, D6: the exploration `sce-codegen model` is given is read as
/// `formal properties` reads it, and refused the same: one of another
/// machine is `formal/declaration`, and the events from outside and the
/// variant are the exploration's, so `--outside` beside it is a misuse of
/// the command. Turns red if `model` reads a machine with an exploration of
/// another, or takes `--outside` beside an exploration.
#[test]
fn an_exploration_the_model_is_given_is_of_its_machine_alone() {
    let watch = properties_arg("watch.scxml");
    let (status, stdout, record) = model(&[
        "--timed",
        "--exploration",
        &properties_arg("door_exploration.scxml"),
        &watch,
    ]);
    assert_eq!(status, Some(1), "{record:?}");
    assert_eq!(stdout, "");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "formal/declaration", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|message| message.contains("the model asked is of ")),
        "{record}"
    );

    let (status, stdout, record) = model(&[
        "--outside",
        "door.opened",
        "--exploration",
        &properties_arg("watch_exploration.scxml"),
        &watch,
    ]);
    assert_ne!(status, Some(0), "{record:?}");
    assert_eq!(stdout, "");
    let record = record.expect("a diagnostic record");
    assert_eq!(record["code"], "cli/usage", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|message| message.contains("--exploration")),
        "{record}"
    );
}
