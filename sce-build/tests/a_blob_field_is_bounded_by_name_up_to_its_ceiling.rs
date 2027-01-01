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
use sce_build::generator::Language;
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
    // Rust is the one lane that holds a blob.
    for &lane in Language::ALL.iter().filter(|&&l| l != Language::Rust) {
        let lane = format!("{lane:?}").to_lowercase();
        for doc in [&album, &machine] {
            refused(
                &["check", "-l", &lane],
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

/// `name` of `tests/fixtures/blob_machine`, the machine the Rust scenarios drive.
fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/blob_machine")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()))
}

/// The machine holds each bound by its name at the number the build gives it, in
/// its limits, in the reader of the field and in the assignment that narrows.
#[test]
fn a_build_moves_the_bound_of_a_reference_by_its_name() {
    for (moved, photo, cover) in [
        (&[][..], 1000, 100),
        (&["--limit", "photo_bytes=2000"], 2000, 100),
        (&["--limit", "cover_bytes=7"], 1000, 7),
    ] {
        let out = tempdir().expect("tempdir");
        let place = out.path().to_str().expect("a UTF-8 path").to_string();
        let mut args = vec!["generate", "--with-imports", "-l", "rust", "-o", &place];
        args.extend(moved);
        let added = fixture("blob_album_added.scxml");
        let shown = fixture("blob_album_shown.scxml");
        let siblings = [
            ("blob_album_added.scxml", added.as_str()),
            ("blob_album_shown.scxml", shown.as_str()),
        ];
        let (ok, wrote) = run(&args, &fixture("blob_album.scxml"), &siblings);
        assert!(ok, "{moved:?}: {wrote}");
        let unit = std::fs::read_to_string(out.path().join("probe_sm.rs")).expect("the unit");
        for needle in [
            format!("PHOTO_BYTES: u32 = {photo};"),
            format!("COVER_BYTES: u32 = {cover};"),
            format!(".blob_size({photo})"),
            format!(".blob_size({cover})"),
            format!("past the {cover} bytes the place holds ('cover_bytes')"),
        ] {
            assert!(
                unit.contains(&needle),
                "{moved:?}: no {needle:?} in:\n{unit}"
            );
        }
    }
}

/// A reference taken from a place of a larger bound is refused where it is
/// written, naming both bounds, and so is one read through an index by the
/// assignment that would narrow it. The same build that gives both places one
/// bound takes it.
#[test]
fn a_reference_is_not_written_to_a_place_of_a_smaller_bound() {
    let album = fixture("blob_album.scxml");
    let added = fixture("blob_album_added.scxml");
    let shown = fixture("blob_album_shown.scxml");
    let siblings = [
        ("blob_album_added.scxml", added.as_str()),
        ("blob_album_shown.scxml", shown.as_str()),
    ];
    let take = r#"<assign location="photo" expr="_event.data.photo"/>"#;
    let with = |variable: &str, action: &str| {
        let held = format!("{variable}\n    <data id=\"most\"");
        album
            .replacen("<data id=\"most\"", &held, 1)
            .replacen(take, action, 1)
    };
    let covers = r#"<data id="covers" sce:type="list&lt;record:Photo&gt;[2]" sce:max-size="cover_bytes=100"/>"#;
    let by_number = r#"<data id="covers" sce:type="map&lt;uint32, record:Photo&gt;[2]" sce:max-size="cover_bytes=100"/>"#;
    for (place, doc) in [
        (
            "a param",
            album.replacen(
                r#"<param name="cover" expr="cover"/>"#,
                r#"<param name="cover" expr="photo"/>"#,
                1,
            ),
        ),
        (
            "an element of a list",
            with(
                covers,
                r#"<foreach array="_event.data.others" item="other">
        <sce:append target="covers" expr="other"/>
      </foreach>"#,
            ),
        ),
        (
            "a value of a map",
            with(
                by_number,
                r#"<foreach array="_event.data.others" item="other">
        <sce:put target="covers" key="1" expr="other"/>
      </foreach>"#,
            ),
        ),
        (
            "a list taken whole",
            with(
                covers,
                r#"<assign location="covers" expr="_event.data.others"/>"#,
            ),
        ),
    ] {
        assert_ne!(doc, album, "{place} is written");
        refused(
            RUST,
            &doc,
            &siblings,
            &[
                r#""code":"scxml/static-datamodel-rule""#,
                "names a blob of at most 1000 bytes ('photo_bytes')",
                "holds one of at most 100 bytes ('cover_bytes')",
            ],
        );
        let even = [RUST, &["--limit", "cover_bytes=1000"]].concat();
        let (ok, wrote) = run(&even, &doc, &siblings);
        assert!(ok, "{place}: {wrote}");
    }
    // A value chosen between references is taken from no one place, so no bound
    // is read off it: it is no value a place of a reference takes.
    for chosen in ["photo ?? cover", "added &gt; 0 ? photo : null"] {
        let doc = album.replacen(
            r#"<assign location="cover" expr="photo"/>"#,
            &format!(r#"<assign location="cover" expr="{chosen}"/>"#),
            1,
        );
        assert_ne!(doc, album, "{chosen} is written");
        let (ok, wrote) = run(RUST, &doc, &siblings);
        assert!(!ok, "{chosen}: accepted past its bound:\n{wrote}");
    }
}

/// A text grants nothing, so no reference is read off one.
#[test]
fn a_reference_is_not_read_off_a_text() {
    let doc = machine(
        "sce-static",
        BLOB_REF_DOCUMENT,
        r#"<data id="said" sce:type="string[999]" expr="''"/>
    <data id="photo" sce:type="optional&lt;record:Photo&gt;" sce:max-size="photo_bytes=10" expr="null"/>
    <data id="why" sce:type="optional&lt;record:Refusal&gt;" expr="null"/>"#,
    )
    .replacen(
        "  <datamodel>",
        r#"  <sce:import kind="event-schema" src="sce:std/lift/refusal.scxml" as="Refusal"/>
  <datamodel>"#,
        1,
    )
    .replacen(
        r#"<transition event="go" target="done"/>"#,
        r#"<transition event="go" target="done">
      <sce:lift text="said" schema="Photo" location="photo" refusal="why"/>
    </transition>"#,
        1,
    );
    refused(RUST, &doc, &[], &[CODE, "<sce:lift>", "a text grants none"]);
}

/// Bytes that are signed or sealed hold no grant, so no record that reaches a
/// reference is, and none is read back out of them.
#[test]
fn a_reference_is_neither_signed_nor_sealed() {
    for operation in ["sign1", "verify1", "encrypt0", "decrypt0"] {
        let doc = machine("sce-static", BLOB_REF_DOCUMENT, BOUNDED).replacen(
            r#"<transition event="go" target="done"/>"#,
            &format!(
                r#"<invoke type="sce-host-cose-{operation}" id="whole" sce:payload="Photo"/>
    <transition event="go" target="done"/>"#
            ),
            1,
        );
        refused(
            RUST,
            &doc,
            &[],
            &[CODE, "<invoke id=", "signed or sealed hold no grant"],
        );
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

/// A reference a host is asked with is a place of the machine that holds one, whose
/// blob is no larger than the field's may be; one the document gives no `<param>`
/// names nothing. No text stands for one, and a list of them has no place in a
/// record of a host. Red if the record's references are judged as its entries are.
#[test]
fn a_host_is_asked_with_a_reference_the_machine_holds() {
    let print = fixture("blob_print.scxml");
    let [put, asked, answered] =
        ["put", "asked", "answered"].map(|name| fixture(&format!("blob_print_{name}.scxml")));
    let with = |asked: &str, doc: &str, lane: &str| {
        let siblings = [
            ("blob_print_put.scxml", put.as_str()),
            ("blob_print_asked.scxml", asked),
            ("blob_print_answered.scxml", answered.as_str()),
        ];
        let args = ["check", "-l", lane, "--host-invoker", "x-sce-host"];
        run(&args, doc, &siblings)
    };
    let (ok, wrote) = with(&asked, &print, "rust");
    assert!(ok, "{wrote}");
    let (ok, wrote) = with(&asked, &print, "cpp");
    assert!(!ok && wrote.contains("blob_ref.scxml"), "{wrote}");

    let param = r#"<param name="photo" expr="photo"/>"#;
    assert!(print.contains(param));
    for (given, needle) in [
        (
            r#"<param name="photo" expr="photo.name"/>"#,
            "is no place of the machine",
        ),
        (
            r#"<param name="photo" expr="'sea'"/>"#,
            "a reference to a blob",
        ),
        (
            r#"<param name="photo" expr="photo"/><param name="foto" expr="photo"/>"#,
            "foto",
        ),
    ] {
        let (ok, wrote) = with(&asked, &print.replacen(param, given, 1), "rust");
        assert!(!ok && wrote.contains(needle), "{given}: {wrote}");
    }
    let lower = asked.replacen(
        r#"<data id="photo" sce:type="record:Photo" sce:max-size="photo_bytes=1000""#,
        r#"<data id="photo" sce:type="record:Photo" sce:max-size="sheet_bytes=10""#,
        1,
    );
    let (ok, wrote) = with(&lower, &print, "rust");
    assert!(
        !ok && ["photo_bytes", "sheet_bytes"]
            .iter()
            .all(|name| wrote.contains(name)),
        "{wrote}"
    );
    let list = asked.replacen(
        r#"<data id="back" sce:type="record:Photo""#,
        r#"<data id="back" sce:type="list&lt;record:Photo&gt;[2]""#,
        1,
    );
    let (ok, wrote) = with(&list, &print, "rust");
    assert!(!ok && wrote.contains("`back`"), "{wrote}");
}
