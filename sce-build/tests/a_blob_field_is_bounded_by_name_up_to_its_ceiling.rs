// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A reference to a blob stands in a place that states the most bytes the blob
//! may hold, by a name a build moves it by, up to 2^30 (docs/adr/0153, D7); and
//! in no place the build cannot list it from (D3, D9).

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::blob_ref::BLOB_REF_DOCUMENT;
use sce_build::forge::model::ForgeDocument;
use sce_build::forge::{pseudo, unpseudo};
use tempfile::tempdir;

/// `sce-codegen <args…> <doc>` with JSON diagnostics: whether it succeeded, and
/// everything it wrote.
fn run(args: &[&str], doc: &str, siblings: &[(&str, &str)]) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in siblings {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf();
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(root)
        .arg("--error-format=json")
        .args(args)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// An event schema whose field `photo` is written by `field`, attributes of its
/// `<data>`.
fn schema(field: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe" sce:event-name="photo.added">
  <sce:import kind="event-schema" src="{BLOB_REF_DOCUMENT}" as="Photo"/>
  <datamodel>
    <data id="photo" {field} sce:direction="in"/>
  </datamodel>
</scxml>
"#
    )
}

/// A statechart under `datamodel` that imports the document `src` of the kind
/// event-schema as `Photo` and declares the variable `photo` by `data`.
fn machine(datamodel: &str, src: &str, data: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="{datamodel}" name="probe">
  <sce:import kind="event-schema" src="{src}" as="Photo"/>
  <datamodel>
    {data}
  </datamodel>
  <state id="idle"><transition event="go" target="done"/></state>
  <final id="done"/>
</scxml>
"#
    )
}

/// A variable of the record, whose bound is written and whose every field is given.
const BOUNDED: &str = r#"<data id="photo" sce:type="record:Photo" sce:max-size="photo_bytes=10">
      <sce:set name="handle" expr="''"/>
      <sce:set name="size" expr="0"/>
      <sce:set name="sha256" expr="''"/>
      <sce:set name="media_type" expr="''"/>
      <sce:set name="name" expr="''"/>
    </data>"#;

fn refused(args: &[&str], doc: &str, siblings: &[(&str, &str)], needles: &[&str]) {
    let (ok, wrote) = run(args, doc, siblings);
    assert!(!ok, "accepted:\n{doc}\n{wrote}");
    for needle in needles {
        assert!(wrote.contains(needle), "no {needle:?} in:\n{wrote}");
    }
}

const RUST: &[&str] = &["check", "-l", "rust"];
const CODE: &str = r#""code":"validation/blob-reference""#;

/// The bound has its two spellings, in a field and in a variable, whatever
/// type of the place holds the reference; the count of a list or a map of them
/// is in the type. Red where `sce:max-size` is read as a bound of the map.
#[test]
fn a_bound_stands_beside_every_type_that_holds_a_reference() {
    for field in [
        r#"sce:type="record:Photo" sce:max-size="photo_bytes=1073741824""#,
        r#"sce:type="record:Photo" sce:max-size="10" sce:limit="photo_bytes""#,
        r#"sce:type="optional&lt;record:Photo&gt;" sce:max-size="photo_bytes=10""#,
        r#"sce:type="list&lt;record:Photo&gt;[photos=3]" sce:max-size="photo_bytes=10""#,
    ] {
        let (ok, wrote) = run(RUST, &schema(field), &[]);
        assert!(ok, "{field}:\n{wrote}");
    }
    let (ok, wrote) = run(
        RUST,
        &machine("sce-static", BLOB_REF_DOCUMENT, BOUNDED),
        &[],
    );
    assert!(ok, "{wrote}");
    for ty in [
        r#""optional&lt;record:Photo&gt;" expr="null""#,
        r#""list&lt;record:Photo&gt;[3]""#,
        r#""map&lt;uint32, record:Photo&gt;[3]""#,
    ] {
        let data = format!(r#"<data id="photo" sce:type={ty} sce:max-size="photo_bytes=10"/>"#);
        let (ok, wrote) = run(RUST, &machine("sce-static", BLOB_REF_DOCUMENT, &data), &[]);
        assert!(ok, "{ty}:\n{wrote}");
    }
}

/// A place that states no bound, or one no build can move, is refused, and so
/// is the count of a list written where the bound's name would be read for it.
#[test]
fn a_bound_has_no_default_and_has_a_name() {
    for (field, needle) in [
        (r#"sce:type="record:Photo""#, "is not written"),
        (
            r#"sce:type="optional&lt;record:Photo&gt;""#,
            "is not written",
        ),
        (
            r#"sce:type="record:Photo" sce:max-size="10""#,
            "has a name a build moves it by",
        ),
        (
            r#"sce:type="list&lt;record:Photo&gt;" sce:max-count="3" sce:max-size="photo_bytes=10""#,
            "whose count is written in the type",
        ),
    ] {
        refused(RUST, &schema(field), &[], &[CODE, needle]);
    }
    for (data, needle) in [
        (
            r#"<data id="photo" sce:type="record:Photo"/>"#,
            "is not written",
        ),
        (
            r#"<data id="photo" sce:type="record:Photo" sce:max-size="10"/>"#,
            "has a name a build moves it by",
        ),
    ] {
        let doc = machine("sce-static", BLOB_REF_DOCUMENT, data);
        refused(RUST, &doc, &[], &[CODE, needle]);
    }
}

/// 2^30 is the ceiling, for the number a document writes and for the one a
/// build gives its name.
#[test]
fn a_bound_is_refused_above_the_ceiling() {
    let above = schema(r#"sce:type="record:Photo" sce:max-size="photo_bytes=1073741825""#);
    refused(RUST, &above, &[], &[CODE, "at most 1073741824 bytes"]);
    let moved = ["check", "-l", "rust", "--limit", "photo_bytes=1073741825"];
    let doc = machine("sce-static", BLOB_REF_DOCUMENT, BOUNDED);
    refused(
        &moved,
        &doc,
        &[],
        &[CODE, "gives 'photo_bytes' the number 1073741825"],
    );
}

/// What the build could not list a reference in, or no store granted, holds
/// none: a machine whose values have no type, at any depth of what it imports; a
/// value the deployment supplies; a document with no place for the bound.
#[test]
fn a_reference_stands_only_where_the_build_lists_it() {
    let album = schema(r#"sce:type="record:Photo" sce:max-size="photo_bytes=10""#);
    let album = [("album.scxml", album.as_str())];
    for datamodel in ["ecmascript", "sce-static"] {
        let held = r#"<data id="count"/>"#;
        let typed = r#"<data id="count" sce:type="uint32" expr="0"/>"#;
        let data = if datamodel == "sce-static" {
            typed
        } else {
            held
        };
        for src in [BLOB_REF_DOCUMENT, "album.scxml"] {
            let doc = machine(datamodel, src, data);
            if datamodel == "sce-static" {
                let (ok, wrote) = run(RUST, &doc, &album);
                assert!(ok, "{src}:\n{wrote}");
            } else {
                refused(RUST, &doc, &album, &[CODE, "no value has a type", src]);
            }
        }
    }
    for (src, bound) in [
        (BLOB_REF_DOCUMENT, r#" sce:max-size="photo_bytes=10""#),
        ("album.scxml", ""),
    ] {
        let data =
            format!(r#"<data id="photo" sce:type="record:Photo"{bound} sce:from="deployment"/>"#);
        let doc = machine("sce-static", src, &data);
        refused(RUST, &doc, &album, &[CODE, "no store granted"]);
    }
    let union = format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="union" name="probe">
  <sce:import kind="event-schema" src="{BLOB_REF_DOCUMENT}" as="Photo"/>
</scxml>
"#
    );
    refused(RUST, &union, &[], &[CODE, "has no place for that bound"]);
}

/// Every lane but Rust refuses a machine and a schema whose types reach a
/// reference, by the record.
#[test]
fn a_lane_that_holds_no_blob_refuses_the_document() {
    let album = schema(r#"sce:type="record:Photo" sce:max-size="photo_bytes=10""#);
    let typed = r#"<data id="count" sce:type="uint32" expr="0"/>"#;
    let machine = machine("sce-static", "album.scxml", typed);
    for lane in ["cpp", "kotlin", "python", "go", "swift", "c11"] {
        for doc in [&album, &machine] {
            refused(
                &["check", "-l", lane],
                doc,
                &[("album.scxml", &album)],
                &[
                    "codegen/standard-host-type-not-served",
                    "reaches the standard record 'sce:std/host/blob_ref.scxml'",
                    "it is served on rust",
                ],
            );
        }
    }
}

/// A page of the machine says the variable's bound, and reads back as the page.
#[test]
fn a_page_says_the_bound_of_a_variable() {
    let doc = machine("sce-static", BLOB_REF_DOCUMENT, BOUNDED);
    let dir = tempdir().expect("tempdir");
    let label = sce_build::DocumentLabel {
        identifier: "probe",
        diagnostic_label: "probe.scxml",
    };
    let model = sce_build::parser::SCXMLParser::new()
        .parse_string_with_label(&doc, label, Some(dir.path()))
        .expect("the machine parses");
    let page = pseudo::render(&ForgeDocument::Statechart(Box::new(model))).expect("a page");
    assert!(page.contains(" max-size photo_bytes=10"), "{page}");
    let read = unpseudo::parse(&page).expect("the page reads");
    assert_eq!(pseudo::render(&read).expect("the page again"), page);
}
