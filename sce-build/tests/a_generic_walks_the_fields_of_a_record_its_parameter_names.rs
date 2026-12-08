// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A generic over a `product` record walks the record's fields in the order
//! its schema declares them and builds a record by them (docs/adr/0209): the
//! declaration, step 3 of that record's order of work.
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
//! * An instance of such a generic is refused by name until an instance writes
//!   the statements its record makes (D6, step 4).
//!
//! The documents are those of `sce-build/tests/fixtures/field_walk/`, a writer
//! and a reader of a record's bytes with the two units the writer calls, and
//! the generics a test writes itself over `common::generic_documents`.

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::generic_documents::{algorithm, parse, LABEL};
use sce_build::forge::check_once::check_imports;
use sce_build::forge::data_independence::{conditions, Condition};
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located, ValidationError};
use sce_build::forge::model::ParsedForge;
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::unpseudo;
use sce_build::generator::Language;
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
        r#"    <sce:param name="data" type="bytes"/>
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

/// An algorithm `item_size` that imports `record_size` at the record of
/// `walk_item.scxml` and calls it.
const ITEM_SIZE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="item_size" version="1.0">
  <sce:import kind="event-schema" src="walk_item.scxml" as="Item"/>
  <sce:import kind="algorithm" src="record_size.scxml" as="sizeOfItem">
    <sce:type-arg name="R" type="record:Item"/>
  </sce:import>
  <sce:signature>
    <sce:param name="item" type="record:Item"/>
    <sce:return type="uint64" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="sizeOfItem(item)"/>
  </sce:body>
</scxml>
"#;

/// Turns red if an instance of a generic that holds a static statement is
/// written with the statement left in it, or refused by another name: until an
/// instance writes the statements its record makes, the import that names one
/// is `generate/unsupported-feature` at the generic's first static statement,
/// citing the step that lands it, reached from the import.
#[test]
fn an_instance_of_a_generic_that_holds_a_static_statement_is_refused_by_name() {
    let dir = tempdir().expect("tempdir");
    for name in ["walk_item.scxml", "record_size.scxml"] {
        std::fs::copy(fixtures().join(name), dir.path().join(name)).expect("copy the fixture");
    }
    let path = dir.path().join("item_size.scxml");
    std::fs::write(&path, ITEM_SIZE).expect("write the importer");
    let options = ForgeCompileOptions::default();
    let err = match sce_build::compile_forge_file(&path, Language::Rust, &[], &options) {
        Ok(_) => panic!("the importer generated"),
        Err(refused) => refused,
    };
    assert!(
        matches!(code_of(&err), DiagnosticCode::GenerateUnsupportedFeature),
        "{}: {err}",
        code_of(&err).as_str()
    );
    let said = err.error.to_string();
    assert!(
        said.contains("docs/adr/0209, Order of work, step 4"),
        "{said}"
    );
    assert!(said.contains("`record_size`"), "{said}");
    assert!(
        err.location.file.ends_with("record_size.scxml"),
        "{}",
        err.location.file
    );
    assert_eq!(
        err.location.line,
        Some(line_holding(&fixture("record_size"), "<sce:fields "))
    );
    assert!(
        err.related()
            .iter()
            .any(|site| site.actual.as_deref() == Some("record_size.scxml")),
        "{:?}",
        err.related()
    );
}
