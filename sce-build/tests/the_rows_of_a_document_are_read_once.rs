// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The row a part of a document stands on is asked of a table that is read from
//! the document's text once (`sce_build::rows`). The XML reader answers the same
//! question by reading the text again from its start, so a generation that asked
//! it read a document of four times the elements sixteen times as long. How much
//! is read is counted here and not timed: a time is of the machine, a count of
//! the document.

use crate::common;

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::rows::bytes_read;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A machine of `count` states, each with what a model records a row of: an
/// entry, a transition and an action within each.
fn statechart(count: usize) -> String {
    let mut text = String::from(
        "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" initial=\"s0\" \
         datamodel=\"null\" name=\"rows\">\n",
    );
    for state in 0..count {
        let next = (state + 1) % count;
        text.push_str(&format!(
            "<state id=\"s{state}\">\n<onentry><raise event=\"in{state}\"/></onentry>\n\
             <transition event=\"go\" target=\"s{next}\"><raise event=\"out{state}\"/></transition>\n\
             </state>\n"
        ));
    }
    text.push_str("</scxml>\n");
    text
}

/// An algorithm of `count` statements.
fn algorithm(count: usize) -> String {
    format!(
        "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
         version=\"1.0\" sce:kind=\"algorithm\" name=\"rows\">\n\
         <sce:signature><sce:param name=\"a\" type=\"uint32\"/><sce:return type=\"uint32\"/>\
         </sce:signature>\n<sce:body>\n<sce:var name=\"b\" type=\"uint32\" init=\"0\"/>\n{}\
         <sce:return expr=\"b\"/>\n</sce:body>\n</scxml>\n",
        "<sce:assign target=\"b\" expr=\"a\"/>\n".repeat(count)
    )
}

/// How many times the generation of `text` read as much as the whole of it to
/// answer rows, a part of a time counted as one.
fn readings(text: &str, generate: impl Fn(&str)) -> usize {
    let before = bytes_read();
    generate(text);
    (bytes_read() - before).div_ceil(text.len())
}

/// What a generation reads for the rows of a document grows with the document
/// and not with its square: a document of eight times the parts is read as many
/// times over as the smaller one. Red if a table is made for each question.
#[test]
fn a_longer_document_is_read_no_more_often_for_its_rows() {
    let templates = sce_build::template_registry::embedded_templates_for(Language::Rust);
    // On one thread, whose count it is.
    sce_build::stack::run(|| {
        let statecharts = [25, 200].map(|count| {
            readings(&statechart(count), |text| {
                sce_build::compile_from_string_lang_typed(
                    text,
                    "rows.scxml",
                    &templates,
                    Language::Rust,
                )
                .unwrap_or_else(|e| panic!("a machine of {count} states: {e}"));
            })
        });
        let algorithms = [25, 200].map(|count| {
            readings(&algorithm(count), |text| {
                let label = sce_build::DocumentLabel::symmetric("rows.scxml");
                sce_build::compile_forge_from_string(text, label, Language::Rust)
                    .unwrap_or_else(|e| panic!("an algorithm of {count} statements: {e}"));
            })
        });
        for (what, [short, long]) in [("statechart", statecharts), ("algorithm", algorithms)] {
            assert!(short > 0, "{what}: no row was asked, so nothing is counted");
            assert!(
                long <= short,
                "{what}: read {long} times over for its rows, and {short} times where it is short"
            );
        }
    });
}

/// Red if a source of the generator asks the XML reader for a row by itself,
/// which reads the text from its start each time.
#[test]
fn every_row_is_asked_of_the_table_of_its_document() {
    let checkout = repo_root();
    let mut sources = common::generator_sources::files(&checkout);
    sources.extend(common::generator_sources::rust_files_under(
        &checkout.join("sce-build-wasm/src"),
    ));
    let mut calls: Vec<(String, usize)> = Vec::new();
    for source in sources {
        let text = std::fs::read_to_string(&source).expect("a source is read");
        let called = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .filter(|line| line.contains(".text_pos_at("))
            .count();
        if called > 0 {
            let name = source.strip_prefix(&checkout).unwrap_or(&source);
            calls.push((name.display().to_string(), called));
        }
    }
    calls.sort();
    assert_eq!(
        calls,
        [
            // Each a test that holds a place of the generator to the reader's.
            ("sce-build/src/attribute_spelling.rs".to_string(), 1),
            ("sce-build/src/parser.rs".to_string(), 1),
            ("sce-build/src/rows.rs".to_string(), 2),
        ],
        "sce_build::rows::Placed::place_at answers where a part of a document stands"
    );
}
