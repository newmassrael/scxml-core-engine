// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A refusal of a pair a `<content expr>` gives is said of that `<content
//! expr>` and placed on it: the pairs the send carries are made of the
//! content's record, and no `<param>` the author did not write is named.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::{tempdir, TempDir};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A slot: a number and a list.
const SLOT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_slot" sce:event-name="slot.held">
  <datamodel>
    <data id="id" sce:type="uint32" sce:direction="in"/>
    <data id="tags" sce:type="list&lt;string[8]&gt;[4]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A list of slots.
const LISTING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe_listing" sce:event-name="listing.held">
  <sce:import src="probe_slot.scxml" kind="event-schema" as="Slot"/>
  <datamodel>
    <data id="slots" sce:type="list&lt;record:Slot&gt;[2]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// Every document a probe may import, by the file it is written to.
const DOCUMENTS: [(&str, &str); 2] = [("probe_slot.scxml", SLOT), ("probe_listing.scxml", LISTING)];

/// A `sce-static` statechart that imports `imports` (each a file of
/// [`DOCUMENTS`], its kind and its alias) and nothing else, holds `data` and is
/// in the state `relaying`, whose content is `transitions`.
fn statechart(imports: &[(&str, &str, &str)], data: &str, transitions: &str) -> String {
    let imports: Vec<String> = imports
        .iter()
        .map(|(file, kind, alias)| {
            format!(r#"  <sce:import kind="{kind}" src="{file}" as="{alias}"/>"#)
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="relaying" datamodel="sce-static" name="probe">
{}
  <datamodel>
    <data id="relays" sce:type="uint32" expr="0"/>
    {data}
  </datamodel>
  <state id="relaying">
    {transitions}
  </state>
</scxml>
"#,
        imports.join("\n")
    )
}

/// A transition on `event` that sends `sent` with `content` as its
/// `<content expr>`.
fn relay(event: &str, sent: &str, content: &str) -> String {
    format!(
        r#"<transition event="{event}" type="internal">
      <assign location="relays" expr="relays + 1"/>
      <send event="{sent}">
        <content expr="{content}"/>
      </send>
    </transition>"#
    )
}

/// `document` written as `probe.scxml` beside every document of [`DOCUMENTS`],
/// in a directory that lives as long as what is returned.
fn written(document: &str) -> (TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    for (file, text) in DOCUMENTS {
        std::fs::write(dir.path().join(file), text).expect("write a document");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, document).expect("write the probe");
    (dir, path)
}

/// `sce-codegen check -l rust` over `document`, and whether it succeeded, with
/// what it said.
fn check(document: &str) -> (bool, String) {
    let (_dir, path) = written(document);
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["check", "-l", "rust"])
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// The line (1-based) of the first line of `text` that contains `needle`.
fn line_of(text: &str, needle: &str) -> u64 {
    text.lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("`{needle}` is on no line of the text")) as u64
        + 1
}

/// A record read through an index, sent whole: its list field would be read
/// through the index, which no send does (docs/adr/0086, section 7.3), and the
/// refusal is said of the `<content expr>` the author wrote, on its line, never of
/// a `<param>` the pairs of the record were made into.
#[test]
fn a_refused_field_of_a_content_record_names_the_content_where_it_is() {
    let document = statechart(
        &[
            ("probe_listing.scxml", "event-schema", "Listing"),
            ("probe_slot.scxml", "event-schema", "Slot"),
        ],
        "",
        &relay("listing.held", "slot.held", "_event.data.slots[0]"),
    );
    let (ok, out) = check(&document);
    assert!(
        !ok,
        "a composed value read through an index is not sent:\n{out}"
    );
    let diagnostic: serde_json::Value = out
        .lines()
        .filter(|line| line.starts_with('{'))
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|diagnostic| diagnostic["code"] == "scxml/static-datamodel-rule")
        .unwrap_or_else(|| panic!("no scxml/static-datamodel-rule diagnostic in:\n{out}"));
    let message = diagnostic["message"].as_str().unwrap_or_default();
    assert!(
        message.contains(
            r#"<content expr="_event.data.slots[0]"> of <send event="slot.held">, its field `tags`"#
        ),
        "the refusal names the content the author wrote: {diagnostic}"
    );
    assert!(
        !message.contains("<param name="),
        "no param the author did not write is named: {diagnostic}"
    );
    assert_eq!(
        diagnostic["location"]["line"],
        line_of(&document, r#"<content expr="_event.data.slots[0]""#),
        "the refusal is placed on the content: {diagnostic}"
    );
}
