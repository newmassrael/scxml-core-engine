// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How a statechart holds a JSON object of no schema (docs/adr/0163, "Amendment
//! (2026-12-25)"): how a variable of one starts and what an `<assign>` puts into it
//! (A1), the levels its bound may have where it is held (A4), the lanes and the
//! readers of a statechart that refuse one by name (A5), and the three places of the
//! Rust lane that do (A6).
//!
//! What such a machine does when it runs is a scenario's
//! (`fixtures/static_datamodel/scenarios/static_json_object.json` and
//! `static_json_object_union.json`), and what a page of the journal hands it is
//! `a_json_object_of_a_journal_is_the_value_that_went_in`'s.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::{language_wire_name, JSON_OBJECT_BACKENDS};
use sce_build::formal::document_model;
use sce_build::generator::Language;

/// The type of the object an event carries here.
const OBJECT: &str = "json_object[16, depth 2, members 3]";

/// The processor of a form a `<send>` posts.
const BASIC_HTTP: &str = "http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The event schema `name` of `event`: a number and an object of `ty`.
fn schema(name: &str, event: &str, ty: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{event}">
  <datamodel>
    <data id="id" sce:type="uint8" sce:direction="in"/>
    <data id="extra" sce:type="{ty}" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
        ty = ty.replace('<', "&lt;").replace('>', "&gt;"),
    )
}

/// The schema every chart here takes its object from.
fn item() -> (&'static str, String) {
    ("item.scxml", schema("item", "item.changed", OBJECT))
}

/// A statechart of `datamodel` that takes `item.changed`: `data` its variables,
/// `action` what the event does, and `states` more states beside the one it stands in.
/// One of another data model than `sce-static` declares no variable.
fn chart(datamodel: &str, data: &str, action: &str, states: &str) -> String {
    let variables = if datamodel == "sce-static" {
        format!("<datamodel>\n    <data id=\"count\" sce:type=\"uint32\" expr=\"0\"/>\n    {data}\n  </datamodel>")
    } else {
        String::new()
    };
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="holding" datamodel="{datamodel}" name="probe">
  <sce:import kind="event-schema" src="item.scxml" as="Item"/>
  {variables}
  <state id="holding">
    <transition event="item.changed" type="internal">
      {action}
    </transition>
  </state>
  {states}
</scxml>
"#
    )
}

/// A variable of `optional<ty>` that starts absent.
fn kept(ty: &str) -> String {
    format!(r#"<data id="kept" sce:type="optional&lt;{ty}&gt;" expr="null"/>"#)
}

/// The `<assign>` of the event's object to it.
const TAKE: &str = r#"<assign location="kept" expr="_event.data.extra"/>"#;

/// `sce-codegen <args> probe.scxml <more>` over `probe` beside `siblings`, in a
/// directory of their own: whether it passed, and what it said.
fn run(args: &[&str], probe: &str, siblings: &[(&str, String)], more: &[&str]) -> (bool, String) {
    let dir = tempfile::tempdir().expect("tempdir");
    for (name, text) in siblings {
        std::fs::write(dir.path().join(name), text).expect("write a sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, probe).expect("write the probe");
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(&path)
        .args(more)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// Whether `sce-codegen <args>` refuses `probe` with `code`, naming each of
/// `naming`.
fn refused(what: &str, args: &[&str], probe: &str, more: &[&str], code: &str, naming: &[&str]) {
    refused_beside(what, args, probe, &[item()], more, code, naming);
}

fn refused_beside(
    what: &str,
    args: &[&str],
    probe: &str,
    siblings: &[(&str, String)],
    more: &[&str],
    code: &str,
    naming: &[&str],
) {
    let (ok, out) = run(args, probe, siblings, more);
    assert!(!ok, "{what} is accepted:\n{out}");
    assert!(
        out.contains(&format!("\"code\":\"{code}\"")),
        "{what}: {out}"
    );
    for named in naming {
        // A message is JSON text in the record.
        let named = named.replace('"', "\\\"");
        assert!(out.contains(&named), "{what} does not name {named}: {out}");
    }
}

/// A1: a value fits a place whose every bound is at least its own, and one bound
/// that is smaller refuses the document, by the two types.
#[test]
fn a_place_takes_a_value_whose_every_bound_it_holds() {
    for (place, takes) in [
        (OBJECT, true),
        ("json_object[17, depth 2, members 3]", true),
        ("json_object[16, depth 3, members 3]", true),
        ("json_object[16, depth 2, members 4]", true),
        ("json_object[15, depth 4, members 8]", false),
        ("json_object[64, depth 1, members 8]", false),
        ("json_object[64, depth 4, members 2]", false),
    ] {
        let probe = chart("sce-static", &kept(place), TAKE, "");
        if takes {
            let (ok, out) = run(&["check", "-l", "rust"], &probe, &[item()], &[]);
            assert!(ok, "{place} takes a value of {OBJECT}:\n{out}");
            continue;
        }
        refused(
            place,
            &["check"],
            &probe,
            &[],
            "expression/type-mismatch",
            &[&format!("optional<{place}>"), OBJECT],
        );
    }
}

/// A1: a field of an event a `<send>` gives is a place as a variable is, and no
/// text is a value of the type, a literal that spells one among them.
#[test]
fn a_send_gives_a_field_a_value_it_holds_and_no_text() {
    let send = |given: &str| {
        chart(
            "sce-static",
            "",
            &format!(
                r#"<send event="item.told"><param name="id" expr="_event.data.id"/><param name="extra" expr="{given}"/></send>"#
            ),
            "",
        )
        .replace(
            r#"as="Item"/>"#,
            "as=\"Item\"/>\n  <sce:import kind=\"event-schema\" src=\"told.scxml\" as=\"Told\"/>",
        )
    };
    let told = |ty: &str| [item(), ("told.scxml", schema("told", "item.told", ty))];
    let wider = "json_object[64, depth 4, members 8]";
    let (ok, out) = run(
        &["check", "-l", "rust"],
        &send("_event.data.extra"),
        &told(wider),
        &[],
    );
    assert!(ok, "a field of larger bounds takes it:\n{out}");
    let smaller = "json_object[16, depth 1, members 3]";
    refused_beside(
        "a field of a smaller bound",
        &["check"],
        &send("_event.data.extra"),
        &told(smaller),
        &[],
        "expression/type-mismatch",
        &[smaller, OBJECT],
    );
    refused_beside(
        "a text that spells an object",
        &["check"],
        &send("'{}'"),
        &told(wider),
        &[],
        "expression/type-mismatch",
        &[wider],
    );
}

/// A1: nothing in a document writes a value of the type, so a variable of it that
/// is never absent has nothing to start at, and an optional one starts absent.
#[test]
fn a_variable_starts_absent() {
    let rule = "scxml/static-datamodel-rule";
    let never_absent = format!(r#"<data id="kept" sce:type="{OBJECT}" expr="{{}}"/>"#);
    refused(
        "a variable that is never absent",
        &["check"],
        &chart("sce-static", &never_absent, TAKE, ""),
        &[],
        rule,
        &[
            "nothing in a document writes a JSON object of no schema",
            &format!("optional<{OBJECT}>"),
        ],
    );
    let started = kept(OBJECT).replace(r#"expr="null""#, r#"expr="'{}'""#);
    refused(
        "a variable that starts at a text",
        &["check"],
        &chart("sce-static", &started, TAKE, ""),
        &[],
        rule,
        &["starts absent, so its expr is `null`"],
    );
}

/// A4: a saved state holds a variable inside two objects of its own, so the
/// deepest value one may hold is two levels short of what a reader reads back.
#[test]
fn a_variable_holds_no_value_deeper_than_a_restore_reads() {
    let named = "json_object[1024, depth kept_depth=4, members 8]";
    let probe = chart("sce-static", &kept(named), "", "");
    let (ok, out) = run(
        &["check", "-l", "rust"],
        &probe,
        &[item()],
        &["--limit", "kept_depth=62"],
    );
    assert!(ok, "sixty-two levels:\n{out}");
    refused(
        "sixty-three levels",
        &["check"],
        &probe,
        &["--limit", "kept_depth=63"],
        "validation/attribute-rule-violated",
        &["kept"],
    );
}

/// A6: a saved state's shape names the type and its three bounds, by their numbers:
/// a bound a build moves is another shape, and the names it moves them by are none
/// of what a state holds. Red if a bound is left out of the shape, or its name is
/// written into it.
#[test]
fn a_shape_names_the_type_by_the_numbers_of_its_bounds() {
    let shape = |ty: &str, limits: &[&str]| {
        let out = tempfile::tempdir().expect("tempdir");
        let path = out.path().join("1.shape");
        let mut more = vec!["-o", path.to_str().expect("a UTF-8 path")];
        more.extend(limits);
        let probe = chart("sce-static", &kept(ty), "", "");
        let (ok, said) = run(&["shape"], &probe, &[item()], &more);
        assert!(ok, "the shape of {ty}:\n{said}");
        std::fs::read_to_string(&path).expect("the shape is written")
    };
    let plain = shape("json_object[64, depth 4, members 8]", &[]);
    assert!(
        plain.contains("\nvariable kept json_object[64, depth 4, members 8] -\n"),
        "{plain}"
    );
    let named = "json_object[text=64, depth levels=4, members held=8]";
    assert_eq!(shape(named, &[]), plain);
    for (limit, moved) in [
        ("text=65", "json_object[65, depth 4, members 8]"),
        ("levels=5", "json_object[64, depth 5, members 8]"),
        ("held=9", "json_object[64, depth 4, members 9]"),
    ] {
        assert_eq!(shape(named, &["--limit", limit]), shape(moved, &[]));
    }
}

/// A5: every lane outside the table refuses a statechart that holds one, in a
/// variable or in the payload of an event it takes, and one of another data model
/// than `sce-static` is refused on every lane, its numbers being doubles.
#[test]
fn a_lane_that_serves_none_refuses_a_statechart_that_holds_one() {
    let unsupported = "generate/unsupported-feature";
    let charts = [
        (
            "a payload",
            chart("sce-static", "", "", ""),
            "the field 'extra' of record:Item",
        ),
        (
            "a variable",
            chart("sce-static", &kept(OBJECT), TAKE, ""),
            "<data id=\"kept\">",
        ),
    ];
    for lang in Language::ALL {
        let name = language_wire_name(*lang);
        for (what, probe, place) in &charts {
            let args = ["check", "-l", name];
            if JSON_OBJECT_BACKENDS.contains(lang) {
                let (ok, out) = run(&args, probe, &[item()], &[]);
                assert!(ok, "{name} serves {what}:\n{out}");
                continue;
            }
            refused(
                &format!("{what} on {name}"),
                &args,
                probe,
                &[],
                unsupported,
                &[
                    place,
                    OBJECT,
                    &format!("the {name} backend does not serve one"),
                ],
            );
        }
        for datamodel in ["ecmascript", "null"] {
            refused(
                &format!("a {datamodel} document on {name}"),
                &["check", "-l", name],
                &chart(datamodel, "", "", ""),
                &[],
                unsupported,
                &["the field 'extra' of record:Item", OBJECT],
            );
        }
    }
}

/// A6: what crosses as text alone, the form of a BasicHTTP send and the params of
/// an invocation the host runs, carries no value of the type, which is no text.
#[test]
fn what_crosses_as_text_alone_carries_no_object() {
    let unsupported = "generate/unsupported-feature";
    let posted = format!(
        r#"<send event="note" type="{BASIC_HTTP}" target="http://example.invalid/hook"><param name="extra" expr="_event.data.extra"/></send>"#
    );
    refused(
        "a BasicHTTP send",
        &["check"],
        &chart("sce-static", "", &posted, ""),
        &[],
        unsupported,
        &["crosses as text alone", "_event.data.extra", OBJECT],
    );
    let asked = r#"<state id="asking">
    <invoke type="x-ask" id="ask"><param name="extra" expr="kept"/></invoke>
  </state>"#;
    refused(
        "an invocation the host runs",
        &["check"],
        &chart("sce-static", &kept(OBJECT), TAKE, asked),
        &[],
        unsupported,
        &["crosses as text alone", "`kept`", OBJECT],
    );
    for attribute in ["request", "result"] {
        let typed = format!(
            r#"<state id="asking"><invoke type="x-ask" id="ask" sce:{attribute}="Item"/></state>"#
        );
        refused(
            attribute,
            &["check"],
            &chart("sce-static", "", "", &typed),
            &[],
            unsupported,
            &[
                "the field `extra`",
                OBJECT,
                &format!("a host-run invocation's {attribute}"),
            ],
        );
    }
}

/// A3: a guard that compares a member's text with a literal no member's text can be is
/// refused where the document is read, naming the literal that was meant, under `===`
/// and `!==` alike and on either side; one that compares it with a canonical text is
/// read. Red if the document is read and the guard never holds.
#[test]
fn a_guard_compares_a_member_with_a_canonical_text() {
    let guarded = |cond: &str| {
        let act = format!(
            r#"<if cond="{}"><assign location="count" expr="1"/></if>"#,
            cond.replace('"', "&quot;")
        );
        chart("sce-static", "", &act, "")
    };
    for (written, meant) in [
        ("'1.0'", "'1'"),
        (r#"'{"b":1,"a":2}'"#, r#"'{"a":2,"b":1}'"#),
        ("'open'", r#"'"open"'"#),
        ("''", r#"'""'"#),
    ] {
        for cond in [
            format!("member(_event.data.extra, 'x') === {written}"),
            format!("{written} !== member(_event.data.extra, 'x')"),
        ] {
            refused(
                &cond,
                &["check"],
                &guarded(&cond),
                &[],
                "expression/type-mismatch",
                &[&format!("where the canonical text `{meant}` is expected")],
            );
        }
        let cond = format!("member(_event.data.extra, 'x') === {meant}");
        let (ok, out) = run(&["check", "-l", "rust"], &guarded(&cond), &[item()], &[]);
        assert!(ok, "{cond} is read:\n{out}");
    }
}

/// A1: an object a record in a list holds is read where it stands and taken whole as the
/// field of a `<foreach>`'s item, since an `<assign>` takes an element whole and nothing
/// read past one (docs/adr/0099, section 5.3) and a `<param>` nothing composed read through
/// an index (docs/adr/0086, section 7.3). Each is refused where the document is read, for
/// every lane. Red if one is accepted there, or if the refusal names neither the statement
/// nor the rule.
#[test]
fn an_object_behind_an_index_is_taken_as_the_field_of_a_loops_item() {
    let listed = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="listed" sce:event-name="item.listed">
  <sce:import kind="event-schema" src="item.scxml" as="Item"/>
  <datamodel>
    <data id="items" sce:type="list&lt;record:Item&gt;[2]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;
    let siblings = [item(), ("listed.scxml", listed.to_string())];
    let probe = |action: &str| {
        let whole = r#"<data id="whole" sce:type="optional&lt;record:Item&gt;" expr="null"/>"#;
        chart("sce-static", &(kept(OBJECT) + whole), action, "")
            .replace(
                r#"as="Item"/>"#,
                "as=\"Item\"/>\n  <sce:import kind=\"event-schema\" src=\"listed.scxml\" as=\"Listed\"/>",
            )
            .replace(
                r#"<transition event="item.changed""#,
                r#"<transition event="item.listed""#,
            )
    };
    let out = tempfile::tempdir().expect("tempdir");
    let dir = out.path().to_str().expect("a UTF-8 path");
    let generate = ["generate", "-l", "rust", "-o", dir];
    for (what, action) in [
        (
            "a member read where the object stands",
            r#"<if cond="member(_event.data.items[0].extra, 'x') === '1'"><assign location="count" expr="1"/></if>"#,
        ),
        (
            "the field of the item",
            r#"<foreach array="_event.data.items" item="one"><assign location="kept" expr="one.extra"/></foreach>"#,
        ),
        (
            "the field of the item's record",
            r#"<foreach array="_event.data.items" item="one"><assign location="whole" expr="one"/></foreach>
               <if cond="whole !== null"><assign location="kept" expr="whole.value.extra"/></if>"#,
        ),
    ] {
        let (ok, said) = run(&generate, &probe(action), &siblings, &[]);
        assert!(ok, "{what} is taken:\n{said}");
    }
    for (what, action, naming) in [
        (
            "an object behind an index, assigned",
            r#"<assign location="kept" expr="_event.data.items[0].extra"/>"#,
            [
                r#"<assign location="kept" expr="_event.data.items[0].extra">"#,
                "`_event.data.items[0].extra` is read through an index or at a key",
            ],
        ),
        (
            "an object behind an index, assigned to a field",
            r#"<if cond="whole !== null"><assign location="whole.value.extra" expr="_event.data.items[0].extra"/></if>"#,
            [
                r#"<assign location="whole.value.extra" expr="_event.data.items[0].extra">"#,
                "`_event.data.items[0].extra` is read through an index or at a key",
            ],
        ),
        (
            "an object behind an index, sent",
            r#"<send event="told"><param name="extra" expr="_event.data.items[0].extra"/></send>"#,
            [
                r#"<param name="extra""#,
                "`_event.data.items[0].extra` is read through an index or at a key",
            ],
        ),
        (
            "an object behind an index, sent as a field of its schema",
            r#"<send event="item.changed"><param name="id" expr="1"/><param name="extra" expr="_event.data.items[0].extra"/></send>"#,
            [
                r#"<param name="extra"> of <send event="item.changed">"#,
                "`_event.data.items[0].extra` is read through an index or at a key",
            ],
        ),
    ] {
        refused_beside(
            what,
            &["check"],
            &probe(action),
            &siblings,
            &[],
            "scxml/static-datamodel-rule",
            &naming,
        );
    }
}

/// A1: a method of the machine's host takes no object, whether the argument reads one
/// or a variable that may hold none, and each is refused as what it is; it takes the
/// text of a member. Red if the refusal says the argument has no type, as it does of
/// a value the document's types tell nothing of.
#[test]
fn a_host_method_takes_the_text_of_a_member_and_no_object() {
    let told = |expr: &str| {
        let act = format!(
            r#"<sce:action name="tell" effect="notice"><sce:arg name="extra" expr="{expr}"/></sce:action>"#
        );
        chart("sce-static", &kept(OBJECT), &act, "")
    };
    for argument in ["_event.data.extra", "kept"] {
        refused(
            argument,
            &["check"],
            &told(argument),
            &[],
            "validation/native-action-argument",
            &[
                &format!("argument '{argument}' is a JSON object of no schema"),
                "a host method takes none",
            ],
        );
    }
    let (ok, out) = run(
        &["check", "-l", "rust"],
        &told("member(_event.data.extra, 'x')"),
        &[item()],
        &[],
    );
    assert!(ok, "a member's text is an argument:\n{out}");
}

/// A6: the marks of an entry of an audit log are applied by a reader that holds a
/// fraction as a double, so its schema holds no value of the type.
#[test]
fn an_entry_of_an_audit_log_holds_no_object() {
    let appended = r#"<state id="appending">
    <invoke type="sce-host-audit-append" id="log" sce:entry="Item" sce:request="AppendRequest" sce:result="AppendResult">
      <param name="stream" expr="'items'"/>
      <param name="entry" expr="seen"/>
    </invoke>
  </state>"#;
    let probe = chart(
        "sce-static",
        r#"<data id="seen" sce:type="optional&lt;record:Item&gt;" expr="null"/>"#,
        "",
        appended,
    )
    .replace(
        r#"as="Item"/>"#,
        "as=\"Item\"/>\n  \
         <sce:import kind=\"event-schema\" src=\"sce:std/host/audit_append_request.scxml\" as=\"AppendRequest\"/>\n  \
         <sce:import kind=\"event-schema\" src=\"sce:std/host/audit_append_result.scxml\" as=\"AppendResult\"/>",
    );
    refused(
        "an entry of an audit log",
        &["check"],
        &probe,
        &[],
        "validation/audit-entry-schema",
        &["field `extra`", OBJECT, "holds no JSON object of no schema"],
    );
}

/// A5: a page holds every number as a double, so the surface it is written
/// against names no event whose payload holds one and no such variable.
#[test]
fn the_surface_of_a_page_refuses_an_object() {
    let out = tempfile::tempdir().expect("tempdir");
    let out = out.path().to_str().expect("a UTF-8 path").to_string();
    let published = kept(OBJECT).replace(r#"id="kept""#, r#"id="kept" sce:direction="out""#);
    for (what, probe, place) in [
        (
            "an event a page raises",
            chart("sce-static", "", "", ""),
            "the field 'extra' of the payload of `item.changed`",
        ),
        (
            "a variable a page reads",
            chart("sce-static", &published, "", "").replace("item.changed", "item.known"),
            "the published variable `kept`",
        ),
    ] {
        refused(
            what,
            &["surface"],
            &probe,
            &["--out-dir", &out],
            "generate/unsupported-feature",
            &[place, OBJECT, "the surface a page is written against"],
        );
    }
}

/// The formal model holds a variable of one, by its members, within the bytes and the
/// members of its type (docs/adr/0163, "Amendment (2026-12-27)", V5), and an `<assign>`
/// of an event's object to it is written. Red if the document is refused, or if a type of
/// the model leaves out a bound of the object's.
#[test]
fn a_document_that_holds_an_object_has_a_model() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (name, text) = item();
    std::fs::write(dir.path().join(name), text).expect("write the schema");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, chart("sce-static", &kept(OBJECT), TAKE, "")).expect("write the probe");
    let model = document_model::read_document(
        path.to_str().expect("a UTF-8 path"),
        document_model::Reading::default(),
    )
    .unwrap_or_else(|e| panic!("the machine reads: {e:?}"));
    let written = document_model::write(&model, "probe.scxml", Default::default())
        .unwrap_or_else(|e| panic!("a machine that holds an object has a model: {e}"));
    assert!(
        written
            .flat
            .lines()
            .any(|line| line.contains("IsJsonObject(") && line.contains(", 16, 3)")),
        "the model holds the object to its bounds:\n{}",
        written.flat
    );
}

/// A4: a delivery's object is held to the depth of its own type before the data is
/// read as JSON, whose reader has a bound of its own; and a delivery that holds
/// none is read as it was. The machine reads the event, since one that reads nothing
/// of its events decodes none.
#[test]
fn a_delivery_is_held_to_the_depth_of_the_object_it_carries() {
    const READ: &str = r#"<assign location="count" expr="_event.data.id"/>"#;
    const DECODED: &str = "::sce_rust_runtime::event_payload::PayloadFields::decode";
    let generated = |ty: &str| {
        let out = tempfile::tempdir().expect("tempdir");
        let dir = out.path().to_str().expect("a UTF-8 path").to_string();
        let (ok, said) = run(
            &["generate", "-l", "rust", "-o", &dir],
            &chart("sce-static", "", READ, ""),
            &[("item.scxml", schema("item", "item.changed", ty))],
            &[],
        );
        assert!(ok, "{ty}:\n{said}");
        std::fs::read_to_string(out.path().join("probe_sm.rs")).expect("the machine is written")
    };
    let machine = generated(OBJECT);
    let held = "::sce_rust_runtime::event_payload::held_to_depths(data, \
                &[::sce_rust_runtime::event_payload::JsonPlace { \
                way: &[::sce_rust_runtime::event_payload::Way::Member(\"extra\")], depth: 2 }])?;";
    let scanned = machine
        .find(held)
        .unwrap_or_else(|| panic!("the scan is written:\n{machine}"));
    let read = machine.find(DECODED).expect("the data is read");
    assert!(scanned < read, "the scan comes before the reader");
    let of_a_text = generated("string[16]");
    assert!(
        of_a_text.contains(DECODED),
        "the data is read:\n{of_a_text}"
    );
    assert!(!of_a_text.contains("held_to_depths"), "{of_a_text}");
}
