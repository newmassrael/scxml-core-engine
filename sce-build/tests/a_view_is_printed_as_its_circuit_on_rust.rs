// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Rust lane of the `view` kind (docs/adr/0151, step 5 of its order of
//! work, D4 and D11): a view with no viewer is printed as the circuit that
//! maintains it, over the operators of `sce_forge_runtime::view_maintenance`,
//! from the plan its compile carries; a view with a viewer as the circuit
//! lifted over its viewers, and a document of relations as a unit of its own
//! (D5, D6); a view read by pages as a circuit that keeps its rows in an
//! arrangement a page is sought in (docs/adr/0194, D5); a route that compiles the
//! document alone and so has no plan is refused by name. What the circuit computes is held to the reference
//! evaluator by the forge conformance crate
//! (`backends/rust/generator-judged/tests/judged/forge_view.rs`).

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/view")
        .join(name)
}

/// The unit the Rust lane writes for the view document `name`, compiled as
/// `generate` compiles a file.
fn rust_unit(name: &str) -> String {
    let output = sce_build::compile_forge_file(
        &fixture(name),
        Language::Rust,
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refusal| panic!("{name} is refused on Rust: {}", refusal.error));
    let unit = format!("{}.rs", name.trim_end_matches(".scxml"));
    output
        .files
        .iter()
        .find(|(file, _)| *file == unit)
        .map(|(_, code)| code.clone())
        .unwrap_or_else(|| panic!("no {unit} among the files written for {name}"))
}

fn assert_holds(unit: &str, wanted: &[&str]) {
    for piece in wanted {
        assert!(unit.contains(piece), "the unit lacks {piece:?}:\n{unit}");
    }
}

/// A select and an order: the unit names the runtime feature its operators
/// are compiled under, the table's method takes the change of one key, its
/// row converted to its atom, and the cut keeps the first three rows.
#[test]
fn rust_prints_the_circuit_of_a_view_that_selects_and_orders() {
    let unit = rust_unit("top_tasks.scxml");
    assert_holds(
        &unit,
        &[
            "// Runtime: sce_forge_runtime with its `view-maintenance` feature\n",
            "use ::sce_forge_runtime::view_maintenance as vm;",
            "#[derive(Debug, Clone, PartialEq)]\npub struct TopTasksValue<SceStorage: ::sce_forge_runtime::portable::ListStorage> {",
            "pub rows: ::sce_forge_runtime::portable::BoundedList<super::task_due::TaskDuePayload::<SceStorage>, 3, SceStorage>,",
            "#[derive(Debug, Clone)]\npub struct TopTasks {",
            "pub fn tasks<SceStorage: ::sce_forge_runtime::portable::ListStorage>(&mut self, key: &u64, old: Option<&super::task::TaskPayload::<SceStorage>>, new: Option<&super::task::TaskPayload::<SceStorage>>) -> vm::Updates {",
            "let key = Atom::Integer(i128::from(*key));",
            "vm::Cut::new(3)",
            "fn atom_of_task<SceStorage: ::sce_forge_runtime::portable::ListStorage>(record: &super::task::TaskPayload::<SceStorage>) -> Atom {",
            "fn task_due_of_atom<SceStorage: ::sce_forge_runtime::portable::ListStorage>(atom: &Atom) -> super::task_due::TaskDuePayload::<SceStorage> {",
            "pub fn record_of_row(row: &Atom) -> Atom {",
        ],
    );
    // The select is a map of one row to one row, and nothing joins or groups.
    assert!(unit.contains("vm::map("), "{unit}");
    assert!(!unit.contains("vm::Join"), "{unit}");
    assert!(!unit.contains("vm::Group"), "{unit}");
}

/// A group of a floating sum, a least and a greatest value: the sum is kept
/// exactly and rounded once into the format of its field.
#[test]
fn rust_sums_a_floating_column_exactly_and_keeps_its_least_and_greatest() {
    let unit = rust_unit("floating_hours.scxml");
    assert_holds(
        &unit,
        &[
            "vm::Group::new()",
            "vm::Cut::new(100)",
            "vm::Aggregate::Field(&value0)",
            "vm::Aggregate::Sum { value: &value1, of: vm::Summed::Floating(vm::Format::Binary64) }",
            "vm::Aggregate::Min(&value2)",
            "vm::Aggregate::Max(&value3)",
        ],
    );
}

/// docs/adr/0162, D11: a sum of decimals adds their coefficients at the scale of its
/// field, each term brought there where its own is another, and a value of a decimal
/// field is made and read by its type.
#[test]
fn rust_sums_a_decimal_column_by_its_coefficients() {
    let unit = rust_unit("shop_totals.scxml");
    assert_holds(
        &unit,
        &[
            "vm::Aggregate::Sum { value: &value1, of: vm::Summed::Decimal(2) }",
            "vm::Aggregate::Sum { value: &value2, of: vm::Summed::Decimal(2) }",
            "vm::Aggregate::Min(&value3)",
            "vm::expr::decimal(12, 4, ",
            "Atom::decimal(record.price)",
            ".as_decimal()",
        ],
    );
}

/// docs/adr/0162, D2 and D4: a join of a price held to a cent with one held to a tenth
/// of a cent is found by its index, whose keys are compared by the numbers they denote,
/// and a rounding is printed with its mode.
#[test]
fn rust_joins_two_decimals_of_two_scales_by_an_index() {
    let unit = rust_unit("sale_fees.scxml");
    assert_holds(
        &unit,
        &[
            // Each side by its own column, brought to no other type.
            "let left_on = |row: &Atom| Atom::record([row.at(&[0, 1, 1]).clone()]);",
            "let right_on = |row: &Atom| Atom::record([row.at(&[0, 1, 0]).clone()]);",
            "vm::expr::round(vm::expr::Round::Product, 10, 2, Atom::Integer(0), ",
            "Atom::Decimal { coefficient: 125, scale: 3 }",
        ],
    );
}

/// Two joins, the second a left one, a filter, a group with a count and a
/// nest, and an order cut at three: each table has its method, each join its
/// state with the aliases of its right side, and the nest its rows first, as
/// its record declares them.
#[test]
fn rust_prints_the_circuit_of_two_joins_a_group_and_a_nest() {
    let unit = rust_unit("open_board.scxml");
    assert_holds(
        &unit,
        &[
            "pub fn tasks<SceStorage: ::sce_forge_runtime::portable::ListStorage>(&mut self, key: &u64,",
            "pub fn projects<SceStorage: ::sce_forge_runtime::portable::ListStorage>(&mut self, key: &u64,",
            "pub fn people<SceStorage: ::sce_forge_runtime::portable::ListStorage>(&mut self, key: &u64,",
            "vm::Join::new(false, 1)",
            "vm::Join::new(true, 1)",
            "vm::JoinRule { left_on: &left_on, right_on: &right_on, on: &on, key: &key }",
            "vm::Aggregate::Count",
            "bound: 5, rows_first: true }",
            "vm::Cut::new(3)",
            "fn atom_of_person<SceStorage: ::sce_forge_runtime::portable::ListStorage>(record: &super::person::PersonPayload::<SceStorage>) -> Atom {",
            "fn board_row_of_atom<SceStorage: ::sce_forge_runtime::portable::ListStorage>(atom: &Atom) -> super::board_row::BoardRowPayload::<SceStorage> {",
        ],
    );
}

/// A view with a viewer is lifted over its viewers (D6, D9): each table's
/// filter gives its rows to the viewers kept that may read them, each join
/// meets one viewer's rows alone, the group carries the viewer first and the
/// order is cut for each viewer apart. The unit keeps and lets go of a viewer,
/// follows the relations its filters read with a position, takes the change of
/// their tuples, and gives the value of one viewer.
#[test]
fn rust_prints_the_circuit_of_a_view_lifted_over_its_viewers() {
    let unit = rust_unit("board.scxml");
    assert_holds(
        &unit,
        &[
            "vm::Filter::new()",
            "vm::Join::lifted(false, 1)",
            "vm::Join::lifted(true, 1)",
            "vm::Cuts::new(200)",
            "viewers: vm::KeptViewers,",
            "read_access: super::access::Access,",
            "vm::Aggregate::Field(&viewer)",
            "pub fn keep(&mut self, viewer: Atom) -> vm::Updates {",
            "if !self.viewers.insert(viewer.clone()) {",
            "pub fn release(&mut self, viewer: &Atom) -> vm::Updates {",
            "vm::principal(\"person\", &viewer)",
            "pub fn follow_access(&mut self, position: u64) -> vm::Updates {",
            "pub fn access_tuples",
            "let changes = self.read_access.tuples(",
            "for (viewer, stands) in self.read_access.relations().standing(&change, \"person\", &self.viewers, &mut self.work) {",
            "pub fn viewer_atom(viewer: &u64) -> Atom {",
            "vm::number_subject(subject, 18446744073709551615)",
            "(&self, viewer: &Atom) -> BoardValue<SceStorage> {",
            "rows: vm::list_in(self.op",
        ],
    );
    // A public table is read by every viewer kept, as the rows of no object.
    assert!(
        unit.contains(".grant(Atom::Absent, viewer.clone(),"),
        "{unit}"
    );
    // No operator of it keeps one value for every viewer.
    assert!(!unit.contains("vm::Cut::new("), "{unit}");
    assert!(!unit.contains("vm::Join::new("), "{unit}");
}

/// A document of relations is a unit of its own (D5): its rules and strata as
/// constants over the runtime's relations, a but-not and an intersection
/// among them, and the method of its table of tuples, which gives the change
/// of what the relations derive.
#[test]
fn rust_prints_the_unit_of_a_document_of_relations() {
    let unit = rust_unit("access.scxml");
    assert_holds(
        &unit,
        &[
            "const RULES: &[vm::RelationRule] = &[",
            "vm::RelationRule { object: \"project\", name: \"viewer\", rewrite: vm::Rewrite { intersect: false, terms: &[vm::RewriteTerm::Direct { subjects: &[(\"group\", \"member\")], everyone: false }, vm::RewriteTerm::Computed { relation: \"editor\" }, vm::RewriteTerm::Through { relation: \"parent\", then: \"viewer\" }], excluded: Some(&vm::Rewrite { intersect: false, terms: &[vm::RewriteTerm::Computed { relation: \"banned\" }], excluded: None }) } }",
            "vm::RewriteTerm::All(vm::Rewrite { intersect: true,",
            "const STRATA: &[&[usize]] = &[&[",
            "pub struct Access {",
            "relations: vm::Relations::new(RULES, STRATA),",
            "pub fn tuples",
            "-> vm::PairChanges {",
            "self.relations.apply(removed, added, &mut self.work)",
            "pub fn relations(&self) -> &vm::Relations {",
        ],
    );
}

/// A view read by pages with a lookup and a seek bound (docs/adr/0194, D2 to D5):
/// its rows of every resource stand in one arrangement in place of a cut, the values
/// of a read are a struct of its own, and the unit has a page and no value.
#[test]
fn rust_prints_the_arrangement_of_a_view_read_by_pages() {
    let unit = rust_unit("resource_events.scxml");
    assert_holds(
        &unit,
        &[
            // The rows are compared by their own columns: the resource, the time, the
            // newest first, and the event, whose key decides between equal ones.
            "vm::Arrangement::new(&[vm::OrderKey { column: 0, descending: false, absent_first: true }, vm::OrderKey { column: 2, descending: true, absent_first: false }, vm::OrderKey { column: 1, descending: false, absent_first: true }], 1, usize::MAX)",
            "pub struct ResourceEventsParams<SceStorage: ::sce_forge_runtime::portable::ListStorage> {",
            "pub until: u64,",
            "pub fn page<SceStorage: ::sce_forge_runtime::portable::ListStorage>(&self, params: &ResourceEventsParams<SceStorage>, after: Option<&super::event_after::EventAfterPayload::<SceStorage>>, limit: u32, work: &mut vm::ViewWork) -> super::event_page::EventPagePayload::<SceStorage> {",
            ".min(100);",
            "asked.seek(vm::SeekOp::Le, [], vm::Term::new(",
            "total: vm::count(shown.total)",
        ],
    );
    assert!(!unit.contains("vm::Cut"), "{unit}");
    assert!(!unit.contains("vm::SortKey"), "{unit}");
    assert!(!unit.contains("ResourceEventsValue"), "{unit}");
    assert!(!unit.contains("pub fn value"), "{unit}");

    // The order names the column of the lookup first, so the seek bound stands
    // behind the value the lookup gives it.
    let unit = rust_unit("resource_log.scxml");
    assert!(
        !unit.contains("vm::SeekOp::Le, [],"),
        "the seek column stands behind the resource:\n{unit}"
    );
}

/// A view read by pages with no parameter has its first page as its value, so its
/// circuit gives the change of that page's rows.
#[test]
fn rust_reads_the_first_page_as_the_value_of_a_view_with_no_parameter() {
    let unit = rust_unit("latest_events.scxml");
    assert_holds(
        &unit,
        &[
            "vm::Arrangement::new(&[vm::OrderKey { column: 1, descending: true, absent_first: false }, vm::OrderKey { column: 0, descending: false, absent_first: true }], 0, 100)",
            "pub struct LatestEventsValue<",
            "vm::Asked::first([], 100)",
            "pub fn page<",
        ],
    );
    assert!(!unit.contains("LatestEventsParams"), "{unit}");
}

/// A view with a viewer: a read names its viewer beside the values it supplies, and
/// the viewer is the first thing a page is sought by.
#[test]
fn rust_seeks_a_page_of_a_viewer_by_the_viewer_first() {
    let unit = rust_unit("project_tasks.scxml");
    assert_holds(
        &unit,
        &[
            "vm::Arrangement::new(&[vm::OrderKey { column: 0, descending: false, absent_first: true }, vm::OrderKey { column: 1, descending: false, absent_first: true }, vm::OrderKey { column: 4, descending: false, absent_first: true }, vm::OrderKey { column: 2, descending: false, absent_first: true }], 2, usize::MAX)",
            "pub struct ProjectTasksParams {",
            "(&self, viewer: &Atom, params: &ProjectTasksParams, after: Option<&super::task_due_after::TaskDueAfterPayload>, limit: u32, work: &mut vm::ViewWork)",
            "vm::Asked::first([vm::Term::new(viewer.clone(), false, ",
            "vm::SeekOp::Ge",
        ],
    );
}

/// A viewer whose identity is a text: the unit takes it as a text lent, which names
/// no storage the unit has none of, and reads the subject of a principal as one
/// within its bound.
#[test]
fn rust_names_a_viewer_by_a_text_lent() {
    let unit = rust_unit("named_tasks.scxml");
    assert_holds(
        &unit,
        &[
            "pub type NamedTasksViewer = str;",
            "pub fn viewer_atom(viewer: &str) -> Atom {",
            "Atom::text(viewer)",
            "pub fn viewer_of_subject(subject: &str) -> Option<Atom> {",
            "vm::text_subject(subject, 64)",
        ],
    );
}

/// A viewer that is a principal of one of several kinds: the unit names the kinds, takes
/// a viewer as one of them beside its identity, and gives the relations' operators the
/// kinds where a view of one type gives them that type.
#[test]
fn rust_names_a_viewer_by_its_kind_and_its_identity() {
    let unit = rust_unit("principal_tasks.scxml");
    assert_holds(
        &unit,
        &[
            "pub struct PrincipalTasksViewer<'a> {",
            "    id: &'a str,",
            "pub fn of(kind: &str, id: &'a str) -> Option<Self> {",
            "pub const VIEWER_KINDS: vm::ViewerKinds = vm::ViewerKinds(&[\"license\", \"user\"]);",
            "pub fn viewer_atom(viewer: &PrincipalTasksViewer<'_>) -> Atom {",
            "Self::VIEWER_KINDS.atom(viewer.kind, Atom::text(viewer.id))",
            "pub fn viewer_of_subject(kind: &str, subject: &str) -> Option<Atom> {",
            "vm::viewer_of(&change, &Self::VIEWER_KINDS, &self.viewers)",
            "&vm::principal(&Self::VIEWER_KINDS, ",
        ],
    );
}

/// A view read by pages some of whose rows everyone may read keeps them once, under
/// the viewer that is everyone: a page is read of both, and of neither for a viewer
/// that is not kept. A view that counts the rows of one viewer keeps them for each.
#[test]
fn rust_keeps_the_rows_everyone_may_read_once_where_each_is_read_alone() {
    let unit = rust_unit("open_tasks.scxml");
    assert_holds(
        &unit,
        &[
            "vm::Join::shared(1)",
            "], 2, usize::MAX)",
            "if let Some((viewer, stands)) = vm::viewer_of(&change, \"person\", &self.viewers) {",
            "self.read_access.relations().own_objects(",
            "if self.viewers.contains(viewer) {",
            ".and_everyones()) } else { vm::Shown::none() };",
        ],
    );
    assert!(!unit.contains(".standing("), "{unit}");

    let unit = rust_unit("open_counts.scxml");
    assert_holds(
        &unit,
        &[
            "self.read_access.relations().standing(&change, \"person\", &self.viewers, &mut self.work)",
            "self.read_access.relations().objects(",
        ],
    );
    assert!(!unit.contains("viewer_of("), "{unit}");
}

/// A route that compiles the document alone reads none of its imports, so it
/// has no plan to print a circuit from, and says so.
#[test]
fn rust_refuses_a_view_on_a_route_that_reads_the_document_alone() {
    let text = std::fs::read_to_string(fixture("top_tasks.scxml")).expect("the fixture reads");
    let label = DocumentLabel {
        identifier: "top_tasks",
        diagnostic_label: "top_tasks.scxml",
    };
    let refusal = match sce_build::compile_forge_from_string(&text, label, Language::Rust) {
        Ok(_) => panic!("a view generated with no plan"),
        Err(refusal) => refusal,
    };
    let diagnostic = &refusal.to_diagnostics()[0];
    assert!(
        matches!(diagnostic.code, DiagnosticCode::GenerateUnsupportedFeature),
        "{:?}: {}",
        diagnostic.code,
        refusal.error
    );
    assert!(
        refusal
            .error
            .to_string()
            .contains("compiles the document alone"),
        "{}",
        refusal.error
    );
}
