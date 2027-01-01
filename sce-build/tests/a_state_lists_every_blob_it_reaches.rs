// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0153, step 4: the build prints where a state of a machine holds a
//! reference to a blob, at every depth D4 names, so that the write that keeps the
//! state names every blob it reaches. What the runtime lists by it, of a machine
//! that runs, is held by `backends/rust/scenarios/src/blob.rs`.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::error::{GenerateError, NotServed};
use sce_build::generator::{self, Language};
use sce_build::model::SCXMLModel;
use sce_build::parser::SCXMLParser;

use tempfile::tempdir;

/// The unit `sce-codegen generate -l rust` writes of the document at `path`.
fn unit(path: &Path) -> String {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf();
    let out_dir = tempdir().expect("tempdir");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(root)
        .args(["generate", "--with-imports", "-l", "rust", "-o"])
        .arg(out_dir.path())
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    assert!(
        out.status.success(),
        "{}: {}",
        path.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    let stem = path.file_stem().expect("a file").to_string_lossy();
    std::fs::read_to_string(out_dir.path().join(format!("{stem}_sm.rs"))).expect("the unit")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Each place `unit` names in the list `list` of its `BLOBS`: what it is below,
/// and its steps with the runtime's path taken off.
fn places(unit: &str, list: &str) -> Vec<(String, String)> {
    let blobs = unit
        .split_once("const BLOBS:")
        .unwrap_or_else(|| panic!("no BLOBS in:\n{unit}"))
        .1;
    let list = blobs
        .lines()
        .find_map(|line| line.trim().strip_prefix(&format!("{list}: &[")))
        .unwrap_or_else(|| panic!("no list `{list}` in:\n{blobs}"));
    list.split("BlobPlace { of: \"")
        .skip(1)
        .map(|place| {
            let (of, path) = place.split_once("\", path: &[").expect("a path");
            let path = path.split_once("] }").expect("its end").0;
            (
                of.to_string(),
                path.replace("::sce_rust_runtime::saved_state::HeldStep::", ""),
            )
        })
        .collect()
}

fn named(places: &[(&str, &str)]) -> Vec<(String, String)> {
    places
        .iter()
        .map(|(of, path)| (of.to_string(), path.to_string()))
        .collect()
}

/// A variable that is a reference, a record's field, an element of a list, a value
/// of a map and a case of a union are each named, and so is a reference in the data
/// of an event the machine is sent or sends; a case that holds none is not.
#[test]
fn a_machine_prints_the_place_of_every_reference_its_state_holds() {
    let unit = unit(&fixture("blob_machine/blob_shelf.scxml"));
    let pictured = r#"Case { tag: "kind", variant: "pictured" }"#;
    let item = |before: &str| {
        [
            format!(r#"{before}Field("photo")"#),
            format!(r#"{before}Field("more"), Items"#),
        ]
    };
    let of_item = item("");
    let of_fact = item(&format!("{pictured}, "));
    assert_eq!(
        places(&unit, "variables"),
        named(&[
            ("cover", ""),
            ("item", &of_item[0]),
            ("item", &of_item[1]),
            ("photos", "Items"),
            ("numbered", "Items, Part(1)"),
            ("fact", &of_fact[0]),
            ("fact", &of_fact[1]),
        ])
    );
    let put_item = item(r#"Field("item"), "#);
    let put_fact = item(&format!(r#"Field("fact"), {pictured}, "#));
    assert_eq!(
        places(&unit, "events"),
        named(&[
            ("host.blob.ref", ""),
            ("shelf.item", &of_item[0]),
            ("shelf.item", &of_item[1]),
            ("shelf.put", r#"Field("cover")"#),
            ("shelf.put", &put_item[0]),
            ("shelf.put", &put_item[1]),
            ("shelf.put", r#"Field("photos"), Items"#),
            ("shelf.put", &put_fact[0]),
            ("shelf.put", &put_fact[1]),
            ("shelf.shown", r#"Field("cover")"#),
        ])
    );
    assert!(
        unit.contains(r#"ChildBlobPlaces { invoke: "loan", document: "#),
        "the child that holds one is named:\n{unit}"
    );
}

/// docs/adr/0153, D3: each send of an event whose data may hold a reference passes
/// the door where it leaves the session, the two of `shelf.shown` and no other.
#[test]
fn a_send_of_an_event_that_carries_a_reference_passes_the_door() {
    let unit = unit(&fixture("blob_machine/blob_shelf.scxml"));
    let crossings = unit.matches("engine.blobs_sent(").count();
    let of_shown =
        r#"engine.blobs_sent(self.session_id.as_deref().unwrap_or(""), "shelf.shown", event_data)"#;
    assert_eq!(unit.matches(of_shown).count(), 2, "{unit}");
    assert_eq!(crossings, 2);
}

/// A machine that sends an exchange with `params` and holds no reference itself.
fn asking(params: &str) -> String {
    let given = [
        ("method", "'POST'"),
        ("url", "'https://api.example.com/photos'"),
        ("headers", "''"),
        ("body", "''"),
        ("retry_max", "0"),
        ("retry_initial_ms", "0"),
        ("retry_max_ms", "0"),
        ("retry_multiplier_milli", "1000"),
        ("idempotent", "true"),
        ("credential", "''"),
    ]
    .map(|(name, value)| format!("<param name=\"{name}\" expr=\"{value}\"/>"))
    .concat();
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="asking" datamodel="sce-static" name="asks">
  <sce:import kind="event-schema" src="sce:std/host/http_exchange_request.scxml" as="Request"/>
  <sce:import kind="event-schema" src="sce:std/host/http_exchange_result.scxml" as="Answer"/>
  <datamodel>
    <data id="status" sce:type="uint16" expr="0"/>
    <data id="whole" sce:type="bool" expr="true"/>
  </datamodel>
  <state id="asking">
    <invoke type="sce-host-http-exchange" id="sent" sce:request="Request" sce:result="Answer">
      {given}{params}
    </invoke>
    <transition event="done.invoke.sent" target="asked">
      <assign location="status" expr="_event.data.status"/>
    </transition>
  </state>
  <final id="asked"/>
</scxml>"#
    )
}

/// docs/adr/0153, D4: what a host may be asked with and may answer names its blobs
/// where the document lets it: a field no `<param>` gives names nothing, and an
/// exchange whose `response_to_blob` is written `false` answers with none, while one
/// that is computed may. Red if a place is read off the library's record alone: every
/// machine that sends an exchange would then keep a list of blobs that is empty for
/// good.
#[test]
fn an_exchange_names_its_blobs_where_its_document_lets_it() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("asks.scxml");
    let of = |params: &str| {
        std::fs::write(&path, asking(params)).expect("the document");
        unit(&path)
    };
    let none = of(r#"<param name="response_to_blob" expr="false"/>"#);
    assert!(!none.contains("BLOBS"), "{none}");
    for asked in ["true", "whole"] {
        let streamed = of(&format!(
            r#"<param name="response_to_blob" expr="{asked}"/>"#
        ));
        assert!(places(&streamed, "requests").is_empty());
        assert_eq!(
            places(&streamed, "events"),
            named(&[("done.invoke.sent", r#"Field("body_blob")"#)])
        );
    }
}

/// docs/adr/0150, D4: the blobs of the form an exchange sends are places of the
/// request, below its one field, at every depth of the form's record. Red if the
/// request's places are read off the library's record alone, where a form is a
/// text: a saved state would then name no blob of an exchange that is under way.
#[test]
fn an_exchange_names_the_blobs_of_its_form() {
    let unit = unit(&fixture("blob_machine/blob_form.scxml"));
    assert_eq!(
        places(&unit, "requests"),
        named(&[
            ("sce-host-http-exchange", r#"Field("form"), Field("photo")"#),
            (
                "sce-host-http-exchange",
                r#"Field("form"), Field("pages"), Items"#
            ),
        ])
    );
}

/// A machine whose types reach no reference, and whose child's reach none, is
/// printed as it was before there were any.
#[test]
fn a_machine_that_reaches_no_blob_prints_no_place() {
    for name in [
        "decimal_machine/decimal_order.scxml",
        "decimal_machine/decimal_split.scxml",
    ] {
        let unit = unit(&fixture(name));
        assert!(!unit.contains("BLOBS"), "{name}:\n{unit}");
        assert!(!unit.contains("blobs_sent"), "{name}:\n{unit}");
    }
}

/// The document at `path`, read and analyzed as a caller of the library reads
/// one before it generates it.
fn model(path: &Path) -> SCXMLModel {
    let label = path.to_str().expect("a path of text");
    let mut model = SCXMLParser::new()
        .parse_file(label)
        .unwrap_or_else(|refused| panic!("{label}: {refused}"));
    sce_build::analyzer::analyze(&mut model, label);
    model
}

/// What each library entry point of the backends answers of `model`, by the
/// lane it writes. The template directory does not exist and the template
/// strings are none, so an entry that reads a template before it refuses
/// answers that the template is missing.
fn entries(model: &SCXMLModel) -> [(Language, &'static str, Option<GenerateError>); 14] {
    let nowhere = Path::new("no-template-directory");
    [
        (
            Language::Rust,
            "generate",
            generator::generate(model, nowhere, false).err(),
        ),
        (
            Language::Rust,
            "generate_with_templates",
            generator::generate_with_templates(model, &[], false).err(),
        ),
        (
            Language::Cpp,
            "generate_cpp",
            generator::generate_cpp(model, nowhere, "fixture", None).err(),
        ),
        (
            Language::Cpp,
            "generate_cpp_with_templates",
            generator::generate_cpp_with_templates(model, &[], "fixture").err(),
        ),
        (
            Language::C11,
            "generate_c11",
            generator::generate_c11(model, nowhere, "fixture", None).err(),
        ),
        (
            Language::C11,
            "generate_c11_with_templates",
            generator::generate_c11_with_templates(model, &[], "fixture").err(),
        ),
        (
            Language::Kotlin,
            "generate_kotlin",
            generator::generate_kotlin(model, nowhere, None).err(),
        ),
        (
            Language::Kotlin,
            "generate_kotlin_with_templates",
            generator::generate_kotlin_with_templates(model, &[], None).err(),
        ),
        (
            Language::Go,
            "generate_go",
            generator::generate_go(model, nowhere).err(),
        ),
        (
            Language::Go,
            "generate_go_with_templates",
            generator::generate_go_with_templates(model, &[]).err(),
        ),
        (
            Language::Swift,
            "generate_swift",
            generator::generate_swift(model, nowhere).err(),
        ),
        (
            Language::Swift,
            "generate_swift_with_templates",
            generator::generate_swift_with_templates(model, &[]).err(),
        ),
        (
            Language::Python,
            "generate_python",
            generator::generate_python(model, nowhere).err(),
        ),
        (
            Language::Python,
            "generate_python_with_templates",
            generator::generate_python_with_templates(model, &[]).err(),
        ),
    ]
}

/// docs/adr/0153, D9: a library caller is refused a machine that holds a
/// reference to a blob for every lane but Rust, by the record, as the command
/// refuses it. Red where an entry writes such a machine, panics over it, or
/// reads a template before it refuses.
#[test]
fn every_library_entry_of_a_lane_without_blobs_refuses_a_machine_that_holds_one() {
    let model = model(&fixture("blob_machine/blob_shelf.scxml"));
    for (language, entry, refused) in entries(&model) {
        let named = matches!(
            refused,
            Some(GenerateError::CodegenStandardHostTypeNotServed {
                what: NotServed::Record { .. },
                ..
            })
        );
        assert_eq!(named, language != Language::Rust, "{entry}: {refused:?}");
    }
}

/// docs/adr/0185, D8: the same holds of a construct only some lanes write, a
/// print. Red where an entry asks what a lane runs and not what it writes.
#[test]
fn every_library_entry_of_a_lane_without_a_printer_refuses_a_print() {
    let model = model(&fixture("static_datamodel/static_print.scxml"));
    for (language, entry, refused) in entries(&model) {
        let named = matches!(
            refused,
            Some(GenerateError::CodegenTextCodecNotServed { .. })
        );
        assert_eq!(named, language != Language::Rust, "{entry}: {refused:?}");
    }
}
