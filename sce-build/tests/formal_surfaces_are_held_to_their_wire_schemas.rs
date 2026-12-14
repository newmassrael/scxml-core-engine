// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The formal judges' wire surfaces (docs/adr/0146, D5) held to their
// instances: this repository's models, proofs, traces and seams manifests, the
// consumer fixture's, the event runs' fixture's, and the pinned toolchain, each
// against its schema, and each schema shown refusing what the judge refuses.

use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent dir")
        .to_path_buf()
}

fn compile(rel: &str) -> jsonschema::JSONSchema {
    let text = std::fs::read_to_string(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"));
    let schema: serde_json::Value = serde_json::from_str(&text).expect("the schema is JSON");
    jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema)
        .expect("the schema compiles as draft-07")
}

fn instance(rel: &str) -> serde_json::Value {
    let text = std::fs::read_to_string(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{rel} is not JSON: {e}"))
}

fn errors(validator: &jsonschema::JSONSchema, value: &serde_json::Value) -> Vec<String> {
    match validator.validate(value) {
        Ok(()) => Vec::new(),
        Err(errors) => errors
            .map(|e| format!("{e} at {}", e.instance_path))
            .collect(),
    }
}

const MODELS_SCHEMA: &str = "schemas/sce-formal-models.v1.schema.json";
const TOOLCHAIN_SCHEMA: &str = "schemas/sce-formal-toolchain.v1.schema.json";

/// Every models manifest of this tree: this repository's and the consumer
/// fixture's (docs/adr/0146, D6), and the two of the imports fixture, one of
/// which imports a module of the other (docs/adr/0220).
const MODELS_MANIFESTS: &[&str] = &[
    "docs/formal/models.json",
    "sce-build/tests/fixtures/formal_consumer/formal/models.json",
    "sce-build/tests/fixtures/formal_theorems/formal/models.json",
    "sce-build/tests/fixtures/formal_houdini/formal/models.json",
    "sce-build/tests/fixtures/formal_imports/service/formal/models.json",
    "sce-build/tests/fixtures/formal_imports/consumer/formal/models.json",
];

/// An import is held to what the judge reads of one (docs/adr/0220, D1 and
/// D3): a manifest by its path, the modules it takes, at least one and each
/// once, and the digest `--record` writes. Turns red if the schema refuses
/// the consumer of the imports fixture, or accepts an import the judge
/// refuses as a problem of its declaration.
#[test]
fn the_models_schema_holds_an_import_to_what_the_judge_reads() {
    let schema = compile(MODELS_SCHEMA);
    let whole = instance("sce-build/tests/fixtures/formal_imports/consumer/formal/models.json");
    assert!(
        whole["imports"]
            .as_array()
            .is_some_and(|imports| !imports.is_empty()),
        "the consumer of the imports fixture imports"
    );
    let found = errors(&schema, &whole);
    assert!(found.is_empty(), "{}", found.join("\n"));
    let refused = |what: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut value = whole.clone();
        edit(&mut value);
        assert!(
            !errors(&schema, &value).is_empty(),
            "the schema accepts a manifest with {what}"
        );
    };
    refused("an unknown key of an import", &|v| {
        v["imports"][0]["path"] = serde_json::json!("x")
    });
    refused("an import that takes no module", &|v| {
        v["imports"][0]["modules"] = serde_json::json!([])
    });
    refused("an import that takes a module twice", &|v| {
        v["imports"][0]["modules"] = serde_json::json!(["Service", "Service"])
    });
    refused("an import that records no digest", &|v| {
        v["imports"][0]
            .as_object_mut()
            .expect("an object")
            .remove("sha256");
    });
    refused(
        "a digest that is not 64 lowercase hexadecimal digits",
        &|v| v["imports"][0]["sha256"] = serde_json::json!("ABC"),
    );
    refused("an import that names no manifest", &|v| {
        v["imports"][0]
            .as_object_mut()
            .expect("an object")
            .remove("manifest");
    });
}

#[test]
fn this_repositorys_formal_manifest_validates_against_the_wire_schema() {
    let schema = compile(MODELS_SCHEMA);
    for rel in MODELS_MANIFESTS {
        let found = errors(&schema, &instance(rel));
        assert!(
            found.is_empty(),
            "{rel} is not a models manifest:\n{}",
            found.join("\n")
        );
    }
}

#[test]
fn the_models_schema_rejects_what_the_judge_refuses() {
    let schema = compile(MODELS_SCHEMA);
    let whole = instance("docs/formal/models.json");
    let refused = |what: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut value = whole.clone();
        edit(&mut value);
        assert!(
            !errors(&schema, &value).is_empty(),
            "the schema accepts a manifest with {what}"
        );
    };
    refused("a tool pinned in it", &|v| {
        v["tlc"] = serde_json::json!({"version": "1.7.4"})
    });
    refused("another version", &|v| v["v"] = serde_json::json!(2));
    refused("no version", &|v| {
        v.as_object_mut().expect("an object").remove("v");
    });
    refused("an unknown key of a model", &|v| {
        v["models"][0]["owner"] = serde_json::json!("x")
    });
    refused("an unknown key of a run", &|v| {
        v["models"][0]["runs"][0]["note"] = serde_json::json!("x")
    });
    refused("a run that expects neither", &|v| {
        v["models"][0]["runs"][0]["expect"] = serde_json::json!("passes")
    });
    refused("a count that is not a number", &|v| {
        v["models"][0]["runs"][0]["states"] = serde_json::json!("7")
    });
    refused("a depth that is not a number", &|v| {
        v["models"][0]["runs"][0]["depth"] = serde_json::json!("4")
    });
    let inductive = serde_json::json!([{"invariant": "Ind", "implies": ["Safe"], "runs": [
        {"config": "M.cfg", "expect": "holds"},
        {"config": "M_without.cfg", "expect": "violates", "obligation": "step", "without": "Part"},
    ]}]);
    let mut stated = whole.clone();
    stated["models"][0]["inductive"] = inductive.clone();
    let found = errors(&schema, &stated);
    assert!(
        found.is_empty(),
        "the schema refuses an inductive invariant the judge reads:\n{}",
        found.join("\n")
    );
    refused("an inductive violation of no obligation", &|v| {
        v["models"][0]["inductive"] = inductive.clone();
        v["models"][0]["inductive"][0]["runs"][1]["obligation"] = serde_json::json!("induction");
    });
    refused("an inductive invariant of no theorem", &|v| {
        v["models"][0]["inductive"] = inductive.clone();
        v["models"][0]["inductive"][0]["implies"] = serde_json::json!([]);
    });
    refused("an unknown key of an inductive invariant", &|v| {
        v["models"][0]["inductive"] = inductive.clone();
        v["models"][0]["inductive"][0]["owner"] = serde_json::json!("x");
    });
    let theorem = serde_json::json!([{
        "module": "MProof",
        "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "vars"},
        "invariant": {"name": "Inv", "parts": ["Safe"]},
        "type_invariant": "TypeOK",
        "actions": [{"name": "Step", "params": [{"name": "p", "set": "Procs"}]}],
        "assumptions": {"module": "MAssumptions", "facts": ["Assumptions"]},
        "implies": ["Safe"],
        "hints": {"actions": {"Step": {"parts": {"Safe": {"facts": ["L1"], "defs": ["P!Init"]}}}}},
        "without": "Safe",
        "obligations": 12
    }]);
    let mut proved = whole.clone();
    proved["models"][0]["theorems"] = theorem.clone();
    let found = errors(&schema, &proved);
    assert!(
        found.is_empty(),
        "the schema refuses a theorem the judge reads:\n{}",
        found.join("\n")
    );
    refused("a theorem no run can show failing", &|v| {
        v["models"][0]["theorems"] = theorem.clone();
        v["models"][0]["theorems"][0]
            .as_object_mut()
            .expect("an object")
            .remove("without");
    });
    refused("an unknown key of a theorem", &|v| {
        v["models"][0]["theorems"] = theorem.clone();
        v["models"][0]["theorems"][0]["owner"] = serde_json::json!("x");
    });
    refused("a parameter ranging over no set", &|v| {
        v["models"][0]["theorems"] = theorem.clone();
        v["models"][0]["theorems"][0]["actions"][0]["params"][0]
            .as_object_mut()
            .expect("an object")
            .remove("set");
    });
    refused("a count of obligations that is not a number", &|v| {
        v["models"][0]["theorems"] = theorem.clone();
        v["models"][0]["theorems"][0]["obligations"] = serde_json::json!("12");
    });
    refused("a hint that cites no name", &|v| {
        v["models"][0]["theorems"] = theorem.clone();
        v["models"][0]["theorems"][0]["hints"]["stuttering"] =
            serde_json::json!({"facts": ["L1, L2"]});
    });
    // docs/adr/0179, "Amended 2026-12-14": what each proof opens.
    for opens in ["named", "reached"] {
        let mut declared = whole.clone();
        declared["models"][0]["theorems"] = theorem.clone();
        declared["models"][0]["theorems"][0]["opens"] = serde_json::json!(opens);
        let found = errors(&schema, &declared);
        assert!(
            found.is_empty(),
            "the schema refuses a theorem that opens {opens}:\n{}",
            found.join("\n")
        );
    }
    refused(
        "a theorem that opens what is neither named nor reached",
        &|v| {
            v["models"][0]["theorems"] = theorem.clone();
            v["models"][0]["theorems"][0]["opens"] = serde_json::json!("everything");
        },
    );
    // docs/adr/0179, "Amended 2026-12-14": a theorem written and never proved
    // is owed, and records no count of obligations.
    let mut owed = theorem.clone();
    owed[0]["owed"] = serde_json::json!("its steps, past tlapm's memory");
    owed[0]["obligations"] = serde_json::json!(0);
    let mut owing = whole.clone();
    owing["models"][0]["theorems"] = owed.clone();
    let found = errors(&schema, &owing);
    assert!(
        found.is_empty(),
        "the schema refuses an owed theorem the judge reads:\n{}",
        found.join("\n")
    );
    refused("an owed theorem that records a count", &|v| {
        v["models"][0]["theorems"] = owed.clone();
        v["models"][0]["theorems"][0]["obligations"] = serde_json::json!(12);
    });
    refused("an owed theorem that names nothing it waits on", &|v| {
        v["models"][0]["theorems"] = owed.clone();
        v["models"][0]["theorems"][0]["owed"] = serde_json::json!(" ");
    });
    refused("an owed theorem that owes no text", &|v| {
        v["models"][0]["theorems"] = owed.clone();
        v["models"][0]["theorems"][0]["owed"] = serde_json::json!(true);
    });
    // docs/adr/0221: parts over a set, a type invariant by its parts and a
    // budget of z3's work.
    let mut by_parts = theorem.clone();
    by_parts[0]["invariant"]["parts"] = serde_json::json!([
        "Safe",
        {"name": "Each", "over": {"name": "j", "set": "Procs"}}
    ]);
    by_parts[0]["type_invariant"] = serde_json::json!({"name": "TypeOK", "parts": ["TA", "TB"]});
    by_parts[0]["budget"] = serde_json::json!({"smt": "r5"});
    let mut parted = whole.clone();
    parted["models"][0]["theorems"] = by_parts.clone();
    let found = errors(&schema, &parted);
    assert!(
        found.is_empty(),
        "the schema refuses a theorem by parts the judge reads:\n{}",
        found.join("\n")
    );
    refused("a part over a set that names no set", &|v| {
        v["models"][0]["theorems"] = by_parts.clone();
        v["models"][0]["theorems"][0]["invariant"]["parts"][1]["over"]
            .as_object_mut()
            .expect("an object")
            .remove("set");
    });
    refused("a part declared as an object over nothing", &|v| {
        v["models"][0]["theorems"] = by_parts.clone();
        v["models"][0]["theorems"][0]["invariant"]["parts"][1] =
            serde_json::json!({"name": "Each"});
    });
    refused("a type invariant by no parts", &|v| {
        v["models"][0]["theorems"] = by_parts.clone();
        v["models"][0]["theorems"][0]["type_invariant"]["parts"] = serde_json::json!([]);
    });
    refused("a type invariant as an object of no parts", &|v| {
        v["models"][0]["theorems"] = by_parts.clone();
        v["models"][0]["theorems"][0]["type_invariant"] = serde_json::json!({"name": "TypeOK"});
    });
    for (what, smt) in [
        ("a budget of no unit", "5"),
        ("a budget of none", "r0"),
        ("a budget not in units", "r5.5"),
    ] {
        refused(what, &|v| {
            v["models"][0]["theorems"] = by_parts.clone();
            v["models"][0]["theorems"][0]["budget"] = serde_json::json!({ "smt": smt });
        });
    }
    refused("an unknown key of a budget", &|v| {
        v["models"][0]["theorems"] = by_parts.clone();
        v["models"][0]["theorems"][0]["budget"] = serde_json::json!({"smt": "r5", "zenon": 9});
    });
    refused("types that are no name", &|v| {
        v["models"][0]["inductive"] = inductive.clone();
        v["models"][0]["inductive"][0]["types"] = serde_json::json!("Typed, Other");
    });
    let mut symbolic = whole.clone();
    symbolic["models"][0]["symbolic"] = serde_json::json!(["M.cfg"]);
    let found = errors(&schema, &symbolic);
    assert!(
        found.is_empty(),
        "the schema refuses a symbolic run the judge reads:\n{}",
        found.join("\n")
    );
    refused("a symbolic run of no configuration", &|v| {
        v["models"][0]["symbolic"] = serde_json::json!(["M"]);
    });
    refused("a symbolic run declared twice", &|v| {
        v["models"][0]["symbolic"] = serde_json::json!(["M.cfg", "M.cfg"]);
    });
    let over = serde_json::json!({"run": "M.cfg", "module": "MFlat", "config": "MFlat.cfg"});
    let mut flat = whole.clone();
    flat["models"][0]["symbolic"] = serde_json::json!(["M.cfg", over.clone()]);
    let found = errors(&schema, &flat);
    assert!(
        found.is_empty(),
        "the schema refuses a symbolic run over a flat module the judge reads:\n{}",
        found.join("\n")
    );
    refused("a symbolic run over a module of no run", &|v| {
        let mut runless = over.clone();
        runless.as_object_mut().expect("an object").remove("run");
        v["models"][0]["symbolic"] = serde_json::json!([runless]);
    });
    refused("an unknown key of a symbolic run", &|v| {
        let mut noted = over.clone();
        noted["note"] = serde_json::json!("x");
        v["models"][0]["symbolic"] = serde_json::json!([noted]);
    });
    refused("a symbolic run over a module of no name", &|v| {
        let mut unnamed = over.clone();
        unnamed["module"] = serde_json::json!("M Flat");
        v["models"][0]["symbolic"] = serde_json::json!([unnamed]);
    });
    let houdini = serde_json::json!([{
        "module": "MFlat",
        "config": "MFlat.cfg",
        "gen": 2,
        "actions": [{"name": "Step"}, {"name": "Arrive", "params": [{"name": "e", "set": "Outside"}]}],
        "candidates": ["Typed", "Bound", "Safe"],
        "properties": ["Safe"],
        "subset": ["Typed", "Safe"],
        "needed": [{"without": "Typed", "subset": []}]
    }]);
    let mut found_subset = whole.clone();
    found_subset["models"][0]["houdini"] = houdini.clone();
    let found = errors(&schema, &found_subset);
    assert!(
        found.is_empty(),
        "the schema refuses a Houdini entry the judge reads:\n{}",
        found.join("\n")
    );
    refused("a Houdini entry of no candidate", &|v| {
        v["models"][0]["houdini"] = houdini.clone();
        v["models"][0]["houdini"][0]["candidates"] = serde_json::json!([]);
    });
    refused("a Houdini entry of no action", &|v| {
        v["models"][0]["houdini"] = houdini.clone();
        v["models"][0]["houdini"][0]["actions"] = serde_json::json!([]);
    });
    refused("a Houdini entry whose bound gives no element", &|v| {
        v["models"][0]["houdini"] = houdini.clone();
        v["models"][0]["houdini"][0]["gen"] = serde_json::json!(0);
    });
    refused("a Houdini entry naming a candidate twice", &|v| {
        v["models"][0]["houdini"] = houdini.clone();
        v["models"][0]["houdini"][0]["candidates"] = serde_json::json!(["Safe", "Safe"]);
    });
    refused("a Houdini entry with no run without a candidate", &|v| {
        v["models"][0]["houdini"] = houdini.clone();
        v["models"][0]["houdini"][0]["needed"] = serde_json::json!([]);
    });
    refused("a Houdini entry of no configuration", &|v| {
        v["models"][0]["houdini"] = houdini.clone();
        v["models"][0]["houdini"][0]["config"] = serde_json::json!("MFlat");
    });
    refused("an unknown key of a Houdini entry", &|v| {
        v["models"][0]["houdini"] = houdini.clone();
        v["models"][0]["houdini"][0]["owner"] = serde_json::json!("x");
    });
    refused("an unknown key of a run without a candidate", &|v| {
        v["models"][0]["houdini"] = houdini.clone();
        v["models"][0]["houdini"][0]["needed"][0]["note"] = serde_json::json!("x");
    });
    refused("a subset that names no candidate", &|v| {
        v["models"][0]["houdini"] = houdini.clone();
        v["models"][0]["houdini"][0]["subset"] = serde_json::json!(["Safe, Typed"]);
    });
}

/// The seams manifest's schema (docs/adr/0170, the amendment of order step 3,
/// item 2).
const SEAMS_SCHEMA: &str = "schemas/sce-formal-seams.v1.schema.json";

/// This repository's seams manifest, held to its schema and to the judge's
/// declaration, which reads it with no Kani: each seam a seam document, each
/// body a module of its crate's library, each mutant's text in its body once.
/// Turns red if docs/formal/seams.json names a key or a lane the schema does not
/// know, or a body changes under a mutant so that its text is no longer there
/// once.
#[test]
fn this_repositorys_seams_manifest_validates_and_is_declared() {
    let rel = "docs/formal/seams.json";
    let found = errors(&compile(SEAMS_SCHEMA), &instance(rel));
    assert!(
        found.is_empty(),
        "{rel} is not a seams manifest:\n{}",
        found.join("\n")
    );
    let text = std::fs::read_to_string(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"));
    let manifest = sce_build::formal::seams::parse(&text).expect("a seams manifest");
    assert_eq!(
        sce_build::formal::seams::declared(&manifest, &repo_root()),
        Vec::<String>::new(),
        "the judge refuses the declaration of {rel}"
    );
}

const PROOFS_SCHEMA: &str = "schemas/sce-formal-proofs.v1.schema.json";

#[test]
fn this_repositorys_proofs_manifest_validates_against_the_wire_schema() {
    let schema = compile(PROOFS_SCHEMA);
    let found = errors(&schema, &instance("docs/formal/proofs.json"));
    assert!(
        found.is_empty(),
        "docs/formal/proofs.json is not a proofs manifest:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_proofs_schema_rejects_what_the_judge_refuses() {
    let schema = compile(PROOFS_SCHEMA);
    let whole = instance("docs/formal/proofs.json");
    let refused = |what: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut value = whole.clone();
        edit(&mut value);
        assert!(
            !errors(&schema, &value).is_empty(),
            "the schema accepts a manifest with {what}"
        );
    };
    refused("Verus pinned in it", &|v| {
        v["verus"] = serde_json::json!({"version": "0"})
    });
    refused("another version", &|v| v["v"] = serde_json::json!(2));
    refused("a proof with no mutant", &|v| {
        v["proofs"][0]["mutants"] = serde_json::json!([])
    });
    refused("a mutant of no text", &|v| {
        v["proofs"][0]["mutants"][0]["from"] = serde_json::json!("")
    });
    refused("a proof that names no module compiling it", &|v| {
        v["proofs"][0]
            .as_object_mut()
            .expect("an object")
            .remove("compiled_by");
    });
    refused("includes that are no list of paths", &|v| {
        v["proofs"][0]["includes"] = serde_json::json!("spec.rs")
    });
    refused("an include that is no Rust file", &|v| {
        v["proofs"][0]["includes"] = serde_json::json!(["spec.tla"])
    });
}

const TRACES_SCHEMA: &str = "schemas/sce-formal-traces.v1.schema.json";

#[test]
fn this_repositorys_traces_manifest_validates_against_the_wire_schema() {
    let schema = compile(TRACES_SCHEMA);
    let found = errors(&schema, &instance("docs/formal/traces.json"));
    assert!(
        found.is_empty(),
        "docs/formal/traces.json is not a traces manifest:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_traces_schema_rejects_what_the_judge_refuses() {
    let schema = compile(TRACES_SCHEMA);
    let whole = instance("docs/formal/traces.json");
    assert!(
        errors(&schema, &whole).is_empty(),
        "the control: the manifest as it is validates"
    );
    let refused = |what: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut value = whole.clone();
        edit(&mut value);
        assert!(
            !errors(&schema, &value).is_empty(),
            "the schema accepts a manifest with {what}"
        );
    };
    refused("TLC pinned in it", &|v| {
        v["tlc"] = serde_json::json!({"version": "1.7.4"})
    });
    refused("another version", &|v| v["v"] = serde_json::json!(2));
    refused("no run", &|v| v["traces"] = serde_json::json!([]));
    refused("a run with no altered run", &|v| {
        v["traces"][0]["altered"] = serde_json::json!([])
    });
    refused("a run that names no configuration", &|v| {
        v["traces"][0]
            .as_object_mut()
            .expect("an object")
            .remove("config");
    });
    refused("an unknown key of a run", &|v| {
        v["traces"][0]["note"] = serde_json::json!("x")
    });
    refused("a symbolic read that names no configuration", &|v| {
        v["traces"][0]["symbolic"] = serde_json::json!({"module": "MFlat"})
    });
    refused("a symbolic read whose configuration is no .cfg", &|v| {
        v["traces"][0]["symbolic"] = serde_json::json!({"module": "MFlat", "config": "MFlat.tla"})
    });
    refused("an unknown key of a symbolic read", &|v| {
        v["traces"][0]["symbolic"] =
            serde_json::json!({"module": "MFlat", "config": "MFlat.cfg", "note": "x"})
    });
    refused("an alteration of a kind the format has not", &|v| {
        v["traces"][0]["altered"][0]["kind"] = serde_json::json!("pause")
    });
    refused("an alteration of a field the format has not", &|v| {
        v["traces"][0]["altered"][0]["field"] = serde_json::json!("lane")
    });
    refused("an alteration at no place", &|v| {
        v["traces"][0]["altered"][0]["step"] = serde_json::json!(-1)
    });
    refused("an arrival no host drives a run in", &|v| {
        v["traces"][0]["arrival"] = serde_json::json!("anytime")
    });
    refused("a door's run that names no kind of its sessions", &|v| {
        v["doors"][0]
            .as_object_mut()
            .expect("an object")
            .remove("sessions");
    });
    refused("a door's run with no altered run", &|v| {
        v["doors"][0]
            .as_object_mut()
            .expect("an object")
            .remove("altered");
    });
    refused(
        "a door's run declared refused and held to an invariant",
        &|v| v["doors"][2]["invariants"] = serde_json::json!(["NoDroppedEnd"]),
    );
    refused("an alteration of a door's step at the run's end", &|v| {
        v["doors"][0]["altered"][0]["op"] = serde_json::json!("run-end")
    });
    refused("an alteration of a field no step of a door says", &|v| {
        v["doors"][0]["altered"][0]["field"] = serde_json::json!("after")
    });
    refused("a link table's run that names no table", &|v| {
        v["links"][0]
            .as_object_mut()
            .expect("an object")
            .remove("tables");
    });
    refused("a link table's run that names one table twice", &|v| {
        v["links"][0]["tables"] = serde_json::json!(["dialed", "dialed"])
    });
    refused(
        "a link table's run declared refused with altered runs",
        &|v| v["links"][0]["refused_at"] = serde_json::json!(3),
    );
    refused(
        "an alteration of a door's step in a link table's run",
        &|v| v["links"][0]["altered"][0]["op"] = serde_json::json!("take"),
    );
    refused(
        "an alteration of a field no step of a link table says",
        &|v| v["links"][0]["altered"][0]["field"] = serde_json::json!("scope"),
    );
    refused("a link table's listeners that are none", &|v| {
        v["links"][0]["listeners"] = serde_json::json!({"dialed": []})
    });
    refused("a link table's listener named twice", &|v| {
        v["links"][0]["listeners"] = serde_json::json!({"dialed": ["current", "current"]})
    });
    refused("a link table's listener that is no name", &|v| {
        v["links"][0]["listeners"] = serde_json::json!({"dialed": ["a-b"]})
    });
}

/// A traces manifest that declares a recorded run refused without a part of its
/// model (docs/adr/0156, D17) beside the same run holding. Turns red if the
/// schema refuses the declaration the judge reads, or takes one the judge
/// refuses: a part or a step named alone, a refusal with altered runs or a
/// symbolic read, a part that is no name, or a refusal at no place.
#[test]
fn the_traces_schema_holds_a_run_refused_without_a_part_as_the_judge_does() {
    let schema = compile(TRACES_SCHEMA);
    let whole = serde_json::json!({"v": 1, "traces": [{
        "trace": "traces/M.rust.json", "module": "M", "config": "M.cfg",
        "altered": [{"step": 0, "kind": "start", "field": "entered", "value": ["s1"]}],
    }, {
        "trace": "traces/M.rust.json", "module": "M", "config": "M.wraps.cfg",
        "without": "AdditionChecked", "refused_at": 1,
    }]});
    let found = errors(&schema, &whole);
    assert!(found.is_empty(), "the control: {}", found.join("\n"));
    sce_build::formal::traces::parse(&whole.to_string()).expect("the judge reads it");
    let refused = |what: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut value = whole.clone();
        edit(&mut value);
        assert!(
            !errors(&schema, &value).is_empty(),
            "the schema accepts a manifest with {what}"
        );
    };
    refused("a part taken out at no step", &|v| {
        v["traces"][1]
            .as_object_mut()
            .expect("an object")
            .remove("refused_at");
    });
    refused("a step refused with no part taken out", &|v| {
        v["traces"][1]
            .as_object_mut()
            .expect("an object")
            .remove("without");
    });
    refused("a refusal with an altered run", &|v| {
        v["traces"][1]["altered"] =
            serde_json::json!([{"step": 0, "kind": "start", "field": "entered", "value": ["s1"]}])
    });
    refused("a refusal read symbolically", &|v| {
        v["traces"][1]["symbolic"] = serde_json::json!({"module": "MFlat", "config": "MFlat.cfg"})
    });
    refused("a part that is no name", &|v| {
        v["traces"][1]["without"] = serde_json::json!("Addition Checked")
    });
    refused("a refusal at no place", &|v| {
        v["traces"][1]["refused_at"] = serde_json::json!(-1)
    });
}

/// A traces manifest that declares runs seen from outside (docs/adr/0190, D7):
/// an observed run with its altered runs, and one declared to be refused.
/// Turns red if the schema refuses the declaration the judge reads, or takes
/// one the judge refuses: no run of either kind, an alteration of a kind or a
/// field the observed run format has not, a refusal at no place, or a key the
/// judge does not know.
#[test]
fn the_traces_schema_holds_an_observed_run_as_the_judge_does() {
    let schema = compile(TRACES_SCHEMA);
    let whole = serde_json::json!({"v": 1, "observed": [{
        "trace": "observed/M.seen.json", "module": "M", "config": "M.cfg",
        "outside": ["go"],
        "altered": [{"observation": 0, "kind": "call", "field": "name", "value": "close"}],
    }, {
        "trace": "observed/M.early.json", "module": "M", "config": "M.cfg", "refused_at": 0,
    }]});
    let found = errors(&schema, &whole);
    assert!(found.is_empty(), "the control: {}", found.join("\n"));
    sce_build::formal::traces::parse(&whole.to_string()).expect("the judge reads it");
    let refused = |what: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut value = whole.clone();
        edit(&mut value);
        assert!(
            !errors(&schema, &value).is_empty(),
            "the schema accepts a manifest with {what}"
        );
    };
    refused("no run of either kind", &|v| {
        v.as_object_mut().expect("an object").remove("observed");
    });
    refused("no observed run", &|v| {
        v["observed"] = serde_json::json!([])
    });
    refused("an observed run that names no configuration", &|v| {
        v["observed"][0]
            .as_object_mut()
            .expect("an object")
            .remove("config");
    });
    refused("an unknown key of an observed run", &|v| {
        v["observed"][0]["note"] = serde_json::json!("x")
    });
    refused(
        "an alteration of a kind the observed run format has not",
        &|v| v["observed"][0]["altered"][0]["kind"] = serde_json::json!("start"),
    );
    refused("an alteration of a field no observation has", &|v| {
        v["observed"][0]["altered"][0]["field"] = serde_json::json!("fired")
    });
    refused("an alteration at no place", &|v| {
        v["observed"][0]["altered"][0]["observation"] = serde_json::json!(-1)
    });
    refused("a refusal at no place", &|v| {
        v["observed"][1]["refused_at"] = serde_json::json!(-1)
    });
}

#[test]
fn the_pinned_toolchain_validates_against_the_wire_schema() {
    let schema = compile(TOOLCHAIN_SCHEMA);
    let found = errors(&schema, &instance("sce-build/src/formal/toolchain.json"));
    assert!(
        found.is_empty(),
        "the toolchain is not of its schema:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_toolchain_schema_rejects_what_the_judge_refuses() {
    let schema = compile(TOOLCHAIN_SCHEMA);
    let whole = instance("sce-build/src/formal/toolchain.json");
    let refused = |what: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut value = whole.clone();
        edit(&mut value);
        assert!(
            !errors(&schema, &value).is_empty(),
            "the schema accepts a toolchain with {what}"
        );
    };
    refused("a digest in capitals", &|v| {
        v["tlc"]["sha256"] = serde_json::json!("A".repeat(64))
    });
    refused("a fetch over http", &|v| {
        v["tlc"]["url"] = serde_json::json!("http://example.invalid/t.jar")
    });
    refused("Verus without its Rust release", &|v| {
        v["verus"]
            .as_object_mut()
            .expect("an object")
            .remove("toolchain");
    });
    refused("a tool the judge does not run", &|v| {
        v["nusmv"] = serde_json::json!({})
    });
    refused("no Storm", &|v| {
        v.as_object_mut().expect("an object").remove("storm");
    });
    refused("Storm given a Rust release", &|v| {
        v["storm"]["toolchain"] = serde_json::json!("1.99.1")
    });
    refused("no Apalache", &|v| {
        v.as_object_mut().expect("an object").remove("apalache");
    });
    refused("Apalache given a Rust release", &|v| {
        v["apalache"]["toolchain"] = serde_json::json!("1.99.1")
    });
    refused("no Java runtime for TLC and Apalache to run on", &|v| {
        v.as_object_mut().expect("an object").remove("java");
    });
    refused("the Java runtime given a Rust release", &|v| {
        v["java"]["toolchain"] = serde_json::json!("1.99.1")
    });
    refused("the Java runtime with no digest", &|v| {
        v["java"]
            .as_object_mut()
            .expect("an object")
            .remove("sha256");
    });
    refused("no TLAPS", &|v| {
        v.as_object_mut().expect("an object").remove("tlaps");
    });
    refused("TLAPS given a Rust release", &|v| {
        v["tlaps"]["toolchain"] = serde_json::json!("1.99.1")
    });
    refused("TLAPS naming no form its output is read in", &|v| {
        v["tlaps"]
            .as_object_mut()
            .expect("an object")
            .remove("output");
    });
    refused("TLAPS naming a form no reader reads", &|v| {
        v["tlaps"]["output"] = serde_json::json!("json")
    });
    refused("TLAPS naming no commit of its source", &|v| {
        v["tlaps"]
            .as_object_mut()
            .expect("an object")
            .remove("commit");
    });
    refused("TLAPS naming a commit by less than its full hash", &|v| {
        v["tlaps"]["commit"] = serde_json::json!("8759f9cb")
    });
    refused("TLC naming a commit", &|v| {
        v["tlc"]["commit"] = serde_json::json!("a".repeat(40))
    });
    refused(
        "TLC named by a release, not the commit of its source",
        &|v| v["tlc"]["version"] = serde_json::json!("1.8.0"),
    );
    refused("no Ant for TLC's build", &|v| {
        v.as_object_mut().expect("an object").remove("ant");
    });
    refused("the Ant given a Rust release", &|v| {
        v["ant"]["toolchain"] = serde_json::json!("1.99.1")
    });
    refused("no opam for TLAPS's build", &|v| {
        v.as_object_mut().expect("an object").remove("opam");
    });
    refused("the opam repository at no commit", &|v| {
        v["opam_repository"]["version"] = serde_json::json!("master")
    });
    refused(
        "a back end of TLAPS's build naming a form of output",
        &|v| v["z3"]["output"] = serde_json::json!("toolbox"),
    );
    refused("TLC naming a form of output", &|v| {
        v["tlc"]["output"] = serde_json::json!("toolbox")
    });
    refused("Verus naming a form of output", &|v| {
        v["verus"]["output"] = serde_json::json!("toolbox")
    });
    refused("no Kani", &|v| {
        v.as_object_mut().expect("an object").remove("kani");
    });
    refused("Kani without its Rust release", &|v| {
        v["kani"]
            .as_object_mut()
            .expect("an object")
            .remove("toolchain");
    });
    refused("Kani on a Rust channel that moves", &|v| {
        v["kani"]["toolchain"] = serde_json::json!("nightly")
    });
    refused("no CBMC", &|v| {
        v.as_object_mut().expect("an object").remove("cbmc");
    });
    refused("CBMC given a Rust release", &|v| {
        v["cbmc"]["toolchain"] = serde_json::json!("1.99.1")
    });
}

const QUANTITIES_SCHEMA: &str = "schemas/sce-formal-quantities.v1.schema.json";

#[test]
fn this_repositorys_quantities_manifest_validates_against_the_wire_schema() {
    let schema = compile(QUANTITIES_SCHEMA);
    let found = errors(&schema, &instance("docs/formal/quantities.json"));
    assert!(
        found.is_empty(),
        "docs/formal/quantities.json is not a quantities manifest:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_quantities_schema_rejects_what_the_judge_refuses() {
    let schema = compile(QUANTITIES_SCHEMA);
    let whole = instance("docs/formal/quantities.json");
    assert!(
        errors(&schema, &whole).is_empty(),
        "the control: the manifest as it is validates"
    );
    let refused = |what: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut value = whole.clone();
        edit(&mut value);
        assert!(
            !errors(&schema, &value).is_empty(),
            "the schema accepts a manifest with {what}"
        );
    };
    refused("Storm pinned in it", &|v| {
        v["storm"] = serde_json::json!({"version": "2.0.0"})
    });
    refused("another version", &|v| v["v"] = serde_json::json!(2));
    refused("no model", &|v| v["models"] = serde_json::json!([]));
    refused("a model that names no traces manifest", &|v| {
        v["models"][0]
            .as_object_mut()
            .expect("an object")
            .remove("traces");
    });
    refused("an unknown key of a model", &|v| {
        v["models"][0]["note"] = serde_json::json!("x")
    });
    refused("a model that is no JANI file", &|v| {
        v["models"][0]["jani"] = serde_json::json!("M.tla")
    });
    refused("an event from outside with an empty token", &|v| {
        v["models"][0]["outside"] = serde_json::json!(["a..b"])
    });
    refused("a negative bound on what comes from outside", &|v| {
        v["models"][0]["max_outside"] = serde_json::json!(-1)
    });
    let mut selected = whole.clone();
    selected["models"][0]["features"] = serde_json::json!(["alarm", "fast-close"]);
    let found = errors(&schema, &selected);
    assert!(
        found.is_empty(),
        "the schema refuses a selection of features the judge reads:\n{}",
        found.join("\n")
    );
    refused("a feature named twice", &|v| {
        v["models"][0]["features"] = serde_json::json!(["alarm", "alarm"])
    });
    refused("a feature that is no feature name", &|v| {
        v["models"][0]["features"] = serde_json::json!(["Alarm"])
    });
}

const EVENTS_MANIFEST: &str = "sce-build/tests/fixtures/formal_events/formal/trace/traces.json";
const EVENT_RUN_SCHEMA: &str = "schemas/sce-event-run.v1.schema.json";

/// A traces manifest that declares event runs (docs/adr/0211, D9 to D12): the
/// fixture's, whose runs are read by two map modules, one of them once for
/// each party. Turns red if the schema refuses the declaration the judge
/// reads, or takes one the judge refuses: no run of any kind, a run that is
/// no `.jsonl`, a map that names no step or names what is no identifier, a
/// run with neither an altered run nor a reason for none, a refused run with
/// altered runs, an altered run refused later with no reason said, or a key
/// the judge does not know.
#[test]
fn the_traces_schema_holds_an_event_run_as_the_judge_does() {
    let schema = compile(TRACES_SCHEMA);
    let whole = instance(EVENTS_MANIFEST);
    let found = errors(&schema, &whole);
    assert!(found.is_empty(), "the control: {}", found.join("\n"));
    sce_build::formal::traces::parse(&whole.to_string()).expect("the judge reads it");
    let refused = |what: &str, edit: &dyn Fn(&mut serde_json::Value)| {
        let mut value = whole.clone();
        edit(&mut value);
        assert!(
            !errors(&schema, &value).is_empty(),
            "the schema accepts a manifest with {what}"
        );
    };
    refused("no run of any kind", &|v| {
        v.as_object_mut().expect("an object").remove("events");
    });
    refused("an event run that is no .jsonl", &|v| {
        v["events"][0]["trace"] = serde_json::json!("runs/accept_two_parties.json")
    });
    refused("an event run with no map", &|v| {
        v["events"][0]
            .as_object_mut()
            .expect("an object")
            .remove("map");
    });
    refused("a map that names no step", &|v| {
        v["events"][0]["map"]
            .as_object_mut()
            .expect("an object")
            .remove("step");
    });
    refused("a map that names what is no identifier", &|v| {
        v["events"][0]["map"]["next"] = serde_json::json!("L!Next")
    });
    refused("an unknown key of an event run", &|v| {
        v["events"][0]["invariants"] = serde_json::json!(["Safe"])
    });
    refused("an unknown key of a map", &|v| {
        v["events"][0]["map"]["skip"] = serde_json::json!("Skip")
    });
    refused("a projection that names no constant", &|v| {
        v["events"][3]["project"] = serde_json::json!({"field": "who"})
    });
    refused("a run with neither an altered run nor a reason", &|v| {
        let run = v["events"][0].as_object_mut().expect("an object");
        run.remove("altered");
        run.remove("unaltered");
    });
    refused("a run declared refused with an altered run", &|v| {
        v["events"][1]["altered"] =
            serde_json::json!([{"at": 1, "event": "open", "field": "who", "value": "p2"}])
    });
    refused(
        "a run declared refused with a reason for no altered run",
        &|v| v["events"][1]["unaltered"] = serde_json::json!({"stock": "no step of the desk"}),
    );
    refused("an altered run refused later with no reason said", &|v| {
        v["events"][0]["altered"][0]
            .as_object_mut()
            .expect("an object")
            .remove("why");
    });
    refused("a reason for a later refusal that names none", &|v| {
        v["events"][0]["altered"][1]["why"] = serde_json::json!("read at the take")
    });
    refused("a reason that says nothing", &|v| {
        v["events"][0]["unaltered"]["note"] = serde_json::json!(" ")
    });
    refused("an alteration at no place", &|v| {
        v["events"][0]["altered"][1]["at"] = serde_json::json!(-1)
    });
    refused("an unknown key of an alteration", &|v| {
        v["events"][0]["altered"][1]["step"] = serde_json::json!(3)
    });
}

/// The event runs of the fixture are instances of the event run's schema, a
/// line at a time, and the reader reads each. Turns red if the schema
/// refuses a run the judge is given, or the fixture holds a run that is none.
#[test]
fn the_event_runs_of_the_fixture_validate_a_line_at_a_time() {
    runs_validate_a_line_at_a_time(EVENTS_MANIFEST);
}

/// This repository's own event runs (docs/formal/runs/traces.json, docs/adr/0211, D9): the run
/// of the server's subscriptions its Rust test writes. The manifest is an instance of the traces
/// schema the judge reads it by, and each run validates a line at a time. Turns red if the
/// manifest declares what the judge refuses to read, or the recorder writes a line that is no
/// event of the schema.
#[test]
fn this_repositorys_event_runs_are_instances_of_their_schemas() {
    const MANIFEST: &str = "docs/formal/runs/traces.json";
    let whole = instance(MANIFEST);
    let found = errors(&compile(TRACES_SCHEMA), &whole);
    assert!(found.is_empty(), "{MANIFEST}: {}", found.join("\n"));
    sce_build::formal::traces::parse(&whole.to_string()).expect("the judge reads it");
    runs_validate_a_line_at_a_time(MANIFEST);
}

/// Each event run `manifest` declares is read by the reader and validates against the event
/// run's schema, a line at a time.
fn runs_validate_a_line_at_a_time(manifest: &str) {
    let schema = compile(EVENT_RUN_SCHEMA);
    let declared = instance(manifest);
    let dir = repo_root().join(manifest);
    let dir = dir.parent().expect("the manifest's directory");
    let runs = declared["events"].as_array().expect("the event runs");
    assert!(!runs.is_empty());
    for run in runs {
        let name = run["trace"].as_str().expect("a run's file");
        let text =
            std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("read {name}: {e}"));
        sce_build::formal::event_run::EventRun::from_jsonl(&text)
            .unwrap_or_else(|e| panic!("{name} is no event run: {e}"));
        for (at, line) in text.lines().enumerate() {
            let value: serde_json::Value = serde_json::from_str(line)
                .unwrap_or_else(|e| panic!("{name}, line {}: {e}", at + 1));
            let found = errors(&schema, &value);
            assert!(
                found.is_empty(),
                "{name}, line {}:\n{}",
                at + 1,
                found.join("\n")
            );
        }
    }
}

/// Turns red if a schema refuses `discharges` on an entry that concludes
/// (docs/adr/0169, D5), or accepts one that is no list of names, each once:
/// an empty list, a name twice, a text that is no obligation's name, or a
/// `discharges` of a model rather than of one of its runs.
#[test]
fn an_entry_names_what_it_discharges_as_a_list_of_names() {
    const NAME: &str =
        "property:deploy.yaml:/topology/a/machines/m/bindings/t:CausalLayer:CausalLayer";
    let cases: [(&str, &str, &[&str]); 7] = [
        (
            MODELS_SCHEMA,
            "docs/formal/models.json",
            &["models", "0", "runs", "0"],
        ),
        (PROOFS_SCHEMA, "docs/formal/proofs.json", &["proofs", "0"]),
        (TRACES_SCHEMA, "docs/formal/traces.json", &["traces", "0"]),
        (TRACES_SCHEMA, "docs/formal/traces.json", &["observed", "0"]),
        (TRACES_SCHEMA, "docs/formal/traces.json", &["doors", "0"]),
        (TRACES_SCHEMA, "docs/formal/traces.json", &["links", "0"]),
        (TRACES_SCHEMA, EVENTS_MANIFEST, &["events", "0"]),
    ];
    for (schema_path, manifest, at) in cases {
        let schema = compile(schema_path);
        let whole = instance(manifest);
        let with = |discharges: serde_json::Value| {
            let mut value = whole.clone();
            let mut entry = &mut value;
            for step in at {
                entry = match step.parse::<usize>() {
                    Ok(index) => &mut entry[index],
                    Err(_) => &mut entry[*step],
                };
            }
            assert!(entry.is_object(), "{manifest} has an entry at {at:?}");
            entry["discharges"] = discharges;
            value
        };
        let found = errors(&schema, &with(serde_json::json!([NAME])));
        assert!(
            found.is_empty(),
            "{manifest}: the schema refuses an entry at {at:?} that names what it discharges:\n{}",
            found.join("\n")
        );
        for bad in [
            serde_json::json!([]),
            serde_json::json!([NAME, NAME]),
            serde_json::json!(["CausalLayer"]),
            serde_json::json!(NAME),
        ] {
            assert!(
                !errors(&schema, &with(bad.clone())).is_empty(),
                "{manifest}: the schema accepts discharges {bad} at {at:?}"
            );
        }
    }
    let schema = compile(MODELS_SCHEMA);
    let mut of_a_model = instance("docs/formal/models.json");
    of_a_model["models"][0]["discharges"] = serde_json::json!([NAME]);
    assert!(
        !errors(&schema, &of_a_model).is_empty(),
        "a model discharges nothing of its own: its runs do"
    );
}
