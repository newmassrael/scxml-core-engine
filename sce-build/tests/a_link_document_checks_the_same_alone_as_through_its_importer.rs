// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A document's own judgments depend on the document alone: what an importer
//! supplies does not change whether the document is valid. Each link of
//! `tests/forge/conformance/link_events` is generated alone, in both lanes that
//! write links, as the machines that import it read it.
//!
//! The defect this holds: `<sce:closed>`, the event an instance's close posts,
//! was read as a part of the batching transmit side, so a link that declares
//! it and no `<sce:stages>` (`link_events_dialed`, `stream_header_link`) was
//! refused checked alone, and passed through the machine that imports it,
//! which reads the same element as its table's.

use std::path::{Path, PathBuf};

use sce_build::forge::model::{ForgeDocument, LinkModel};
use sce_build::forge::parser::parse_forge;
use sce_build::generator::Language;
use sce_build::DocumentLabel;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .join("tests/forge/conformance/link_events")
}

/// Every link document of the directory, by its path, with its model.
fn links() -> Vec<(PathBuf, LinkModel)> {
    let mut links = Vec::new();
    let mut entries: Vec<PathBuf> = std::fs::read_dir(fixtures())
        .expect("read the fixtures")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "scxml"))
        .collect();
    entries.sort();
    for path in entries {
        let text = std::fs::read_to_string(&path).expect("read a document");
        let name = path.file_stem().and_then(|s| s.to_str()).expect("a name");
        let label = DocumentLabel {
            identifier: name,
            diagnostic_label: name,
        };
        if let Ok(Some(ForgeDocument::Link(link))) = parse_forge(&text, label) {
            links.push((path, link));
        }
    }
    links
}

/// Each link generates alone in Rust and C11. Red if a rule of the link reads
/// a fact the importer supplies, as the batching side's read of
/// `<sce:closed>` did.
#[test]
fn every_link_fixture_generates_alone() {
    let links = links();
    assert!(
        links
            .iter()
            .any(|(path, _)| path.ends_with("link_events_dialed.scxml")),
        "the dialed link is among the fixtures"
    );
    for (path, _) in &links {
        for language in [Language::Rust, Language::C11] {
            if let Err(refused) = sce_build::compile_forge_file(
                path,
                language,
                &[],
                &sce_build::ForgeCompileOptions::default(),
            ) {
                panic!(
                    "{} is refused alone for {language:?}: {}",
                    path.display(),
                    refused.error
                );
            }
        }
    }
}

/// `<sce:closed>` is an event of an instance, read into the link's table
/// whether the link batches or not.
#[test]
fn an_instance_s_closed_is_read_as_its_table_s() {
    let links = links();
    let dialed = links
        .iter()
        .find(|(path, _)| path.ends_with("link_events_dialed.scxml"))
        .map(|(_, link)| link)
        .expect("the dialed link");
    assert!(
        dialed.tx.stages.is_none(),
        "the dialed link batches nothing"
    );
    assert!(
        dialed.instances.closed.is_some(),
        "its <sce:closed> is its table's"
    );
}
