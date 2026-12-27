// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! An event schema's field holds any type of the one type grammar
//! (docs/adr/0086, section 1), and a position that does not lower a
//! composition yet refuses it by name where it reads the schema (section 7.3).
//!
//! # What is held
//!
//! * The parser reads a list of records that hold lists, a list of lists, a
//!   list of an enum, a list of optional values and an optional list as the
//!   field's type, every bound inside it, and its bound names (`[name=N]`).
//! * The revision rules of a composed field (section 10): a list a later
//!   revision adds takes no default and reads empty; a record a later revision
//!   adds is refused, since no literal spells one; a default on a composition is
//!   refused at the attribute.
//! * A composed field holds no one value, so it declares no quantity and no
//!   retained initial value.
//! * A statechart holds an imported schema whole and takes its event on every
//!   target. Each use that reads the schema one entry per field is refused by
//!   name with `generate/unsupported-feature`, naming the field, the type and
//!   the position: a `<raise>` of the event on every target and a `<send>` of
//!   it where no `<send>` of one is lowered (a backend whose row sends one
//!   lowers it, section 5.3, `a_statechart_sends_a_composed_value_by_its_name`),
//!   and a host-run record that holds a composition at any depth. So is an
//!   algorithm that names such a record. A read of `_event.data` on a
//!   transition taken on the event is lowered by each backend whose row of the
//!   one table of what is lowered reads it (`ComposedLowering::of`), and
//!   refused by every other backend by its own name; so is a variable of an
//!   optional such record, by its row's `records`, and a variable that lists
//!   such records, by its row's `record_lists`.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::composed_lowering::{check_of, checked_backends};
use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::{ForgeDocument, SceType};
use sce_build::forge::value_type::{Bound, ValueType};
use sce_build::DocumentLabel;
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/static_datamodel")
}

fn code_of(refusal: &Located<ForgeError>) -> String {
    serde_json::to_value(refusal.error.to_diagnostics()[0].code)
        .expect("a code serialises")
        .as_str()
        .expect("a code is a string")
        .to_string()
}

/// `document` read as the forge parser reads it.
fn parsed(document: &str) -> Result<ForgeDocument, Located<ForgeError>> {
    sce_build::forge::parser::parse_forge_with_imports(document, DocumentLabel::symmetric("probe"))
        .map(|parsed| parsed.expect("a forge document").document)
}

/// An event schema of revision 2 whose one field `f` is typed `ty` (as the
/// document spells it, `<` escaped) and carries `extra` attributes.
fn schema_with(ty: &str, extra: &str) -> String {
    let ty = ty.replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="probe" sce:event-name="probe.sent" sce:revision="2">
  <sce:import kind="event-schema" src="event_batch_item.scxml" as="Item"/>
  <datamodel>
    <data id="first" sce:type="uint8" sce:direction="in"/>
    <data id="f" sce:type="{ty}" {extra} sce:direction="in"/>
  </datamodel>
</scxml>
"#
    )
}

fn list(elem: ValueType, max: Bound) -> ValueType {
    ValueType::List {
        elem: Box::new(elem),
        max,
    }
}

#[test]
fn a_field_holds_a_composition_of_any_depth_every_bound_inside_it() {
    let text = std::fs::read_to_string(fixtures().join("event_batch.scxml")).expect("the fixture");
    let Ok(ForgeDocument::EventSchema(schema)) = parsed(&text) else {
        panic!("event_batch is an event schema")
    };
    let declared = |id: &str| {
        schema
            .fields
            .iter()
            .find(|f| f.id == id)
            .unwrap_or_else(|| panic!("the field `{id}`"))
    };
    assert_eq!(
        declared("items").sce_type,
        list(
            ValueType::Record {
                alias: "Item".into()
            },
            Bound::named("batch_items", 3)
        )
    );
    assert_eq!(
        declared("grid").sce_type,
        list(
            list(ValueType::Scalar(SceType::Uint8), Bound::of(2)),
            Bound::of(2)
        )
    );
    assert_eq!(
        declared("maybe").sce_type,
        list(
            ValueType::Optional {
                elem: Box::new(ValueType::Scalar(SceType::Uint16))
            },
            Bound::of(2)
        )
    );
    assert_eq!(
        declared("spare").sce_type,
        ValueType::Optional {
            elem: Box::new(list(ValueType::Scalar(SceType::Uint8), Bound::of(2)))
        }
    );
    // A list the second revision added takes no default: it reads empty.
    let late = declared("late");
    assert_eq!(late.since, Some(2));
    assert_eq!(late.default, None);
    // No bound stands beside the type: every one is inside it.
    assert!(schema.fields.iter().all(|f| f.max_size.is_none()));
    // The leaf view names the first composed field.
    let composed = schema.entry_schema().expect_err("a composed schema");
    assert_eq!(composed.field, "items");
    assert_eq!(composed.composition.constructor, "list");
}

#[test]
fn a_list_a_later_revision_adds_takes_no_default() {
    let refusal = parsed(&schema_with(
        "list<uint8>[2]",
        r#"sce:since="2" sce:default="0""#,
    ))
    .expect_err("a default on a list");
    assert_eq!(code_of(&refusal), "validation/attribute-rule-violated");
    let said = refusal.to_string();
    assert!(said.contains("sce:default"), "{said}");
    assert!(said.contains("reads empty"), "{said}");
}

#[test]
fn a_record_a_later_revision_adds_is_refused_at_its_revision() {
    let refusal = parsed(&schema_with("record:Item", r#"sce:since="2""#))
        .expect_err("a record has no literal default");
    assert_eq!(code_of(&refusal), "validation/attribute-rule-violated");
    assert!(refusal.to_string().contains("sce:since"), "{refusal}");
    // Declared optional, it reads absent.
    assert!(parsed(&schema_with("optional<record:Item>", r#"sce:since="2""#)).is_ok());
}

#[test]
fn a_default_on_a_composition_is_refused_at_the_attribute() {
    let refusal = parsed(&schema_with(
        "optional<list<uint8>[2]>",
        r#"sce:since="2" sce:default="1""#,
    ))
    .expect_err("no literal spells a list");
    assert_eq!(code_of(&refusal), "validation/attribute-rule-violated");
    assert!(
        refusal.to_string().contains("no literal spells"),
        "{refusal}"
    );
}

#[test]
fn a_composed_field_holds_no_quantity_and_no_initial_value() {
    for extra in [r#"sce:quantity="m""#, r#"sce:retain="nvm" sce:initial="0""#] {
        let refusal = parsed(&schema_with("list<uint8>[2]", extra)).expect_err(extra);
        assert_eq!(
            code_of(&refusal),
            "validation/attribute-rule-violated",
            "{extra}"
        );
        assert!(refusal.to_string().contains("holds one value"), "{refusal}");
    }
}

/// `sce-codegen <args> <file>` over `documents` written beside the batch
/// fixtures, and whether it succeeded, with what it said.
fn run(args: &[&str], documents: &[(&str, &str)], file: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for name in [
        "enum_signal_level.scxml",
        "event_batch_item.scxml",
        "event_batch.scxml",
    ] {
        std::fs::copy(fixtures().join(name), dir.path().join(name)).expect("copy a sibling");
    }
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let out_dir = tempdir().expect("tempdir");
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(dir.path().join(file));
    // Only a generation writes files.
    if args.first() == Some(&"generate") {
        command.arg("-o").arg(out_dir.path());
    }
    let out = command.output().expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// A `sce-static` statechart that imports `event_batch.scxml` as `Batch` and
/// `event_batch_item.scxml` as `Item`, declares `data` beside a `uint32`
/// `seen`, and takes `batch.sent` in its one state by `transition`, with
/// `entry`, when there is any, as the state's `<onentry>` content.
fn reader(data: &str, entry: &str, transition: &str) -> String {
    let entry = if entry.is_empty() {
        String::new()
    } else {
        format!("<onentry>{entry}</onentry>")
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="batch_reader">
  <sce:import kind="event-schema" src="event_batch.scxml" as="Batch"/>
  <sce:import kind="event-schema" src="event_batch_item.scxml" as="Item"/>
  <datamodel>
    <data id="seen" sce:type="uint32" expr="0" sce:direction="out"/>
    {data}
  </datamodel>
  <state id="idle">
    {entry}
    {transition}
  </state>
</scxml>
"#
    )
}

/// What `args` said of `document`, which it refused.
fn refusal_of(args: &[&str], document: &str) -> String {
    let (ok, out) = run(
        args,
        &[("batch_reader.scxml", document)],
        "batch_reader.scxml",
    );
    assert!(!ok, "refused:\n{document}\n{out}");
    assert!(out.contains("generate/unsupported-feature"), "{out}");
    out
}

/// Every target a `sce-static` document is lowered for: the Interpreter's own
/// check, each backend's, and a Rust generation, which writes the machine.
///
/// A check judges every document the statechart's imports reach as `generate
/// --with-imports` generates it, and a Go document that imports another names
/// its package by the module path the run is given: the batch schema imports
/// its item and their enum. So Go is checked under one, as it is generated
/// under one.
const EVERY_TARGET: [&[&str]; 8] = [
    &["check"],
    &["check", "-l", "rust"],
    &["check", "-l", "kotlin"],
    &["check", "-l", "cpp"],
    &[
        "check",
        "-l",
        "go",
        "--go-module-prefix",
        "example.test/generated",
    ],
    &["check", "-l", "python"],
    &["check", "-l", "c11"],
    &["generate", "-l", "rust"],
];

#[test]
fn a_statechart_takes_the_event_of_a_composed_schema_without_reading_its_data() {
    let document = reader(
        "",
        "",
        r#"<transition event="batch.sent" target="idle">
      <assign location="seen" expr="seen + 1"/>
    </transition>"#,
    );
    for args in EVERY_TARGET {
        let (ok, out) = run(
            args,
            &[("batch_reader.scxml", &document)],
            "batch_reader.scxml",
        );
        assert!(
            ok,
            "{args:?} takes the event and reads none of its data:\n{out}"
        );
    }
}

#[test]
fn a_read_of_the_data_of_a_composed_schema_is_refused_by_name() {
    // In the guard ...
    let guarded = reader(
        "",
        "",
        r#"<transition event="batch.sent" cond="_event.data.note === 'a'" target="idle"/>"#,
    );
    // ... and in an action of the transition, however deep it is written.
    let nested = reader(
        "",
        "",
        r#"<transition event="batch.sent" target="idle">
      <if cond="seen === 0">
        <assign location="seen" expr="len(_event.data.items)"/>
      </if>
    </transition>"#,
    );
    // Some backend reads a composed payload (docs/adr/0086, section 6), so the
    // gate every backend passes lets the read through; each backend whose row
    // reads it takes it, and each other backend refuses it by its own name
    // where it is generated.
    for document in [guarded, nested] {
        for (language, row) in checked_backends() {
            let args = check_of(language);
            if row.reads {
                let (ok, out) = run(
                    &args,
                    &[("batch_reader.scxml", &document)],
                    "batch_reader.scxml",
                );
                assert!(
                    ok,
                    "{language} reads the payload of a composed schema:\n{out}"
                );
                continue;
            }
            let out = refusal_of(&args, &document);
            assert!(out.contains("the field `items`"), "{language}: {out}");
            assert!(
                out.contains("a statechart's read of `_event.data`"),
                "{language}: {out}"
            );
            assert!(
                out.contains(&format!("has no {language} lowering of its list")),
                "{language}: {out}"
            );
            assert!(
                out.contains("list<record:Item>[batch_items=3]"),
                "{language}: {out}"
            );
        }
    }
}

#[test]
fn a_raise_of_the_event_of_a_composed_schema_is_refused_by_name() {
    // A `<raise>` carries no data, so the backend that sends a composed value
    // refuses it too.
    for args in [["check"].as_slice(), &["check", "-l", "rust"]] {
        let out = refusal_of(
            args,
            &reader(
                "",
                r#"<raise event="batch.sent"/>"#,
                r#"<transition event="go" target="idle"/>"#,
            ),
        );
        assert!(out.contains("the field `items`"), "{out}");
        assert!(out.contains("a statechart's <raise> of its event"), "{out}");
    }
}

/// A `<send>` that gives a field no value is refused before a backend is asked
/// what it lowers, composed field and scalar alike and each named at once: a
/// field of the schema's first revision is carried by every delivery
/// (docs/adr/0086, section 10.1), and `late`, which the second added, may be
/// left out. Red if a composed field left out is a value some backend does not
/// lower, which its author would wait for.
#[test]
fn a_send_that_gives_the_fields_no_value_is_refused_on_every_target_alike() {
    let document = reader(
        "",
        r##"<send event="batch.sent" target="#_internal"/>"##,
        r#"<transition event="go" target="idle"/>"#,
    );
    for args in EVERY_TARGET {
        let (ok, out) = run(
            args,
            &[("batch_reader.scxml", &document)],
            "batch_reader.scxml",
        );
        assert!(!ok, "{args:?}: {out}");
        assert!(
            out.contains("validation/event-payload-field-missing")
                && out.contains(
                    "gives no value for the fields 'items', 'grid', 'levels', 'maybe', 'spare', \
                     'note' of the EventSchema"
                ),
            "{args:?}: {out}"
        );
    }
}

/// Pinned by `ComposedLowering::of`'s `record_lists` and the arm of the gate
/// that reads a variable (`first_unlowered_composed_use`,
/// `sce-build/src/forge/event_schema_check.rs`): the record holds a list
/// (`tags`), and a list of such records holds each element as the machine's
/// own record where the backend's row holds one (docs/adr/0108, D13 item 1,
/// `a_list_holds_a_record_that_holds_a_list`). The judge takes the document,
/// since some backend lowers it; each backend whose row holds a list of them
/// takes the variable, and each other backend, asked of the table, refuses it
/// by its own name, naming the variable, the field and the section that lands
/// it. A variable of the record itself is built where it is declared
/// (docs/adr/0087, "Decided while landing item 8", decision 10), which
/// `a_record_variable_that_holds_a_composition_is_built_where_it_is_declared`
/// holds.
#[test]
fn a_list_variable_of_a_composed_record_is_held_where_its_row_says() {
    let document = reader(
        r#"<data id="kept" sce:type="list&lt;record:Item&gt;[2]"/>"#,
        "",
        r#"<transition event="go" target="idle"/>"#,
    );
    let (ok, out) = run(
        &["check"],
        &[("batch_reader.scxml", &document)],
        "batch_reader.scxml",
    );
    assert!(
        ok,
        "the judge takes a list of records that hold a list, which some backend holds:\n{out}"
    );
    let mut held = 0;
    for (language, row) in checked_backends() {
        let (ok, out) = run(
            &check_of(language),
            &[("batch_reader.scxml", &document)],
            "batch_reader.scxml",
        );
        if row.record_lists {
            held += 1;
            assert!(ok, "{language} holds a list of the records:\n{out}");
            continue;
        }
        assert!(!ok, "{language} holds no list of such records yet:\n{out}");
        assert!(out.contains("generate/unsupported-feature"), "{out}");
        assert!(out.contains("<data id=\\\"kept\\\">"), "{out}");
        assert!(out.contains("whose field `tags` holds"), "{out}");
        assert!(
            out.contains(&format!(
                "has no {language} lowering of a list of such records yet (docs/adr/0108, D13)"
            )),
            "{out}"
        );
    }
    assert!(held > 0, "some backend holds a list of the records");
}

/// Pinned by `ComposedLowering::of`'s `records`: an optional record that holds
/// a list starts absent until a lift writes it whole (docs/adr/0087, "Landing
/// order" item 8). Each backend whose row holds one takes the variable, and
/// each other backend, asked of the table, refuses it by its own name.
#[test]
fn an_optional_variable_of_a_composed_record_is_held_where_its_row_says() {
    let document = reader(
        r#"<data id="kept" sce:type="optional&lt;record:Item&gt;" expr="null"/>"#,
        "",
        r#"<transition event="go" target="idle"/>"#,
    );
    let mut held = 0;
    for (language, row) in checked_backends() {
        let (ok, out) = run(
            &check_of(language),
            &[("batch_reader.scxml", &document)],
            "batch_reader.scxml",
        );
        if row.records {
            held += 1;
            assert!(ok, "{language} holds the variable:\n{out}");
            continue;
        }
        assert!(!ok, "{language} holds no such variable yet:\n{out}");
        assert!(out.contains("generate/unsupported-feature"), "{out}");
        assert!(out.contains("the field `tags`"), "{out}");
        assert!(out.contains("a statechart's variable"), "{out}");
        assert!(
            out.contains(&format!("has no {language} lowering")),
            "{out}"
        );
    }
    assert!(held > 0, "some backend holds the variable");
}

#[test]
fn a_host_run_record_that_holds_a_composition_is_refused_by_name() {
    let out = refusal_of(
        &["check"],
        &reader(
            "",
            "",
            r#"<invoke type="x-app-host" id="ask" sce:result="Item"/>
    <transition event="done.invoke.ask" target="idle"/>"#,
        ),
    );
    assert!(out.contains("the field `tags`"), "{out}");
    assert!(out.contains("a host-run invocation's result"), "{out}");
}

const ITEM_ID: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="item_id" version="1.0">
  <sce:import kind="event-schema" src="event_batch_item.scxml" as="Item"/>
  <sce:signature>
    <sce:param name="item" type="record:Item"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="item.id"/>
  </sce:body>
</scxml>
"#;

#[test]
fn an_algorithm_that_names_a_composed_record_is_refused_by_name() {
    let (ok, out) = run(
        &["generate", "-l", "rust"],
        &[("item_id.scxml", ITEM_ID)],
        "item_id.scxml",
    );
    assert!(!ok, "an algorithm holds no record with a list yet:\n{out}");
    assert!(out.contains("generate/unsupported-feature"), "{out}");
    assert!(out.contains("the field `tags`"), "{out}");
    assert!(out.contains("an algorithm"), "{out}");
}
