// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A view's parameters key the arrangement it keeps (docs/adr/0194, step 2 of its
//! order of work): a parameter is declared by `<sce:param>` and used as `$name`
//! in a `<sce:where>`, as a lookup `col === $p` or a seek bound of the result's
//! seek column (D2); the plan carries a lookup's column through every operator
//! after its selection, a group holding it in its `by`, and the order and the
//! result's key begin with it after the viewer (D3); a page is a record of rows,
//! `total` and `next` read after a record of the seek key (D4); every refusal of
//! D11 the document alone decides is refused by its code; and a plan that names
//! a parameter in an expression, or does not carry a lookup's column, is a plan
//! the build does not make.
//!
//! The documents are under `sce-build/tests/fixtures/view/`: the events of the
//! audit example of D4, the view of D4 that reads them, a group by name whose
//! lookup column is not in its `by`, and one document per refusal.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::forge::view::plan::{
    carried_column, Operator, ParameterRole, PlanAggregate, PlanBody, PlanDefect, PlanExpr,
    PlanPage, QueryPlan, SeekOp, ViewPlan,
};
use sce_build::DocumentLabel;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/view")
        .join(name)
}

/// The plan of `text`, read as the document at `path` is: parsed, then planned
/// with every view it imports, from the directory `path` is in.
fn read_text(text: &str, path: &Path) -> Result<ViewPlan, Located<ForgeError>> {
    let identifier = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a fixture has a stem")
        .to_string();
    let document = path.to_string_lossy().into_owned();
    let label = DocumentLabel {
        identifier: &identifier,
        diagnostic_label: &document,
    };
    let parsed = parse_forge_with_imports(text, label)?.expect("a view is a forge document");
    let dir = path.parent().expect("a fixture is in a directory");
    view::plan(&parsed, dir, &document).map(|plan| plan.expect("a view document has a plan"))
}

/// The plan of the fixture `name`.
fn read(name: &str) -> Result<ViewPlan, Located<ForgeError>> {
    let path = fixture(name);
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    read_text(&text, &path)
}

fn planned(name: &str) -> ViewPlan {
    read(name).unwrap_or_else(|e| panic!("{name} is read into a plan: {e:?}"))
}

/// The code a refusal is refused by.
fn code_of(refusal: &Located<ForgeError>) -> DiagnosticCode {
    refusal.error.to_diagnostics()[0].code
}

/// The code the fixture `name` is refused by, and the refusal.
fn refused(name: &str) -> (DiagnosticCode, Located<ForgeError>) {
    match read(name) {
        Ok(plan) => panic!("{name} is planned, and a refusal was expected: {plan:?}"),
        Err(refusal) => (code_of(&refusal), refusal),
    }
}

/// The 1-based row of the fixture `name` the text `needle` is first on.
fn row(name: &str, needle: &str) -> u32 {
    let text = std::fs::read_to_string(fixture(name)).expect("the fixture reads");
    let at = text
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{name} holds no {needle}"));
    u32::try_from(at + 1).expect("a fixture is short")
}

fn query(plan: &ViewPlan) -> &QueryPlan {
    match &plan.body {
        PlanBody::Query(query) => query,
        PlanBody::Relations(_) => panic!("{} is a document of relations", plan.view),
    }
}

fn query_mut(plan: &mut ViewPlan) -> &mut QueryPlan {
    match &mut plan.body {
        PlanBody::Query(query) => query,
        PlanBody::Relations(_) => panic!("a document of relations"),
    }
}

/// The operators of `query`, each by its kind.
fn shape(query: &QueryPlan) -> Vec<&'static str> {
    query
        .operators
        .iter()
        .map(|node| match &node.op {
            Operator::Scan { .. } => "scan",
            Operator::Filter { .. } => "filter",
            Operator::Join { .. } => "join",
            Operator::Where { .. } => "where",
            Operator::Group { .. } => "group",
            Operator::Select { .. } => "select",
            Operator::Order { .. } => "order",
            Operator::Cut { .. } => "cut",
        })
        .collect()
}

/// The keys of the order the output is, as text, and which the build appended.
fn order_of(query: &QueryPlan) -> Vec<(String, bool, bool)> {
    match &query.operators[query.output].op {
        Operator::Order { by, .. } => by
            .iter()
            .map(|key| (key.expr.text.clone(), key.descending, key.from_key))
            .collect(),
        other => panic!("the output of a view read by pages is its order, not {other:?}"),
    }
}

/// The fixture `name` with `from` written as `to`, read as if it stood where
/// the fixture does, so its imports are the fixture's.
fn read_changed(name: &str, from: &str, to: &str) -> Result<ViewPlan, Located<ForgeError>> {
    let path = fixture(name);
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    assert_eq!(text.matches(from).count(), 1, "{name} holds {from} once");
    read_text(&text.replace(from, to), &path)
}

#[test]
fn the_view_of_d4_keeps_its_rows_keyed_by_the_resource() {
    let plan = planned("resource_events.scxml");
    assert_eq!(plan.view, "resource_events");
    assert_eq!(plan.viewer, None);
    assert_eq!(plan.verify(), Ok(()));
    let query = query(&plan);

    // Both conjuncts are taken out of the where, so the plan has none: the
    // values select a part of the arrangement, not rows of a table (D2, D3).
    assert_eq!(shape(query), ["scan", "filter", "select", "order"]);
    // A view read by pages keeps its order whole, uncut (D5).
    assert_eq!(query.output, 3);
    assert!(!query.lifted);

    // The lookup, then the seek bound, in the order the view declares them.
    let resource = &query.parameters[0];
    assert_eq!(resource.name, "resource");
    assert_eq!(resource.ty, "string[36]");
    assert_eq!(resource.column.text, "e.row.resource");
    assert_eq!(
        resource.role,
        ParameterRole::Lookup {
            carried: carried_column("resource")
        }
    );
    let until = &query.parameters[1];
    assert_eq!(until.name, "until");
    assert_eq!(until.ty, "uint64");
    assert_eq!(until.column.text, "e.row.at");
    assert_eq!(
        until.role,
        ParameterRole::Seek {
            op: SeekOp::Le,
            seek: "at".into()
        }
    );
    assert_eq!(query.parameters.len(), 2);
    // Each conjunct was read over the rows of the filter, before the select.
    assert_eq!((resource.at, until.at), (1, 1));

    // The select carries the lookup's column first, as a column of its own.
    match &query.operators[2].op {
        Operator::Select { fields, .. } => {
            assert_eq!(fields[0].name, "_param_resource");
            assert_eq!(fields[0].expr.text, "e.row.resource");
            let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
            assert_eq!(names, ["_param_resource", "id", "at", "name"]);
        }
        other => panic!("operator 2 is the select, not {other:?}"),
    }
    // The order begins with it, then the key written, then the result's key.
    assert_eq!(
        order_of(query),
        [
            ("_param_resource".to_string(), false, true),
            ("at".to_string(), true, false),
            ("id".to_string(), false, true),
        ]
    );
    // So does the result's key, and the select's.
    assert_eq!(query.operators[3].key, ["_param_resource", "id"]);
    assert_eq!(query.operators[2].key, ["_param_resource", "id"]);
    assert_eq!(query.result.key, ["id"]);

    // The seek key is the order after the lookup: at, then id.
    assert_eq!(
        query.page,
        Some(PlanPage {
            record: "EventPage".into(),
            after: "EventAfter".into(),
            fixed: 1,
            written: 1,
            examines: None,
        })
    );
    // What the view holds is the order whole, for every binding.
    let result = query
        .state
        .iter()
        .find(|part| part.part == "result")
        .expect("the result is a part of what the view holds");
    assert_eq!(result.size, query.operators[2].size);
}

#[test]
fn a_group_whose_lookup_column_is_not_in_its_by_gains_it_first() {
    let plan = planned("resource_names.scxml");
    assert_eq!(plan.verify(), Ok(()));
    let query = query(&plan);
    assert_eq!(shape(query), ["scan", "filter", "group", "order"]);

    let resource = &query.parameters[0];
    assert_eq!(query.parameters.len(), 1);
    assert_eq!(resource.column.text, "e.row.resource");
    match &query.operators[2].op {
        Operator::Group { by, outputs, .. } => {
            // The document groups by the name alone; the plan by the resource
            // first (D3).
            let by: Vec<&str> = by.iter().map(|key| key.text.as_str()).collect();
            assert_eq!(by, ["e.row.resource", "e.row.name"]);
            match &outputs[0] {
                PlanAggregate::Field(field) => {
                    assert_eq!(field.name, "_param_resource");
                    assert_eq!(field.expr.text, "e.row.resource");
                }
                other => panic!("the group gives the lookup's column first, not {other:?}"),
            }
        }
        other => panic!("operator 2 is the group, not {other:?}"),
    }
    assert_eq!(query.operators[2].key, ["_param_resource", "name"]);
    assert_eq!(
        order_of(query),
        [
            ("_param_resource".to_string(), false, true),
            ("seen".to_string(), true, false),
            ("name".to_string(), false, true),
        ]
    );
    assert_eq!(query.operators[3].key, ["_param_resource", "name"]);
    assert_eq!(
        query.page.as_ref().map(|page| (page.fixed, page.written)),
        Some((1, 1))
    );
}

#[test]
fn a_plan_whose_group_does_not_hold_the_lookup_column_is_not_one_the_build_makes() {
    let mut plan = planned("resource_names.scxml");
    // The group without the resource in its by: one group meets the rows of
    // every resource, and its count is of them all.
    match &mut query_mut(&mut plan).operators[2].op {
        Operator::Group { by, .. } => {
            assert_eq!(by[0].text, "e.row.resource");
            by.remove(0);
        }
        other => panic!("operator 2 is the group, not {other:?}"),
    }
    assert_eq!(
        plan.verify(),
        Err(PlanDefect::LookupNotCarried {
            name: "resource".into(),
            at: 2
        })
    );

    // And a group that holds it without giving it as a column.
    let mut plan = planned("resource_names.scxml");
    match &mut query_mut(&mut plan).operators[2].op {
        Operator::Group { outputs, .. } => {
            outputs.remove(0);
        }
        other => panic!("operator 2 is the group, not {other:?}"),
    }
    assert_eq!(
        plan.verify(),
        Err(PlanDefect::LookupNotCarried {
            name: "resource".into(),
            at: 2
        })
    );
}

#[test]
fn a_plan_whose_select_does_not_carry_the_lookup_column_is_not_one_the_build_makes() {
    let mut plan = planned("resource_events.scxml");
    match &mut query_mut(&mut plan).operators[2].op {
        Operator::Select { fields, .. } => {
            assert_eq!(fields[0].name, "_param_resource");
            fields.remove(0);
        }
        other => panic!("operator 2 is the select, not {other:?}"),
    }
    assert_eq!(
        plan.verify(),
        Err(PlanDefect::LookupNotCarried {
            name: "resource".into(),
            at: 2
        })
    );
}

#[test]
fn a_plan_whose_order_does_not_begin_with_the_lookup_column_is_not_one_the_build_makes() {
    let mut plan = planned("resource_events.scxml");
    match &mut query_mut(&mut plan).operators[3].op {
        Operator::Order { by, .. } => {
            assert_eq!(by[0].expr.text, "_param_resource");
            by.remove(0);
        }
        other => panic!("operator 3 is the order, not {other:?}"),
    }
    assert_eq!(
        plan.verify(),
        Err(PlanDefect::LookupNotKeyed {
            name: "resource".into()
        })
    );
}

#[test]
fn a_plan_that_names_a_parameter_in_an_expression_is_not_one_the_build_makes() {
    let mut plan = planned("resource_events.scxml");
    match &mut query_mut(&mut plan).operators[2].op {
        Operator::Select { fields, .. } => {
            fields[1].expr = PlanExpr::name("$until");
        }
        other => panic!("operator 2 is the select, not {other:?}"),
    }
    assert_eq!(
        plan.verify(),
        Err(PlanDefect::ParameterInAnExpression {
            place: "operator 2".into(),
            name: "until".into()
        })
    );
}

#[test]
fn a_page_whose_seek_key_is_not_the_order_after_the_lookups_is_not_one_the_build_makes() {
    let mut plan = planned("resource_events.scxml");
    if let Some(page) = query_mut(&mut plan).page.as_mut() {
        page.fixed = 0;
    }
    assert_eq!(plan.verify(), Err(PlanDefect::SeekKeyNotOfTheOrder));
}

/// A parameter may state the relation a viewer must stand in to the value it names
/// (the amendment of 2026-12-27, A4). The plan carries it beside the parameter, and
/// what a value cannot be the object of is refused.
#[test]
fn a_parameter_states_who_may_name_a_value_of_it() {
    let plan = planned("seated_tasks.scxml");
    let visible = query(&plan).parameters[0]
        .visible
        .as_ref()
        .expect("the parameter states a relation");
    assert_eq!(
        (
            visible.relations.as_str(),
            visible.relation.as_str(),
            visible.object_type.as_str()
        ),
        ("Seats", "seat", "project")
    );
    // The object is the value: no row names one, and one relation is stated.
    for (to, said) in [
        ("relation=\"seat\" object=\"key\"/>", "object"),
        ("relation=\"seat\" at=\"row.relations_at\"/>", "at"),
        (
            "relation=\"seat\"/><sce:visible relations=\"Seats\" relation=\"seat\"/>",
            "at most one",
        ),
        ("relation=\"chair\"/>", "chair"),
    ] {
        let refusal = read_changed("seated_tasks.scxml", "relation=\"seat\"/>", to)
            .expect_err("the statement is refused");
        assert!(refusal.error.to_string().contains(said), "{refusal:?}");
    }
    // A value of another type than a tuple's object is of no relation.
    let refusal = read_changed(
        "seated_tasks.scxml",
        "<sce:param name=\"project\" type=\"uint64\">",
        "<sce:param name=\"project\" type=\"uint32\">",
    )
    .expect_err("the parameter is of its column's type");
    assert_eq!(code_of(&refusal), DiagnosticCode::ViewParameterTypeMismatch);
    // Of its column's type and not of a tuple's object's, it is the object of none.
    let due = std::fs::read_to_string(fixture("seated_tasks.scxml"))
        .expect("the fixture reads")
        .replace(
            "<sce:param name=\"project\" type=\"uint64\">",
            "<sce:param name=\"project\" type=\"uint32\">",
        )
        .replace("t.row.project === $project", "t.row.due === $project");
    let refusal = read_text(&due, &fixture("seated_tasks.scxml"))
        .expect_err("a due date is the object of no tuple");
    assert!(
        refusal.error.to_string().contains("a tuple's object"),
        "{refusal:?}"
    );
    // Nobody stands in a relation of a view with no viewer.
    let public = std::fs::read_to_string(fixture("seated_tasks.scxml"))
        .expect("the fixture reads")
        .replace("  <sce:viewer of=\"person\"/>\n", "")
        .replace(
            "[tasks_max=10000]\">",
            "[tasks_max=10000]\" public=\"true\"/><!--",
        )
        .replace("  </sce:table>", "  -->");
    let refusal = read_text(&public, &fixture("seated_tasks.scxml"))
        .expect_err("the view has no viewer to stand in it");
    assert!(
        refusal.error.to_string().contains("no viewer"),
        "{refusal:?}"
    );
}

#[test]
fn a_parameter_named_by_no_expression_is_refused() {
    let (code, refusal) = refused("parameter_unused.scxml");
    assert_eq!(code, DiagnosticCode::ViewParameterUnused);
    assert_eq!(
        refusal.location.line,
        Some(row("parameter_unused.scxml", "name=\"until\""))
    );
    assert!(
        refusal.error.to_string().contains("until"),
        "{}",
        refusal.error
    );
}

#[test]
fn a_parameter_in_no_top_level_conjunct_is_refused() {
    let (code, refusal) = refused("parameter_not_keyed.scxml");
    assert_eq!(code, DiagnosticCode::ViewParameterNotKeyed);
    assert!(
        refusal.error.to_string().contains("resource"),
        "{}",
        refusal.error
    );
}

#[test]
fn a_seek_bound_off_the_seek_column_is_refused() {
    let (code, refusal) = refused("parameter_not_on_the_seek_column.scxml");
    assert_eq!(code, DiagnosticCode::ViewParameterNotKeyed);
    let message = refusal.error.to_string();
    assert!(message.contains("since"), "{message}");
    assert!(message.contains("'at'"), "{message}");
}

#[test]
fn a_parameter_used_twice_is_refused() {
    let refusal = read_changed(
        "resource_events.scxml",
        "e.row.at &lt;= $until",
        "e.row.at &lt;= $until &amp;&amp; e.row.at &gt;= $until",
    )
    .expect_err("a parameter stands once");
    assert_eq!(code_of(&refusal), DiagnosticCode::ViewParameterNotKeyed);
}

#[test]
fn a_parameter_computed_with_is_refused() {
    let refusal = read_changed(
        "resource_events.scxml",
        "e.row.at &lt;= $until",
        "e.row.at + 1 &lt;= $until",
    )
    .expect_err("a seek bound is of a column");
    assert_eq!(code_of(&refusal), DiagnosticCode::ViewParameterNotKeyed);
}

/// A lookup of a value that may be absent selects the rows of that value or of none
/// (docs/adr/0194, "Amended on review", 1); a seek bound on one is refused, as
/// an ordering of one is in every expression. Red if the bound is taken and the place
/// the order gives an absent value decides whether it holds.
#[test]
fn a_seek_bound_on_a_value_that_may_be_absent_is_refused() {
    let dir = tempfile::tempdir().expect("a directory of the test's own");
    let written = |name: &str, change: &[(&str, &str)]| {
        let mut text = std::fs::read_to_string(fixture(name)).expect("the fixture reads");
        for (from, to) in change {
            assert_eq!(text.matches(from).count(), 1, "{name} holds {from} once");
            text = text.replace(from, to);
        }
        let path = dir.path().join(name);
        std::fs::write(&path, &text).expect("the document is written");
        (text, path)
    };
    written(
        "event.scxml",
        &[("\"uint64\"", "\"optional&lt;uint64&gt;\"")],
    );
    for name in ["event_line.scxml", "event_after.scxml", "event_page.scxml"] {
        written(name, &[]);
    }
    let (text, path) = written(
        "resource_events.scxml",
        &[(
            "name=\"until\" type=\"uint64\"",
            "name=\"until\" type=\"optional&lt;uint64&gt;\"",
        )],
    );
    let refusal = read_text(&text, &path).expect_err("an absent value has no order");
    assert_eq!(code_of(&refusal), DiagnosticCode::ViewParameterNotKeyed);
    let message = refusal.error.to_string();
    assert!(message.contains("may be absent"), "{message}");
    assert!(message.contains("`e.row.at <= $until`"), "{message}");
}

#[test]
fn a_parameter_of_another_type_than_its_column_is_refused() {
    let (code, refusal) = refused("parameter_type_mismatch.scxml");
    assert_eq!(code, DiagnosticCode::ViewParameterTypeMismatch);
    let message = refusal.error.to_string();
    assert!(message.contains("string[64]"), "{message}");
    assert!(message.contains("string[36]"), "{message}");
}

#[test]
fn parameters_without_a_page_are_refused() {
    let (code, _) = refused("parameters_without_a_page.scxml");
    assert_eq!(code, DiagnosticCode::ViewPageMismatch);
}

#[test]
fn a_page_read_after_a_record_without_the_result_key_is_refused() {
    let (code, refusal) = refused("page_after_without_key.scxml");
    assert_eq!(code, DiagnosticCode::ViewPageMismatch);
    assert!(
        refusal.error.to_string().contains("at, id"),
        "{}",
        refusal.error
    );
}

#[test]
fn a_page_of_a_view_without_an_order_is_refused() {
    let refusal = read_changed(
        "resource_events.scxml",
        "    <sce:order by=\"at desc\"/>\n",
        "",
    )
    .expect_err("a page is a seek in an order the document writes");
    assert_eq!(code_of(&refusal), DiagnosticCode::ViewBoundWithoutOrder);
}

#[test]
fn a_view_with_parameters_read_as_a_table_is_refused() {
    let (code, refusal) = refused("parameterized_view_read.scxml");
    assert_eq!(code, DiagnosticCode::ViewParameterizedViewRead);
    assert_eq!(
        refusal.location.line,
        Some(row("parameterized_view_read.scxml", "<sce:table"))
    );
}

#[test]
fn a_parameter_of_a_document_of_relations_is_refused() {
    let (code, _) = refused("relations_with_a_parameter.scxml");
    assert_eq!(code, DiagnosticCode::ViewParameterNotKeyed);
}
