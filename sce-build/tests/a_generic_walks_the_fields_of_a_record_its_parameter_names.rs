// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A generic over a `product` record walks the record's fields in the order
//! its schema declares them and builds a record by them (docs/adr/0209): the
//! declaration and the instance, steps 3 and 4 of that record's order of work.
//!
//! * The static statements (`<sce:fields>`, `<sce:shape>` with its
//!   `<sce:when>` arms, `<sce:build>`, `<sce:give>`) are read where a
//!   statement of an algorithm's body is, each held to where it stands and to
//!   what it names (D2 to D4, `validation/attribute-rule-violated`).
//! * No type has the patterns of two arms of one shape
//!   (`type-param/shape-arms-overlap`, D3).
//! * The generic is checked once by its forms (D5): the skeleton and one form
//!   per arm, each read as a generic is, so a refusal of a form is the
//!   generic's, on the generic's line, and what an arm's imports pass is judged
//!   where the generic's imports are read.
//! * The page a document is rendered to holds the statements and is read back
//!   as the same document.
//! * A parameter a walk reads or a build gives meets neither condition of data
//!   independence (docs/adr/0166, D7).
//! * An instance is the statements its record makes (D6): each walk and each
//!   build written field by field in the schema's order, each field by the arm
//!   its type has, and a field no arm takes refuses the instance by a code of
//!   its own (`type-param/field-shape-unmatched`, D3).
//! * The instances end (D8): an arm's import of its own generic passes names
//!   alone, no other import of an arm reaches the generic again, and an
//!   instance that imports itself is refused where it is made; an instance
//!   that imports another instance of its generic is no cycle of imports.
//! * The Rust units of a writer, a counter and a reader of a record's bytes,
//!   each at its record, write, count and read the bytes a model in this file
//!   does.
//!
//! The documents are those of `sce-build/tests/fixtures/field_walk/`, a writer
//! and a reader of a record's bytes with the two units the writer calls, and
//! the generics a test writes itself over `common::generic_documents`.

use crate::common;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::generic_documents::{algorithm, parse, LABEL};
use sce_build::forge::check_once::check_imports;
use sce_build::forge::cross_kind_check;
use sce_build::forge::data_independence::{conditions, Condition};
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located, ValidationError};
use sce_build::forge::import_source::{imported, ImportFailure, Imported};
use sce_build::forge::model::ParsedForge;
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::type_param;
use sce_build::forge::unpseudo;
use sce_build::generator::Language;
use sce_build::import_closure::{self, Role, WalkOptions};
use sce_build::{DocumentLabel, ForgeCompileOptions};
use tempfile::tempdir;

// ── The documents ───────────────────────────────────────────────────────────

/// The generics of the fixture directory, by name.
const GENERICS: [&str; 4] = ["record_write", "record_size", "record_byte", "record_read"];

/// `sce-build/tests/fixtures/field_walk/`.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/field_walk")
}

/// The text of the fixture `name`.
fn fixture(name: &str) -> String {
    std::fs::read_to_string(fixtures().join(format!("{name}.scxml")))
        .unwrap_or_else(|e| panic!("read the fixture {name}: {e}"))
}

/// The fixture `name`, read where every reader reads a document, under its
/// own name: its text and its parse.
fn read_fixture(name: &str) -> (String, ParsedForge) {
    let text = fixture(name);
    let file = format!("{name}.scxml");
    let label = DocumentLabel {
        identifier: name,
        diagnostic_label: &file,
    };
    let parsed = parse_forge_with_imports(&text, label)
        .unwrap_or_else(|e| panic!("{name} is accepted: {e:?}"))
        .expect("a forge document");
    (text, parsed)
}

/// A generic `probe` over the product record `R`, declaring `declarations`
/// beside it, that takes a value of `R`, counts into `total` by `body` and
/// returns the count.
fn walker(declarations: &str, body: &str) -> String {
    algorithm(
        &format!("  <sce:type-param name=\"R\" of=\"product\"/>\n{declarations}"),
        r#"    <sce:param name="value" type="$R"/>
    <sce:return type="uint64" may-fail="true"/>"#,
        &format!(
            "    <sce:var name=\"total\" type=\"uint64\" init=\"0\"/>\n{body}\n    \
             <sce:return expr=\"total\"/>"
        ),
    )
}

/// A walk of `value` whose item is `f` and whose field type is `F`, holding
/// one shape of `arms`.
fn walk(arms: &str) -> String {
    format!(
        r#"    <sce:fields of="value" item="f" field-type="F">
      <sce:shape of="$F">
{arms}
      </sce:shape>
    </sce:fields>"#
    )
}

/// An arm of the pattern `pattern`, as an attribute writes it, holding
/// `declarations` and then `statements`.
fn arm(pattern: &str, declarations: &str, statements: &str) -> String {
    format!(
        "        <sce:when type=\"{pattern}\">\n          {declarations}\n          \
         {statements}\n        </sce:when>"
    )
}

/// A statement that counts one.
const COUNT: &str = r#"<sce:assign target="total" expr="total + 1"/>"#;

/// The declaration of an arm's variable `W`, an unsigned number.
const UNSIGNED_W: &str = r#"<sce:type-param name="W" of="unsigned"/>"#;

/// A generic `probe` over the product record `R` that takes a byte string,
/// runs `body` and returns the record `made`.
fn builder(body: &str) -> String {
    algorithm(
        r#"  <sce:type-param name="R" of="product"/>"#,
        r#"    <sce:param name="data" type="bytes[256]"/>
    <sce:return type="$R" may-fail="true"/>"#,
        &format!("{body}\n    <sce:return expr=\"made\"/>"),
    )
}

/// A build of `made`, a record of `R`, whose field type is `F`, holding
/// `children`.
fn build(children: &str) -> String {
    format!(
        r#"    <sce:build name="made" type="$R" field-type="F">
{children}
    </sce:build>"#
    )
}

/// One shape over `F` of `arms`.
fn shape(arms: &str) -> String {
    format!("      <sce:shape of=\"$F\">\n{arms}\n      </sce:shape>")
}

// ── What a refusal says ─────────────────────────────────────────────────────

fn refused(text: &str) -> Located<ForgeError> {
    match parse_forge_with_imports(text, LABEL) {
        Ok(_) => panic!("the generic is refused:\n{text}"),
        Err(refused) => refused,
    }
}

/// The wire code of a refusal.
fn code_of(err: &Located<ForgeError>) -> DiagnosticCode {
    err.error.to_diagnostics()[0].code
}

/// The element and the rule of the `validation/attribute-rule-violated`
/// refusal of `text`.
fn rule_broken(text: &str) -> (String, String) {
    let err = refused(text);
    match &err.error {
        ForgeError::Validation(refusal) => match refusal.as_ref() {
            ValidationError::AttributeRuleViolated { element, rule, .. } => {
                (element.clone(), rule.clone())
            }
            other => panic!("validation/attribute-rule-violated, got {other:?}\n{text}"),
        },
        other => panic!("validation/attribute-rule-violated, got {other:?}\n{text}"),
    }
}

/// The 1-based line of `text` that first holds `needle`.
fn line_holding(text: &str, needle: &str) -> u32 {
    let index = text
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("a line holds {needle}"));
    u32::try_from(index + 1).expect("a line number fits")
}

/// Every `static` tag the tree of a parse holds: which static statements the
/// document's model carries.
fn statics(tree: &serde_json::Value, found: &mut BTreeSet<String>) {
    match tree {
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::String(tag)) = map.get("static") {
                found.insert(tag.clone());
            }
            for value in map.values() {
                statics(value, found);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                statics(item, found);
            }
        }
        _ => {}
    }
}

/// The static statements the model of `parsed` carries, by tag.
fn statics_of(parsed: &ParsedForge) -> Vec<String> {
    let tree = serde_json::to_value(&parsed.document).expect("a model serializes");
    let mut found = BTreeSet::new();
    statics(&tree, &mut found);
    found.into_iter().collect()
}

// ── The fixtures ────────────────────────────────────────────────────────────

/// Turns red if a form of a fixture is refused: each generic of the fixture
/// directory is read, with the statements it writes in its model, and what its
/// arms' imports pass holds the generics they name.
#[test]
fn the_fixtures_are_accepted_and_carry_their_static_statements() {
    let walked: &[&str] = &["fields", "shape"];
    let built: &[&str] = &["build", "give", "shape"];
    for (name, held) in [
        ("record_write", walked),
        ("record_size", walked),
        ("record_byte", walked),
        ("record_read", built),
    ] {
        let (_, parsed) = read_fixture(name);
        assert_eq!(statics_of(&parsed), held, "{name}");
        check_imports(&parsed, &fixtures(), &format!("{name}.scxml"))
            .unwrap_or_else(|e| panic!("the imports of {name} are accepted: {e:?}"));
    }
    // The records the generics are instantiated at are written documents.
    for name in ["walk_item", "walk_record", "walk_flat"] {
        let (_, parsed) = read_fixture(name);
        assert!(parsed.parameters.is_empty(), "{name}");
    }
}

/// A walk whose arms tell an unsigned number from a bool is accepted, each
/// arm's body judged under what its pattern says of the item.
#[test]
fn a_walk_is_accepted_where_each_arm_holds_what_its_pattern_grants() {
    let text = walker(
        "",
        &walk(&format!(
            "{}\n{}",
            arm(
                "$W",
                UNSIGNED_W,
                r#"<sce:var name="wide" type="uint64" init="f"/> <sce:assign target="total" expr="total + wide"/>"#
            ),
            arm(
                "bool",
                "",
                r#"<sce:if cond="f"><sce:assign target="total" expr="total + 1"/></sce:if>"#
            ),
        )),
    );
    assert_eq!(statics_of(&parse(&text)), ["fields", "shape"]);
    // A build whose one arm gives a bool.
    let text = builder(&build(&shape(&arm(
        "bool",
        "",
        r#"<sce:give expr="len(data) === 0"/>"#,
    ))));
    assert_eq!(statics_of(&parse(&text)), ["build", "give", "shape"]);
}

/// Turns red if the item of a walk is written in an arm's form with the bound
/// its pattern states of a list: a parameter states no outermost bound of a
/// list (SCE_FORGE.md section 4.12), so the form would be refused for a
/// pattern the rules of form admit.
#[test]
fn a_list_pattern_that_states_a_bound_is_read_as_a_view_of_any_length() {
    for (pattern, declarations) in [
        (
            "list&lt;$E&gt;[$N]",
            r#"<sce:type-param name="E" of="product"/> <sce:bound-param name="N"/>"#,
        ),
        (
            "list&lt;$E&gt;[4]",
            r#"<sce:type-param name="E" of="product"/>"#,
        ),
        ("list&lt;uint16&gt;[4]", ""),
    ] {
        let text = walker(
            "",
            &walk(&arm(
                pattern,
                declarations,
                r#"<sce:assign target="total" expr="total + len(f)"/>"#,
            )),
        );
        assert_eq!(statics_of(&parse(&text)), ["fields", "shape"], "{pattern}");
    }
}

/// Turns red if the item of a text arm is held to a bound in its form, or if
/// a parameter of the generic's own signature that states none is not refused:
/// the rule that a parameter states the most its argument holds
/// (docs/adr/0169, D2.4, `algorithm/param-unbounded`) holds the signature a
/// call is held to, judged where the generic itself is read, and the item
/// stands for a field whose bound its record's schema states.
#[test]
fn the_signature_states_its_bounds_and_a_walks_item_is_held_to_none() {
    let walked = walk(&arm(
        "string",
        "",
        r#"<sce:assign target="total" expr="total + len(f)"/>"#,
    ));
    parse(&walker("", &walked));
    let declared = r#"<sce:param name="value" type="$R"/>"#;
    let text = walker("", &walked).replacen(
        declared,
        &format!("{declared}\n    <sce:param name=\"label\" type=\"string\"/>"),
        1,
    );
    let err = refused(&text);
    assert!(
        matches!(code_of(&err), DiagnosticCode::AlgorithmParamUnbounded),
        "{}: {err}",
        code_of(&err).as_str()
    );
    match &err.error {
        ForgeError::Validation(refusal) => match refusal.as_ref() {
            ValidationError::AlgorithmParamUnbounded { param, ty, .. } => {
                assert_eq!((param.as_str(), ty.as_str()), ("label", "string"));
            }
            other => panic!("algorithm/param-unbounded, got {other:?}"),
        },
        other => panic!("algorithm/param-unbounded, got {other:?}"),
    }
    assert_eq!(
        err.location.line,
        Some(line_holding(&text, r#"name="label""#))
    );
}

// ── Where a statement stands and what it names ──────────────────────────────

/// Each rule of form of docs/adr/0209 (D2 to D4), broken once: the refusal is
/// `validation/attribute-rule-violated` at the element that breaks it, with
/// the rule.
#[test]
fn each_rule_of_form_is_held_where_the_statement_is_written() {
    let counted_arm = arm("bool", "", COUNT);
    let given_arm = arm("bool", "", r#"<sce:give expr="true"/>"#);
    let cases: Vec<(&str, String, &str, &str)> = vec![
        (
            "a walk of a local",
            walker(
                "",
                &format!(
                    "    <sce:var name=\"n\" type=\"uint64\" init=\"0\"/>\n{}",
                    walk(&counted_arm).replace(r#"of="value""#, r#"of="n""#)
                ),
            ),
            "<sce:fields>",
            "a walk reads a view",
        ),
        (
            "a walk of a parameter of a class that is not product",
            algorithm(
                r#"  <sce:type-param name="T" of="record"/>"#,
                r#"    <sce:param name="value" type="$T"/>
    <sce:return type="uint64" may-fail="true"/>"#,
                &format!(
                    "    <sce:var name=\"total\" type=\"uint64\" init=\"0\"/>\n{}\n    \
                     <sce:return expr=\"total\"/>",
                    walk(&counted_arm)
                ),
            ),
            "<sce:fields>",
            "that holds `product`",
        ),
        (
            "a walk in a walk",
            walker(
                "",
                &format!(
                    r#"    <sce:fields of="value" item="g" field-type="G">
{}
    </sce:fields>"#,
                    walk(&counted_arm)
                ),
            ),
            "<sce:fields>",
            "a walk stands in no other static statement",
        ),
        (
            "a walk in an arm",
            walker(
                "",
                &walk(&arm(
                    "bool",
                    "",
                    r#"<sce:fields of="value" item="g" field-type="G"><sce:shape of="$G"><sce:when type="bool"><sce:assign target="total" expr="total + 1"/></sce:when></sce:shape></sce:fields>"#,
                )),
            ),
            "<sce:fields>",
            "a walk stands in no other static statement",
        ),
        (
            "a shape in no walk",
            walker("", &shape(&counted_arm)),
            "<sce:shape>",
            "a shape stands in the body of a <sce:fields>",
        ),
        (
            "a shape in an arm",
            walker(
                "",
                &walk(&arm(
                    "bool",
                    "",
                    r#"<sce:shape of="$F"><sce:when type="bool"><sce:assign target="total" expr="total + 1"/></sce:when></sce:shape>"#,
                )),
            ),
            "<sce:shape>",
            "a shape stands in the body of a <sce:fields>",
        ),
        (
            "a shape of another name",
            walker(
                "",
                &walk(&counted_arm).replace(r#"<sce:shape of="$F">"#, r#"<sce:shape of="$G">"#),
            ),
            "<sce:shape>",
            "the field type of the <sce:fields> the shape stands in",
        ),
        (
            "the item read outside every arm",
            walker(
                "",
                &walk(&counted_arm).replace(
                    "      <sce:shape",
                    "      <sce:assign target=\"total\" expr=\"total + f\"/>\n      <sce:shape",
                ),
            ),
            "<sce:assign>",
            "is read only inside an arm",
        ),
        (
            "an item named as a local is",
            walker(
                "",
                &walk(&counted_arm).replace(r#"item="f""#, r#"item="total""#),
            ),
            "<sce:fields>",
            "declared once in the document",
        ),
        (
            "a field type named as a parameter is",
            walker(
                "",
                &walk(&counted_arm)
                    .replace(r#"field-type="F""#, r#"field-type="R""#)
                    .replace(r#"of="$F""#, r#"of="$R""#),
            ),
            "<sce:fields>",
            "declared once in the document",
        ),
        (
            "an arm outside a shape",
            walker("", &format!("    {}", counted_arm.trim())),
            "<sce:when>",
            "an arm stands only in a <sce:shape>",
        ),
        (
            "a variable its arm's pattern does not write",
            walker("", &walk(&arm("bool", UNSIGNED_W, COUNT))),
            "<sce:type-param>",
            "does not occur in",
        ),
        (
            "a pattern that names a parameter of the document",
            walker("", &walk(&arm("$R", "", COUNT))),
            "<sce:when>",
            "is no variable of the arm",
        ),
        (
            "a pattern that names a document",
            walker("", &walk(&arm("record:Entry", "", COUNT))),
            "<sce:when>",
            "a pattern names no document",
        ),
        (
            "a bracket that is an expression",
            walker(
                "",
                &walk(&arm(
                    "string[2 * $N]",
                    r#"<sce:bound-param name="N"/>"#,
                    COUNT,
                )),
            ),
            "<sce:when>",
            "the bracket of a pattern",
        ),
        (
            "a bracket that is a bound parameter of the document",
            walker(
                r#"  <sce:bound-param name="M"/>"#,
                &walk(&arm("string[$M]", "", COUNT)),
            ),
            "<sce:when>",
            "the bracket of a pattern",
        ),
        (
            "a pattern that is a map",
            walker("", &walk(&arm("map&lt;uint8, uint8&gt;[4]", "", COUNT))),
            "<sce:when>",
            "a pattern is no map and no set",
        ),
        (
            "a variable declared after a statement",
            walker("", &walk(&arm("$W", "", &format!("{COUNT} {UNSIGNED_W}")))),
            "<sce:type-param>",
            "an arm declares its variables as its first children",
        ),
        (
            "an import written after a statement",
            walker(
                "",
                &walk(&arm(
                    "bool",
                    "",
                    &format!(
                        r#"{COUNT} <sce:import kind="algorithm" src="other.scxml" as="other"/>"#
                    ),
                )),
            ),
            "<sce:import>",
            "an arm's imports follow its declarations",
        ),
        (
            "an algorithm parameter of an arm",
            walker(
                "",
                &walk(&arm(
                    "bool",
                    r#"<sce:algorithm-param name="before"><sce:signature><sce:return type="bool"/></sce:signature></sce:algorithm-param>"#,
                    COUNT,
                )),
            ),
            "<sce:algorithm-param>",
            "an arm declares no algorithm parameter",
        ),
        (
            "a give in an arm of a walk",
            walker("", &walk(&arm("bool", "", r#"<sce:give expr="true"/>"#))),
            "<sce:give>",
            "a give stands at the top level of an arm of a <sce:build>'s shape",
        ),
        (
            "a build of a type that is no product parameter",
            builder(&build(&shape(&given_arm))).replace(
                r#"<sce:build name="made" type="$R""#,
                r#"<sce:build name="made" type="uint8""#,
            ),
            "<sce:build>",
            "a build makes a record by its fields",
        ),
        (
            "a build that holds a statement beside its shape",
            builder(&build(&format!(
                "      <sce:var name=\"seen\" type=\"bool\" init=\"true\"/>\n{}",
                shape(&given_arm)
            ))),
            "<sce:build>",
            "the body of a build is one <sce:shape>",
        ),
        (
            "an arm of a build that gives nothing",
            builder(&build(&shape(&arm(
                "bool",
                "",
                r#"<sce:var name="seen" type="bool" init="true"/>"#,
            )))),
            "<sce:when>",
            "this arm holds 0",
        ),
        (
            "an arm of a build that gives twice",
            builder(&build(&shape(&arm(
                "bool",
                "",
                r#"<sce:give expr="true"/> <sce:give expr="false"/>"#,
            )))),
            "<sce:when>",
            "this arm holds 2",
        ),
        (
            "a give under a branch",
            builder(&build(&shape(&arm(
                "bool",
                "",
                r#"<sce:if cond="len(data) === 0"><sce:give expr="true"/></sce:if>"#,
            )))),
            "<sce:give>",
            "a give stands at the top level of an arm of a <sce:build>'s shape",
        ),
        (
            "the record of a build read inside it",
            builder(&build(&shape(&arm(
                "bool",
                "",
                r#"<sce:give expr="made"/>"#,
            )))),
            "<sce:give>",
            "is not read: it is a value once every field is given",
        ),
    ];
    for (what, text, element, rule) in cases {
        let (refused_element, refused_rule) = rule_broken(&text);
        assert_eq!(refused_element, element, "{what}: {refused_rule}");
        assert!(
            refused_rule.contains(rule),
            "{what}: the rule is `{refused_rule}`, which holds no `{rule}`"
        );
        assert!(
            refused_rule.contains("docs/adr/0209"),
            "{what}: {refused_rule}"
        );
    }
}

/// What a shape holds is its arms and nothing else, a walk and a shape hold
/// something, and an arm's alias is none of the document's: each refused by
/// the code the same fault has elsewhere.
#[test]
fn what_a_shape_and_an_arm_hold_is_refused_by_the_code_of_the_fault() {
    let counted_arm = arm("bool", "", COUNT);
    // A statement where an arm stands.
    let err = refused(&walker("", &walk(&format!("        {COUNT}"))));
    assert!(
        matches!(
            code_of(&err),
            DiagnosticCode::ValidationUnexpectedChildElement
        ),
        "{}: {err}",
        code_of(&err).as_str()
    );
    // A shape of no arm.
    let err = refused(&walker("", &walk("")));
    assert!(
        matches!(code_of(&err), DiagnosticCode::ValidationEmptyCollection),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert!(err.error.to_string().contains("<sce:shape>"), "{err}");
    // A walk of no statement.
    let err = refused(&walker(
        "",
        r#"    <sce:fields of="value" item="f" field-type="F"/>"#,
    ));
    assert!(
        matches!(code_of(&err), DiagnosticCode::ValidationEmptyCollection),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert!(err.error.to_string().contains("<sce:fields>"), "{err}");
    // An arm's import under an alias the document's own import has.
    let text = walker(
        r#"  <sce:import kind="algorithm" src="same.scxml" as="same"/>"#,
        &walk(&arm(
            "bool",
            r#"<sce:import kind="algorithm" src="other.scxml" as="same"/>"#,
            COUNT,
        )),
    );
    let err = refused(&text);
    assert!(
        matches!(code_of(&err), DiagnosticCode::ValidationDuplicateId),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert_eq!(
        err.location.line,
        Some(line_holding(&text, r#"src="other.scxml""#))
    );
    // The same arm under an alias of its own is accepted.
    parse(&text.replace(
        r#"src="other.scxml" as="same""#,
        r#"src="other.scxml" as="other""#,
    ));
    parse(&walker("", &walk(&counted_arm)));
}

// ── Coherence ───────────────────────────────────────────────────────────────

/// The refusal of the two arms `first` and `second` of one shape, each a
/// pattern with its declarations.
fn overlapping(first: (&str, &str), second: (&str, &str)) -> (String, Located<ForgeError>) {
    let text = walker(
        "",
        &walk(&format!(
            "{}\n{}",
            arm(first.0, first.1, COUNT),
            arm(second.0, second.1, COUNT)
        )),
    );
    let err = refused(&text);
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamShapeArmsOverlap),
        "{}: {err}",
        code_of(&err).as_str()
    );
    (text, err)
}

/// Turns red if two arms a type has both of are accepted: the refusal is
/// `type-param/shape-arms-overlap` at the second arm, names a type that has
/// both patterns, and carries the first arm as a related site.
#[test]
fn two_arms_one_type_has_both_of_are_refused_where_the_second_is_written() {
    // A variable over the unsigned numbers and one of them.
    let (text, err) = overlapping(("$W", UNSIGNED_W), ("uint8", ""));
    assert_eq!(
        err.location.line,
        Some(line_holding(&text, r#"<sce:when type="uint8">"#))
    );
    let related = err.related();
    assert_eq!(related.len(), 1, "{related:?}");
    assert_eq!(
        related[0].location.line,
        Some(line_holding(&text, r#"<sce:when type="$W">"#))
    );
    assert_eq!(related[0].actual.as_deref(), Some("$W"));
    let record = err.error.to_diagnostics().remove(0);
    assert_eq!(record.actual.as_deref(), Some("uint8"));
    let said = err.error.to_string();
    assert!(said.contains("`uint8` has both patterns"), "{said}");
    assert!(said.contains("docs/adr/0209, D3"), "{said}");

    // Two variables whose classes one form holds: the narrowest unsigned.
    let (_, err) = overlapping(
        ("$A", r#"<sce:type-param name="A" of="integer"/>"#),
        ("$B", r#"<sce:type-param name="B" of="unsigned"/>"#),
    );
    assert!(
        err.error.to_string().contains("`uint8` has both patterns"),
        "{err}"
    );
    // A text of any bound and a text of one bound.
    let (_, err) = overlapping(("string", ""), ("string[8]", ""));
    assert!(
        err.error.to_string().contains("a text has both patterns"),
        "{err}"
    );
    // Two lists whose elements one form holds, one of any bound.
    let (_, err) = overlapping(
        (
            "list&lt;$E&gt;",
            r#"<sce:type-param name="E" of="product"/>"#,
        ),
        (
            "list&lt;$G&gt;[4]",
            r#"<sce:type-param name="G" of="record"/>"#,
        ),
    );
    assert!(
        err.error
            .to_string()
            .contains("a list of a record has both patterns"),
        "{err}"
    );
    // A variable with no class has every form.
    let (_, err) = overlapping(("$T", r#"<sce:type-param name="T"/>"#), ("bool", ""));
    assert!(
        err.error.to_string().contains("`bool` has both patterns"),
        "{err}"
    );
}

/// Arms no type has two of are one shape: the classes of two variables part,
/// two numbers differ as bounds, and a list's element parts two lists.
#[test]
fn arms_no_type_has_two_of_are_accepted() {
    let arms = [
        arm("$U", r#"<sce:type-param name="U" of="unsigned"/>"#, COUNT),
        arm("$S", r#"<sce:type-param name="S" of="signed"/>"#, COUNT),
        arm("$X", r#"<sce:type-param name="X" of="float"/>"#, COUNT),
        arm("bool", "", COUNT),
        arm("string[8]", "", COUNT),
        arm("string[16]", "", COUNT),
        arm("bytes", "", COUNT),
        arm(
            "list&lt;$E&gt;",
            r#"<sce:type-param name="E" of="product"/>"#,
            COUNT,
        ),
        arm(
            "list&lt;$C&gt;",
            r#"<sce:type-param name="C" of="scalar"/>"#,
            COUNT,
        ),
    ]
    .join("\n");
    assert_eq!(
        statics_of(&parse(&walker("", &walk(&arms)))),
        ["fields", "shape"]
    );
}

// ── The check once, form by form ────────────────────────────────────────────

/// Turns red if an arm's body is not judged under its pattern: an operation no
/// class of the arm's variable grants is `type-param/class-not-held`, the
/// generic's refusal, on the generic's line.
#[test]
fn a_refusal_of_a_form_is_the_generics_on_the_generics_line() {
    let text = walker(
        "",
        &walk(&arm(
            "$T",
            r#"<sce:type-param name="T"/>"#,
            r#"<sce:if cond="f === f"><sce:assign target="total" expr="total + 1"/></sce:if>"#,
        )),
    );
    let err = refused(&text);
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamClassNotHeld),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert_eq!(err.location.file, "probe.scxml");
    assert_eq!(
        err.location.line,
        Some(line_holding(&text, r#"cond="f === f""#))
    );
    match &err.error {
        ForgeError::Validation(refusal) => match refusal.as_ref() {
            ValidationError::ClassNotHeld { parameter, .. } => assert_eq!(parameter, "T"),
            other => panic!("type-param/class-not-held, got {other:?}"),
        },
        other => panic!("type-param/class-not-held, got {other:?}"),
    }
    // The same body under the class that grants the comparison is accepted.
    parse(&text.replace(
        r#"<sce:type-param name="T"/>"#,
        r#"<sce:type-param name="T" of="key"/>"#,
    ));
}

/// A variable is its arm's alone, and a parameter of the document is used by
/// the arm that names it: a form is a part of the generic, judged of its
/// parameters as a whole.
#[test]
fn a_variable_is_its_arms_alone_and_a_parameter_an_arm_names_is_used() {
    // An arm reads the width of another arm's variable.
    let text = walker(
        "",
        &walk(&format!(
            "{}\n{}",
            arm("$W", UNSIGNED_W, COUNT),
            arm(
                "bool",
                "",
                r#"<sce:assign target="total" expr="total + _x.types.$W.bits"/>"#
            ),
        )),
    );
    let err = refused(&text);
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamUnknownParameter),
        "{}: {err}",
        code_of(&err).as_str()
    );
    assert_eq!(
        err.location.line,
        Some(line_holding(&text, "_x.types.$W.bits"))
    );
    // A bound parameter of the document one arm alone reads is used.
    let reads_the_bound = walk(&format!(
        "{}\n{}",
        arm("$W", UNSIGNED_W, COUNT),
        arm(
            "bool",
            "",
            r#"<sce:assign target="total" expr="total + _x.limits.$M"/>"#
        ),
    ));
    parse(&walker(
        r#"  <sce:bound-param name="M"/>"#,
        &reads_the_bound,
    ));
    // One nothing reads is unused, as in any generic.
    let err = refused(&walker(
        r#"  <sce:bound-param name="M"/>"#,
        &walk(&arm("bool", "", COUNT)),
    ));
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamParameterUnused),
        "{}: {err}",
        code_of(&err).as_str()
    );
}

/// Turns red if what an arm's import passes is not held to the generic it
/// names: an arm that imports `record_size` at a variable of the class
/// `record`, which no `product` entails, is accepted where it is read and
/// refused where the generic's imports are.
#[test]
fn what_an_arms_import_passes_is_judged_where_the_imports_are_read() {
    let dir = tempdir().expect("tempdir");
    std::fs::copy(
        fixtures().join("record_size.scxml"),
        dir.path().join("record_size.scxml"),
    )
    .expect("copy the fixture");
    let element = |class: &str| {
        walker(
            "",
            &walk(&arm(
                "list&lt;$E&gt;",
                &format!(
                    r#"<sce:type-param name="E" of="{class}"/>
          <sce:import kind="algorithm" src="record_size.scxml" as="elementSize">
            <sce:type-arg name="R" type="$E"/>
          </sce:import>"#
                ),
                r#"<sce:foreach item="e" in="f">
            <sce:var name="size" type="uint64" init="elementSize(e)"/>
            <sce:assign target="total" expr="total + size"/>
          </sce:foreach>"#,
            )),
        )
    };
    let held = parse(&element("product"));
    check_imports(&held, dir.path(), "probe.scxml").expect("a product is passed a product");
    let narrower = parse(&element("record"));
    let err = check_imports(&narrower, dir.path(), "probe.scxml")
        .expect_err("a record is no argument of a product parameter");
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamArgumentOutsideClass),
        "{}: {err}",
        code_of(&err).as_str()
    );
}

// ── The page ────────────────────────────────────────────────────────────────

/// Turns red if the page of a document leaves out a static statement or reads
/// one back as another: each generic of the fixtures is rendered, holds its
/// statements by their words, and reads back as the same model.
#[test]
fn the_page_holds_the_statements_and_reads_back_as_the_same_document() {
    for name in GENERICS {
        let (_, parsed) = read_fixture(name);
        assert!(unpseudo::covers(&parsed.document), "{name}");
        let rendered = sce_build::forge::pseudo::render(&parsed.document)
            .unwrap_or_else(|e| panic!("{name} is rendered: {e:?}"));
        let read_back = unpseudo::parse(&rendered)
            .unwrap_or_else(|e| panic!("the page of {name} is read back:\n{rendered}\n{e:?}"));
        assert_eq!(
            unpseudo::ir_for_comparison(&parsed.document).expect("a model serialises"),
            unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
            "{name}:\n{rendered}"
        );
        let lines: Vec<&str> = rendered.lines().map(str::trim).collect();
        let heads: &[&str] = if name == "record_read" {
            &[
                "build made: $R field-type F:",
                "shape $F:",
                "when $W:",
                "when bool:",
            ]
        } else {
            &[
                "fields f in value field-type F:",
                "shape $F:",
                "when $W:",
                "when bool:",
            ]
        };
        for head in heads {
            assert!(
                lines.contains(head),
                "{name}: no line `{head}` on the page:\n{rendered}"
            );
        }
    }
    // An arm's variables and its imports are lines of the arm.
    let (_, parsed) = read_fixture("record_write");
    let rendered = sce_build::forge::pseudo::render(&parsed.document).expect("a page");
    let lines: Vec<&str> = rendered.lines().map(str::trim).collect();
    for line in [
        "type-param W: unsigned",
        "type-param E: product",
        "import elementByte: algorithm record_byte.scxml",
        "type-arg R: $E",
    ] {
        assert!(
            lines.contains(&line),
            "no line `{line}` on the page:\n{rendered}"
        );
    }
}

// ── Data independence ───────────────────────────────────────────────────────

/// Turns red if a walk or a build is read as a move: the parameter whose
/// fields a generic reads or gives meets neither condition of data
/// independence (docs/adr/0166, D7), and the statement is the witness.
#[test]
fn a_parameter_walked_or_built_meets_neither_condition() {
    for (name, statement, said) in [
        (
            "record_size",
            "<sce:fields ",
            "a walk over the fields of a value of `$R`",
        ),
        (
            "record_read",
            "<sce:build ",
            "a build of a value of `$R` by its fields",
        ),
    ] {
        let (text, parsed) = read_fixture(name);
        let file = format!("{name}.scxml");
        let label = DocumentLabel {
            identifier: name,
            diagnostic_label: &file,
        };
        let condition = conditions(&parsed, &text, label, &fixtures())
            .unwrap_or_else(|e| panic!("the condition of {name} is computed: {e:?}"))
            .remove("R")
            .expect("the parameter R has a condition");
        let witness = match condition {
            Condition::Neither(witness) => witness,
            other => panic!("{name}: neither condition, got {other:?}"),
        };
        assert_eq!(
            witness.location.line,
            Some(line_holding(&text, statement)),
            "{name}"
        );
        assert!(witness.sentence.contains(said), "{}", witness.sentence);
        assert!(witness.through.is_empty(), "{name}");
    }
}

// ── An instance ─────────────────────────────────────────────────────────────

/// An algorithm `probe` that imports the generic `generic` as `made` at the
/// record of `record`, passing `more` beside it, and calls nothing.
fn importer(record: &str, generic: &str, more: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe" version="1.0">
  <sce:import kind="event-schema" src="{record}.scxml" as="Rec"/>
  <sce:import kind="algorithm" src="{generic}.scxml" as="made">
    <sce:type-arg name="R" type="record:Rec"/>
    {more}
  </sce:import>
  <sce:signature>
    <sce:param name="x" type="uint8"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="x &gt; 0"/>
  </sce:body>
</scxml>
"#
    )
}

/// An algorithm `probe` that imports the generic `generic`, one that takes
/// a record and returns a `uint64`, at the record of `record`, and calls it.
fn caller(record: &str, generic: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe" version="1.0">
  <sce:import kind="event-schema" src="{record}.scxml" as="Rec"/>
  <sce:import kind="algorithm" src="{generic}.scxml" as="made">
    <sce:type-arg name="R" type="record:Rec"/>
  </sce:import>
  <sce:signature>
    <sce:param name="value" type="record:Rec"/>
    <sce:return type="uint64" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="made(value)"/>
  </sce:body>
</scxml>
"#
    )
}

/// An event schema `name` that holds `imports` and the fields `fields`,
/// each an id and its type as an attribute writes it.
fn record(name: &str, imports: &str, fields: &[(&str, &str)]) -> String {
    let event = name.replace('_', ".");
    let fields: String = fields
        .iter()
        .map(|(id, ty)| format!("    <data id=\"{id}\" sce:type=\"{ty}\" sce:direction=\"in\"/>\n"))
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{event}">
{imports}
  <datamodel>
{fields}  </datamodel>
</scxml>
"#
    )
}

/// The fixtures copied into a scratch directory, with `documents` written
/// beside them, each a file name and its text.
fn beside_the_fixtures(documents: &[(&str, String)]) -> tempfile::TempDir {
    let dir = tempdir().expect("tempdir");
    for entry in std::fs::read_dir(fixtures()).expect("the fixture directory is read") {
        let path = entry.expect("an entry of the fixture directory").path();
        let name = path.file_name().expect("a fixture has a file name");
        std::fs::copy(&path, dir.path().join(name)).expect("copy the fixture");
    }
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    dir
}

/// The instance the import `made` of `importer` names, read from `dir` as
/// every reader of an imported document reads it.
fn instance_of(dir: &Path, importer: &str) -> Result<Imported, Located<ForgeError>> {
    let parsed = parse(importer);
    let import = parsed
        .imports
        .iter()
        .find(|import| import.alias == "made")
        .expect("the import of the generic");
    match imported(dir, import) {
        Ok(read) => Ok(read),
        Err(ImportFailure::Refused(refusal)) => Err(refusal),
        Err(ImportFailure::Unread(error)) => panic!("the generic is read: {error}"),
    }
}

/// The instance the import `made` of `importer` names, accepted.
fn accepted(dir: &Path, importer: &str) -> Imported {
    instance_of(dir, importer)
        .unwrap_or_else(|refused| panic!("the instance is read: {refused:?}\n{importer}"))
}

/// The refusal of the instance the import `made` of `importer` names.
fn refused_instance(dir: &Path, importer: &str) -> Located<ForgeError> {
    match instance_of(dir, importer) {
        Ok(read) => panic!("the instance is refused:\n{}", read.source.content),
        Err(refused) => refused,
    }
}

/// Fails unless `text` holds each of `needles`, each after the one before.
fn holds_in_order(text: &str, needles: &[&str]) {
    let mut from = 0;
    for needle in needles {
        match text[from..].find(needle) {
            Some(at) => from += at + needle.len(),
            None => panic!("no `{needle}` past byte {from} of:\n{text}"),
        }
    }
}

/// The body of an instance's text: what stands from its `<sce:body>` on.
fn body_of(text: &str) -> &str {
    &text[text.find("<sce:body>").expect("an algorithm has a body")..]
}

/// Turns red if an instance leaves a static statement in its text, writes a
/// field by another arm than the one its type has or out of the schema's
/// order, lets two copies share a local, or moves a node off its row:
/// `record_size` at `walk_record` is the statements of the five fields, a
/// number's width written as its literal, the item as the read of the field,
/// each local under its copy's prefix, and the list's arm calling the import
/// the instance holds of its own generic at the element's record.
#[test]
fn an_instance_writes_each_field_by_the_arm_its_type_has_in_the_schemas_order() {
    let got = accepted(&fixtures(), &importer("walk_record", "record_size", ""));
    let made = got
        .source
        .instance
        .as_ref()
        .expect("the import is read as an instance");
    let parsed = got
        .parsed
        .as_ref()
        .expect("an instance is a forge document");
    assert!(
        parsed.parameters.is_empty(),
        "an instance declares no parameter"
    );
    assert_eq!(
        parsed.instance.as_ref(),
        Some(made),
        "the parse of an instance says what makes it one"
    );
    let text = &got.source.content;
    let body = body_of(text);
    for left in [
        "<sce:fields",
        "<sce:shape",
        "<sce:when",
        "<sce:type-param",
        "<sce:import",
        "$",
    ] {
        assert!(
            !body.contains(left),
            "`{left}` is left in the body:\n{text}"
        );
    }
    holds_in_order(
        body,
        &[
            r#"<sce:var name="total" type="uint64" init="0"/>"#,
            // id: uint32
            r#"<sce:assign target="total" expr="total + 32 / 8"/>"#,
            // flag: bool
            r#"<sce:assign target="total" expr="total + 1"/>"#,
            // level: uint8
            r#"<sce:assign target="total" expr="total + 8 / 8"/>"#,
            // name: string[16]
            r#"<sce:var name="walk0_0_3_text_rest" type="uint64" init="len(value.name)"/>"#,
            r#"<sce:while cond="walk0_0_3_text_rest >= 128" max-iter="5">"#,
            r#"<sce:assign target="walk0_0_3_text_rest" expr="walk0_0_3_text_rest >> 7"/>"#,
            r#"<sce:assign target="total" expr="total + len(value.name)"/>"#,
            // items: list<record:Item>[4]
            r#"<sce:var name="walk0_0_4_count_rest" type="uint64" init="len(value.items)"/>"#,
            r#"<sce:foreach item="walk0_0_4_e" in="value.items">"#,
            r#"<sce:var name="walk0_0_4_size" type="uint64" init="walk0_i0(walk0_0_4_e)"/>"#,
            r#"<sce:assign target="total" expr="total + walk0_0_4_size"/>"#,
            r#"</sce:foreach>"#,
            r#"<sce:return expr="total"/>"#,
        ],
    );
    // Every node stands on the generic's row.
    let generic = fixture("record_size");
    assert_eq!(text.lines().count(), generic.lines().count(), "{text}");
    assert_eq!(
        line_holding(text, "<sce:return "),
        line_holding(&generic, "<sce:return ")
    );
    // The import the list's arm holds is the instance's, of its own generic
    // at the element's record, and one of the imports the instance adds.
    let own = parsed
        .imports
        .iter()
        .find(|import| import.alias == "walk0_i0")
        .expect("the instance imports what its arm imports");
    assert!(own.src.ends_with("record_size.scxml"), "{}", own.src);
    assert!(
        own.arguments.types[0]
            .ty
            .to_string()
            .starts_with("record:arg0_"),
        "{}",
        own.arguments.types[0].ty
    );
    assert!(
        made.added.contains(&"walk0_i0".to_string()),
        "{:?}",
        made.added
    );
}

/// Turns red if each copy of an arm writes an import of its own: a record of
/// two lists of one record imports the element's instance once, both copies
/// call it, and the locals of the two copies are apart.
#[test]
fn two_copies_that_import_one_document_at_the_same_arguments_share_the_import() {
    let pair = record(
        "walk_pair",
        r#"  <sce:import kind="event-schema" src="walk_item.scxml" as="Item"/>"#,
        &[
            ("first", "list&lt;record:Item&gt;[2]"),
            ("second", "list&lt;record:Item&gt;[2]"),
        ],
    );
    let dir = beside_the_fixtures(&[("walk_pair.scxml", pair)]);
    let got = accepted(dir.path(), &importer("walk_pair", "record_size", ""));
    let text = &got.source.content;
    assert_eq!(text.matches(r#"as="walk0_i0""#).count(), 1, "{text}");
    assert!(!text.contains("walk0_i1"), "{text}");
    holds_in_order(
        body_of(text),
        &[
            r#"<sce:foreach item="walk0_0_0_e" in="value.first">"#,
            r#"init="walk0_i0(walk0_0_0_e)""#,
            r#"<sce:foreach item="walk0_0_1_e" in="value.second">"#,
            r#"init="walk0_i0(walk0_0_1_e)""#,
        ],
    );
}

/// Turns red if a build gives a field under another field's local, in another
/// type than the field's, or builds the record out of the schema's order:
/// `record_read` at `walk_flat` gives each field as a local of its type and
/// builds `made` from them after the last.
#[test]
fn an_instance_builds_the_record_from_what_each_field_is_given() {
    let got = accepted(&fixtures(), &importer("walk_flat", "record_read", ""));
    let text = &got.source.content;
    let body = body_of(text);
    for left in ["<sce:build", "<sce:give", "<sce:shape", "<sce:when", "$"] {
        assert!(
            !body.contains(left),
            "`{left}` is left in the body:\n{text}"
        );
    }
    holds_in_order(
        body,
        &[
            // id: uint32
            r#"<sce:while cond="walk0_0_0_shift &lt; 32" max-iter="8">"#,
            r#"<sce:var name="walk0_0_0_given0" type="uint32" init="walk0_0_0_wide &amp; 4294967295"/>"#,
            // level: uint8
            r#"<sce:while cond="walk0_0_1_shift &lt; 8" max-iter="8">"#,
            r#"<sce:var name="walk0_0_1_given0" type="uint8" init="walk0_0_1_wide &amp; 255"/>"#,
            // flag: bool
            r#"<sce:var name="walk0_0_2_bit" type="uint8" init="data[at]"/>"#,
            r#"<sce:var name="walk0_0_2_given0" type="bool" init="walk0_0_2_bit === 1"/>"#,
            // stamp: uint64
            r#"<sce:var name="walk0_0_3_given0" type="uint64" init="walk0_0_3_wide &amp; 18446744073709551615"/>"#,
            // code: uint16
            r#"<sce:var name="walk0_0_4_given0" type="uint16" init="walk0_0_4_wide &amp; 65535"/>"#,
            concat!(
                r#"<sce:var name="made" type="record:arg0_0">"#,
                r#"<sce:set name="id" expr="walk0_0_0_given0"/>"#,
                r#"<sce:set name="level" expr="walk0_0_1_given0"/>"#,
                r#"<sce:set name="flag" expr="walk0_0_2_given0"/>"#,
                r#"<sce:set name="stamp" expr="walk0_0_3_given0"/>"#,
                r#"<sce:set name="code" expr="walk0_0_4_given0"/>"#,
                r#"</sce:var>"#
            ),
            r#"<sce:require cond="at === len(data)"/>"#,
            r#"<sce:return expr="made"/>"#,
        ],
    );
    assert_eq!(
        text.lines().count(),
        fixture("record_read").lines().count(),
        "{text}"
    );
}

/// Turns red if a field no arm takes is written by some arm, left out, or
/// refused as a fault of the generic: the instance is refused by
/// `type-param/field-shape-unmatched`, naming the generic, the record, the
/// field, its type and the patterns of the arms, at the shape, reached from
/// the import, and a generation that reaches it keeps the code.
#[test]
fn a_field_whose_type_no_arm_takes_refuses_the_instance_by_its_own_code() {
    let signed = record("walk_signed", "", &[("count", "uint8"), ("delta", "int32")]);
    let dir = beside_the_fixtures(&[("walk_signed.scxml", signed)]);
    for (generic, of, field, ty, arms) in [
        (
            "record_read",
            "walk_record",
            "name",
            "string[16]",
            "`$W`, `bool`",
        ),
        (
            "record_byte",
            "walk_record",
            "name",
            "string[16]",
            "`$W`, `bool`",
        ),
        (
            "record_size",
            "walk_signed",
            "delta",
            "int32",
            "`$W`, `bool`, `string`, `list<$E>`",
        ),
    ] {
        let err = refused_instance(dir.path(), &importer(of, generic, ""));
        assert!(
            matches!(code_of(&err), DiagnosticCode::TypeParamFieldShapeUnmatched),
            "{generic}: {}: {err}",
            code_of(&err).as_str()
        );
        match &err.error {
            ForgeError::Validation(refusal) => match refusal.as_ref() {
                ValidationError::FieldShapeUnmatched {
                    generic: named,
                    record: walked,
                    field: unmatched,
                    ty: written,
                    arms: taken,
                } => assert_eq!(
                    (
                        named.as_str(),
                        walked.as_str(),
                        unmatched.as_str(),
                        written.as_str(),
                        taken.as_str()
                    ),
                    (generic, of, field, ty, arms)
                ),
                other => panic!("{generic}: a field no arm takes, got {other:?}"),
            },
            other => panic!("{generic}: a field no arm takes, got {other:?}"),
        }
        let file = format!("{generic}.scxml");
        assert!(err.location.file.ends_with(&file), "{}", err.location.file);
        assert_eq!(
            err.location.line,
            Some(line_holding(&fixture(generic), "<sce:shape ")),
            "{generic}"
        );
        assert!(
            err.related()
                .iter()
                .any(|site| site.actual.as_deref() == Some(file.as_str())),
            "{generic}: {:?}",
            err.related()
        );
    }
    // A generation that reaches the instance refuses by the same code.
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, caller("walk_signed", "record_size")).expect("write the importer");
    let options = ForgeCompileOptions::default();
    let err = match sce_build::compile_forge_file(&path, Language::Rust, &[], &options) {
        Ok(_) => panic!("the importer generated"),
        Err(refused) => refused,
    };
    assert!(
        matches!(code_of(&err), DiagnosticCode::TypeParamFieldShapeUnmatched),
        "{}: {err}",
        code_of(&err).as_str()
    );
}

// ── The instances end ───────────────────────────────────────────────────────

/// A generic `name` over the product record `R` and the bound `N` whose arm
/// of a list of records imports the generic itself at the element's record,
/// giving `N` the bound `bound`.
fn deepening(name: &str, bound: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="{name}" version="1.0">
  <sce:type-param name="R" of="product"/>
  <sce:bound-param name="N"/>
  <sce:signature>
    <sce:param name="value" type="$R"/>
    <sce:return type="uint64" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="total" type="uint64" init="_x.limits.$N"/>
    <sce:fields of="value" item="f" field-type="F">
      <sce:shape of="$F">
        <sce:when type="$W">
          <sce:type-param name="W" of="unsigned"/>
          <sce:assign target="total" expr="total + 1"/>
        </sce:when>
        <sce:when type="bool">
          <sce:assign target="total" expr="total + 1"/>
        </sce:when>
        <sce:when type="string">
          <sce:assign target="total" expr="total + len(f)"/>
        </sce:when>
        <sce:when type="list&lt;$E&gt;">
          <sce:type-param name="E" of="product"/>
          <sce:import kind="algorithm" src="{name}.scxml" as="deeper">
            <sce:type-arg name="R" type="$E"/>
            <sce:bound-arg name="N" bound="{bound}"/>
          </sce:import>
          <sce:foreach item="e" in="f">
            <sce:var name="size" type="uint64" init="deeper(e)"/>
            <sce:assign target="total" expr="total + size"/>
          </sce:foreach>
        </sce:when>
      </sce:shape>
    </sce:fields>
    <sce:return expr="total"/>
  </sce:body>
</scxml>
"#
    )
}

/// The bound argument an importer of [`deepening`] gives `N`.
const AT_FOUR: &str = r#"<sce:bound-arg name="N" bound="4"/>"#;

/// Turns red if an arm's import of its own generic may pass what grows: an
/// import that gives a bound parameter an expression of the generic's
/// (`$N + 1`) makes an instance at every number, and is refused where an
/// instance is made, at the import, whichever arms the record takes; one
/// that passes the parameter alone is accepted, and its instance imports the
/// generic at the element's record and the same number.
#[test]
fn an_arms_import_of_its_own_generic_passes_names_alone() {
    let grows = deepening("walk_grow", "$N + 1");
    let dir = beside_the_fixtures(&[("walk_grow.scxml", grows.clone())]);
    // `walk_item` holds no list, so no copy of the arm is written.
    let err = refused_instance(dir.path(), &importer("walk_item", "walk_grow", AT_FOUR));
    match &err.error {
        ForgeError::Validation(refusal) => match refusal.as_ref() {
            ValidationError::AttributeRuleViolated {
                element,
                attr,
                value,
                rule,
            } => {
                assert_eq!(
                    (element.as_str(), attr.as_str(), value.as_str()),
                    ("<sce:import>", "as", "deeper")
                );
                assert!(rule.contains("the bound parameter `N` is given"), "{rule}");
                assert!(rule.contains("docs/adr/0209, D8"), "{rule}");
            }
            other => panic!("validation/attribute-rule-violated, got {other:?}"),
        },
        other => panic!("validation/attribute-rule-violated, got {other:?}"),
    }
    assert!(
        err.location.file.ends_with("walk_grow.scxml"),
        "{}",
        err.location.file
    );
    assert_eq!(
        err.location.line,
        Some(line_holding(&grows, r#"as="deeper""#))
    );

    let keeps = deepening("walk_keep", "$N");
    let dir = beside_the_fixtures(&[("walk_keep.scxml", keeps)]);
    let got = accepted(dir.path(), &importer("walk_record", "walk_keep", AT_FOUR));
    let text = &got.source.content;
    holds_in_order(
        text,
        &[
            r#"as="walk0_i0""#,
            r#"<sce:bound-arg name="N" bound="4"/>"#,
            r#"<sce:var name="total" type="uint64" init="4"/>"#,
            r#"init="walk0_i0(walk0_0_4_e)""#,
        ],
    );
}

/// A generic `name` over the product record `R` whose arm of a list of
/// records imports the generic `other` at the element's record.
fn leaning(name: &str, other: &str) -> String {
    walker(
        "",
        &walk(&format!(
            "{}\n{}\n{}",
            arm("$W", UNSIGNED_W, COUNT),
            arm("bool", "", COUNT),
            arm(
                "list&lt;$E&gt;",
                &format!(
                    r#"<sce:type-param name="E" of="product"/>
          <sce:import kind="algorithm" src="{other}.scxml" as="other">
            <sce:type-arg name="R" type="$E"/>
          </sce:import>"#
                ),
                r#"<sce:foreach item="e" in="f">
            <sce:var name="size" type="uint64" init="other(e)"/>
            <sce:assign target="total" expr="total + size"/>
          </sce:foreach>"#,
            ),
        )),
    )
    .replacen(r#"name="probe""#, &format!(r#"name="{name}""#), 1)
}

/// The cycle a `validation/cross-kind-circular-dependency` refusal names.
fn cycle_of(err: &Located<ForgeError>) -> Vec<String> {
    match &err.error {
        ForgeError::Validation(refusal) => match refusal.as_ref() {
            ValidationError::CrossKindCircularDependency { cycle } => cycle.clone(),
            other => panic!("validation/cross-kind-circular-dependency, got {other:?}"),
        },
        other => panic!("validation/cross-kind-circular-dependency, got {other:?}"),
    }
}

/// Turns red if an arm may import a generic that reaches its own again: two
/// generics whose arms import each other make instances of each other with
/// no rule that ends them, and the instance of one is refused as the cycle
/// of the two, at the arm's import.
#[test]
fn an_arms_import_of_another_generic_does_not_reach_its_own_again() {
    let left = leaning("walk_left", "walk_right");
    let dir = beside_the_fixtures(&[
        ("walk_left.scxml", left.clone()),
        ("walk_right.scxml", leaning("walk_right", "walk_left")),
    ]);
    let err = refused_instance(dir.path(), &importer("walk_item", "walk_left", ""));
    assert_eq!(cycle_of(&err), ["walk_left", "walk_right", "walk_left"]);
    assert!(
        err.location.file.ends_with("walk_left.scxml"),
        "{}",
        err.location.file
    );
    assert_eq!(
        err.location.line,
        Some(line_holding(&left, r#"as="other""#))
    );
}

/// Turns red if an instance may import itself: an arm that imports its own
/// generic at the generic's own parameter makes, where a field takes the
/// arm, an instance that imports the instance it is, refused where it is
/// made as the cycle of itself, at the arm's import; a record no field of
/// which takes the arm makes an instance that holds no such import.
#[test]
fn an_instance_that_imports_itself_is_refused_where_it_is_made() {
    let same = walker(
        "",
        &walk(&format!(
            "{}\n{}",
            arm(
                "$W",
                r#"<sce:type-param name="W" of="unsigned"/>
          <sce:import kind="algorithm" src="walk_same.scxml" as="again">
            <sce:type-arg name="R" type="$R"/>
          </sce:import>"#,
                r#"<sce:var name="more" type="uint64" init="again(value)"/>
          <sce:assign target="total" expr="total + more + _x.types.$W.bits"/>"#,
            ),
            arm("bool", "", COUNT),
        )),
    )
    .replacen(r#"name="probe""#, r#"name="walk_same""#, 1);
    let flags = record("walk_flags", "", &[("on", "bool"), ("off", "bool")]);
    let dir = beside_the_fixtures(&[
        ("walk_same.scxml", same.clone()),
        ("walk_flags.scxml", flags),
    ]);
    let err = refused_instance(dir.path(), &importer("walk_item", "walk_same", ""));
    let cycle = cycle_of(&err);
    assert_eq!(cycle.len(), 2, "{cycle:?}");
    assert_eq!(cycle[0], cycle[1]);
    assert!(cycle[0].starts_with("walk_same_"), "{cycle:?}");
    assert!(
        err.location.file.ends_with("walk_same.scxml"),
        "{}",
        err.location.file
    );
    assert_eq!(
        err.location.line,
        Some(line_holding(&same, r#"as="again""#))
    );

    let got = accepted(dir.path(), &importer("walk_flags", "walk_same", ""));
    assert!(
        !got.source.content.contains("walk0_i"),
        "{}",
        got.source.content
    );
}

/// Turns red if the walk of a document's imports takes an instance by its
/// file: the instance of `record_size` at `walk_record` imports the instance
/// at `walk_item`, another document of the same file, and the graph below
/// an importer of it is acyclic, each file read named once.
#[test]
fn an_instance_that_imports_another_instance_of_its_generic_is_no_cycle() {
    let parsed = parse(&importer("walk_record", "record_size", ""));
    let read = cross_kind_check::check(&parsed, &fixtures(), "probe.scxml")
        .unwrap_or_else(|refused| panic!("the graph is acyclic: {refused:?}"));
    let names: Vec<String> = read
        .iter()
        .filter_map(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        ["record_size.scxml", "walk_item.scxml", "walk_record.scxml"]
    );
}

// ── The bytes ───────────────────────────────────────────────────────────────

/// An algorithm `walk_probe` that imports the writer at `walk_record` and at
/// two bounds, the size at `walk_record` and the reader at `walk_flat`: the
/// set a build names to have the instances generated.
const PROBE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="walk_probe" version="1.0">
  <sce:import kind="event-schema" src="walk_record.scxml" as="Rec"/>
  <sce:import kind="event-schema" src="walk_flat.scxml" as="Flat"/>
  <sce:import kind="algorithm" src="record_write.scxml" as="writeAll">
    <sce:type-arg name="R" type="record:Rec"/>
    <sce:bound-arg name="N" bound="36"/>
  </sce:import>
  <sce:import kind="algorithm" src="record_write.scxml" as="writeSome">
    <sce:type-arg name="R" type="record:Rec"/>
    <sce:bound-arg name="N" bound="12"/>
  </sce:import>
  <sce:import kind="algorithm" src="record_size.scxml" as="sizeOf">
    <sce:type-arg name="R" type="record:Rec"/>
  </sce:import>
  <sce:import kind="algorithm" src="record_read.scxml" as="readFlat">
    <sce:type-arg name="R" type="record:Flat"/>
  </sce:import>
  <sce:signature>
    <sce:param name="x" type="uint8"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="x &gt; 0"/>
  </sce:body>
</scxml>
"#;

/// A unit the probe's set reaches, generated on Rust: the file name of its
/// document, the canonical arguments of its instance (none for a written
/// document), the module its unit is, and the unit.
struct RustUnit {
    document: String,
    arguments: Vec<(String, String)>,
    module: String,
    text: String,
}

/// Every unit `walk_probe` reaches from `dir` but itself, generated on Rust
/// as a set generates it: a written document as it is, an instance as its
/// generic under the arguments that make it.
fn rust_units(dir: &Path) -> Vec<RustUnit> {
    let probe = dir.join("walk_probe.scxml");
    std::fs::write(&probe, PROBE).expect("write the probe");
    let reached = import_closure::walk(
        &[probe.to_string_lossy().into_owned()],
        WalkOptions::default(),
    )
    .unwrap_or_else(|refusal| panic!("the set is walked: {:?}", refusal.error));
    let options = ForgeCompileOptions::default();
    reached
        .iter()
        .filter(|unit| unit.role != Role::Named)
        .map(|unit| {
            let _arguments = unit
                .instance
                .as_ref()
                .map(|instance| type_param::scope(&instance.arguments));
            let output = sce_build::compile_forge_file(
                Path::new(&unit.document),
                Language::Rust,
                &[],
                &options,
            )
            .unwrap_or_else(|e| {
                panic!(
                    "{} ({}) does not generate on Rust: {}",
                    unit.name, unit.document, e.error
                )
            });
            // The unit is the file named for it, as an importer names it; a
            // document that writes one file alone writes its unit.
            let mut units: Vec<(String, String)> = output
                .files
                .into_iter()
                .filter(|(file, _)| file.ends_with(".rs"))
                .collect();
            let named = units
                .iter()
                .position(|(file, _)| file.strip_suffix(".rs") == Some(unit.name.as_str()));
            assert!(
                named.is_some() || units.len() == 1,
                "{}: a Rust unit named for it, got {:?}",
                unit.name,
                units.iter().map(|(file, _)| file).collect::<Vec<_>>()
            );
            let (file, text) = units.swap_remove(named.unwrap_or(0));
            RustUnit {
                document: Path::new(&unit.document)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                arguments: unit
                    .instance
                    .as_ref()
                    .map(|instance| {
                        instance
                            .record
                            .arguments
                            .iter()
                            .map(|argument| (argument.name.clone(), argument.value.clone()))
                            .collect()
                    })
                    .unwrap_or_default(),
                module: file.trim_end_matches(".rs").to_string(),
                text,
            }
        })
        .collect()
}

/// The module of the instance of `generic` whose argument `name` ends with
/// `value`.
fn module_of<'u>(units: &'u [RustUnit], generic: &str, name: &str, value: &str) -> &'u str {
    let found: Vec<&RustUnit> = units
        .iter()
        .filter(|unit| {
            unit.document == format!("{generic}.scxml")
                && unit
                    .arguments
                    .iter()
                    .any(|(given, held)| given == name && held.ends_with(value))
        })
        .collect();
    assert_eq!(
        found.len(),
        1,
        "one instance of {generic} at {name} = ..{value}, among {:?}",
        units
            .iter()
            .map(|unit| (&unit.document, &unit.arguments))
            .collect::<Vec<_>>()
    );
    &found[0].module
}

/// An item of the model: what `walk_item.scxml` declares.
#[derive(Clone, Copy)]
struct Item {
    code: u16,
    enabled: bool,
}

/// A record of the model: what `walk_record.scxml` declares.
struct Walked {
    id: u32,
    flag: bool,
    level: u8,
    name: &'static str,
    items: Vec<Item>,
}

/// A count as the fixtures write one: seven bits to a byte, least significant
/// first, each byte but the last with its high bit set.
fn count(of: usize, out: &mut Vec<u8>) {
    let mut rest = of;
    while rest >= 128 {
        out.push((rest & 127) as u8 | 128);
        rest >>= 7;
    }
    out.push(rest as u8);
}

/// The bytes of a record as the model writes them: its fields in the order
/// `walk_record.scxml` declares them, each by its type's rule, written here
/// from the rules and not from the documents.
fn bytes_of(record: &Walked) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&record.id.to_le_bytes());
    out.push(u8::from(record.flag));
    out.push(record.level);
    count(record.name.len(), &mut out);
    out.extend_from_slice(record.name.as_bytes());
    count(record.items.len(), &mut out);
    for item in &record.items {
        out.extend_from_slice(&item.code.to_le_bytes());
        out.push(u8::from(item.enabled));
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The records the instances are run over: the least, one of each form, one
/// whose text is two bytes a character, and the most `walk_record.scxml`
/// holds.
fn records() -> Vec<Walked> {
    let item = |code: u16, enabled: bool| Item { code, enabled };
    vec![
        Walked {
            id: 0,
            flag: false,
            level: 0,
            name: "",
            items: Vec::new(),
        },
        Walked {
            id: 0x0102_0304,
            flag: true,
            level: 7,
            name: "ab",
            items: vec![item(0x1234, true), item(5, false)],
        },
        Walked {
            id: u32::MAX,
            flag: false,
            level: u8::MAX,
            name: "n\u{e9}e",
            items: vec![item(u16::MAX, false)],
        },
        Walked {
            id: 0x8000_0001,
            flag: true,
            level: 128,
            name: "sixteen bytes it",
            items: vec![
                item(1, true),
                item(0x0200, false),
                item(0xfffe, true),
                item(0, false),
            ],
        },
    ]
}

/// The model writes the bytes this file states by hand for one record, so a
/// fault the model and the documents shared would not pass for agreement.
#[test]
fn the_model_writes_the_bytes_of_a_record_stated_by_hand() {
    let all = records();
    assert_eq!(
        hex(&bytes_of(&all[1])),
        concat!(
            "04030201", // id, least significant byte first
            "01",       // flag
            "07",       // level
            "02", "6162", // the count of the name's bytes, then the bytes
            "02",   // the count of the items
            "3412", "01", // the first item: its code, whether it is enabled
            "0500", "00" // the second
        )
    );
    assert_eq!(bytes_of(&all[0]), [0, 0, 0, 0, 0, 0, 0, 0]);
    // The most the record holds: 4 + 1 + 1 + (1 + 16) + (1 + 4 * 3).
    assert_eq!(bytes_of(&all[3]).len(), 36);
    assert_eq!(all[2].name.len(), 4);
}

/// One call of the program: the Rust expression that answers its line, and
/// the line the model expects.
struct Call {
    expression: String,
    expected: String,
}

/// The Rust expression that builds `record` as `walk_record`'s unit holds
/// it.
fn rust_record(record: &Walked) -> String {
    let items: Vec<String> = record
        .items
        .iter()
        .map(|item| format!("item({}, {})", item.code, item.enabled))
        .collect();
    format!(
        "record({}, {}, {}, {:?}, &[{}])",
        record.id,
        record.flag,
        record.level,
        record.name,
        items.join(", ")
    )
}

/// Turns red if an instance writes a field out of the schema's order, by
/// another type's rule or with anything between two fields, counts another
/// number of bytes than it writes, or reads back another record: the Rust
/// units of `record_write`, `record_size` and `record_read`, each at its
/// record, are compiled into one program with the units they reach, and what
/// each call answers is the model's. The writer at a bound of 36 writes every
/// record; at 12 it fails its capacity where the record's bytes are more.
/// The reader gives back the fields of a byte string of exactly its record's
/// bytes and fails its precondition on one that is short, long, or whose byte
/// for a bool is neither 1 nor 0.
#[test]
fn the_rust_instances_write_count_and_read_the_bytes_the_model_does() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run the instances of a generic that walks a record's fields",
    ) else {
        return;
    };
    let dir = beside_the_fixtures(&[]);
    let units = rust_units(dir.path());
    let write_all = module_of(&units, "record_write", "N", "36");
    let write_some = module_of(&units, "record_write", "N", "12");
    let size = module_of(&units, "record_size", "R", "walk_record.scxml");
    let read = module_of(&units, "record_read", "R", "walk_flat.scxml");

    let mut calls: Vec<Call> = Vec::new();
    for record in records() {
        let bytes = bytes_of(&record);
        let built = rust_record(&record);
        for (module, bound) in [(write_all, 36), (write_some, 12)] {
            calls.push(Call {
                expression: format!(
                    "{{ let mut out = Bytes::<{bound}>::new(); \
                     match {module}::{module}(&{built}, &mut out) {{ \
                     Ok(()) => hex(out.as_slice()), \
                     Err(failure) => failure.contract_name().to_string() }} }}"
                ),
                expected: if bytes.len() <= bound {
                    hex(&bytes)
                } else {
                    "capacity-exceeded".to_string()
                },
            });
        }
        calls.push(Call {
            expression: format!(
                "match {size}::{size}(&{built}) {{ \
                 Ok(counted) => counted.to_string(), \
                 Err(failure) => failure.contract_name().to_string() }}"
            ),
            expected: bytes.len().to_string(),
        });
    }
    // `walk_flat.scxml`: id, level, flag, stamp, code.
    let flat = |id: u32, level: u8, flag: u8, stamp: u64, code: u16| -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&id.to_le_bytes());
        out.push(level);
        out.push(flag);
        out.extend_from_slice(&stamp.to_le_bytes());
        out.extend_from_slice(&code.to_le_bytes());
        out
    };
    let whole = flat(0x0102_0304, 9, 1, 0x1122_3344_5566_7788, 0xbeef);
    let mut long = whole.clone();
    long.push(0);
    let reads: Vec<(Vec<u8>, String)> = vec![
        (
            whole.clone(),
            format!(
                "{} 9 true {} {}",
                0x0102_0304u32, 0x1122_3344_5566_7788u64, 0xbeefu16
            ),
        ),
        (
            flat(u32::MAX, u8::MAX, 0, u64::MAX, u16::MAX),
            format!("{} 255 false {} {}", u32::MAX, u64::MAX, u16::MAX),
        ),
        (flat(0, 0, 0, 0, 0), "0 0 false 0 0".to_string()),
        (whole[..15].to_vec(), "precondition".to_string()),
        (Vec::new(), "precondition".to_string()),
        (long, "precondition".to_string()),
        (flat(1, 1, 2, 1, 1), "precondition".to_string()),
    ];
    for (data, expected) in reads {
        calls.push(Call {
            expression: format!(
                "match {read}::{read}(&{data:?}) {{ \
                 Ok(made) => format!(\"{{}} {{}} {{}} {{}} {{}}\", \
                 made.id, made.level, made.flag, made.stamp, made.code), \
                 Err(failure) => failure.contract_name().to_string() }}"
            ),
            expected,
        });
    }

    let crate_dir = tempdir().expect("a scratch directory");
    let mut modules = String::new();
    for unit in &units {
        std::fs::write(
            crate_dir.path().join(format!("{}.rs", unit.module)),
            &unit.text,
        )
        .expect("write the unit");
        writeln!(modules, "mod {};", unit.module).expect("write a module");
    }
    let mut lines = String::new();
    for (number, call) in calls.iter().enumerate() {
        writeln!(
            lines,
            "    println!(\"{number}:{{}}\", {});",
            call.expression
        )
        .expect("write a call");
    }
    let main = crate_dir.path().join("main.rs");
    std::fs::write(
        &main,
        format!(
            "{modules}\n\
             type Bytes<const M: usize> = ::sce_forge_runtime::portable::SceBytes<M, ::sce_forge_runtime::portable::Inline>;\n\
             fn hex(bytes: &[u8]) -> String {{\n\
             \x20   bytes.iter().map(|byte| format!(\"{{byte:02x}}\")).collect()\n\
             }}\n\
             fn item(code: u16, enabled: bool) -> walk_item::WalkItemPayload {{\n\
             \x20   walk_item::WalkItemPayload {{ code, enabled }}\n\
             }}\n\
             fn record(\n\
             \x20   id: u32,\n\
             \x20   flag: bool,\n\
             \x20   level: u8,\n\
             \x20   name: &str,\n\
             \x20   items: &[walk_item::WalkItemPayload],\n\
             ) -> walk_record::WalkRecordPayload<::sce_forge_runtime::portable::Inline> {{\n\
             \x20   walk_record::WalkRecordPayload {{\n\
             \x20       id,\n\
             \x20       flag,\n\
             \x20       level,\n\
             \x20       name: name.parse().expect(\"a name of at most sixteen bytes\"),\n\
             \x20       items: ::sce_forge_runtime::portable::BoundedList::from_slice(items)\n\
             \x20           .expect(\"at most four items\"),\n\
             \x20   }}\n\
             }}\n\
             fn main() {{\n{lines}}}\n"
        ),
    )
    .expect("write the program");
    let runtime = tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());
    let program = crate_dir.path().join("probe");
    let built = Command::new(&rustc)
        .args(["--edition=2021", "--crate-type=bin", "-o"])
        .arg(&program)
        .arg(&main)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the program of the generated units does not build:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("the program runs");
    assert!(
        ran.status.success(),
        "the program fails:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let printed = String::from_utf8_lossy(&ran.stdout);
    let printed: Vec<&str> = printed.lines().collect();
    assert_eq!(
        printed.len(),
        calls.len(),
        "one line per call:\n{}",
        printed.join("\n")
    );
    let wrong: Vec<String> = calls
        .iter()
        .enumerate()
        .zip(&printed)
        .filter(|((number, call), printed)| format!("{number}:{}", call.expected) != **printed)
        .map(|((number, call), printed)| {
            format!(
                "{}\n  printed  {printed}\n  expected {number}:{}",
                call.expression, call.expected
            )
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of {} calls differ from the model:\n{}",
        wrong.len(),
        calls.len(),
        wrong.join("\n")
    );
}
