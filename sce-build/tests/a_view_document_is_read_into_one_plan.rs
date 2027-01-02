// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `view` kind (docs/adr/0151, step 2 of its order of work): a view document
//! and the views it imports are read into one plan, each table read first by
//! the filter of its viewer's relation (D6), the plan lifted over every viewer
//! (D6), the key of each operator's rows inferred (D2), the order total by the
//! one comparison of D2 and completed by the result's key, each count of rows a
//! term of the named bounds (D8); each refusal of D12 the document alone
//! decides is refused by its code; a plan that reads a table before its filter,
//! and one that joins the rows of two viewers, are plans the build does not
//! make; and every backend but Rust, the lane of a view, refuses a valid view
//! by name (D11).
//!
//! The documents are under `sce-build/tests/fixtures/view/`: the board of D1, its
//! relations, the records they read, and one document per refusal.

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::VIEW_BACKENDS;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::{ViewJoinKind, ViewerOf};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::forge::view::plan::{
    Accumulator, EveryoneRows, Operator, PlanAggregate, PlanBody, PlanDefect, PlanOrderKey,
    PlanVisibility, QueryPlan, RelationId, SizeTerm, ViewPlan, VIEWER,
};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/view")
        .join(name)
}

/// The plan of the fixture `name`, read as the build reads it: parsed, then
/// planned with every view it imports, from its own directory.
fn read(name: &str) -> Result<ViewPlan, Located<ForgeError>> {
    let path = fixture(name);
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    read_text(&text, &path)
}

/// The plan of `text`, read as the document at `path` is: its imports from
/// the directory `path` is in.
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

fn planned(name: &str) -> ViewPlan {
    read(name).unwrap_or_else(|e| panic!("{name} is read into a plan: {e:?}"))
}

/// The order the output of `plan` cuts.
fn result_order(plan: &ViewPlan) -> &[PlanOrderKey] {
    let query = query(plan);
    match &query.operators[query.operators.len() - 2].op {
        Operator::Order { by, .. } => by,
        other => panic!("the output cuts an order, not {other:?}"),
    }
}

/// The code the fixture `name` is refused by, and the refusal.
fn refused(name: &str) -> (DiagnosticCode, Located<ForgeError>) {
    let refusal = match read(name) {
        Ok(plan) => panic!("{name} is planned, and a refusal was expected: {plan:?}"),
        Err(refusal) => refusal,
    };
    (refusal.error.to_diagnostics()[0].code, refusal)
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

/// The operators of `query` that are joins, where they stand.
fn joins(query: &QueryPlan) -> Vec<usize> {
    query
        .operators
        .iter()
        .enumerate()
        .filter(|(_, node)| matches!(node.op, Operator::Join { .. }))
        .map(|(at, _)| at)
        .collect()
}

#[test]
fn the_board_of_d1_is_read_into_one_plan() {
    let plan = planned("board.scxml");
    assert_eq!(plan.view, "board");
    assert_eq!(plan.viewer, Some(ViewerOf::Person));
    assert_eq!(plan.verify(), Ok(()));
    let query = query(&plan);

    // The tables, each with who may read a row.
    let names: Vec<&str> = query.tables.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["tasks", "projects", "people"]);
    match &query.tables[0].visibility {
        PlanVisibility::Relation {
            relations,
            relation,
            object_type,
            object,
            at,
        } => {
            assert_eq!(relations, "Access");
            assert_eq!(relation, "viewer");
            assert_eq!(object_type, "project");
            assert_eq!(object.text, "row.project");
            assert_eq!(
                at.as_ref().map(|at| at.text.as_str()),
                Some("row.relations_at")
            );
        }
        other => panic!("tasks are read through the viewer's relation, not {other:?}"),
    }
    assert!(
        matches!(&query.tables[1].visibility, PlanVisibility::Relation { object, .. } if object.text == "key"),
        "{:?}",
        query.tables[1].visibility
    );
    assert_eq!(query.tables[2].visibility, PlanVisibility::Public);

    // The operators, in the order the document writes them.
    let shape: Vec<&str> = query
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
        .collect();
    assert_eq!(
        shape,
        [
            "scan", "filter", "scan", "filter", "join", "scan", "filter", "join", "where", "group",
            "order", "cut"
        ]
    );
    assert_eq!(query.output, query.operators.len() - 1);

    // The plan is lifted over its viewers: every operator from a filter on
    // carries the viewer (D6).
    assert!(query.lifted);
    for (at, node) in query.operators.iter().enumerate() {
        let scan = matches!(node.op, Operator::Scan { .. });
        assert_eq!(node.carries_viewer, !scan, "operator {at}: {:?}", node.op);
    }

    // Both joins are on the right side's key, so the rows keep the key of the
    // tasks, and the second keeps a task no person is assigned (D2); each joins
    // two relations that carry the viewer, so on equal viewers too (D6).
    let at = joins(query);
    for (join, kind) in at.iter().zip([ViewJoinKind::Inner, ViewJoinKind::Left]) {
        match &query.operators[*join].op {
            Operator::Join {
                kind: written,
                by_right_key,
                on_viewers,
                ..
            } => {
                assert_eq!(*written, kind);
                assert!(*by_right_key, "join {join} is on the right side's key");
                assert!(*on_viewers, "join {join} is on equal viewers");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(query.operators[*join].key, [VIEWER, "t.key"]);
    }

    // The group gives the result's key, the project, after the viewer, and
    // its columns.
    let group = &query.operators[9];
    assert_eq!(group.key, [VIEWER, "project"]);
    let Operator::Group { outputs, by, .. } = &group.op else {
        panic!("{:?}", group.op);
    };
    assert_eq!(by[0].text, "p.key");
    let columns: Vec<&str> = group.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(columns, [VIEWER, "project", "title", "open", "next"]);
    assert!(matches!(&outputs[2], PlanAggregate::Count { name } if name == "open"));
    assert_eq!(query.result.record, "BoardRow");
    assert_eq!(query.result.key, ["project"]);
    assert_eq!(query.operators[query.output].key, [VIEWER, "project"]);

    // A view reads the document of relations it filters by, planned.
    assert_eq!(plan.reads.len(), 1);
    assert_eq!(plan.reads[0].alias, "Access");
    assert!(matches!(plan.reads[0].plan.body, PlanBody::Relations(_)));
}

#[test]
fn every_table_is_read_first_through_its_filter() {
    let plan = planned("board.scxml");
    let query = query(&plan);
    let mut scans = 0;
    for (at, node) in query.operators.iter().enumerate() {
        let Operator::Scan { table, .. } = &node.op else {
            continue;
        };
        scans += 1;
        let readers: Vec<&Operator> = query
            .operators
            .iter()
            .map(|n| &n.op)
            .filter(|op| op.inputs().contains(&at))
            .collect();
        assert_eq!(readers.len(), 1, "the scan of {table} is read once");
        assert!(
            matches!(readers[0], Operator::Filter { table: filtered, input } if filtered == table && *input == at),
            "the scan of {table} is read by its filter alone: {readers:?}"
        );
    }
    assert_eq!(scans, 3);
}

#[test]
fn a_plan_that_reads_a_table_before_its_filter_is_not_one_the_build_makes() {
    let plan = planned("board.scxml");
    let mut moved = plan.clone();
    let PlanBody::Query(query) = &mut moved.body else {
        panic!("the board is a query");
    };
    // The filter of the tasks moved after the first join: the join reads the
    // scan of the tasks, and the filter is no longer the first operator over
    // them.
    let first_join = joins(query)[0];
    let Operator::Join { left: filter, .. } = query.operators[first_join].op else {
        panic!("a join");
    };
    let Operator::Filter { input: scan, .. } = query.operators[filter].op else {
        panic!("the left side of the first join is the filter of the tasks");
    };
    if let Operator::Join { left, .. } = &mut query.operators[first_join].op {
        *left = scan;
    }
    assert_eq!(
        moved.verify(),
        Err(PlanDefect::ScanReadOutsideItsFilter {
            table: "tasks".into(),
            at: first_join,
        })
    );
    assert_eq!(plan.verify(), Ok(()));
}

#[test]
fn a_plan_that_joins_the_rows_of_two_viewers_is_not_one_the_build_makes() {
    let plan = planned("board.scxml");
    let mut crossed = plan.clone();
    let PlanBody::Query(query) = &mut crossed.body else {
        panic!("the board is a query");
    };
    // The first join on its own columns alone: a task one viewer may read meets
    // a project another may (D6).
    let first_join = joins(query)[0];
    if let Operator::Join { on_viewers, .. } = &mut query.operators[first_join].op {
        *on_viewers = false;
    }
    assert_eq!(
        crossed.verify(),
        Err(PlanDefect::JoinAcrossViewers { at: first_join })
    );
    assert_eq!(plan.verify(), Ok(()));
}

#[test]
fn a_plan_that_groups_the_rows_of_every_viewer_together_is_not_one_the_build_makes() {
    let plan = planned("board.scxml");
    let mut merged = plan.clone();
    let PlanBody::Query(query) = &mut merged.body else {
        panic!("the board is a query");
    };
    // The group keyed by the project alone: one row of a project for every
    // viewer at once (D6).
    query.operators[9].key.retain(|column| column != VIEWER);
    assert_eq!(merged.verify(), Err(PlanDefect::KeyWithoutViewer { at: 9 }));
}

#[test]
fn the_order_is_total_and_a_nest_is_held_in_its_order_and_cut() {
    let plan = planned("board.scxml");
    let query = query(&plan);
    let Operator::Order { by, .. } = &query.operators[query.operators.len() - 2].op else {
        panic!("the output cuts an order");
    };
    let keys: Vec<(&str, bool, bool)> = by
        .iter()
        .map(|k| (k.expr.text.as_str(), k.descending, k.from_key))
        .collect();
    assert_eq!(
        keys,
        [
            (VIEWER, false, true),
            ("open", true, false),
            ("project", false, true)
        ]
    );

    let Operator::Group { outputs, .. } = &query.operators[9].op else {
        panic!("the group");
    };
    let Some(PlanAggregate::Nest(nest)) =
        outputs.iter().find(|o| matches!(o, PlanAggregate::Nest(_)))
    else {
        panic!("the group nests the next tasks");
    };
    let order: Vec<(&str, bool)> = nest
        .order
        .iter()
        .map(|k| (k.expr.text.as_str(), k.from_key))
        .collect();
    assert_eq!(
        order,
        [(VIEWER, true), ("t.row.due", false), ("t.key", true)]
    );
    assert_eq!(nest.bound.name.as_deref(), Some("per_project"));
    assert_eq!(nest.bound.max, 5);
    assert_eq!(nest.record, "TaskLine");
    // A nest's total counts a group's rows, at most the tasks' 10 000, and the
    // result's the groups', at most the same: each in 16 bits (D2).
    assert_eq!(nest.total_bits, 16);
    assert_eq!(query.result.total_bits, 16);
}

#[test]
fn every_count_of_rows_is_a_term_of_the_named_bounds() {
    let plan = planned("board.scxml");
    let query = query(&plan);
    assert_eq!(query.result.bound.name.as_deref(), Some("board_rows"));
    assert_eq!(query.result.bound.max, 200);
    let tasks = &query.tables[0].size;
    assert_eq!(tasks.to_string(), "tasks_max");
    assert_eq!(tasks.most(), 10_000);
    // The joins are on keys, so the rows are the tasks' at most, and the cut
    // holds the result's bound of them.
    assert_eq!(query.operators[9].size.most(), 10_000);
    assert_eq!(query.operators[query.output].size.most(), 200);
    let parts: Vec<&str> = query.state.iter().map(|p| p.part.as_str()).collect();
    // A table is the machine's, once; every other part is held for each viewer
    // kept (D8).
    for part in &query.state {
        assert_eq!(
            part.per_viewer,
            !part.part.starts_with("table "),
            "{}",
            part.part
        );
    }
    for part in [
        "table tasks",
        "table projects",
        "table people",
        "join p",
        "join a",
        "group",
        "result",
    ] {
        assert!(
            parts.contains(&part),
            "{part} is a part of the state: {parts:?}"
        );
    }
    let join = query
        .state
        .iter()
        .find(|p| p.part == "join p")
        .expect("the join of the projects holds its sides");
    assert_eq!(
        join.size,
        SizeTerm::Sum(vec![
            query.tables[0].size.clone(),
            query.tables[1].size.clone()
        ])
    );
}

#[test]
fn the_relations_are_evaluated_in_strata_after_what_they_exclude() {
    let plan = planned("access.scxml");
    assert_eq!(plan.viewer, None);
    let PlanBody::Relations(relations) = &plan.body else {
        panic!("access is a document of relations");
    };
    let id = |object: &str, name: &str| RelationId {
        object: object.into(),
        name: name.into(),
    };
    assert_eq!(relations.strata.len(), 2);
    assert_eq!(relations.strata[1], [id("project", "viewer")]);
    assert!(relations.strata[0].contains(&id("project", "banned")));
    assert!(relations.strata[0].contains(&id("group", "member")));
    assert!(relations.strata[0].contains(&id("project", "approver")));
    assert_eq!(relations.tuples.record, "Tuple");
    assert_eq!(relations.size.to_string(), "tuples_max * tuples_max");
}

#[test]
fn the_plan_is_plain_data_that_reads_back() {
    let plan = planned("board.scxml");
    let json = serde_json::to_value(&plan).expect("a plan serialises");
    assert_eq!(json["body"]["body"], "query");
    let back: ViewPlan = serde_json::from_value(json).expect("a plan reads back");
    assert_eq!(back, plan);
}

#[test]
fn a_result_keyed_by_a_column_the_build_does_not_infer_is_refused() {
    let (code, refusal) = refused("key_not_unique.scxml");
    assert!(
        matches!(code, DiagnosticCode::ViewResultKeyNotUnique),
        "{code:?}"
    );
    assert_eq!(
        refusal.location.line,
        Some(row("key_not_unique.scxml", "<sce:result"))
    );
}

#[test]
fn a_cut_with_no_order_is_refused() {
    let (code, refusal) = refused("bound_without_order.scxml");
    assert!(
        matches!(code, DiagnosticCode::ViewBoundWithoutOrder),
        "{code:?}"
    );
    assert_eq!(
        refusal.location.line,
        Some(row("bound_without_order.scxml", "<sce:result"))
    );
}

#[test]
fn a_cut_that_reaches_every_row_needs_no_order() {
    let plan = planned("bound_reaching_every_row.scxml");
    let query = query(&plan);
    let Operator::Order { by, .. } = &query.operators[query.operators.len() - 2].op else {
        panic!("the output cuts an order");
    };
    // The order is the key alone, which the build appends.
    assert_eq!(by.len(), 1);
    assert_eq!(by[0].expr.text, "task");
    assert!(by[0].from_key);
    assert_eq!(query.operators[query.output].key, ["task"]);
}

#[test]
fn a_cycle_of_views_is_refused_where_it_closes() {
    let (code, refusal) = refused("cycle_a.scxml");
    assert!(matches!(code, DiagnosticCode::ViewCycle), "{code:?}");
    assert!(
        refusal.location.file.ends_with("cycle_b.scxml"),
        "{}",
        refusal.location.file
    );
    assert_eq!(
        refusal.location.line,
        Some(row("cycle_b.scxml", "src=\"cycle_a.scxml\""))
    );
    assert!(
        refusal
            .error
            .to_string()
            .contains("cycle_a -> cycle_b -> cycle_a"),
        "{}",
        refusal.error
    );
}

#[test]
fn a_relation_that_depends_on_its_own_exclusion_is_refused() {
    let (code, refusal) = refused("access_excluding_itself.scxml");
    assert!(
        matches!(code, DiagnosticCode::ViewRelationCycleThroughExclusion),
        "{code:?}"
    );
    assert_eq!(
        refusal.location.line,
        Some(row(
            "access_excluding_itself.scxml",
            "<sce:relation name=\"viewer\""
        ))
    );
}

/// docs/adr/0194, the amendment of 2026-12-27, A3: a relation a tuple may say everyone
/// stands in is read as a member of a union alone, wherever in the document it is
/// named, and everyone is the type of no object.
#[test]
fn a_relation_that_may_hold_for_everyone_is_read_by_a_union_alone() {
    let path = fixture("open_access.scxml");
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    read_text(&text, &path).unwrap_or_else(|e| panic!("open_access.scxml is planned: {e:?}"));

    let owner = "<sce:relation name=\"owner\" object=\"project\">\n    <sce:direct/>";
    let but_not = |term: &str| format!("{owner}\n    <sce:but-not>{term}</sce:but-not>");
    for (rewrite, element) in [
        // The excluded side reads one, of its own or through what it reads.
        (but_not("<sce:direct everyone=\"true\"/>"), "<sce:but-not>"),
        (
            but_not("<sce:computed relation=\"lister\"/>"),
            "<sce:but-not>",
        ),
        (
            but_not("<sce:through relation=\"parent\" then=\"viewer\"/>"),
            "<sce:but-not>",
        ),
        // The side it is excluded from does.
        (
            owner.replace("<sce:direct/>", "<sce:direct everyone=\"true\"/>")
                + "<sce:but-not><sce:computed relation=\"parent\"/></sce:but-not>",
            "<sce:but-not>",
        ),
        // An intersection does.
        (
            format!("{owner}<sce:all><sce:direct/><sce:computed relation=\"viewer\"/></sce:all>"),
            "<sce:all>",
        ),
    ] {
        let edited = text.replacen(owner, &rewrite, 1);
        assert_ne!(edited, text, "the edit applies");
        let refusal = read_text(&edited, &path).expect_err(&rewrite);
        assert_eq!(
            refusal.error.to_diagnostics()[0].code,
            DiagnosticCode::GenerateUnsupportedFeature,
            "{rewrite}: {}",
            refusal.error
        );
        let said = refusal.error.to_string();
        assert!(said.contains(element), "{rewrite}: {said}");
        assert_eq!(
            refusal.location.line,
            Some(row("open_access.scxml", "<sce:relation name=\"owner\"")),
            "{rewrite}: {said}"
        );
    }

    let kind = text.replacen(
        "name=\"member\" object=\"group\"",
        "name=\"member\" object=\"everyone\"",
        1,
    );
    let refusal = read_text(&kind, &path).expect_err("no object is of the type everyone");
    assert!(
        refusal
            .error
            .to_string()
            .contains("every principal there is"),
        "{}",
        refusal.error
    );

    let word = text.replacen("everyone=\"true\"", "everyone=\"yes\"", 1);
    let refusal = read_text(&word, &path).expect_err("the attribute has one value");
    assert!(
        refusal.error.to_string().contains("everyone"),
        "{}",
        refusal.error
    );
}

/// The plan says how a view with a viewer keeps the rows everyone may read: once
/// where every operator reads each row alone, or for each viewer from the operator
/// that reads several together on, with the most rows that is of. A view none of
/// whose rows may be everyone's says neither.
#[test]
fn a_plan_says_how_the_rows_of_everyone_are_kept() {
    assert_eq!(
        query(&planned("open_tasks.scxml")).everyone,
        Some(EveryoneRows::Once)
    );
    let counts = planned("open_counts.scxml");
    let counts = query(&counts);
    let Some(EveryoneRows::PerViewer { at, rows }) = &counts.everyone else {
        panic!("a count is of one viewer's rows: {:?}", counts.everyone);
    };
    assert!(matches!(counts.operators[*at].op, Operator::Group { .. }));
    assert_eq!(rows.to_string(), "tasks_max");
    assert_eq!(query(&planned("project_tasks.scxml")).everyone, None);
    // A left join reads every right row to know that none meets a left one.
    let path = fixture("open_tasks.scxml");
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    let text = text
        .replacen(
            "on=\"p.key === t.row.project\"",
            "on=\"p.key === t.row.project\" kind=\"left\"",
            1,
        )
        .replacen("expr=\"p.row.title\"", "expr=\"t.row.title\"", 1);
    let left = read_text(&text, &path).unwrap_or_else(|e| panic!("the left join: {e:?}"));
    let left = query(&left);
    assert!(
        matches!(left.everyone, Some(EveryoneRows::PerViewer { at, .. })
            if matches!(left.operators[at].op, Operator::Join { .. })),
        "{:?}",
        left.everyone
    );
}

/// A view that keeps the rows of everyone once keeps no first page of each viewer,
/// which is what a view that reads it would read, so it is a table of no other view.
#[test]
fn a_view_that_keeps_everyones_rows_once_is_a_table_of_no_other_view() {
    assert_eq!(
        query(&planned("open_due.scxml")).everyone,
        Some(EveryoneRows::Once)
    );
    let (code, refusal) = refused("everyones_rows_once_read.scxml");
    assert_eq!(code, DiagnosticCode::GenerateUnsupportedFeature);
    assert_eq!(
        refusal.location.line,
        Some(row("everyones_rows_once_read.scxml", "<sce:table"))
    );
}

#[test]
fn a_table_that_says_nobody_may_read_it_is_refused() {
    let (code, refusal) = refused("table_without_visibility.scxml");
    assert!(
        matches!(code, DiagnosticCode::ViewTableWithoutVisibility),
        "{code:?}"
    );
    assert_eq!(
        refusal.location.line,
        Some(row(
            "table_without_visibility.scxml",
            "<sce:table name=\"tasks\""
        ))
    );
}

#[test]
fn a_view_with_no_viewer_names_no_relation_of_a_viewer() {
    let (code, _) = refused("viewer_mismatch_relation.scxml");
    assert!(
        matches!(code, DiagnosticCode::ViewViewerMismatch),
        "{code:?}"
    );
}

#[test]
fn a_view_reads_no_view_of_another_viewer() {
    let (code, refusal) = refused("viewer_mismatch_view.scxml");
    assert!(
        matches!(code, DiagnosticCode::ViewViewerMismatch),
        "{code:?}"
    );
    assert_eq!(
        refusal.location.line,
        Some(row(
            "viewer_mismatch_view.scxml",
            "<sce:table name=\"boards\""
        ))
    );
}

/// docs/adr/0194, the amendment of 2026-12-27, A2: a viewer may be a principal of one
/// of the kinds the view names, a set of them however they are written, and a view
/// passes its rows on to a view of the same kinds alone. Red if the order the kinds are
/// written in tells two views apart, if two views of other kinds are one's viewer, or
/// if a viewer of no kind, of one named twice or of everyone is read.
#[test]
fn a_viewer_may_be_a_principal_of_one_of_several_kinds() {
    let path = fixture("principal_tasks.scxml");
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    let written = "<sce:viewer of=\"principal\" kinds=\"user license\"/>";
    let of = |viewer: &str| {
        let edited = text.replacen(written, viewer, 1);
        assert!(viewer == written || edited != text, "the edit applies");
        read_text(&edited, &path)
    };
    let plan = of(written).unwrap_or_else(|e| panic!("the view is planned: {e:?}"));
    let kinds = ["license", "user"].map(str::to_string);
    assert_eq!(
        plan.viewer,
        Some(ViewerOf::Principal {
            kinds: kinds.into_iter().collect()
        })
    );
    assert_eq!(plan.verify(), Ok(()));
    let turned = of("<sce:viewer of=\"principal\" kinds=\"license user\"/>");
    assert_eq!(turned.expect("the same kinds").viewer, plan.viewer);
    let json = serde_json::to_string(&plan).expect("a plan is plain data");
    let read_back: ViewPlan = serde_json::from_str(&json).expect("it reads back");
    assert_eq!(read_back, plan);

    for (viewer, code, says) in [
        (
            "<sce:viewer of=\"principal\"/>",
            DiagnosticCode::ValidationMissingAttribute,
            "kinds",
        ),
        (
            "<sce:viewer of=\"principal\" kinds=\"user license user\"/>",
            DiagnosticCode::ValidationAttributeRuleViolated,
            "each named once",
        ),
        (
            "<sce:viewer of=\"principal\" kinds=\"user everyone\"/>",
            DiagnosticCode::ValidationAttributeRuleViolated,
            "names every viewer",
        ),
        (
            "<sce:viewer of=\"person\" kinds=\"user\"/>",
            DiagnosticCode::ValidationAttributeRuleViolated,
            "of that kind alone",
        ),
    ] {
        let refusal = of(viewer).expect_err(viewer);
        let said = refusal.error.to_string();
        assert_eq!(refusal.error.to_diagnostics()[0].code, code, "{said}");
        assert!(said.contains(says), "{viewer}: {said}");
        assert_eq!(
            refusal.location.line,
            Some(row("principal_tasks.scxml", "<sce:viewer")),
            "{viewer}: {said}"
        );
    }
}

/// A view of principals reads the rows of a view of the same kinds, in whatever order
/// each names them, and of no view of others. Red if one is read as the other's.
#[test]
fn a_view_of_principals_reads_a_view_of_the_same_kinds() {
    let dir = tempfile::tempdir().expect("a directory");
    for file in std::fs::read_dir(fixture("")).expect("the fixtures") {
        let file = file.expect("a file");
        std::fs::copy(file.path(), dir.path().join(file.file_name())).expect("copied");
    }
    let of = |name: &str, viewer: &str, kinds: &str| {
        let text = std::fs::read_to_string(fixture(name)).expect("the fixture reads");
        let said = format!("<sce:viewer of=\"principal\" kinds=\"{kinds}\"/>");
        assert!(text.contains(viewer), "{name}");
        text.replacen(viewer, &said, 1)
    };
    let board = of(
        "board.scxml",
        "<sce:viewer of=\"person\"/>",
        "person product",
    );
    std::fs::write(dir.path().join("board.scxml"), board).expect("written");
    let reads = |kinds: &str| {
        let name = "viewer_mismatch_view.scxml";
        let text = of(name, "<sce:viewer of=\"instance\"/>", kinds);
        read_text(&text, &dir.path().join(name))
    };
    reads("product person").unwrap_or_else(|e| panic!("the kinds are the board's: {e:?}"));
    let refusal = reads("person").expect_err("the board has viewers of another kind");
    assert_eq!(
        refusal.error.to_diagnostics()[0].code,
        DiagnosticCode::ViewViewerMismatch
    );
    let said = refusal.error.to_string();
    assert!(
        said.contains("principal of the kinds person product"),
        "{said}"
    );
}

#[test]
fn an_expression_the_build_does_not_prove_total_is_refused() {
    let (code, refusal) = refused("expression_may_fail.scxml");
    assert!(
        matches!(code, DiagnosticCode::ViewExpressionMayFail),
        "{code:?}"
    );
    assert_eq!(
        refusal.location.line,
        Some(row("expression_may_fail.scxml", "<sce:where"))
    );
}

#[test]
fn a_count_its_field_may_not_hold_is_refused() {
    let (code, refusal) = refused("aggregate_may_overflow.scxml");
    assert!(
        matches!(code, DiagnosticCode::ViewAggregateMayOverflow),
        "{code:?}"
    );
    assert_eq!(
        refusal.location.line,
        Some(row("aggregate_may_overflow.scxml", "<sce:count"))
    );
}

#[test]
fn a_floating_sum_is_kept_in_a_long_accumulator_and_floating_numbers_are_ordered() {
    let plan = planned("floating_hours.scxml");
    let query = query(&plan);
    assert!(!query.lifted);
    let group = query
        .operators
        .iter()
        .find_map(|node| match &node.op {
            Operator::Group { outputs, .. } => Some(outputs),
            _ => None,
        })
        .expect("the hours are grouped by project");
    let PlanAggregate::Sum(sum) = &group[1] else {
        panic!("the hours are summed: {:?}", group[1]);
    };
    assert_eq!(sum.name, "hours");
    // binary32: 277 bits from the least subnormal to the most of the largest
    // finite value, 14 more for the carries of 10 000 terms, and a sign; read
    // as the float64 of its field (D1).
    assert_eq!(
        sum.accumulator,
        Accumulator::Floating {
            bits: 292,
            format: 64
        }
    );
    assert!(matches!(&group[2], PlanAggregate::Min(field) if field.name == "fewest"));
    assert!(matches!(&group[3], PlanAggregate::Max(field) if field.name == "most"));
    let keys: Vec<(&str, bool, bool)> = result_order(&plan)
        .iter()
        .map(|k| (k.expr.text.as_str(), k.descending, k.from_key))
        .collect();
    assert_eq!(keys, [("hours", true, false), ("project", false, true)]);
}

#[test]
fn an_absent_value_is_first_under_asc_unless_the_order_says_otherwise() {
    let plan = planned("absent_last.scxml");
    let keys: Vec<(&str, bool, bool)> = result_order(&plan)
        .iter()
        .map(|k| (k.expr.text.as_str(), k.descending, k.absent_first))
        .collect();
    // `absent last` on the assignee; the key appended keeps the default of asc.
    assert_eq!(keys, [("assignee", false, false), ("task", false, true)]);

    // Unwritten, an absent value is first under asc and last under desc (D2).
    for (written, absent_first) in [("assignee asc", true), ("assignee desc", false)] {
        let text = std::fs::read_to_string(fixture("absent_last.scxml"))
            .expect("the fixture reads")
            .replace("assignee asc absent last", written);
        assert!(
            text.contains(&format!("by=\"{written}\"")),
            "the order was rewritten"
        );
        let plan = read_text(&text, &fixture("absent_last.scxml"))
            .unwrap_or_else(|e| panic!("{written} is read into a plan: {e:?}"));
        assert_eq!(
            result_order(&plan)[0].absent_first,
            absent_first,
            "{written}"
        );
    }
}

/// The view `name` planned over the fixtures with each of `edits`, a file, what it
/// says and what it says instead, made.
fn planned_over(name: &str, edits: &[(&str, &str, &str)]) -> Result<ViewPlan, Located<ForgeError>> {
    let dir = tempfile::tempdir().expect("a directory");
    for file in std::fs::read_dir(fixture("")).expect("the fixtures") {
        let file = file.expect("a file");
        std::fs::copy(file.path(), dir.path().join(file.file_name())).expect("copied");
    }
    for (file, from, to) in edits {
        let path = dir.path().join(file);
        let text = std::fs::read_to_string(&path).expect("the fixture reads");
        assert_eq!(text.matches(from).count(), 1, "{file} says {from} once");
        std::fs::write(&path, text.replacen(from, to, 1)).expect("written");
    }
    let path = dir.path().join(name);
    let text = std::fs::read_to_string(&path).expect("the view reads");
    read_text(&text, &path)
}

/// docs/adr/0151, D1 and D2: a least and a greatest value are one of the values they are
/// of, so the field that holds one takes its type. Red if the value is judged without
/// the field: a field of another kind then reached the circuit of a lane.
#[test]
fn a_least_value_is_of_the_type_of_its_field() {
    for ty in ["uint64", "bool", "string[8]"] {
        let refusal = planned_over(
            "floating_hours.scxml",
            &[(
                "hours_row.scxml",
                "id=\"fewest\" sce:type=\"float32\"",
                &format!("id=\"fewest\" sce:type=\"{ty}\""),
            )],
        )
        .expect_err(ty);
        let said = refusal.error.to_string();
        assert_eq!(
            refusal.error.to_diagnostics()[0].code,
            DiagnosticCode::ExpressionTypeMismatch,
            "{ty}: {said}"
        );
        assert_eq!(
            refusal.location.line,
            Some(row("floating_hours.scxml", "<sce:min")),
            "{ty}: {said}"
        );
    }

    // The right side of a left join may be absent, and its least with it.
    let name_of = |field: &str| {
        planned_over(
            "floating_hours.scxml",
            &[
                (
                    "floating_hours.scxml",
                    "  <sce:table name=\"tasks\"",
                    "  <sce:import kind=\"event-schema\" src=\"person.scxml\" as=\"Person\"/>\n  \
                     <sce:table name=\"people\" \
                     type=\"map&lt;uint64, record:Person&gt;[people_max=10]\" public=\"true\"/>\n  \
                     <sce:table name=\"tasks\"",
                ),
                (
                    "floating_hours.scxml",
                    "<sce:from table=\"tasks\" as=\"t\"/>",
                    "<sce:from table=\"tasks\" as=\"t\"/>\n    \
                     <sce:join table=\"people\" as=\"a\" on=\"a.key === t.row.assignee\" \
                     kind=\"left\"/>",
                ),
                (
                    "floating_hours.scxml",
                    "<sce:min name=\"fewest\" expr=\"t.row.hours\"/>",
                    "<sce:min name=\"fewest\" expr=\"a.row.name\"/>",
                ),
                (
                    "hours_row.scxml",
                    "id=\"fewest\" sce:type=\"float32\"",
                    &format!("id=\"fewest\" sce:type=\"{field}\""),
                ),
            ],
        )
    };
    name_of("optional&lt;string[64]&gt;").unwrap_or_else(|e| panic!("it may be absent: {e:?}"));
    let refusal = name_of("string[64]").expect_err("the field is never absent");
    assert!(
        refusal.error.to_string().contains("optional"),
        "{}",
        refusal.error
    );
}

/// What the sum `column` of the view `plan` is of is kept in.
fn accumulator(plan: &ViewPlan, column: &str) -> Accumulator {
    query(plan)
        .operators
        .iter()
        .find_map(|node| match &node.op {
            Operator::Group { outputs, .. } => outputs.iter().find_map(|output| match output {
                PlanAggregate::Sum(sum) if sum.name == column => Some(sum.accumulator.clone()),
                _ => None,
            }),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no sum {column}"))
}

/// docs/adr/0162, D11: a sum of decimals is kept as the sum of their coefficients at
/// the scale of its field, in the bits the largest it reaches takes, and a field that
/// does not hold that sum is refused, as one of an integer sum is. Red if the bound of
/// the rows is not counted, or the scale of the field is not.
#[test]
fn a_decimal_sum_is_kept_at_the_scale_of_its_field_and_held_to_its_digits() {
    let plan = planned("shop_totals.scxml");
    // 9999999.99 * 65535, 10 000 times: 60 bits and a sign.
    assert_eq!(
        accumulator(&plan, "total"),
        Accumulator::Decimal {
            precision: 18,
            scale: 2,
            bits: 61
        }
    );
    // 99999.99, 10 000 times: 37 bits and a sign.
    assert_eq!(
        accumulator(&plan, "off"),
        Accumulator::Decimal {
            precision: 11,
            scale: 2,
            bits: 38
        }
    );
    let json = serde_json::to_string(&plan).expect("a plan is plain data");
    let read_back: ViewPlan = serde_json::from_str(&json).expect("it reads back");
    assert_eq!(read_back, plan);

    let off = "sce:type=\"decimal(11, 2)\"";
    let taken = "decimal(7, 2)";
    let field = |ty: &str| format!("sce:type=\"decimal({ty})\"");
    // Ten times the digits at one more fraction digit, and the most 38 hold.
    for (of, ty, scale) in [("7, 2", "12, 3", 3), ("34, 2", "38, 2", 2)] {
        let of = format!("decimal({of})");
        let plan = planned_over(
            "shop_totals.scxml",
            &[
                ("shop_total.scxml", off, &field(ty)),
                ("sale.scxml", taken, &of),
            ],
        )
        .unwrap_or_else(|e| panic!("a sum of {of} in decimal({ty}): {e:?}"));
        assert!(matches!(
            accumulator(&plan, "off"),
            Accumulator::Decimal { scale: at, .. } if at == scale
        ));
    }

    for (of, ty, code, says) in [
        (
            "7, 2",
            "10, 2",
            DiagnosticCode::ViewAggregateMayOverflow,
            "999999900.00, over",
        ),
        (
            "7, 2",
            "11, 3",
            DiagnosticCode::ViewAggregateMayOverflow,
            "999999900.00, over",
        ),
        (
            "35, 2",
            "38, 2",
            DiagnosticCode::ViewAggregateMayOverflow,
            "over sales_max",
        ),
        (
            "38, 2",
            "38, 2",
            DiagnosticCode::ViewAggregateMayOverflow,
            "a number of more than 38 digits",
        ),
        (
            "7, 2",
            "11, 1",
            DiagnosticCode::ValidationAttributeRuleViolated,
            "2 fraction digits or more",
        ),
    ] {
        let of = format!("decimal({of})");
        let refusal = planned_over(
            "shop_totals.scxml",
            &[
                ("shop_total.scxml", off, &field(ty)),
                ("sale.scxml", taken, &of),
            ],
        )
        .expect_err(ty);
        let said = refusal.error.to_string();
        assert_eq!(refusal.error.to_diagnostics()[0].code, code, "{said}");
        assert!(said.contains(says), "{of} in decimal({ty}): {said}");
        assert_eq!(
            refusal.location.line,
            Some(row("shop_totals.scxml", "<sce:sum name=\"off\"")),
            "{said}"
        );
    }
}

/// docs/adr/0162, D5 and D4: a decimal stored in a field that does not hold every one
/// of its type, a product rounded to more digits than its field has and a quotient whose
/// divisor may be 0 each may fail, which a view has no error.execution to raise for; one
/// stored at fewer fraction digits names no rounding; and a value of another kind is no
/// least of a field.
#[test]
fn a_decimal_its_field_may_not_hold_is_refused() {
    let fee = "roundingMul(s.row.price, r.row.rate, 2, Rounding.ties_to_even)";
    for (view, edit, line) in [
        (
            "sale_fees.scxml",
            ("sale_fee.scxml", "decimal(10, 2)", "decimal(9, 2)"),
            "<sce:field name=\"fee\"",
        ),
        (
            "sale_fees.scxml",
            (
                "sale_fees.scxml",
                fee,
                "roundingDiv(s.row.price, r.row.rate, 2, Rounding.ties_to_even)",
            ),
            "<sce:field name=\"fee\"",
        ),
        (
            "shop_totals.scxml",
            ("shop_total.scxml", "decimal(12, 4)", "decimal(10, 4)"),
            "<sce:max name=\"most\"",
        ),
        (
            "price_counts.scxml",
            ("price_count.scxml", "decimal(10, 3)", "decimal(9, 3)"),
            "<sce:field name=\"price\"",
        ),
    ] {
        let refusal = planned_over(view, &[edit]).expect_err(line);
        assert_eq!(
            refusal.error.to_diagnostics()[0].code,
            DiagnosticCode::ViewExpressionMayFail,
            "{edit:?}: {}",
            refusal.error
        );
        assert_eq!(refusal.location.line, Some(row(view, line)), "{edit:?}");
    }
    for (ty, code) in [
        (
            "decimal(9, 1)",
            DiagnosticCode::ExpressionDecimalRoundingUndeclared,
        ),
        ("bool", DiagnosticCode::ExpressionTypeMismatch),
    ] {
        let refusal = planned_over(
            "shop_totals.scxml",
            &[("shop_total.scxml", "decimal(9, 2)", ty)],
        )
        .expect_err(ty);
        let said = refusal.error.to_string();
        assert_eq!(refusal.error.to_diagnostics()[0].code, code, "{said}");
        assert_eq!(
            refusal.location.line,
            Some(row("shop_totals.scxml", "<sce:min")),
            "{said}"
        );
    }
}

#[test]
fn an_absent_term_on_a_value_never_absent_is_refused() {
    let (code, refusal) = refused("absent_on_a_value_never_absent.scxml");
    assert!(
        matches!(code, DiagnosticCode::ValidationAttributeRuleViolated),
        "{code:?}"
    );
    assert_eq!(
        refusal.location.line,
        Some(row("absent_on_a_value_never_absent.scxml", "<sce:order"))
    );
}

/// A count is the rows of its group and reads no expression: the grammar
/// refuses one written on it rather than leave it unread.
#[test]
fn a_count_takes_no_expression() {
    let text = std::fs::read_to_string(fixture("aggregate_may_overflow.scxml"))
        .expect("the fixture reads")
        .replace(
            "<sce:count name=\"open\"/>",
            "<sce:count name=\"open\" expr=\"t.row.points\"/>",
        );
    assert!(
        text.contains("expr=\"t.row.points\""),
        "the count was rewritten"
    );
    let label = DocumentLabel {
        identifier: "count_with_an_expression",
        diagnostic_label: "count_with_an_expression.scxml",
    };
    match parse_forge_with_imports(&text, label) {
        Ok(_) => panic!("a count with an expression is read"),
        Err(refusal) => {
            let code = refusal.error.to_diagnostics()[0].code;
            assert!(
                matches!(code, DiagnosticCode::XmlSchemaValidation),
                "{code:?}"
            );
        }
    }
}

/// Rust is the lane of a view (D11), whose circuit
/// `a_view_is_printed_as_its_circuit_on_rust.rs` holds; every backend not in
/// `VIEW_BACKENDS` refuses a valid view by name.
#[test]
fn every_backend_but_rust_refuses_a_valid_view_by_name() {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    for &language in Language::ALL
        .iter()
        .filter(|language| !VIEW_BACKENDS.contains(language))
    {
        let refusal =
            match sce_build::compile_forge_file(&fixture("board.scxml"), language, &[], &options) {
                Ok(_) => panic!("a view generated on {language:?}"),
                Err(refusal) => refusal,
            };
        let code = refusal.to_diagnostics()[0].code;
        assert!(
            matches!(code, DiagnosticCode::ViewBackendUnsupported),
            "{language:?}: {code:?}: {}",
            refusal.error
        );
    }
}
