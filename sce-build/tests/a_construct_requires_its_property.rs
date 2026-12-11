// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A construct requires the property that makes it correct (docs/adr/0169,
//! D3). The table is data of the generator (`sce_build::formal::requires`),
//! one row per construct: a row whose construct names its property is
//! derived by `sce-codegen formal obligations`, and each other row says what
//! it waits for. A deployment given to the command derives, of each binding
//! that declares `delivery: causal`, `ordering: required` or
//! `receipt: durable`, that the connector the declaration names keeps its
//! promise, at each configuration TLC checks it at; one case per row the
//! generator derives, and one that holds every other row to what it waits
//! for. A machine that keeps its sessions under its key's lease
//! (`sessions:`) derives that the pool's write keeps its checkpoint service.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::formal::requires::{Derived, ROWS};
use serde_json::Value;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/formal_properties")
        .join(name)
}

fn shown(path: &Path) -> &str {
    path.to_str().expect("a fixture's path is UTF-8")
}

/// What `sce-codegen formal obligations` writes of `documents`: the
/// manifest with `--error-format=json`, the lines a person reads without.
fn obligations(json: bool, documents: &[&str]) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    if json {
        command.arg("--error-format=json");
    }
    let ran = command
        .args(["formal", "obligations"])
        .args(documents)
        .output()
        .expect("sce-codegen runs");
    assert_eq!(
        ran.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8_lossy(&ran.stdout).into_owned()
}

/// The manifest of `documents`, held to its schema.
fn manifest(documents: &[&str]) -> Value {
    let stdout = obligations(true, documents);
    let manifest: Value = serde_json::from_str(stdout.trim()).expect("the manifest is JSON");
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
    manifest
}

/// The value of `field` of each obligation of `manifest`, in order.
fn each(manifest: &Value, field: &str) -> Vec<String> {
    manifest["obligations"]
        .as_array()
        .expect("the obligations")
        .iter()
        .map(|obligation| obligation[field].as_str().expect("a text").to_string())
        .collect()
}

/// The row of a causal route: each binding of the group `talk` derives that
/// the causal layer refines the causal group, at its two configurations.
/// Turns red if a binding of `delivery: causal` is not read as one that
/// names the causal layer.
#[test]
fn a_causal_route_derives_that_its_layer_keeps_causal_delivery() {
    let deployment = fixture("talk_deploy.yaml");
    let manifest = manifest(&[shown(&deployment)]);
    let of = |machine: &str, case: &str| {
        format!(
            "property:{}:/topology/hall/machines/{machine}/bindings/#talk:CausalLayer:{case}",
            shown(&deployment)
        )
    };
    assert_eq!(
        each(&manifest, "name"),
        vec![
            of("answerer", "CausalLayer"),
            of("answerer", "CausalLayer_live"),
            of("asker", "CausalLayer"),
            of("asker", "CausalLayer_live"),
        ]
    );
    assert_eq!(
        each(&manifest, "statement"),
        vec![
            "Spec => Refines",
            "LiveSpec => Refines /\\ Delivered",
            "Spec => Refines",
            "LiveSpec => Refines /\\ Delivered",
        ]
    );
    assert_eq!(manifest["documents"][0]["kind"], "deployment");
}

/// The row of a binding that declares an order or a receipt: the ordering
/// buffer keeps an order, at the configurations of a durable stream where
/// the binding declares a durable receipt as well, and the durable receipt
/// keeps the receipt. Turns red if a declaration of the row is not read, or a
/// configuration of the other receipt is taken.
#[test]
fn a_binding_derives_the_promise_of_each_connector_it_names() {
    let deployment = fixture("guard_ordered_deploy.yaml");
    let manifest = manifest(&[shown(&deployment)]);
    let of = |machine: &str, target: &str, case: &str| {
        let module = case
            .split('_')
            .next()
            .expect("a configuration names its module");
        format!(
            "property:{}:/topology/yard/machines/{machine}/bindings/{target}:{module}:{case}",
            shown(&deployment)
        )
    };
    assert_eq!(
        each(&manifest, "name"),
        vec![
            of("gate", "#post", "OrderingBuffer_durable"),
            of("gate", "#post", "OrderingBuffer_live_durable"),
            of("gate", "#post", "DurableReceipt"),
            of("gate", "#post", "DurableReceipt_window"),
            of("gate", "#post", "DurableReceipt_live"),
            of("post", "#gate", "OrderingBuffer"),
            of("post", "#gate", "OrderingBuffer_live"),
        ]
    );
    let dischargers: Vec<&Value> = manifest["obligations"]
        .as_array()
        .expect("the obligations")
        .iter()
        .map(|obligation| &obligation["dischargers"])
        .collect();
    assert!(dischargers
        .iter()
        .all(|taken| **taken == serde_json::json!(["tlc"])));
}

/// The row of a lease or a fence: each machine of the shelf keeps its
/// sessions under its key's lease (`sessions:`), so each derives that the
/// pool's write refines the checkpoint service, at its three
/// configurations, of the node of its `sessions:`. Turns red if a keyed
/// pool is not read as one that writes under a lease.
#[test]
fn a_lease_derives_that_the_pools_write_keeps_its_checkpoint_service() {
    let deployment = fixture("shelf_deploy.yaml");
    let manifest = manifest(&[shown(&deployment)]);
    let of = |machine: &str, case: &str| {
        format!(
            "property:{}:/topology/store/machines/{machine}/sessions:CheckpointWrite:{case}",
            shown(&deployment)
        )
    };
    let mut expected = Vec::new();
    for machine in ["stock", "tally"] {
        for case in [
            "CheckpointWrite",
            "CheckpointWrite_two_requests",
            "CheckpointWrite_live",
        ] {
            expected.push(of(machine, case));
        }
    }
    assert_eq!(each(&manifest, "name"), expected);
    assert_eq!(
        each(&manifest, "statement")[2],
        "LiveSpec => []AtMostOnce /\\ []Answered /\\ []AppendOnce /\\ []NothingLost /\\ \
         Refines /\\ Ends /\\ Followed /\\ TakenWhenDue"
    );
}

/// A binding that declares no promise names no connector, and the kind is
/// listed as derived in part. Turns red if a binding of no promise derives
/// an obligation, or the listing reads the kind as wholly derived or not at
/// all.
#[test]
fn a_binding_that_declares_no_promise_derives_nothing() {
    let deployment = fixture("guard_deploy.yaml");
    let manifest = manifest(&[shown(&deployment)]);
    assert_eq!(manifest["obligations"], serde_json::json!([]));
    let lines = obligations(false, &[shown(&deployment)]);
    assert!(
        lines.contains(&format!(
            "{}: 0 obligation(s) of the promises its bindings and pools name",
            shown(&deployment)
        )),
        "{lines}"
    );
    assert!(
        lines.contains("not derived: property (ADR 0169 D3): derived in part by order step 9"),
        "{lines}"
    );
}

/// The row of a view whose rows have an audience (docs/adr/0151, D7): a
/// machine that holds a view with a viewer, given with no properties document
/// that states noninterference of the view, is refused under
/// `obligation/property-undeclared`, at the variable that holds the view and
/// naming the declaration to write, with nothing on stdout. Turns red if
/// `obligations::views_declared` passes over a view with a viewer, or the
/// refusal leaves under another code or status.
#[test]
fn a_view_with_an_audience_is_refused_without_its_declaration() {
    let machine = fixture("projects_desk.scxml");
    let record = refused(&[shown(&machine)]);
    assert_eq!(record["code"], "obligation/property-undeclared", "{record}");
    assert_eq!(record["stage"], "validation");
    assert_eq!(record["spec"], "ADR 0169 D3");
    let message = record["message"].as_str().expect("a message");
    assert!(
        message.contains(r#"<data id="desk" sce:view="TaskProjects">"#),
        "{message}"
    );
    assert!(
        message.contains(r#"<sce:noninterference req="..." view="TaskProjects"/>"#),
        "{message}"
    );
}

/// The refusal of a construct used without its declaration, as
/// `--error-format=json` writes it: exit 3, nothing on stdout, and the one
/// diagnostic record on stderr.
fn refused(documents: &[&str]) -> Value {
    let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--error-format=json")
        .args(["formal", "obligations"])
        .args(documents)
        .output()
        .expect("sce-codegen runs");
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(3), "{stderr}");
    assert!(
        ran.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&ran.stdout)
    );
    stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| value.get("code").is_some())
        .expect("a diagnostic record")
}

/// The row of a machine that publishes a value computed from a filtered
/// table (docs/adr/0151, D10): the machine binds the projects, which its view
/// filters, so the rows of that table leave it as the view's value for a
/// viewer; a properties document that states noninterference of the view and
/// not of the machine leaves the construct without its declaration, refused
/// under `obligation/property-undeclared` at the variable that holds the
/// view, naming the filtered table and the declaration to write. Turns red if
/// `obligations::statements_declared` passes over a machine that binds a
/// filtered table, or reads a statement of the view as one of the machine.
#[test]
fn a_filtered_table_is_refused_without_the_statement_of_the_machine() {
    let machine = fixture("projects_desk.scxml");
    let properties = fixture("projects_desk_properties.scxml");
    let record = refused(&[shown(&machine), shown(&properties)]);
    assert_eq!(record["code"], "obligation/property-undeclared", "{record}");
    assert_eq!(record["stage"], "validation");
    assert_eq!(record["spec"], "ADR 0169 D3");
    let message = record["message"].as_str().expect("a message");
    assert!(
        message.contains(
            r#"<data id="desk" sce:view="TaskProjects"> binds 'projects' to the table 'projects', which its view filters"#
        ),
        "{message}"
    );
    assert!(
        message.contains("a machine that publishes a value computed from a filtered table"),
        "{message}"
    );
    assert!(
        message.contains(r#"write <sce:noninterference req="..."/> in the <sce:guarantee>"#),
        "{message}"
    );
}

/// The row of a view whose rows have an audience, derived (docs/adr/0151,
/// D7): the desk and the properties document that states DESK-1 of its view
/// derive one obligation, of the `<data>` that holds the view, stated on the
/// desk's self-composed model. Turns red if a statement of a view a
/// properties document makes is not read as an obligation of the machine, or
/// the manifest leaves its schema.
#[test]
fn a_view_with_an_audience_derives_the_statement_its_properties_make() {
    let desk = fixture("view_desk.scxml");
    let properties = fixture("view_desk_properties.scxml");
    let manifest = manifest(&[shown(&desk), shown(&properties)]);
    let views: Vec<&Value> = manifest["obligations"]
        .as_array()
        .expect("the obligations")
        .iter()
        .filter(|obligation| {
            obligation["kind"] == "property"
                && obligation["node"]
                    .as_str()
                    .is_some_and(|node| node.starts_with("/scxml/datamodel/"))
        })
        .collect();
    assert_eq!(views.len(), 1, "{manifest}");
    assert_eq!(
        views[0]["name"],
        format!(
            "property:{}:/scxml/datamodel/desk:view_deskSelfComposed:DESK-1",
            shown(&desk)
        )
    );
    assert_eq!(
        views[0]["statement"],
        "ViewSpec_desk => []ViewNoninterference_desk /\\ []SelfComposedNoOverflow"
    );
    assert_eq!(views[0]["dischargers"], serde_json::json!(["tlc"]));
    assert_eq!(
        views[0]["inputs"]["properties"],
        manifest["documents"][1]["source_hash"]
    );
}

/// The row of a machine that publishes a value computed from a filtered
/// table, derived (docs/adr/0151, D10): the desk binds the projects, which
/// its view filters, and the properties document that states DESK-2 of the
/// machine derives one obligation of the machine's root, stated on the same
/// self-composed model as DESK-1 under the machine's specification. Turns red
/// if a statement of the machine is not read as an obligation, is taken as
/// one of a view, or the manifest leaves its schema.
#[test]
fn a_machine_that_binds_a_filtered_table_derives_the_statement_of_the_machine() {
    let desk = fixture("view_desk.scxml");
    let properties = fixture("view_desk_properties.scxml");
    let manifest = manifest(&[shown(&desk), shown(&properties)]);
    let of_machine: Vec<&Value> = manifest["obligations"]
        .as_array()
        .expect("the obligations")
        .iter()
        .filter(|obligation| obligation["kind"] == "property" && obligation["node"] == "/scxml")
        .collect();
    assert_eq!(of_machine.len(), 1, "{manifest}");
    assert_eq!(
        of_machine[0]["name"],
        format!(
            "property:{}:/scxml:view_deskSelfComposed:DESK-2",
            shown(&desk)
        )
    );
    assert_eq!(
        of_machine[0]["statement"],
        "MachineSpec => []MachineNoninterference /\\ []SelfComposedNoOverflow"
    );
    assert_eq!(of_machine[0]["dischargers"], serde_json::json!(["tlc"]));
    assert_eq!(
        of_machine[0]["inputs"]["properties"],
        manifest["documents"][1]["source_hash"]
    );
}

/// The statement of the machine of the leak, which publishes how many
/// projects it holds, is derived as the desk's is: generation refuses the
/// leak (`view/filtered-table-flows-out`), and its model is still written,
/// so the obligation LEAK-2 is listed and its discharge is TLC's, which finds
/// the pair of runs that breaks it (`ViewLeakSelfComposed_publishes.cfg` in
/// `docs/formal/models.json`). Turns red if the deriver reads a machine's
/// statement only where generation would accept the machine.
#[test]
fn the_statement_of_a_machine_that_leaks_is_an_obligation_of_it() {
    let leak = fixture("view_leak.scxml");
    let properties = fixture("view_leak_properties.scxml");
    let manifest = manifest(&[shown(&leak), shown(&properties)]);
    let of = |tail: &str| format!("property:{}:{tail}", shown(&leak));
    let names: Vec<String> = each(&manifest, "name")
        .into_iter()
        .filter(|name| name.starts_with("property:"))
        .collect();
    assert_eq!(
        names,
        vec![
            of("/scxml/datamodel/desk:view_leakSelfComposed:LEAK-1"),
            of("/scxml:view_leakSelfComposed:LEAK-2"),
        ]
    );
}

/// Every row the generator does not derive says what it waits for, and the
/// rows it derives are the three whose construct names its property and the
/// rows of a view whose rows have an audience and of a machine that binds a
/// filtered table. Turns red if a row is derived with no case above, or
/// waits for nothing.
#[test]
fn every_row_that_derives_nothing_says_what_it_waits_for() {
    let mut derived = Vec::new();
    for row in &ROWS {
        match row.derived {
            Derived::Binding(declared) => {
                assert!(!declared.is_empty(), "{}", row.construct);
                derived.push(row.construct);
            }
            Derived::Pool(connector) => {
                assert!(!connector.runs.is_empty(), "{}", row.construct);
                derived.push(row.construct);
            }
            Derived::ViewStatement | Derived::MachineStatement => derived.push(row.construct),
            Derived::Waits(why) => {
                assert!(why.starts_with("for "), "{}: {why}", row.construct);
            }
        }
    }
    assert_eq!(
        derived,
        vec![
            "a view whose rows have an audience (who may read, ADR 0151 D5)",
            "a machine that publishes a value computed from a filtered table",
            "a causal route",
            "a lease or a fence",
            "a binding that declares `ordering:`, `delivery:` or `receipt:`",
        ]
    );
    assert_eq!(ROWS.len(), 12, "the rows of docs/adr/0169, D3");
}
