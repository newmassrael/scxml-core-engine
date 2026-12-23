// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The name table of a Rust machine (docs/adr/0244): its states in the order
//! its `StateId` numbers them and its events in the order its `EventId`
//! numbers them, the null event last as the empty name. A record the runtime
//! hands its sink names a state or an event by that number and carries no
//! name, so the image holds none; a reader turns the number back into the name
//! with this table, which `sce-codegen generate` writes beside the machine as
//! `<machine>.names.json`.
//!
//! The orders are the ones the machine's template numbers by, read from the
//! same lists: the rows of [`DocumentTables::of`] for the states, and
//! [`crate::generator::rust_numbered_events`] for the events, each written as
//! the machine's `get_event_name` writes it. Both are read from the model the
//! Rust machine is generated from, with its mesh routes lowered, as
//! [`crate::generator::generate_rust_within`] reads it.

use crate::document_tables::{DocumentTables, TablesError};
use crate::model::SCXMLModel;

/// The format the table names itself by, its member `format`.
pub const FORMAT: &str = "sce-name-table";

/// The version of the format, its member `v`.
pub const VERSION: u32 = 1;

/// What the file name of a machine's table ends with, after the machine's
/// name.
pub const FILE_SUFFIX: &str = ".names.json";

/// The names of a machine's states and events, in the order of their numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameTable {
    /// The machine's name: the stem its files are written under.
    pub machine: String,
    /// The name of each state, by `StateId`.
    pub states: Vec<String>,
    /// The name of each event, by `EventId`; the null event, last, is `""`.
    pub events: Vec<String>,
}

impl NameTable {
    /// The table of the Rust machine generated from `model`.
    pub fn of_rust(model: &SCXMLModel) -> Result<Self, TablesError> {
        let lowered =
            crate::host_processor_analyzer::lower_mesh(model, crate::generator::Language::Rust);
        let model = lowered.as_ref();
        let tables = DocumentTables::of(model)?;
        let states = tables.states.iter().map(|row| row.id.clone()).collect();
        let mut events: Vec<String> = crate::generator::rust_numbered_events(model)
            .into_iter()
            .map(|name| crate::filters::event_wire_name(name.to_string()))
            .collect();
        events.push(String::new());
        Ok(NameTable {
            machine: model.name.clone(),
            states,
            events,
        })
    }

    /// The name of the file the table is written to, beside the machine.
    pub fn file_name(&self) -> String {
        format!("{}{FILE_SUFFIX}", self.machine)
    }

    /// The table's text: one name a line, headed by the format, its version,
    /// the machine and the `source_hash` of the files it is written with.
    pub fn to_json(&self, source_hash: &str) -> String {
        let mut out = String::from("{\n");
        out.push_str(&format!("  \"format\": {},\n", quoted(FORMAT)));
        out.push_str(&format!("  \"v\": {VERSION},\n"));
        out.push_str(&format!("  \"machine\": {},\n", quoted(&self.machine)));
        out.push_str(&format!("  \"source_hash\": {},\n", quoted(source_hash)));
        out.push_str(&format!("  \"states\": {},\n", list(&self.states)));
        out.push_str(&format!("  \"events\": {}\n", list(&self.events)));
        out.push_str("}\n");
        out
    }
}

/// `text` as a JSON string.
fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

/// `names` as a JSON array, one name a line.
fn list(names: &[String]) -> String {
    if names.is_empty() {
        return String::from("[]");
    }
    let lines: Vec<String> = names
        .iter()
        .map(|name| format!("    {}", quoted(name)))
        .collect();
    format!("[\n{}\n  ]", lines.join(",\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_is_written_one_name_a_line() {
        let table = NameTable {
            machine: "lamp".to_owned(),
            states: vec!["off".to_owned(), "on".to_owned()],
            events: vec!["toggle".to_owned(), String::new()],
        };
        assert_eq!(table.file_name(), "lamp.names.json");
        assert_eq!(
            table.to_json("ab12"),
            "{\n  \"format\": \"sce-name-table\",\n  \"v\": 1,\n  \"machine\": \"lamp\",\n  \
             \"source_hash\": \"ab12\",\n  \"states\": [\n    \"off\",\n    \"on\"\n  ],\n  \
             \"events\": [\n    \"toggle\",\n    \"\"\n  ]\n}\n"
        );
    }

    #[test]
    fn a_name_is_escaped_as_json_text() {
        let table = NameTable {
            machine: "m".to_owned(),
            states: vec!["a\"b".to_owned()],
            events: Vec::new(),
        };
        let text = table.to_json("");
        assert!(text.contains("\"a\\\"b\""), "{text}");
        assert!(text.contains("\"events\": []"), "{text}");
    }
}
