// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A host that is generic over the document reads what a machine publishes through
//! `PersistentPolicy::published` (docs/adr/0117, D11): the page's node tells a surface each
//! snapshot by it. The generator writes it from the variables the document declares
//! `sce:direction="out"`, by the writer a saved state holds them by, and from no other, so a
//! page is never told a variable the machine keeps to itself. What a node does with it is held
//! by `sce-rust-mesh`'s `page` module and the browser node's kit.

use std::path::{Path, PathBuf};
use std::process::Command;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel")
}

fn scratch(label: &str) -> PathBuf {
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// The Rust `sce-codegen generate` writes for `document`, every file it wrote joined.
fn rust_of(label: &str, document: &Path) -> String {
    let dir = scratch(label);
    let out = Command::new(sce_codegen_bin())
        .arg("generate")
        .arg(document)
        .arg("-l")
        .arg("rust")
        .arg("-o")
        .arg(&dir)
        .output()
        .expect("run sce-codegen generate");
    assert!(
        out.status.success(),
        "{} generates for Rust: {}",
        document.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    let mut written: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("the output directory is readable")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    written.sort();
    let code = written
        .iter()
        .map(|path| std::fs::read_to_string(path).expect("a generated file is readable"))
        .collect::<Vec<_>>()
        .join("\n");
    let _ = std::fs::remove_dir_all(&dir);
    code
}

/// The body of the generated `published`: from its signature to the next function of the impl.
fn published_of(code: &str) -> &str {
    let start = code
        .find("fn published(")
        .unwrap_or_else(|| panic!("no published in the generated machine:\n{code}"));
    let end = code[start..]
        .find("fn restore_in_place")
        .map_or(code.len(), |at| start + at);
    &code[start..end]
}

/// The ids `PUBLISHED` names in `published`, in the order it names them.
fn published_ids(published: &str) -> Vec<String> {
    let start = published
        .find("const PUBLISHED")
        .unwrap_or_else(|| panic!("published names no PUBLISHED:\n{published}"));
    let list = &published[start..];
    let list = &list[list.find("= &[").expect("PUBLISHED is a list") + 4..];
    let list = &list[..list.find("];").expect("the list closes")];
    list.split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(|id| id.trim_matches('"').to_string())
        .collect()
}

/// `text` with no whitespace, so what is asserted of the code holds however it is laid out.
fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// `static_optional` publishes every variable but `huge`, which it keeps to itself:
/// `published` names those, in document order, and not `huge`, and reads them by the writer of
/// the saved state. Red if the template's `PUBLISHED` is written from `static_fields` (`huge`
/// named) or reads the policy's fields by another writer.
#[test]
fn published_names_what_the_document_publishes_and_nothing_it_keeps() {
    let code = rust_of("published", &fixtures().join("static_optional.scxml"));
    let published = published_of(&code);
    assert_eq!(
        published_ids(published),
        [
            "due",
            "other",
            "title",
            "status",
            "item",
            "items",
            "days",
            "following",
            "late",
            "early",
            "label",
            "plain",
            "kept",
            "listed",
            "missing",
            "same",
            "absent",
            "statusDone",
            "echoed",
            "echoTitle",
            "echoStatus",
            "fallbacks",
            "errors",
        ],
        "published does not name the published variables in document order:\n{published}"
    );
    let squeezed = squeezed(published);
    assert!(
        squeezed.contains("engine.policy().saved_variables()")
            && squeezed.contains("variables.retain(|(id,_)|PUBLISHED.contains(&id.as_str()));"),
        "published does not read the variables by the writer of the saved state:\n{published}"
    );
}

/// A document that publishes nothing answers no variable, and reads nothing of the engine it is
/// given. Red if the template writes the filtering body for a document with no published
/// variable, which names an empty `PUBLISHED`.
#[test]
fn a_document_that_publishes_nothing_answers_none() {
    let dir = scratch("unpublished-doc");
    let document = dir.join("kept.scxml");
    std::fs::write(
        &document,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0"
       initial="a" datamodel="sce-static" name="kept">
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="a">
    <transition event="go" type="internal">
      <assign location="count" expr="count + 1"/>
    </transition>
  </state>
</scxml>
"#,
    )
    .expect("write the document");
    let code = rust_of("unpublished", &document);
    let _ = std::fs::remove_dir_all(&dir);
    let published = published_of(&code);
    let squeezed = squeezed(published);
    assert!(
        squeezed.contains("_engine:&Engine<Self>") && squeezed.contains("Vec::new()"),
        "a document that publishes nothing is not answered none:\n{published}"
    );
    assert!(
        !published.contains("PUBLISHED"),
        "a document that publishes nothing names what it publishes:\n{published}"
    );
}
