// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//! The catalog of the runtime's records is its declarations (docs/adr/0244).
//!
//! `sce-runtime.log-catalog.json` beside the crate's manifest is what
//! `log_seam::catalog_json` writes, byte for byte, and read back it names each
//! event by the number, the name, the level, the kinds and the template the
//! crate declares. A reader decodes a record with that file alone, so a
//! declaration that moves without it is a record no reader can read.
//!
//! When a declaration changes, write the file again:
//!
//!   UPDATE_EXPECT=1 cargo test -p sce-rust-runtime --test the_runtime_log_catalog_is_its_declarations

#![cfg(feature = "std")]

use sce_rust_runtime::json::{parse, Value};
use sce_rust_runtime::log_seam::{
    catalog_json, ArgKind, Level, CATALOG, CATALOG_FORMAT_VERSION, CATALOG_SCHEMA_STATUS, PROVIDER,
    RETIRED,
};

const CATALOG_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/sce-runtime.log-catalog.json");

fn committed() -> String {
    std::fs::read_to_string(CATALOG_PATH).unwrap_or_else(|e| panic!("read {CATALOG_PATH}: {e}"))
}

fn text(value: Option<&Value>) -> &str {
    match value {
        Some(Value::Text(text)) => text,
        other => panic!("not a text: {other:?}"),
    }
}

fn number(value: Option<&Value>) -> &str {
    match value {
        Some(Value::Number(number)) => number,
        other => panic!("not a number: {other:?}"),
    }
}

fn array(value: Option<&Value>) -> &[Value] {
    match value {
        Some(Value::Array(items)) => items,
        other => panic!("not an array: {other:?}"),
    }
}

#[test]
fn the_committed_catalog_is_what_the_declarations_write() {
    if std::env::var_os("UPDATE_EXPECT").is_some() {
        std::fs::write(CATALOG_PATH, catalog_json())
            .unwrap_or_else(|e| panic!("write {CATALOG_PATH}: {e}"));
        return;
    }
    assert_eq!(
        committed(),
        catalog_json(),
        "the catalog moved with its declarations: run \
         `UPDATE_EXPECT=1 cargo test -p sce-rust-runtime --test \
         the_runtime_log_catalog_is_its_declarations` and commit the file"
    );
}

#[test]
fn the_committed_catalog_reads_back_as_the_declarations() {
    let catalog = parse(&committed()).expect("the catalog is one JSON value");
    assert_eq!(text(catalog.member("format")), "sce-log-catalog");
    assert_eq!(
        number(catalog.member("v")),
        CATALOG_FORMAT_VERSION.to_string()
    );
    assert_eq!(text(catalog.member("status")), CATALOG_SCHEMA_STATUS);
    assert_eq!(text(catalog.member("provider")), PROVIDER);

    let kinds = array(catalog.member("kinds"));
    assert_eq!(kinds.len(), ArgKind::ALL.len());
    for (row, kind) in kinds.iter().zip(ArgKind::ALL) {
        assert_eq!(text(row.member("name")), kind.name());
        match kind.width() {
            Some(width) => assert_eq!(number(row.member("width")), width.to_string()),
            None => assert_eq!(row.member("width"), Some(&Value::Null)),
        }
        assert_eq!(row.member("signed"), Some(&Value::Bool(kind.signed())));
        assert_eq!(row.member("table").map(|t| text(Some(t))), kind.table());
    }

    let levels = array(catalog.member("levels"));
    assert_eq!(levels.len(), Level::ALL.len());
    for (row, level) in levels.iter().zip(Level::ALL) {
        assert_eq!(text(row.member("name")), level.name());
        assert_eq!(number(row.member("number")), (level as u8).to_string());
    }

    let retired: Vec<&str> = array(catalog.member("retired"))
        .iter()
        .map(|n| number(Some(n)))
        .collect();
    let declared_retired: Vec<String> = RETIRED.iter().map(u16::to_string).collect();
    assert_eq!(retired, declared_retired);

    let events = array(catalog.member("events"));
    assert_eq!(events.len(), CATALOG.len());
    for (row, declaration) in events.iter().zip(CATALOG) {
        let event = declaration.event;
        assert_eq!(number(row.member("number")), event.number.to_string());
        assert_eq!(text(row.member("name")), declaration.name);
        assert_eq!(text(row.member("level")), event.level.name());
        let args: Vec<&str> = array(row.member("args"))
            .iter()
            .map(|a| text(Some(a)))
            .collect();
        let kinds: Vec<&str> = event.kinds.iter().map(|k| k.name()).collect();
        assert_eq!(args, kinds, "{}", declaration.name);
        assert_eq!(text(row.member("template")), declaration.template);
    }
}
