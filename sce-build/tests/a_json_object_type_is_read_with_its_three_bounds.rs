// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A JSON object of no schema, `json_object[B, depth D, members K]`, is a type of
//! the one type grammar (docs/adr/0163, "Amendment (2026-12-25)"): read with its
//! three bounds, each a number or one a build moves by its name (A1), held by a
//! field of an event schema, a variable of a statechart, an optional of either,
//! a record that is a list's element, a map's value or the case of a union that
//! stands there, and refused by name in every other place (A1), by every lane, reader and place
//! that does not serve one (A5, A6) and by a lowering of its schema into a grammar
//! (A5).
//!
//! What it holds is not here: its reader and its canonical text are the
//! runtime's (`tests/json_text/json_object.json`).

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::profile_suite::{write_event_schema, write_suite};
use sce_build::forge::codegen_matrix::{language_wire_name, JSON_OBJECT_BACKENDS};
use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::ForgeDocument;
use sce_build::generator::Language;
use sce_build::ttcn3_export::{export_suite, ExportError};
use sce_build::DocumentLabel;

/// The type the probes of a place write.
const OBJECT: &str = "json_object[16, depth 2, members 3]";

/// What a refusal of a place names (A1).
const PLACES: &str = "Amendment (2026-12-25)\", A1";

/// What a refusal of a lane names (A5).
const LANES: &str = "Amendment (2026-12-25)\", A5";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `ty` as an attribute spells it, `<` and `>` escaped.
fn escaped(ty: &str) -> String {
    ty.replace('<', "&lt;").replace('>', "&gt;")
}

/// A document of `attributes` that holds `body`.
fn document(attributes: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
         version=\"1.0\" {attributes}>\n{body}</scxml>\n"
    )
}

/// The `<sce:import>` of each record of `aliases`, an alias and its file.
fn imports(aliases: &[(&str, &str)]) -> String {
    aliases
        .iter()
        .map(|(alias, src)| {
            format!("  <sce:import kind=\"event-schema\" src=\"{src}\" as=\"{alias}\"/>\n")
        })
        .collect()
}

/// An event schema named `name` of the fields `fields`, each an id, a type and
/// its other attributes, that imports the records `aliases`.
fn schema(name: &str, aliases: &[(&str, &str)], fields: &[(&str, &str, &str)]) -> String {
    let revised = fields.iter().any(|(_, _, more)| more.contains("sce:since"));
    let revision = if revised { " sce:revision=\"2\"" } else { "" };
    let fields: String = fields
        .iter()
        .map(|(id, ty, more)| {
            format!(
                "    <data id=\"{id}\" sce:type=\"{}\" sce:direction=\"in\" {more}/>\n",
                escaped(ty)
            )
        })
        .collect();
    document(
        &format!(
            "sce:kind=\"event-schema\" name=\"{name}\" sce:event-name=\"{name}.sent\"{revision}"
        ),
        &format!(
            "{}  <datamodel>\n{fields}  </datamodel>\n",
            imports(aliases)
        ),
    )
}

/// The record every probe of a place imports: an id, and an object that may be
/// absent.
fn item() -> (&'static str, String) {
    let extra = format!("optional<{OBJECT}>");
    (
        "item.scxml",
        schema("item", &[], &[("id", "uint32", ""), ("extra", &extra, "")]),
    )
}

/// An enum named `name` of `variants`, numbered from 0.
fn kinds(name: &str, variants: &[&str]) -> String {
    let variants: String = variants
        .iter()
        .enumerate()
        .map(|(value, variant)| {
            format!("      <sce:variant name=\"{variant}\" value=\"{value}\"/>\n")
        })
        .collect();
    document(
        &format!("sce:kind=\"enum\" name=\"{name}\" sce:underlying-type=\"uint8\""),
        &format!(
            "  <datamodel>\n    <data id=\"variants\">\n{variants}    </data>\n  </datamodel>\n"
        ),
    )
}

/// The import of the union of [`fact`].
const IMPORT_FACT: &str = "  <sce:import kind=\"union\" src=\"fact.scxml\" as=\"Fact\"/>\n";

/// A union that is nothing or the record of [`item`], and what it imports.
fn fact() -> [(&'static str, String); 3] {
    let union = document(
        "sce:kind=\"union\" name=\"fact\"",
        &format!(
            "  <sce:import kind=\"enum\" src=\"kind.scxml\" as=\"Kind\"/>\n{}  <datamodel>\n    \
             <data id=\"kind\" sce:type=\"enum:Kind\">\n      <sce:case variant=\"none\"/>\n      \
             <sce:case variant=\"held\" record=\"Item\"/>\n    </data>\n  </datamodel>\n",
            imports(&[("Item", "item.scxml")])
        ),
    );
    [
        ("fact.scxml", union),
        ("kind.scxml", kinds("kind", &["none", "held"])),
        item(),
    ]
}

/// `sce-codegen <args> probe.scxml <more>` over `probe` beside `siblings`, in a
/// directory of their own: whether it passed, and what it said.
fn run(args: &[&str], probe: &str, siblings: &[(&str, String)], more: &[&str]) -> (bool, String) {
    let dir = tempfile::tempdir().expect("a scratch directory");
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

/// The check of a document on the lane that serves the type. A check that names no
/// backend answers with the verdict of each and passes, so a test always names one.
const SERVED: [&str; 3] = ["check", "-l", "rust"];

/// `sce-codegen check -l <lang>` refuses `probe` beside `siblings` with `code`,
/// naming each of `naming`.
fn refused_on(
    lang: Language,
    what: &str,
    probe: &str,
    siblings: &[(&str, String)],
    code: &str,
    naming: &[&str],
) {
    let name = lang.canonical_name();
    // A Go unit names each import by the path of its module.
    let module: &[&str] = match lang {
        Language::Go => &["--go-module-prefix", "example.com/probe"],
        Language::Rust
        | Language::Cpp
        | Language::Kotlin
        | Language::Python
        | Language::C11
        | Language::Swift => &[],
    };
    let (ok, out) = run(&["check", "-l", name], probe, siblings, module);
    assert!(!ok, "{what} is accepted on {name}:\n{out}");
    assert!(
        out.contains(&format!("\"code\":\"{code}\"")),
        "{what} on {name}: {out}"
    );
    for named in naming {
        // A message is JSON text in the record.
        let named = named.replace('"', "\\\"");
        assert!(
            out.contains(&named),
            "{what} on {name} does not name {named}: {out}"
        );
    }
}

/// [`refused_on`] the lane that serves the type, whose refusal is so of the place and
/// not of the type.
fn refused(what: &str, probe: &str, siblings: &[(&str, String)], code: &str, naming: &[&str]) {
    refused_on(Language::Rust, what, probe, siblings, code, naming);
}

fn code_of(refusal: &Located<ForgeError>) -> String {
    serde_json::to_value(refusal.error.to_diagnostics()[0].code)
        .expect("a code serialises")
        .as_str()
        .expect("a code is a string")
        .to_string()
}

fn parsed(document: &str) -> Result<ForgeDocument, Located<ForgeError>> {
    sce_build::forge::parser::parse_forge_with_imports(document, DocumentLabel::symmetric("probe"))
        .map(|parsed| parsed.expect("a forge document").document)
}

/// A1: each bound is required, a depth of 0 and a text no object fits are no
/// type, and each is refused at the attribute that writes it.
#[test]
fn a_bound_that_is_left_out_or_leaves_no_value_is_refused_at_the_attribute() {
    let Ok(ForgeDocument::EventSchema(read)) = parsed(&schema(
        "item",
        &[],
        &[(
            "extra",
            "json_object[extra_text=16384, depth extra_depth=4, members extra_members=64]",
            "",
        )],
    )) else {
        panic!("a field of three named bounds is read")
    };
    let extra = read.fields[0].sce_type.json_object().expect("an object");
    assert_eq!(
        (extra.bytes.max, extra.depth.max, extra.members.max),
        (16384, 4, 64)
    );
    for ty in [
        "json_object",
        "json_object[16]",
        "json_object[16, depth 2]",
        "json_object[16, members 3]",
        "json_object[16, members 3, depth 2]",
        "json_object[1, depth 2, members 3]",
        "json_object[16, depth 0, members 3]",
        "json_object[16, depth 2, members 0]",
        "json_object[16, 2, 3]",
    ] {
        let refusal = parsed(&schema("item", &[], &[("extra", ty, "")])).expect_err(ty);
        assert_eq!(
            code_of(&refusal),
            "validation/attribute-rule-violated",
            "{ty}: {refusal}"
        );
    }
}

/// A1: a bound a build moves by its name is judged again after it moved, and a
/// value past the room of the reader of a delivery is no type of a field.
#[test]
fn a_moved_bound_is_judged_as_a_written_one() {
    let named = "json_object[extra_text=16, depth extra_depth=2, members extra_members=3]";
    let probe = schema("item", &[], &[("extra", named, "")]);
    let (ok, out) = run(&SERVED, &probe, &[], &[]);
    assert!(ok, "a field of three named bounds:\n{out}");
    for (moved, ok) in [
        ("extra_text=2", true),
        ("extra_text=1", false),
        ("extra_depth=63", true),
        ("extra_depth=64", false),
    ] {
        let (passed, out) = run(&SERVED, &probe, &[], &["--limit", moved]);
        assert_eq!(passed, ok, "{moved}:\n{out}");
        assert!(
            ok || out.contains("validation/attribute-rule-violated"),
            "{moved}: {out}"
        );
    }
}

/// A1: a field a later revision adds has no literal to be read by where a
/// delivery lacks it, so it is optional.
#[test]
fn an_object_a_later_revision_adds_is_optional() {
    let added = |ty: &str| {
        schema(
            "item",
            &[],
            &[("id", "uint8", ""), ("extra", ty, "sce:since=\"2\"")],
        )
    };
    assert!(parsed(&added(&format!("optional<{OBJECT}>"))).is_ok());
    let refusal = parsed(&added(OBJECT)).expect_err("a field no delivery of the first carries");
    assert_eq!(
        code_of(&refusal),
        "validation/attribute-rule-violated",
        "{refusal}"
    );
    assert!(
        refusal
            .to_string()
            .contains(&format!("declared `optional<{OBJECT}>` and reads absent")),
        "{refusal}"
    );
}

/// A1: a field holds one, an optional one, and a record that holds one, itself,
/// optional or as an element of a list.
#[test]
fn a_field_holds_an_object_and_a_record_that_holds_one() {
    for ty in [
        OBJECT.to_string(),
        format!("optional<{OBJECT}>"),
        "record:Item".to_string(),
        "optional<record:Item>".to_string(),
        "list<record:Item>[4]".to_string(),
    ] {
        let aliases: &[(&str, &str)] = if ty.contains("Item") {
            &[("Item", "item.scxml")]
        } else {
            &[]
        };
        let probe = schema("probe", aliases, &[("f", &ty, "")]);
        let (ok, out) = run(&SERVED, &probe, &[item()], &[]);
        assert!(ok, "{ty} in a field:\n{out}");
    }
}

/// A1: every other place refuses the type by name, and every record that holds
/// a field of it there, naming the place, the type and the rule.
#[test]
fn every_other_place_refuses_an_object_and_a_record_that_holds_one() {
    let unsupported = "generate/unsupported-feature";
    // A field that holds one inside another type, refused for its place on a lane
    // that serves none of the type as well.
    for ty in [
        format!("list<{OBJECT}>[2]"),
        format!("list<optional<{OBJECT}>>[2]"),
        format!("map<uint8, {OBJECT}>[2]"),
    ] {
        let probe = schema("probe", &[], &[("f", &ty, "")]);
        for lang in Language::ALL {
            refused_on(
                *lang,
                &ty,
                &probe,
                &[],
                unsupported,
                &["field 'f'", OBJECT, PLACES],
            );
        }
    }
    // A record that holds one is a map's value wherever a map stands
    // (docs/adr/0163, "Amendment (2026-12-27)"), and a field of an event schema is no
    // such place for any map, whatever its values hold.
    refused(
        "a map in a field",
        &schema(
            "probe",
            &[("Item", "item.scxml")],
            &[("f", "map<uint8, record:Item>[2]", "")],
        ),
        &[item()],
        unsupported,
        &["`map<uint8, record:Item>[2]`", "docs/adr/0108, D13"],
    );
    // A key is refused as every type that is none is (docs/adr/0108, D1).
    for ty in [
        format!("map<{OBJECT}, uint8>[2]"),
        format!("set<{OBJECT}>[2]"),
    ] {
        let probe = schema("probe", &[], &[("f", &ty, "")]);
        refused(&ty, &probe, &[], "validation/map-key-type", &[OBJECT]);
    }
    // A record member of an inductive document.
    let inductive = document(
        "sce:kind=\"inductive\" name=\"probe\"",
        &format!(
            "  <sce:record name=\"Node\">\n    <datamodel>\n      \
             <data id=\"extra\" sce:type=\"{OBJECT}\" sce:direction=\"in\"/>\n      \
             <data id=\"children\" sce:type=\"list&lt;record:Node&gt;[4]\" sce:direction=\"in\"/>\n    \
             </datamodel>\n  </sce:record>\n"
        ),
    );
    refused(
        "a member of an inductive document",
        &inductive,
        &[],
        unsupported,
        &["field 'extra' of the member 'Node'", OBJECT, PLACES],
    );
    // An entry of a CBOR codec.
    let codec = document(
        "sce:kind=\"codec\" sce:encoding=\"cbor\" sce:codec-format=\"2\" name=\"probe\"",
        &format!(
            "  <datamodel>\n    <data id=\"raw\" sce:type=\"bytes\" sce:direction=\"in\"/>\n    \
             <data id=\"v\" sce:type=\"{OBJECT}\" sce:key=\"0\" sce:direction=\"out\"/>\n  \
             </datamodel>\n"
        ),
    );
    refused(
        "an entry of a CBOR codec",
        &codec,
        &[],
        unsupported,
        &["entry 'v'", OBJECT, PLACES],
    );
    // A rule of a text codec, by the record it reads.
    let text_codec = document(
        "sce:kind=\"codec\" sce:encoding=\"grammar\" sce:type=\"record:Item\" name=\"probe\"",
        &format!(
            "{}  <sce:token name=\"digits\" regexp=\"[0-9]{{1,9}}\" value=\"decimal\"/>\n  \
             <sce:rule name=\"item\" type=\"record:Item\">\n    \
             <sce:field name=\"id\" token=\"digits\"/>\n  </sce:rule>\n",
            imports(&[("Item", "item.scxml")])
        ),
    );
    refused(
        "a rule of a text codec",
        &text_codec,
        &[item()],
        unsupported,
        &["rule 'item'", "holds the field 'extra' of", OBJECT, PLACES],
    );
}

/// A1: a union a case of which holds a record with an object stands where the
/// record would: a field, a variable, an optional and a list's element, and its
/// own document is judged alone as any union's is.
#[test]
fn a_union_stands_where_the_record_of_its_case_may() {
    let siblings = fact();
    let (_, union) = &siblings[0];
    let (ok, out) = run(&SERVED, union, &siblings[1..], &[]);
    assert!(ok, "a union a case of which holds an object:\n{out}");
    for ty in [
        "union:Fact",
        "optional&lt;union:Fact&gt;",
        "list&lt;union:Fact&gt;[4]",
    ] {
        let probe = document(
            "sce:kind=\"event-schema\" name=\"probe\" sce:event-name=\"probe.sent\"",
            &format!(
                "{IMPORT_FACT}  <datamodel>\n    <data id=\"f\" sce:type=\"{ty}\" \
                 sce:direction=\"in\"/>\n  </datamodel>\n"
            ),
        );
        let (ok, out) = run(&SERVED, &probe, &siblings, &[]);
        assert!(ok, "{ty} in a field:\n{out}");
    }
}

/// A1: a member of an inductive document holds no object through a union either:
/// one the member's field names, and one that is the member itself.
#[test]
fn an_inductive_document_holds_no_object_through_a_union() {
    let unsupported = "generate/unsupported-feature";
    let named = document(
        "sce:kind=\"inductive\" name=\"probe\"",
        &format!(
            "{IMPORT_FACT}  <sce:record name=\"Node\">\n    <datamodel>\n      \
             <data id=\"held\" sce:type=\"union:Fact\" sce:direction=\"in\"/>\n      \
             <data id=\"children\" sce:type=\"list&lt;record:Node&gt;[4]\" sce:direction=\"in\"/>\n    \
             </datamodel>\n  </sce:record>\n"
        ),
    );
    refused(
        "a member's field of a union",
        &named,
        &fact(),
        unsupported,
        &[
            "field 'held' of the member 'Node'",
            "holds the field 'extra' of",
            OBJECT,
            PLACES,
        ],
    );
    let itself = document(
        "sce:kind=\"inductive\" name=\"probe\"",
        &format!(
            "  <sce:import kind=\"enum\" src=\"tree_kind.scxml\" as=\"TreeKind\"/>\n{}  \
             <sce:union name=\"Tree\">\n    <datamodel>\n      \
             <data id=\"kind\" sce:type=\"enum:TreeKind\">\n        \
             <sce:case variant=\"none\"/>\n        \
             <sce:case variant=\"held\" record=\"Item\"/>\n        \
             <sce:case variant=\"more\" record=\"More\"/>\n      </data>\n    </datamodel>\n  \
             </sce:union>\n  <sce:record name=\"More\">\n    <datamodel>\n      \
             <data id=\"trees\" sce:type=\"list&lt;union:Tree&gt;[2]\" sce:direction=\"in\"/>\n    \
             </datamodel>\n  </sce:record>\n",
            imports(&[("Item", "item.scxml")])
        ),
    );
    refused(
        "a member that is a union",
        &itself,
        &[
            (
                "tree_kind.scxml",
                kinds("tree_kind", &["none", "held", "more"]),
            ),
            item(),
        ],
        unsupported,
        &[
            "<sce:case variant=\"held\"> of the member 'Tree'",
            "holds the field 'extra' of",
            OBJECT,
            PLACES,
        ],
    );
}

/// A row of a view's table may be such a record (docs/adr/0163, "Amendment
/// (2026-12-27)"), one the view only imports is refused nowhere, and a parameter of a view
/// holds the object whose members a read asks for (docs/adr/0194, the amendment of
/// 2026-12-31): one that asks for none is refused as every parameter nothing reads is, and
/// not for its type.
#[test]
fn a_row_and_a_parameter_of_a_view_hold_an_object() {
    let plain = ("plain.scxml", schema("plain", &[], &[("id", "uint32", "")]));
    let note = (
        "note.scxml",
        schema("note", &[], &[("id", "uint32", ""), ("extra", OBJECT, "")]),
    );
    let (rows, total, next) = (
        ("rows", "list<record:Plain>[rows=10]", ""),
        ("total", "uint32", ""),
        ("next", "optional<record:Plain>", ""),
    );
    let of_rows = [("Plain", "plain.scxml")];
    let page = ("page.scxml", schema("page", &of_rows, &[rows, total, next]));
    // A page of a search counts no total.
    let found = ("found.scxml", schema("found", &of_rows, &[rows, next]));
    let imported = imports(&[
        ("Found", "found.scxml"),
        ("Item", "item.scxml"),
        ("Note", "note.scxml"),
        ("Page", "page.scxml"),
        ("Plain", "plain.scxml"),
    ]);
    let view = |param: &str, row: &str, cond: &str, page: &str| {
        document(
            "sce:kind=\"view\" name=\"probe\"",
            &format!(
                "{imported}{param}  <sce:table name=\"rows\" \
                 type=\"map&lt;uint32, record:{row}&gt;[10]\" public=\"true\"/>\n  <sce:query>\n    \
                 <sce:from table=\"rows\" as=\"r\"/>\n{cond}    <sce:select>\n      \
                 <sce:field name=\"id\" expr=\"r.key\"/>\n    </sce:select>\n    \
                 <sce:order by=\"id asc\"/>\n  </sce:query>\n  \
                 <sce:result type=\"record:Plain\" key=\"id\" bound=\"rows=10\"/>\n{page}"
            ),
        )
    };
    let siblings = [found, item(), note, page, plain];
    for row in ["Item", "Plain"] {
        let (ok, out) = run(&SERVED, &view("", row, "", ""), &siblings, &[]);
        assert!(ok, "a table of record:{row}:\n{out}");
    }
    let param = format!("  <sce:param name=\"given\" type=\"{OBJECT}\"/>\n");
    let sought = "    <sce:where cond=\"contains(r.row.extra, $given)\"/>\n";
    let read = "  <sce:page type=\"record:Found\" after=\"record:Plain\" examines=\"4\"/>\n";
    let (ok, out) = run(&SERVED, &view(&param, "Note", sought, read), &siblings, &[]);
    assert!(ok, "a parameter whose members are asked for:\n{out}");
    let unread = "  <sce:page type=\"record:Page\" after=\"record:Plain\"/>\n";
    refused(
        "a parameter nothing reads",
        &view(&param, "Note", "", unread),
        &siblings,
        "view/parameter-unused",
        &["given"],
    );
}

/// ... a seam and the documents of a test among them.
#[test]
fn a_seam_and_a_test_hold_no_object() {
    let unsupported = "generate/unsupported-feature";
    let held = "holds the field 'extra' of";
    let plain = ("plain.scxml", schema("plain", &[], &[("id", "uint32", "")]));
    let imported = imports(&[("Item", "item.scxml"), ("Plain", "plain.scxml")]);
    let seam = |result: &str| {
        document(
            "sce:kind=\"seam\" name=\"probe\"",
            &format!("{imported}  <sce:operation name=\"ask\" result=\"{result}\"/>\n"),
        )
    };
    let template = |ty: &str| {
        document(
            &format!("sce:kind=\"test-template\" name=\"probe\" sce:type=\"{ty}\""),
            &format!("{imported}  <sce:any-value/>\n"),
        )
    };
    let port = document(
        "sce:kind=\"test-port-type\" name=\"probe\"",
        &format!("{imported}  <sce:message type=\"Item\" direction=\"in\"/>\n"),
    );
    let siblings = [item(), plain];
    for (what, probe, naming) in [
        (
            "the answer of a seam",
            seam(OBJECT),
            "<sce:operation name=\"ask\">",
        ),
        ("the record a seam answers", seam("record:Item"), held),
        ("the type of a template", template(OBJECT), OBJECT),
        ("the record of a template", template("record:Item"), held),
        ("a message of a port", port, "<sce:message type=\"Item\">"),
    ] {
        refused(
            what,
            &probe,
            &siblings,
            unsupported,
            &[naming, OBJECT, PLACES],
        );
    }
    // The value of a suite's module parameter and of a port type's map parameter is a
    // literal, and no text is a value of the type, so the rule of each refuses it before
    // the place is asked.
    let mapped = document(
        "sce:kind=\"test-port-type\" name=\"probe\"",
        &format!(
            "{}  <sce:message type=\"Plain\" direction=\"in\"/>\n  \
             <sce:map-parameter id=\"given\" type=\"{OBJECT}\"/>\n",
            imports(&[("Plain", "plain.scxml")])
        ),
    );
    refused(
        "a map parameter of a port type",
        &mapped,
        &siblings[1..],
        "validation/attribute-rule-violated",
        &["<sce:map-parameter id=\"given\">", OBJECT],
    );
    let suite = document(
        "sce:kind=\"test-suite\" name=\"probe\"",
        &format!(
            "  <sce:import kind=\"test-case\" src=\"probe_case.scxml\" as=\"Case\"/>\n  \
             <sce:module-parameter id=\"given\" type=\"{OBJECT}\" value=\"{{}}\"/>\n  \
             <sce:execute test-case=\"Case\"/>\n"
        ),
    );
    refused(
        "a module parameter of a suite",
        &suite,
        &[],
        "validation/attribute-rule-violated",
        &["<sce:module-parameter id=\"given\">", OBJECT],
    );
}

/// ... an algorithm's parameters, its locals and its return among them. A
/// record that holds one is a parameter of an algorithm, of the record or of a
/// list of it, and nothing else of one (the amendment of 2027-01-01).
#[test]
fn an_algorithm_holds_no_object_and_carries_a_record_that_holds_one_as_a_parameter() {
    let algorithm = |aliases: &[(&str, &str)], param: &str, local: &str, returned: &str| {
        document(
            "sce:kind=\"algorithm\" name=\"probe\"",
            &format!(
                "{}  <sce:signature>\n    <sce:param name=\"given\" type=\"{}\"/>\n    \
                 <sce:return type=\"{}\"/>\n  </sce:signature>\n  <sce:body>\n{local}    \
                 <sce:return expr=\"1\"/>\n  </sce:body>\n",
                imports(aliases),
                escaped(param),
                escaped(returned)
            ),
        )
    };
    let unsupported = "generate/unsupported-feature";
    let local = format!("    <sce:var name=\"kept\" type=\"{OBJECT}\"/>\n");
    for (what, probe) in [
        ("a parameter", algorithm(&[], OBJECT, "", "int64")),
        ("a local", algorithm(&[], "int64", &local, "int64")),
        ("the return", algorithm(&[], "int64", "", OBJECT)),
    ] {
        refused(what, &probe, &[], unsupported, &[OBJECT, PLACES]);
    }
    let imported = [("Item", "item.scxml")];
    for (what, param) in [
        ("a parameter of a record that holds one", "record:Item"),
        ("a parameter of a list of one", "list<record:Item>[4]"),
    ] {
        let (ok, out) = run(
            &SERVED,
            &algorithm(&imported, param, "", "int64"),
            &[item()],
            &[],
        );
        assert!(ok, "{what} is refused:\n{out}");
    }
    let local = "    <sce:var name=\"kept\" type=\"record:Item\">\n      \
                 <sce:set name=\"id\" expr=\"given.id\"/>\n      \
                 <sce:set name=\"extra\" expr=\"given.extra\"/>\n    </sce:var>\n";
    for (what, probe) in [
        (
            "a local of a record that holds one",
            algorithm(&imported, "record:Item", local, "int64"),
        ),
        (
            "the return of a record that holds one",
            algorithm(&imported, "record:Item", "", "record:Item"),
        ),
    ] {
        refused(
            what,
            &probe,
            &[item()],
            unsupported,
            &["holds the field 'extra' of", OBJECT, PLACES],
        );
    }
}

/// A5: a backend outside the table refuses an event schema that holds one by
/// name, with the place, the type and the lanes that serve it, and one inside it
/// writes the schema's unit.
#[test]
fn a_lane_serves_an_object_or_refuses_it_by_name() {
    let (_, probe) = item();
    for lang in Language::ALL {
        let name = lang.canonical_name();
        let (ok, out) = run(&["check"], &probe, &[], &["-l", name]);
        if JSON_OBJECT_BACKENDS.contains(lang) {
            assert!(ok, "{name} serves an object:\n{out}");
            continue;
        }
        assert!(!ok, "{name} takes an object in silence:\n{out}");
        let served = JSON_OBJECT_BACKENDS
            .iter()
            .map(|lang| language_wire_name(*lang))
            .collect::<Vec<_>>()
            .join(", ");
        for named in [
            "generate/unsupported-feature",
            "the field 'extra'",
            OBJECT,
            &format!(
                "the {} backend does not serve one",
                language_wire_name(*lang)
            ),
            &format!("the lanes that serve one are {served}"),
            &LANES.replace('"', "\\\""),
        ] {
            assert!(out.contains(named), "{name} does not name {named}: {out}");
        }
    }
}

/// A5: a backend outside the table writes no unit of a record that holds one, so it
/// refuses each document whose unit would name that record's: the union a case of
/// which holds it, and a schema a field of which holds the record, that union or a list
/// of either. The refusal names the record, the field and the lanes that serve the type.
#[test]
fn a_lane_that_serves_none_refuses_every_document_that_names_the_record() {
    let siblings = fact();
    let (_, union) = &siblings[0];
    let holder = |ty: &str| {
        document(
            "sce:kind=\"event-schema\" name=\"probe\" sce:event-name=\"probe.sent\"",
            &format!(
                "{IMPORT_FACT}{}  <datamodel>\n    <data id=\"f\" sce:type=\"{}\" \
                 sce:direction=\"in\"/>\n  </datamodel>\n",
                imports(&[("Item", "item.scxml")]),
                escaped(ty)
            ),
        )
    };
    let mut documents = vec![("the union".to_string(), union.clone())];
    for ty in [
        "record:Item",
        "union:Fact",
        "optional<union:Fact>",
        "list<record:Item>[4]",
        "list<union:Fact>[4]",
    ] {
        documents.push((format!("a field of {ty}"), holder(ty)));
    }
    for lang in Language::ALL {
        if JSON_OBJECT_BACKENDS.contains(lang) {
            for (what, probe) in &documents {
                let name = lang.canonical_name();
                let (ok, out) = run(&["check", "-l", name], probe, &siblings, &[]);
                assert!(ok, "{what} on {name}:\n{out}");
            }
            continue;
        }
        let unserved = format!(
            "the {} backend does not serve one",
            language_wire_name(*lang)
        );
        for (what, probe) in &documents {
            refused_on(
                *lang,
                what,
                probe,
                &siblings,
                "generate/unsupported-feature",
                &[
                    "event-schema 'item'",
                    "the field 'extra'",
                    OBJECT,
                    &unserved,
                    LANES,
                ],
            );
        }
    }
}

/// A5: the schema handed to a model states the bounds beside any object, and a
/// position that needs the exact grammar refuses the type by name.
#[test]
fn the_schema_of_an_object_is_written_and_its_exact_grammar_refused() {
    let (_, probe) = item();
    let (ok, out) = run(&["payload-schema"], &probe, &[], &[]);
    assert!(ok, "a JSON Schema of an object:\n{out}");
    assert!(
        out.contains(
            "{\"type\":\"object\",\"x-sce-max-bytes\":16,\"x-sce-max-depth\":2,\
             \"x-sce-max-members\":3}"
        ),
        "{out}"
    );
    let (ok, out) = run(&["payload-schema"], &probe, &[], &["--format", "gbnf"]);
    assert!(!ok, "a grammar of an object:\n{out}");
    assert!(
        out.contains(OBJECT) && out.contains("counts neither the members nor the bytes"),
        "{out}"
    );
}

/// A5: the TTCN-3 export is a lane outside the table.
#[test]
fn the_ttcn3_export_refuses_an_object_by_name() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    write_event_schema(
        dir.path(),
        "item",
        "probe.item",
        "",
        &format!("    <data id=\"extra\" sce:type=\"{OBJECT}\" sce:direction=\"in\"/>\n"),
    );
    let suite = write_suite(dir.path(), "item", false);
    let record = match export_suite(&suite, &[]) {
        Ok(export) => panic!("an object is exported:\n{}", export.types_module),
        Err(ExportError::NotASuite(what)) => panic!("{what}"),
        Err(ExportError::Refused(refused)) => {
            let records = refused.to_diagnostics();
            serde_json::to_value(records[0].written_by(sce_build::GENERATOR_SOURCE_DIGEST))
                .expect("a record is JSON")
        }
    };
    assert_eq!(record["code"], "generate/unsupported-feature", "{record}");
    assert!(
        record["message"]
            .as_str()
            .is_some_and(|m| m.contains(OBJECT) && m.contains("Amendment (2026-12-25)")),
        "{record}"
    );
}
