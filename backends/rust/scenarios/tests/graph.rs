// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0165, step 6 of its order of work: a machine that keeps a router's
// table, `router_table` of `sce-build/tests/fixtures/graph_machine/`, held to
// what each statement over its graphs answers. The checks are the library's
// (`sce_rust_scenarios::graph`, which says what each holds), so that the
// wasm32 module runs the same ones under Node and in Chrome (`wasm/run.mjs`,
// `wasm/page.html`); here each is a test of its name.
//
// - `a_machine_prunes_what_its_roots_no_longer_reach`: a prune keeps the
//   routers the origin reaches and the links whose two ends it keeps, and the
//   search after it in its block reads the tables it left.
// - `a_prune_from_no_root_empties_both_tables`: a root that is no vertex
//   reaches nothing.
// - `a_map_of_parents_is_pruned_by_its_keys`: one table that is vertices and
//   arcs at once is pruned by the keys its root reaches.
// - `an_undirected_link_is_read_both_ways`: a symmetric graph walks a link
//   against the way it was put.
// - `equal_cost_paths_are_chosen_by_the_least_key`: the path kept among those
//   of the least cost.
// - `a_graph_statement_reads_the_puts_before_it_in_its_macrostep`: in its
//   block, and in an earlier transition.
// - `a_tree_per_root_is_written_in_a_foreach_over_the_roots`: one search for
//   each root, each result written whole.
// - `a_restored_machine_answers_as_it_did_before_it_was_saved`: the working
//   storage of a machine's graphs is no part of its state.
// - `a_view_over_a_graph_result_equals_its_recomputation_after_the_statement`:
//   `router_nearest` of the same directory holds a view over the costs a
//   search writes (docs/adr/0151, D9), built again once the statement has
//   written them.

use sce_rust_scenarios::graph;

macro_rules! checks {
    ($($name:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                graph::$name();
            }
        )*

        /// The wasm32 module runs a check by its name in the library's table:
        /// the table names every check that is a test here, and no other.
        #[test]
        fn the_table_names_every_check() {
            assert_eq!(graph::names(), [$(stringify!($name)),*]);
        }
    };
}

checks! {
    a_machine_prunes_what_its_roots_no_longer_reach,
    a_prune_from_no_root_empties_both_tables,
    a_map_of_parents_is_pruned_by_its_keys,
    an_undirected_link_is_read_both_ways,
    equal_cost_paths_are_chosen_by_the_least_key,
    a_graph_statement_reads_the_puts_before_it_in_its_macrostep,
    a_tree_per_root_is_written_in_a_foreach_over_the_roots,
    a_restored_machine_answers_as_it_did_before_it_was_saved,
    a_view_over_a_graph_result_equals_its_recomputation_after_the_statement,
}

/// A name that is no check of the table fails the run: a host that asked for
/// a check the module does not hold would otherwise pass it unrun.
#[test]
#[should_panic(expected = "is not a check of the router's table")]
fn a_name_that_is_no_check_fails_the_run() {
    graph::run("a_check_no_table_names");
}
