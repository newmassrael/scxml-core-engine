// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The documents a reader decodes the runtime's records with are held to
//! their wire schema, `schemas/sce-log-decoding.v1.schema.json`
//! (docs/adr/0244): the catalog the runtime's declarations write
//! (`sce_rust_runtime::log_seam::catalog_json`, which the runtime's own test
//! holds equal to the committed `sce-runtime.log-catalog.json`), and the name
//! table `generate` writes beside a Rust machine. The schema's status is the
//! runtime's `CATALOG_SCHEMA_STATUS`, and each document is shown refused by
//! the schema with one thing of it changed.

use sce_build::name_table::NameTable;
use sce_build::parser::SCXMLParser;
use sce_rust_runtime::log_seam::{catalog_json, CATALOG_SCHEMA_STATUS};

fn schema() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../schemas/sce-log-decoding.v1.schema.json"
    ))
    .expect("the schema is JSON")
}

/// What the schema finds wrong with `instance`, as messages.
fn violations(instance: &serde_json::Value) -> Vec<String> {
    let schema = schema();
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema)
        .expect("the schema compiles as draft-07");
    let messages: Vec<String> = match validator.validate(instance) {
        Ok(()) => Vec::new(),
        Err(errors) => errors.map(|e| e.to_string()).collect(),
    };
    messages
}

fn catalog() -> serde_json::Value {
    serde_json::from_str(&catalog_json()).expect("the catalog is JSON")
}

/// The name table of a machine of the repository, as `generate` writes it.
fn name_table() -> serde_json::Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent dir")
        .join("examples/traffic_light/traffic_light.scxml");
    let path = root.to_str().expect("the path is UTF-8");
    let Ok(model) = SCXMLParser::new().parse_file(path) else {
        panic!("{path} does not parse");
    };
    let table = NameTable::of_rust(&model).expect("the machine has tables");
    serde_json::from_str(&table.to_json(&"0".repeat(64))).expect("the table is JSON")
}

#[test]
fn the_schema_states_the_status_the_runtime_declares() {
    assert_eq!(
        schema()["x-sce-schema-status"],
        CATALOG_SCHEMA_STATUS,
        "log_seam::CATALOG_SCHEMA_STATUS and the schema's x-sce-schema-status move together"
    );
    assert_eq!(catalog()["status"], CATALOG_SCHEMA_STATUS);
}

#[test]
fn the_log_catalog_and_a_name_table_validate_against_the_wire_schema() {
    let catalog = catalog();
    assert_eq!(violations(&catalog), Vec::<String>::new(), "the catalog");
    let table = name_table();
    assert_eq!(violations(&table), Vec::<String>::new(), "the name table");
}

/// `document` with one change made, refused by the schema; the unchanged
/// document is the control, so the refusal is the change's.
fn refused(document: &serde_json::Value, why: &str, change: impl FnOnce(&mut serde_json::Value)) {
    assert!(violations(document).is_empty(), "the control is valid");
    let mut changed = document.clone();
    change(&mut changed);
    assert!(
        !violations(&changed).is_empty(),
        "the schema took a document with {why}"
    );
}

#[test]
fn the_log_decoding_schema_rejects_what_no_writer_writes() {
    let catalog = catalog();
    refused(&catalog, "no provider", |doc| {
        doc.as_object_mut().expect("an object").remove("provider");
    });
    refused(&catalog, "an event of no number", |doc| {
        doc["events"][0]
            .as_object_mut()
            .expect("an object")
            .remove("number");
    });
    refused(&catalog, "an event numbered 0", |doc| {
        doc["events"][0]["number"] = serde_json::json!(0);
    });
    refused(&catalog, "a value of a kind the catalog has not", |doc| {
        doc["events"][0]["args"] = serde_json::json!(["f32"]);
    });
    refused(&catalog, "another format version", |doc| {
        doc["v"] = serde_json::json!(2);
    });

    let table = name_table();
    refused(&table, "no states", |doc| {
        doc.as_object_mut().expect("an object").remove("states");
    });
    refused(&table, "a state with no name", |doc| {
        doc["states"][0] = serde_json::json!("");
    });
    refused(&table, "no format", |doc| {
        doc.as_object_mut().expect("an object").remove("format");
    });
}
