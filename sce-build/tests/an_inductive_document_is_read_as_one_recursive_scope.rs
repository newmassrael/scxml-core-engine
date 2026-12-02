// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `inductive` kind (docs/adr/0164, D1 to D3): a recursive group of types
//! read as one recursive scope, the node bound and the depth bound a use of a
//! member states, every refusal of what one document decides and of the
//! bracket, by its code, and the model's refusal of a variable that holds a
//! tree (D11) and every backend's refusal of the document by name (D13).
//!
//! What a document states alone is judged on inline documents; what reads an
//! imported inductive document is judged on the documents under
//! `sce-build/tests/fixtures/inductive/`.

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::{self, EmitOutcome, KindClass};
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, GenerateError, Located, ValidationError};
use sce_build::forge::inductive;
use sce_build::forge::model::{ForgeDocument, ForgeKind, MemberBody, ParsedForge, RuntimeDep};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::value_type::{
    Bound, MemberSort, NotAKeyWhy, TypeOf, TypeRefusal, WrittenType,
};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/inductive")
}

fn fixture(name: &str) -> PathBuf {
    fixture_dir().join(name)
}

/// The fixture `name`, parsed as a forge document under its own stem.
fn parse_fixture(name: &str) -> Result<ParsedForge, Located<ForgeError>> {
    let text = std::fs::read_to_string(fixture(name)).expect("the fixture reads");
    let stem = name.trim_end_matches(".scxml");
    let label = DocumentLabel {
        identifier: stem,
        diagnostic_label: name,
    };
    parse_forge_with_imports(&text, label).map(|parsed| parsed.expect("a forge document"))
}

/// What the build asks of the fixture `name` and the inductive documents it
/// imports ([`inductive::check`]).
fn checked(name: &str) -> Result<(), Located<ForgeError>> {
    let parsed = parse_fixture(name).unwrap_or_else(|e| panic!("{name} parses: {e:?}"));
    inductive::check(&parsed, &fixture_dir(), name)
}

/// The 1-based row of the fixture `name` that writes `<data id="{id}"`, where a
/// refusal of the field's type is placed (SCE_ERROR_CONTRACT.md §2.2).
fn row_of_data(name: &str, id: &str) -> Option<u32> {
    let text = std::fs::read_to_string(fixture(name)).expect("the fixture reads");
    let written = format!("<data id=\"{id}\"");
    text.lines()
        .position(|line| line.contains(&written))
        .map(|at| u32::try_from(at + 1).expect("a row fits a u32"))
}

fn code_of(error: &ForgeError) -> DiagnosticCode {
    error.to_diagnostics()[0].code
}

fn validation(error: ForgeError) -> ValidationError {
    match error {
        ForgeError::Validation(v) => *v,
        other => panic!("expected a validation error, got {other:?}"),
    }
}

/// An inductive document of `body`.
fn inductive_document(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="inductive" name="probe">
{body}
</scxml>"#
    )
}

/// An event schema of one field of the type `ty`, which imports the member
/// `Pair` of the pair tree beside the fixtures and the record `Number`.
fn field_document(ty: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe" sce:event-name="inductive.probe">
  <sce:import kind="inductive" src="pair_tree.scxml" member="Pair" as="Pair"/>
  <sce:import kind="event-schema" src="number.scxml" as="Number"/>
  <datamodel>
    <data id="value" sce:type="{ty}" sce:direction="in"/>
  </datamodel>
</scxml>"#
    )
}

/// The refusal of `text` where it is read.
fn refused(text: &str) -> ForgeError {
    parse_forge_with_imports(text, LABEL)
        .expect_err("the document is refused")
        .error
}

/// What every backend needs to compile a document that imports: Go writes its
/// imports under a module path.
fn options() -> ForgeCompileOptions {
    ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    }
}

// ── The kind ───────────────────────────────────────────────────────────────

#[test]
fn the_kind_inductive_is_known() {
    assert_eq!(
        ForgeKind::from_attr("inductive"),
        Some(ForgeKind::Inductive)
    );
    assert_eq!(ForgeKind::Inductive.as_attr(), "inductive");
    assert_eq!(ForgeKind::Inductive.to_string(), "inductive");
    assert!(ForgeKind::ALL_ATTR_NAMES.contains(&"inductive"));
    assert!(ForgeKind::Inductive.is_supported());
    assert!(!ForgeKind::Inductive.needs_instance());
    assert!(!ForgeKind::Inductive.is_inline_eligible());
    assert_eq!(ForgeKind::Inductive.max_runtime_dep(), RuntimeDep::None);
    assert_eq!(
        codegen_matrix::kind_class(ForgeKind::Inductive),
        KindClass::Generic
    );
}

#[test]
fn an_inductive_document_reads_as_its_members_in_document_order() {
    let parsed = parse_fixture("tree_value.scxml").unwrap_or_else(|e| panic!("{e:?}"));
    let ForgeDocument::Inductive(model) = &parsed.document else {
        panic!("an inductive document, got {:?}", parsed.document.kind());
    };
    assert_eq!(model.name, "tree_value");
    let members: Vec<(&str, MemberSort)> = model
        .members
        .iter()
        .map(|member| (member.name.as_str(), member.sort()))
        .collect();
    assert_eq!(
        members,
        [
            ("Value", MemberSort::Union),
            ("Array", MemberSort::Record),
            ("Object", MemberSort::Record),
            ("Member", MemberSort::Record),
        ]
    );
    // A union member is read as a union document is: its tag, its enum and a
    // case's record, a record member of the document or an imported record.
    let MemberBody::Union(value) = &model.members[0].body else {
        panic!("Value is a union member");
    };
    assert_eq!(value.tag, "kind");
    assert_eq!(value.tag_enum, "ValueKind");
    let cases: Vec<(&str, Option<&str>)> = value
        .cases
        .iter()
        .map(|case| (case.variant.as_str(), case.record.as_deref()))
        .collect();
    assert_eq!(
        cases,
        [
            ("none", None),
            ("number", Some("Number")),
            ("array", Some("Array")),
            ("object", Some("Object")),
        ]
    );
    // A record member's field names a member of its document with no bracket.
    let MemberBody::Record { fields } = &model.members[1].body else {
        panic!("Array is a record member");
    };
    assert_eq!(
        fields[0].sce_type.to_string(),
        "list<union:Value>[fanout=8]"
    );
    // The AST names each member's sort beside its body.
    let json = serde_json::to_value(&parsed.document).expect("a document serialises");
    assert_eq!(json["kind"], "inductive");
    assert_eq!(json["members"][0]["body"]["sort"], "union");
    assert_eq!(json["members"][1]["body"]["sort"], "record");
    // The union members' cases are one to one with their tags' enums.
    inductive::check(&parsed, &fixture_dir(), "tree_value.scxml")
        .unwrap_or_else(|e| panic!("the document is accepted: {e:?}"));
}

#[test]
fn every_member_has_its_least_value_its_least_depth_and_a_cycle() {
    let parsed = parse_fixture("tree_value.scxml").unwrap_or_else(|e| panic!("{e:?}"));
    let ForgeDocument::Inductive(model) = &parsed.document else {
        panic!("an inductive document");
    };
    let facts = inductive::facts(model);
    let least: Vec<(Option<u64>, Option<u64>)> = facts
        .iter()
        .map(|fact| (fact.least_nodes, fact.least_depth))
        .collect();
    // Value is a node of its own, an empty case or a case of an imported
    // record; a Member holds a Value below it.
    assert_eq!(
        least,
        [
            (Some(1), Some(1)),
            (Some(1), Some(1)),
            (Some(1), Some(1)),
            (Some(2), Some(2)),
        ]
    );
    assert_eq!(
        facts[3].cycle.as_deref(),
        Some(
            [
                "Member".to_string(),
                "Value".to_string(),
                "Object".to_string(),
                "Member".to_string()
            ]
            .as_slice()
        )
    );

    // The smallest pair of a binary tree is the pair of two leaves: three
    // nodes on two levels.
    let parsed = parse_fixture("pair_tree.scxml").unwrap_or_else(|e| panic!("{e:?}"));
    let ForgeDocument::Inductive(model) = &parsed.document else {
        panic!("an inductive document");
    };
    let facts = inductive::facts(model);
    assert_eq!(facts[0].least_nodes, Some(1));
    assert_eq!(facts[1].least_nodes, Some(3));
    assert_eq!(facts[1].least_depth, Some(2));
}

// ── The bracket of a use (D3) ────────────────────────────────────────────────

#[test]
fn a_use_of_a_member_states_its_node_bound_and_may_state_its_depth_bound() {
    // Red without the reader of the bracket: `record:Node[8]` was refused as a
    // bracket on a record.
    assert_eq!(
        WrittenType::read("record:Node[8]"),
        Ok(TypeOf::Inductive {
            sort: MemberSort::Record,
            alias: "Node".to_string(),
            nodes: Box::new(Bound::of(8)),
            depth: None,
        })
    );
    let named = "union:Config[config_nodes=512, depth config_depth=16]";
    let read = WrittenType::read(named).expect("a named node bound and depth bound read");
    assert_eq!(
        read,
        TypeOf::Inductive {
            sort: MemberSort::Union,
            alias: "Config".to_string(),
            nodes: Box::new(Bound::named("config_nodes", 512)),
            depth: Some(Box::new(Bound::named("config_depth", 16))),
        }
    );
    assert_eq!(read.to_string(), named);
    // A use is a type every constructor takes.
    let listed = WrittenType::read("list<record:Node[8]>[4]").expect("a list of trees reads");
    assert_eq!(listed.member_uses().len(), 1);
    assert_eq!(listed.member_uses()[0].alias, "Node");
}

#[test]
fn a_bracket_that_leaves_no_tree_is_refused_by_the_reader() {
    assert!(matches!(
        WrittenType::read("record:Node[8, depth 9]"),
        Err(TypeRefusal::DepthPastNodes {
            depth: 9,
            nodes: 8,
            ..
        })
    ));
    assert!(matches!(
        WrittenType::read("record:Node[0]"),
        Err(TypeRefusal::BadBound { .. })
    ));
    assert!(matches!(
        WrittenType::read("record:Node[8, deep 2]"),
        Err(TypeRefusal::Malformed { .. })
    ));
    // An enum has no node bound.
    assert!(matches!(
        WrittenType::read("enum:Level[8]"),
        Err(TypeRefusal::BoundOnUnboundable { .. })
    ));
    // D9: a member type is no key.
    assert!(matches!(
        WrittenType::read("map<record:Node[8], uint8>[4]"),
        Err(TypeRefusal::NotAKey {
            why: NotAKeyWhy::Inductive,
            ..
        })
    ));
}

#[test]
fn a_depth_bound_past_a_node_bound_a_build_moved_is_refused() {
    let moved = WrittenType::read("record:Node[nodes=8, depth depth=4]")
        .expect("it reads")
        .resolve_limits(&mut |name, written| if name == "nodes" { 2 } else { written });
    assert!(matches!(
        moved.bounded(),
        Err(TypeRefusal::DepthPastNodes {
            depth: 4,
            nodes: 2,
            ..
        })
    ));
}

#[test]
fn a_use_with_no_bracket_is_refused() {
    let error = refused(&field_document("record:Pair"));
    assert!(
        matches!(
            code_of(&error),
            DiagnosticCode::ValidationAttributeRuleViolated
        ),
        "{:?}",
        code_of(&error)
    );
    assert!(
        matches!(&validation(error), ValidationError::AttributeRuleViolated { rule, .. }
            if rule.contains("states its node bound")),
    );
}

#[test]
fn a_bracket_on_a_record_that_is_no_member_is_refused() {
    let error = refused(&field_document("record:Number[8]"));
    assert!(
        matches!(
            code_of(&error),
            DiagnosticCode::ValidationAttributeRuleViolated
        ),
        "{:?}",
        code_of(&error)
    );
    assert!(
        matches!(&validation(error), ValidationError::AttributeRuleViolated { rule, .. }
            if rule.contains("takes no bound")),
    );
    // An alias no import gives offers the members the document imports.
    let error = refused(&field_document("record:Nope[8]"));
    assert!(
        matches!(code_of(&error), DiagnosticCode::ValidationInvalidAttribute),
        "{:?}",
        code_of(&error)
    );
    assert!(
        matches!(&validation(error), ValidationError::InvalidAttribute { allowed, .. }
            if allowed == &["record:Pair[N]".to_string()]),
    );
}

#[test]
fn a_depth_bound_past_the_node_bound_is_refused() {
    let error = refused(&field_document("record:Pair[4, depth 5]"));
    assert!(
        matches!(
            code_of(&error),
            DiagnosticCode::ValidationAttributeRuleViolated
        ),
        "{:?}",
        code_of(&error)
    );
    assert!(
        matches!(&validation(error), ValidationError::AttributeRuleViolated { rule, .. }
            if rule.contains("past its node bound")),
    );
}

#[test]
fn a_bracket_on_a_member_inside_its_document_is_refused() {
    let error = refused(&inductive_document(
        r#"  <sce:record name="Node">
    <datamodel>
      <data id="next" sce:type="optional&lt;record:Node[8]&gt;" sce:direction="in"/>
    </datamodel>
  </sce:record>"#,
    ));
    assert!(
        matches!(
            code_of(&error),
            DiagnosticCode::ValidationAttributeRuleViolated
        ),
        "{:?}",
        code_of(&error)
    );
    assert!(
        matches!(&validation(error), ValidationError::AttributeRuleViolated { rule, .. }
            if rule.contains("inside its document")),
    );
}

#[test]
fn a_node_bound_below_the_least_value_is_refused() {
    let error = checked("pair_field.scxml").expect_err("two nodes hold no pair");
    assert!(
        matches!(
            code_of(&error.error),
            DiagnosticCode::InductiveBoundBelowLeastValue
        ),
        "{:?}",
        code_of(&error.error)
    );
    // Placed on the field whose type writes the bound, so the bound it names
    // is found on that row and not searched for in the whole document.
    assert_eq!(error.location.line, row_of_data("pair_field.scxml", "pair"));
    match validation(error.error) {
        ValidationError::InductiveBoundBelowLeastValue {
            member,
            unit,
            bound,
            least,
            ..
        } => {
            assert_eq!(member, "pair_tree/Pair");
            assert_eq!(unit, "nodes");
            assert_eq!(bound, 2);
            assert_eq!(least, 3);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_depth_bound_below_the_least_depth_is_refused() {
    let error = checked("pair_shallow.scxml").expect_err("one level holds no pair");
    assert!(
        matches!(
            code_of(&error.error),
            DiagnosticCode::InductiveBoundBelowLeastValue
        ),
        "{:?}",
        code_of(&error.error)
    );
    match validation(error.error) {
        ValidationError::InductiveBoundBelowLeastValue {
            unit, bound, least, ..
        } => {
            assert_eq!(unit, "levels");
            assert_eq!(bound, 1);
            assert_eq!(least, 2);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_node_bound_a_build_moved_below_the_least_value_is_refused() {
    let parsed = parse_fixture("pair_field.scxml").unwrap_or_else(|e| panic!("{e:?}"));
    let scope = sce_build::forge::import_source::type_scope(&parsed.imports, &fixture_dir());
    let moved = WrittenType::read("record:Pair[pair_nodes=8]")
        .expect("it reads")
        .resolve_limits(&mut |_, _| 2)
        .bounded()
        .expect("a node bound of two is a bound");
    let error = inductive::check_uses("probe", &moved, &scope, "probe.scxml", None)
        .expect_err("the moved bound holds no pair");
    assert!(
        matches!(
            code_of(&error.error),
            DiagnosticCode::InductiveBoundBelowLeastValue
        ),
        "{:?}",
        code_of(&error.error)
    );
    // At the build's own bound it is a value.
    let written = WrittenType::read("record:Pair[pair_nodes=8]")
        .expect("it reads")
        .bounded()
        .expect("a bound");
    assert!(inductive::check_uses("probe", &written, &scope, "probe.scxml", None).is_ok());
}

#[test]
fn a_use_within_the_least_value_and_depth_is_accepted() {
    checked("pair_fits.scxml").unwrap_or_else(|e| panic!("a leaf is a tree: {e:?}"));
}

#[test]
fn a_use_of_a_union_member_as_a_record_is_refused() {
    let error = checked("pair_wrong_sort.scxml").expect_err("Tree is a union member");
    assert!(
        matches!(
            code_of(&error.error),
            DiagnosticCode::ValidationAttributeRuleViolated
        ),
        "{:?}",
        code_of(&error.error)
    );
}

#[test]
fn an_import_of_a_member_its_document_does_not_declare_is_refused() {
    let error = checked("pair_no_member.scxml").expect_err("the tree declares no Triple");
    assert!(
        matches!(
            code_of(&error.error),
            DiagnosticCode::ValidationInvalidAttribute
        ),
        "{:?}",
        code_of(&error.error)
    );
    match validation(error.error) {
        ValidationError::InvalidAttribute {
            attr,
            value,
            allowed,
            ..
        } => {
            assert_eq!(attr, "member");
            assert_eq!(value, "Triple");
            assert_eq!(allowed, ["Tree".to_string(), "Pair".to_string()]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_import_of_an_inductive_document_names_its_member_and_no_other_does() {
    let without = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe" sce:event-name="inductive.probe">
  <sce:import kind="inductive" src="pair_tree.scxml" as="Pair"/>
  <datamodel>
    <data id="value" sce:type="uint8" sce:direction="in"/>
  </datamodel>
</scxml>"#;
    assert!(
        matches!(
            code_of(&refused(without)),
            DiagnosticCode::ValidationMissingAttribute
        ),
        "{:?}",
        code_of(&refused(without))
    );
    let stray = without.replace(
        r#"kind="inductive" src="pair_tree.scxml" as="Pair""#,
        r#"kind="event-schema" src="number.scxml" member="Number" as="Number""#,
    );
    assert!(
        matches!(
            code_of(&refused(&stray)),
            DiagnosticCode::ValidationAttributeRuleViolated
        ),
        "{:?}",
        code_of(&refused(&stray))
    );
}

#[test]
fn a_member_that_holds_a_map_stands_in_no_wire_position() {
    // The trie itself holds its children in a map: its document is accepted.
    checked("key_trie.scxml").unwrap_or_else(|e| panic!("a trie is a tree: {e:?}"));
    let error = checked("trie_field.scxml").expect_err("an event's field is on the wire");
    assert!(
        matches!(
            code_of(&error.error),
            DiagnosticCode::ValidationMapInWirePosition
        ),
        "{:?}",
        code_of(&error.error)
    );
    assert_eq!(
        error.location.line,
        row_of_data("trie_field.scxml", "routes")
    );
}

// ── What the document alone decides (D2) ──────────────────────────────────────

#[test]
fn a_member_on_no_cycle_of_its_document_is_refused() {
    let error = refused(&inductive_document(
        r#"  <sce:record name="Node">
    <datamodel>
      <data id="next" sce:type="optional&lt;record:Node&gt;" sce:direction="in"/>
    </datamodel>
  </sce:record>
  <sce:record name="Leaf">
    <datamodel>
      <data id="value" sce:type="uint8" sce:direction="in"/>
    </datamodel>
  </sce:record>"#,
    ));
    assert!(
        matches!(code_of(&error), DiagnosticCode::InductiveMemberNotRecursive),
        "{:?}",
        code_of(&error)
    );
    assert!(
        matches!(&validation(error), ValidationError::InductiveMemberNotRecursive { member, .. }
            if member == "Leaf"),
    );
}

#[test]
fn a_member_with_no_finite_value_is_refused_naming_its_field() {
    let error = refused(&inductive_document(
        r#"  <sce:record name="Node">
    <datamodel>
      <data id="label" sce:type="uint8" sce:direction="in"/>
      <data id="next" sce:type="record:Node" sce:direction="in"/>
    </datamodel>
  </sce:record>"#,
    ));
    assert!(
        matches!(code_of(&error), DiagnosticCode::InductiveUninhabited),
        "{:?}",
        code_of(&error)
    );
    match validation(error) {
        ValidationError::InductiveUninhabited { member, field, .. } => {
            assert_eq!(member, "Node");
            assert_eq!(field, "the field 'next'");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_member_name_taken_twice_or_by_an_import_is_refused() {
    let node = r#"  <sce:record name="Node">
    <datamodel>
      <data id="next" sce:type="optional&lt;record:Node&gt;" sce:direction="in"/>
    </datamodel>
  </sce:record>"#;
    let error = refused(&inductive_document(&format!(
        "{node}
{node}"
    )));
    assert!(
        matches!(code_of(&error), DiagnosticCode::InductiveMemberNameTaken),
        "{:?}",
        code_of(&error)
    );
    assert!(
        matches!(&validation(error), ValidationError::InductiveMemberNameTaken { taken_by, .. }
            if taken_by == "another member of the document"),
    );
    let error = refused(&inductive_document(&format!(
        "  <sce:import kind=\"event-schema\" src=\"number.scxml\" as=\"Node\"/>\n{node}"
    )));
    assert!(
        matches!(code_of(&error), DiagnosticCode::InductiveMemberNameTaken),
        "{:?}",
        code_of(&error)
    );
    assert!(
        matches!(&validation(error), ValidationError::InductiveMemberNameTaken { taken_by, .. }
            if taken_by == "the alias of an import"),
    );
}

#[test]
fn a_case_whose_record_is_no_member_and_no_import_is_refused() {
    let error = refused(&inductive_document(
        r#"  <sce:import kind="enum" src="tree_kind.scxml" as="TreeKind"/>
  <sce:union name="Tree">
    <datamodel>
      <data id="kind" sce:type="enum:TreeKind">
        <sce:case variant="leaf"/>
        <sce:case variant="pair" record="Couple"/>
      </data>
    </datamodel>
  </sce:union>
  <sce:record name="Pair">
    <datamodel>
      <data id="left" sce:type="union:Tree" sce:direction="in"/>
    </datamodel>
  </sce:record>"#,
    ));
    assert!(
        matches!(code_of(&error), DiagnosticCode::ValidationInvalidAttribute),
        "{:?}",
        code_of(&error)
    );
    assert!(
        matches!(&validation(error), ValidationError::InvalidAttribute { attr, allowed, .. }
            if attr == "record" && allowed == &["Pair".to_string()]),
    );
}

#[test]
fn a_later_revision_adds_no_field_that_holds_a_member_of_its_document() {
    let error = refused(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="inductive" name="probe" sce:revision="2">
  <sce:record name="Node">
    <datamodel>
      <data id="next" sce:type="optional&lt;record:Node&gt;" sce:direction="in"/>
      <data id="wild" sce:type="optional&lt;record:Node&gt;" sce:direction="in" sce:since="2"/>
    </datamodel>
  </sce:record>
</scxml>"#,
    );
    assert!(
        matches!(
            code_of(&error),
            DiagnosticCode::ValidationAttributeRuleViolated
        ),
        "{:?}",
        code_of(&error)
    );
    assert!(
        matches!(&validation(error), ValidationError::AttributeRuleViolated { attr, .. }
            if attr == "sce:since"),
    );
}

// ── The recursion an algorithm is written with (D7, D8) ──────────────────────

/// `error` is a refusal by name, `generate/unsupported-feature`, whose detail
/// holds `names`.
fn refused_by_name(error: ForgeError, names: &str) {
    assert!(
        matches!(code_of(&error), DiagnosticCode::GenerateUnsupportedFeature),
        "{:?}",
        code_of(&error)
    );
    match error {
        ForgeError::Generate(boxed) => match *boxed {
            GenerateError::UnsupportedFeature { detail, .. } => {
                assert!(detail.contains(names), "{detail}");
            }
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_local_function_and_an_assign_outcome_are_refused_by_name() {
    let error = parse_fixture("algorithm_with_a_local_function.scxml")
        .expect_err("no lowering holds a recursion yet");
    refused_by_name(error.error, "<sce:function name=\"hasNone\">");
    let error = parse_fixture("algorithm_with_an_assign_outcome.scxml")
        .expect_err("no lowering holds an inout tree yet");
    refused_by_name(error.error, "outcome=\"written\"");
}

// ── The model (D11) and the lanes (D13) ──────────────────────────────────────

#[test]
fn the_model_names_every_variable_that_holds_a_tree() {
    let path = fixture("tree_holder.scxml");
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(&path.to_string_lossy())
        .unwrap_or_else(|e| panic!("the statechart parses: {e:?}"));
    let refusals = match sce_build::formal::document_model::write(
        &model,
        "tree_holder.scxml",
        sce_build::formal::document_model::Options::default(),
    ) {
        Err(sce_build::formal::FormalError::NoTranslation { refusals, .. }) => refusals,
        other => panic!("the document has no model: {other:?}"),
    };
    // Red without `Construct::Inductive`: no refusal names the variable.
    assert!(
        refusals
            .iter()
            .any(|refusal| refusal.starts_with("the <data> `tree`")
                && refusal.contains("member of an inductive document")),
        "{refusals:?}"
    );
}

#[test]
fn every_lane_refuses_a_variable_that_holds_a_tree_by_name() {
    use sce_build::forge::static_lowering::{self as lowering, StaticLowering};
    // The words of a lane's refusal by name, `None` where it lowered the
    // document; any other failure is a defect of the lowering.
    fn refusal(lowered: Result<StaticLowering, GenerateError>) -> Option<String> {
        match lowered {
            Ok(_) => None,
            Err(GenerateError::UnsupportedFeature { detail, .. }) => Some(detail),
            Err(other) => panic!("the lowering failed, not by name: {other:?}"),
        }
    }
    type Lower = fn(&mut sce_build::model::SCXMLModel) -> Option<String>;
    let lanes: [(&str, Lower); 7] = [
        ("Rust", |m| refusal(lowering::lower_rust(m, "M"))),
        ("C++", |m| refusal(lowering::lower_cpp(m, "M"))),
        ("Go", |m| refusal(lowering::lower_go(m, "M", None))),
        ("Python", |m| refusal(lowering::lower_python(m, "M"))),
        ("Kotlin", |m| refusal(lowering::lower_kotlin(m, "M"))),
        ("Swift", |m| refusal(lowering::lower_swift(m, "M"))),
        ("C11", |m| refusal(lowering::lower_c11(m, "sce_"))),
    ];
    let path = fixture("tree_holder.scxml");
    for (lane, lower) in lanes {
        let mut model = sce_build::parser::SCXMLParser::new()
            .parse_file(&path.to_string_lossy())
            .unwrap_or_else(|e| panic!("the statechart parses: {e:?}"));
        // Red without the refusal of the variable in the lowering: it falls
        // through to a lane's refusal of a variable of no scalar type, which
        // names neither the tree nor the decision that lands one.
        let Some(detail) = lower(&mut model) else {
            panic!("{lane} lowered a variable that holds a tree");
        };
        assert!(
            detail.starts_with("<data id=\"tree\">")
                && detail.contains(sce_build::forge::value_type::INDUCTIVE_LANDING),
            "{lane}: {detail}"
        );
    }
}

#[test]
fn every_backend_refuses_an_inductive_document_by_name() {
    for language in Language::ALL.iter().copied() {
        assert_eq!(
            codegen_matrix::lookup(ForgeKind::Inductive, language),
            EmitOutcome::RuntimeMissing,
            "{language:?}"
        );
        let refusal = match sce_build::compile_forge_file(
            &fixture("tree_value.scxml"),
            language,
            &[],
            &options(),
        ) {
            Ok(_) => panic!("{language:?} generated an inductive document"),
            Err(refusal) => refusal,
        };
        refused_by_name(refusal.error, "inductive 'tree_value'");
    }
}
